// Cortex – Electron main process.
// The renderer (index.html) is the same app that runs as a Claude artifact. Everything it used to get from
// claude.use("desktop") is provided here over IPC with the same API shape (see preload.js).
const {app, BrowserWindow, ipcMain, Menu, shell, dialog, protocol, net, clipboard, nativeImage, session, safeStorage} = require('electron');
const path = require('path'), fs = require('fs'), fsp = require('fs/promises'), os = require('os'), cp = require('child_process');
const {pathToFileURL} = require('url');

const DEV = !app.isPackaged;
const HOME = (DEV && process.env.CORTEX_HOME) || os.homedir();   // CORTEX_HOME: isolated test home (development only)
const DATA = path.join(HOME, 'Cortex');                  // all app data lives in ~/Cortex (settings, dictionary, templates)
app.setName('Cortex');
app.setAppUserModelId('de.faraz.cortex');
try { fs.mkdirSync(path.join(DATA, '.electron'), {recursive:true}); app.setPath('userData', path.join(DATA, '.electron')); } catch(e) {}
if (!app.requestSingleInstanceLock()) { app.quit(); return; }

const APP_DIR = path.join(__dirname, '..');
const RES = app.isPackaged ? process.resourcesPath : APP_DIR;
protocol.registerSchemesAsPrivileged([{scheme:'app', privileges:{standard:true, secure:true, supportFetchAPI:true, corsEnabled:true}}]);

const ex = p => { p = String(p); if (p === '~' || p.startsWith('~/') || p.startsWith('~\\')) p = HOME + p.slice(1); return path.normalize(p); };

/* ---------------- templates: copy the bundled ones to ~/Cortex/Vorlagen on first start ---------------- */
async function installTemplates(){
  const src = path.join(RES, 'vorlagen'), dst = path.join(DATA, 'Vorlagen');
  if (!fs.existsSync(src)) return;
  for (const name of await fsp.readdir(src)) {
    const to = path.join(dst, name);
    if (fs.existsSync(to)) continue;                          // never overwrite templates the user changed
    await fsp.cp(path.join(src, name), to, {recursive:true});
  }
}

/* ---------------- window ---------------- */
let win = null;
// every project tab is an iframe of index.html inside shell.html; the preload runs in each frame
const WEBPREFS = {preload:path.join(__dirname, 'preload.js'), contextIsolation:true, nodeIntegration:false, nodeIntegrationInSubFrames:true, sandbox:true, spellcheck:false};
// replies go to the frame that asked (a project tab), not only to the top window
const toFrame = e => { const f = e.senderFrame, wc = e.sender; return (...a) => { try { if (wc.isDestroyed()) return; if (f && !f.isDestroyed?.()) f.send(...a); else wc.send(...a); } catch(x) {} }; };
const safeLinks = w => {
  w.webContents.setWindowOpenHandler(({url}) => { if (/^https?:|^mailto:/.test(url)) shell.openExternal(url); return {action:'deny'}; });
  w.webContents.on('will-frame-navigate', ev => { if (!ev.url.startsWith('app://')) { ev.preventDefault(); if (/^https?:|^mailto:/.test(ev.url)) shell.openExternal(ev.url); } });
};
const statePath = path.join(DATA, '.electron', 'window.json');
function loadState(){ try { return JSON.parse(fs.readFileSync(statePath, 'utf8')); } catch(e) { return {width:1440, height:900}; } }
function saveState(){ if (!win || win.isDestroyed()) return; try { const b = win.getNormalBounds(); fs.writeFileSync(statePath, JSON.stringify({...b, max:win.isMaximized()})); } catch(e) {} }

