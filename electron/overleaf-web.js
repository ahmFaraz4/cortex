// Cortex – Overleaf web client: comments and tracked changes (Review).
//
// The Git bridge (overleaf.js) only transports text. Comments and tracked changes are reachable only through the
// endpoints the Overleaf editor itself uses. They are unofficial and can change at any time, so everything here
// answers with a state instead of guessing:
//   {state:'ok', …} | {state:'notsignedin'} | {state:'failed', code?, detail}
// Nothing in this file touches the Git sync or files on disk.
//
// Plain Node (no Electron): `fetch` is injected (main.js passes the fetch of the persist:overleaf partition, which
// carries the session cookies), so the protocol is tested against a small local server (tests/fake-overleaf.js).
// Message contents and cookies are never logged.
'use strict';

const path = require('path'), {createHash} = require('crypto');
// review.js lives next to index.html (one copy for the page and for this file); diff / merge of texts
const RT = require(path.join(__dirname, '..', 'review.js'));
const ID = /^[0-9a-f]{24}$/i;
const CAN_EDIT = /^(owner|readAndWrite)$/;                 // may accept / reject; 'review' may only comment
const CSRF_TTL = 4 * 60000, MAX_DOCS = 80;
const unesc = s => s.replace(/&quot;/g, '"').replace(/&#39;|&#x27;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');
const ascii = s => s.replace(/[\u007f-￿]/g, c => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0'));
// real-time sends document text as UTF-8 bytes in a string ("encodeForWebsockets")
const utf8 = s => { try { return decodeURIComponent(escape(s)); } catch(e) { return s; } };
const fail = (detail, code) => ({state:'failed', detail, ...(code ? {code} : {})});
const UNSUPPORTED = 'This Overleaf project uses a newer document format that Cortex cannot read yet.';

function meta(html, name){
  const tag = new RegExp(`<meta[^>]*\\bname=["']${name}["'][^>]*>`, 'i').exec(html); if (!tag) return null;
  const c = /\bcontent="([^"]*)"/i.exec(tag[0]) || /\bcontent='([^']*)'/i.exec(tag[0]);
  return c ? unesc(c[1]) : null;
}
// 24 hex characters like RangesTracker.generateId() in Overleaf: time + random + counter
function newId(){
  const hex = (n, l) => n.toString(16).padStart(l, '0');
  return hex(Math.floor(Date.now() / 1000), 8) + hex(Math.floor(Math.random() * 0x1000000), 6) + hex(Math.floor(Math.random() * 0x7fff), 4) + '000001';
}
function docPaths(root){
  const out = {};
  const walk = (f, pre) => { for (const d of f?.docs || []) out[d._id] = pre + d.name; for (const s of f?.folders || []) walk(s, pre + s.name + '/'); };
  walk(root?.[0], ''); return out;
}
const userName = u => u ? [u.first_name, u.last_name].filter(Boolean).join(' ').trim() || u.email || '' : '';
const usersOf = proj => { const users = {}; for (const u of [proj?.owner, ...(proj?.members || [])]) if (u?._id) users[u._id] = userName(u); return users; };
// one document as the Review panel shows it: its text and its comments / tracked changes with positions in that text
function fileData(docId, src, users, threads){
  const f = {docId, text:src.text, readonly:!!src.readonly, comments:[], changes:[]};
  for (const c of src.comments) if (typeof c?.op?.c === 'string' && typeof c.op.p === 'number' && (!threads || threads[c.op.t || c.id])) f.comments.push({threadId:c.op.t || c.id, p:c.op.p, text:c.op.c});
  for (const c of src.changes) {
    const kind = typeof c?.op?.i === 'string' ? 'ins' : typeof c?.op?.d === 'string' ? 'del' : ''; if (!kind || typeof c.op.p !== 'number') continue;
    const uid = String(c.metadata?.user_id || '');
    f.changes.push({id:c.id, kind, p:c.op.p, text:kind === 'ins' ? c.op.i : c.op.d, userId:uid, author:users[uid] || 'Unknown', ts:+new Date(c.metadata?.ts) || 0});
  }
  return f;
}

