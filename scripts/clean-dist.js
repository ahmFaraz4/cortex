// After `npm run dist`: moves older Cortex-*.exe builds (and cortex-app-*.pack) in dist/ to the Recycle Bin, so only the current version stays.
const fs = require('fs'), path = require('path'), {execFileSync} = require('child_process');
const R = path.join(__dirname, '..'), dist = path.join(R, 'dist');
const ver = require(path.join(R, 'package.json')).version;
if (!fs.existsSync(dist)) process.exit(0);
const old = fs.readdirSync(dist).filter(f => /^(Cortex-.*\.(exe|blockmap)|cortex-app-.*\.pack)$/.test(f) && !f.includes('-' + ver + '.') && !f.includes('-' + ver + '-'));
for (const f of old) {
  const p = path.join(dist, f);
  try {
    if (process.platform === 'win32') execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('${p.replace(/'/g, "''")}', 'OnlyErrorDialogs', 'SendToRecycleBin')`]);
    else fs.renameSync(p, path.join(require('os').homedir(), '.Trash', f));
    console.log('old build → Recycle Bin:', f);
  } catch(e) { console.warn('could not remove', f, e.message); }
}