function createWindow(){
  const s = loadState();
  win = new BrowserWindow({
    x:s.x, y:s.y, width:s.width || 1440, height:s.height || 900, minWidth:960, minHeight:600,
    title:'Cortex', backgroundColor:'#111315', show:false, autoHideMenuBar:true,
    icon:path.join(APP_DIR, 'build', 'icon.png'),
    webPreferences:WEBPREFS
  });
  if (s.max) win.maximize();
  win.setMenuBarVisibility(false);
  win.once('ready-to-show', () => (DEV && process.env.CORTEX_TEST) ? win.showInactive() : win.show());   // test runs open in the background
  win.on('close', saveState);
  safeLinks(win);
  if (DEV) { win.webContents.on("render-process-gone", (e, d) => console.log("[gone]", JSON.stringify(d))); win.webContents.on("did-navigate", (e, u) => console.log("[nav]", u)); win.webContents.on("did-frame-navigate", (e, u, c, t, main) => console.log("[fnav]", main, u)); }
  if (DEV) win.webContents.on("console-message", e => { if (e.level === "error" || e.level === "warning" || e.level === 2 || e.level === 3) console.log("[page]", e.message, (e.sourceId || "").split("/").pop() + ":" + e.lineNumber); });
  win.on('closed', () => { for (const w of pdfWins.values()) if (!w.isDestroyed()) w.close(); });
  win.loadURL('app://cortex/shell.html');
  // one quiet update check shortly after start (the result only shows as a small hint in the app)
  win.webContents.once('did-finish-load', () => setTimeout(() => { if (!updUnsupported() && UPD.state === 'idle') getUpdater().then(u => u.checkForUpdates()).catch(() => {}); }, 10000));
  // development only: CORTEX_TEST=<file.js> runs a script in the page, CORTEX_SHOT=<file.png> saves a screenshot
  if (DEV && process.env.CORTEX_TEST) win.webContents.once('did-finish-load', async () => {
    try {
      const code = fs.readFileSync(process.env.CORTEX_TEST, 'utf8');
      const r = await win.webContents.executeJavaScript(code, true);
      console.log('CORTEX_TEST_RESULT ' + JSON.stringify(r));
    } catch(e) { console.log('CORTEX_TEST_ERROR ' + (e.stack || e)); }
    if (process.env.CORTEX_SHOT) { const img = await win.webContents.capturePage(); fs.writeFileSync(process.env.CORTEX_SHOT, img.toPNG()); }
    if (process.env.CORTEX_QUIT) app.quit();
  });
}

app.on('second-instance', () => { if (win) { if (win.isMinimized()) win.restore(); win.focus(); } });
app.on('window-all-closed', () => app.quit());

app.whenReady().then(async () => {
  // app://cortex/<file> serves the renderer files (index.html, dict/, vendor/)
  protocol.handle('app', req => {
    const u = new URL(req.url);
    let rel = decodeURIComponent(u.pathname).replace(/^\/+/, '') || 'index.html';
    const file = path.normalize(path.join(APP_DIR, rel));
    if (!file.startsWith(APP_DIR)) return new Response('forbidden', {status:403});
    return net.fetch(pathToFileURL(file).toString());
  });
  // Offline: nothing but our own files may load. (Claude Code in the panel talks to the internet itself, not the page.)
  session.defaultSession.webRequest.onHeadersReceived((d, cb) => {
    cb({responseHeaders:{...d.responseHeaders, 'Content-Security-Policy':["default-src 'self' app:; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; worker-src 'self' blob:; connect-src 'self' app: data:"]}});
  });
  session.defaultSession.setPermissionRequestHandler((wc, perm, cb) => cb(perm === 'clipboard-sanitized-write' || perm === 'clipboard-read'));
  Menu.setApplicationMenu(null);
  await installTemplates().catch(e => console.error('templates', e));
  createWindow();
});

/* ---------------- IPC: the "desktop" API ---------------- */
// errors are returned as values (not thrown) so expected misses like a missing .aux file don't spam the console
const h = (ch, fn) => ipcMain.handle(ch, async (e, ...a) => { try { return {v:await fn(e, ...a)}; } catch(err) { return {err:{message:err?.message || String(err), code:err?.code, detail:err?.detail}}; } });
h('os:platform', () => process.platform);
h('os:homedir', () => HOME);
h('app:version', () => app.getVersion());
h('app:isPackaged', () => app.isPackaged);

