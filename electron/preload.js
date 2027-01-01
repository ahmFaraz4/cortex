// Cortex – preload bridge. Exposes window.claude.use('desktop') with the same API shape the Claude
// artifact runtime provides, so index.html runs unchanged in both places. Extra native features are
// marked with `native: true` (folder dialog, paste, clipboard images, terminal for the Claude panel).
const {contextBridge, ipcRenderer, webUtils} = require('electron');
const call = async (ch, ...a) => { const r = await ipcRenderer.invoke(ch, ...a); if (r?.err) { const e = new Error(r.err.message); e.code = r.err.code; e.detail = r.err.detail || ''; throw e; } return r?.v; };

// child processes: events come back over one channel
const procL = new Map();
ipcRenderer.on('cp:event', (e, id, type, data) => {
  const L = procL.get(id); if (!L) return;
  (L[type] || []).forEach(f => { try { f(data); } catch(x) { console.error(x); } });
  if (type === 'close' || (type === 'error' && !L.close?.length)) procL.delete(id);
});
function spawn(cmd, args, opts){
  const L = {stdout:[], stderr:[], close:[], error:[]};
  const pending = call('cp:spawn', cmd, args || [], opts || {});
  pending.then(id => { procL.set(id, L); proc._id = id; });
  const proc = {
    _id:null,
    stdout:{on:(ev, f) => { if (ev === 'data') L.stdout.push(f); }},
    stderr:{on:(ev, f) => { if (ev === 'data') L.stderr.push(f); }},
    on:(ev, f) => { if (L[ev]) L[ev].push(f); },
    kill:async () => { const id = await pending; return call('cp:kill', id); },
    write:async d => { const id = await pending; return call('cp:write', id, d); },
    end:async () => { const id = await pending; return call('cp:end', id); }
  };
  return proc;
}

// native menus: replace click functions by ids, call them when the main process reports a click
let clicks = new Map(), cid = 0;
ipcRenderer.on('menu:click', (e, id) => { const f = clicks.get(id); if (f) { try { f(); } catch(x) { console.error(x); } } });
function strip(tpl){
  return tpl.map(it => {
    const o = {};
    for (const k of ['label', 'type', 'role', 'enabled', 'checked', 'accelerator', 'visible', 'sublabel']) if (it[k] !== undefined) o[k] = it[k];
    if (typeof it.click === 'function') { const id = ++cid; clicks.set(id, it.click); o.clickId = id; }
    if (Array.isArray(it.submenu)) o.submenu = strip(it.submenu);
    return o;
  });
}

// terminal (Claude panel)
const ptyL = new Map();
ipcRenderer.on('pty:data', (e, id, d) => ptyL.get(id)?.data?.forEach(f => f(d)));
ipcRenderer.on('pty:exit', (e, id, c) => { ptyL.get(id)?.exit?.forEach(f => f(c)); ptyL.delete(id); });

const desktop = {
  native:true,
  install:{state:async () => 'installed', request:async () => 'installed'},
  permissions:{state:async () => 'granted', request:async () => ({}), manage:async () => {}},
  os:{platform:() => call('os:platform'), homedir:() => call('os:homedir')},
  app:{version:() => call('app:version'), isPackaged:() => call('app:isPackaged'), dock:{setIcon:async () => ({written:false})}},
  fs:{
    readFile:(p, enc) => call('fs:readFile', p, enc),
    writeFile:(p, d, enc) => call('fs:writeFile', p, d, enc),
    readdir:p => call('fs:readdir', p), stat:p => call('fs:stat', p), exists:p => call('fs:exists', p),
    mkdir:(p, o) => call('fs:mkdir', p, o), rm:(p, o) => call('fs:rm', p, o), rename:(a, b) => call('fs:rename', a, b), copyFile:(a, b) => call('fs:copyFile', a, b)
  },
  childProcess:{spawn},
  shell:{openPath:p => call('shell:openPath', p), showItemInFolder:p => call('shell:showItemInFolder', p), trashItem:p => call('shell:trashItem', p), openExternal:u => call('shell:openExternal', u)},
  clipboard:{writeText:t => call('clipboard:writeText', t), readText:() => call('clipboard:readText'), readImage:() => call('clipboard:readImage'), readFiles:() => call('clipboard:readFiles')},
  dialog:{openDirectory:o => call('dialog:openDirectory', o), saveCopy:(src, o) => call('dialog:saveCopy', src, o), openFiles:o => call('dialog:openFiles', o)},
  files:{pathFor:f => { try { return webUtils.getPathForFile(f).replace(/\\/g, '/'); } catch(e) { return ''; } }},
  Menu:{
    popup:async tpl => { if (clicks.size > 500) clicks = new Map(); return call('menu:popup', strip(tpl)); },
    setApplicationMenu:async () => {}
  },
  window:{frameless:true, minimize:() => call('window:minimize'), toggleMaximize:() => call('window:toggleMaximize'), cursor:() => call('window:cursor'), setOptions:async () => ({}), setTitle:t => call('window:setTitle', t), print:() => call('window:print'), toggleDevTools:() => call('window:toggleDevTools'), openPanel:o => call('window:openPanel', o), closePanel:k => call('window:closePanel', k), focusMain:() => call('window:focusMain')},
  pty:{
    available:() => call('pty:available'),
    spawn:async (o, onData, onExit) => { const id = await call('pty:spawn', o); ptyL.set(id, {data:[onData], exit:[onExit]}); return id; },
    write:(id, d) => call('pty:write', id, d), resize:(id, c, r) => call('pty:resize', id, c, r), kill:id => call('pty:kill', id)
  },
  claude:{find:() => call('claude:find'), online:() => call('net:online'), sessions:cwd => call('claude:sessions', cwd), transcript:(cwd, id) => call('claude:transcript', cwd, id)},
  overleaf:{
    tokenState:() => call('ol:tokenState'), setToken:t => call('ol:tokenSet', t), clearToken:() => call('ol:tokenClear'), hasGit:() => call('ol:git'),
    parse:r => call('ol:parse', r), clone:(r, d) => call('ol:clone', r, d), status:d => call('ol:status', d), sync:(d, o) => call('ol:sync', d, o),
    resolve:(d, f, c) => call('ol:resolve', d, f, c), abort:d => call('ol:abort', d), versions:(d, f) => call('ol:versions', d, f),
    // Overleaf web sign-in (comments and tracked changes); cookies stay in the main process partition
    webState:() => call('ol:webState'), webLogin:() => call('ol:webLogin'), webLogout:() => call('ol:webLogout'),
    // comments and tracked changes (Review)
    review:d => call('ol:review', d), watch:d => call('ol:watch', d), projectName:r => call('ol:projectName', r), thread:(d, o) => call('ol:thread', d, o), accept:(d, doc, ids) => call('ol:accept', d, doc, ids), reject:(d, doc, ids) => call('ol:reject', d, doc, ids), comment:(d, o) => call('ol:comment', d, o), track:(d, o) => call('ol:track', d, o)
  },
  updates:{check:() => call('upd:check'), download:() => call('upd:download'), install:() => call('upd:install'), state:() => call('upd:state'), on:f => { ipcRenderer.on('upd:event', (e, s) => f(s)); }}
};

contextBridge.exposeInMainWorld('claude', {use:async name => name === 'desktop' ? desktop : null});
contextBridge.exposeInMainWorld('cortexNative', true);
