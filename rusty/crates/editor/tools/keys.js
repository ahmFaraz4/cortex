// Runs the old editor's own keydown handler and insert helpers (index.html) on random texts and records what they do.
// node tools/keys.js   → tests/data/keys.json: [text, sel start, sel end, backward, key, shift, ctrl, alt, tab size, text after, start, end, backward]
const fs = require('fs'), path = require('path'), src = fs.readFileSync(path.join(__dirname, '../../../../index.html'), 'utf8');
const cut = (a, b) => { const i = src.indexOf(a), j = src.indexOf(b, i); if (i < 0 || j < 0) throw a; return src.slice(i, j); };
const code = cut("ta.addEventListener('keydown', e => {\n  const mod", '/* right-click on an unknown word') + cut('const ENVBODY', '};') + '};' + cut('function lineStart(pos)', '\n');
let H, U = '    ';
const ta = { value:'', selectionStart:0, selectionEnd:0, selectionDirection:'forward', addEventListener(t, f){ H = f; }, focus(){},
  setSelectionRange(a, b, d){ const n = this.value.length; this.selectionStart = Math.min(a, b, n); this.selectionEnd = Math.min(b, n); this.selectionDirection = d || 'forward'; } };
const insert = s => { const a = ta.selectionStart, b = ta.selectionEnd; ta.value = ta.value.slice(0, a) + s + ta.value.slice(b); ta.setSelectionRange(a + s.length, a + s.length); };
const setSel = (a, f) => f >= a ? ta.setSelectionRange(a, f, 'forward') : ta.setSelectionRange(f, a, 'backward');
const selAnchor = () => ta.selectionDirection === 'backward' ? ta.selectionEnd : ta.selectionStart;
const F = new Function('ta', 'insert', 'setSel', 'selAnchor', 'IND', 'markCur', 'autocorrect', 'moveVert', 'moveRowEdge', 'acClose', 'schedulePaint', `let AC = null, lastAC = null, goalX = null, acSuppress = false, acPend = false, acForce = false; ${code}; return {wrapSel, toggleComment, insertEnv, insertAtCaret, ENVBODY};`)
  (ta, insert, setSel, selAnchor, () => U, () => {}, () => {}, () => {}, () => {}, () => {}, () => {});
let seed = 7; const R = n => (seed = (seed * 1103515245 + 12345) % 2147483648, Math.floor(seed / 65536) % n), pick = a => a[R(a.length)];
const parts = ['\n', '\n', '\n    ', '\n  ', '\n        ', '\t', ' ', 'word', 'ä', '\\begin{itemize}', '\\begin{align*}', '\\begin{document}', '\\begin{figure}[ht]', '\\end{itemize}', '\\end{align*}', '\\item', '\\item text', '\\item ', '(', ')', '[', ']', '{', '}', '$', '$$', '\\', '\\\\', '%', '% x', 'ii', '.', ',', '()', '{}', '[]', '$x$', '\\textbf{'];
const keys = ['(', '[', '{', '$', ')', ']', '}', 'a', ' ', '\\', 'Enter', 'Enter', 'Tab', 'S-Tab', 'Backspace', 'Backspace', 'Delete', 'ArrowLeft', 'ArrowRight', 'S-ArrowLeft', 'S-ArrowRight', 'C-/', 'C-S-B', 'C-i', 'C-t', 'S-Enter'];
const envs = Object.keys(F.ENVBODY).concat('foo'), snips = ['\\section{#}', '\\cite{#}', '\\SI{#}{}'];
const out = [];
for (let n = 0; n < 6000; n++) {
  U = R(2) ? '    ' : '  '; let t = ''; for (let k = R(9); k >= 0; k--) t += pick(parts);
  let a = R(t.length + 1), b = R(3) ? a : R(t.length + 1); if (n % 3 === 0) { const i = t.search(/[\[({$]/); if (i >= 0) a = b = i + 1; } if (n % 7 === 0) a = b = t.length; const back = a > b; if (back) [a, b] = [b, a];
  ta.value = t; ta.setSelectionRange(a, b, back ? 'backward' : 'forward');
  let k = n % 10 === 9 ? pick(['env:' + pick(envs), 'ins:' + pick(snips)]) : pick(keys), s = false, c = false; const name = k;
  if (k.startsWith('env:')) F.insertEnv(k.slice(4)); else if (k.startsWith('ins:')) F.insertAtCaret(k.slice(4));
  else {
    if (k.startsWith('C-')) { c = true; k = k.slice(2); } if (k.startsWith('S-')) { s = true; k = k.slice(2); }
    let stop = false; H({key:k, code:'', ctrlKey:c, shiftKey:s, altKey:false, metaKey:false, preventDefault(){ stop = true; }, stopPropagation(){}});
    if (!stop) {   // what the text box itself does
      const x = ta.selectionStart, y = ta.selectionEnd, v = ta.value;
      if (k === 'Enter') insert('\n'); else if (k.length === 1) insert(k);
      else if (k === 'Backspace') { if (x === y) ta.setSelectionRange(Math.max(0, x - 1), x); insert(''); }
      else if (k === 'Delete') { if (x === y) ta.setSelectionRange(x, Math.min(v.length, x + 1)); insert(''); }
      else if (k.startsWith('Arrow')) { const d = k === 'ArrowLeft' ? -1 : 1, f = ta.selectionDirection === 'backward' ? x : y, q = Math.max(0, Math.min(v.length, f + d)); if (s) setSel(selAnchor(), q); else if (x !== y) ta.setSelectionRange(d < 0 ? x : y, d < 0 ? x : y); else ta.setSelectionRange(q, q); }
    }
  }
  out.push([t, a, b, back, name, U.length, ta.value, ta.selectionStart, ta.selectionEnd, ta.selectionDirection === 'backward']);
}
fs.writeFileSync(path.join(__dirname, '../tests/data/keys.json'), '[' + out.map(x => JSON.stringify(x)).join(',\n') + ']\n'); console.log(out.length);