h('fs:readFile', async (e, p, enc) => {
  if (enc === 'base64') return (await fsp.readFile(ex(p))).toString('base64');
  if (enc) return fsp.readFile(ex(p), 'utf8');
  return new Uint8Array(await fsp.readFile(ex(p)));
});
h('fs:writeFile', async (e, p, data, enc) => {
  if (enc === 'base64') return fsp.writeFile(ex(p), Buffer.from(data, 'base64'));
  return fsp.writeFile(ex(p), typeof data === 'string' ? data : Buffer.from(data));
});
h('fs:readdir', async (e, p) => (await fsp.readdir(ex(p), {withFileTypes:true})).map(d => ({name:d.name, isFile:d.isFile(), isDirectory:d.isDirectory(), isSymbolicLink:d.isSymbolicLink()})));
h('fs:stat', async (e, p) => { const s = await fsp.stat(ex(p)); return {size:s.size, mtimeMs:s.mtimeMs, isFile:s.isFile(), isDirectory:s.isDirectory()}; });
h('fs:exists', (e, p) => fs.existsSync(ex(p)));
h('fs:mkdir', (e, p, o) => fsp.mkdir(ex(p), o || {}));
h('fs:rm', (e, p, o) => fsp.rm(ex(p), o || {}));
h('fs:rename', (e, a, b) => fsp.rename(ex(a), ex(b)));
h('fs:copyFile', (e, a, b) => fsp.copyFile(ex(a), ex(b)));

