// Tests for electron/overleaf.js – fully offline: a local bare repository plays the Overleaf project,
// a second plain clone plays the colleague. Run: node --test tests/overleaf.test.js
'use strict';
const test = require('node:test'), assert = require('node:assert/strict');
const fs = require('fs'), fsp = require('fs/promises'), path = require('path'), os = require('os'), cp = require('child_process');
const {pathToFileURL} = require('url');
const {createOverleaf, fileTokenStore, parseProjectRef, classify} = require('../electron/overleaf.js');

const ID = '0123456789abcdef01234567';
const TOKEN = 'olp_SECRETtoken1234567890';
const g = (cwd, ...args) => cp.execFileSync('git', ['-c', 'core.autocrlf=false', ...args], {cwd, encoding:'utf8', env:{...process.env, GIT_AUTHOR_NAME:'Kollege', GIT_AUTHOR_EMAIL:'k@x', GIT_COMMITTER_NAME:'Kollege', GIT_COMMITTER_EMAIL:'k@x'}});
const read = (...p) => fs.readFileSync(path.join(...p), 'utf8');
const write = (f, s) => { fs.mkdirSync(path.dirname(f), {recursive:true}); fs.writeFileSync(f, s); };

// fresh world per test: remote (bare, branch master) + colleague clone + Cortex module
async function world(t, opts = {}){
  const root = await fsp.mkdtemp(path.join(os.tmpdir(), 'cortex-ol-'));
  t.after(() => fsp.rm(root, {recursive:true, force:true}).catch(() => {}));
  const remotes = path.join(root, 'remotes'), bare = path.join(remotes, ID);
  fs.mkdirSync(bare, {recursive:true});
  g(bare, 'init', '-q', '--bare', '-b', 'master');
  const seed = path.join(root, 'seed'); fs.mkdirSync(seed);
  g(seed, 'init', '-q', '-b', 'master');
  write(path.join(seed, 'main.tex'), 'line 1\nline 2\nline 3\n');
  write(path.join(seed, 'chapters', 'intro.tex'), 'Intro\n');
  fs.writeFileSync(path.join(seed, 'logo.png'), Buffer.from([0x89, 0x50, 0x4e, 0x47, 0, 1, 2, 3]));
  g(seed, 'add', '-A'); g(seed, 'commit', '-q', '-m', 'seed'); g(seed, 'push', '-q', bare, 'master');
  const colleague = path.join(root, 'colleague'); g(root, 'clone', '-q', bare, colleague);
  let token = 'token' in opts ? opts.token : TOKEN;
  const logs = [];
  const ol = createOverleaf({baseUrl:opts.baseUrl || pathToFileURL(remotes).href, tokenStore:{get:async () => token}, userName:'Ich', log:l => logs.push(l), beforePush:opts.beforePush});
  const local = path.join(root, 'local', 'Projekt');
  const colleagueEdit = (file, text, msg = 'edit') => { g(colleague, 'pull', '-q', '--no-rebase'); write(path.join(colleague, file), text); g(colleague, 'add', '-A'); g(colleague, 'commit', '-q', '-m', msg); g(colleague, 'push', '-q'); };
  const remoteFile = file => { g(colleague, 'pull', '-q', '--no-rebase'); return read(colleague, file); };
  return {root, bare, colleague, ol, local, logs, colleagueEdit, remoteFile, setToken:v => { token = v; }};
}

test('parseProjectRef accepts IDs and links, rejects garbage', () => {
  assert.equal(parseProjectRef(ID), ID);
  assert.equal(parseProjectRef('https://www.overleaf.com/project/' + ID.toUpperCase()), ID);
  assert.equal(parseProjectRef(`https://git.overleaf.com/${ID}`), ID);
  assert.equal(parseProjectRef(`https://git:${TOKEN}@git.overleaf.com/${ID}`), ID);
  assert.equal(parseProjectRef(`  https://www.overleaf.com/project/${ID}?foo=1 `), ID);
  for (const bad of ['', 'hello', 'https://example.com/project/123', '0123'.repeat(5)]) assert.throws(() => parseProjectRef(bad), {code:'badref'});
});

