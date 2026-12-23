// Cortex – saving never empties a file (development only): node tests/e2e-save.js [appDir]
// 1. several saves at the same time while typing; 2. another program empties the file for a moment, then writes it
'use strict';
const fs = require('fs'), path = require('path'), {setup} = require('./e2e-app.js');
const app = path.resolve(process.argv[2] || path.join(__dirname, '..'));
let big = ''; for (let i = 0; i < 1500; i++) big += `Zeile ${i} mit etwas Text, damit die Datei nicht ganz klein ist.\n`;
const SCRIPT = `(async () => {
  const {C, W, d, ta} = await ready(), r = {}; await C.openFile('chapters/big.tex'); await sleep(500);
  const full = ta.value.length; let min = full, typed = '', back = 0; ta.focus(); ta.setSelectionRange(0, 0);
  const look = () => { const v = ta.value; min = Math.min(min, v.length); if (!v.startsWith(typed)) back++; };
  const t0 = performance.now();
  for (let i = 0; i < 250 && performance.now() - t0 < 15000 && min > full / 2; i++) {
    const c = 'abcdefgh '[i % 9]; d.execCommand('insertText', false, c); typed += c;
    W.cortexFlush(); await sleep(i % 7); W.cortexFlush(); if (i % 3 === 0) W.dispatchEvent(new W.Event('focus')); await sleep(5); look();
  }
  await W.cortexFlush(); await sleep(400); look();
  r.full = full; r.min = min; r.lostTyping = back; r.typed = typed.length;
  if (min > full / 2) {
    d.execCommand('insertText', false, 'MARKE'); await W.cortexFlush(); let low = ta.value.length;
    for (let i = 0; i < 60; i++) { W.dispatchEvent(new W.Event('focus')); await sleep(40); low = Math.min(low, ta.value.length); }
    r.externalMin = low; r.externalMerged = ta.value.includes('% extern');
  }
  return r;
})()`;
(async () => {
  const a = await setup({'chapters/big.tex':big}, app), f = path.join(a.PROJ, 'chapters', 'big.tex'); let done = false;
  const poll = setInterval(() => { let t = ''; try { t = fs.readFileSync(f, 'utf8'); } catch(e) {} if (done || !t.includes('MARKE')) return; done = true; fs.writeFileSync(f, ''); setTimeout(() => fs.writeFileSync(f, t + '% extern\n'), 150); }, 25);
  const r = await a.run(SCRIPT, {timeout:70000}); clearInterval(poll); delete r.log;
  let disk = 0; try { disk = fs.statSync(f).size; } catch(e) {}
  const ok = r.min >= r.full && !r.lostTyping && r.externalMin >= r.full && r.externalMerged && disk >= r.full;
  console.log(ok ? 'ok' : 'FAILED', JSON.stringify({...r, disk})); a.close(); process.exit(ok ? 0 : 1);
})();