h('shell:openPath', async (e, p) => { const r = await shell.openPath(ex(p)); if (r) throw new Error(r); });
h('shell:showItemInFolder', (e, p) => shell.showItemInFolder(ex(p)));
h('shell:trashItem', (e, p) => shell.trashItem(ex(p)));
h('shell:openExternal', (e, url) => /^https?:\/\//.test(url) ? shell.openExternal(url) : null);

h('clipboard:writeText', (e, t) => clipboard.writeText(String(t)));
h('clipboard:readText', () => clipboard.readText());
h('clipboard:readImage', () => { const im = clipboard.readImage(); return im.isEmpty() ? null : im.toPNG(); });
// files copied in Explorer / Finder (Ctrl+C on a file): their paths
h('clipboard:readFiles', () => {
  try {
    if (process.platform === 'win32') { const b = clipboard.readBuffer('FileNameW'); if (b?.length) return b.toString('ucs2').split('\0').filter(Boolean); }
    const u = clipboard.read('public.file-url') || clipboard.read('text/uri-list');
    if (u) return u.split(/\r?\n/).filter(x => x.startsWith('file:')).map(x => require('url').fileURLToPath(x));
  } catch(e) {}
  return [];
});

h('dialog:openDirectory', async (e, o = {}) => {
  const r = await dialog.showOpenDialog(win, {title:o.title || 'Choose folder', defaultPath:o.defaultPath ? ex(o.defaultPath) : undefined, properties:['openDirectory', 'createDirectory']});
  return r.canceled ? null : r.filePaths[0].replace(/\\/g, '/');
});

// open files (e.g. other PDFs to read next to your own)
h('dialog:openFiles', async (e, o = {}) => {
  const r = await dialog.showOpenDialog(BrowserWindow.fromWebContents(e.sender) || win, {title:o.title || 'Open', defaultPath:o.defaultPath ? ex(o.defaultPath) : app.getPath('documents'), filters:o.filters || [{name:'PDF', extensions:['pdf']}], properties:['openFile', ...(o.multi ? ['multiSelections'] : [])]});
  return r.canceled ? [] : r.filePaths.map(p => p.replace(/\\/g, '/'));
});

// "Download PDF": native save dialog (starts in Downloads), then copies the built PDF there
h('dialog:saveCopy', async (e, src, o = {}) => {
  const r = await dialog.showSaveDialog(BrowserWindow.fromWebContents(e.sender) || win, {title:o.title || 'Save as', defaultPath:path.join(app.getPath('downloads'), path.basename(String(o.name || path.basename(ex(src))))), filters:o.filters || [{name:'PDF', extensions:['pdf']}]});
  if (r.canceled || !r.filePath) return null;
  await fsp.copyFile(ex(src), r.filePath);
  return r.filePath.replace(/\\/g, '/');
});

h('window:setTitle', (e, t) => BrowserWindow.fromWebContents(e.sender)?.setTitle(String(t)));
h('window:print', () => new Promise(r => win.webContents.print({}, ok => r(ok))));
h('window:toggleDevTools', e => BrowserWindow.fromWebContents(e.sender)?.webContents.toggleDevTools());
h('window:focusMain', () => { if (win && !win.isDestroyed()) { if (win.isMinimized()) win.restore(); win.focus(); } });
// a panel (the PDF) in its own window, e.g. for a second screen
const pdfWins = new Map();
h('window:openPanel', (e, o = {}) => {
  const key = String(o.key || 'pdf'); const old = pdfWins.get(key);
  if (old && !old.isDestroyed()) { old.focus(); return true; }
  const w = new BrowserWindow({width:o.width || 820, height:o.height || 1000, x:o.x, y:o.y, minWidth:360, minHeight:300, title:o.title || 'Cortex PDF', backgroundColor:'#1c1c1e', autoHideMenuBar:true, icon:path.join(APP_DIR, 'build', 'icon.png'), webPreferences:WEBPREFS});
  w.setMenuBarVisibility(false); safeLinks(w);
  pdfWins.set(key, w); w.on('closed', () => pdfWins.delete(key));
  w.loadURL('app://cortex/' + (o.page || 'pdfwin.html') + '?' + new URLSearchParams(o.query || {}).toString());
  return true;
});
h('window:closePanel', (e, key) => { const w = pdfWins.get(String(key)); if (w && !w.isDestroyed()) w.close(); });

// native menus: the renderer sends a template where click handlers are replaced by numeric ids
function buildMenu(tpl, sender){
  return Menu.buildFromTemplate(tpl.map(it => {
    const o = {...it};
    if (it.submenu) o.submenu = buildMenu(it.submenu, sender);
    if (it.clickId != null) { const id = it.clickId; o.click = () => sender.send('menu:click', id); delete o.clickId; }
    return o;
  }));
}
h('menu:popup', (e, tpl) => { const send = toFrame(e); buildMenu(tpl, {send}).popup({window:BrowserWindow.fromWebContents(e.sender)}); });
h('menu:setApplicationMenu', () => {});    // Windows: no menu bar (shortcuts are handled in the page)

// child processes (TeX, synctex, biber …): spawn through the shell, stream output back to the renderer
const procs = new Map(); let pid = 0;
h('cp:spawn', (e, cmd, args, o = {}) => {
  const id = ++pid, send = toFrame(e);
  let p;
  try { p = cp.spawn(cmd, args || [], {cwd:o.cwd ? ex(o.cwd) : undefined, shell:o.shell !== false, windowsHide:true, env:{...process.env, ...(o.env || {})}}); }
  catch(err) { setTimeout(() => send('cp:event', id, 'error', err.message), 0); return id; }
  procs.set(id, p);
  p.stdout?.on('data', d => send('cp:event', id, 'stdout', d.toString()));
  p.stderr?.on('data', d => send('cp:event', id, 'stderr', d.toString()));
  p.stdin?.on('error', () => {});
  p.on('error', err => send('cp:event', id, 'error', err.message));
  p.on('close', code => { procs.delete(id); send('cp:event', id, 'close', code); });
  return id;
});
h('cp:kill', (e, id) => {
  const p = procs.get(id); if (!p) return;
  if (process.platform === 'win32') cp.exec(`taskkill /pid ${p.pid} /T /F`, () => {}); else p.kill('SIGKILL');
});
h('cp:write', (e, id, data) => procs.get(id)?.stdin?.write(data));
h('cp:end', (e, id) => procs.get(id)?.stdin?.end());

/* ---------------- Claude panel: a real terminal (node-pty) running Claude Code ---------------- */
let pty = null; try { pty = require('node-pty'); } catch(e) { try { pty = require('@lydell/node-pty'); } catch(e2) {} }
const terms = new Map(); let tid = 0;
h('pty:available', () => !!pty);
h('pty:spawn', (e, o = {}) => {
  if (!pty) throw new Error('Terminal support (node-pty) is not available in this build.');
  const id = ++tid, send = toFrame(e);
  const shellCmd = process.platform === 'win32' ? (process.env.COMSPEC || 'cmd.exe') : (process.env.SHELL || '/bin/bash');
  const t = pty.spawn(o.file || shellCmd, o.args || [], {name:'xterm-256color', cols:o.cols || 100, rows:o.rows || 30, cwd:o.cwd ? ex(o.cwd) : HOME, env:{...process.env, ...(o.env || {}), TERM:'xterm-256color', COLORTERM:'truecolor'}});
  terms.set(id, t);
  t.onData(d => send('pty:data', id, d));
  t.onExit(({exitCode}) => { terms.delete(id); send('pty:exit', id, exitCode); });
  return id;
});
h('pty:write', (e, id, d) => terms.get(id)?.write(d));
h('pty:resize', (e, id, c, r) => { try { terms.get(id)?.resize(Math.max(2, c), Math.max(2, r)); } catch(x) {} });
// on Windows, node-pty's own kill() starts a helper that can crash when the console is already gone → taskkill the tree
const killTerm = t => { try { if (process.platform === 'win32') cp.exec(`taskkill /pid ${t.pid} /T /F`, {windowsHide:true}, () => {}); else t.kill(); } catch(x) {} };
h('pty:kill', (e, id) => { const t = terms.get(id); if (t) killTerm(t); terms.delete(id); });
app.on('before-quit', () => { for (const t of terms.values()) killTerm(t); for (const p of procs.values()) { try { p.kill(); } catch(e) {} } });

// where is the Claude Code CLI? (PATH, npm global, native installer)
h('claude:find', async () => {
  const cands = process.platform === 'win32'
    ? [path.join(os.homedir(), '.local', 'bin', 'claude.exe'), path.join(process.env.APPDATA || '', 'npm', 'claude.cmd'), path.join(process.env.LOCALAPPDATA || '', 'Programs', 'claude', 'claude.exe')]
    : [path.join(os.homedir(), '.local', 'bin', 'claude'), '/usr/local/bin/claude', '/opt/homebrew/bin/claude'];
  for (const c of cands) if (c && fs.existsSync(c)) return c;
  return new Promise(r => cp.exec(process.platform === 'win32' ? 'where claude' : 'command -v claude', {windowsHide:true}, (err, out) => r(err ? null : (out.split(/\r?\n/).find(Boolean) || null))));
});
h('net:online', () => new Promise(r => { require('dns').lookup('api.anthropic.com', err => r(!err)); }));

/* ---------------- Claude Code sessions (same store the CLI and the VS Code extension use: ~/.claude/projects) ---------------- */
async function sessionDirs(cwd){
  const root = path.join(os.homedir(), '.claude', 'projects');
  const want = path.resolve(ex(cwd)).replace(/[^a-zA-Z0-9]/g, '-').toLowerCase();
  try { return (await fsp.readdir(root)).filter(n => n.toLowerCase() === want).map(n => path.join(root, n)); } catch(e) { return []; }
}
const textOf = c => typeof c === 'string' ? c : Array.isArray(c) ? c.filter(b => b?.type === 'text').map(b => b.text).join('\n') : '';
const cleanPrompt = t => String(t || '').replace(/\n*\[Cortex:[^\]]*\]\s*$/, '').replace(/<attached-file[\s\S]*?<\/attached-file>/g, '').trim();
async function readSessionLines(file, max){
  const st = await fsp.stat(file);
  let txt;
  if (!max || st.size <= max) txt = await fsp.readFile(file, 'utf8');
  else { const fh = await fsp.open(file, 'r'); const b = Buffer.alloc(max); await fh.read(b, 0, max, 0); await fh.close(); txt = b.toString('utf8'); }
  const out = [];
  for (const l of txt.split('\n')) { if (!l.trim()) continue; try { out.push(JSON.parse(l)); } catch(e) {} }
  return {st, lines:out};
}
h('claude:sessions', async (e, cwd) => {
  const list = [];
  for (const dir of await sessionDirs(cwd)) {
    for (const n of await fsp.readdir(dir).catch(() => [])) {
      if (!n.endsWith('.jsonl')) continue;
      const file = path.join(dir, n);
      try {
        const {st, lines} = await readSessionLines(file, 4 * 1024 * 1024);
        let title = '', first = '', count = 0;
        for (const m of lines) {
          if (m.type === 'custom-title' && m.customTitle) title = m.customTitle;
          else if (m.type === 'summary' && m.summary && !title) title = m.summary;
          else if (m.type === 'user' && !m.isMeta && !m.isSidechain) {
            const t = cleanPrompt(textOf(m.message?.content));
            if (t && !t.startsWith('<')) { count++; if (!first) first = t; }
          }
        }
        if (!count) continue;                                   // empty or tool-only sessions
        list.push({id:n.slice(0, -6), title:(title || first).replace(/\s+/g, ' ').slice(0, 120), mtime:st.mtimeMs, prompts:count});
      } catch(err) {}
    }
  }
  return list.sort((a, b) => b.mtime - a.mtime).slice(0, 60);
});
h('claude:transcript', async (e, cwd, id) => {
  if (!/^[\w-]+$/.test(String(id))) throw new Error('bad session id');
  for (const dir of await sessionDirs(cwd)) {
    const file = path.join(dir, id + '.jsonl');
    if (!fs.existsSync(file)) continue;
    const {lines} = await readSessionLines(file);
    return lines.filter(m => (m.type === 'user' || m.type === 'assistant') && !m.isSidechain && !m.isMeta && m.message)
      .map(m => ({type:m.type, content:m.message.content, id:m.message.id}));
  }
  return [];
});

