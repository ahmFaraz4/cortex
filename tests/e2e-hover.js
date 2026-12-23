// Cortex – the error message appears after the mouse rests for 2 s on a red line (development only, needs TeX): node tests/e2e-hover.js
'use strict';
const {setup} = require('./e2e-app.js');
let failed = 0; const check = (ok, what) => { console.log(ok ? '  ok  ' : '  FAIL', what); if (!ok) failed++; };
const SCRIPT = `(async () => {
  const {C, W, d} = await ready(), r = {}, hov = d.querySelector('#hov'), on = () => hov.classList.contains('on') && hov.querySelector('.hver') ? hov.innerText : '';
  await C.openFile('main.tex'); await C.compile(); await sleep(600);
  const at = i => { const q = C.lineEl(i).getBoundingClientRect(); return [q.left + 90, q.top + 8]; };
  const move = (x, y) => d.elementFromPoint(x, y).dispatchEvent(new W.MouseEvent('mousemove', {clientX:x, clientY:y, bubbles:true}));
  r.red = C.lineEl(3).classList.contains('err'); const [x, y] = at(3);
  move(x, y); await sleep(1500); r.early = on(); move(x + 1, y); await sleep(800); r.shown = on();
  move(x + 40, y); await sleep(500); r.stays = !!on();
  const [x2, y2] = at(2); move(x2, y2); await sleep(500); r.leaves = on(); await sleep(2000); r.good = on();
  move(x, y); await sleep(2200); r.again = !!on(); C.lineEl(3).dispatchEvent(new W.MouseEvent('mousedown', {clientX:x, clientY:y, button:0, detail:1, bubbles:true, cancelable:true})); W.dispatchEvent(new W.MouseEvent('mouseup')); await sleep(100); r.click = on();
  return r;
})()`;
(async () => {
  const a = await setup({'main.tex':'\\documentclass{article}\n\\begin{document}\nGuter Text.\nHier steht \\quatschbefehl im Text.\n\\end{document}\n'});
  const r = await a.run(SCRIPT, {settings:{theme:'dark'}, timeout:75000}); if (r.error) console.log(r);
  check(r.red, 'the line is red'); check(r.early === '', 'nothing before 2 s'); check(/Undefined control sequence/.test(r.shown) && /quatschbefehl/.test(r.shown), 'message after 2 s: ' + JSON.stringify(r.shown));
  check(r.stays, 'stays while the mouse moves on the line'); check(r.leaves === '' && r.good === '', 'gone on another line, nothing on a good line'); check(r.again && r.click === '', 'a click closes it');
  a.close(); console.log(failed ? failed + ' FAILED' : 'all ok'); process.exit(failed ? 1 : 0);
})();
