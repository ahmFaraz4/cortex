// App updates without installer (electron/appupdate.js + electron/boot.js) – runs with plain Node: node --test tests/appupdate.test.js
const test = require('node:test'), assert = require('node:assert');
const fs = require('fs'), path = require('path'), os = require('os'), http = require('http'), Module = require('module');
const AU = require('../electron/appupdate.js');
const ELECTRON = '45.5.0';
const TMPS = [], tmp = () => { const d = fs.mkdtempSync(path.join(os.tmpdir(), 'cx-appupd-')); TMPS.push(d); return d; };
test.after(() => { for (const d of TMPS) { try { fs.rmSync(d, {recursive:true, force:true}); } catch(e) {} } });
const write = (root, rel, data) => { const p = path.join(root, ...rel.split('/')); fs.mkdirSync(path.dirname(p), {recursive:true}); fs.writeFileSync(p, data); };

// a source tree like the repo: our files + package.json + node_modules/<dep>/package.json (for the fingerprint)
function fakeSource(version, mainJs = 'global.cortexRan = "override";'){
  const d = tmp();
  write(d, 'package.json', JSON.stringify({name:'cortex', version, dependencies:{'electron-updater':'^6', 'node-pty':'^1'}}));
  write(d, 'node_modules/electron-updater/package.json', JSON.stringify({version:'6.6.2'}));
  write(d, 'node_modules/node-pty/package.json', JSON.stringify({version:'1.1.0'}));
  write(d, 'electron/main.js', mainJs);
  write(d, 'electron/preload.js', '// preload');
  write(d, 'index.html', '<!doctype html>' + version);
  write(d, 'shell.html', '<!doctype html>');
  write(d, 'vendor/pdfjs/pdf.min.js', 'x'.repeat(5000));
  return d;
}
const FILES = ['package.json', 'electron/main.js', 'electron/preload.js', 'index.html', 'shell.html', 'vendor/pdfjs/pdf.min.js'];
function buildRelease(version, opts = {}){
  const src = fakeSource(version, opts.mainJs);
  const gz = AU.makePack(src, FILES);
  const manifest = {name:'cortex-app', format:1, version, file:AU.packName(version), size:gz.length, sha512:AU.sha512(gz),
    electron:opts.electron || ELECTRON, fingerprint:opts.fingerprint || AU.shellFingerprint(src), minShell:opts.minShell || '1.7.0'};
  return {src, gz, manifest};
}

test('version comparison', () => {
  assert.equal(AU.cmpVer('1.7.3', '1.7.2'), 1);
  assert.equal(AU.cmpVer('1.7.2', '1.7.2'), 0);
  assert.equal(AU.cmpVer('1.10.0', '1.9.9'), 1);
  assert.equal(AU.cmpVer('v2.0.0', '1.99.99'), 1);
  assert.equal(AU.cmpVer('1.8.0-beta.1', '1.8.0'), -1);
  assert.equal(AU.cmpVer('1.8.0', '1.8.0-beta.1'), 1);
  assert.equal(AU.cmpVer('garbage', '1.0.0'), -1);
  assert.equal(AU.major('45.5.0'), 45);
});

test('pack round trip, tampering and unsafe paths are rejected', () => {
  const src = fakeSource('1.0.0');
  const gz = AU.makePack(src, FILES);
  const files = AU.readPack(gz);
  assert.deepEqual(files.map(f => f.p), FILES);
  assert.equal(files.find(f => f.p === 'index.html').b.toString(), '<!doctype html>1.0.0');
  // flip one byte inside a file's content
  const raw = require('zlib').gunzipSync(gz); raw[raw.length - 10] ^= 1;
  assert.throws(() => AU.readPack(require('zlib').gzipSync(raw)), /damaged file/);
  assert.throws(() => AU.makePack(src, ['../outside.txt']), /bad path/);
  for (const p of ['../x', 'a/../../x', '/abs', 'C:/x', 'a\\b', '']) assert.equal(AU.okRel(p), false, p);
  assert.equal(AU.okRel('vendor/katex/fonts/KaTeX_AMS-Regular.woff2'), true);
});

test('manifest validation and shell compatibility', () => {
  const {manifest} = buildRelease('1.7.3');
  assert.equal(AU.checkManifest(manifest), null);
  assert.match(AU.checkManifest({...manifest, file:'other.pack'}), /file name/);
  assert.match(AU.checkManifest({...manifest, format:2}), /format/);
  const shell = {version:'1.7.2', electron:'45.1.0', fingerprint:manifest.fingerprint};
  assert.equal(AU.shellCompat(manifest, shell), null);
  assert.match(AU.shellCompat(manifest, {...shell, electron:'46.0.0'}), /Electron 45/);
  assert.match(AU.shellCompat(manifest, {...shell, fingerprint:'0000'}), /native/);
  assert.match(AU.shellCompat({...manifest, minShell:'1.7.3'}, shell), /installer of 1\.7\.3/);
});