/* ---------------- updates from GitHub releases ----------------
   Only on request (Settings → Updates, plus one quiet check a few seconds after start): Cortex stays offline otherwise.
   electron-updater compares the version in latest.yml of the newest release with this one; nothing is downloaded when
   it is not newer. The installer is fetched differentially (blockmap: only the changed blocks), then installed when
   the user clicks "Restart & update". The repository is private, so a GitHub token is needed: GH_TOKEN / GITHUB_TOKEN
   or the token of the GitHub CLI (`gh auth token`). Projects and settings in ~/Cortex are never touched by an update. */
const UPD = {state:'idle', version:null, percent:0, error:null, notes:'', ready:false};
let updater = null;
const updSend = () => { for (const w of BrowserWindow.getAllWindows()) { try { w.webContents.send('upd:event', {...UPD, current:app.getVersion()}); } catch(e) {} } };
const updSet = o => { Object.assign(UPD, o); updSend(); };
function ghToken(){
  if (process.env.GH_TOKEN || process.env.GITHUB_TOKEN) return Promise.resolve(process.env.GH_TOKEN || process.env.GITHUB_TOKEN);
  return new Promise(r => cp.execFile('gh', ['auth', 'token'], {windowsHide:true, timeout:8000}, (err, out) => r(err ? null : String(out).trim() || null)));
}
function updUnsupported(){
  if (!app.isPackaged) return 'Updates only work in the installed app (not when running from the source code).';
  if (process.env.PORTABLE_EXECUTABLE_FILE) return 'The portable version cannot update itself. Install Cortex with Cortex-Setup-x.y.z.exe to get automatic updates.';
  if (process.platform !== 'win32') return 'Automatic updates are only available on Windows.';
  return null;
}
const updFriendly = e => {
  const m = String(e?.message || e || '');
  if (/ENOTFOUND|EAI_AGAIN|ECONNREFUSED|ETIMEDOUT|net::ERR_/i.test(m)) return 'No connection to GitHub. Check your internet connection and try again.';
  if (/\b(401|403|404)\b|Bad credentials|Not Found|authentication/i.test(m)) return 'GitHub refused access to the releases. The repository is private: sign in once with the GitHub CLI (gh auth login) or set GH_TOKEN, then try again.';
  if (/latest\.yml/i.test(m)) return 'The newest release has no update information (latest.yml). It has to be installed manually once.';
  return m.split('\n')[0].slice(0, 300);
};
async function getUpdater(){
  if (updater) return updater;
  const {autoUpdater} = require('electron-updater');
  const token = await ghToken();
  autoUpdater.autoDownload = false;
  autoUpdater.autoInstallOnAppQuit = false;
  autoUpdater.allowPrerelease = false;
  autoUpdater.logger = null;
  autoUpdater.setFeedURL({provider:'github', owner:'ahmFaraz4', repo:'cortex', ...(token ? {private:true, token} : {})});
  autoUpdater.on('checking-for-update', () => updSet({state:'checking', error:null}));
  autoUpdater.on('update-available', i => updSet({state:'available', version:i.version, notes:typeof i.releaseNotes === 'string' ? i.releaseNotes.replace(/<[^>]+>/g, '').slice(0, 2000) : ''}));
  autoUpdater.on('update-not-available', i => updSet({state:'latest', version:i?.version || app.getVersion()}));
  autoUpdater.on('download-progress', p => updSet({state:'downloading', percent:Math.round(p.percent || 0)}));
  autoUpdater.on('update-downloaded', i => updSet({state:'ready', version:i.version, percent:100, ready:true}));
  autoUpdater.on('error', e => updSet({state:'error', error:updFriendly(e)}));
  return updater = autoUpdater;
}
h('upd:state', () => ({...UPD, current:app.getVersion(), unsupported:updUnsupported()}));
h('upd:check', async () => {
  const no = updUnsupported(); if (no) { updSet({state:'error', error:no}); return {...UPD, current:app.getVersion(), unsupported:no}; }
  if (UPD.state === 'downloading' || UPD.state === 'ready') return {...UPD, current:app.getVersion()};
  try { await (await getUpdater()).checkForUpdates(); } catch(e) { updSet({state:'error', error:updFriendly(e)}); }
  return {...UPD, current:app.getVersion()};
});
h('upd:download', async () => {
  if (UPD.state !== 'available') return UPD;
  updSet({state:'downloading', percent:0});
  try { await (await getUpdater()).downloadUpdate(); } catch(e) { updSet({state:'error', error:updFriendly(e)}); }
  return UPD;
});
h('upd:install', async () => {
  if (!UPD.ready) throw new Error('No update has been downloaded yet.');
  // open documents are saved by the page before it calls this; quit, install silently, start the new version
  setImmediate(() => { for (const t of terms.values()) killTerm(t); updater.quitAndInstall(true, true); });
  return true;
});

