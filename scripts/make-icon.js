// Renders the Cortex logo (same drawing as drawIcon() in index.html) into build/icon.png and build/icon.ico.
//   npx electron scripts/make-icon.js
const {app, BrowserWindow} = require('electron');
const fs = require('fs'), path = require('path');
const OUT = path.join(__dirname, '..', 'build');
const SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const draw = `(size) => {
  const c = document.createElement('canvas'); c.width = c.height = size; const x = c.getContext('2d');
  x.scale(size / 256, size / 256);
  const g = x.createLinearGradient(0, 0, 0, 256); g.addColorStop(0, '#3567d6'); g.addColorStop(1, '#162f73');
  x.fillStyle = g; x.beginPath(); x.roundRect(8, 8, 240, 240, 58); x.fill();
  const hi = x.createLinearGradient(0, 8, 0, 120); hi.addColorStop(0, 'rgba(255,255,255,.18)'); hi.addColorStop(1, 'rgba(255,255,255,0)');
  x.fillStyle = hi; x.beginPath(); x.roundRect(8, 8, 240, 120, [58, 58, 0, 0]); x.fill();
  x.strokeStyle = 'rgba(0,0,0,.25)'; x.lineWidth = size <= 24 ? 40 : 34; x.lineCap = 'round';
  x.beginPath(); x.arc(122, 134, 76, 0.25 * Math.PI, 1.75 * Math.PI); x.stroke();
  x.strokeStyle = '#ffffff'; x.beginPath(); x.arc(122, 128, 76, 0.25 * Math.PI, 1.75 * Math.PI); x.stroke();
  x.fillStyle = '#5fe0c8'; x.beginPath(); x.arc(186, 128, size <= 24 ? 22 : 17, 0, 2 * Math.PI); x.fill();
  return c.toDataURL('image/png');
}`;
app.whenReady().then(async () => {
  const w = new BrowserWindow({show:false, webPreferences:{offscreen:true}});
  await w.loadURL('data:text/html,<html><body></body></html>');
  const pngs = [];
  for (const s of SIZES) {
    const url = await w.webContents.executeJavaScript(`(${draw})(${s})`);
    pngs.push({s, buf:Buffer.from(url.split(',')[1], 'base64')});
  }
  fs.mkdirSync(OUT, {recursive:true});
  fs.writeFileSync(path.join(OUT, 'icon.png'), pngs.find(p => p.s === 256).buf);
  // ICO with PNG-compressed images (supported since Windows Vista)
  const head = Buffer.alloc(6); head.writeUInt16LE(0, 0); head.writeUInt16LE(1, 2); head.writeUInt16LE(pngs.length, 4);
  const dir = Buffer.alloc(16 * pngs.length); let off = 6 + dir.length;
  pngs.forEach((p, i) => {
    const b = i * 16; dir.writeUInt8(p.s >= 256 ? 0 : p.s, b); dir.writeUInt8(p.s >= 256 ? 0 : p.s, b + 1); dir.writeUInt8(0, b + 2); dir.writeUInt8(0, b + 3);
    dir.writeUInt16LE(1, b + 4); dir.writeUInt16LE(32, b + 6); dir.writeUInt32LE(p.buf.length, b + 8); dir.writeUInt32LE(off, b + 12); off += p.buf.length;
  });
  fs.writeFileSync(path.join(OUT, 'icon.ico'), Buffer.concat([head, dir, ...pngs.map(p => p.buf)]));
  console.log('build/icon.png + build/icon.ico written (' + SIZES.join(', ') + ' px)');
  app.quit();
});
