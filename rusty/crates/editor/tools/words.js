// Ctrl+←/→/↑/↓, Ctrl+Backspace/Delete in a Chromium text area (Linux): expected values for the tests.
// Windows differs only in Ctrl+→ and Ctrl+Delete: there the spaces behind the word are skipped, too.
const {chromium} = require('playwright'), fs = require('fs'), path = require('path');
const T = ['Hello World  foo_bar, (a.b) x-y can\'t 3.14 1,5', '\\section{Einführung in die Größe} \\label{sec:intro}', 'a $x_{i}^{2} + \\alpha$ b', 'one two\n  three\n\nfour', 'end.\n\\begin{x}[y=z]  \n\titem  \n', '... --- !!! a{}[]()b', 'https://a.b/c?d=e&f=g', 'äöü ßßß é–ü „Wort“ 10 %', '\\textbf{\\emph{a b}} & c \\\\'];
(async () => {
  const b = await chromium.launch({executablePath:'/usr/bin/google-chrome'}), p = await b.newPage();
  await p.setContent('<textarea id=t rows=12 cols=90 wrap=off style="font:14px monospace"></textarea>'); const out = [];
  for (const t of T) for (const k of ['Control+ArrowRight', 'Control+ArrowLeft', 'Control+ArrowUp', 'Control+ArrowDown', 'Control+Backspace', 'Control+Delete']) {
    const r = []; const edit = /Back|Del/.test(k);
    for (let i = 0; i <= t.length; i++) { await p.evaluate(([t, i]) => { const e = document.getElementById('t'); e.value = t; e.focus(); e.setSelectionRange(i, i); }, [t, i]); await p.keyboard.press(k); r.push(await p.evaluate(ed => { const e = document.getElementById('t'); return ed ? [e.selectionStart, e.value.length] : e.selectionStart; }, edit)); }
    out.push({t, k:k.slice(8), r});
  }
  fs.writeFileSync(path.join(__dirname, '../tests/data/words.json'), '[\n' + out.map(x => JSON.stringify(x)).join(',\n') + '\n]\n'); await b.close();
  for (const o of out) if (!/Up|Down/.test(o.k)) { const s = new Set(o.r.flat ? o.r.map(x => Array.isArray(x) ? x[0] : x) : o.r); if (/Arrow/.test(o.k)) console.log(o.k, JSON.stringify([...o.t].map((c, i) => (s.has(i) ? '|' : '') + c).join('') + (s.has(o.t.length) ? '|' : ''))); } else if (o.t.includes('\n')) console.log(o.k, JSON.stringify(o.t), o.r.join(' '));
})();
