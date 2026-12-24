// rustyCortex – runs the old Electron app (Cortex 2.0.3) in a plain Chromium, without Electron, to take reference
// screenshots. Used by shots.js; nothing here ships with rustyCortex.
//
// How it works: `require('electron')` is replaced by a small stand-in (Module._load), then the real electron/main.js of
// a Cortex checkout is loaded, so all its ipcMain handlers run unchanged. The renderer files are served over
// http://127.0.0.1 with the app's own Content-Security-Policy. Every page and frame gets one binding (__ipc) and the
// real electron/preload.js, which sees a fake contextBridge / ipcRenderer on top of that binding.
// Native menus are not drawn; every template is recorded (H.menus) and its entries can be clicked by label.
//
// Environment: OLDAPP = checkout of Cortex 2.0.3 with `npm ci --ignore-scripts && node scripts/vendor.js` (node-pty has to
// be compiled for the terminal: node-gyp rebuild in node_modules/node-pty), OLDHOME = isolated home folder.
'use strict';
const Module = require('module'), path = require('path'), fs = require('fs'), http = require('http'), {EventEmitter} = require('events');
const APP = path.resolve(process.env.OLDAPP || '../old'), HOME = path.resolve(process.env.OLDHOME || '../oldhome');
const {chromium} = require('playwright');

fs.mkdirSync(path.join(HOME, 'Cortex'), {recursive:true});
process.env.HOME = HOME; process.env.CORTEX_HOME = HOME;      // os.homedir() too: Claude sessions, ~/.local/bin/claude
process.env.PATH = path.join(HOME, '.local', 'bin') + path.delimiter + process.env.PATH;
for (const k of Object.keys(process.env)) if (/^(CLAUDE|ANTHROPIC|GH_|GITHUB_)/.test(k)) delete process.env[k];

const H = {APP, HOME, handlers:new Map(), menus:[], lastMenu:null, cursor:{x:700, y:500}, override:{}, overleafSession:false,
  openDirectory:null, openFiles:[], calls:[], errors:[], pages:new Set(), ctx:null, base:''};
module.exports = H;

