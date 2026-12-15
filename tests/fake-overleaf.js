// A small stand-in for overleaf.com: project page, /threads, /ranges, comment and accept routes, and the real-time
// service (socket.io 0.9, xhr-polling) with joinProjectResponse, joinDoc, leaveDoc and applyOtUpdate (also tracked:
// meta.tc). S.edit(docId, op) changes a document like a colleague in the browser would. Used by overleaf-web.test.js
// and for end-to-end runs of the app (node tests/fake-overleaf.js <port>; CORTEX_OVERLEAF_WEB=http://127.0.0.1:<port>).
'use strict';
const http = require('http');
const enc = s => unescape(encodeURIComponent(s));
const P = '5f0000000000000000000001', ME = 'aa0000000000000000000001', ANNA = 'aa0000000000000000000002';
const D1 = 'dd0000000000000000000001', D2 = 'dd0000000000000000000002', D3 = 'dd0000000000000000000003';
const T = n => 'cc' + String(n).padStart(22, '0'), C = n => 'ee' + String(n).padStart(22, '0'), M = n => 'ff' + String(n).padStart(22, '0');

function defaults(){
  const main = '\\documentclass{article}\n\\begin{document}\nGrüße an äußere Wörter und neue Daten.\nDie Messung war gut.\n\\input{chapters/intro}\n\\end{document}\n';
  const intro = '\\section{Intro}\nErster Satz im Kapitel.\n';
  const at = (t, s) => t.indexOf(s);
  return {
    signedIn:true, csrf:'csrf-1', permission:'owner', otStage:0,
    docs:{
      [D1]:{path:'main.tex', text:main, v:7, comments:[{id:T(1), op:{c:'äußere Wörter', p:at(main, 'äußere Wörter'), t:T(1)}}, {id:T(2), op:{c:'Messung', p:at(main, 'Messung'), t:T(2)}}],
        changes:[{id:C(1), op:{i:'neue ', p:at(main, 'neue ')}, metadata:{user_id:ANNA, ts:'2026-12-01T10:00:00.000Z'}}, {id:C(2), op:{d:'sehr ', p:at(main, 'gut.')}, metadata:{user_id:ME, ts:'2026-12-02T10:00:00.000Z'}}]},
      [D2]:{path:'chapters/intro.tex', text:intro, v:3, comments:[], changes:[{id:C(3), op:{i:'Erster', p:at(intro, 'Erster')}, metadata:{user_id:ANNA, ts:'2026-12-03T10:00:00.000Z'}}, {id:C(4), op:{d:'Letzter', p:at(intro, 'Erster') + 6}, metadata:{user_id:ANNA, ts:'2026-12-03T10:00:00.000Z'}}]},
      [D3]:{path:'refs.bib', text:'', v:1, comments:[], changes:[]}
    },
    threads:{
      [T(1)]:{messages:[{id:M(1), content:'Bitte prüfen', timestamp:1764590000000, user_id:ANNA, user:{id:ANNA, first_name:'Anna', last_name:'Müller', email:'anna@example.org'}}, {id:M(2), content:'Mache ich', timestamp:1764593600000, user_id:ME, user:{id:ME, first_name:'Test', last_name:'User', email:'me@example.org'}}]},
      [T(2)]:{messages:[{id:M(3), content:'Erledigt?', timestamp:1764500000000, user_id:ANNA, user:{id:ANNA, first_name:'Anna', last_name:'Müller'}}], resolved:true, resolved_at:'2026-12-04T09:00:00.000Z', resolved_by_user_id:ME, resolved_by_user:{id:ME, first_name:'Test', last_name:'User'}}
    }
  };
}

