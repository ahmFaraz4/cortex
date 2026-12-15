// Cortex – Electron main process.
// The renderer (index.html) is the same app that runs as a Claude artifact. Everything it used to get from
// claude.use("desktop") is provided here over IPC with the same API shape (see preload.js).
const {app, BrowserWindow, ipcMain, Menu, shell, dialog, protocol, net, clipboard, nativeImage, session, safeStorage, screen} = require('electron');
const path = require('path'), fs = require('fs'), fsp = require('fs/promises'), os = require('os'), cp = require('child_process');
const {pathToFileURL} = require('url');

const DEV = !app.isPackaged;
const HOME = (DEV && process.env.CORTEX_HOME) || os.homedir();   // CORTEX_HOME: isolated test home (development only)
const DATA = path.join(HOME, 'Cortex');                  // all app data lives in ~/Cortex (settings, dictionary, templates)
// started through electron/boot.js: it may run this file from an app update in ~/Cortex/.electron/app-updates/<version>/
const BOOT = global.cortexBoot || null;
const VERSION = BOOT?.version || app.getVersion();       // app.getVersion() stays the installed version (installer, electron-updater)
const nodeRequire = BOOT?.require || require;              // node_modules (node-pty, electron-updater) always come from the installed app
app.setName('Cortex');
app.setAppUserModelId('de.faraz.cortex');                  // = build.appId, the installer writes the same AUMID into the shortcuts (taskbar pin)
try { fs.mkdirSync(path.join(DATA, '.electron'), {recursive:true}); app.setPath('userData', path.join(DATA, '.electron')); } catch(e) {}
if (!BOOT?.locked && !app.requestSingleInstanceLock()) { app.quit(); return; }

// TeX on Windows: if the TeX bin folder dropped out of PATH (installers that rewrite PATH, or Cortex started before
// TeX was installed), append the usual TeX Live / MiKTeX bin folders that exist. Appended, so PATH order still wins.
if (process.platform === 'win32') try {
  const cur = (process.env.PATH || '').split(';').filter(Boolean), have = new Set(cur.map(p => p.replace(/\\+$/, '').toLowerCase()));
  const cand = [];
  try { for (const y of fs.readdirSync('C:\\texlive').filter(d => /^\d{4}$/.test(d)).sort().reverse()) for (const b of ['windows', 'win64', 'win32']) cand.push(path.join('C:\\texlive', y, 'bin', b)); } catch(e) {}
  for (const base of [path.join(process.env.LOCALAPPDATA || '', 'Programs'), process.env.ProgramFiles || 'C:\\Program Files']) cand.push(path.join(base, 'MiKTeX', 'miktex', 'bin', 'x64'));
  const add = cand.filter(d => !have.has(d.toLowerCase()) && fs.existsSync(path.join(d, 'pdflatex.exe')));
  if (add.length && !cur.some(p => fs.existsSync(path.join(p, 'pdflatex.exe')))) process.env.PATH = [...cur, add[0]].join(';');
} catch(e) {}

