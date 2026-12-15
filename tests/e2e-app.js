// Cortex – helper for runs of the real app (development only): an isolated home with one project that is linked to a
// local stand-in for Overleaf. run(script) starts the app, runs the script in its window and returns the result.
'use strict';
const fs = require('fs'), path = require('path'), os = require('os'), cp = require('child_process');
const {fakeOverleaf, ids:{P}} = require('./fake-overleaf.js');
const PAGE = `
const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async (f, t = 60000) => { const t0 = Date.now(); for (;;) { try { const v = f(); if (v) return v; } catch(e) {} if (Date.now() - t0 > t) throw new Error('timeout: ' + f); await sleep(50); } };
const frames = () => [...document.querySelectorAll('iframe')].map(f => f.contentWindow).filter(w => w && w.__cortex && w.__cortex.st.proj);
async function ready(dir){
  await until(() => window.CortexShell); window.CortexShell.openProject(dir || PROJ);
  const W = await until(() => frames().find(w => w.__cortex.st.dir === (dir || PROJ))), C = W.__cortex;
  C.CP.claudePath = 'C:/Windows/System32/sort.exe';                 // never start the real Claude Code in a test; this one only echoes what is sent
  await until(() => C.OLS.status && !C.OLS.busy && !C.st.compiling && !W.document.querySelector('#ta').readOnly);
  return {W, C, d:W.document, ta:W.document.querySelector('#ta')};
}
`;
async function setup(files = {}, appDir = path.join(__dirname, '..')){
  const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'cortex-e2e-')), HOME = path.join(TMP, 'home'), REMOTES = path.join(TMP, 'remotes'), WORK = path.join(TMP, 'work'), PROJ = path.join(HOME, 'Projects', 'Fake');
  const git = (cwd, ...a) => cp.execFileSync('git', ['-c', 'user.name=E2E', '-c', 'user.email=e2e@example.org', '-c', 'core.autocrlf=false', ...a], {cwd, encoding:'utf8', stdio:['ignore', 'pipe', 'pipe']});
  fs.mkdirSync(path.join(HOME, 'Cortex'), {recursive:true}); fs.mkdirSync(REMOTES);
  const f = fakeOverleaf(), site = await f.listen(), bare = path.join(REMOTES, P);
  git(TMP, 'init', '-q', '--bare', '-b', 'master', bare); git(TMP, 'init', '-q', '-b', 'master', WORK); git(WORK, 'remote', 'add', 'origin', bare);
  const put = (rel, t) => { const p = path.join(WORK, rel); fs.mkdirSync(path.dirname(p), {recursive:true}); fs.writeFileSync(p, t); };
  for (const d of Object.values(f.S.docs)) put(d.path, d.text);
  for (const [k, t] of Object.entries(files)) put(k, t);
  git(WORK, 'add', '-A'); git(WORK, 'commit', '-q', '-m', 'initial'); git(WORK, 'push', '-q', 'origin', 'HEAD:master');
  git(TMP, 'clone', '-q', '--origin', 'overleaf', bare, PROJ);
  for (const [k, v] of [['user.name', 'E2E'], ['user.email', 'e2e@example.org'], ['core.autocrlf', 'false']]) git(PROJ, 'config', k, v);
  const proj = PROJ.replace(/\\/g, '/');
  function run(script, {shot, settings = {}, timeout = 240000} = {}){
    const sf = path.join(HOME, 'Cortex', 'settings.json'); let s = {}; try { s = JSON.parse(fs.readFileSync(sf, 'utf8')); } catch(e) {}
    fs.writeFileSync(sf, JSON.stringify({...s, auto:false, ...settings}, null, 2));
    const file = path.join(TMP, 'run.js'); fs.writeFileSync(file, `(async () => { const PROJ = ${JSON.stringify(proj)};\n${PAGE}\nreturn await ${script}\n})()`);
    const env = {...process.env, CORTEX_TEST_GIT_TOKEN:'olp_e2e_dummy_token_123', CORTEX_HOME:HOME, CORTEX_OVERLEAF_WEB:site, CORTEX_OVERLEAF_BASE:'file://' + (REMOTES.startsWith('/') ? '' : '/') + REMOTES.replace(/\\/g, '/'), CORTEX_TEST:file, CORTEX_QUIT:'1', ...(shot ? {CORTEX_SHOT:shot} : {})};
    return new Promise(res => {
      const p = cp.spawn(require('electron'), [appDir, '--no-sandbox', '--password-store=basic'], {env}); let out = '', k;
      const t = setTimeout(() => p.kill(), timeout);
      const on = d => { out += d; if (/CORTEX_TEST_(RESULT|ERROR)/.test(out) && !k) k = setTimeout(() => p.kill(), 6000); };
      p.stdout.on('data', on); p.stderr.on('data', on);
      p.on('close', () => { clearTimeout(k); clearTimeout(t); const m = /CORTEX_TEST_RESULT (.*)/.exec(out), e = /CORTEX_TEST_ERROR ([\s\S]*)/.exec(out);
        res({...(m ? JSON.parse(m[1]) : {error:e ? e[1].slice(0, 800) : 'no result: ' + out.slice(-1500)}), log:out.split('\n').filter(l => l.startsWith('[page]'))}); });
    });
  }
  return {run, HOME, PROJ:proj, S:f.S, close:() => { try { f.close?.(); } catch(e) {} try { fs.rmSync(TMP, {recursive:true, force:true, maxRetries:5, retryDelay:300}); } catch(e) {} }};
}
module.exports = {setup};
