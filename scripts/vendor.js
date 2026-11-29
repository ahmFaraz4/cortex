// Copies the offline libraries into vendor/ (pdf.js, Inter, JetBrains Mono, xterm.js, KaTeX).
// Run after `npm install`:  npm run vendor
const fs = require('fs'), path = require('path');
const R = path.join(__dirname, '..'), NM = path.join(R, 'node_modules'), V = path.join(R, 'vendor');
const cp = (from, to) => { fs.mkdirSync(path.dirname(path.join(V, to)), {recursive:true}); fs.copyFileSync(path.join(NM, from), path.join(V, to)); };
cp('pdfjs-dist/build/pdf.min.js', 'pdfjs/pdf.min.js');
cp('pdfjs-dist/build/pdf.worker.min.js', 'pdfjs/pdf.worker.min.js');
cp('pdfjs-dist/web/pdf_viewer.js', 'pdfjs/pdf_viewer.js');
cp('pdfjs-dist/web/pdf_viewer.css', 'pdfjs/pdf_viewer.css');
for (const f of fs.readdirSync(path.join(NM, 'pdfjs-dist/web/images'))) cp('pdfjs-dist/web/images/' + f, 'pdfjs/images/' + f);
let css = '';
for (const [pkg, fam, ws] of [['inter', 'Inter', [400, 500, 600, 700]], ['jetbrains-mono', 'JetBrains Mono', [400, 500, 700]]]) {
  for (const w of ws) {
    const f = `${pkg}-latin-${w}-normal.woff2`;
    cp(`@fontsource/${pkg}/files/${f}`, `fonts/${f}`);
    css += `@font-face{font-family:"${fam}";font-style:normal;font-weight:${w};font-display:swap;src:url(${f}) format("woff2")}\n`;
  }
}
fs.writeFileSync(path.join(V, 'fonts', 'fonts.css'), css);
for (const [from, to] of [['@xterm/xterm/lib/xterm.js', 'xterm/xterm.js'], ['@xterm/xterm/css/xterm.css', 'xterm/xterm.css'], ['@xterm/addon-fit/lib/addon-fit.js', 'xterm/addon-fit.js']]) {
  if (fs.existsSync(path.join(NM, from))) cp(from, to);
}
// KaTeX: offline formula previews (hover over math, \ref to equations)
cp('katex/dist/katex.min.js', 'katex/katex.min.js');
cp('katex/dist/katex.min.css', 'katex/katex.min.css');
for (const f of fs.readdirSync(path.join(NM, 'katex/dist/fonts'))) if (f.endsWith('.woff2')) cp('katex/dist/fonts/' + f, 'katex/fonts/' + f);
console.log('vendor/ ready:', fs.readdirSync(V).join(', '));
