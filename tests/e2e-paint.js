// Cortex – the editor repaints only changed lines: after many random edits it must look exactly like a full repaint.
//   node tests/e2e-paint.js      (development only, runs the real app in the background)
'use strict';
const {setup} = require('./e2e-app.js');
const SCRIPT = `
  const x = await ready(), C = x.C, ta = x.ta, hl = x.d.querySelector('#hl'); await sleep(1500);
  C.S.autocorrect = false; let seed = 7; const rnd = n => (seed = seed * 16807 % 2147483647) % n;
  const bits = ['a', ' ', '\\n', '\\n\\n', '    ', '$$', '$x$', '{', '}', '%', '\\\\section{Neu}\\n', '\\\\begin{itemize}\\n    \\\\item x\\n\\n    \\\\item y\\n\\\\end{itemize}\\n', 'Wort', '\\\\begin{verbatim}', '\\t'];
  const all = () => Array.from({length:C.lineCount()}, (_, i) => C.lineEl(i));
  const snap = () => all().map(d => d.className.split(' ').filter(c => c !== 'cur').sort().join('.') + '|' + (d.style.getPropertyValue('--ind') || 0) + '|' + (d.style.getPropertyValue('--gw') || 0) + '|' + d.style.counterSet + '|' + d.innerHTML);
  let bad = 0, first = '', n = 0;
  for (let i = 0; i < 400; i++) {
    const L = ta.value.length, a = rnd(L + 1), b = rnd(3) ? a : Math.min(L, a + rnd(60)); ta.setSelectionRange(a, b);
    ta.setRangeText(rnd(4) ? bits[rnd(bits.length)] : '', a, b, 'end'); C.st.bufs[C.st.cur].text = ta.value;
    if (i % 37 === 0) C.st.lineErr = {[C.st.cur]:{[1 + rnd(9)]:'error', [1 + rnd(9)]:'warning'}}; if (i % 53 === 0) C.st.lineErr = {};
    if (i % 41 === 0) C.foldAll(false); if (i % 41 === 9) C.foldAll(true);
    C.paint(); if (rnd(3) === 0) { const p = rnd(ta.value.length + 1); ta.setSelectionRange(p, p); C.paint(); }
    const inc = snap(), cur = hl.querySelectorAll('.cur').length; C.repaint(); const full = snap(); n++;
    if (cur !== 1 || inc.join('\\n') !== full.join('\\n')) { bad++; if (!first) { const k = inc.findIndex((l, j) => l !== full[j]); first = i + ' line ' + k + ': ' + inc[k] + ' <> ' + full[k]; } }
    const B = C.HB(); if (B.reduce((a, b) => a + b.n, 0) !== C.lineCount() || B.some((b, j) => b.from !== B.slice(0, j).reduce((a, q) => a + q.n, 0) || (b.on && b.el.children.length !== b.n)) || C.lineCount() !== ta.value.split('\\n').length) { bad++; first ||= i + ' blocks'; }
    B.forEach(b => { if (b.on && rnd(2)) C.blkOff(b); }); C.hlSync();
  }
  // a long file: heights worked out beforehand against the real ones, jumps, and the way from the screen to the text and back
  await C.openFile('long.tex'); await sleep(600); const eds = x.d.querySelector('#edscroll'), B = C.HB(); let off = 0, est = 0, pos = 0;
  const built = B.filter(b => b.on).length, total = B.length, h0 = hl.getBoundingClientRect().height;
  B.forEach(b => { if (!b.on) { const h = b.h; C.lineEl(b.from); est++; if (Math.abs(b.el.getBoundingClientRect().height - h) > 1) off++; } }); const h1 = hl.getBoundingClientRect().height;
  const v = eds.getBoundingClientRect();
  for (const ln of [1, 700, 1500, 300, 1999, 5]) { C.gotoLine(ln); await sleep(700); const c = x.d.querySelector('#caret').getBoundingClientRect(); const p = C.posAt(c.left + 1, c.top + c.height / 2); if (p !== ta.selectionStart || c.top < v.top - 1 || c.bottom > v.bottom + 1 || !C.lineEl(ln - 1).classList.contains('cur')) { pos++; first ||= 'goto ' + ln + ' ' + p + ' ' + ta.selectionStart + ' ' + Math.round(c.top); } }
  const onEnd = C.HB().filter(b => b.on).length;
  // the text on screen must not jump while blocks above are built
  C.HB().forEach(b => b.on && C.blkOff(b)); let jump = 0; eds.scrollTop = 20000; await sleep(200);
  for (let i = 0; i < 60; i++) { const li = C.visLines()[0] + 8, a = C.lineEl(li).getBoundingClientRect().top; eds.scrollTop -= 90; C.hlSync(); await new Promise(f => x.W.requestAnimationFrame(f)); const d = C.lineEl(li).getBoundingClientRect().top - a; if (Math.abs(d - 90) > 1.5 && eds.scrollTop > 0) jump++; }
  return {n, bad, first, built, total, est, off, h0, h1, pos, onEnd, jump};
})()`;
(async () => { let long = ''; for (let i = 0; i < 2000; i++) long += i % 5 === 0 ? '' : ('    '.repeat(i % 3) + 'Die Messung zeigt, dass die \\textbf{Ionisationskammer} bei $U = 400$ V stabil-arbeitet, siehe https://example.org/ein/langer/pfad '.repeat(1 + i % 4)).slice(0, 60 + i * 37 % 500), long += '\n';
  const a = await setup({'long.tex':long}); const r = await a.run('(async () => {' + SCRIPT, {settings:{theme:'dark'}}); a.close(); console.log(JSON.stringify(r)); process.exit(r.bad || r.error || r.pos || r.jump || r.built > 12 ? 1 : 0); })();
