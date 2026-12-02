// Cortex – lightweight "app updates" (no installer).
// Most releases only change our own files (index.html, electron/*.js, vendor/ …). Those ship as a small pack
// (cortex-app-X.Y.Z.pack) plus a manifest (cortex-app.json) on the GitHub release. The installed app downloads the
// pack, checks its sha512, unpacks it to ~/Cortex/.electron/app-updates/<version>/ and on the next start
// electron/boot.js runs electron/main.js from there. The Electron runtime, node_modules (node-pty, electron-updater)
// and the installer stay as installed; a release that changes those needs the full installer (see shellCompat).
//
// Plain Node (no electron import): used by boot.js (packaged copy), main.js, scripts/make-app-update.js and the tests.
// boot.js always uses the copy inside the installed app, so selectOverride/readInstalled must stay backwards compatible.
const fs = require('fs'), path = require('path'), crypto = require('crypto'), zlib = require('zlib');

const MAGIC = 'CXPK1\n';
const INFO = 'cortex-app.json';           // inside an unpacked override: manifest + file list, written last (= complete)
const MANIFEST = 'cortex-app.json';       // release asset name of the manifest
const packName = v => `cortex-app-${v}.pack`;
const MAX_UNPACKED = 200 * 1024 * 1024;

/* ---------------- versions ---------------- */
// numeric x.y.z comparison; a prerelease (1.2.0-beta) is lower than the release (1.2.0)
function parseVer(v){
  const m = /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?(?:\+.*)?$/.exec(String(v || '').trim());
  return m ? {n:[+m[1], +m[2], +m[3]], pre:m[4] || ''} : null;
}
function cmpVer(a, b){
  const A = parseVer(a), B = parseVer(b);
  if (!A || !B) return A ? 1 : B ? -1 : 0;
  for (let i = 0; i < 3; i++) if (A.n[i] !== B.n[i]) return A.n[i] < B.n[i] ? -1 : 1;
  if (A.pre === B.pre) return 0;
  if (!A.pre) return 1; if (!B.pre) return -1;
  return A.pre < B.pre ? -1 : 1;
}
const major = v => (parseVer(v) || {n:[NaN]}).n[0];

/* ---------------- hashes ---------------- */
const sha512 = buf => crypto.createHash('sha512').update(buf).digest('base64');
const sha256 = buf => crypto.createHash('sha256').update(buf).digest('hex');

// What the installed "shell" provides besides Electron itself: the versions of the production dependencies
// (node-pty is native, electron-updater runs the full install). If they differ, an app pack built against other
// versions must not run on this shell. Computed the same way by the build script (repo) and the app (app.asar).
function shellFingerprint(appDir){
  const pkg = JSON.parse(fs.readFileSync(path.join(appDir, 'package.json'), 'utf8'));
  const deps = {};
  for (const name of Object.keys(pkg.dependencies || {}).sort()) {
    let v = null;
    try { v = JSON.parse(fs.readFileSync(path.join(appDir, 'node_modules', name, 'package.json'), 'utf8')).version; } catch(e) {}
    deps[name] = v;
  }
  return sha256(JSON.stringify(deps)).slice(0, 16);
}

/* ---------------- manifest ---------------- */
function checkManifest(m){
  if (!m || typeof m !== 'object') return 'no manifest';
  if (m.name !== 'cortex-app' || m.format !== 1) return 'unknown manifest format';
  if (!parseVer(m.version)) return 'bad version';
  if (m.file !== packName(m.version)) return 'bad file name';
  if (!(m.size > 0) || typeof m.sha512 !== 'string' || m.sha512.length < 80) return 'bad size/sha512';
  if (!parseVer(m.electron) || typeof m.fingerprint !== 'string' || !parseVer(m.minShell)) return 'bad shell requirements';
  return null;
}
// null = the pack can run on this shell, otherwise the reason why a full install is needed
// shell: {version (installed app), electron (process.versions.electron), fingerprint}
function shellCompat(m, shell){
  if (major(m.electron) !== major(shell.electron)) return `needs Electron ${major(m.electron)} (installed: ${major(shell.electron)})`;
  if (m.fingerprint !== shell.fingerprint) return 'needs other native modules';
  if (cmpVer(shell.version, m.minShell) < 0) return `needs the installer of ${m.minShell} or newer`;
  return null;
}

/* ---------------- pack format ----------------
   gzip( "CXPK1\n" + JSON {files:[{p, n (bytes), h (sha256 hex)}]} + "\n" + the file contents one after another ) */