test('installPack verifies sha512 and writes a complete override', () => {
  const dir = tmp(), {gz, manifest} = buildRelease('1.7.3');
  const bad = Buffer.from(gz); bad[20] ^= 1;
  assert.throws(() => AU.installPack(dir, manifest, bad), /checksum mismatch/);
  assert.throws(() => AU.installPack(dir, manifest, gz.subarray(1)), /checksum mismatch/);
  assert.equal(fs.existsSync(path.join(dir, '1.7.3')), false);
  const vdir = AU.installPack(dir, manifest, gz);
  assert.equal(fs.readFileSync(path.join(vdir, 'index.html'), 'utf8'), '<!doctype html>1.7.3');
  const info = AU.readInstalled(vdir);
  assert.equal(info.version, '1.7.3'); assert.equal(info.files.length, FILES.length);
  assert.deepEqual(fs.readdirSync(dir), ['1.7.3']);                        // no temp folder left behind
  fs.writeFileSync(path.join(vdir, 'index.html'), 'cut');                    // damaged / incomplete → not usable
  assert.equal(AU.readInstalled(vdir), null);
});

test('selectOverride: newest compatible, skips old/bad/incomplete/incompatible, crash marker marks bad', () => {
  const dir = tmp();
  const r3 = buildRelease('1.7.3'), r4 = buildRelease('1.7.4'), r5 = buildRelease('1.7.5', {electron:'46.0.0'}), r1 = buildRelease('1.7.1');
  for (const r of [r1, r3, r4, r5]) AU.installPack(dir, r.manifest, r.gz);
  fs.mkdirSync(path.join(dir, '1.7.9'));                                     // incomplete (no cortex-app.json)
  fs.mkdirSync(path.join(dir, '1.7.8.tmp-1-2'));                             // unfinished unpack
  const shell = {version:'1.7.2', electron:ELECTRON, fingerprint:r3.manifest.fingerprint};
  let {pick, skipped} = AU.selectOverride({dir, shell});
  assert.equal(pick.version, '1.7.4');
  assert.deepEqual(skipped.map(s => s[0]), ['1.7.9', '1.7.5']);
  // the start of 1.7.4 did not finish → bad, fall back to 1.7.3
  fs.writeFileSync(AU.startMarker(pick.dir), 'x');
  ({pick} = AU.selectOverride({dir, shell}));
  assert.equal(pick.version, '1.7.3');
  assert.deepEqual(AU.readBad(dir), ['1.7.4']);
  ({pick} = AU.selectOverride({dir, shell}));
  assert.equal(pick.version, '1.7.3');                                       // stays bad
  // installed app is newer than all overrides (after a full install) → none
  assert.equal(AU.selectOverride({dir, shell:{...shell, version:'1.8.0'}}).pick, null);
  assert.equal(AU.selectOverride({dir:path.join(dir, 'missing'), shell}).pick, null);
});

test('cleanup keeps pending, running and one previous version', () => {
  const dir = tmp();
  for (const v of ['1.7.3', '1.7.4', '1.7.5', '1.7.6', '1.7.7']) { const r = buildRelease(v); AU.installPack(dir, r.manifest, r.gz); }
  fs.mkdirSync(path.join(dir, '1.7.8.tmp-1-2')); fs.writeFileSync(path.join(dir, '.dl-1.7.8'), 'x');
  AU.markBad(dir, '1.7.5');
  const removed = AU.cleanup({dir, running:'1.7.6', installed:'1.7.2'});
  const left = fs.readdirSync(dir).filter(n => AU.parseVer(n)).sort();
  assert.deepEqual(left, ['1.7.4', '1.7.6', '1.7.7']);                       // previous (1.7.5 is bad → 1.7.4), running, pending
  assert.ok(removed.includes('1.7.8.tmp-1-2') && removed.includes('.dl-1.7.8') && removed.includes('1.7.3'));
  assert.ok(fs.existsSync(path.join(dir, 'bad.json')));
  // after a full install of 1.8.0 every override is obsolete
  AU.cleanup({dir, running:'1.8.0', installed:'1.8.0'});
  assert.deepEqual(fs.readdirSync(dir).filter(n => AU.parseVer(n)), []);
});