function fakeOverleaf(o = {}){
  const S = {...defaults(), ...o, log:[], joins:0, faults:{}}, conns = new Map(); let nextSid = 1, mid = 100;
  const frame = L => L.length === 1 ? L[0] : L.map(p => `\ufffd${p.length}\ufffd${p}`).join('');
  const send = (c, p) => { c.q.push(p); if (c.res) { const r = c.res; c.res = null; clearTimeout(c.t); r.end(frame(c.q.splice(0))); } };
  const emit = (c, name, ...args) => send(c, '5:::' + JSON.stringify({name, args}));
  const tree = () => {
    const root = {name:'rootFolder', docs:[], folders:[], fileRefs:[]};
    for (const [id, d] of Object.entries(S.docs)) { const parts = d.path.split('/'), name = parts.pop(); let f = root; for (const p of parts) { let n = f.folders.find(x => x.name === p); if (!n) f.folders.push(n = {name:p, docs:[], folders:[]}); f = n; } f.docs.push({_id:id, name}); }
    return [root];
  };
  // what Overleaf's document-updater does with an update, as far as these tests need it. meta.tc = track changes:
  // insertions become insert changes (ids: the 18-character seed + a 6-digit counter), deleted text becomes a delete
  // change, except text that was itself a tracked insertion (it simply goes); u:true puts back a tracked deletion.
  function apply(d, op, meta = {}, user = ME){
    let t = d.text, n = 0; const tc = typeof meta.tc === 'string' ? meta.tc : '';
    const id = () => tc + (++n).toString(16).padStart(6, '0'), md = () => ({user_id:user, ts:new Date().toISOString()});
    for (const x of op) {
      if (x.i != null) {
        if (x.p > t.length) throw new Error('Insert out of range');
        t = t.slice(0, x.p) + x.i + t.slice(x.p); let used = false, into = null;
        for (const c of [...d.changes]) {
          if (c.op.d != null && c.op.p === x.p && x.u && !used && c.op.d.startsWith(x.i)) { used = true; c.op.d = c.op.d.slice(x.i.length); c.op.p += x.i.length; if (!c.op.d) d.changes.splice(d.changes.indexOf(c), 1); }
          else if (c.op.i != null && c.op.p < x.p && x.p <= c.op.p + c.op.i.length) { if (tc && c.metadata.user_id === user) { c.op.i = c.op.i.slice(0, x.p - c.op.p) + x.i + c.op.i.slice(x.p - c.op.p); into = c; } else if (x.p < c.op.p + c.op.i.length) { c.op.i = c.op.i.slice(0, x.p - c.op.p) + x.i + c.op.i.slice(x.p - c.op.p); into = c; } }
          else if (c.op.p >= x.p) c.op.p += x.i.length;
        }
        for (const c of d.comments) if (c.op.p >= x.p) c.op.p += x.i.length; else if (x.p < c.op.p + c.op.c.length) c.op.c = c.op.c.slice(0, x.p - c.op.p) + x.i + c.op.c.slice(x.p - c.op.p);
        if (tc && !used && !into) d.changes.push({id:id(), op:{i:x.i, p:x.p}, metadata:md()});
      } else if (x.d != null) {
        if (t.slice(x.p, x.p + x.d.length) !== x.d) throw new Error('Delete component \'' + x.d + '\' does not match');
        const p = x.p, L = x.d.length, e = p + L;
        t = t.slice(0, p) + t.slice(e);
        // characters that belong to a tracked insertion are not "real" text: they are not recorded as deleted
        const inIns = k => d.changes.some(c => c.op.i != null && k >= c.op.p && k < c.op.p + c.op.i.length);
        const real = [...x.d].map((ch, k) => tc && !inIns(p + k) ? ch : '');
        const marks = tc ? d.changes.filter(c => c.op.d != null && c.metadata.user_id === user && c.op.p >= p && c.op.p <= e) : [];
        for (const c of [...d.changes]) {
          if (c.op.i != null) {
            const a = Math.max(p, c.op.p), b = Math.min(e, c.op.p + c.op.i.length);
            if (b > a) c.op.i = c.op.i.slice(0, a - c.op.p) + c.op.i.slice(b - c.op.p);
            if (!c.op.i) { d.changes.splice(d.changes.indexOf(c), 1); continue; }
            c.op.p = c.op.p < p ? c.op.p : c.op.p >= e ? c.op.p - L : p;
          } else if (!marks.includes(c)) c.op.p = c.op.p >= e ? c.op.p - L : Math.min(c.op.p, p);
        }
        for (const c of d.comments) { const a = Math.max(p, c.op.p), b = Math.min(e, c.op.p + c.op.c.length); if (b > a) c.op.c = c.op.c.slice(0, a - c.op.p) + c.op.c.slice(b - c.op.p); c.op.p = c.op.p >= e ? c.op.p - L : Math.min(c.op.p, p); }
        if (tc) {
          // one deletion at p: own deletion markers inside the range and the deleted text, in text order
          let s2 = ''; for (let k = 0; k <= L; k++) { for (const c of marks) if (c.op.p - p === k) s2 += c.op.d; if (k < L) s2 += real[k]; }
          d.changes = d.changes.filter(c => !marks.includes(c));
          if (s2) d.changes.push({id:id(), op:{d:s2, p}, metadata:md()});
        } else d.changes = d.changes.filter(c => !(c.op.i != null && !c.op.i));
      } else { if (t.slice(x.p, x.p + x.c.length) !== x.c) throw new Error('Comment does not match'); d.comments.push({id:x.t, op:{c:x.c, p:x.p, t:x.t}}); }
    }
    d.changes.sort((a, b) => a.op.p - b.op.p);
    d.text = t; d.v++;
  }
  function event(c, id, {name, args}){
    S.log.push({rt:name, args}); S.pull?.();                            // pull / onText: link to a Git repository in end-to-end runs
    const ack = (...a) => send(c, `6:::${id}+${JSON.stringify(a)}`), d = S.docs[args[0]];
    if (name === 'joinDoc') {
      S.joins++;
      if (!d) return ack({message:'not authorized'});
      if (d.type === 'history-ot') return args[1]?.supportsHistoryOT ? ack(null, {content:d.text}, d.v, [], {}, 'history-ot') : ack({message:'client does not support history-ot'});
      const op = x => { const y = {...x}; if (args[1]?.encodeRanges) for (const k of ['c', 'i', 'd']) if (y[k]) y[k] = enc(y[k]); return y; };
      c.docs.add(args[0]);
      return ack(null, d.text.split('\n').map(enc), d.v, [], {comments:d.comments.map(x => ({...x, op:op(x.op)})), changes:d.changes.map(x => ({...x, op:op(x.op)}))}, 'sharejs-text-ot', {canSkipLeaveDoc:true});
    }
    if (name === 'leaveDoc') { c.docs.delete(args[0]); return ack(null); }
    if (name === 'applyOtUpdate') {
      if (!c.docs.has(args[0])) return ack({message:'not authorized'});
      const bad = Object.keys(args[1]).find(k => !['doc', 'op', 'v', 'meta', 'lastV', 'hash', 'dupIfSource'].includes(k)); if (bad) return ack({message:'Unrecognized key: ' + bad});
      const f = S.faults;
      if (f.otError) { f.otError--; ack(); emit(c, 'otUpdateError', 'Delete component does not match', {}); return send(c, '0::'); }
      if (args[1].v > d.v) { ack(); emit(c, 'otUpdateError', 'Version from the future', {}); return send(c, '0::'); }
      if (args[1].v < d.v && !S.transform) { ack(); emit(c, 'otUpdateError', 'Delete component does not match', {}); return send(c, '0::'); }   // no OT here: an old version is refused
      try { const t0 = d.text; apply(d, args[1].op, args[1].meta, ME); if (d.text !== t0) S.onText?.(); } catch(e) { ack(); emit(c, 'otUpdateError', e.message, {}); return send(c, '0::'); }
      if (f.lost) { f.lost--; return send(c, '0::'); }                       // applied, but the connection breaks first
      ack(); return emit(c, 'otUpdateApplied', {v:args[1].v, doc:args[0]});
    }
    ack({message:'unexpected ' + name});
  }
  const server = http.createServer((req, res) => {
    if (S.down) return req.socket.destroy();
    let body = ''; req.setEncoding('utf8'); req.on('data', x => body += x); req.on('end', () => {
      const u = new URL(req.url, 'http://x'), p = u.pathname, json = (code, x) => { res.writeHead(code, {'Content-Type':'application/json'}); res.end(x === undefined ? '' : JSON.stringify(x)); };
      let m;
      if ((m = /^\/socket\.io\/1\/$/.exec(p))) { const sid = 'sid' + nextSid++, c = {q:[], docs:new Set()}; conns.set(sid, c); send(c, '1::'); send(c, '2::'); if (S.reject) emit(c, 'connectionRejected', {message:'not authorized'}); else emit(c, 'joinProjectResponse', {publicId:'P.' + sid, permissionsLevel:S.permission, protocolVersion:2, project:{_id:P, name:'Fake', rootFolder:tree(), trackChangesState:{[ME]:true}, features:{trackChanges:true}, owner:{_id:ME, first_name:'Test', last_name:'User', email:'me@example.org'}, members:[{_id:ANNA, first_name:'Anna', last_name:'Müller', email:'anna@example.org'}]}}); return res.end(`${sid}:60:60:websocket,xhr-polling`); }
      if ((m = /^\/socket\.io\/1\/xhr-polling\/(\w+)$/.exec(p))) {
        const c = conns.get(m[1]); if (!c) return res.end('7:::1+0');
        if (u.searchParams.has('disconnect')) { conns.delete(m[1]); return res.end(''); }
        if (req.method === 'POST') { res.end('1'); const x = /^5:(\d+)\+::([\s\S]*)$/.exec(body); if (x) { if (/[^\x00-\x7f]/.test(body)) S.log.push({nonAscii:true}); event(c, x[1], JSON.parse(x[2])); } else S.log.push({rt:'raw', body}); return; }
        if (c.q.length) return res.end(frame(c.q.splice(0)));
        c.res = res; c.t = setTimeout(() => { c.res = null; res.end('8::'); }, 20000); return;
      }
      if (p === '/login' || !S.signedIn) { if (p !== '/login') { res.writeHead(302, {Location:'/login'}); return res.end(); } res.writeHead(200, {'Content-Type':'text/html'}); return res.end('<html><meta name="ol-csrfToken" content="x">login</html>'); }
      if (/^\/project(\/[0-9a-f]{24})?$/.test(p) && req.method === 'GET') { if (p !== '/project' && !p.endsWith(P)) { res.writeHead(404); return res.end(`<meta name="ol-user_id" content="${ME}">`); } res.writeHead(200, {'Content-Type':'text/html'}); return res.end(`<html><meta name="ol-csrfToken" content="${S.csrf}"><meta name="ol-user_id" content="${ME}"><meta name="ol-usersEmail" content="me@example.org"><meta name="ol-wsUrl" content="/socket.io"><meta name="ol-otMigrationStage" data-type="json" content="${S.otStage}"></html>`); }
      const base = '/project/' + P; if (!p.startsWith(base)) return json(404);
      const r = p.slice(base.length), b = body ? JSON.parse(body) : null;
      S.log.push({http:req.method + ' ' + r, body:b, csrf:req.headers['x-csrf-token'] || ''});
      if (S.faults.http) { const c = S.faults.http; return json(c, {}); }
      if (req.method !== 'GET' && req.headers['x-csrf-token'] !== S.csrf) return json(403, {});
      if (r === '/threads') return json(200, S.badFormat ? [] : S.threads);
      if (r === '/ranges') return json(200, Object.entries(S.docs).map(([id, d]) => ({id, ranges:{comments:d.comments, changes:d.changes}})));
      if (req.method === 'POST' && (m = /^\/thread\/(\w+)\/messages$/.exec(r))) { (S.threads[m[1]] = S.threads[m[1]] || {messages:[]}).messages.push({id:M(++mid), content:b.content, timestamp:Date.now(), user_id:ME, user:{id:ME, first_name:'Test', last_name:'User'}}); return json(204); }
      if (req.method === 'POST' && (m = /^\/thread\/(\w+)\/messages\/(\w+)\/edit$/.exec(r))) { S.threads[m[1]].messages.find(x => x.id === m[2]).content = b.content; return json(204); }
      if (req.method === 'DELETE' && (m = /^\/thread\/(\w+)\/own-messages\/(\w+)$/.exec(r))) { const t = S.threads[m[1]]; t.messages = t.messages.filter(x => x.id !== m[2]); return json(204); }
      if (req.method === 'POST' && (m = /^\/doc\/(\w+)\/thread\/(\w+)\/(resolve|reopen)$/.exec(r))) { const t = S.threads[m[2]]; if (m[3] === 'resolve') Object.assign(t, {resolved:true, resolved_at:new Date().toISOString(), resolved_by_user_id:ME}); else { delete t.resolved; delete t.resolved_at; } return json(204); }
      if (req.method === 'DELETE' && (m = /^\/doc\/(\w+)\/thread\/(\w+)$/.exec(r))) { delete S.threads[m[2]]; const d = S.docs[m[1]]; d.comments = d.comments.filter(c => c.id !== m[2]); return json(204); }
      if (req.method === 'POST' && (m = /^\/doc\/(\w+)\/changes\/accept$/.exec(r))) { const d = S.docs[m[1]]; d.changes = d.changes.filter(c => !b.change_ids.includes(c.id)); return json(204); }
      if (req.method === 'POST' && r === '/track_changes') { json(204); for (const c of conns.values()) emit(c, 'toggle-track-changes', b.on_for); return; }
      json(404);
    });
  });
  // a colleague edits in the Overleaf editor (untracked unless meta.tc is given)
  S.edit = (docId, op, meta, user = ANNA) => { apply(S.docs[docId], op, meta, user); S.onText?.(); };
  return {S, server, listen:port => new Promise(r => server.listen(port || 0, '127.0.0.1', () => r('http://127.0.0.1:' + server.address().port))), close:() => { server.closeAllConnections?.(); server.close(); }};
}
module.exports = {fakeOverleaf, ids:{P, ME, ANNA, D1, D2, D3, T, C, M}};
if (require.main === module) { const f = fakeOverleaf(); f.listen(+process.argv[2] || 4599).then(u => console.log('fake overleaf on ' + u)); }