/* ---------------- stand-in for the electron module ---------------- */
const pkg = JSON.parse(fs.readFileSync(path.join(APP, 'package.json'), 'utf8'));
const note = name => (...a) => { H.calls.push([name, ...a.map(x => typeof x === 'object' ? '[object]' : x)]); };
class WebContents extends EventEmitter {
  constructor(){ super(); this.page = null; }
  isDestroyed(){ return !this.page || this.page.isClosed(); }
  send(ch, ...a){ if (this.page) emit(this.page.mainFrame(), ch, a); }
  setWindowOpenHandler(){} toggleDevTools(){} print(o, cb){ cb?.(true); }
}
const windows = new Set();
class BrowserWindow extends EventEmitter {
  constructor(o){ super(); this.o = o; this.webContents = new WebContents(); windows.add(this); }
  static getAllWindows(){ return [...windows]; }
  static fromWebContents(wc){ return [...windows].find(w => w.webContents === wc) || null; }
  // the main window's page is opened by H.launch; other windows (the PDF window) open a page of their own
  async loadURL(u){
    if (!H.ctx || !u.startsWith('app://cortex/')) return note('loadURL')(u);
    const p = await H.ctx.newPage(); await p.setViewportSize({width:this.o.width || 820, height:this.o.height || 1000});
    H.adopt(p, this); H.popups.push(p); await p.goto(u.replace('app://cortex/', H.base)); p.on('close', () => { windows.delete(this); this.emit('closed'); });
  }
  getContentBounds(){ const v = this.webContents.page?.viewportSize() || {width:1440, height:900}; return {x:0, y:0, ...v}; }
  isDestroyed(){ return false; } isMaximized(){ return !!H.maximized; } isFullScreen(){ return false; } isMinimized(){ return false; }
  close(){ this.webContents.page?.close().catch(() => {}); }
}
for (const m of ['setMenuBarVisibility', 'setTitle', 'minimize', 'maximize', 'unmaximize', 'restore', 'focus', 'show', 'showInactive', 'setFocusable']) BrowserWindow.prototype[m] = function(...a){ note('window.' + m)(...a); };
const area = {x:0, y:0, width:1920, height:1040};
const never = {on(){}, once(){}};
const electron = {
  app:Object.assign(new EventEmitter(), {isPackaged:false, getVersion:() => pkg.version, setName(){}, setAppUserModelId(){}, setPath(){}, getPath:k => path.join(HOME, {downloads:'Downloads', documents:'Documents'}[k] || k),
    requestSingleInstanceLock:() => true, quit(){}, exit(){}, relaunch(){}, whenReady:() => Promise.resolve()}),
  BrowserWindow, ipcMain:{handle:(ch, f) => H.handlers.set(ch, f)},
  Menu:{setApplicationMenu(){}, buildFromTemplate:t => { t.popup = () => { H.lastMenu = t; H.menus.push(t); }; return t; }},
  shell:{openPath:async p => { note('openPath')(p); return ''; }, openExternal:async u => note('openExternal')(u), showItemInFolder:note('showItemInFolder'), trashItem:async p => { note('trashItem')(p); await fs.promises.rm(p, {recursive:true, force:true}); }},
  dialog:{showOpenDialog:async (w, o) => { H.calls.push(['showOpenDialog', o.title]); const r = (o.properties || []).includes('openDirectory') ? [H.openDirectory].filter(Boolean) : H.openFiles; return {canceled:!r.length, filePaths:r}; }, showSaveDialog:async () => ({canceled:true})},
  protocol:{registerSchemesAsPrivileged(){}, handle(){}}, net:{fetch}, nativeImage:{},
  clipboard:{t:'', writeText(t){ this.t = t; }, readText(){ return this.t; }, readImage:() => ({isEmpty:() => true}), readBuffer:() => Buffer.alloc(0), read:() => ''},
  session:{defaultSession:{webRequest:{onHeadersReceived(){}}, setPermissionRequestHandler(){}},
    fromPartition:() => ({setPermissionRequestHandler(){}, fetch:(u, o) => fetch(u, o), clearStorageData:async () => {}, clearCache:async () => {}, cookies:{get:async () => H.overleafSession ? [{name:'overleaf_session2'}] : []}})},
  safeStorage:{isEncryptionAvailable:() => true, encryptString:s => Buffer.from('stand-in:' + s), decryptString:b => b.toString().replace(/^stand-in:/, '')},
  screen:{getPrimaryDisplay:() => ({workArea:area}), getAllDisplays:() => [{workArea:area}], getDisplayMatching:() => ({workArea:area}), getCursorScreenPoint:() => H.cursor}
};
const load0 = Module._load;
Module._load = function(id, ...r){ return id === 'electron' ? electron : load0.call(this, id, ...r); };

/* ---------------- renderer side: preload.js on top of one binding ---------------- */
const enc = v => JSON.stringify(v, (k, x) => x && x.type === 'Buffer' && Array.isArray(x.data) ? {$b:Buffer.from(x.data).toString('base64')} : x instanceof Uint8Array ? {$b:Buffer.from(x).toString('base64')} : x) ?? 'null';
const dec = s => JSON.parse(s, (k, x) => x && typeof x.$b === 'string' ? new Uint8Array(Buffer.from(x.$b, 'base64')) : x);
function emit(frame, ch, a){ frame.evaluate(([c, s]) => window.__ipcEmit?.(c, s), [ch, enc(a)]).catch(() => {}); }
const BRIDGE = preload => `(() => {
  if (window.__ipcEmit || !location.href.startsWith('http://127.0.0.1')) return;
  const b64 = u => { let s = ''; for (let i = 0; i < u.length; i += 32768) s += String.fromCharCode.apply(null, u.subarray(i, i + 32768)); return btoa(s); };
  const enc = v => JSON.stringify(v, (k, x) => x instanceof Uint8Array ? {$b:b64(x)} : x instanceof ArrayBuffer ? {$b:b64(new Uint8Array(x))} : x);
  const dec = s => JSON.parse(s, (k, x) => { if (x && typeof x.$b === 'string') { const t = atob(x.$b), u = new Uint8Array(t.length); for (let i = 0; i < t.length; i++) u[i] = t.charCodeAt(i); return u; } return x; });
  // Chromium's own (invisible) context menu would swallow the next click; the app's native menus are recorded instead
  window.addEventListener('contextmenu', e => e.preventDefault());
  const L = new Map();
  window.__ipcEmit = (ch, s) => { const a = dec(s); (L.get(ch) || []).forEach(f => f({}, ...a)); };
  const electron = {
    contextBridge:{exposeInMainWorld:(k, v) => { window[k] = v; }},
    ipcRenderer:{invoke:async (ch, ...a) => { const r = dec(await window.__ipc(ch, enc(a))); return r === null ? undefined : r; }, on:(ch, f) => { if (!L.has(ch)) L.set(ch, []); L.get(ch).push(f); }},
    webUtils:{getPathForFile:() => ''}
  };
  const require = () => electron;
  ${preload}
})();`;

