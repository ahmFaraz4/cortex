// Cortex headless test harness: runs index.html in jsdom with a mock of claude.use('desktop')
// backed by the REAL file system and the REAL TeX installation (pdflatex, biber, pdftotext optional).
// Setup:  cd tests && npm init -y && npm i jsdom@24   then:  node test.js
const {JSDOM} = require('jsdom');
const APP = require('path').resolve(__dirname, '..').replace(/\\/g, '/');
const fs = require('fs'), fsp = require('fs/promises'), path = require('path'), cp = require('child_process');
const HOME = require('path').join(require('os').tmpdir(), 'cortex-fakehome').replace(/\\/g, '/');
fs.rmSync(HOME, {recursive:true, force:true}); fs.mkdirSync(HOME + '/Uni/Modul-Dosimetrie', {recursive:true});
const ex = p => p.startsWith('~') ? HOME + p.slice(1) : p;
const desktop = {
  install:{state:async () => 'installed'},
  permissions:{state:async () => 'granted', request:async () => ({}), manage:async () => {}},
  window:{setOptions:async () => ({}), print:async () => true},
  Menu:{setApplicationMenu:async () => {}, popup:async (t) => { global.lastMenu = t; }},
  app:{dock:{setIcon:async () => ({written:true})}},
  os:{platform:async () => 'linux', homedir:async () => HOME},
  shell:{showItemInFolder:async () => {}, openPath:async () => {}, trashItem:async p => fsp.rm(ex(p), {recursive:true, force:true})},
  fs:{
    readFile:async (p, enc) => enc ? fsp.readFile(ex(p), enc === 'base64' ? 'base64' : 'utf8') : new Uint8Array(await fsp.readFile(ex(p))),
    writeFile:async (p, d, enc) => fsp.writeFile(ex(p), d, enc === 'base64' ? 'base64' : undefined),
    readdir:async p => (await fsp.readdir(ex(p), {withFileTypes:true})).map(e => ({name:e.name, isFile:e.isFile(), isDirectory:e.isDirectory(), isSymbolicLink:e.isSymbolicLink()})),
    stat:async p => { const s = await fsp.stat(ex(p)); return {size:s.size, mtimeMs:s.mtimeMs, isFile:s.isFile(), isDirectory:s.isDirectory()}; },
    exists:async p => fs.existsSync(ex(p)), mkdir:async (p, o) => fsp.mkdir(ex(p), o), rm:async (p, o) => fsp.rm(ex(p), o), rename:async (a, b) => fsp.rename(ex(a), ex(b)),
  },
  childProcess:{spawn:(cmd, args, o) => {
    const p = cp.spawn(cmd, args, {cwd:o.cwd && ex(o.cwd), shell:true});
    const w = {stdout:{on:(e, f) => p.stdout.on('data', d => f(d.toString()))}, stderr:{on:(e, f) => p.stderr.on('data', d => f(d.toString()))},
      on:(e, f) => p.on(e, f), kill:async () => p.kill()};
    global.cmds.push(cmd.replace(/^PATH=.*?export PATH; /, '')); return w;
  }},
};
global.cmds = [];
const html = fs.readFileSync('' + APP + '/index.html', 'utf8').replace(/<script src=[^>]*><\/script>/g, '').replace('boot();\n}', 'boot(); window.__ev = s => eval(s);\n}');
const dom = new JSDOM(html, {runScripts:'dangerously', pretendToBeVisual:true, url:'https://example.test/', beforeParse(w){
  w.claude = {use:async n => n === 'desktop' ? desktop : null};
  w.fetch = async u => { const f = '' + APP + '/' + u; return {ok:fs.existsSync(f), text:async () => fs.readFileSync(f, 'utf8')}; };
  w.ResizeObserver = class { observe(){} };
  w.document.execCommand = () => false;
  w.HTMLCanvasElement.prototype.getContext = () => null;
  w.HTMLCanvasElement.prototype.toDataURL = () => 'data:image/png;base64,';
  w.Range.prototype.getClientRects = () => [{left:100, top:100, bottom:120, height:20}];
  w.Range.prototype.getBoundingClientRect = () => ({left:100, top:100, bottom:120, height:20});
  w.requestAnimationFrame = f => setTimeout(f, 0); w.Element.prototype.scrollIntoView = () => {};
  w.onerror = (m) => console.log('PAGE ERROR', m);
}});
const w = dom.window, $ = s => w.document.querySelector(s);
const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async (f, t = 30000) => { const t0 = Date.now(); while (!f()) { if (Date.now() - t0 > t) throw new Error('timeout'); await sleep(50); } };
(async () => {
  await until(() => $('#ov').classList.contains('open'));
  console.log('1. Projects dialog open on first start:', !!$('#pN'));
  $('#pN').click(); await sleep(50);
  console.log('2. Template options:', [...w.document.querySelectorAll('input[name=tp]')].map(r => r.value + (r.disabled ? '(disabled)' : '')).join(', '));
  $('#nN').value = 'Versuch 3'; $('#nLoc').value = '~/Uni/Modul-Dosimetrie'; $('#nLoc').dispatchEvent(new w.Event('input'));
  console.log('   path preview:', $('#nPath').textContent);
  $('#nT').value = 'Dosimetrie mit Ionisationskammern'; $('#nA').value = 'Faraz Ahmad';
  w.document.querySelector('input[name=ty][value=report]').checked = true;
  $('#nO').click();
  await until(() => /Compiled|error|No PDF/.test($('#stxt').textContent) && !/…/.test($('#stxt').textContent), 60000);
  console.log('3. Created at:', fs.existsSync(HOME + '/Uni/Modul-Dosimetrie/Versuch-3/main.tex'), '| status:', $('#stxt').textContent);
  console.log('   commands:\n    ' + cmds.join('\n    '));
  const P = HOME + '/Uni/Modul-Dosimetrie/Versuch-3';
  const txt = cp.execSync(`pdftotext ${P}/build/main.pdf - | grep -v '^\\s*$' | head -30`).toString();
  console.log('   PDF has title/cite/toc:', /Dosimetrie mit Ionisationskammern/.test(txt), /\[1\]/.test(txt), /Einleitung/.test(txt));
  // edit a chapter file through the app & recompile
  cmds = []; global.cmds = cmds;
  const ta = $('#ta');
  // open chapter
  const row = [...w.document.querySelectorAll('#tree .row')].find(r => r.dataset.rel === 'chapters/introduction.tex'); row.click(); await sleep(300);
  ta.value = ta.value.replace('Write here.', 'Neuer Absatz mit Verweis auf Gleichung~\\eqref{eq:dose} und \\cite{knuth1984}.'); ta.setSelectionRange(5, 5);
  ta.dispatchEvent(new w.Event('input'));
  await sleep(1500);
  await until(() => /Compiled|error|No PDF/.test($('#stxt').textContent) && !/…/.test($('#stxt').textContent), 60000);
  const t2 = cp.execSync(`pdftotext ${P}/build/main.pdf - | grep -i "Neuer Absatz"`).toString().trim();
  console.log('4. After edit:', $('#stxt').textContent, '|', t2);
  console.log('   passes:', cmds.map(c => c.split(' ')[0]).join(' → '));
  // edit preamble (title) -> fmt rebuild
  cmds.length = 0;
  w.document.querySelector('[data-rel="preamble.tex"]').click(); await sleep(300);
  ta.value = ta.value.replace('Dosimetrie mit Ionisationskammern', 'Neuer Titel XY'); ta.dispatchEvent(new w.Event('input'));
  await sleep(1500); await until(() => /Compiled|error|No PDF/.test($('#stxt').textContent) && !/…/.test($('#stxt').textContent), 60000);
  console.log('5. After preamble edit:', $('#stxt').textContent, '| title in PDF:', /Neuer Titel XY/.test(cp.execSync(`pdftotext ${P}/build/main.pdf -`).toString()), '| fmt rebuilt:', cmds.some(c => /-ini/.test(c)));
  // break preamble -> fmt error must not be used
  cmds.length = 0;
  ta.value = ta.value.replace('\\usepackage{siunitx}', '\\usepackage{siunitx}\n\\undefinedmacroxyz'); ta.dispatchEvent(new w.Event('input'));
  await sleep(1500); await until(() => !/…/.test($('#stxt').textContent) && !w.__ev('st.compiling'), 60000);
  console.log('6. Broken preamble:', $('#stxt').textContent, '| fallback plain pass:', cmds.some(c => /^pdflatex  -inter/.test(c) || (/^pdflatex /.test(c) && !/-fmt/.test(c) && !/-ini/.test(c))), '| issues:', w.__ev('st.issues.filter(i=>i.type==="error").map(i=>i.msg+" @"+i.file+":"+i.line).join("; ")'));
  ta.value = ta.value.replace('\n\\undefinedmacroxyz', ''); ta.dispatchEvent(new w.Event('input'));
  await sleep(1500); await until(() => !/…/.test($('#stxt').textContent) && !w.__ev('st.compiling'), 60000);
  console.log('   fixed again:', $('#stxt').textContent);
  // dictionary & autocorrect
  await until(() => w.__ev('DICT.ready'), 20000);
  console.log('7. Dict lang:', w.__ev('DICT.lang'), '| chip:', $('#langBtn').textContent);
  const tests = ['Strahlungg', 'teh', 'fuer', 'Bestrahlungsplanung', 'strahlung', 'Ionisationskammer', 'Dosimetrie', 'Messwerte', 'gemessen', 'Ergebniss', 'Wahrscheinlichkiet', 'und', 'Kalibrierung'];
  console.log('   corrections:', tests.map(t => t + '→' + (w.__ev(`correction(${JSON.stringify(t)})`) || '·')).join(', '));
  console.log('   known(Bestrahlungsplanungssystem):', w.__ev('known("Bestrahlungsplanungssystem")'), '| known(Qwertzuiop):', w.__ev('known("Qwertzuiop")'));
  console.log('   word suggestions "Strah":', w.__ev('wordItems("Strah").map(x=>x.label).join(", ")'));
  console.log('   word suggestions "gemes":', w.__ev('wordItems("gemes").map(x=>x.label).join(", ")'));
  // autocomplete contexts
  const ctxTest = (text) => { ta.value = text; ta.setSelectionRange(text.length, text.length); return w.__ev('(()=>{const c=acContext(); return c? c.kind+":"+c.p+" → "+acItems(c).slice(0,5).map(i=>i.label).join(", ") : "none"})()'); };
  console.log('8. \\fr      :', ctxTest('\\fr'));
  console.log('   \\begin{fi:', ctxTest('\\begin{fi'));
  console.log('   \\cite{    :', ctxTest('\\cite{'));
  console.log('   \\ref{     :', ctxTest('\\eqref{'));
  console.log('   \\input{   :', ctxTest('\\input{cha'));
  console.log('   $x + Str   :', ctxTest('$x + Str'));
  console.log('   % comment  :', ctxTest('% Mess'));
  // accept env
  ta.value = '\\begin{fig'; ta.setSelectionRange(10, 10); w.__ev('acUpdate()'); w.__ev('acAccept(0)');
  console.log('   accept figure env →\n' + ta.value.split('\n').map(l => '      | ' + l).join('\n'));
  // user dictionary
  await w.__ev('addUserWord("Qwertzuiop")'); console.log('9. user dict add:', w.__ev('known("Qwertzuiop")'), fs.readFileSync(HOME + '/Cortex/dictionary.txt', 'utf8'));
  // open existing (old) project elsewhere
  fs.mkdirSync(HOME + '/Uni/Alt/Bericht/kapitel', {recursive:true});
  fs.writeFileSync(HOME + '/Uni/Alt/Bericht/bericht.tex', '\\documentclass{article}\n\\usepackage[ngerman]{babel}\n\\begin{document}\nAlter Bericht.\n\\input{kapitel/a}\n\\end{document}\n');
  fs.writeFileSync(HOME + '/Uni/Alt/Bericht/kapitel/a.tex', 'Kapitel A.\n');
  cmds.length = 0;
  await w.__ev(`openProject(${JSON.stringify(HOME + '/Uni/Alt/Bericht')})`);
  await sleep(500); await until(() => !w.__ev('st.compiling') && !/…/.test($('#stxt').textContent), 60000);
  console.log('10. Old project:', w.__ev('st.main'), '|', $('#stxt').textContent, '| pdf:', fs.existsSync(HOME + '/Uni/Alt/Bericht/build/bericht.pdf'), '| no .galley.json written:', !fs.existsSync(HOME + '/Uni/Alt/Bericht/.galley.json'));
  console.log('    recent:', w.__ev('S.recent.map(r=>r.path.replace(HOME,"~")).join(" | ")'));
  console.log('    settings file:', fs.existsSync(HOME + '/Cortex/settings.json'), '| Galley folder:', fs.readdirSync(HOME + '/Cortex').join(', '));
  process.exit(0);
})().catch(e => { console.log('TEST FAIL', e); process.exit(1); });
