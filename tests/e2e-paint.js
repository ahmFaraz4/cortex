// Cortex – the editor repaints only changed lines: after many random edits it must look exactly like a full repaint.
//   node tests/e2e-paint.js      (development only, runs the real app in the background)
'use strict';
const {setup} = require('./e2e-app.js');
const SCRIPT = `
  const x = await ready(), C = x.C, ta = x.ta, hl = x.d.querySelector('#hl'); await sleep(1500);
  C.S.autocorrect = false; let seed = 7; const rnd = n => (seed = seed * 16807 % 2147483647) % n;
  const bits = ['a', ' ', '\\n', '\\n\\n', '    ', '$$', '$x$', '{', '}', '%', '\\\\section{Neu}\\n', '\\\\begin{itemize}\\n    \\\\item x\\n\\n    \\\\item y\\n\\\\end{itemize}\\n', 'Wort', '\\\\begin{verbatim}', '\\t'];
  const snap = () => [...hl.children].map(d => d.className.split(' ').filter(c => c !== 'cur').sort().join('.') + '|' + (d.style.getPropertyValue('--ind') || 0) + '|' + (d.style.getPropertyValue('--gw') || 0) + '|' + d.style.counterSet + '|' + d.innerHTML);
  let bad = 0, first = '', n = 0;
  for (let i = 0; i < 400; i++) {
    const L = ta.value.length, a = rnd(L + 1), b = rnd(3) ? a : Math.min(L, a + rnd(60)); ta.setSelectionRange(a, b);
    ta.setRangeText(rnd(4) ? bits[rnd(bits.length)] : '', a, b, 'end'); C.st.bufs[C.st.cur].text = ta.value;
    if (i % 37 === 0) C.st.lineErr = {[C.st.cur]:{[1 + rnd(9)]:'error', [1 + rnd(9)]:'warning'}}; if (i % 53 === 0) C.st.lineErr = {};
    if (i % 41 === 0) C.foldAll(false); if (i % 41 === 9) C.foldAll(true);
    C.paint(); if (rnd(3) === 0) { const p = rnd(ta.value.length + 1); ta.setSelectionRange(p, p); C.paint(); }
    const inc = snap(), cur = hl.querySelectorAll('.cur').length; C.repaint(); const full = snap(); n++;
    if (cur !== 1 || inc.join('\\n') !== full.join('\\n')) { bad++; if (!first) { const k = inc.findIndex((l, j) => l !== full[j]); first = i + ' line ' + k + ': ' + inc[k] + ' <> ' + full[k]; } }
    if (i % 2) C.paint();
  }
  return {n, bad, first, lines:hl.children.length};
})()`;
(async () => { const a = await setup(); const r = await a.run('(async () => {' + SCRIPT, {settings:{theme:'dark'}}); a.close(); console.log(JSON.stringify(r)); process.exit(r.bad || r.error ? 1 : 0); })();
