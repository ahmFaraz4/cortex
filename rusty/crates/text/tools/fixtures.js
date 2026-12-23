// Expected values for the tests of highlight.rs, brackets.rs and fold.rs, produced by the functions of the old app.
// Run: node tools/fixtures.js   (reads ../../../index.html, writes tests/data/*.json)
const fs = require('fs'), path = require('path');
const html = fs.readFileSync(path.join(__dirname, '../../../../index.html'), 'utf8');
const cut = (a, b) => { const i = html.indexOf(a); if (i < 0) throw a; const j = html.indexOf(b, i); if (j < 0) throw b; return html.slice(i, j); };
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const unesc = s => s.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&amp;/g, '&');
const src = cut('const RAWARGS', '/* ---- blocks of lines') + cut('const SECLV', '// lines were inserted or removed: move the folds') + cut('function brScan', 'const brOn');
const {hiLine, foldRanges, brScan} = new Function('esc', 'spellWrap', src + '; return {hiLine, foldRanges, brScan};')(esc, esc);
let seed = 7; const rnd = n => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return Math.floor(seed / 65536) % n; };
const pick = a => a[rnd(a.length)];
// html of a line → ["classes|text", …], neighbours of the same class joined
function spans(h){
  const out = [], st = []; const re = /<span class="([^"]*)">|<\/span>|([^<]+)/g; let m;
  while ((m = re.exec(h))) { if (m[1] !== undefined) st.push(m[1]); else if (m[2] !== undefined) { const c = st.filter((x, i) => !(x === 'm' && st[i - 1] === 'h')).join(' ').replace(/^(o|a) k$/, 'k'), t = unesc(m[2]), p = out[out.length - 1]; if (p && p[0] === c) p[1] += t; else out.push([c, t]); } else st.pop(); }
  return out.map(x => x[0] + '|' + x[1]);
}
const F = ['\\section', '\\section*', '{Heading $x^2$ text}', '[short]', '{', '}', '[', ']', '$', '$$', '\\(', '\\)', '\\[', '\\]', '\\\\', '\\\\[2mm]', '%', '\\%', ' % comment', '\\item[a]', '\\item', '\\begin{figure}[htbp]', '\\begin{', '\\end{itemize}', '\\label{fig:a}', '\\cite[S.~3]{key1,key2}', '\\parencite{x}',
  '\\includegraphics[width=0.8\\linewidth]{img/a}', '\\SI{3}{\\milli\\gray}', '\\newcommand{\\foo}[1]{\\textbf{#1}}', '\\left[a\\right]', '\\bigskip[1]', '&', '~', '#1', '^2', '_i', 'key =', 'key=value, ', '  ', ' ', 'words and Größe', 'x', 'ä', '\\alpha', '\\', '\\{', '\\}', '\\"a', '\\ä', '\\@foo', '\\cite@x{a}', '\\title', '\\frametitle{A {b} c}', '\\\t', '\t', 'http://a.b/c?d=e&f', '–', '😀'];
const real = ['main.tex', 'preamble.tex', 'chapters/introduction.tex', 'chapters/results.tex', 'chapters/theory.tex', 'references.bib'].map(f => fs.readFileSync(path.join(__dirname, '../../../testdata/sample', f), 'utf8').replace(/\r/g, ''));
const L = new Set(['']); for (const t of real) t.split('\n').forEach(l => L.add(l));
while (L.size < 900) { let s = ''; for (let i = 1 + rnd(7); i > 0; i--) s += pick(F); L.add(s); }
const hi = []; for (const l of L) for (const m of [false, true]) { if (m && rnd(3)) continue; const r = hiLine(l, m); hi.push({l, m, a:!!r.m, s:spans(r.h)}); }
fs.writeFileSync(path.join(__dirname, '../tests/data/highlight.json'), '[\n' + hi.map(x => JSON.stringify(x)).join(',\n') + '\n]\n');
// whole documents (ASCII): brackets and folds
const D = ['\\begin{document}', '\\end{document}', '\\begin{figure}', '\\end{figure}', '\\begin {itemize}', '\\end{itemize}', '\\section{A}', '  \\subsection*{B}', '\\chapter[x]{C}', '\\paragraph {D}', '\\sectionx{E}', '% \\begin{figure}', 'a \\% \\end{figure}', '\\begin{a}\\begin{b}', '\\end{b}\\end{a}', '\\begin{verbatim}', '\\end{verbatim}', '\\begin{lstlisting}[x={y]', '\\end{lstlisting}', '\\begin{comment}', '\\end{comment}', '\\begin{Verbatim*} { ( ', '\\end{Verbatim*} }', '\\verb|{| [', '\\verb*+(+ )', '\\verb', '\\verbatim {', '\\verb|{', 'text {a [b (c) d] e}', '[0,1) and (', '{ [ } ]', '} {', '\\{ \\( ( \\] )', '', '', '   ', 'words', 'x % { [', '\\\\{x}', 'end \\'];
const docs = real.slice(); while (docs.length < 400) { const a = []; for (let i = 1 + rnd(25); i > 0; i--) a.push(rnd(6) ? pick(D) : pick(D) + pick(D)); docs.push(a.join('\n')); }
const out = docs.map(t => { t = t.replace(/[^\x00-\x7f]/g, '?'); const b = brScan(t); return {t, folds:[...foldRanges(t.split('\n'))].sort((x, y) => x[0] - y[0]), br:b.pos.map((p, i) => [p, b.cls[i], b.partner.get(p) ?? -1])}; });
fs.writeFileSync(path.join(__dirname, '../tests/data/docs.json'), '[\n' + out.map(x => JSON.stringify(x)).join(',\n') + '\n]\n');
console.log(hi.length, 'lines', out.length, 'documents');
