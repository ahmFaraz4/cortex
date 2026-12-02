// After `npm run dist` (or `npm run app-update`): builds the app update for the current version into dist/:
//   cortex-app-X.Y.Z.pack  – our own files (the same list as build.files in package.json, without node_modules)
//   cortex-app.json        – manifest: version, size, sha512, and what the installed app must provide
// Both are attached to the GitHub release next to the installer. Installed apps whose Electron major version and
// native modules match (and whose installed version is >= cortexMinShell) update with this pack only, without the
// installer; all others fall back to the installer (latest.yml).
const fs = require('fs'), path = require('path');
const AU = require('../electron/appupdate.js');
const R = path.join(__dirname, '..'), DIST = path.join(R, 'dist');
const pkg = require(path.join(R, 'package.json'));
const ver = pkg.version;

// expand build.files: plain files, "dir/**" and exclusions "!**/*.ext" (anything else is an error, so this list
// cannot silently drift away from what electron-builder packs)
function listFiles(){
  const inc = [], exc = [];
  for (const pat of pkg.build.files) {
    if (pat.startsWith('!')) { const m = /^!\*\*\/\*(\.[\w.]+)$/.exec(pat); if (!m) throw new Error('unsupported pattern in build.files: ' + pat); exc.push(m[1]); }
    else inc.push(pat);
  }
  const out = new Set();
  const walk = rel => {
    for (const d of fs.readdirSync(path.join(R, rel), {withFileTypes:true})) {
      const r = rel + '/' + d.name;
      if (d.isDirectory()) walk(r); else if (d.isFile()) out.add(r);
    }
  };
  for (const pat of inc) {
    if (/^[\w.-]+(\/[\w.-]+)*\/\*\*$/.test(pat)) { const dir = pat.slice(0, -3); if (!fs.existsSync(path.join(R, dir))) throw new Error('missing folder ' + dir + ' (run npm run vendor?)'); walk(dir); }
    else if (/^[\w.-]+(\/[\w.-]+)*$/.test(pat)) { if (!fs.existsSync(path.join(R, pat))) throw new Error('missing file ' + pat); out.add(pat); }
    else throw new Error('unsupported pattern in build.files: ' + pat);
  }
  return [...out].filter(f => !exc.some(e => f.endsWith(e))).sort();
}

const files = listFiles();
for (const need of ['electron/main.js', 'electron/boot.js', 'electron/appupdate.js', 'index.html', 'shell.html', 'home.html', 'pdfwin.html', 'package.json'])
  if (!files.includes(need)) throw new Error('build.files does not include ' + need);
const gz = AU.makePack(R, files);
const manifest = {
  name:'cortex-app', format:1, version:ver,
  file:AU.packName(ver), size:gz.length, sha512:AU.sha512(gz),
  electron:require(path.join(R, 'node_modules', 'electron', 'package.json')).version,
  fingerprint:AU.shellFingerprint(R),
  minShell:pkg.cortexMinShell || ver,
  created:new Date().toISOString()
};
const bad = AU.checkManifest(manifest); if (bad) throw new Error('manifest: ' + bad);
AU.readPack(gz);                                   // self-check: the pack reads back
fs.mkdirSync(DIST, {recursive:true});
fs.writeFileSync(path.join(DIST, manifest.file), gz);
fs.writeFileSync(path.join(DIST, AU.MANIFEST), JSON.stringify(manifest, null, 2) + '\n');
console.log(`app update ${ver}: ${files.length} files, ${(gz.length / 1048576).toFixed(2)} MB → dist/${manifest.file} + dist/${AU.MANIFEST}`);
console.log(`  runs on installed Cortex >= ${manifest.minShell} with Electron ${AU.major(manifest.electron)}.x and native modules ${manifest.fingerprint}`);
