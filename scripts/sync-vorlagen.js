// Copies the templates from C:\Users\frazi\Cortex\Vorlagen (the source of truth) into ./vorlagen,
// which the installer ships. On first start the app copies them to ~/Cortex/Vorlagen.
//   npm run vorlagen
const fs = require('fs'), path = require('path');
const SRC = path.join(__dirname, '..', '..', 'Vorlagen'), DST = path.join(__dirname, '..', 'vorlagen');
if (!fs.existsSync(SRC)) { console.error('Not found:', SRC); process.exit(1); }
fs.rmSync(DST, {recursive:true, force:true});
const skip = p => /(^|[\\/])(original|_entwurf-logo|__pycache__|Unterschrift\.\w+)([\\/]|$)/.test(p);
for (const name of fs.readdirSync(SRC)) {
  const s = path.join(SRC, name);
  if (skip(name)) continue;
  fs.cpSync(s, path.join(DST, name), {recursive:true, filter:p => !skip(path.relative(SRC, p))});
}
console.log('vorlagen/ ←', SRC, ':', fs.readdirSync(DST).join(', '));