const MIME = {html:'text/html', js:'text/javascript', css:'text/css', woff2:'font/woff2', png:'image/png', svg:'image/svg+xml', json:'application/json', txt:'text/plain'};
const CSP = "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; worker-src 'self' blob:; connect-src 'self' data:";
const server = http.createServer((q, r) => {
  const f = path.normalize(path.join(APP, decodeURIComponent(new URL(q.url, 'http://x').pathname)));
  if (!f.startsWith(APP + path.sep) || !fs.existsSync(f)) { r.writeHead(404); return r.end(); }
  r.writeHead(200, {'Content-Type':(MIME[path.extname(f).slice(1)] || 'application/octet-stream') + '; charset=utf-8', 'Content-Security-Policy':CSP});
  fs.createReadStream(f).pipe(r);
});

let browser = null, mainWin = null;
H.popups = [];
H.adopt = (page, w) => {
  w.webContents.page = page; page.__win = w; H.pages.add(page);
  page.on('pageerror', e => H.errors.push('pageerror ' + String(e.stack || e).slice(0, 400)));
  page.on('console', m => { if (m.type() === 'error' && !/willReadFrequently/.test(m.text())) H.errors.push('console ' + m.text().slice(0, 300)); });
  page.on('dialog', d => d.accept().catch(() => {}));
};
H.start = async () => {
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  H.base = `http://127.0.0.1:${server.address().port}/`;
  global.cortexBoot = null;
  require(path.join(APP, 'electron', 'main.js'));
  // Linux only: with -fmt=./build/cortex-fmt -recorder pdfTeX opens its .fls in build/./build/, which has to exist
  const spawn = H.handlers.get('cp:spawn');
  H.handlers.set('cp:spawn', (e, cmd, a, o) => { if (o?.cwd && cmd.includes('-fmt=./build/')) fs.mkdirSync(path.join(o.cwd, 'build', 'build'), {recursive:true}); return spawn(e, cmd, a, o); });
  for (let i = 0; i < 100 && !windows.size; i++) await new Promise(r => setTimeout(r, 20));
  mainWin = [...windows][0];
  browser = await chromium.launch({ignoreDefaultArgs:['--hide-scrollbars'], args:['--font-render-hinting=none']});   // the app has its own 11 px scroll bars
};
// a fresh window: settings are written first (like a new start of the app), then shell.html is opened
H.launch = async ({settings, width = 1440, height = 900, scale = 1, keep = false} = {}) => {
  await H.close();
  const sf = path.join(HOME, 'Cortex', 'settings.json');
  let s = {}; if (keep) try { s = JSON.parse(fs.readFileSync(sf, 'utf8')); } catch(e) {}
  fs.writeFileSync(sf, JSON.stringify({...s, ...settings}, null, 2));
  H.cursor = {x:Math.round(width * .31), y:height - 3};
  const ctx = H.ctx = await browser.newContext({viewport:{width, height}, deviceScaleFactor:scale, locale:'en-GB', reducedMotion:'no-preference'});
  ctx.setDefaultTimeout(6000);
  await ctx.exposeBinding('__ipc', async (src, ch, args) => {
    const f = H.override[ch] || H.handlers.get(ch); if (!f) return enc({err:{message:'no handler ' + ch}});
    const e = {sender:src.page.__win?.webContents || mainWin.webContents, senderFrame:{url:src.frame.url(), isDestroyed:() => src.frame.isDetached(), send:(c, ...a) => emit(src.frame, c, a)}};
    const a = dec(args); if (H.override[ch]) { try { return enc({v:await f(e, ...a)}); } catch(x) { return enc({err:{message:x.message, code:x.code, detail:x.detail}}); } }
    return enc(await f(e, ...a));
  });
  await ctx.addInitScript(BRIDGE(fs.readFileSync(path.join(APP, 'electron', 'preload.js'), 'utf8')));
  const page = await ctx.newPage(); H.adopt(page, mainWin); H.page = page;
  await page.goto(H.base + 'shell.html');
  await page.waitForFunction(() => window.CortexShell);
  await page.mouse.move(H.cursor.x, H.cursor.y);   // away from the top edge, where the title bar slides out
  await H.sleep(700);
  return page;
};
H.close = async () => { H.popups = []; if (H.ctx) { const c = H.ctx; H.ctx = null; await c.close().catch(() => {}); } };
H.stop = async () => { await H.close(); await browser?.close(); server.close(); };
H.sleep = ms => new Promise(r => setTimeout(r, ms));
H.emitAll = (ch, ...a) => { for (const p of H.pages) if (!p.isClosed()) emit(p.mainFrame(), ch, a); };

