// Cortex – Overleaf synchronisation (Git bridge).
//
// Every Overleaf project is a Git repository at https://git.overleaf.com/<project id> (user "git", password = the
// personal Git token from the Overleaf account settings). Cortex keeps a normal clone of it in the project folder
// and syncs only when the user clicks "Sync" – the rest of the time Cortex stays offline.
//
// Safety rules (never lose or overwrite data):
//   - local changes are committed before anything from Overleaf is merged, so every state is in Git history
//   - before each sync a backup ref refs/cortex/backup/<time> points at the local state
//   - no force push, no reset --hard, no rebase; conflicts are never resolved automatically
//   - "Abort" (git merge --abort) returns exactly to the committed local state
//   - clones go to a temporary folder first and are renamed into place only when complete
//   - the token is never written to disk by this module (no remote URL with credentials, no git config);
//     it reaches git per command through environment config (GIT_CONFIG_*), and is redacted from all messages
//
// Review: with sync({review:true}) nothing is pushed unless the injected beforePush hook first switched Overleaf's
// track changes on for the user (so the upload arrives as tracked changes); otherwise sync returns state 'review'.
//
// The module is plain Node (no Electron) so it can be tested headless; token storage and the review hook are injected.
'use strict';
const cp = require('child_process'), fs = require('fs'), fsp = require('fs/promises'), path = require('path'), os = require('os');

const REMOTE = 'overleaf';
const DEFAULT_BASE = 'https://git.overleaf.com';
// files Cortex creates that must never end up in the colleagues' Overleaf project (local exclude, .gitignore untouched)
const EXCLUDES = ['build/', '.cortex.json', '.cortex-*', '.galley.json'];
const CONFLICT_RE = /^(<{7}( |$)|={7}$|>{7}( |$))/m;
const NET_TIMEOUT = 180000, LOCAL_TIMEOUT = 60000, KEEP_BACKUPS = 30;

