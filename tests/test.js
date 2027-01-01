// Cortex headless test harness: runs index.html in jsdom with a mock of claude.use('desktop')
// backed by the REAL file system and the REAL TeX installation (pdflatex, biber, pdftotext optional).
// Setup:  cd tests && npm init -y && npm i jsdom@24   then:  node test.js
const {JSDOM} = require('jsdom');
const APP = require('path').resolve(__dirname, '..').replace(/\\/g, '/');
const fs = require('fs'), fsp = require('fs/promises'), path = require('path'), cp = require('child_process');
const HOME = require('path').join(require('os').tmpdir(), 'cortex-fakehome').replace(/\\/g, '/');
fs.rmSync(HOME, {recursive:true, force:true}); fs.mkdirSync(HOME + '/Uni/Modul-Dosimetrie', {recursive:true}); fs.cpSync(APP + '/../Vorlagen', HOME + '/Cortex/Vorlagen', {recursive:true, filter:s => !/_entwurf|original/.test(s)});
const ex = p => p.startsWith('~') ? HOME + p.slice(1) : p;
const desktop = {
  install:{state:async () => 'installed'},
  permissions:{state:async () => 'granted', request:async () => ({}), manage:async () => {}},
  window:{setOptions:async () => ({}), print:async () => true},
  Menu:{setApplicationMenu:async () => {}, popup:async (t) => { global.lastMenu = t; }},
  app:{dock:{setIcon:async () => ({written:true})}},
  os:{platform:async () => process.platform, homedir:async () => HOME},
  shell:{showItemInFolder:async () => {}, openPath:async () => {}, trashItem:async p => fsp.rm(ex(p), {recursive:true, force:true})},
  fs:{
    readFile:async (p, enc) => enc ? fsp.readFile(ex(p), enc === 'base64' ? 'base64' : 'utf8') : new Uint8Array(await fsp.readFile(ex(p))),
    writeFile:async (p, d, enc) => fsp.writeFile(ex(p), d, enc === 'base64' ? 'base64' : undefined),
    readdir:async p => (await fsp.readdir(ex(p), {withFileTypes:true})).map(e => ({name:e.name, isFile:e.isFile(), isDirectory:e.isDirectory(), isSymbolicLink:e.isSymbolicLink()})),
    stat:async p => { const s = await fsp.stat(ex(p)); return {size:s.size, mtimeMs:s.mtimeMs, isFile:s.isFile(), isDirectory:s.isDirectory()}; },
    exists:async p => fs.existsSync(ex(p)), copyFile:async (a, b) => fsp.copyFile(ex(a), ex(b)), mkdir:async (p, o) => fsp.mkdir(ex(p), o), rm:async (p, o) => fsp.rm(ex(p), o), rename:async (a, b) => fsp.rename(ex(a), ex(b)),
  },
  childProcess:{spawn:(cmd, args, o) => {
    // TeX Live 2023 (Ubuntu) puts the -recorder file of a run with -fmt=./build/… under build/./build/: give it that folder
    if (o.cwd && /-fmt=\.\/build\/.*-output-directory=build/.test(cmd)) fs.mkdirSync(path.join(ex(o.cwd), 'build', 'build'), {recursive:true});
    const p = cp.spawn(cmd, args, {cwd:o.cwd && ex(o.cwd), shell:true});
    const w = {stdout:{on:(e, f) => p.stdout.on('data', d => f(d.toString()))}, stderr:{on:(e, f) => p.stderr.on('data', d => f(d.toString()))},
      on:(e, f) => p.on(e, f), kill:async () => p.kill()};
    global.cmds.push(cmd.replace(/^PATH=.*?export PATH; /, '').replace(/^set "CORTEXDIRS=.*?& (?=pdflatex)/, '[fast] ').replace(/^CORTEXDIRS=.*?' (?=pdflatex)/, '[fast] ')); return w;
  }},
};
global.cmds = [];
const html = fs.readFileSync('' + APP + '/index.html', 'utf8').replace('<script src="uitheme.js"></script>', () => '<script>' + fs.readFileSync(APP + '/uitheme.js', 'utf8') + '</script>').replace('<script src="review.js"></script>', () => '<script>' + fs.readFileSync(APP + '/review.js', 'utf8') + '</script>').replace(/<script src="(cards|dictload)\.js"><\/script>/g, (m, f) => '<script>' + fs.readFileSync(APP + '/' + f + '.js', 'utf8') + '</script>').replace(/<script src=[^>]*><\/script>/g, '').replace('boot();\n}', 'boot(); window.__ev = s => eval(s);\n}');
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
const pdfText = f => cp.execSync(`pdftotext -enc UTF-8 "${f}" -`).toString();
const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async (f, t = 30000) => { const t0 = Date.now(); while (!f()) { if (Date.now() - t0 > t) throw new Error('timeout'); await sleep(50); } };
(async () => {
  await until(() => $('#ov').classList.contains('open'));
  console.log('1. Projects dialog open on first start:', !!$('#pN'));
  $('#pN').click(); await until(() => !!$('#nO'));
  console.log('2. Template options:', [...w.document.querySelectorAll('input[name=tp]')].map(r => r.value + (r.checked ? '*' : '')).join(', '));
  w.document.querySelector('input[name=tp][value=Faraz]').checked = true; w.document.querySelector('input[name=tp][value=Faraz]').dispatchEvent(new w.Event('change'));
  console.log('   prefilled:', ['HEADER_LARGE', 'AUTHOR', 'SUPERVISOR_LABEL', 'DATE_LABEL', 'PLACE'].map(k => k + '=' + $('#v_' + k).value).join(' | '));
  $('#nN').value = 'Versuch 3'; $('#nLoc').value = '~/Uni/Modul-Dosimetrie'; $('#nLoc').dispatchEvent(new w.Event('input'));
  console.log('   path preview:', $('#nPath').textContent);
  $('#v_TITLE').value = 'Dosimetrie mit Ionisationskammern & Co'; $('#v_SUPERVISOR').value = 'Prof. Dr. X'; $('#v_SUPERVISOR').dispatchEvent(new w.Event('input')); $('#v_AUTHOR_NOTE').value = '';
  $('#nO').click();
  await until(() => /Compiled|error|No PDF/.test($('#stxt').textContent) && !/…/.test($('#stxt').textContent), 120000);
  const P = HOME + '/Uni/Modul-Dosimetrie/Versuch-3';
  console.log('3. Created:', fs.existsSync(P + '/main.tex'), '| files:', fs.readdirSync(P).join(' '), '| status:', $('#stxt').textContent);
  console.log('   commands:\n    ' + cmds.join('\n    '));
  const txt = pdfText(P + '/build/main.pdf');
  console.log('   PDF has title/header/supervisor/declaration:', /Ionisationskammern & Co/.test(txt), /Technische Hochschule Mittelhessen/.test(txt), /Prof\. Dr\. X/.test(txt), /Eigenständigkeitserklärung/.test(txt), '| empty AUTHOR_NOTE line removed:', !/AUTHOR_NOTE/.test(fs.readFileSync(P + '/titlepage.tex', 'utf8')));
  console.log('   remembered:', JSON.stringify(w.__ev('S.tplValues.Faraz')).slice(0, 120), '| title remembered:', 'TITLE' in w.__ev('S.tplValues.Faraz'));
  // same values through the Python reference renderer → identical files?
  const ref = HOME + '/ref';
  fs.writeFileSync(HOME + '/vals.json', JSON.stringify({...w.__ev('S.tplValues.Faraz'), TITLE:'Dosimetrie mit Ionisationskammern & Co', SUBTITLE:'', DATE:''}));
  cp.execSync(`python "${APP}/../Vorlagen/render_template.py" Faraz "${ref}" "${HOME}/vals.json"`);
  const diffs = ['main.tex', 'preamble.tex', 'titlepage.tex', 'declaration.tex', 'appendix.tex', 'chapters/01_einleitung.tex'].filter(f => fs.readFileSync(P + '/' + f, 'utf8').replace(/\r/g, '') !== fs.readFileSync(ref + '/' + f, 'utf8').replace(/\r/g, ''));
  console.log('   JS = Python renderer:', diffs.length ? 'DIFFERENT: ' + diffs.join(', ') : 'identical');
  fs.appendFileSync(P + '/references.bib', '\n@book{knuth1984, author={Knuth, Donald E.}, title={The {\\TeX}book}, publisher={Addison-Wesley}, year={1984}}\n');
  // edit a chapter file through the app & recompile
  cmds = []; global.cmds = cmds;
  const ta = $('#ta');
  await w.__ev('refreshTree()'); w.__ev('st.exp.add("chapters"); renderTree()');
  const row = [...w.document.querySelectorAll('#tree .row')].find(r => r.dataset.rel === 'chapters/01_einleitung.tex'); row.click(); await sleep(300);
  // auto-compile waits up to 2 s after the last keystroke in slow documents: wait until it has really begun
  const started = async () => { await sleep(300); await until(() => w.__ev('st.compiling'), 15000); };
  ta.value = ta.value + '\nNeuer Absatz mit Verweis auf Kapitel~\\ref{sec:einleitung} und \\cite{knuth1984}.\n'; ta.setSelectionRange(5, 5);
  ta.dispatchEvent(new w.Event('input'));
  await started();
  await until(() => /Compiled|error|No PDF/.test($('#stxt').textContent) && !/…/.test($('#stxt').textContent) && !w.__ev('st.compiling'), 90000);
  const t2 = (pdfText(P + '/build/main.pdf').match(/Neuer Absatz.*/) || ['(missing)'])[0];
  console.log('4. After edit:', $('#stxt').textContent, '|', t2);
  console.log('   passes:', cmds.map(c => c.split(' ')[0]).join(' → '));
  // edit preamble -> fmt rebuild
  cmds.length = 0;
  w.document.querySelector('[data-rel="preamble.tex"]').click(); await sleep(300);
  ta.value = ta.value.replace('{Listingverzeichnis}', '{Neuer Titel XY}'); ta.dispatchEvent(new w.Event('input'));
  await started(); await until(() => /Compiled|error|No PDF/.test($('#stxt').textContent) && !/…/.test($('#stxt').textContent) && !w.__ev('st.compiling'), 90000);
  console.log('5. After preamble edit:', $('#stxt').textContent, '| new heading in PDF:', /Neuer Titel XY/.test(pdfText(P + '/build/main.pdf')), '| fmt rebuilt:', cmds.some(c => /-ini/.test(c)));
  // break preamble -> fmt error must not be used
  cmds.length = 0;
  ta.value = ta.value.replace('\\usepackage{listings}', '\\usepackage{listings}\n\\undefinedmacroxyz'); ta.dispatchEvent(new w.Event('input'));
  await started(); await until(() => !/…/.test($('#stxt').textContent) && !w.__ev('st.compiling'), 90000);
  console.log('6. Broken preamble:', $('#stxt').textContent, '| fallback plain pass:', cmds.some(c => /^(\[fast\] )?pdflatex /.test(c) && !/-fmt/.test(c) && !/-ini/.test(c)), '| issues:', w.__ev('st.issues.filter(i=>i.type==="error").map(i=>i.msg+" @"+i.file+":"+i.line).join("; ")'));
  ta.value = ta.value.replace('\n\\undefinedmacroxyz', ''); ta.dispatchEvent(new w.Event('input'));
  await started(); await until(() => !/…/.test($('#stxt').textContent) && !w.__ev('st.compiling'), 90000);
  console.log('   fixed again:', $('#stxt').textContent);
  // dictionary & autocorrect
  await until(() => w.__ev('DICT.ready'), 20000);
  console.log('7. Dict lang:', w.__ev('DICT.lang'), '| chip:', $('#langBtn').textContent);
  const tests = ['Strahlungg', 'teh', 'fuer', 'Bestrahlungsplanung', 'strahlung', 'Ionisationskammer', 'Dosimetrie', 'Messwerte', 'gemessen', 'Ergebniss', 'Wahrscheinlichkiet', 'und', 'Kalibrierung'];
  console.log('   corrections:', tests.map(t => t + '→' + (w.__ev(`correction(${JSON.stringify(t)})`) || '·')).join(', '));
  console.log('   known(Bestrahlungsplanungssystem):', w.__ev('known("Bestrahlungsplanungssystem")'), '| known(Qwertzuiop):', w.__ev('known("Qwertzuiop")'));
  console.log('   word suggestions "Strah":', w.__ev('wordItems("Strah").map(x=>x.label).join(", ")'));
  console.log('   word suggestions "gemes":', w.__ev('wordItems("gemes").map(x=>x.label).join(", ")'));
  await w.__ev(`(async()=>{ await D.fs.writeFile(join(st.dir,'scratch.tex'),'','utf8'); await refreshTree(); await openFile('scratch.tex'); })()`); await sleep(200);
  // autocomplete contexts (in a scratch file that is not part of the document)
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

  // 11. Regression 6.1: a half-typed "\section" at the end of a file poisons build/main.toc
  const V = HOME + '/Uni/Modul-Dosimetrie/Versuch-3';
  await w.__ev(`openProject(${JSON.stringify(V)})`); await sleep(300);
  await until(() => !w.__ev('st.compiling') && !/…/.test($('#stxt').textContent), 90000);
  const intro = V + '/chapters/01_einleitung.tex', good = fs.readFileSync(intro, 'utf8');
  fs.writeFileSync(intro, String.raw`\chapter{Einleitung}` + '\n' + String.raw`Text \section`);
  cmds.length = 0; await w.__ev('compile()'); await until(() => !w.__ev('st.compiling'), 90000);
  const toc = fs.existsSync(V + '/build/main.toc') ? fs.readFileSync(V + '/build/main.toc', 'utf8') : '';
  console.log('11. Poisoned toc written:', /filehook/.test(toc), '| status:', $('#stxt').textContent);
  fs.writeFileSync(intro, good); w.__ev('st.bufs["chapters/01_einleitung.tex"] && (st.bufs["chapters/01_einleitung.tex"].text = st.bufs["chapters/01_einleitung.tex"].saved = ' + JSON.stringify(good) + ')');
  cmds.length = 0; await w.__ev('compile()'); await until(() => !w.__ev('st.compiling'), 90000);
  console.log('    after fix:', $('#stxt').textContent, '| pdf:', fs.existsSync(V + '/build/main.pdf'), '| healed:', /removing the intermediate/.test(w.__ev('st.lastLog')), '| biber after fatal:', /biber/.test(cmds.join('|')) ? 'only after heal' : 'no');
  console.log('    passes:', cmds.map(c => c.split(' ')[0] + (/-recorder/.test(c) ? '(db)' : '')).join(' → '));
  console.log('    cortex notes:', (w.__ev('st.lastLog').match(/\[cortex\][^\n]*/g) || []).join(' / '), '| issues:', w.__ev('st.issues.filter(i=>i.type==="error").slice(0,3).map(i=>i.msg+" @"+i.file+":"+i.line).join("; ")'));
  // 12. fast file lookup used on a plain recompile
  cmds.length = 0; await w.__ev('compile()'); await until(() => !w.__ev('st.compiling'), 90000);
  console.log('12. Plain recompile:', $('#stxt').textContent, '|', cmds.join(' || ').slice(0, 160));
  // 13. unfinished line detection
  const ul = t => { ta.value = t; ta.focus(); ta.setSelectionRange(t.length, t.length); return w.__ev('lineUnfinished()'); };
  await w.__ev('openFile("chapters/01_einleitung.tex")'); await sleep(200);
  console.log('13. unfinished:', [String.raw`Text \section`, String.raw`Text \textbf{abc`, 'Text $x+', 'Fertiger Satz.', String.raw`\item`, String.raw`a \\`].map(t => JSON.stringify(t) + '=' + ul(t)).join(' '));
  ta.value = good; ta.dispatchEvent(new w.Event('input')); await sleep(400);
  // 14b. open tabs come back per project (#31): order, active file, caret; missing files are skipped
  const must = (ok, what) => { console.log('   ', ok ? 'ok  ' : 'FAIL', what); if (!ok) { console.log('TEST FAIL', what); process.exit(1); } };
  console.log('13b. Tabs per project:');
  fs.writeFileSync(V + '/gone.tex', 'x\n');
  await w.__ev('closeTabs(null)');
  for (const f of ['references.bib', 'chapters/01_einleitung.tex', 'gone.tex', 'main.tex', 'preamble.tex']) await w.__ev(`openFile("${f}")`);
  await w.__ev('openFile("chapters/01_einleitung.tex")'); ta.setSelectionRange(7, 12);
  await w.__ev(`openProject(${JSON.stringify(HOME + '/Uni/Alt/Bericht')})`);
  must(w.__ev('st.open.join()') === 'bericht.tex', 'another project only opens its own main file');
  fs.rmSync(V + '/gone.tex');
  await w.__ev(`openProject(${JSON.stringify(V)})`); await sleep(50);
  must(w.__ev('st.open.join()') === 'references.bib,chapters/01_einleitung.tex,main.tex,preamble.tex', 'same tabs in the same order, missing file skipped');
  must(w.__ev('st.cur') === 'chapters/01_einleitung.tex' && ta.value === good, 'last active tab is open again');
  must(ta.selectionStart === 7 && ta.selectionEnd === 12, 'caret / selection restored');
  await w.__ev('closeTabs(null)'); for (let i = 0; i < 50 && w.__ev('S.edTabs[st.dir]'); i++) await sleep(100);   // noted 150 ms after the last change, later while a compile runs
  must(!w.__ev('S.edTabs[st.dir]'), 'no tabs left → nothing remembered');
  await w.__ev(`openProject(${JSON.stringify(V)})`); await sleep(50);
  must(w.__ev('st.open.join()') === 'main.tex', 'falls back to the main file');
  // 14. close project
  // 14c. Overleaf review (#32–#37): editor markers, panel, filters, actions with rollback
  console.log('13c. Overleaf review');
  {
    const ok = (n, c) => must(c, n);
    const R = HOME + '/Uni/Review'; fs.mkdirSync(R, {recursive:true});
    const base = '\\documentclass{article}\n\\begin{document}\nOne two three four.\nAnother line.\n\\end{document}\n', ME = 'aa0000000000000000000001', AN = 'aa0000000000000000000002', T1 = 'cc0000000000000000000001', C1 = 'ee0000000000000000000001';
    fs.writeFileSync(R + '/main.tex', '% local line\n' + base);
    const msg = (id, u, content) => ({id, userId:u, author:u === ME ? 'Me' : 'Anna <b>', ts:1.7e12, content}), calls = [];
    const data = () => ({state:'ok', projectId:'5f0000000000000000000001', userId:ME, permission:'owner', users:{[ME]:'Me', [AN]:'Anna <b>'}, fetchedAt:Date.now(), threads:{[T1]:{resolved:false, messages:[msg('ff0000000000000000000001', AN, '<img src=x> why?')]}},
      files:{'main.tex':{docId:'dd0000000000000000000001', text:base, comments:[{threadId:T1, p:base.indexOf('two'), text:'two'}], changes:[{id:C1, kind:'ins', p:base.indexOf('four'), text:'four', userId:AN, author:'Anna <b>', ts:1.7e12}, {id:C1.replace(/1$/, '2'), kind:'del', p:base.indexOf('line.'), text:'old ', userId:ME, author:'Me', ts:1.7e12}]}}});
    let answer = {state:'failed', detail:'no'};
    desktop.overleaf = {status:async () => ({linked:true, projectId:'5f0000000000000000000001', localChanges:0, unpushedCommits:0}), tokenState:async () => ({saved:false}), review:async () => data(), thread:async (d, o) => { calls.push(['thread', o.action]); return answer; }, accept:async (d, doc, ids) => { calls.push(['accept', ids.length]); return {state:'ok'}; }};
    await w.__ev(`openProject(${JSON.stringify(R)})`); await w.__ev('rvRefresh()'); await until(() => !w.__ev('st.compiling'), 60000);
    const ta = $('#ta'), at = () => w.__ev('JSON.stringify(RV.items.map(i => i.a == null ? null : [i.a, i.b]))'), txt = i => { const [a, b] = JSON.parse(at())[i]; return ta.value.slice(a, b); };
    ok('placed in a text that differs from Overleaf', txt(0) === 'two' && txt(1) === 'four' && JSON.parse(at())[2][0] === ta.value.indexOf('line.'));
    ok('button with the number of open comments', $('#rvwBtn').style.display === '' && $('#rvwBtn .cnt').textContent === '1');
    w.__ev('rvToggle(true)'); ok('panel opens beside the editor', !$('#rv').classList.contains('gone') && w.document.querySelectorAll('#rvList .rvc').length === 3);
    ok('texts of others are shown as text, never as HTML', !$('#rvList img') && $('#rvList').textContent.includes('<img src=x> why?'));
    ta.setSelectionRange(0, 0); ta.value = 'XY' + ta.value; ta.setSelectionRange(2, 2); ta.dispatchEvent(new w.Event('input')); await sleep(80); ok('markers follow the typing', txt(0) === 'two' && txt(1) === 'four');
    $('#rvS').value = 'resolved'; $('#rvS').dispatchEvent(new w.Event('change')); ok('filter: resolved', !$('#rvList .rvc')); $('#rvS').value = 'open'; $('#rvS').dispatchEvent(new w.Event('change'));
    const p = w.__ev(`rvResolve(rvFind('c:${T1}'), true)`); ok('resolve shows at once', w.__ev(`RV.data.threads['${T1}'].resolved`) === true); await p; ok('refused → taken back', w.__ev(`RV.data.threads['${T1}'].resolved`) === false && /Not resolved/.test(($('.cards')?.textContent || '')));
    await w.__ev(`rvAccept([rvFind('t:${C1}')])`); ok('accept sends the change id', calls.some(c => c[0] === 'accept' && c[1] === 1));
    desktop.overleaf.review = async () => ({state:'notsignedin'}); await until(() => !w.__ev('RV.busy')); await w.__ev('rvRefresh(true)'); ok('not signed in: saved copy stays, actions off', w.document.querySelectorAll('#rvList .rvc').length > 0 && [...w.document.querySelectorAll('#rvList [data-a=resolve]')].every(b => b.disabled) && /Not signed in/.test($('#rvInfo').textContent));
    ok('saved copy on disk', JSON.parse(fs.readFileSync(R + '/.cortex-review.json', 'utf8')).v === 1);
    await w.__ev('flushSave()'); delete desktop.overleaf; await w.__ev('olRefresh()'); ok('project without Overleaf: no button, no panel', $('#rvwBtn').style.display === 'none' && $('#rv').classList.contains('gone'));
  }
  // 13d. Review mode (Edit / Review switch): own edits tracked at once, sent as tracked changes, sync waits for them
  console.log('13d. Review mode');
  {
    const ok = (n, c) => must(c, n);
    const R = HOME + '/Uni/ReviewMode'; fs.mkdirSync(R, {recursive:true});
    const text0 = '\\documentclass{article}\n\\begin{document}\nDie Messung war gut.\nZweite Zeile.\n\\end{document}\n', ME = 'aa0000000000000000000001', D1 = 'dd0000000000000000000001';
    fs.writeFileSync(R + '/main.tex', text0);
    const calls = [], tracked = [];
    let trackAnswer = null, onOverleaf = text0;
    const data = () => ({state:'ok', projectId:'5f0000000000000000000001', userId:ME, permission:'owner', users:{[ME]:'Test User'}, fetchedAt:Date.now(), threads:{}, files:{}});
    desktop.overleaf = {status:async () => ({linked:true, projectId:'5f0000000000000000000001', localChanges:0, unpushedCommits:0}), tokenState:async () => ({saved:true}), webState:async () => ({signedIn:true}),
      review:async () => data(), sync:async () => { calls.push('sync'); return {state:'ok', changed:[], pushed:0, committed:0}; },
      track:async (d, o) => { tracked.push(o); if (trackAnswer) return trackAnswer; const id = 'ab'.repeat(9) + '000001'; onOverleaf = o.text; const k = o.text.indexOf('erste '); return {state:'ok', sent:1, conflicts:0, userId:ME, users:{[ME]:'Test User'}, file:{docId:D1, text:o.text, comments:[], changes:k < 0 ? [] : [{id, kind:'ins', p:k, text:'erste ', userId:ME, author:'Test User', ts:Date.now()}]}}; },
      reject:async (d, doc, ids) => { calls.push(['reject', ids]); return {state:'ok', n:ids.length, text:''}; }};
    await w.__ev(`openProject(${JSON.stringify(R)})`); await until(() => !w.__ev('st.compiling'), 60000); await w.__ev('olRefresh()'); await sleep(50);
    const ta = $('#ta'), type = (from, to) => { const p = ta.value.indexOf(from); ta.value = ta.value.slice(0, p) + to + ta.value.slice(p + from.length); ta.setSelectionRange(p + to.length, p + to.length); ta.dispatchEvent(new w.Event('input')); };
    const mode = () => [...w.document.querySelectorAll('#olMode button')].find(b => b.classList.contains('on'))?.dataset.m, items = () => JSON.parse(w.__ev('JSON.stringify(rvItems("main.tex").filter(i => i.local).map(i => [i.kind, i.text]))'));
    ok('Edit / Review switch visible, Edit is on', $('#olMode').style.display === '' && mode() === 'edit');
    ok('old option is gone (info card, settings)', !w.document.querySelector('#olRvT') && !/sOlRv|Upload as tracked changes/.test(w.document.documentElement.innerHTML));
    ok('panel has a visible "Add comment" button', !!$('#rvAdd') && /Add comment/.test($('#rvAdd').textContent));
    type('Zweite', 'Andere'); await sleep(50); ok('Edit mode: nothing is tracked', !items().length && !w.__ev('Object.keys(RVL.files).length'));
    await w.__ev('flushSave()'); fs.writeFileSync(R + '/main.tex', text0); await w.__ev('olReload(true)'); onOverleaf = text0;
    await w.__ev('rvlSetMode("review")'); ok('switch to Review', mode() === 'review' && w.__ev('S.olMode[st.dir]') === 'review');
    trackAnswer = {state:'failed', code:'unreachable', detail:'offline'};
    type('Die Messung', 'Die erste Messung'); await sleep(50);
    ok('own insertion shown at once (before any sending)', JSON.stringify(items()) === '[["ins","erste "]]' && tracked.length === 0);
    type('Zweite ', ''); await sleep(50);
    ok('own deletion shown at once', JSON.stringify(items()) === '[["ins","erste "],["del","Zweite "]]');
    w.__ev('rvToggle(true)'); await sleep(250);
    ok('panel shows them like Overleaf changes (author, inserted / deleted, accept / reject)', w.document.querySelectorAll('#rvList .rvc.loc').length === 2 && /Test User|You/.test($('#rvList').textContent) && /Inserted/.test($('#rvList').textContent) && /Deleted/.test($('#rvList').textContent) && $('#rvList .rvc.loc [data-a=reject]'));
    ok('kept on disk for later (never uploaded)', JSON.parse(fs.readFileSync(R + '/.cortex-review-local.json', 'utf8')).files['main.tex'].base === text0);
    ok('offline: not sent, waiting', !(await w.__ev('rvlFlush()')) && tracked.length === 1 && $('#olMode .pend').textContent === '1' && $('#olMode .pend').classList.contains('w'));
    await until(() => !w.__ev('OLS.busy')); calls.length = 0;
    const rs = await w.__ev('olSync(false, true)'); ok('Git sync refused while suggestions wait (would upload them untracked): ' + rs, rs === 'review' && !calls.includes('sync'));
    trackAnswer = null;
    ok('online: sent as one tracked edit against the text before', await w.__ev('rvlFlush()') && tracked[1].base === text0 && tracked[1].text === ta.value && !w.__ev('Object.keys(RVL.files).length'));
    await sleep(100); const shown = w.__ev('JSON.stringify(rvItems("main.tex").map(i => [i.kind, i.text, !!i.local]))');
    ok('local file removed, Overleaf\'s change (with id) shown instead: ' + shown, !fs.existsSync(R + '/.cortex-review-local.json') && JSON.parse(shown).some(x => x[0] === 'ins' && x[1] === 'erste ' && !x[2]));
    ok('then the Git sync runs', await w.__ev('olSync(false, true)') === 'ok' && calls.includes('sync'));
    // undo / reject / accept of own edits that are not sent yet
    trackAnswer = {state:'failed', code:'unreachable', detail:'offline'};
    type('war gut', 'war sehr gut'); await sleep(50);
    await w.__ev(`rvReject(rvItems('main.tex').filter(i => i.local))`); await sleep(50);
    ok('reject own unsent edit: the text goes back, nothing left', !ta.value.includes('sehr') && !items().length);
    type('war gut', 'war richtig gut'); await sleep(50);
    await w.__ev(`rvAccept(rvItems('main.tex').filter(i => i.local))`); await sleep(50);
    ok('accept own unsent edit: text stays, becomes a normal edit', ta.value.includes('richtig gut') && !items().length && !w.__ev('Object.keys(RVL.files).length'));
    // leaving Review mode with waiting edits asks first; "make them normal edits" folds them
    type('Andere', 'Noch eine'); await sleep(50);
    const sw = w.__ev('rvlSetMode("edit")'); await until(() => !!w.document.querySelector('#cO'), 5000); ok('leaving Review with unsent edits asks', /not on Overleaf yet/.test(w.document.querySelector('.dlg h2')?.textContent || ''));
    w.document.querySelector('#cO').click(); await sw;
    ok('…and they become normal edits in Edit mode', mode() === 'edit' && !w.__ev('Object.keys(RVL.files).length') && !items().length);
    ok('Add comment without selection explains what to do', (w.__ev('ta.setSelectionRange(3, 3)'), $('#rvAdd').click(), /Select the text/.test(($('.cards')?.textContent || ''))));
    ta.setSelectionRange(ta.value.indexOf('Messung'), ta.value.indexOf('Messung') + 7); $('#rvAdd').click(); await sleep(50);
    ok('Add comment with a selection opens the comment box', !!w.document.querySelector('#rvList [data-k=new]'));
    w.__ev('RV.compose = null; rvDraw()');
    await w.__ev('flushSave()');
  }
  await w.__ev('closeProject()'); await sleep(100);
  console.log('14. Close project:', $('#projName').textContent, '| last:', JSON.stringify(w.__ev('S.last')), '| dialog:', !!$('#pN'), '| tabs:', w.__ev('st.open.length'));
  process.exit(0);
})().catch(e => { console.log('TEST FAIL', e); process.exit(1); });
