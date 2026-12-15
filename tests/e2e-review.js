// Cortex – end-to-end run of Review mode in the real app (development only, needs Electron; on Linux an X server).
//   xvfb-run -a node tests/e2e-review.js [outdir]
// Starts tests/fake-overleaf.js as overleaf.com and a local bare Git repository as git.overleaf.com (the fake writes
// every change of its documents into that repository, like Overleaf's Git bridge), clones the project, then drives the
// app three times: (1) Review mode in the dark theme: typing, deleting, undo, a new comment, Git sync;
// (2) light theme with an edit that is not sent yet when the app quits; (3) a new start sends it.
// Screenshots go to outdir (default: a temporary folder). Exits 1 when a check fails.
'use strict';
const fs = require('fs'), path = require('path'), os = require('os'), cp = require('child_process');
const {fakeOverleaf, ids:{P, ME}} = require('./fake-overleaf.js');
const R = path.join(__dirname, '..');
const OUT = path.resolve(process.argv[2] || fs.mkdtempSync(path.join(os.tmpdir(), 'cortex-e2e-shots-')));
const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'cortex-e2e-')), HOME = path.join(TMP, 'home'), REMOTES = path.join(TMP, 'remotes'), WORK = path.join(TMP, 'ol-work');
const PROJ = path.join(HOME, 'Projects', 'Fake');
const git = (cwd, ...a) => cp.execFileSync('git', ['-c', 'user.name=Overleaf', '-c', 'user.email=ol@example.org', '-c', 'core.autocrlf=false', ...a], {cwd, encoding:'utf8', stdio:['ignore', 'pipe', 'pipe']});
let failed = 0; const check = (ok, what) => { console.log(ok ? '  ok  ' : '  FAIL', what); if (!ok) failed++; };