/* ---------------- errors ---------------- */
class SyncError extends Error {
  constructor(code, message, detail){ super(message); this.code = code; this.detail = detail || ''; }
}
const MESSAGES = {
  nogit:'Git is not installed. Overleaf sync needs Git for Windows: https://git-scm.com/download/win – install it and restart Cortex.',
  notoken:'No Overleaf Git token is saved. Create one in Overleaf (Account settings → Git integration) and enter it in Cortex.',
  auth:'Overleaf rejected the Git token. It may be wrong, expired or revoked – create a new one in Overleaf (Account settings → Git integration).',
  notfound:'This Overleaf project was not found, or your account has no access to it. Check the project link and that the project is shared with you.',
  offline:'Overleaf cannot be reached. Check your internet connection – your local changes are safe and will be synced next time.',
  timeout:'Overleaf did not answer in time. Your local changes are safe – please try again.',
  rejected:'A colleague changed the project on Overleaf at the same moment. Please click Sync again.',
  toolarge:'Overleaf refused a file that is too large. Remove or shrink large files (Overleaf allows up to 50 MB per file) and sync again.',
  exists:'The target folder already exists and is not empty. Choose a new or empty folder.',
  notlinked:'This project is not connected to Overleaf.',
  busy:'A sync for this project is already running.',
  unresolved:'There are still unresolved conflicts. Resolve every file first or abort the sync.',
  markers:'This file still contains conflict markers (<<<<<<< ======= >>>>>>>). Remove them, save, and mark the file as resolved again.',
  badref:'This is not a valid Overleaf project link or ID. Paste the address from the browser (https://www.overleaf.com/project/…) or the Git link.',
  review:'Cortex uploads your changes as tracked changes (Review). Sign in to Overleaf once so Cortex can switch Review on.',
  reviewfailed:'Cortex could not switch Review (track changes) on in Overleaf, so your changes were not uploaded yet.',
  unknown:'Git reported an error.'
};
const err = (code, detail) => new SyncError(code, MESSAGES[code] || MESSAGES.unknown, detail);
function classify(stderr){
  const s = String(stderr || '');
  if (/Authentication failed|HTTP 40[13]|returned error: 40[13]|could not read (Username|Password)|terminal prompts disabled|invalid credentials|Access denied/i.test(s)) return 'auth';
  if (/Repository not found|not found|HTTP 404|returned error: 404|does not appear to be a git repository|does not exist/i.test(s)) return 'notfound';
  if (/Could not resolve host|Failed to connect|Couldn't connect|Connection (refused|reset|timed out)|Network is unreachable|Operation timed out|unable to access/i.test(s)) return 'offline';
  if (/\[rejected\]|non-fast-forward|fetch first|failed to push some refs/i.test(s)) return 'rejected';
  if (/too large|exceeds|file size limit|pack exceeds|HTTP 413/i.test(s)) return 'toolarge';
  return 'unknown';
}

/* ---------------- project references ---------------- */
// Accepts a bare ID, an Overleaf project URL or the Git URL (with or without embedded credentials).
function parseProjectRef(input){
  const s = String(input || '').trim();
  let m = /^([0-9a-f]{24})$/i.exec(s) || /overleaf\.com\/(?:project|read)\/([0-9a-f]{24})/i.exec(s) || /git\.overleaf\.com\/([0-9a-f]{24})/i.exec(s);
  if (!m) throw err('badref');
  return m[1].toLowerCase();
}

// Windows: virus scanners / the search indexer briefly lock freshly written files, so a rename right after a clone
// can fail with EPERM/EBUSY. Retry with back-off (about 8 s in total) before giving up.
async function renameRetry(a, b){
  for (let i = 0; ; i++) {
    try { return await fsp.rename(a, b); }
    catch(e) { if (!/^(EPERM|EACCES|EBUSY)$/.test(e.code) || i >= 12) throw e; await new Promise(r => setTimeout(r, Math.min(100 * 2 ** i, 1500))); }
  }
}

/* ---------------- git runner ---------------- */
const redactor = token => token ? (s => String(s).split(token).join('•••')) : (s => String(s));

function createOverleaf(o = {}){
  const base = (o.baseUrl || DEFAULT_BASE).replace(/\/+$/, '');
  const urlFor = id => `${base}/${id}`;
  const tokens = o.tokenStore || {get:async () => null};
  const log = o.log || (() => {});
  // beforePush({projectId, dir}) → {state:'ok'|'notsignedin'|'failed', detail?}: switches Overleaf's track changes on
  // for the user before anything is uploaded (main.js does it through the Overleaf web session; injected to stay Electron-free)
  const beforePush = o.beforePush || null;
  const locks = new Set();
  let gitBin = o.gitPath || null;

  async function findGit(){
    if (gitBin) return gitBin;
    const r = await run('git', ['--version'], {timeout:10000}).catch(() => null);
    if (r && r.code === 0) return (gitBin = 'git');
    if (process.platform === 'win32') for (const c of [path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Git', 'cmd', 'git.exe'), path.join(process.env.LOCALAPPDATA || '', 'Programs', 'Git', 'cmd', 'git.exe')]) if (fs.existsSync(c)) return (gitBin = c);
    return null;
  }

  function run(bin, args, {cwd, env, timeout = LOCAL_TIMEOUT, input} = {}){
    return new Promise((res, rej) => {
      let p;
      try { p = cp.spawn(bin, args, {cwd, env, windowsHide:true, shell:false}); } catch(e) { return rej(e); }
      const out = [], errs = []; let done = false;
      const t = setTimeout(() => { if (done) return; done = true; try { process.platform === 'win32' ? cp.exec(`taskkill /pid ${p.pid} /T /F`, () => {}) : p.kill('SIGKILL'); } catch(e) {} rej(err('timeout')); }, timeout);
      p.stdout.on('data', d => out.push(d)); p.stderr.on('data', d => errs.push(d));
      p.on('error', e => { if (done) return; done = true; clearTimeout(t); rej(e); });
      p.on('close', code => { if (done) return; done = true; clearTimeout(t); res({code, stdout:Buffer.concat(out), stderr:Buffer.concat(errs).toString('utf8')}); });
      if (input != null) p.stdin.end(input); else p.stdin.end();
    });
  }

  // runs git; `token` adds the Authorization header through environment config (never on disk, never in argv)
  async function git(args, {cwd, token, net = false, ok = [0], raw = false} = {}){
    const bin = await findGit(); if (!bin) throw err('nogit');
    const env = {...process.env, GIT_TERMINAL_PROMPT:'0', GCM_INTERACTIVE:'never', GIT_ASKPASS:'', SSH_ASKPASS:'', LC_ALL:'C', LANG:'C', GIT_MERGE_AUTOEDIT:'no'};
    delete env.GIT_DIR; delete env.GIT_WORK_TREE;
    const pre = ['-c', 'credential.helper=', '-c', 'core.quotepath=false', '-c', 'core.longpaths=true'];
    if (token) {
      const n = +(env.GIT_CONFIG_COUNT || 0);
      env.GIT_CONFIG_COUNT = String(n + 1);
      env[`GIT_CONFIG_KEY_${n}`] = `http.${base}/.extraHeader`;
      env[`GIT_CONFIG_VALUE_${n}`] = 'Authorization: Basic ' + Buffer.from('git:' + token).toString('base64');
    }
    const red = redactor(token);
    const r = await run(bin, [...pre, ...args], {cwd, env, timeout:net ? NET_TIMEOUT : LOCAL_TIMEOUT});
    r.stderr = red(r.stderr);
    log('git ' + args.join(' ') + ' → ' + r.code + (r.stderr.trim() ? ' | ' + r.stderr.trim().split('\n').slice(-3).join(' / ') : ''));
    if (!ok.includes(r.code)) {
      const code = classify(r.stderr);
      throw err(net || code !== 'unknown' ? code : 'unknown', r.stderr.trim().slice(-1500));
    }
    return raw ? r : r.stdout.toString('utf8');
  }
  const needToken = async () => { const t = await tokens.get(); if (!t) throw err('notoken'); return t; };

  /* ---------------- helpers ---------------- */
  const gitDir = dir => path.join(dir, '.git');
  async function isLinked(dir){
    if (!fs.existsSync(gitDir(dir))) return false;
    const url = await git(['remote', 'get-url', REMOTE], {cwd:dir, ok:[0, 2, 128]}).catch(() => '');
    return !!url.trim();
  }
  async function projectId(dir){
    const url = (await git(['remote', 'get-url', REMOTE], {cwd:dir, ok:[0, 2, 128]})).trim();
    const m = /([0-9a-f]{24})\/?$/i.exec(url); return m ? m[1] : null;
  }
  async function remoteBranch(dir){
    // Overleaf serves a single branch (master); fall back to whatever the remote HEAD points to
    const head = (await git(['symbolic-ref', '-q', `refs/remotes/${REMOTE}/HEAD`], {cwd:dir, ok:[0, 1, 128]})).trim();
    if (head) return head.replace(`refs/remotes/${REMOTE}/`, '');
    for (const b of ['master', 'main']) if ((await git(['rev-parse', '-q', '--verify', `refs/remotes/${REMOTE}/${b}`], {cwd:dir, ok:[0, 1, 128]})).trim()) return b;
    return 'master';
  }
  const rev = async (dir, ref) => (await git(['rev-parse', '-q', '--verify', ref + '^{commit}'], {cwd:dir, ok:[0, 1, 128]})).trim() || null;
  const count = async (dir, range) => +(await git(['rev-list', '--count', range], {cwd:dir, ok:[0, 128]})).trim() || 0;
  const merging = dir => fs.existsSync(path.join(gitDir(dir), 'MERGE_HEAD'));
  async function setupRepo(dir){
    const ex = path.join(gitDir(dir), 'info', 'exclude');
    await fsp.mkdir(path.dirname(ex), {recursive:true});
    let cur = ''; try { cur = await fsp.readFile(ex, 'utf8'); } catch(e) {}
    const add = EXCLUDES.filter(x => !cur.split(/\r?\n/).includes(x));
    if (add.length) await fsp.writeFile(ex, cur.replace(/\s*$/, '\n') + '# Cortex (local only)\n' + add.join('\n') + '\n');
    await git(['config', 'core.autocrlf', 'false'], {cwd:dir});            // keep files byte-identical with Overleaf
    await git(['config', 'core.safecrlf', 'false'], {cwd:dir});
    if (!(await git(['config', 'user.name'], {cwd:dir, ok:[0, 1]})).trim()) await git(['config', 'user.name', o.userName || os.userInfo().username || 'Cortex'], {cwd:dir});
    if (!(await git(['config', 'user.email'], {cwd:dir, ok:[0, 1]})).trim()) await git(['config', 'user.email', (o.userName || os.userInfo().username || 'cortex').replace(/\s+/g, '.') + '@cortex.local'], {cwd:dir});
  }
  async function readMeta(dir){ try { return JSON.parse(await fsp.readFile(path.join(gitDir(dir), 'cortex-sync.json'), 'utf8')); } catch(e) { return {}; } }
  async function writeMeta(dir, m){ await fsp.writeFile(path.join(gitDir(dir), 'cortex-sync.json'), JSON.stringify({...(await readMeta(dir)), ...m}, null, 2)); }
  async function backup(dir){
    const head = await rev(dir, 'HEAD'); if (!head) return null;
    const name = 'refs/cortex/backup/' + new Date().toISOString().replace(/[:.]/g, '-');
    await git(['update-ref', name, head], {cwd:dir});
    const all = (await git(['for-each-ref', '--format=%(refname)', '--sort=-refname', 'refs/cortex/backup/'], {cwd:dir})).split('\n').filter(Boolean);
    for (const r of all.slice(KEEP_BACKUPS)) await git(['update-ref', '-d', r], {cwd:dir}).catch(() => {});
    return name;
  }
  async function commitLocal(dir, message){
    await git(['add', '-A'], {cwd:dir});
    const staged = (await git(['diff', '--cached', '--name-only'], {cwd:dir})).split('\n').filter(Boolean);
    if (!staged.length) return 0;
    await git(['commit', '-q', '--no-verify', '-m', message || `Cortex: changes from ${os.userInfo().username || 'local'}`], {cwd:dir});
    return staged.length;
  }
  async function unmerged(dir){
    const out = await git(['ls-files', '-u', '-z'], {cwd:dir});
    const files = new Map();
    for (const e of out.split('\0').filter(Boolean)) {
      const m = /^\d+ ([0-9a-f]+) (\d)\t(.*)$/.exec(e); if (!m) continue;
      const f = files.get(m[3]) || {path:m[3], stages:{}}; f.stages[m[2]] = m[1]; files.set(m[3], f);
    }
    const list = [];
    for (const f of files.values()) {
      let binary = false;
      for (const s of ['2', '3']) if (f.stages[s]) { const b = (await git(['cat-file', 'blob', f.stages[s]], {cwd:dir, raw:true})).stdout; if (b.subarray(0, 8000).includes(0)) binary = true; }
      list.push({path:f.path, binary, mine:!!f.stages['2'], theirs:!!f.stages['3'],
        kind:!f.stages['2'] ? 'deleted-by-you' : !f.stages['3'] ? 'deleted-on-overleaf' : 'both-changed'});
    }
    return list;
  }
  const changedBetween = async (dir, a, b) => a && b && a !== b ? (await git(['diff', '--name-only', '-z', a, b], {cwd:dir})).split('\0').filter(Boolean) : [];
  const withLock = async (dir, fn) => {
    const k = path.resolve(dir).toLowerCase(); if (locks.has(k)) throw err('busy');
    locks.add(k); try { return await fn(); } finally { locks.delete(k); }
  };

  /* ---------------- public API ---------------- */
  // Clone an Overleaf project into a new (or empty) folder.
  async function clone({ref, dir}){
    const id = parseProjectRef(ref), token = await needToken();
    dir = path.resolve(dir);
    if (fs.existsSync(dir) && (await fsp.readdir(dir)).length) throw err('exists');
    const tmp = dir + '.cortex-clone-' + process.pid;
    await fsp.rm(tmp, {recursive:true, force:true});
    await fsp.mkdir(path.dirname(dir), {recursive:true});
    try {
      await git(['clone', '-q', '--origin', REMOTE, '-c', 'core.autocrlf=false', urlFor(id), tmp], {token, net:true});
      await setupRepo(tmp);
      if (fs.existsSync(dir)) await fsp.rmdir(dir);                         // empty folder chosen by the user
      await renameRetry(tmp, dir);
    } catch(e) { await fsp.rm(tmp, {recursive:true, force:true}).catch(() => {}); throw e; }
    await writeMeta(dir, {projectId:id, lastSync:Date.now()});
    return {dir, projectId:id, files:(await git(['ls-files', '-z'], {cwd:dir})).split('\0').filter(Boolean)};
  }

  // Offline status for the toolbar.
  async function status(dir){
    if (!(await findGit())) return {linked:false, git:false};
    if (!(await isLinked(dir))) return {linked:false, git:true};
    const br = await remoteBranch(dir), meta = await readMeta(dir);
    const dirty = (await git(['status', '--porcelain', '-z', '--untracked-files=all'], {cwd:dir})).split('\0').filter(Boolean).length;
    const ahead = await rev(dir, `refs/remotes/${REMOTE}/${br}`) ? await count(dir, `refs/remotes/${REMOTE}/${br}..HEAD`) : 0;
    return {linked:true, git:true, projectId:await projectId(dir), merging:merging(dir), conflicts:merging(dir) ? await unmerged(dir) : [],
      localChanges:dirty, unpushedCommits:ahead, lastSync:meta.lastSync || null, lastError:meta.lastError || null};
  }

  // Full sync: commit local → fetch → merge → (review hook) → push. Returns {state:'ok'|'conflict'|'review', …}.
  // review: before uploading, beforePush must switch track changes on in Overleaf; if that is not possible nothing is
  //   pushed and {state:'review', reason:'notsignedin'|'failed'} comes back – the local commit and the merge of the
  //   colleagues' changes stay (a normal, consistent repository that is simply ahead), so the next sync pushes them.
  // untracked: one-time "upload without review" – skips the hook.
  async function sync({dir, message, review = false, untracked = false, _beforePush} = {}){
    return withLock(dir, async () => {
      if (!(await isLinked(dir))) throw err('notlinked');
      const token = await needToken();
      await setupRepo(dir);
      try {
        // continuing after the user resolved conflicts
        if (merging(dir)) {
          if ((await unmerged(dir)).length) return {state:'conflict', conflicts:await unmerged(dir)};
          const left = await markerFiles(dir);
          if (left.length) throw err('markers', left.join('\n'));
          await git(['add', '-A'], {cwd:dir});
          await git(['commit', '-q', '--no-verify', '--no-edit'], {cwd:dir});
        }
        const committed = await commitLocal(dir, message);
        const backupRef = await backup(dir);
        const br = await remoteBranch(dir);
        let changed = [], pushed = 0;
        for (let attempt = 0; ; attempt++) {
          await git(['fetch', '-q', '--prune', REMOTE], {cwd:dir, token, net:true});
          const remote = await rev(dir, `refs/remotes/${REMOTE}/${br}`), before = await rev(dir, 'HEAD');
          if (remote && before && remote !== before) {
            const behind = await count(dir, `HEAD..${remote}`);
            if (behind && !(await count(dir, `${remote}..HEAD`))) {
              // nothing local to upload: fast-forward, so a pure download creates no merge commit that would need a push
              await git(['merge', '-q', '--ff-only', remote], {cwd:dir});
              changed = [...new Set([...changed, ...await changedBetween(dir, before, remote)])];
            } else if (behind) {
              const r = await git(['merge', '--no-edit', '--no-ff', '-m', 'Cortex: merge changes from Overleaf', remote], {cwd:dir, ok:[0, 1], raw:true});
              if (r.code !== 0) {
                const conflicts = await unmerged(dir);
                if (!conflicts.length) throw err('unknown', r.stderr);
                await writeMeta(dir, {lastError:null});
                return {state:'conflict', conflicts, backupRef, committed};
              }
              changed = [...new Set([...changed, ...await changedBetween(dir, before, await rev(dir, 'HEAD'))])];
            }
          } else if (remote && !before) {                                   // empty local repo
            await git(['merge', '--ff-only', remote], {cwd:dir});
            changed = await changedBetween(dir, null, remote);
          }
          const head = await rev(dir, 'HEAD'), rem = await rev(dir, `refs/remotes/${REMOTE}/${br}`);
          const ahead = head ? (rem ? await count(dir, `${rem}..HEAD`) : await count(dir, 'HEAD')) : 0;
          if (!ahead) break;
          if (review && !untracked && attempt === 0) {
            // track changes stays on afterwards: Overleaf applies Git-bridge updates asynchronously
            let h;
            try { h = beforePush ? await beforePush({projectId:await projectId(dir), dir}) : {state:'failed', detail:'Review mode is not available in this build.'}; }
            catch(e) { h = {state:'failed', detail:String(e?.message || e)}; }
            if (!h || h.state !== 'ok') {
              const reason = h?.state === 'notsignedin' ? 'notsignedin' : 'failed';
              await writeMeta(dir, {lastError:{code:'review', at:Date.now()}});
              return {state:'review', code:'review', reason, message:MESSAGES[reason === 'notsignedin' ? 'review' : 'reviewfailed'],
                detail:h?.detail || '', committed, pushed:0, ahead, changed, backupRef};
            }
          }
          if (_beforePush && attempt === 0) await _beforePush();             // test hook: simulate a colleague pushing now
          try { await git(['push', '-q', REMOTE, `HEAD:refs/heads/${br}`], {cwd:dir, token, net:true}); pushed = ahead; break; }
          catch(e) { if (e.code === 'rejected' && attempt < 2) continue; throw e; }
        }
        await writeMeta(dir, {lastSync:Date.now(), lastError:null});
        return {state:'ok', committed, pushed, changed, backupRef};
      } catch(e) {
        await writeMeta(dir, {lastError:{code:e.code || 'unknown', at:Date.now()}}).catch(() => {});
        throw e;
      }
    });
  }

  async function markerFiles(dir){
    const files = (await git(['diff', '--name-only', '-z', 'HEAD'], {cwd:dir, ok:[0, 128]})).split('\0').filter(Boolean);
    const out = [];
    for (const f of files) { try { const b = await fsp.readFile(path.join(dir, f)); if (!b.subarray(0, 8000).includes(0) && CONFLICT_RE.test(b.toString('utf8'))) out.push(f); } catch(e) {} }
    return out;
  }

  // Resolve one conflicted file: 'mine' | 'theirs' | 'both' (binary: keep yours, theirs as name.overleaf.ext) | 'manual'
  async function resolve({dir, file, choice}){
    if (!merging(dir)) throw err('unknown', 'No sync with conflicts is in progress.');
    const f = (await unmerged(dir)).find(x => x.path === file);
    if (!f) throw err('unknown', file + ' has no conflict.');
    const abs = path.join(dir, file);
    if (choice === 'manual') {
      if (fs.existsSync(abs) && CONFLICT_RE.test(await fsp.readFile(abs, 'utf8'))) throw err('markers', file);
      await git(fs.existsSync(abs) ? ['add', '--', file] : ['rm', '-q', '--cached', '--', file], {cwd:dir});
    } else if (choice === 'mine' || choice === 'theirs') {
      const has = choice === 'mine' ? f.mine : f.theirs;
      if (has) { await git(['checkout', '--' + (choice === 'mine' ? 'ours' : 'theirs'), '--', file], {cwd:dir}); await git(['add', '--', file], {cwd:dir}); }
      else await git(['rm', '-q', '--', file], {cwd:dir, ok:[0, 128]});
    } else if (choice === 'both') {
      const ext = path.extname(file), other = file.slice(0, file.length - ext.length) + '.overleaf' + ext;
      if (f.theirs) { const b = (await git(['show', ':3:' + file], {cwd:dir, raw:true})).stdout; await fsp.writeFile(path.join(dir, other), b); await git(['add', '--', other], {cwd:dir}); }
      if (f.mine) { await git(['checkout', '--ours', '--', file], {cwd:dir}); await git(['add', '--', file], {cwd:dir}); }
      else await git(['rm', '-q', '--', file], {cwd:dir, ok:[0, 128]});
    } else throw err('unknown', 'Unknown choice ' + choice);
    return {remaining:(await unmerged(dir)).length};
  }

  // Abort a sync with conflicts: back to exactly the committed local state.
  async function abort({dir}){
    if (!merging(dir)) return {aborted:false};
    await git(['merge', '--abort'], {cwd:dir});
    return {aborted:true};
  }

  // The two versions of a conflicted text file (for the compare view).
  async function versions({dir, file}){
    const show = async s => { const r = await git(['show', `:${s}:${file}`], {cwd:dir, ok:[0, 128], raw:true}); return r.code ? null : r.stdout.toString('utf8'); };
    return {mine:await show(2), theirs:await show(3), base:await show(1)};
  }

  return {findGit, parseProjectRef, isLinked, clone, status, sync, resolve, abort, versions, _git:git};
}

// Token storage encrypted with the OS (Electron safeStorage: DPAPI on Windows, Keychain on macOS).
function fileTokenStore(file, safeStorage){
  return {
    available:() => !!safeStorage?.isEncryptionAvailable?.(),
    async get(){ try { return safeStorage.decryptString(await fsp.readFile(file)); } catch(e) { return null; } },
    async set(token){
      token = String(token || '').trim();
      if (!/^[\w.-]{10,200}$/.test(token)) throw new SyncError('badtoken', 'This does not look like an Overleaf Git token (it starts with "olp_").');
      if (!safeStorage?.isEncryptionAvailable?.()) throw new SyncError('nocrypt', 'Secure storage is not available on this computer, so the token cannot be saved safely.');
      await fsp.mkdir(path.dirname(file), {recursive:true});
      const tmp = file + '.tmp'; await fsp.writeFile(tmp, safeStorage.encryptString(token)); await fsp.rename(tmp, file);
    },
    async clear(){ await fsp.rm(file, {force:true}); },
    async has(){ return fs.existsSync(file); }
  };
}

module.exports = {createOverleaf, fileTokenStore, parseProjectRef, classify, SyncError, MESSAGES, EXCLUDES};