test('classify maps git messages to user-facing codes', () => {
  assert.equal(classify("fatal: Authentication failed for 'https://git.overleaf.com/x/'"), 'auth');
  assert.equal(classify('fatal: unable to access ...: The requested URL returned error: 403'), 'auth');
  assert.equal(classify('fatal: repository not found'), 'notfound');
  assert.equal(classify('fatal: unable to access: Could not resolve host: git.overleaf.com'), 'offline');
  assert.equal(classify(' ! [rejected]        HEAD -> master (fetch first)'), 'rejected');
  assert.equal(classify('remote: error: File x.pdf is too large'), 'toolarge');
});

test('clone: files arrive, Cortex files are excluded, no token on disk, no temp folder left', async t => {
  const w = await world(t);
  const r = await w.ol.clone({ref:'https://www.overleaf.com/project/' + ID, dir:w.local});
  assert.equal(r.projectId, ID);
  assert.equal(read(w.local, 'main.tex'), 'line 1\nline 2\nline 3\n');
  const ex = read(w.local, '.git', 'info', 'exclude');
  for (const x of ['build/', '.cortex.json']) assert.ok(ex.includes(x), 'exclude has ' + x);
  assert.ok(!read(w.local, '.git', 'config').includes(TOKEN), 'token not in git config');
  assert.ok(!fs.readdirSync(path.dirname(w.local)).some(n => n.includes('.cortex-clone-')), 'temp folder removed');
  assert.equal(g(w.local, 'config', 'core.autocrlf').trim(), 'false');
});

test('clone refuses a non-empty folder and leaves it untouched', async t => {
  const w = await world(t);
  write(path.join(w.local, 'mine.txt'), 'keep me');
  await assert.rejects(w.ol.clone({ref:ID, dir:w.local}), {code:'exists'});
  assert.deepEqual(fs.readdirSync(w.local), ['mine.txt']);
  assert.equal(read(w.local, 'mine.txt'), 'keep me');
});

test('clone into an existing empty folder works', async t => {
  const w = await world(t);
  fs.mkdirSync(w.local, {recursive:true});
  await w.ol.clone({ref:ID, dir:w.local});
  assert.ok(fs.existsSync(path.join(w.local, 'main.tex')));
});

test('without a token nothing happens and the message says what to do', async t => {
  const w = await world(t, {token:null});
  await assert.rejects(w.ol.clone({ref:ID, dir:w.local}), e => e.code === 'notoken' && /Git token/.test(e.message));
  assert.ok(!fs.existsSync(w.local));
});

test('sync without changes is a no-op', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  const r = await w.ol.sync({dir:w.local});
  assert.deepEqual([r.state, r.committed, r.pushed, r.changed.length], ['ok', 0, 0, 0]);
});

test('local edits reach Overleaf; build/ and .cortex.json never do', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  write(path.join(w.local, 'main.tex'), 'line 1\nline 2 – meine Änderung\nline 3\n');
  write(path.join(w.local, 'build', 'main.pdf'), 'pdf');
  write(path.join(w.local, '.cortex.json'), '{"main":"main.tex"}');
  write(path.join(w.local, 'neu.tex'), 'neu\n');
  const r = await w.ol.sync({dir:w.local});
  assert.equal(r.state, 'ok'); assert.equal(r.pushed, 1);
  assert.equal(w.remoteFile('main.tex'), 'line 1\nline 2 – meine Änderung\nline 3\n');
  assert.ok(fs.existsSync(path.join(w.colleague, 'neu.tex')));
  assert.ok(!fs.existsSync(path.join(w.colleague, 'build')));
  assert.ok(!fs.existsSync(path.join(w.colleague, '.cortex.json')));
  assert.ok(fs.existsSync(path.join(w.local, '.cortex.json')), 'local Cortex file stays');
});