const okRel = p => typeof p === 'string' && p.length > 0 && p.length < 300 && !/[\\:*?"<>|\0-\x1f]/.test(p) && !p.startsWith('/')
  && p.split('/').every(s => s && s !== '.' && s !== '..');
function makePack(root, rels){
  const files = [], bufs = [];
  for (const p of rels) {
    if (!okRel(p)) throw new Error('bad path in pack: ' + p);
    const b = fs.readFileSync(path.join(root, p));
    files.push({p, n:b.length, h:sha256(b)}); bufs.push(b);
  }
  const head = Buffer.from(MAGIC + JSON.stringify({files}) + '\n', 'utf8');
  return zlib.gzipSync(Buffer.concat([head, ...bufs]), {level:9});
}
function readPack(gz){
  const raw = zlib.gunzipSync(gz, {maxOutputLength:MAX_UNPACKED});
  if (raw.subarray(0, MAGIC.length).toString('utf8') !== MAGIC) throw new Error('not a Cortex app pack');
  const nl = raw.indexOf(10, MAGIC.length);
  if (nl < 0) throw new Error('damaged pack header');
  const {files} = JSON.parse(raw.subarray(MAGIC.length, nl).toString('utf8'));
  if (!Array.isArray(files) || !files.length) throw new Error('empty pack');
  let off = nl + 1; const out = [];
  for (const f of files) {
    if (!okRel(f.p) || !(f.n >= 0)) throw new Error('bad entry in pack: ' + f.p);
    const b = raw.subarray(off, off + f.n); off += f.n;
    if (b.length !== f.n || sha256(b) !== f.h) throw new Error('damaged file in pack: ' + f.p);
    out.push({p:f.p, b});
  }
  if (off !== raw.length) throw new Error('trailing data in pack');
  return out;
}

/* ---------------- installing a pack ----------------
   Unpacks into <dir>/<version>.tmp-<n>, writes cortex-app.json last, then renames to <dir>/<version>. */
function installPack(dir, manifest, gz){
  const bad = checkManifest(manifest); if (bad) throw new Error('Update manifest: ' + bad);
  if (gz.length !== manifest.size || sha512(gz) !== manifest.sha512) throw new Error('checksum mismatch: the downloaded update is damaged');
  const files = readPack(gz);
  for (const need of ['electron/main.js', 'electron/preload.js', 'index.html', 'shell.html', 'package.json'])
    if (!files.some(f => f.p === need)) throw new Error('pack is missing ' + need);
  fs.mkdirSync(dir, {recursive:true});
  const tmp = path.join(dir, `${manifest.version}.tmp-${process.pid}-${Date.now()}`), dst = path.join(dir, manifest.version);
  try {
    for (const f of files) { const to = path.join(tmp, ...f.p.split('/')); fs.mkdirSync(path.dirname(to), {recursive:true}); fs.writeFileSync(to, f.b); }
    const info = {...manifest, installed:new Date().toISOString(), files:files.map(f => [f.p, f.b.length])};
    fs.writeFileSync(path.join(tmp, INFO), JSON.stringify(info, null, 1));
    fs.rmSync(dst, {recursive:true, force:true});
    fs.renameSync(tmp, dst);
  } catch(e) { try { fs.rmSync(tmp, {recursive:true, force:true}); } catch(x) {} throw e; }
  return dst;
}

// reads an unpacked override; null if it is incomplete or damaged (cheap: sizes only, runs on every start)
function readInstalled(vdir){
  try {
    const info = JSON.parse(fs.readFileSync(path.join(vdir, INFO), 'utf8'));
    if (checkManifest(info) || info.version !== path.basename(vdir) || !Array.isArray(info.files)) return null;
    for (const [p, n] of info.files) { if (!okRel(p)) return null; const st = fs.statSync(path.join(vdir, ...p.split('/'))); if (!st.isFile() || st.size !== n) return null; }
    return info;
  } catch(e) { return null; }
}

/* ---------------- bad versions & start markers ----------------
   .starting is written by boot.js before it runs an override, removed by markGood() once the window has loaded.
   If it is still there on the next start, that start failed: the version is recorded in bad.json and skipped. */
const badFile = dir => path.join(dir, 'bad.json');
function readBad(dir){ try { const a = JSON.parse(fs.readFileSync(badFile(dir), 'utf8')); return Array.isArray(a) ? a.map(String) : []; } catch(e) { return []; } }
function markBad(dir, version){
  const a = readBad(dir); if (a.includes(String(version))) return;
  a.push(String(version));
  try { fs.mkdirSync(dir, {recursive:true}); fs.writeFileSync(badFile(dir), JSON.stringify(a.slice(-50))); } catch(e) {}
}
const startMarker = vdir => path.join(vdir, '.starting');

// The newest usable override, or null (= run the installed version).
// opts: {dir, shell:{version, electron, fingerprint}}; returns {dir, version, info} and a list of skipped ones (for the log)
function selectOverride({dir, shell}){
  const skipped = [];
  let names = [];
  try { names = fs.readdirSync(dir, {withFileTypes:true}).filter(d => d.isDirectory() && parseVer(d.name)).map(d => d.name); } catch(e) { return {pick:null, skipped}; }
  names.sort((a, b) => cmpVer(b, a));
  const bad = readBad(dir);
  for (const v of names) {
    const vdir = path.join(dir, v);
    if (cmpVer(v, shell.version) <= 0) { skipped.push([v, 'not newer than the installed version']); continue; }
    if (bad.includes(v)) { skipped.push([v, 'failed to start before']); continue; }
    if (fs.existsSync(startMarker(vdir))) { markBad(dir, v); skipped.push([v, 'the last start did not finish']); continue; }
    const info = readInstalled(vdir);
    if (!info) { skipped.push([v, 'incomplete']); continue; }
    const why = shellCompat(info, shell);
    if (why) { skipped.push([v, why]); continue; }
    return {pick:{dir:vdir, version:v, info}, skipped};
  }
  return {pick:null, skipped};
}

// Old override folders: keep pending ones (newer than what runs), the running one and one previous version
// (fallback if the running one turns out bad). Removes the rest, unfinished unpack folders and leftover downloads.
function cleanup({dir, running, installed}){
  const removed = [];
  let ents = [];
  try { ents = fs.readdirSync(dir, {withFileTypes:true}); } catch(e) { return removed; }
  const vers = ents.filter(d => d.isDirectory() && parseVer(d.name)).map(d => d.name).sort((a, b) => cmpVer(b, a));
  const bad = readBad(dir);
  let prevKept = false;
  const keep = new Set();
  for (const v of vers) {
    if (cmpVer(v, running) >= 0 && !bad.includes(v)) { keep.add(v); continue; }
    if (!prevKept && cmpVer(v, running) < 0 && cmpVer(v, installed) > 0 && !bad.includes(v) && readInstalled(path.join(dir, v))) { keep.add(v); prevKept = true; }
  }
  for (const d of ents) {
    const junk = d.isDirectory() ? (/\.tmp-/.test(d.name) || (parseVer(d.name) && !keep.has(d.name))) : /^\.dl-/.test(d.name);
    if (!junk) continue;
    try { fs.rmSync(path.join(dir, d.name), {recursive:true, force:true}); removed.push(d.name); } catch(e) {}
  }
  return removed;
}

/* ---------------- downloads (GitHub API, private repository) ----------------
   Node's http(s) so that the token is only sent to api.github.com and not along the redirect to the file storage. */
function request(url, {headers = {}, onProgress, maxBytes = 300 * 1024 * 1024, timeout = 30000} = {}, hops = 0){
  return new Promise((resolve, reject) => {
    const u = new URL(url);
    const mod = u.protocol === 'http:' ? require('http') : require('https');
    const req = mod.get(u, {headers:{'User-Agent':'Cortex-Updater', ...headers}, timeout}, res => {
      if ([301, 302, 303, 307, 308].includes(res.statusCode) && res.headers.location) {
        res.resume();
        if (hops > 5) return reject(new Error('too many redirects'));
        const next = new URL(res.headers.location, u);
        const h = {...headers}; if (next.host !== u.host) { delete h.Authorization; delete h.authorization; }
        return resolve(request(next.toString(), {headers:h, onProgress, maxBytes, timeout}, hops + 1));
      }
      if (res.statusCode !== 200) {
        let t = ''; res.on('data', d => { if (t.length < 2000) t += d; });
        res.on('end', () => { const e = new Error(`HTTP ${res.statusCode} ${(t.match(/"message"\s*:\s*"([^"]*)"/) || [])[1] || res.statusMessage || ''}`.trim()); e.status = res.statusCode; reject(e); });
        return;
      }
      const total = +res.headers['content-length'] || 0, chunks = []; let got = 0;
      res.on('data', d => { got += d.length; if (got > maxBytes) { req.destroy(new Error('download too large')); return; } chunks.push(d); onProgress?.(got, total); });
      res.on('end', () => resolve(Buffer.concat(chunks)));
      res.on('error', reject);
    });
    req.on('timeout', () => req.destroy(new Error('ETIMEDOUT')));
    req.on('error', reject);
  });
}

module.exports = {MAGIC, INFO, MANIFEST, packName, parseVer, cmpVer, major, sha512, sha256, shellFingerprint, checkManifest, shellCompat,
  okRel, makePack, readPack, installPack, readInstalled, readBad, markBad, startMarker, selectOverride, cleanup, request};
