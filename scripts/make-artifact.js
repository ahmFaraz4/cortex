// Builds the Claude-artifact variant of index.html (pdf.js + fonts from the CDN instead of vendor/).
//   npm run artifact   →  dist-artifact/index.html (+ dict/ stays as published)
const fs = require('fs'), path = require('path');
const R = path.join(__dirname, '..');
let s = fs.readFileSync(path.join(R, 'index.html'), 'utf8');
const local = /<!-- offline libraries[^\n]*-->\n<link href="vendor\/fonts\/fonts.css" rel="stylesheet">\n<script src="vendor\/pdfjs\/pdf.min.js"><\/script>/;
if (!local.test(s)) { console.error('vendor block not found in index.html'); process.exit(1); }
s = s.replace(local, `<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500;700&display=swap" rel="stylesheet">
<script src="https://cdnjs.cloudflare.com/ajax/libs/pdf.js/3.11.174/pdf.min.js"></script>
<script src="https://cdnjs.cloudflare.com/ajax/libs/pdf.js/3.11.174/pdf.worker.min.js"></script>`);
fs.mkdirSync(path.join(R, 'dist-artifact'), {recursive:true});
fs.writeFileSync(path.join(R, 'dist-artifact', 'index.html'), s);
console.log('dist-artifact/index.html written');