test('colleague edits and my edits in different places are merged and pushed', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  w.colleagueEdit('chapters/intro.tex', 'Intro vom Kollegen\n');
  write(path.join(w.local, 'main.tex'), 'line 1 mine\nline 2\nline 3\n');
  const r = await w.ol.sync({dir:w.local});
  assert.equal(r.state, 'ok');
  assert.deepEqual(r.changed, ['chapters/intro.tex'], 'reports files changed by the colleague');
  assert.equal(read(w.local, 'chapters', 'intro.tex'), 'Intro vom Kollegen\n');
  assert.equal(w.remoteFile('main.tex'), 'line 1 mine\nline 2\nline 3\n');
});

test('same file, different lines: merged automatically', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  w.colleagueEdit('main.tex', 'line 1\nline 2\nline 3 colleague\n');
  write(path.join(w.local, 'main.tex'), 'line 1 mine\nline 2\nline 3\n');
  assert.equal((await w.ol.sync({dir:w.local})).state, 'ok');
  assert.equal(read(w.local, 'main.tex'), 'line 1 mine\nline 2\nline 3 colleague\n');
  assert.equal(w.remoteFile('main.tex'), 'line 1 mine\nline 2\nline 3 colleague\n');
});

async function conflictWorld(t){
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  w.colleagueEdit('main.tex', 'line 1\nline 2 THEIRS\nline 3\n');
  write(path.join(w.local, 'main.tex'), 'line 1\nline 2 MINE\nline 3\n');
  const r = await w.ol.sync({dir:w.local});
  assert.equal(r.state, 'conflict');
  assert.deepEqual(r.conflicts.map(c => [c.path, c.kind, c.binary]), [['main.tex', 'both-changed', false]]);
  return w;
}

test('conflict: abort restores my exact state, nothing pushed', async t => {
  const w = await conflictWorld(t);
  assert.equal((await w.ol.status(w.local)).merging, true);
  await w.ol.abort({dir:w.local});
  assert.equal(read(w.local, 'main.tex'), 'line 1\nline 2 MINE\nline 3\n');
  assert.equal(w.remoteFile('main.tex'), 'line 1\nline 2 THEIRS\nline 3\n');
  const s = await w.ol.status(w.local);
  assert.equal(s.merging, false); assert.equal(s.unpushedCommits, 1, 'my change is kept as a local commit');
});

test('conflict: a backup ref points at my state', async t => {
  const w = await conflictWorld(t);
  const refs = g(w.local, 'for-each-ref', '--format=%(refname)', 'refs/cortex/backup/').trim().split('\n');
  assert.ok(refs.length >= 1);
  assert.equal(g(w.local, 'show', refs.at(-1) + ':main.tex'), 'line 1\nline 2 MINE\nline 3\n');
});

test('conflict: keep mine → sync pushes mine', async t => {
  const w = await conflictWorld(t);
  assert.equal((await w.ol.sync({dir:w.local})).state, 'conflict', 'sync refuses while unresolved');
  const v = await w.ol.versions({dir:w.local, file:'main.tex'});
  assert.match(v.mine, /MINE/); assert.match(v.theirs, /THEIRS/);
  assert.equal((await w.ol.resolve({dir:w.local, file:'main.tex', choice:'mine'})).remaining, 0);
  assert.equal((await w.ol.sync({dir:w.local})).state, 'ok');
  assert.equal(w.remoteFile('main.tex'), 'line 1\nline 2 MINE\nline 3\n');
});

test('conflict: take theirs', async t => {
  const w = await conflictWorld(t);
  await w.ol.resolve({dir:w.local, file:'main.tex', choice:'theirs'});
  assert.equal((await w.ol.sync({dir:w.local})).state, 'ok');
  assert.equal(read(w.local, 'main.tex'), 'line 1\nline 2 THEIRS\nline 3\n');
  assert.equal(g(w.local, 'status', '--porcelain').trim(), '');
});

