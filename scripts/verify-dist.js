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
if (bad) { console.error('Build incomplete — do not publish. Run "npm run dist" again.'); process.exit(1); }
