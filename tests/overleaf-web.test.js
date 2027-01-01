// Cortex – headless tests of electron/overleaf-web.js against a local stand-in (fake-overleaf.js).
// Run: node --test tests/overleaf-web.test.js
'use strict';
const test = require('node:test'), assert = require('node:assert');
const {createOverleafWeb, rejectOps, newId, docPaths} = require('../electron/overleaf-web.js');
const {fakeOverleaf, ids} = require('./fake-overleaf.js');
const {P, ME, ANNA, D1, D2, T, C, M} = ids;

async function setup(t, o){
  const f = fakeOverleaf(o), site = await f.listen(), lines = [];
  const web = createOverleafWeb({fetch:(u, i) => fetch(u, i), site, log:l => lines.push(l), ackTimeout:3000});
  t.after(() => f.close());
  return {S:f.S, web, lines, http:() => f.S.log.filter(x => x.http), rt:n => f.S.log.filter(x => x.rt === n)};
}

test('review: threads, comments and changes with file, position, author and time (umlauts intact)', async t => {
  const {web, S, lines} = await setup(t), r = await web.review(P);
  assert.equal(r.state, 'ok'); assert.equal(r.userId, ME); assert.equal(r.permission, 'owner');
  assert.deepEqual(Object.keys(r.files).sort(), ['chapters/intro.tex', 'main.tex']);
  const m = r.files['main.tex']; assert.equal(m.docId, D1); assert.equal(m.text, S.docs[D1].text);
  for (const c of m.comments) assert.equal(m.text.substr(c.p, c.text.length), c.text);
  assert.deepEqual(m.comments.map(c => c.text), ['äußere Wörter', 'Messung']);
  assert.deepEqual(m.changes.map(c => [c.kind, c.text, c.author]), [['ins', 'neue ', 'Anna Müller'], ['del', 'sehr ', 'Test User']]);
  assert.equal(m.changes[0].ts, Date.parse('2026-12-01T10:00:00Z'));
  assert.equal(r.threads[T(1)].messages.length, 2); assert.equal(r.threads[T(1)].messages[0].author, 'Anna Müller'); assert.equal(r.threads[T(1)].resolved, false);
  assert.equal(r.threads[T(2)].resolved, true); assert.equal(r.threads[T(2)].resolvedBy, 'Test User');
  assert.ok(!/prüfen|Messung|me@example/.test(lines.join('\n')), 'the log holds no contents');
});
test('review: not signed in, no access, refused connection, unknown formats', async t => {
  let x = await setup(t, {signedIn:false}); assert.deepEqual(await x.web.review(P), {state:'notsignedin'});
  x = await setup(t); assert.equal((await x.web.review('5f0000000000000000000009')).code, 'noaccess'); assert.equal((await x.web.review('../x')).state, 'failed');
  x = await setup(t, {reject:true}); await assert.rejects(x.web.review(P), /refused the connection/);
  x = await setup(t, {badFormat:true}); assert.equal((await x.web.review(P)).code, 'unsupported');
  x = await setup(t, {otStage:1}); assert.equal((await x.web.review(P)).code, 'unsupported');
});
test('review: a document in the newer format is shown read-only from /ranges', async t => {
  const x = await setup(t); x.S.docs[D1].type = 'history-ot'; const r = await x.web.review(P);
  assert.equal(r.files['main.tex'].readonly, true); assert.equal(r.files['main.tex'].text, null); assert.equal(r.files['main.tex'].comments.length, 2); assert.equal(r.files['chapters/intro.tex'].readonly, false);
});
test('thread actions: request shape, CSRF header, fresh threads', async t => {
  const x = await setup(t), {web, S} = x;
  const go = async (o, want, body) => { S.log.length = 0; const r = await web.threadAction(P, o); assert.equal(r.state, 'ok', JSON.stringify(r)); const q = x.http()[0]; assert.equal(q.http, want); assert.equal(q.csrf, 'csrf-1'); if (body) assert.deepEqual(q.body, body); return r; };
  let r = await go({action:'reply', threadId:T(1), content:'Fertig ✓'}, `POST /thread/${T(1)}/messages`, {content:'Fertig ✓'}); assert.equal(r.threads[T(1)].messages[2].content, 'Fertig ✓');
  r = await go({action:'edit', threadId:T(1), messageId:M(2), content:'Neu'}, `POST /thread/${T(1)}/messages/${M(2)}/edit`, {content:'Neu'}); assert.equal(r.threads[T(1)].messages[1].content, 'Neu');
  r = await go({action:'deleteMessage', threadId:T(1), messageId:M(2)}, `DELETE /thread/${T(1)}/own-messages/${M(2)}`); assert.equal(r.threads[T(1)].messages.length, 2);
  r = await go({action:'resolve', threadId:T(1), docId:D1}, `POST /doc/${D1}/thread/${T(1)}/resolve`); assert.equal(r.threads[T(1)].resolved, true);
  r = await go({action:'reopen', threadId:T(1), docId:D1}, `POST /doc/${D1}/thread/${T(1)}/reopen`); assert.equal(r.threads[T(1)].resolved, false);
  r = await go({action:'deleteThread', threadId:T(1), docId:D1}, `DELETE /doc/${D1}/thread/${T(1)}`); assert.ok(!r.threads[T(1)]);
});
test('thread actions: invalid input never reaches the server; expired CSRF is renewed; errors are states', async t => {
  const x = await setup(t), {web, S} = x;
  for (const o of [{action:'constructor', threadId:T(1)}, {action:'reply', threadId:'../../x', content:'a'}, {action:'resolve', threadId:T(1)}, {action:'reply', threadId:T(1), content:'  '}, {action:'edit', threadId:T(1), messageId:'1', content:'a'}]) assert.equal((await web.threadAction(P, o)).state, 'failed');
  assert.equal(S.log.length, 0);
  await web.threadAction(P, {action:'reply', threadId:T(1), content:'a'}); S.csrf = 'csrf-2';
  assert.equal((await web.threadAction(P, {action:'reply', threadId:T(1), content:'b'})).state, 'ok'); assert.equal(S.threads[T(1)].messages.length, 4);
  S.faults.http = 500; assert.match((await web.threadAction(P, {action:'resolve', threadId:T(1), docId:D1})).detail, /500/);
  S.faults.http = 401; assert.equal((await web.threadAction(P, {action:'resolve', threadId:T(1), docId:D1})).state, 'notsignedin');
});
test('accept: request shape, text unchanged', async t => {
  const x = await setup(t), before = x.S.docs[D1].text;
  assert.equal((await x.web.accept(P, D1, [C(1), C(2)])).state, 'ok');
  const q = x.http()[0]; assert.equal(q.http, `POST /doc/${D1}/changes/accept`); assert.deepEqual(q.body, {change_ids:[C(1), C(2)]}); assert.equal(q.csrf, 'csrf-1');
  assert.equal(x.S.docs[D1].text, before); assert.equal(x.S.docs[D1].changes.length, 0);
  assert.equal((await x.web.accept(P, D1, [])).state, 'failed'); assert.equal((await x.web.accept(P, D1, ['x'])).state, 'failed');
});
test('reject: insertion and deletion; a replaced word comes back exactly', async t => {
  const x = await setup(t), {S, web} = x;
  let r = await web.reject(P, D1, [C(1)]); assert.equal(r.state, 'ok', r.detail); assert.equal(r.text, S.docs[D1].text); assert.ok(S.docs[D1].text.includes('Wörter und Daten.')); assert.equal(S.docs[D1].changes.length, 1);
  r = await web.reject(P, D1, [C(2)]); assert.ok(S.docs[D1].text.includes('Die Messung war sehr gut.')); assert.equal(S.docs[D1].changes.length, 0); assert.equal(r.text, S.docs[D1].text);
  r = await web.reject(P, D2, [C(3), C(4)]); assert.ok(S.docs[D2].text.includes('\nLetzter Satz im Kapitel.')); assert.equal(S.docs[D2].changes.length, 0); assert.equal(r.n, 2);
  const u = x.rt('applyOtUpdate')[0].args[1]; assert.deepEqual(Object.keys(u).sort(), ['doc', 'op', 'v']); assert.equal(u.v, 7);
});
test('reject: refused update → one retry after reading again; lost answer → never sent twice', async t => {
  let x = await setup(t); x.S.faults.otError = 1; assert.equal((await x.web.reject(P, D1, [C(1)])).state, 'ok'); assert.equal(x.rt('applyOtUpdate').length, 2); assert.equal(x.rt('joinDoc').length, 2);
  x = await setup(t); x.S.faults.otError = 9; const b = x.S.docs[D1].text, r = await x.web.reject(P, D1, [C(1)]); assert.equal(r.state, 'failed'); assert.equal(x.rt('applyOtUpdate').length, 2); assert.equal(x.S.docs[D1].text, b);
  x = await setup(t); x.S.faults.lost = 1; const q = await x.web.reject(P, D1, [C(2)]); assert.equal(q.state, 'ok'); assert.equal(x.rt('applyOtUpdate').length, 1); assert.equal(x.S.docs[D1].text.split('sehr ').length, 2); assert.equal(q.text, x.S.docs[D1].text);
});
test('reject: read-only and review members, vanished changes, newer document format', async t => {
  for (const permission of ['readOnly', 'review']) { const x = await setup(t, {permission}); assert.equal((await x.web.reject(P, D1, [C(1)])).code, 'noaccess'); assert.equal(x.rt('applyOtUpdate').length, 0); }
  const x = await setup(t); assert.equal((await x.web.reject(P, D1, [C(99)])).code, 'gone'); x.S.docs[D1].type = 'history-ot'; assert.equal((await x.web.reject(P, D1, [C(1)])).code, 'unsupported'); assert.equal(x.rt('applyOtUpdate').length, 0);
});
test('new comment: exactly at the selected text; found again when Overleaf\'s text moved a little, else refused', async t => {
  const x = await setup(t), {S, web} = x, text = S.docs[D1].text, p = text.indexOf('Grüße');
  const r = await web.comment(P, {file:'main.tex', text, p, quote:'Grüße', content:'Schöner Anfang'}); assert.equal(r.state, 'ok', r.detail);
  const c = S.docs[D1].comments.find(c => c.id === r.threadId); assert.deepEqual(c.op, {c:'Grüße', p, t:r.threadId}); assert.equal(S.threads[r.threadId].messages[0].content, 'Schöner Anfang'); assert.equal(S.docs[D1].text, text);
  assert.ok(!S.log.some(l => l.nonAscii), 'packets are plain ASCII');
  // the local text has one more line in front (not uploaded yet): the comment lands on the same words on Overleaf
  const q = text.indexOf('Messung'), moved = await web.comment(P, {file:'main.tex', text:'% neu\n' + text, p:q + 6, quote:'Messung', content:'b'});
  assert.equal(moved.state, 'ok'); assert.equal(S.docs[D1].comments.find(c => c.id === moved.threadId).op.p, q);
  assert.equal(moved.file.docId, D1); assert.ok(moved.file.comments.some(c => c.threadId === moved.threadId && c.p === q), 'the new ranges come back');
  const n = Object.keys(S.threads).length, other = text.replace('Grüße', 'Hallo');
  assert.equal((await web.comment(P, {file:'main.tex', text:other, p:other.indexOf('Hallo'), quote:'Hallo', content:'a'})).state, 'outofsync');
  assert.equal((await web.comment(P, {file:'nope.tex', text, p, quote:'Grüße', content:'a'})).code, 'gone');
  assert.equal((await web.comment(P, {file:'main.tex', text, p:p + 1, quote:'Grüße', content:'a'})).state, 'failed');
  assert.equal(Object.keys(S.threads).length, n, 'no message without a place in the text');
});
test('new comment: failure takes the message back; a lost answer does not create a second one', async t => {
  let x = await setup(t), text = x.S.docs[D1].text, o = {file:'main.tex', text, p:text.indexOf('gut'), quote:'gut', content:'?'};
  x.S.faults.otError = 9; assert.equal((await x.web.comment(P, o)).state, 'failed'); assert.equal(Object.keys(x.S.threads).length, 2);
  x = await setup(t); x.S.faults.lost = 1; const r = await x.web.comment(P, o); assert.equal(r.state, 'ok'); assert.equal(Object.keys(x.S.threads).length, 3); assert.equal(x.S.threads[r.threadId].messages.length, 1); assert.equal(x.S.docs[D1].comments.length, 3);
});
test('helpers: rejectOps order, ids, folder paths', () => {
  const t = 'foo quux baz', r = rejectOps(t, [{op:{i:'quux', p:4}}, {op:{d:'bar', p:8}}]); assert.equal(r.text, 'foo bar baz');
  assert.equal(rejectOps('ab', [{op:{d:'1', p:1}}, {op:{d:'2', p:1}}, {op:{i:'b', p:1}}]).text, 'a12');
  assert.equal(rejectOps('abc', [{op:{i:'x', p:1}}]), null);
  assert.match(newId(), /^[0-9a-f]{24}$/);
  assert.deepEqual(docPaths([{docs:[{_id:'1', name:'a.tex'}], folders:[{name:'k', docs:[{_id:'2', name:'b.tex'}], folders:[]}]}]), {1:'a.tex', 2:'k/b.tex'});
});
test('rejectOps: rejecting every change of randomly edited texts restores the original', () => {
  let seed = 7; const rnd = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n, word = () => Array.from({length:1 + rnd(4)}, () => 'abc ü'[rnd(5)]).join('');
  for (let k = 0; k < 3000; k++) {
    // original = kept pieces and deleted pieces; current = kept pieces and inserted pieces
    let orig = '', cur = ''; const L = [];
    for (let i = 0; i < 1 + rnd(7); i++) {
      const what = rnd(3), w = word();
      if (what === 0) { orig += w; cur += w; } else if (what === 1) { orig += w; L.push({op:{d:w, p:cur.length}}); } else { L.push({op:{i:w, p:cur.length}}); cur += w; }
    }
    assert.equal(rejectOps(cur, L).text, orig, JSON.stringify({cur, L}));
  }
});

