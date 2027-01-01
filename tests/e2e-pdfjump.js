// Cortex – double-click in the PDF jumps to the word in the source (development only, needs TeX): node tests/e2e-pdfjump.js [appDir]
'use strict';
const fs = require('fs'), path = require('path'), {setup} = require('./e2e-app.js');
let failed = 0; const check = (ok, what) => { console.log(ok ? '  ok  ' : '  FAIL', what); if (!ok) failed++; };
const script = dir => `(async () => {
  const {C, W, d, ta} = await ready(${JSON.stringify(dir)}), r = {};
  const word = () => { const a = ta.selectionStart; return C.st.cur + ':' + (/^[\\p{L}]+/u.exec(ta.value.slice(a, a + 40)) || [''])[0]; };
  const seen = () => { const c = d.querySelector('#edscroll').getBoundingClientRect(), i = ta.value.slice(0, ta.selectionStart).split('\\n').length - 1, q = C.lineEl(i)?.getBoundingClientRect(); return !!q && c.height > 50 && q.height > 0 && q.top >= c.top - 2 && q.bottom <= c.bottom + 2; };
  const dbl = async w => {
    const span = await until(() => [...d.querySelectorAll('#pv .textLayer span')].find(s => !s.children.length && s.textContent.includes(w) && s.getBoundingClientRect().width), 15000);
    span.scrollIntoView({block:'center'}); await sleep(400); const n = span.firstChild, at = n.nodeValue.indexOf(w), g = d.createRange(); g.setStart(n, at); g.setEnd(n, at + w.length); const q = g.getBoundingClientRect();
    const x = q.left + q.width / 2, y = q.top + q.height / 2; (d.elementFromPoint(x, y) || span).dispatchEvent(new W.MouseEvent('dblclick', {clientX:x, clientY:y, bubbles:true, cancelable:true, detail:2}));
    await sleep(1500); return word() + (seen() ? '' : ' (not visible)');
  };
  await C.openFile('main.tex'); await C.compile(); await sleep(1500); r.status = d.querySelector('#stxt').textContent;
  r.beside = await dbl('Zebrastreifen'); r.chapter = await dbl('Kapitelwort'); r.umlaut = await dbl('Nebelhorn');
  await C.openFile('main.tex'); C.setDock(true); await sleep(900); ta.setSelectionRange(0, 0);
  r.tabSame = await dbl('Zebrastreifen'); C.setDock(true); await sleep(900); r.tabOther = await dbl('Kapitelwort');
  C.setDock(false); await sleep(500);
  return r;
})()`;
(async () => {
  const fill = n => Array.from({length:n}, (_, i) => `Absatz Nummer ${i} mit etwas Text.\n`).join('\n');
  const files = {'main.tex':'\\documentclass{article}\n\\usepackage[T1]{fontenc}\n\\begin{document}\n' + fill(120) + '\nHier steht das Zebrastreifen Wort im Satz.\n\n\\input{chapters/intro}\n\\input{chapters/Übung}\n\\end{document}\n', 'chapters/intro.tex':'Erster Satz.\n\nEin Kapitelwort steht hier.\n', 'chapters/Übung.tex':'Noch ein Satz.\n\nDas Nebelhorn im Kapitel.\n'};
  const a = await setup(files, process.argv[2] ? path.resolve(process.argv[2]) : undefined), two = path.join(a.HOME, 'Projects', 'Prüfung & Größe');
  for (const [k, t] of Object.entries(files)) { const p = path.join(two, k); fs.mkdirSync(path.dirname(p), {recursive:true}); fs.writeFileSync(p, t); }
  for (const dir of [a.PROJ, two.replace(/\\/g, '/')]) {
    console.log(dir.split('/').pop()); const r = await a.run(script(dir), {settings:{theme:'dark'}, timeout:120000}); console.log('  ', JSON.stringify(r));
    for (const [k, w] of Object.entries({beside:'main.tex:Zebrastreifen', chapter:'chapters/intro.tex:Kapitelwort', umlaut:'chapters/Übung.tex:Nebelhorn', tabSame:'main.tex:Zebrastreifen', tabOther:'chapters/intro.tex:Kapitelwort'})) check(r[k] === w, k + ': ' + r[k]);
  }
  a.close(); console.log(failed ? failed + ' FAILED' : 'all ok'); process.exit(failed ? 1 : 0);
})();