test('conflict: manual merge is refused while markers remain, accepted after editing', async t => {
  const w = await conflictWorld(t);
  assert.match(read(w.local, 'main.tex'), /<<<<<<< /);
  await assert.rejects(w.ol.resolve({dir:w.local, file:'main.tex', choice:'manual'}), {code:'markers'});
  write(path.join(w.local, 'main.tex'), 'line 1\nline 2 MINE and THEIRS\nline 3\n');
  await w.ol.resolve({dir:w.local, file:'main.tex', choice:'manual'});
  assert.equal((await w.ol.sync({dir:w.local})).state, 'ok');
  assert.equal(w.remoteFile('main.tex'), 'line 1\nline 2 MINE and THEIRS\nline 3\n');
});

test('binary conflict: both versions are kept', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  g(w.colleague, 'pull', '-q'); fs.writeFileSync(path.join(w.colleague, 'logo.png'), Buffer.from([0x89, 0, 9, 9])); g(w.colleague, 'commit', '-qam', 'logo'); g(w.colleague, 'push', '-q');
  fs.writeFileSync(path.join(w.local, 'logo.png'), Buffer.from([0x89, 0, 7, 7]));
  const r = await w.ol.sync({dir:w.local});
  assert.equal(r.state, 'conflict'); assert.equal(r.conflicts[0].binary, true);
  await w.ol.resolve({dir:w.local, file:'logo.png', choice:'both'});
  assert.equal((await w.ol.sync({dir:w.local})).state, 'ok');
  assert.deepEqual([...fs.readFileSync(path.join(w.local, 'logo.png'))], [0x89, 0, 7, 7]);
  assert.deepEqual([...fs.readFileSync(path.join(w.local, 'logo.overleaf.png'))], [0x89, 0, 9, 9]);
});

test('colleague deleted a file I edited: conflict, keeping mine restores it', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  g(w.colleague, 'pull', '-q'); g(w.colleague, 'rm', '-q', 'chapters/intro.tex'); g(w.colleague, 'commit', '-qm', 'rm'); g(w.colleague, 'push', '-q');
  write(path.join(w.local, 'chapters', 'intro.tex'), 'Intro – erweitert\n');
  const r = await w.ol.sync({dir:w.local});
  assert.equal(r.state, 'conflict'); assert.equal(r.conflicts[0].kind, 'deleted-on-overleaf');
  await w.ol.resolve({dir:w.local, file:'chapters/intro.tex', choice:'mine'});
  assert.equal((await w.ol.sync({dir:w.local})).state, 'ok');
  assert.equal(w.remoteFile('chapters/intro.tex'), 'Intro – erweitert\n');
});

test('push race: a colleague pushes between fetch and push → retried and merged', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  write(path.join(w.local, 'main.tex'), 'line 1 mine\nline 2\nline 3\n');
  const r = await w.ol.sync({dir:w.local, _beforePush:async () => w.colleagueEdit('chapters/intro.tex', 'race\n')});
  assert.equal(r.state, 'ok');
  assert.equal(read(w.local, 'chapters', 'intro.tex'), 'race\n');
  assert.equal(w.remoteFile('main.tex'), 'line 1 mine\nline 2\nline 3\n');
});

/* ---- Review: before pushing, track changes is switched on through the injected hook ---- */
const remoteHead = w => g(w.bare, 'rev-parse', 'master').trim();
function hook(result){
  const calls = [];
  const fn = async arg => { calls.push(arg); if (result instanceof Error) throw result; return typeof result === 'function' ? result(arg) : result; };
  fn.calls = calls; return fn;
}

