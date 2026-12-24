// Where Chromium wraps lines with the CSS of the old editor: expected values for wrap.rs.
// NODE_PATH=<playwright> node tools/wrap.js  → tests/data/wrap.json: [line, width of the text column incl. paddings, tab size, [row starts in UTF-16]]
const {chromium} = require('playwright'), fs = require('fs'), path = require('path');
let seed = 11; const rnd = n => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return Math.floor(seed / 65536) % n; }; const pick = a => a[rnd(a.length)];
const W = ['The', 'period', 'of', 'a', 'pendulum', '\\SI{2}{\\percent}', '\\cite[S.~3]{taylor1997,landau}', '$x_{i}^2$', 'table-format=1.3', '1234-5678', '(see', 'text)', '\\textbf{fett}', 'Größenordnung', 'für', 'Donaudampfschifffahrtsgesellschaftskapitänsmützenfabrikantenverband', '–', '—', '-1', 'x-1', 'what?yes', 'a?b', '}{', '\\\\[2mm]', '„Zitat“', '\\enquote{a}ä', 'a…b', '1…2', 'http://www.example.org/a/b/c?d=e&f=g#h', '5\u00a0cm', '\t', ' ', '  ', '&', '&{b}', '×3', 'é{x}', 'x–y', 'x—y', '§ 4', '°C', '%', 'end.', 'a,b,c', '"a"-b', '\\begin{tabular}{S[table-format=1.2] S[table-format=1.3(1)]}'];
(async () => {
  const b = await chromium.launch({executablePath:'/usr/bin/google-chrome'}), p = await b.newPage();
  const font = fs.readFileSync(path.join(__dirname, '../../ui/assets/fonts/jetbrains-mono-400.ttf')).toString('base64');
  await p.setContent(`<style>@font-face{font-family:JB;src:url(data:font/ttf;base64,${font})}#hl{margin:0;padding:12px 20px 0 60px;box-sizing:border-box;font:13.5px/1.6 JB;font-variant-ligatures:none;white-space:pre-wrap;overflow-wrap:anywhere;word-break:normal}
    .ln{position:relative;min-height:1.6em;padding-left:calc(var(--ind,0) * 1ch);text-indent:calc(var(--ind,0) * -1ch)}</style><div id=hl></div>`);
  await p.evaluate(() => document.fonts.load('13.5px JB'));
  const cases = []; for (let i = 0; i < 1500; i++) { let s = pick(['', '', '    ', '  ', '\t', '        ', '                      ']); for (let k = 1 + rnd(22); k > 0; k--) s += pick(W) + (rnd(5) ? ' ' : ''); cases.push([s, 200 + rnd(500), rnd(2) ? 4 : 2]); }
  const out = await p.evaluate(cases => cases.map(([s, w, T]) => {
    const hl = document.getElementById('hl'); hl.style.width = w + 'px'; hl.style.tabSize = T; hl.textContent = '';
    const indOf = l => { let n = 0; for (const c of l) { if (c === ' ') n++; else if (c === '\t') n += T - n % T; else return Math.min(n, 40); } return 0; };
    const d = document.createElement('div'); d.className = 'ln'; d.textContent = s; d.style.setProperty('--ind', indOf(s)); hl.appendChild(d);
    const t = d.firstChild, q = document.createRange(), rows = []; let top = null; const x0 = d.getBoundingClientRect().left, first = [];
    for (let i = 0; i < s.length; i++) { q.setStart(t, i); q.setEnd(t, i + 1); const r = q.getClientRects()[0]; if (!r) continue; if (top !== null && r.top > top + 3) { rows.push(i); first.push(+(r.left - x0).toFixed(2)); } if (top === null || r.top > top + 3) top = r.top; }
    return [s, w, T, rows, d.getBoundingClientRect().height];
  }), cases);
  fs.writeFileSync(path.join(__dirname, '../tests/data/wrap.json'), '[\n' + out.map(x => JSON.stringify(x)).join(',\n') + '\n]\n'); console.log(out.length, out.filter(x => x[3].length).length); console.log(out.slice(0, 4)); await b.close();
})();
