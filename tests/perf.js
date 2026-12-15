// Cortex – measures the real app with a large project (development only): node tests/perf.js [appDir] [rounds]
'use strict';
const path = require('path'), {setup} = require('./e2e-app.js');
const app = path.resolve(process.argv[2] || path.join(__dirname, '..')), N = +process.argv[3] || 3;
const para = i => `Die Messung Nummer ${i} zeigt, dass die \\textbf{Ionisationskammer} bei $U = ${i}\\,\\mathrm{V}$ stabil arbeitet \\cite{key${i % 50}}. Weitere Werte stehen in \\ref{tab:${i}}.`;
let big = ''; for (let i = 0; i < 900; i++) big += (i % 30 ? '' : `\\section{Abschnitt ${i / 30}}\n`) + para(i) + '\n\\begin{itemize}\n    \\item Punkt eins\n    \\item Punkt zwei\n\\end{itemize}\n\n';
const files = {'chapters/big.tex':big, 'references.bib':Array.from({length:50}, (_, i) => `@article{key${i}, title={Titel ${i}}, author={Autor, A.}, year={20${10 + i % 10}}}`).join('\n')};
for (let i = 0; i < 60; i++) files[`figures/bild${i}.txt`] = 'x';
const SCRIPT = `(async () => {
  const r = {}, t0 = performance.now(); const x = await ready(), C = x.C, W = x.W, ta = x.ta; r.open = performance.now() - t0;
  const med = a => { a.sort((p, q) => p - q); return a[a.length >> 1]; }, p95 = a => a[Math.floor(a.length * .95)];
  const frame = () => new Promise(f => W.requestAnimationFrame(() => { const c = new W.MessageChannel(); c.port1.onmessage = f; c.port2.postMessage(0); }));   // after the frame was painted
  await sleep(3000);
  let t = performance.now(); await C.openFile('chapters/big.tex'); await frame(); r.openBig = performance.now() - t; await sleep(1500);
  r.lines = ta.value.split('\\n').length;
  const pos = ta.value.indexOf('Die Messung Nummer 450'); C.selectRange(pos, pos); await sleep(800);
  const type = async (s, w) => { const a = []; for (const ch of s) { await frame(); const t = performance.now(); x.d.execCommand('insertText', false, ch); await frame(); a.push(performance.now() - t); await sleep(w); } const m = med(a); return [m, p95(a)]; };
  ta.focus(); [r.type, r.typeP95] = await type('Dies ist ein laengerer Satz zum Testen des Editors ', 25);
  [r.newline] = await type('\\n\\n\\n\\n\\n\\n\\n\\n', 60); await sleep(600);
  const eds = x.d.querySelector('#edscroll'), sc = []; for (let i = 0; i < 80; i++) { const t = performance.now(); eds.scrollTop += 220; await frame(); sc.push(performance.now() - t); } r.scroll = med(sc); r.scrollP95 = p95(sc);
  await sleep(800); const sw = []; for (let i = 0; i < 8; i++) { const t = performance.now(); await C.openFile(i % 2 ? 'chapters/big.tex' : 'main.tex'); await frame(); sw.push(performance.now() - t); await sleep(250); } r.tab = med(sw);
  const la = []; for (let i = 0; i < 10; i++) { const t = performance.now(); C.layout(true); await frame(); la.push(performance.now() - t); await sleep(120); } r.layout = med(la);
  r.nodes = x.d.getElementsByTagName('*').length; r.heapMB = performance.memory.usedJSHeapSize / 1048576;
  for (const k in r) r[k] = Math.round(r[k] * 10) / 10; return r;
})()`;
(async () => {
  const a = await setup(files, app), all = [];
  for (let i = 0; i < N; i++) { const r = await a.run(SCRIPT, {settings:{theme:'dark'}}); if (r.error) { console.log(r); process.exit(1); } delete r.log; all.push(r); }
  const out = {}; for (const k in all[0]) out[k] = all.map(r => r[k]).sort((p, q) => p - q)[all.length >> 1];
  console.log(JSON.stringify(out)); a.close(); process.exit(0);
})();