/* ---------------- Overleaf sync (Git bridge) – the only network use besides Claude and updates, and only on demand ---------------- */
// see electron/overleaf.js; the token is kept encrypted with Windows DPAPI (safeStorage), never in settings or the project
const OL = (() => {
  const {createOverleaf, fileTokenStore} = require('./overleaf.js');
  const tokens = fileTokenStore(path.join(DATA, '.electron', 'overleaf-token.bin'), safeStorage);
  const logFile = path.join(DATA, '.electron', 'overleaf.log');
  const log = line => { try { fs.appendFileSync(logFile, new Date().toISOString() + ' ' + line + '\n'); if (fs.statSync(logFile).size > 1e6) fs.renameSync(logFile, logFile + '.old'); } catch(e) {} };
  // CORTEX_OVERLEAF_BASE: local stand-in for git.overleaf.com in end-to-end tests (development builds only)
  return {api:createOverleaf({tokenStore:tokens, log, baseUrl:(DEV && process.env.CORTEX_OVERLEAF_BASE) || undefined}), tokens};
})();
h('ol:tokenState', async () => ({saved:await OL.tokens.has(), secure:OL.tokens.available()}));
h('ol:tokenSet', (e, t) => OL.tokens.set(t));
h('ol:tokenClear', () => OL.tokens.clear());
h('ol:git', async () => !!(await OL.api.findGit()));
h('ol:parse', (e, ref) => OL.api.parseProjectRef(ref));
h('ol:clone', (e, ref, dir) => OL.api.clone({ref, dir:ex(dir)}));
h('ol:status', (e, dir) => OL.api.status(ex(dir)));
h('ol:sync', (e, dir) => OL.api.sync({dir:ex(dir)}));
h('ol:resolve', (e, dir, file, choice) => OL.api.resolve({dir:ex(dir), file, choice}));
h('ol:abort', (e, dir) => OL.api.abort({dir:ex(dir)}));
h('ol:versions', (e, dir, file) => OL.api.versions({dir:ex(dir), file}));
