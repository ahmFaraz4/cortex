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
if (bad) { console.error('Build incomplete — do not publish. Run "npm run dist" again.'); process.exit(1); }