test('review: hook runs before the push, only when there is something to push', async t => {
  let w; const seen = [];
  const h = hook(() => { seen.push(remoteHead(w)); return {state:'ok'}; });
  w = await world(t, {beforePush:h}); await w.ol.clone({ref:ID, dir:w.local});
  const r0 = await w.ol.sync({dir:w.local, review:true});
  assert.equal(r0.state, 'ok'); assert.equal(h.calls.length, 0, 'nothing to push → hook not called');
  w.colleagueEdit('chapters/intro.tex', 'Intro vom Kollegen\n');
  const r1 = await w.ol.sync({dir:w.local, review:true});
  assert.equal(r1.state, 'ok'); assert.equal(h.calls.length, 0, 'only pulled → hook not called');
  const before = remoteHead(w);
  write(path.join(w.local, 'main.tex'), 'line 1 mine\nline 2\nline 3\n');
  const r2 = await w.ol.sync({dir:w.local, review:true});
  assert.equal(r2.state, 'ok'); assert.equal(r2.pushed, 1);
  assert.equal(h.calls.length, 1); assert.equal(h.calls[0].projectId, ID);
  assert.deepEqual(seen, [before], 'remote untouched when the hook ran');
  assert.equal(w.remoteFile('main.tex'), 'line 1 mine\nline 2\nline 3\n');
});

test('review off: hook is not called, push as before', async t => {
  const h = hook({state:'notsignedin'});
  const w = await world(t, {beforePush:h}); await w.ol.clone({ref:ID, dir:w.local});
  write(path.join(w.local, 'main.tex'), 'x\n');
  const r = await w.ol.sync({dir:w.local});
  assert.equal(r.state, 'ok'); assert.equal(r.pushed, 1); assert.equal(h.calls.length, 0);
});

test('review: not signed in → nothing pushed, merge kept, repo consistent; "without review" pushes', async t => {
  const h = hook({state:'notsignedin'});
  const w = await world(t, {beforePush:h}); await w.ol.clone({ref:ID, dir:w.local});
  w.colleagueEdit('chapters/intro.tex', 'Intro vom Kollegen\n');
  write(path.join(w.local, 'main.tex'), 'line 1 mine\nline 2\nline 3\n');
  const before = remoteHead(w);
  const r = await w.ol.sync({dir:w.local, review:true});
  assert.deepEqual([r.state, r.code, r.reason, r.pushed, r.committed], ['review', 'review', 'notsignedin', 0, 1]);
  assert.match(r.message, /Sign in to Overleaf/);
  assert.deepEqual(r.changed, ['chapters/intro.tex'], 'colleague changes merged before the decision');
  assert.equal(remoteHead(w), before, 'nothing pushed');
  assert.equal(read(w.local, 'chapters', 'intro.tex'), 'Intro vom Kollegen\n');
  assert.equal(read(w.local, 'main.tex'), 'line 1 mine\nline 2\nline 3\n');
  const s = await w.ol.status(w.local);
  assert.deepEqual([s.merging, s.localChanges, s.unpushedCommits > 0, s.lastError.code], [false, 0, true, 'review']);
  assert.equal(g(w.local, 'status', '--porcelain').trim(), '', 'clean working tree');
  // "upload without review" pushes once, hook skipped
  const r2 = await w.ol.sync({dir:w.local, review:true, untracked:true});
  assert.equal(r2.state, 'ok'); assert.ok(r2.pushed > 0); assert.equal(h.calls.length, 1, 'hook skipped for untracked upload');
  assert.equal(w.remoteFile('main.tex'), 'line 1 mine\nline 2\nline 3\n');
  assert.equal((await w.ol.status(w.local)).lastError, null);
});

test('review: hook failure or exception → "failed", nothing pushed; after sign-in the next sync pushes', async t => {
  let mode = 'fail';
  const h = hook(() => { if (mode === 'throw') throw new Error('socket broke'); return mode === 'fail' ? {state:'failed', detail:'HTTP 403'} : {state:'ok'}; });
  const w = await world(t, {beforePush:h}); await w.ol.clone({ref:ID, dir:w.local});
  write(path.join(w.local, 'main.tex'), 'mine\n');
  const before = remoteHead(w);
  const r = await w.ol.sync({dir:w.local, review:true});
  assert.deepEqual([r.state, r.reason, r.detail], ['review', 'failed', 'HTTP 403']);
  mode = 'throw';
  const r1 = await w.ol.sync({dir:w.local, review:true});
  assert.deepEqual([r1.state, r1.reason, r1.detail, r1.committed], ['review', 'failed', 'socket broke', 0]);
  assert.equal(remoteHead(w), before);
  mode = 'ok';
  const r2 = await w.ol.sync({dir:w.local, review:true});
  assert.equal(r2.state, 'ok'); assert.equal(r2.pushed, 1);
  assert.equal(w.remoteFile('main.tex'), 'mine\n');
});