/* ---------------- helpers for the scripts ---------------- */
H.home = () => H.page.frames().find(f => /home\.html/.test(f.url()));
H.host = () => H.page.frames().find(f => /host=1/.test(f.url()));
H.frame = dir => H.page.frames().find(f => /index\.html\?tab=/.test(f.url()) && new URL(f.url()).searchParams.get('proj') === dir);
// opens a project and waits until it is loaded, synced and compiled
H.open = async (dir, {compiled = true} = {}) => {
  await H.page.evaluate(d => window.CortexShell.openProject(d), dir);
  for (let i = 0; i < 200 && !H.frame(dir); i++) await H.sleep(50);
  const f = H.frame(dir);
  await f.waitForFunction(() => window.__cortex?.st.proj, null, {timeout:60000});
  if (compiled) await f.waitForFunction(() => !window.__cortex.st.compiling && !window.__cortex.OLS.busy && (window.__cortex.st.compMs > 0 || /err|warn|ok/.test(document.querySelector('#status').className)) && !/run/.test(document.querySelector('#status').className) && !document.querySelector('#ta').readOnly, null, {timeout:120000, polling:200});
  await H.sleep(900);
  return f;
};
H.move = async (x, y, o) => { H.cursor = {x, y}; await H.page.mouse.move(x, y, o); };
// centre of an element in window coordinates (frames cover the whole window, so frame = window coordinates)
H.at = async (f, sel, dx = .5, dy = .5) => { const b = await f.locator(sel).first().boundingBox(); if (!b) throw new Error('not visible: ' + sel); return {x:b.x + b.width * dx, y:b.y + b.height * dy, b}; };
H.hover = async (f, sel, dx, dy) => { const p = await H.at(f, sel, dx, dy); await H.move(p.x, p.y); return p; };
H.click = async (f, sel, o = {}) => { const p = await H.at(f, sel, o.dx, o.dy); await H.move(p.x, p.y); await H.page.mouse.click(p.x, p.y, o); return p; };
H.menuAt = async (x, y) => {
  H.lastMenu = null; await H.move(x, y); await H.page.mouse.click(x, y, {button:'right'});
  for (let i = 0; i < 40 && !H.lastMenu; i++) await H.sleep(50);
  return H.lastMenu;
};
H.menuOn = async (f, sel, dx, dy) => { const p = await H.at(f, sel, dx, dy); return H.menuAt(p.x, p.y); };
// a menu as plain JSON (click functions become "action":true)
H.menuJson = t => t && t.map(i => { const o = {}; for (const k of ['type', 'role', 'label', 'sublabel', 'accelerator', 'enabled', 'checked', 'visible']) if (i[k] !== undefined) o[k] = i[k]; if (i.submenu) o.submenu = H.menuJson(i.submenu); return o; });
H.pick = async (...labels) => { let l = H.lastMenu, it; for (const x of labels) { it = l?.find(i => (i.label || '').startsWith(x)); if (!it) throw new Error('no menu entry ' + x); l = it.submenu; } it.click(); await H.sleep(300); };