test('request: token goes to the API host only, not along the redirect', async () => {
  const seen = [];
  const files = http.createServer((req, res) => { seen.push(['files', req.url, req.headers.authorization || null]); res.end('PACKDATA'); });
  await new Promise(r => files.listen(0, '127.0.0.1', r));
  const api = http.createServer((req, res) => {
    seen.push(['api', req.url, req.headers.authorization || null]);
    if (req.url === '/missing') { res.writeHead(404); return res.end('{"message":"Not Found"}'); }
    res.writeHead(302, {location:`http://localhost:${files.address().port}/blob?sig=1`}); res.end();
  });
  await new Promise(r => api.listen(0, '127.0.0.1', r));
  try {
    let prog = 0;
    const b = await AU.request(`http://127.0.0.1:${api.address().port}/asset`, {headers:{Authorization:'Bearer T'}, onProgress:g => { prog = g; }});
    assert.equal(b.toString(), 'PACKDATA'); assert.equal(prog, 8);
    assert.deepEqual(seen, [['api', '/asset', 'Bearer T'], ['files', '/blob?sig=1', null]]);
    await assert.rejects(AU.request(`http://127.0.0.1:${api.address().port}/missing`, {headers:{Authorization:'Bearer T'}}), /HTTP 404 Not Found/);
  } finally { api.close(); files.close(); }
});

/* ---------------- boot.js with a fake Electron ---------------- */
// a fake installed app: <pkg>/electron/{boot.js, appupdate.js, main.js}, package.json 1.7.2 + node_modules versions
function fakeInstalled(){
  const pkg = fakeSource('1.7.2', 'global.cortexRan = "packaged";');
  for (const f of ['boot.js', 'appupdate.js']) fs.copyFileSync(path.join(__dirname, '..', 'electron', f), path.join(pkg, 'electron', f));
  return pkg;
}
function runBoot(pkg, home){
  const calls = [];
  const app = {isPackaged:true, getVersion:() => '1.7.2', requestSingleInstanceLock:() => true,
    quit:() => calls.push('quit'), relaunch:() => calls.push('relaunch'), exit:c => calls.push('exit' + c)};
  const origReq = Module.prototype.require, origHome = os.homedir;
  Module.prototype.require = function(id){ return id === 'electron' ? {app} : origReq.apply(this, arguments); };
  os.homedir = () => home;
  Object.defineProperty(process.versions, 'electron', {value:ELECTRON, configurable:true});
  for (const k of Object.keys(require.cache)) if (k.startsWith(pkg) || k.startsWith(home)) delete require.cache[k];
  delete global.cortexRan; delete global.cortexBoot;
  const before = process.listeners('uncaughtException').length;
  try { require(path.join(pkg, 'electron', 'boot.js')); }
  finally { Module.prototype.require = origReq; os.homedir = origHome; }
  return {ran:global.cortexRan, boot:global.cortexBoot, calls, extraListeners:process.listeners('uncaughtException').length - before};
}

test('boot.js runs the newest valid app update, marks it good, falls back when it fails', () => {
  const pkg = fakeInstalled(), home = tmp(), dir = path.join(home, 'Cortex', '.electron', 'app-updates');
  // nothing downloaded → installed version
  let r = runBoot(pkg, home);
  assert.equal(r.ran, 'packaged'); assert.equal(r.boot.version, '1.7.2'); assert.equal(r.boot.override, null);
  // a valid 1.7.3 → runs from there, require() of node_modules resolves inside the installed app
  const r3 = buildRelease('1.7.3', {mainJs:'global.cortexRan = "override:" + require("path").basename(require("path").join(__dirname, ".."));'});
  AU.installPack(dir, r3.manifest, r3.gz);
  r = runBoot(pkg, home);
  assert.equal(r.ran, 'override:1.7.3'); assert.equal(r.boot.version, '1.7.3'); assert.equal(r.boot.appDir, path.join(dir, '1.7.3'));
  assert.equal(r.boot.require.resolve('./appupdate.js'), path.join(pkg, 'electron', 'appupdate.js'));
  assert.ok(fs.existsSync(path.join(dir, '1.7.3', '.starting'))); assert.equal(r.extraListeners, 1);
  r.boot.markGood();
  assert.equal(fs.existsSync(path.join(dir, '1.7.3', '.starting')), false);
  // a 1.7.4 that throws while starting → marked bad, relaunch; the next start uses 1.7.3 again
  const r4 = buildRelease('1.7.4', {mainJs:'throw new Error("broken build")'});
  AU.installPack(dir, r4.manifest, r4.gz);
  const err = console.error; console.error = () => {};
  try { r = runBoot(pkg, home); } finally { console.error = err; }
  assert.deepEqual(r.calls, ['relaunch', 'exit0']); assert.deepEqual(AU.readBad(dir), ['1.7.4']); assert.equal(r.extraListeners, 0);
  r = runBoot(pkg, home);
  assert.equal(r.ran, 'override:1.7.3'); r.boot.markGood();
  // incompatible Electron → installed version
  const r5 = buildRelease('1.7.5', {electron:'46.0.0'}); AU.installPack(dir, r5.manifest, r5.gz);
  r = runBoot(pkg, home);
  assert.equal(r.ran, 'override:1.7.3'); r.boot.markGood();
  assert.deepEqual(r.boot.skipped.map(s => s[0]), ['1.7.5', '1.7.4']);
});