/* Reject = put the document back. All positions refer to the same text; the ops are applied one after the other, so
   they go from the end of the document to its start. At the same position the deleted text belongs in front of the
   inserted text: deletions first (each moves what follows), then the insertion. u:true tells Overleaf that the insert
   undoes a tracked deletion, so its marker disappears instead of moving along. */
function rejectOps(text, changes){
  const at = new Map(); for (const c of changes) { if (!at.has(c.op.p)) at.set(c.op.p, []); at.get(c.op.p).push(c); }
  const ops = []; let t = text;
  for (const p of [...at.keys()].sort((a, b) => b - a)) {
    let q = p;
    const grp = at.get(p);
    for (const c of grp) if (c.op.d != null) { ops.push({p:q, i:c.op.d, u:true}); t = t.slice(0, q) + c.op.d + t.slice(q); q += c.op.d.length; }
    for (const c of grp) if (c.op.i != null) {
      if (t.slice(q, q + c.op.i.length) !== c.op.i) return null;
      ops.push({p:q, d:c.op.i}); t = t.slice(0, q) + t.slice(q + c.op.i.length);
    }
  }
  return {ops, text:t};
}

function createOverleafWeb({fetch, site = 'https://www.overleaf.com', log = () => {}, ackTimeout = 15000}){
  const csrf = new Map();                                  // project id → {token, userId, at}

  function go(url, {timeout = 30000, ...init} = {}){
    const ac = new AbortController(), t = setTimeout(() => ac.abort(), timeout);
    return fetch(url, {credentials:'include', redirect:'follow', cache:'no-store', ...init, signal:ac.signal}).finally(() => clearTimeout(t));
  }
  // an HTML page of overleaf.com with the session; signedIn = not bounced to /login and a user id in the page
  async function page(pathname){
    const r = await go(site + pathname, {headers:{Accept:'text/html'}});
    const html = await r.text(), final = new URL(r.url || site + pathname);
    const userId = meta(html, 'ol-user_id') || '';
    return {status:r.status, html, signedIn:!/^\/login\b/.test(final.pathname) && ID.test(userId), userId, email:meta(html, 'ol-usersEmail') || '', csrf:meta(html, 'ol-csrfToken') || ''};
  }

  /* Overleaf's real-time service: socket.io 0.9 over the xhr-polling transport.
     Packets are type:id:endpoint:data — 5 event, 6 ack, 2 heartbeat, 0 disconnect, 7 error. */
  async function socket(projectId, wsUrl){
    const u = new URL(wsUrl || '/socket.io', site), base = u.origin + u.pathname.replace(/\/+$/, '');
    const q = () => `projectId=${projectId}&t=${Date.now()}`;
    const hs = await go(`${base}/1/?${q()}`), hsText = await hs.text();
    if (!hs.ok) throw new Error(`real-time handshake HTTP ${hs.status}`);
    const [sid, , , transports = ''] = hsText.split(':');
    if (!sid || !transports.split(',').includes('xhr-polling')) throw new Error('real-time handshake: ' + hsText.slice(0, 120));
    const url = `${base}/1/xhr-polling/${sid}`;
    const decode = s => {
      if (s.charAt(0) !== '�') return s ? [s] : [];
      const out = []; let i = 1;
      while (i < s.length) { const j = s.indexOf('�', i); if (j < 0) break; const n = +s.slice(i, j); out.push(s.substr(j + 1, n)); i = j + 1 + n + 1; }
      return out;
    };
    let events = [], dead = '', seq = 0; const acks = new Map();
    const post = async body => {
      const r = await go(`${url}?${q()}`, {method:'POST', headers:{'Content-Type':'text/plain;charset=UTF-8'}, body, timeout:15000});
      await r.text(); if (!r.ok) throw new Error(`real-time send HTTP ${r.status}`);
    };
    async function poll(deadline){
      const r = await go(`${url}?${q()}`, {timeout:Math.max(1000, Math.min(25000, deadline - Date.now()))});
      if (!r.ok) throw new Error(`real-time poll HTTP ${r.status}`);
      for (const pkt of decode(await r.text())) {
        const m = /^(\d):([^:]*):([^:]*):?([\s\S]*)$/.exec(pkt); if (!m) continue;
        if (m[1] === '0') dead = dead || 'real-time: disconnected';
        else if (m[1] === '7') dead = 'real-time error: ' + m[4];
        else if (m[1] === '2') await post('2::').catch(() => {});
        else if (m[1] === '5') { try { events.push(JSON.parse(m[4])); } catch(e) {} }
        else if (m[1] === '6') { const a = /^(\d+)\+?([\s\S]*)$/.exec(m[4]); if (a) { let v = []; try { v = a[2] ? JSON.parse(a[2]) : []; } catch(e) {} acks.set(+a[1], v); } }
      }
    }
    // read packets until pick() returns something
    async function until(pick, ms){
      const deadline = Date.now() + ms;
      for (;;) {
        const v = pick(); if (v !== undefined) return v;
        if (dead) throw new Error(dead);
        if (Date.now() > deadline) throw new Error('real-time: no answer in time');
        await poll(deadline);
      }
    }
    const take = f => { const i = events.findIndex(f); return i < 0 ? undefined : events.splice(i, 1)[0]; };
    const waitFor = (name, ms) => until(() => {
      const no = take(e => e?.name === 'connectionRejected');
      if (no) throw new Error('Overleaf refused the connection: ' + JSON.stringify(no.args?.[0]?.message || no.args?.[0] || ''));
      const ev = take(e => e?.name === name); return ev ? {v:ev.args?.[0]} : undefined;
    }, ms).then(x => x.v);
    // event with an acknowledgement → its arguments after the error argument
    async function call(name, ...args){
      const id = ++seq;
      await post(`5:${id}+::` + ascii(JSON.stringify({name, args})));
      const a = await until(() => acks.get(id), ackTimeout); acks.delete(id);
      if (a[0]) throw Object.assign(new Error(String(a[0].message || a[0])), {refused:true});
      return a.slice(1);
    }
    const close = () => go(`${url}?disconnect=1&${q()}`, {timeout:5000}).then(r => r.text()).catch(() => {});
    return {waitFor, until, take, call, close};
  }

  // sign-in check + CSRF token of a project, cached for a few minutes
  async function session(projectId, fresh){
    const c = csrf.get(projectId); if (!fresh && c && Date.now() - c.at < CSRF_TTL) return {state:'ok', ...c};
    const p = await page('/project/' + projectId);
    if (!p.signedIn) { csrf.delete(projectId); return {state:'notsignedin'}; }
    if (p.status === 403 || p.status === 404) return fail(`Your Overleaf account has no access to this project (HTTP ${p.status}).`, 'noaccess');
    if (!p.csrf) return fail('The Overleaf project page did not contain a CSRF token.');
    const s = {token:p.csrf, userId:p.userId, wsUrl:meta(p.html, 'ol-wsUrl'), ot:+meta(p.html, 'ol-otMigrationStage') || 0, at:Date.now()};
    csrf.set(projectId, s); return {state:'ok', ...s};
  }
  // request of the Overleaf editor; an expired CSRF token is renewed once
  async function api(projectId, method, rel, body){
    for (let i = 0; ; i++) {
      const s = await session(projectId, i > 0); if (s.state !== 'ok') return s;
      const r = await go(`${site}/project/${projectId}${rel}`, {method, headers:{Accept:'application/json', ...(method === 'GET' ? {} : {'Content-Type':'application/json', 'X-Csrf-Token':s.token})}, ...(method === 'GET' ? {} : {body:JSON.stringify(body || {})})});
      const text = await r.text();
      if (r.status === 401 || /^\/login\b/.test(new URL(r.url || site).pathname)) { csrf.delete(projectId); return {state:'notsignedin'}; }
      if (r.status === 403 && i === 0 && method !== 'GET') continue;
      if (!r.ok) return {...fail(`Overleaf answered HTTP ${r.status}.`, r.status === 403 ? 'noaccess' : r.status === 404 ? 'gone' : ''), status:r.status};
      let json = null; try { json = text ? JSON.parse(text) : null; } catch(e) {}
      return {state:'ok', json};
    }
  }

  async function join(projectId){
    const s = await session(projectId); if (s.state !== 'ok') return s;
    const io = await socket(projectId, s.wsUrl);
    try {
      const j = await io.waitFor('joinProjectResponse', 30000), proj = j?.project;
      if (!proj || !Array.isArray(proj.rootFolder)) { io.close(); return fail(UNSUPPORTED, 'unsupported'); }
      return {state:'ok', io, proj, permission:j.permissionsLevel || 'readOnly', paths:docPaths(proj.rootFolder), userId:s.userId};
    } catch(e) { io.close(); throw e; }
  }
  // current text, version and ranges of one document (what the Overleaf editor loads when it opens the file)
  async function joinDoc(io, docId){
    const [lines, version, , ranges, type] = await io.call('joinDoc', docId, {encodeRanges:true, supportsHistoryOT:true});
    if ((type && type !== 'sharejs-text-ot') || !Array.isArray(lines) || typeof version !== 'number') return {unsupported:true};
    const op = o => { const x = {...o}; for (const k of ['c', 'i', 'd']) if (typeof x[k] === 'string') x[k] = utf8(x[k]); return x; };
    const map = l => (Array.isArray(l) ? l : []).filter(x => x?.op).map(x => ({...x, op:op(x.op)}));
    return {text:lines.map(utf8).join('\n'), version, comments:map(ranges?.comments), changes:map(ranges?.changes)};
  }

  const normThread = (t, users) => {
    const name = (id, u) => userName(u) || users[id] || 'Unknown';
    return {resolved:!!t.resolved, resolvedAt:t.resolved_at ? +new Date(t.resolved_at) || null : null, resolvedBy:t.resolved ? name(t.resolved_by_user_id, t.resolved_by_user) : '',
      messages:(t.messages || []).map(m => ({id:String(m.id || m._id || ''), content:String(m.content ?? ''), ts:+new Date(m.timestamp) || 0, userId:String(m.user_id || m.user?.id || ''), author:name(m.user_id, m.user)}))};
  };
  const isThreads = x => !!x && typeof x === 'object' && !Array.isArray(x);

  // a short fingerprint of all comments and tracked changes: equal = nothing new, changed or gone
  function sigOf(threads, ranges){
    const L = []; for (const [id, t] of Object.entries(threads)) { L.push('t' + id + (t?.resolved ? 'r' : '')); for (const m of t?.messages || []) L.push('m' + (m.id || m._id) + ':' + m.content); }
    for (const d of ranges) for (const c of d?.ranges?.changes || []) L.push('c' + c.id);
    return createHash('sha1').update(L.sort().join('\n')).digest('hex');
  }
  // the regular check for news: two plain requests, no real-time connection and no documents
  async function watch(projectId){
    if (!ID.test(String(projectId || ''))) return fail('Unknown Overleaf project id.');
    const [th, rg] = await Promise.all([api(projectId, 'GET', '/threads'), api(projectId, 'GET', '/ranges')]);
    if (th.state !== 'ok') return th; if (rg.state !== 'ok') return rg;
    if (!isThreads(th.json) || !Array.isArray(rg.json)) return fail(UNSUPPORTED, 'unsupported');
    return {state:'ok', sig:sigOf(th.json, rg.json)};
  }
  // the name of a project, for the folder when it is imported
  async function projectName(projectId){
    if (!ID.test(String(projectId || ''))) return fail('Unknown Overleaf project id.');
    const j = await join(projectId); if (j.state !== 'ok') return j;
    j.io.close(); const name = typeof j.proj.name === 'string' ? j.proj.name.trim() : '';
    return name ? {state:'ok', name} : fail('Overleaf did not send a project name.');
  }

  // every comment thread and tracked change of a project, with file path, position, author and time (read-only)
  async function review(projectId){
    if (!ID.test(String(projectId || ''))) return fail('Unknown Overleaf project id.');
    const s = await session(projectId, true); if (s.state !== 'ok') return s;
    if (s.ot) return fail(UNSUPPORTED, 'unsupported');
    const j = await join(projectId); if (j.state !== 'ok') return j;
    try {
      const [th, rg] = await Promise.all([api(projectId, 'GET', '/threads'), api(projectId, 'GET', '/ranges')]);
      if (th.state !== 'ok') return th; if (rg.state !== 'ok') return rg;
      if (!isThreads(th.json) || !Array.isArray(rg.json)) return fail(UNSUPPORTED, 'unsupported');
      const users = usersOf(j.proj);
      const threads = {}; for (const [id, t] of Object.entries(th.json)) if (t?.messages?.length) threads[id] = normThread(t, users);
      const files = {}; let nc = 0, nt = 0, n = 0;
      for (const d of rg.json) {
        const path = j.paths[d?.id]; if (!path || !d.ranges) continue;
        if (!(d.ranges.comments?.length || d.ranges.changes?.length)) continue;
        // text and ranges from one answer, so the positions are exact; without it the plain /ranges answer is used
        let x = null; if (n++ < MAX_DOCS) { try { x = await joinDoc(j.io, d.id); } catch(e) { log('review: document not readable – ' + (e.refused ? 'refused' : 'connection')); } }
        const src = x && !x.unsupported ? x : {text:null, readonly:!!x?.unsupported, comments:d.ranges.comments || [], changes:d.ranges.changes || []};
        const f = fileData(d.id, src, users, threads);
        if (f.comments.length || f.changes.length) files[path] = f;
        nc += f.comments.length; nt += f.changes.length;
      }
      log(`review: ${Object.keys(threads).length} threads, ${nc} comments, ${nt} changes in ${Object.keys(files).length} files`);
      return {state:'ok', projectId, userId:j.userId, permission:j.permission, files, threads, users, sig:sigOf(th.json, rg.json), fetchedAt:Date.now()};
    } finally { j.io.close(); }
  }

  async function threadsOf(projectId, users = {}){
    const r = await api(projectId, 'GET', '/threads'); if (r.state !== 'ok') return r;
    if (!isThreads(r.json)) return fail(UNSUPPORTED, 'unsupported');
    const threads = {}; for (const [id, t] of Object.entries(r.json)) if (t?.messages?.length) threads[id] = normThread(t, users);
    return {state:'ok', threads};
  }

  // reply | edit | deleteMessage | resolve | reopen | deleteThread – none of them changes the document text
  const ACTIONS = {
    reply:o => ['POST', `/thread/${o.threadId}/messages`, {content:o.content}],
    edit:o => ['POST', `/thread/${o.threadId}/messages/${o.messageId}/edit`, {content:o.content}],
    deleteMessage:o => ['DELETE', `/thread/${o.threadId}/own-messages/${o.messageId}`],
    resolve:o => ['POST', `/doc/${o.docId}/thread/${o.threadId}/resolve`],
    reopen:o => ['POST', `/doc/${o.docId}/thread/${o.threadId}/reopen`],
    deleteThread:o => ['DELETE', `/doc/${o.docId}/thread/${o.threadId}`]
  };
  async function threadAction(projectId, o = {}){
    if (!Object.hasOwn(ACTIONS, o.action)) return fail('Unknown action.');
    const need = {reply:['threadId'], edit:['threadId', 'messageId'], deleteMessage:['threadId', 'messageId']}[o.action] || ['threadId', 'docId'];
    if (!ID.test(String(projectId || '')) || need.some(k => !ID.test(String(o[k] || '')))) return fail('Invalid id.');
    if ((o.action === 'reply' || o.action === 'edit') && !(typeof o.content === 'string' && o.content.trim())) return fail('The comment is empty.');
    const [method, rel, body] = ACTIONS[o.action](o);
    const r = await api(projectId, method, rel, body);
    log(`review: ${o.action} → ${r.state}`);
    if (r.state !== 'ok') return r;
    const t = await threadsOf(projectId, o.users).catch(() => null);      // the fresh threads; the action itself worked
    return {state:'ok', threads:t?.state === 'ok' ? t.threads : null};
  }

  // accepting leaves the document text as it is
  async function accept(projectId, docId, ids){
    if (![projectId, docId].every(x => ID.test(String(x || ''))) || !Array.isArray(ids) || !ids.length || !ids.every(x => ID.test(String(x)))) return fail('Invalid id.');
    const r = await api(projectId, 'POST', `/doc/${docId}/changes/accept`, {change_ids:ids});
    log(`review: accept ${ids.length} → ${r.state}`);
    return r.state === 'ok' ? {state:'ok', n:ids.length} : r;
  }

  // sends one edit of a document and waits until Overleaf has applied it
  // meta {tc} = tracked: Overleaf records the edit as a suggestion (tc is the seed of the new change ids)
  async function submit(io, docId, version, op, meta){
    await io.call('applyOtUpdate', docId, {doc:docId, op, v:version, ...(meta ? {meta} : {})});
    await io.until(() => {
      const bad = io.take(e => e?.name === 'otUpdateError'); if (bad) throw new Error('Overleaf did not apply the change: ' + String(bad.args?.[0]?.message || bad.args?.[0] || ''));
      return io.take(e => e?.name === 'otUpdateApplied' && e.args?.[0]?.doc === docId && !e.args[0].op);   // without op = our own
    }, ackTimeout);
  }
  /* Edits of the document over the real-time connection. `plan(doc)` looks at the current document and returns
     {done} (finished / refused) or {op, text}. After an error or a lost answer the document is read again before the
     one retry, so a change that did arrive is never sent twice. */
  async function edit(projectId, docOf, plan){
    let last = '';
    for (let i = 0; i < 2; i++) {
      const j = await join(projectId); if (j.state !== 'ok') return j;
      try {
        const docId = docOf(j); if (!docId) return fail('This file was not found in the Overleaf project.', 'gone');
        const x = await joinDoc(j.io, docId); if (x.unsupported) return fail(UNSUPPORTED, 'unsupported');
        const p = await plan(x, j, i, docId); if (p.done) return p.done;
        await submit(j.io, docId, x.version, p.op, p.meta);
        // after: read the document again on the same connection (its new ranges); a failure there does not undo the edit
        const more = p.after ? await p.after(j.io, docId).catch(() => ({})) : {};
        return {state:'ok', ...p.result, ...more};
      } catch(e) { last = String(e?.message || e); log('review: edit failed, attempt ' + (i + 1)); }
      finally { j.io.close(); }
    }
    // the last attempt may have been applied although its answer got lost
    const j = await join(projectId); if (j.state !== 'ok') return fail(last);
    try { const x = await joinDoc(j.io, docOf(j)); const p = x.unsupported ? {} : await plan(x, j, 2, docOf(j)); if (p.done?.state === 'ok') return p.done; } catch(e) {} finally { j.io.close(); }
    return fail(last);
  }

  // the document right after an edit, as the Review panel shows it
  const readBack = (j, docId) => async io => {
    await io.call('leaveDoc', docId).catch(() => {});
    const y = await joinDoc(io, docId); if (y.unsupported) return {};
    return {file:fileData(docId, y, usersOf(j.proj)), users:usersOf(j.proj), userId:j.userId, permission:j.permission};
  };

  /* Review mode: your own edits of `file` as tracked changes. base = the text before them (common ancestor with
     Overleaf), text = the text now. Overleaf's text may have moved on (colleagues): their edits are kept and only yours
     are sent, merged in (review.js merge3). → {state:'ok', sent, conflicts, file?} | {state:'notsignedin'} | failed */
  async function track(projectId, {file, base, text} = {}){
    if (!ID.test(String(projectId || '')) || typeof file !== 'string' || !file || typeof base !== 'string' || typeof text !== 'string') return fail('Invalid request.');
    if (base === text) return {state:'ok', sent:0, conflicts:0};
    const seed = newId().slice(0, 18);                        // 18 hex characters, Overleaf adds a 6-digit counter per change
    const r = await edit(projectId, j => Object.keys(j.paths).find(id => j.paths[id] === file), (x, j, attempt, docId) => {
      if (j.permission === 'readOnly') return {done:fail('Your Overleaf account may only read this project.', 'noaccess')};
      // an earlier attempt whose answer got lost may have arrived after all: then it is not sent again
      if (attempt && RT.contains(base, text, x.text)) return {done:{state:'ok', sent:0, conflicts:0}};
      const m = RT.merge3(base, text, x.text);
      if (m.text === x.text) return {done:{state:'ok', sent:0, conflicts:m.conflicts}};
      const op = RT.trackOps(x.text, m.text, x.changes, j.userId);
      return {op, meta:{tc:seed}, result:{sent:op.length, conflicts:m.conflicts}, after:readBack(j, docId)};
    });
    log(`review: tracked edit → ${r.state}${r.sent ? ' (' + r.sent + ' ops)' : ''}${r.conflicts ? ', overlapping a colleague' : ''}`); return r;
  }

  // → {state:'ok', n, text} – text is the document as it should be on Overleaf now
  async function reject(projectId, docId, ids){
    if (![projectId, docId].every(x => ID.test(String(x || ''))) || !Array.isArray(ids) || !ids.length || !ids.every(x => ID.test(String(x)))) return fail('Invalid id.');
    const want = new Set(ids);
    const r = await edit(projectId, () => docId, (x, j, attempt) => {
      if (!CAN_EDIT.test(j.permission)) return {done:fail('Your Overleaf account may not reject changes in this project.', 'noaccess')};
      const L = x.changes.filter(c => want.has(c.id));
      if (!L.length) return {done:attempt ? {state:'ok', n:ids.length, text:x.text} : fail('These changes no longer exist on Overleaf.', 'gone')};
      const o = rejectOps(x.text, L); if (!o) throw new Error('The change does not match the text on Overleaf.');
      return {op:o.ops, result:{n:L.length, text:o.text}};
    });
    log(`review: reject ${ids.length} → ${r.state}`); return r;
  }

  // new comment on text.slice(p, p + quote.length) of `file`; `text` must be exactly the text on Overleaf
  async function comment(projectId, {file, text, p, quote, content} = {}){
    if (!ID.test(String(projectId || '')) || typeof text !== 'string' || typeof quote !== 'string' || !quote || !Number.isInteger(p) || text.slice(p, p + quote.length) !== quote) return fail('Select the text for the comment first.');
    if (typeof content !== 'string' || !content.trim()) return fail('The comment is empty.');
    const threadId = newId(); let posted = false;
    const r = await edit(projectId, j => Object.keys(j.paths).find(id => j.paths[id] === file), async (x, j, attempt, docId) => {
      if (j.permission === 'readOnly') return {done:fail('Your Overleaf account may only read this project.', 'noaccess')};
      if (x.comments.some(c => (c.op.t || c.id) === threadId)) return {done:{state:'ok', threadId}};
      // Overleaf's text may differ a little (a colleague typed meanwhile): the quoted text is looked up there
      const at = x.text === text ? p : RT.anchor(text, x.text, [{p, text:quote}], RT.lineHunks)[0].a;
      if (at == null || x.text.slice(at, at + quote.length) !== quote) return {done:{state:'outofsync'}};
      if (!posted) { const m = await api(projectId, 'POST', `/thread/${threadId}/messages`, {content}); if (m.state !== 'ok') return {done:m}; posted = true; }
      return {op:[{c:quote, p:at, t:threadId}], result:{threadId}, after:readBack(j, docId)};
    });
    // the message exists but its place in the text does not: take it back
    if (r.state !== 'ok' && posted) { const j = await join(projectId).catch(() => null); if (j?.state === 'ok') { j.io.close(); const d = Object.keys(j.paths).find(id => j.paths[id] === file); if (d) await api(projectId, 'DELETE', `/doc/${d}/thread/${threadId}`).catch(() => {}); } }
    log(`review: new comment → ${r.state}`); return r;
  }

  return {go, page, socket, meta, review, watch, projectName, threadAction, accept, reject, comment, track, forget:() => csrf.clear()};
}

module.exports = {createOverleafWeb, rejectOps, newId, docPaths};
