// After `npm run dist`: make sure BOTH builds of the current version exist and are complete.
// (A build that is cut off half-way leaves a tiny installer behind that does nothing when started.)
const fs = require('fs'), path = require('path');
const R = path.join(__dirname, '..'), ver = require(path.join(R, 'package.json')).version;
const files = [`Cortex-Setup-${ver}.exe`, `Cortex-${ver}-portable.exe`];
let bad = 0;
for (const f of files) {
  const p = path.join(R, 'dist', f);
  const size = fs.existsSync(p) ? fs.statSync(p).size : 0;
  const ok = size > 50 * 1024 * 1024;
  console.log(`${ok ? 'ok ' : 'BAD'} ${f}  ${(size / 1048576).toFixed(1)} MB`);
  if (!ok) bad++;
}
// auto-update metadata: latest.yml must name this version, the blockmap allows differential downloads
const yml = path.join(R, 'dist', 'latest.yml'), bm = path.join(R, 'dist', `Cortex-Setup-${ver}.exe.blockmap`);
const ymlOk = fs.existsSync(yml) && fs.readFileSync(yml, 'utf8').split(String.fromCharCode(10)).some(l => l.trim() === 'version: ' + ver);
console.log(`${ymlOk ? 'ok ' : 'BAD'} latest.yml (update info for ${ver})`); if (!ymlOk) bad++;
console.log(`${fs.existsSync(bm) ? 'ok ' : 'BAD'} ${path.basename(bm)}`); if (!fs.existsSync(bm)) bad++;
// app update (no installer): manifest for this version, pack with the right size/sha512 that contains the main files
{
  const AU = require(path.join(R, 'electron', 'appupdate.js'));
  let msg = '';
  try {
    const m = JSON.parse(fs.readFileSync(path.join(R, 'dist', AU.MANIFEST), 'utf8'));
    const why = AU.checkManifest(m);
    if (why) throw new Error(why);
    if (m.version !== ver) throw new Error(`is for ${m.version}, not ${ver}`);
    const gz = fs.readFileSync(path.join(R, 'dist', m.file));
    if (gz.length !== m.size || AU.sha512(gz) !== m.sha512) throw new Error(m.file + ' does not match its sha512/size');
    const names = AU.readPack(gz).map(f => f.p);
    for (const need of ['electron/main.js', 'electron/boot.js', 'electron/preload.js', 'index.html', 'shell.html', 'home.html', 'pdfwin.html', 'package.json'])
      if (!names.includes(need)) throw new Error(m.file + ' is missing ' + need);
    msg = `${m.file} (${names.length} files, ${(m.size / 1048576).toFixed(2)} MB, Electron ${AU.major(m.electron)}, min. installed ${m.minShell})`;
  } catch(e) { msg = 'BAD ' + e.message; }
  const ok = !msg.startsWith('BAD');
  console.log(`${ok ? 'ok ' : 'BAD'} ${AU.MANIFEST} + ${ok ? msg : msg.slice(4)}`); if (!ok) bad++;
}
if (bad) { console.error('Build incomplete — do not publish. Run "npm run dist" again.'); process.exit(1); }