const APP_DIR = path.join(__dirname, '..');                // the installed app, or the app-update folder (renderer files are served from here)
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
    frame:false,                     // no Windows title bar: shell.html slides its own one down from the top edge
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
  // the window loaded: an app update counts as working (boot.js), old app-update folders can go
  win.webContents.once('did-finish-load', () => { try { BOOT?.markGood?.(); } catch(e) {} setTimeout(updCleanup, 15000); });
  // one quiet update check shortly after start (the result only shows as a small hint in the app)
  win.webContents.once('did-finish-load', () => setTimeout(() => { if (!updUnsupported() && UPD.state === 'idle') updCheck().catch(() => {}); }, 10000));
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
h('app:version', () => VERSION);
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
h('window:minimize', e => BrowserWindow.fromWebContents(e.sender)?.minimize());
h('window:toggleMaximize', e => { const w = BrowserWindow.fromWebContents(e.sender); if (w) { if (w.isMaximized()) w.unmaximize(); else w.maximize(); } });
// where the mouse is, relative to the window's content (the hidden title bar and sidebar slide away when it leaves)
h('window:cursor', e => { const w = BrowserWindow.fromWebContents(e.sender); if (!w) return null; const p = screen.getCursorScreenPoint(), b = w.getContentBounds(); return {x:p.x - b.x, y:p.y - b.y, w:b.width, h:b.height, max:w.isMaximized() || w.isFullScreen()}; });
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
let pty = null; try { pty = nodeRequire('node-pty'); } catch(e) { try { pty = nodeRequire('@lydell/node-pty'); } catch(e2) {} }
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
const sessKey = cwd => path.resolve(ex(cwd)).replace(/[^a-zA-Z0-9]/g, '-').toLowerCase();
async function sessionDirs(cwd){
  const root = path.join(os.homedir(), '.claude', 'projects');
  const want = path.resolve(ex(cwd)).replace(/[^a-zA-Z0-9]/g, '-').toLowerCase();
  // the project folder itself, plus chats started in a subfolder of it (e.g. a Claude Code worktree under .claude/worktrees);
  // subfolder matches are confirmed per chat by its recorded cwd (the folder-name encoding alone is ambiguous)
  try { return (await fsp.readdir(root)).filter(n => { const l = n.toLowerCase(); return l === want || l.startsWith(want + '-'); }).map(n => path.join(root, n)); } catch(e) { return []; }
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
        if (path.basename(dir).toLowerCase() !== sessKey(cwd)) {      // subfolder match: the chat must really have run inside the project
          const c = lines.find(m => m.cwd)?.cwd, base = path.resolve(ex(cwd)).toLowerCase();
          if (!c || !(path.resolve(c).toLowerCase() + path.sep).startsWith(base + path.sep)) continue;
        }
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
   Two ways, decided per release:
   - app update (the usual case): the release carries cortex-app.json + cortex-app-X.Y.Z.pack with only our own files
     (renderer, electron/*.js, dict, vendor). If it fits the installed Electron/native modules (appupdate.js →
     shellCompat), the pack (a few MB) is downloaded, checked (sha512) and unpacked to ~/Cortex/.electron/app-updates/;
     "Restart & update" just relaunches Cortex and electron/boot.js starts the new files. No installer runs, so
     shortcuts, the taskbar pin and the install folder stay exactly as they are.
   - full install (Electron or native modules changed, or a release without app pack): electron-updater compares latest.yml
     with the installed version, fetches the installer differentially (blockmap) and runs it on "Restart & update".
   The repository is public, so no sign-in is needed. If a GitHub token is available (GH_TOKEN / GITHUB_TOKEN or the
   token of the GitHub CLI, `gh auth token`), it is used for a higher API limit and only kept in memory. Projects and settings in ~/Cortex are never touched by an update. */
const AU = require('./appupdate.js');
const UPD_DIR = path.join(DATA, '.electron', 'app-updates');
const REPO = {owner:'ahmFaraz4', repo:'cortex'};
const UPD = {state:'idle', version:null, percent:0, error:null, notes:'', ready:false, mode:null, size:0};
let updater = null, appRel = null;     // appRel: the app update found by the last check {manifest, pack}
const updSend = () => { for (const w of BrowserWindow.getAllWindows()) { try { w.webContents.send('upd:event', {...UPD, current:VERSION}); } catch(e) {} } };
const updSet = o => { Object.assign(UPD, o); updSend(); };
const updLog = line => { try { fs.mkdirSync(UPD_DIR, {recursive:true}); const f = path.join(UPD_DIR, 'update.log'); fs.appendFileSync(f, new Date().toISOString() + ' ' + line + '\n'); if (fs.statSync(f).size > 2e5) fs.renameSync(f, f + '.old'); } catch(e) {} };
if (BOOT?.skipped?.length) updLog('skipped app updates: ' + BOOT.skipped.map(([v, why]) => v + ' (' + why + ')').join(', '));
if (BOOT?.override) updLog('running app update ' + BOOT.override + ' on installed ' + app.getVersion());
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
  if (/ENOTFOUND|EAI_AGAIN|ECONNREFUSED|ECONNRESET|ETIMEDOUT|net::ERR_/i.test(m)) return 'No connection to GitHub. Check your internet connection and try again.';
  if (/\b(401|403|404)\b|Bad credentials|Not Found|authentication/i.test(m)) return 'GitHub refused access to the releases (possibly a temporary limit). Please try again later.';
  if (/latest\.yml/i.test(m)) return 'The newest release has no update information (latest.yml). It has to be installed manually once.';
  if (/checksum mismatch|damaged|not a Cortex app pack/i.test(m)) return 'The downloaded update was damaged. Please try again.';
  return m.split('\n')[0].slice(0, 300);
};
const ghHeaders = (token, accept) => ({Accept:accept, 'X-GitHub-Api-Version':'2022-11-28', ...(token ? {Authorization:'Bearer ' + token} : {})});
const shellInfo = () => ({version:app.getVersion(), electron:process.versions.electron, fingerprint:AU.shellFingerprint(BOOT?.packagedDir || APP_DIR)});
async function getUpdater(){
  if (updater) return updater;
  const {autoUpdater} = nodeRequire('electron-updater');
  const token = await ghToken();
  autoUpdater.autoDownload = false;
  autoUpdater.autoInstallOnAppQuit = false;
  autoUpdater.allowPrerelease = false;
  autoUpdater.logger = null;
  autoUpdater.setFeedURL({provider:'github', owner:REPO.owner, repo:REPO.repo, ...(token ? {private:true, token} : {})});
  autoUpdater.on('checking-for-update', () => updSet({state:'checking', error:null}));
  // electron-updater compares with the installed version; an app update may already be newer than that
  autoUpdater.on('update-available', i => AU.cmpVer(i.version, VERSION) <= 0 ? updSet({state:'latest', version:VERSION})
    : updSet({state:'available', mode:'full', version:i.version, notes:typeof i.releaseNotes === 'string' ? i.releaseNotes.replace(/<[^>]+>/g, '').slice(0, 2000) : ''}));
  autoUpdater.on('update-not-available', () => updSet({state:'latest', version:VERSION}));
  autoUpdater.on('download-progress', p => updSet({state:'downloading', percent:Math.round(p.percent || 0)}));
  autoUpdater.on('update-downloaded', i => updSet({state:'ready', mode:'full', version:i.version, percent:100, ready:true}));
  autoUpdater.on('error', e => updSet({state:'error', error:updFriendly(e)}));
  return updater = autoUpdater;
}
// newest release: app update if it has one that runs on this installation, otherwise the full installer
async function updCheck(){
  updSet({state:'checking', error:null});
  const token = await ghToken();
  const rel = JSON.parse((await AU.request(`https://api.github.com/repos/${REPO.owner}/${REPO.repo}/releases/latest`, {headers:ghHeaders(token, 'application/vnd.github+json')})).toString('utf8'));
  const assets = Array.isArray(rel.assets) ? rel.assets : [];
  const notes = String(rel.body || '').replace(/<[^>]+>/g, '').slice(0, 2000);
  const mAsset = assets.find(a => a.name === AU.MANIFEST);
  let manifest = null, why = 'the release has no app update';
  if (mAsset) {
    try { manifest = JSON.parse((await AU.request(mAsset.url, {headers:ghHeaders(token, 'application/octet-stream'), maxBytes:1e6})).toString('utf8')); why = AU.checkManifest(manifest); }
    catch(e) { why = 'manifest unreadable (' + e.message + ')'; }
  }
  if (manifest && !why) {
    if (AU.cmpVer(manifest.version, VERSION) <= 0) { appRel = null; updSet({state:'latest', version:VERSION, mode:null}); return; }
    const pack = assets.find(a => a.name === manifest.file);
    why = !pack ? 'the app pack is missing in the release'
      : AU.readBad(UPD_DIR).includes(manifest.version) ? manifest.version + ' failed to start as an app update'
      : AU.shellCompat(manifest, shellInfo());
    if (!why) {
      appRel = {manifest, pack};
      const ready = !!AU.readInstalled(path.join(UPD_DIR, manifest.version));   // downloaded before, not restarted yet
      updSet({state:ready ? 'ready' : 'available', mode:'app', version:manifest.version, size:manifest.size, notes, ready, percent:ready ? 100 : 0});
      return;
    }
  }
  appRel = null;
  updLog('full install needed for ' + (manifest?.version || rel.tag_name || '?') + ': ' + why);
  updSet({mode:'full'});
  await (await getUpdater()).checkForUpdates();
}
async function updDownloadApp(){
  const {manifest, pack} = appRel;
  const token = await ghToken();
  let last = -1;
  const gz = await AU.request(pack.url, {headers:ghHeaders(token, 'application/octet-stream'), maxBytes:manifest.size + 1024, timeout:60000, onProgress:(got, total) => {
    const p = Math.min(99, Math.floor(100 * got / (total || manifest.size))); if (p !== last) { last = p; updSet({percent:p}); }
  }});
  AU.installPack(UPD_DIR, manifest, gz);
  updLog('downloaded app update ' + manifest.version);
  updSet({state:'ready', percent:100, ready:true});
}
function updCleanup(){
  if (!app.isPackaged) return;
  try { const r = AU.cleanup({dir:UPD_DIR, running:VERSION, installed:app.getVersion()}); if (r.length) updLog('removed ' + r.join(', ')); } catch(e) {}
}
h('upd:state', () => ({...UPD, current:VERSION, unsupported:updUnsupported()}));
h('upd:check', async () => {
  const no = updUnsupported(); if (no) { updSet({state:'error', error:no}); return {...UPD, current:VERSION, unsupported:no}; }
  if (UPD.state === 'downloading' || UPD.state === 'ready') return {...UPD, current:VERSION};
  try { await updCheck(); } catch(e) { updSet({state:'error', error:updFriendly(e)}); }
  return {...UPD, current:VERSION};
});
h('upd:download', async () => {
  if (UPD.state !== 'available') return UPD;
  updSet({state:'downloading', percent:0});
  try { if (UPD.mode === 'app' && appRel) await updDownloadApp(); else await (await getUpdater()).downloadUpdate(); }
  catch(e) { updSet({state:'error', error:updFriendly(e)}); }
  return UPD;
});
h('upd:install', async () => {
  if (!UPD.ready) throw new Error('No update has been downloaded yet.');
  // open documents are saved by the page before it calls this
  if (UPD.mode === 'app') {
    // app update: just start again, boot.js picks the new version (no installer, shortcuts untouched)
    setImmediate(() => {
      for (const t of terms.values()) killTerm(t);
      for (const p of procs.values()) { try { p.kill(); } catch(e) {} }
      saveState();
      setTimeout(() => { app.relaunch(); app.exit(0); }, 300);
    });
  } else {
    // full update: quit, install silently, start the new version
    setImmediate(() => { for (const t of terms.values()) killTerm(t); updater.quitAndInstall(true, true); });
  }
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
  return {api:createOverleaf({tokenStore:tokens, log, baseUrl:(DEV && process.env.CORTEX_OVERLEAF_BASE) || undefined,
    beforePush:({projectId}) => OLWEB.ensureReview(projectId).catch(e => ({state:'failed', detail:String(e?.message || e)}))}), tokens, log};
})();

/* Overleaf web session – only for "upload as tracked changes (Review)".
   Git pushes become tracked changes in Overleaf when track changes is on for the pushing user (Overleaf applies the
   Git-bridge snapshot with that user's id). The Git token cannot switch that, so the user signs in to overleaf.com once
   in an embedded window; its cookies live only in the separate partition persist:overleaf (never read by Cortex, no
   password ever passes through Cortex). Before a push Cortex turns track changes ON for the user's own account in that
   project, exactly like the Editing→Reviewing switch in the Overleaf editor does, and leaves it on.
   Note: the strict CSP above is installed on session.defaultSession only, so it does not touch this partition. */
const OLWEB = (() => {
  const SITE = 'https://www.overleaf.com';
  const SSO_POPUP = /(^|\.)(overleaf\.com|google\.com|orcid\.org|apple\.com|microsoftonline\.com|live\.com)$/i;
  let ses = null, loginWin = null, loginP = null;
  const S = () => {
    if (ses) return ses;
    ses = session.fromPartition('persist:overleaf');
    // no user-agent tricks: if Google blocks sign-in in an embedded window, sign in with email/password or your institution instead
    ses.setPermissionRequestHandler((wc, perm, cb) => cb(false));
    return ses;
  };
  const unesc = s => s.replace(/&quot;/g, '"').replace(/&#39;|&#x27;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');
  const meta = (html, name) => {
    const tag = new RegExp(`<meta[^>]*\\bname=["']${name}["'][^>]*>`, 'i').exec(html); if (!tag) return null;
    const c = /\bcontent="([^"]*)"/i.exec(tag[0]) || /\bcontent='([^']*)'/i.exec(tag[0]);
    return c ? unesc(c[1]) : null;
  };
  const go = (url, {timeout = 30000, ...init} = {}) => {
    const ac = new AbortController(), t = setTimeout(() => ac.abort(), timeout);
    return S().fetch(url, {credentials:'include', redirect:'follow', cache:'no-store', ...init, signal:ac.signal}).finally(() => clearTimeout(t));
  };
  // an HTML page of overleaf.com with the session; signedIn = not bounced to /login and a user id in the page
  async function page(pathname){
    const r = await go(SITE + pathname, {headers:{Accept:'text/html'}});
    const html = await r.text(), final = new URL(r.url || SITE + pathname);
    const userId = meta(html, 'ol-user_id') || '';
    return {status:r.status, html, signedIn:!/^\/login\b/.test(final.pathname) && /^[0-9a-f]{24}$/i.test(userId), userId, email:meta(html, 'ol-usersEmail') || '', csrf:meta(html, 'ol-csrfToken') || ''};
  }
  // the e-mail shown in Settings (no secret); the session itself is only the partition's cookies
  const infoFile = path.join(DATA, '.electron', 'overleaf-web.json');
  const remember = email => { try { if (email) fs.writeFileSync(infoFile, JSON.stringify({email})); else fs.rmSync(infoFile, {force:true}); } catch(e) {} };
  // verify = ask overleaf.com (network); otherwise offline: is there an Overleaf session cookie at all?
  async function state(verify){
    if (!verify) {
      const c = await S().cookies.get({domain:'overleaf.com'}).catch(() => []);
      if (!c.some(x => /sess/i.test(x.name))) return {signedIn:false};
      let email = ''; try { email = JSON.parse(fs.readFileSync(infoFile, 'utf8')).email || ''; } catch(e) {}
      return {signedIn:true, email, verified:false};
    }
    try { const p = await page('/project'); remember(p.signedIn ? p.email : ''); return p.signedIn ? {signedIn:true, email:p.email, verified:true} : {signedIn:false}; }
    catch(e) { return {signedIn:null, error:String(e?.message || e)}; }    // offline: unknown
  }

  // Overleaf's real-time service (socket.io 0.9, xhr-polling transport) delivers the project's current per-user track
  // changes map in "joinProjectResponse" – it is not in the HTML page. Needed because the track_changes route takes the
  // whole map (the Overleaf editor itself always sends {...everyone, me:true}); sending only {me:true} could wipe
  // colleagues' Review settings.
  async function socket(projectId, wsUrl){
    const u = new URL(wsUrl || '/socket.io', SITE), base = u.origin + u.pathname.replace(/\/+$/, '');
    const q = () => `projectId=${projectId}&t=${Date.now()}`;
    const hs = await go(`${base}/1/?${q()}`);
    const hsText = await hs.text();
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
    const queue = [];
    async function next(deadline){
      while (!queue.length) {
        if (Date.now() > deadline) throw new Error('real-time: no answer in time');
        const r = await go(`${url}?${q()}`, {timeout:Math.max(2000, Math.min(25000, deadline - Date.now()))});
        if (!r.ok) throw new Error(`real-time poll HTTP ${r.status}`);
        for (const pkt of decode(await r.text())) {
          const m = /^(\d):([^:]*):([^:]*):?([\s\S]*)$/.exec(pkt); if (!m) continue;
          if (m[1] === '0') throw new Error('real-time: disconnected');
          if (m[1] === '7') throw new Error('real-time error: ' + m[4]);
          if (m[1] === '5') { try { queue.push(JSON.parse(m[4])); } catch(e) {} }
        }
      }
      return queue.shift();
    }
    async function waitFor(name, ms){
      const deadline = Date.now() + ms;
      for (;;) {
        const ev = await next(deadline);
        if (ev?.name === 'connectionRejected') throw new Error('Overleaf refused the connection: ' + JSON.stringify(ev.args?.[0]?.message || ev.args?.[0] || ''));
        if (ev?.name === name) return ev.args?.[0];
      }
    }
    const close = () => go(`${url}?disconnect=1&${q()}`, {timeout:5000}).then(r => r.text()).catch(() => {});
    return {waitFor, close};
  }

  // → {state:'ok'} | {state:'notsignedin'} | {state:'failed', detail}
  async function ensureReview(projectId){
    if (!/^[0-9a-f]{24}$/i.test(String(projectId || ''))) return {state:'failed', detail:'Unknown Overleaf project id.'};
    const p = await page('/project/' + projectId);
    if (!p.signedIn) { remember(''); return {state:'notsignedin'}; }
    remember(p.email);
    if (p.status === 403 || p.status === 404) return {state:'failed', detail:`Your Overleaf account has no access to this project (HTTP ${p.status}).`};
    if (!p.csrf) return {state:'failed', detail:'The Overleaf project page did not contain a CSRF token.'};
    const io = await socket(projectId, meta(p.html, 'ol-wsUrl'));
    try {
      const join = await io.waitFor('joinProjectResponse', 30000);
      const proj = join?.project || {}, tcs = proj.trackChangesState;
      if (join?.permissionsLevel === 'readOnly') return {state:'failed', detail:'You can only view this Overleaf project.'};
      if (tcs === true || (tcs && typeof tcs === 'object' && tcs[p.userId] === true)) { OL.log('review: track changes already on'); return {state:'ok'}; }
      if (proj.features && proj.features.trackChanges === false) return {state:'failed', detail:'Track changes is not available for this project on Overleaf (it depends on the project owner’s plan).'};
      const members = {};
      if (tcs && typeof tcs === 'object') for (const [k, v] of Object.entries(tcs)) if (k !== '__guests__') members[k] = v;
      members[p.userId] = true;
      const r = await go(`${SITE}/project/${projectId}/track_changes`, {method:'POST', headers:{'Content-Type':'application/json', Accept:'application/json', 'X-Csrf-Token':p.csrf}, body:JSON.stringify({on_for:members})});
      if (r.status === 401) return {state:'notsignedin'};
      if (!r.ok) return {state:'failed', detail:`Overleaf answered HTTP ${r.status} when switching track changes on.`};
      // confirmation: Overleaf broadcasts the new map to everyone in the project (including this connection)
      const upd = await io.waitFor('toggle-track-changes', 8000).catch(() => undefined);
      if (upd !== undefined && !(upd === true || upd?.[p.userId] === true)) return {state:'failed', detail:'Overleaf did not switch track changes on for your account.'};
      OL.log('review: track changes switched on' + (upd === undefined ? ' (no confirmation event)' : ''));
      return {state:'ok'};
    } finally { io.close(); }
  }

  // one-time sign-in in a normal window (the user may use Google / ORCID / institution SSO, so navigation stays free)
  function login(){
    if (loginWin) { loginWin.show(); loginWin.focus(); return loginP; }
    const ses = S();
    loginWin = new BrowserWindow({width:1000, height:800, minWidth:420, minHeight:500, title:'Sign in to Overleaf', parent:win || undefined, autoHideMenuBar:true,
      icon:path.join(APP_DIR, 'build', 'icon.png'), webPreferences:{session:ses, nodeIntegration:false, contextIsolation:true, sandbox:true, spellcheck:false}});
    const w = loginWin;
    loginP = new Promise(resolve => {
      let done = false;
      const finish = async () => { if (done) return; done = true; const s = await state(true); resolve(s); if (!w.isDestroyed()) w.close(); };
      const check = (e, url) => { try { const x = new URL(url); if (/(^|\.)overleaf\.com$/i.test(x.hostname) && /^\/project(\/|$)/.test(x.pathname)) finish(); } catch(e2) {} };
      w.webContents.on('did-navigate', check);
      w.webContents.on('did-navigate-in-page', check);
      w.webContents.on('will-navigate', (e, url) => { if (!/^https:/i.test(url)) e.preventDefault(); });
      // pop-ups: SSO providers open as child windows in the same partition, everything else goes to the normal browser
      w.webContents.setWindowOpenHandler(({url}) => {
        let host = ''; try { const x = new URL(url); if (x.protocol === 'https:') host = x.hostname; } catch(e) {}
        if (host && SSO_POPUP.test(host)) return {action:'allow', overrideBrowserWindowOptions:{parent:w, autoHideMenuBar:true, icon:path.join(APP_DIR, 'build', 'icon.png'), webPreferences:{session:ses, nodeIntegration:false, contextIsolation:true, sandbox:true}}};
        if (/^https?:/i.test(url)) shell.openExternal(url);
        return {action:'deny'};
      });
      w.on('closed', () => { loginWin = null; loginP = null; if (!done) { done = true; state(true).then(resolve); } });
    });
    w.loadURL(SITE + '/login');
    return loginP;
  }
  async function logout(){
    if (loginWin && !loginWin.isDestroyed()) loginWin.close();
    await S().clearStorageData();
    remember('');
    await S().clearCache().catch(() => {});
    return {signedIn:false};
  }
  return {state, login, logout, ensureReview};
})();
h('ol:webState', () => OLWEB.state());
h('ol:webLogin', () => OLWEB.login());
h('ol:webLogout', () => OLWEB.logout());
h('ol:tokenState', async () => ({saved:await OL.tokens.has(), secure:OL.tokens.available()}));
h('ol:tokenSet', (e, t) => OL.tokens.set(t));
h('ol:tokenClear', () => OL.tokens.clear());
h('ol:git', async () => !!(await OL.api.findGit()));
h('ol:parse', (e, ref) => OL.api.parseProjectRef(ref));
h('ol:clone', (e, ref, dir) => OL.api.clone({ref, dir:ex(dir)}));
h('ol:status', (e, dir) => OL.api.status(ex(dir)));
// opts.review: upload as tracked changes (Settings, default on); opts.untracked: one-time "upload without review"
h('ol:sync', (e, dir, opts = {}) => OL.api.sync({dir:ex(dir), review:!!opts.review, untracked:!!opts.untracked}));
h('ol:resolve', (e, dir, file, choice) => OL.api.resolve({dir:ex(dir), file, choice}));
h('ol:abort', (e, dir) => OL.api.abort({dir:ex(dir)}));
h('ol:versions', (e, dir, file) => OL.api.versions({dir:ex(dir), file}));