(async () => {
  fs.mkdirSync(OUT, {recursive:true}); fs.mkdirSync(path.join(HOME, 'Cortex'), {recursive:true}); fs.mkdirSync(REMOTES);
  const f = fakeOverleaf(), S = f.S, site = await f.listen();
  // the Git bridge: Overleaf's documents ⇄ bare repository
  const bare = path.join(REMOTES, P);
  git(TMP, 'init', '-q', '--bare', '-b', 'master', bare); git(TMP, 'init', '-q', '-b', 'master', WORK); git(WORK, 'remote', 'add', 'origin', bare);
  const exportDocs = msg => {
    for (const d of Object.values(S.docs)) { const p = path.join(WORK, d.path); fs.mkdirSync(path.dirname(p), {recursive:true}); fs.writeFileSync(p, d.text); }
    git(WORK, 'add', '-A'); if (git(WORK, 'status', '--porcelain').trim()) { git(WORK, 'commit', '-q', '-m', msg); git(WORK, 'push', '-q', 'origin', 'HEAD:master'); }
  };
  // a push from Cortex: the documents take the new text (untracked, like a Git-bridge update)
  const importPush = () => {
    git(WORK, 'fetch', '-q', 'origin');
    const head = git(WORK, 'rev-parse', 'HEAD').trim(), remote = git(WORK, 'rev-parse', 'origin/master').trim(); if (head === remote) return;
    git(WORK, 'reset', '-q', '--hard', 'origin/master');
    for (const d of Object.values(S.docs)) { const t = fs.readFileSync(path.join(WORK, d.path), 'utf8'); if (t !== d.text) { S.log.push({gitImport:d.path}); d.text = t; d.v++; d.changes = d.changes.filter(c => c.op.p <= t.length); d.comments = d.comments.filter(c => t.substr(c.op.p, c.op.c.length) === c.op.c); } }
  };
  exportDocs('Overleaf: initial');
  S.pull = () => { try { importPush(); } catch(e) {} };
  S.onText = () => { try { importPush(); exportDocs('Overleaf: live edit'); } catch(e) { console.log('bridge', e.message); } };
  git(TMP, 'clone', '-q', '--origin', 'overleaf', bare, PROJ);
  for (const [k, v] of [['user.name', 'E2E'], ['user.email', 'e2e@example.org'], ['core.autocrlf', 'false']]) git(PROJ, 'config', k, v);

  function run(name, theme, script, extraSettings = {}){
    const settings = path.join(HOME, 'Cortex', 'settings.json');
    let s = {}; try { s = JSON.parse(fs.readFileSync(settings, 'utf8')); } catch(e) {}
    Object.assign(s, {theme, last:PROJ.replace(/\\/g, '/'), auto:false, ...extraSettings});
    fs.writeFileSync(settings, JSON.stringify(s, null, 2));
    const file = path.join(TMP, name + '.js'); fs.writeFileSync(file, `const PROJ = ${JSON.stringify(PROJ.replace(/\\/g, '/'))};\n` + PAGE + '\n' + script);
    const env = {...process.env, CORTEX_TEST_GIT_TOKEN:'olp_e2e_dummy_token_123', CORTEX_HOME:HOME, CORTEX_OVERLEAF_WEB:site, CORTEX_OVERLEAF_BASE:'file://' + (REMOTES.startsWith('/') ? '' : '/') + REMOTES.replace(/\\/g, '/'), CORTEX_TEST:file, CORTEX_SHOT:path.join(OUT, name + '.png'), CORTEX_QUIT:'1'};
    return new Promise(res => {
      const p = cp.spawn(require('electron'), [R, '--no-sandbox', '--password-store=basic', '--disable-gpu'], {env});
      let out = ''; p.stdout.on('data', d => out += d); p.stderr.on('data', d => out += d);
      const t = setTimeout(() => p.kill(), 240000);
      // Cortex may ask before closing (changes not on Overleaf yet): after the screenshot it is simply ended
      p.stdout.on('data', () => { if (/CORTEX_TEST_(RESULT|ERROR)/.test(out) && !p.k) p.k = setTimeout(() => p.kill(), 6000); });
      p.on('close', () => { clearTimeout(p.k); clearTimeout(t); const m = /CORTEX_TEST_RESULT (.*)/.exec(out), e = /CORTEX_TEST_ERROR ([\s\S]*)/.exec(out); if (e || !m) console.log(out.slice(-3000)); res(m ? JSON.parse(m[1]) : {error:e ? e[1].slice(0, 500) : 'no result'}); });
    });
  }
  const local = () => fs.readFileSync(path.join(PROJ, 'main.tex'), 'utf8'), doc = () => S.docs['dd0000000000000000000001'];
  const mine = k => doc().changes.filter(c => c.metadata.user_id === ME && c.op[k] != null).map(c => c.op[k]);

  console.log('Run 1 – Review mode, dark');
  const r1 = await run('review-dark', 'dark', RUN1);
  console.log('  page:', JSON.stringify(r1).slice(0, 600));
  check(!r1.error, 'run 1 finished without an error');
  check(r1.mode === 'review', 'switched to Review');
  check(r1.shownAtOnce, 'own insertion marked before it was sent');
  check(mine('i').includes('erste '), 'insertion arrived on Overleaf as a tracked change of mine');
  check(mine('d').some(x => /Wörter/.test(x)), 'deletion arrived as a tracked deletion (text gone from the document)');
  check(!/erste erste/.test(doc().text) && doc().text.split('erste ').length === 2, 'nothing arrived twice');
  check(r1.undoOk, 'undo of a sent deletion: deletion gone on Overleaf, no insertion recorded');
  check(Object.keys(S.threads).some(t => S.threads[t].messages.some(m => m.content === 'Bitte Einheit angeben')), 'new comment arrived');
  check(r1.sync === 'ok', 'Git sync afterwards: ok');
  check(local() === doc().text, 'local file = Overleaf text after the sync');
  check(fs.readFileSync(path.join(WORK, 'main.tex'), 'utf8') === doc().text, 'Git bridge = Overleaf text');
  check(!S.log.some(l => l.gitImport === 'main.tex'), 'the Git sync did not change the document on Overleaf again');
  check(r1.pending === 0, 'nothing waiting after the sync');

  console.log('Run 2 – light, an edit that is not sent yet when Cortex quits');
  const before = doc().text;
  S.down = true;                                                          // Overleaf not reachable during this run
  const r2 = await run('review-light', 'light', RUN2);
  S.down = false;
  console.log('  page:', JSON.stringify(r2).slice(0, 400));
  check(!r2.error, 'run 2 finished without an error');
  check(r2.local === 1, 'the edit is marked as your suggestion (not sent yet)');
  const kept = JSON.parse(fs.readFileSync(path.join(PROJ, '.cortex-review-local.json'), 'utf8'));
  check(kept.files['main.tex'] && !doc().text.includes('Testwort'), 'kept on disk, not on Overleaf yet');
  check(before === doc().text, 'Overleaf unchanged');

  console.log('Run 3 – next start sends it');
  const r3 = await run('review-resend', 'light', RUN3);
  console.log('  page:', JSON.stringify(r3).slice(0, 400));
  check(mine('i').some(x => x.includes('Testwort')), 'sent as a tracked change on the next start');
  check(!fs.existsSync(path.join(PROJ, '.cortex-review-local.json')), 'nothing left waiting');
  check(!/sess|cookie/i.test(fs.readFileSync(path.join(HOME, 'Cortex', '.electron', 'overleaf.log'), 'utf8').replace(/review:.*/g, '')) , 'log holds no cookies');
  const logText = fs.readFileSync(path.join(HOME, 'Cortex', '.electron', 'overleaf.log'), 'utf8');
  check(!/Testwort|erste|Einheit/.test(logText), 'log holds no text or messages');
  f.close();
  console.log(failed ? `${failed} check(s) failed` : 'all checks passed', '– screenshots in', OUT);
  process.exit(failed ? 1 : 0);
})().catch(e => { console.log('E2E ERROR', e); process.exit(1); });