test('review: no hook injected → never pushes untracked silently', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  write(path.join(w.local, 'main.tex'), 'mine\n');
  const before = remoteHead(w);
  const r = await w.ol.sync({dir:w.local, review:true});
  assert.deepEqual([r.state, r.reason], ['review', 'failed']); assert.equal(remoteHead(w), before);
});

test('offline: clear message, local files and commits untouched, token not leaked', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  write(path.join(w.local, 'main.tex'), 'offline edit\n');
  const off = createOverleaf({baseUrl:'http://127.0.0.1:9', tokenStore:{get:async () => TOKEN}, userName:'Ich', log:l => w.logs.push(l)});
  g(w.local, 'remote', 'set-url', 'overleaf', 'http://127.0.0.1:9/' + ID);
  await assert.rejects(off.sync({dir:w.local}), e => e.code === 'offline' && !e.message.includes(TOKEN) && !e.detail.includes(TOKEN));
  assert.equal(read(w.local, 'main.tex'), 'offline edit\n');
  assert.equal(g(w.local, 'show', 'HEAD:main.tex'), 'offline edit\n', 'change committed locally, ready for next sync');
  assert.ok(!w.logs.join('\n').includes(TOKEN), 'token not in logs');
  assert.equal((await off.status(w.local)).lastError.code, 'offline');
});

test('unknown project: notfound', async t => {
  const w = await world(t);
  await assert.rejects(w.ol.clone({ref:'ffffffffffffffffffffffff', dir:w.local}), {code:'notfound'});
  assert.ok(!fs.existsSync(w.local));
});

test('a second sync while one runs is refused', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  const [a, b] = await Promise.allSettled([w.ol.sync({dir:w.local}), w.ol.sync({dir:w.local})]);
  assert.equal(a.status, 'fulfilled'); assert.equal(b.reason?.code, 'busy');
});

test('status of a plain folder: not linked', async t => {
  const w = await world(t); fs.mkdirSync(w.local, {recursive:true});
  assert.equal((await w.ol.status(w.local)).linked, false);
  await assert.rejects(w.ol.sync({dir:w.local}), {code:'notlinked'});
});

test('status counts local changes and unpushed commits', async t => {
  const w = await world(t); await w.ol.clone({ref:ID, dir:w.local});
  write(path.join(w.local, 'a.tex'), 'a'); write(path.join(w.local, 'build', 'x.log'), 'x');
  const s = await w.ol.status(w.local);
  assert.deepEqual([s.linked, s.projectId, s.localChanges, s.unpushedCommits], [true, ID, 1, 0]);
});

test('token store: encrypted at rest, rejects junk, refuses without OS encryption', async t => {
  const dir = await fsp.mkdtemp(path.join(os.tmpdir(), 'cortex-tok-')); t.after(() => fsp.rm(dir, {recursive:true, force:true}));
  const fake = {isEncryptionAvailable:() => true, encryptString:s => Buffer.from(s.split('').reverse().join('') + '#enc'), decryptString:b => b.toString().replace(/#enc$/, '').split('').reverse().join('')};
  const s = fileTokenStore(path.join(dir, 'tok.bin'), fake);
  await s.set(TOKEN);
  assert.equal(await s.get(), TOKEN);
  assert.ok(!fs.readFileSync(path.join(dir, 'tok.bin'), 'utf8').includes(TOKEN));
  await assert.rejects(s.set('no spaces allowed here'), {code:'badtoken'});
  await s.clear(); assert.equal(await s.get(), null);
  const none = fileTokenStore(path.join(dir, 'x.bin'), {isEncryptionAvailable:() => false});
  await assert.rejects(none.set(TOKEN), {code:'nocrypt'});
});