/* ---------------- Review mode: own edits as tracked changes ---------------- */
const updates = x => x.rt('applyOtUpdate').map(l => l.args[1]);
test('track: an insertion arrives as a tracked change with an id from the seed, and the new ranges come back', async t => {
  const x = await setup(t), {S, web} = x, base = S.docs[D1].text, text = base.replace('Die Messung', 'Die zweite Messung');
  const r = await web.track(P, {file:'main.tex', base, text});
  assert.equal(r.state, 'ok', r.detail); assert.equal(r.sent, 1); assert.equal(S.docs[D1].text, text);
  const u = updates(x)[0]; assert.match(u.meta.tc, /^[0-9a-f]{18}$/); assert.deepEqual(u.op, [{p:base.indexOf('Messung'), i:'zweite '}]);
  const ch = S.docs[D1].changes.find(c => c.op.i === 'zweite '); assert.equal(ch.id, u.meta.tc + '000001'); assert.equal(ch.metadata.user_id, ME);
  assert.ok(r.file.changes.some(c => c.id === ch.id && c.kind === 'ins' && c.userId === ME && c.author === 'Test User' && r.file.text.substr(c.p, 7) === 'zweite '));
  assert.equal(r.file.text, text); assert.equal(r.userId, ME);
  assert.ok(!S.log.some(l => l.nonAscii), 'plain ASCII'); assert.ok(!/zweite|Messung/.test(x.lines.join('\n')), 'no text in the log');
  assert.deepEqual(await web.track(P, {file:'main.tex', base:text, text}), {state:'ok', sent:0, conflicts:0}, 'nothing to send');
});
test('track: deletions, deleting your own suggestion, and undo of a deletion (u:true)', async t => {
  const x = await setup(t), {S, web} = x, t0 = S.docs[D1].text;
  // delete a word: a tracked deletion, the text is gone from the document
  const t1 = t0.replace('Die Messung', 'Die');
  assert.equal((await web.track(P, {file:'main.tex', base:t0, text:t1})).state, 'ok');
  const del = S.docs[D1].changes.find(c => c.op.d === ' Messung' || c.op.d === 'Messung ' ); assert.ok(del, JSON.stringify(S.docs[D1].changes)); assert.equal(S.docs[D1].text, t1);
  // undo: the same text comes back at the same place → the deletion disappears, no insertion is recorded
  assert.equal((await web.track(P, {file:'main.tex', base:t1, text:t0})).state, 'ok');
  assert.equal(S.docs[D1].text, t0); assert.ok(!S.docs[D1].changes.some(c => c.op.d && /Messung/.test(c.op.d)), 'deletion gone'); assert.ok(!S.docs[D1].changes.some(c => c.op.i && /Messung/.test(c.op.i)), 'no insertion');
  assert.equal(updates(x)[1].op[0].u, true);
  // type a word and remove it again: the suggestion simply disappears (no deletion of text that was never accepted)
  const t2 = t0.replace('Daten', 'Daten heute'); await web.track(P, {file:'main.tex', base:t0, text:t2});
  const n = S.docs[D1].changes.length; await web.track(P, {file:'main.tex', base:t2, text:t0});
  assert.equal(S.docs[D1].text, t0); assert.equal(S.docs[D1].changes.length, n - 1); assert.ok(!S.docs[D1].changes.some(c => /heute/.test(c.op.i || c.op.d || '')));
});
test('track: a colleague changed the document meanwhile – both edits stay, only yours is sent', async t => {
  const x = await setup(t), {S, web} = x, base = S.docs[D1].text, mine = base.replace('Die Messung', 'Die erste Messung');
  S.edit(D1, [{p:base.indexOf('\\end{document}'), i:'Anhang.\n'}]);                     // Anna, untracked, in the browser
  const r = await web.track(P, {file:'main.tex', base, text:mine});
  assert.equal(r.state, 'ok'); assert.equal(r.conflicts, 0);
  assert.equal(S.docs[D1].text, mine.replace('\\end{document}', 'Anhang.\n\\end{document}'));
  assert.deepEqual(updates(x)[0].op.map(o => o.i), ['erste ']);
});
test('track: a lost answer is never sent twice; a refused update is retried after reading again', async t => {
  let x = await setup(t), base = x.S.docs[D1].text, text = base.replace('gut.', 'gut. Sehr gut.');
  x.S.faults.lost = 1; let r = await x.web.track(P, {file:'main.tex', base, text});
  assert.equal(r.state, 'ok'); assert.equal(updates(x).length, 1); assert.equal(x.S.docs[D1].text.split('Sehr gut.').length, 2);
  x = await setup(t); base = x.S.docs[D1].text; text = base + '% Ende\n';
  x.S.faults.otError = 1; r = await x.web.track(P, {file:'main.tex', base, text}); assert.equal(r.state, 'ok'); assert.equal(updates(x).length, 2); assert.equal(x.S.docs[D1].text, text);
  x = await setup(t); base = x.S.docs[D1].text; x.S.faults.otError = 9; r = await x.web.track(P, {file:'main.tex', base, text:base + 'x'});
  assert.equal(r.state, 'failed'); assert.equal(x.S.docs[D1].text, base); assert.equal(updates(x).length, 2);
});
test('track: read-only refused, reviewers may suggest, not signed in, unknown file, invalid input', async t => {
  let x = await setup(t, {permission:'readOnly'}), base = x.S.docs[D1].text;
  assert.equal((await x.web.track(P, {file:'main.tex', base, text:base + 'x'})).code, 'noaccess'); assert.equal(updates(x).length, 0);
  x = await setup(t, {permission:'review'}); assert.equal((await x.web.track(P, {file:'main.tex', base, text:base + 'x'})).state, 'ok'); assert.ok(x.S.docs[D1].changes.some(c => c.op.i === 'x'));
  x = await setup(t, {signedIn:false}); assert.deepEqual(await x.web.track(P, {file:'main.tex', base, text:base + 'x'}), {state:'notsignedin'});
  x = await setup(t); assert.equal((await x.web.track(P, {file:'neu.tex', base:'', text:'x'})).code, 'gone');
  assert.equal((await x.web.track('nope', {file:'main.tex', base, text:base + 'x'})).state, 'failed'); assert.equal((await x.web.track(P, {file:'main.tex', base:1, text:''})).state, 'failed');
});
test('watch: same fingerprint while nothing changes, a new one for comments and tracked changes, no real-time connection', async t => {
  const {web, S, rt} = await setup(t), r = await web.review(P); S.log.length = 0; const a = await web.watch(P);
  assert.equal(a.state, 'ok'); assert.equal(a.sig, r.sig); assert.equal(rt('joinDoc').length, 0);
  S.threads[T(1)].messages.push({id:M(40), content:'Neu', timestamp:1764600000000, user_id:ANNA}); const b = await web.watch(P); assert.notEqual(b.sig, a.sig);
  S.docs[D1].changes.pop(); assert.notEqual((await web.watch(P)).sig, b.sig);
  assert.equal((await web.watch('../x')).state, 'failed'); S.signedIn = false; assert.equal((await web.watch(P)).state, 'notsignedin');
});
test('projectName: the name of the project, or a state that says why not', async t => {
  const {web, S} = await setup(t); assert.deepEqual(await web.projectName(P), {state:'ok', name:'Fake'});
  assert.equal((await web.projectName('5f0000000000000000000009')).state, 'failed'); S.signedIn = false; web.forget(); assert.equal((await web.projectName(P)).state, 'notsignedin');
});