// ---------------- scripts that run in the app window (shell.html; the project is an iframe with dev hooks) ----------------
const PAGE = `
const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async (f, t = 60000) => { const t0 = Date.now(); for (;;) { try { const v = f(); if (v) return v; } catch(e) {} if (Date.now() - t0 > t) throw new Error('timeout: ' + f); await sleep(100); } };
const frame = () => [...document.querySelectorAll('iframe')].map(f => f.contentWindow).find(w => w && w.__cortex && w.__cortex.st.proj);
async function ready(){
  await until(() => window.CortexShell); window.CortexShell.openProject(PROJ);
  const W = await until(frame), C = W.__cortex;
  await until(() => C.OLS.status && C.OLS.status.linked && !C.OLS.busy && !C.st.compiling && !W.document.querySelector('#ta').readOnly);
  return {W, C, d:W.document, ta:W.document.querySelector('#ta')};
}
// answer a confirm dialog of the page, if one comes
const answer = (d, ok) => { const b = d.querySelector(ok ? '#cO' : '#cC'); if (b) b.click(); return !!b; };
async function typeAt(x, at, s){ const ta = x.ta; ta.focus(); const p = ta.value.indexOf(at); ta.setSelectionRange(p, p); x.d.execCommand('insertText', false, s); }
async function delText(x, s){ const ta = x.ta; ta.focus(); const p = ta.value.indexOf(s); ta.setSelectionRange(p, p + s.length); x.d.execCommand('delete'); }
`;
const RUN1 = `(async () => {
  const x = await ready(), C = x.C;
  const sw = C.rvlSetMode('review'); await sleep(400); answer(x.d, false); await sw;
  const mode = C.rvlOn() ? 'review' : 'edit';
  C.rvToggle(true);
  await typeAt(x, 'Messung', 'erste ');
  await sleep(50); const shownAtOnce = C.rvItems('main.tex').some(i => i.local && i.text === 'erste ');
  await until(() => !Object.keys(C.RVL.files).length && !C.RVL.sending, 20000);
  await delText(x, 'Wörter ');
  await until(() => !Object.keys(C.RVL.files).length && !C.RVL.sending, 20000); await sleep(300);
  // undo the deletion: it disappears on Overleaf instead of becoming an insertion
  x.ta.focus(); x.d.execCommand('undo');
  await sleep(100); await until(() => !Object.keys(C.RVL.files).length && !C.RVL.sending, 20000); await sleep(300);
  const st1 = C.rvItems('main.tex').map(i => i.kind + ':' + i.text);
  const undoOk = !st1.some(s => s.startsWith('del:') && s.includes('Wörter')) && !st1.some(s => s.startsWith('ins:') && s.includes('Wörter'));
  await delText(x, 'Wörter ');
  await until(() => !Object.keys(C.RVL.files).length && !C.RVL.sending, 20000);
  // a comment through the panel's button
  x.ta.focus(); const p = x.ta.value.indexOf('Daten'); x.ta.setSelectionRange(p, p + 5);
  x.d.querySelector('#rvAdd').click(); await until(() => x.d.querySelector('#rvList [data-k=new]'));
  const box = x.d.querySelector('#rvList [data-k=new]'); box.value = 'Bitte Einheit angeben'; box.dispatchEvent(new Event('input', {bubbles:true}));
  x.d.querySelector('#rvList [data-a=newok]').click(); await until(() => !C.RV.compose, 20000); await until(() => !C.RV.busy, 20000);
  const sync = await C.olSync(); await until(() => !C.OLS.busy);
  await until(() => !C.RV.busy, 20000); await sleep(600);
  const ins = C.rvItems('main.tex').find(i => i.kind === 'ins' && i.text === 'erste '); if (ins) C.rvSelect(ins.id, true);
  x.ta.blur(); await sleep(400);
  return {mode, shownAtOnce, undoOk, sync, pending:Object.keys(C.RVL.files).length, items:C.rvItems('main.tex').map(i => i.kind + ':' + i.text + (i.local ? '*' : ''))};
})()`;
const RUN2 = `(async () => {
  const x = await ready(), C = x.C;
  C.rvToggle(true); await until(() => !C.RV.busy, 20000); await sleep(300);
  await typeAt(x, 'Die erste', 'Testwort ');
  await sleep(700); x.ta.blur(); await sleep(100);
  return {local:C.rvItems('main.tex').filter(i => i.local).length, mode:C.rvlOn()};
})()`;
const RUN3 = `(async () => {
  const x = await ready(), C = x.C;
  await sleep(500); await until(() => !Object.keys(C.RVL.files).length && !C.RVL.sending, 30000); await sleep(300);
  return {pending:Object.keys(C.RVL.files).length};
})()`;
