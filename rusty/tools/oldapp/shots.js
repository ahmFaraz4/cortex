// rustyCortex – reference screenshots, native menu templates and computed styles of the old app (Cortex 2.0.3).
//   OLDAPP=<checkout> OLDHOME=<isolated home> SAMPLE=<rusty/testdata/sample> OUT=<folder> node shots.js [group …]
// Groups: see G below; without arguments all run. Results: OUT/*.png, OUT/menus.json, OUT/styles.json, OUT/tokens.json,
// OUT/INDEX.md. See harness.js for how the app runs without Electron.
'use strict';
const fs = require('fs'), path = require('path'), cp = require('child_process');
const H = require('./harness.js'), {sleep, HOME, APP} = H;
const OUT = path.resolve(process.env.OUT || 'ref'), SAMPLE = path.resolve(process.env.SAMPLE || path.join(__dirname, '../../testdata/sample'));
fs.mkdirSync(OUT, {recursive:true});
const PROJ = path.join(HOME, 'Projects'), PEND = PROJ + '/Pendulum', OPT = PROJ + '/Optics', OLP = PROJ + '/Overleaf-Report';
const jload = f => { try { return JSON.parse(fs.readFileSync(path.join(OUT, f), 'utf8')); } catch(e) { return {}; } };
const INDEX = jload('.index.json'), MENUS = jload('menus.json'), STYLES = jload('styles.json'), FAIL = [];
const rect = (x, y, width, height) => ({x, y, width, height});

async function shot(name, what, o = {}){
  await sleep(o.wait ?? 350);
  await (o.page || H.page).screenshot({path:path.join(OUT, name + '.png'), caret:'initial', ...(o.clip ? {clip:o.clip} : {})});
  INDEX[name + '.png'] = what; console.log('  shot', name);
}
async function part(name, f){ try { await f(); } catch(e) { FAIL.push(name + ': ' + String(e.message || e).split('\n')[0]); console.log('  FAIL', name, String(e.stack || e).slice(0, 500)); } }
async function menu(name, f){ await part('menu ' + name, async () => { const t = await f(); if (!t) throw new Error('no menu came'); MENUS[name] = H.menuJson(t); await H.page.keyboard.press('Escape').catch(() => {}); }); }
const K = Object.fromEntries(['press', 'type', 'down', 'up'].map(k => [k, (...a) => H.page.keyboard[k](...a)]));   // the keyboard of the current page
const esc = () => H.page.keyboard.press('Escape');

/* ---------------- projects in the isolated home ---------------- */
function freshSample(){ fs.rmSync(PEND, {recursive:true, force:true}); fs.cpSync(SAMPLE, PEND, {recursive:true}); }
function prepare(){
  fs.mkdirSync(PROJ, {recursive:true}); freshSample();
  fs.rmSync(OPT, {recursive:true, force:true}); fs.mkdirSync(OPT + '/chapters', {recursive:true});
  fs.writeFileSync(OPT + '/main.tex', '\\documentclass[11pt,a4paper]{article}\n\\usepackage{amsmath}\n\\title{Thin Lenses}\n\\author{A. Author}\n\n\\begin{document}\n\\maketitle\n\n\\section{Lens equation}\nThe focal length $f$ follows from the distances $a$ and $b$:\n\\begin{equation}\n  \\label{eq:lens}\n  \\frac{1}{f} = \\frac{1}{a} + \\frac{1}{b} .\n\\end{equation}\n\n\\input{chapters/setup}\n\n\\end{document}\n');
  fs.writeFileSync(OPT + '/chapters/setup.tex', '\\section{Setup}\nA lamp, a lens and a screen stand on an optical bench.\n');
  const bin = path.join(HOME, '.local', 'bin'); fs.mkdirSync(bin, {recursive:true});
  fs.writeFileSync(bin + '/claude', `#!/bin/sh\nexec ${JSON.stringify(process.execPath)} ${JSON.stringify(path.join(__dirname, 'fake-claude.js'))} "$@"\n`, {mode:0o755});
  // earlier chats of the sample project (title list, history)
  const cd = path.join(HOME, '.claude', 'projects', PEND.replace(/[^a-zA-Z0-9]/g, '-')); fs.mkdirSync(cd, {recursive:true});
  [['Check the units in the results table', 2], ['Rewrite the introduction in active voice', 26], ['Why is the figure on page 3?', 75], ['Translate the abstract', 200], ['Add a reference for the pendulum', 400]].forEach(([t, h], i) => {
    const id = `0a0a0a0a-0000-4000-8000-00000000000${i + 1}`, f = cd + '/' + id + '.jsonl';
    fs.writeFileSync(f, [{type:'user', cwd:PEND, sessionId:id, message:{role:'user', content:t}}, {type:'assistant', cwd:PEND, message:{id:'m' + i, role:'assistant', content:[{type:'text', text:'The values carry their unit in the column head: `{Period in \\si{\\second}}`. That is fine.'}]}}].map(x => JSON.stringify(x)).join('\n') + '\n');
    const d = new Date(Date.now() - h * 36e5); fs.utimesSync(f, d, d);
  });
}
const NOW = Date.now(), rec = (p, h) => ({path:p, name:path.basename(p), t:NOW - h * 36e5});
const SET = (o = {}) => ({theme:'dark', uiDark:'slate', uiLight:'stone', cfgVer:2, auto:true, root:'~/Projects', recent:[rec(PEND, 0.2), rec(OLP, 5), rec(OPT, 28), rec(PROJ + '/Old-Report', 300)], ...o});

/* ---------------- a project linked to the local stand-in for Overleaf ---------------- */
let OL = null;
async function overleaf(){
  if (OL) return OL;
  const {fakeOverleaf, ids} = require(path.join(APP, 'tests', 'fake-overleaf.js')), {P, ME, ANNA, D1, D2, D3, T, C, M} = ids;
  const main = '\\documentclass[11pt,a4paper]{article}\n\\usepackage{amsmath}\n\\usepackage{siunitx}\n\n\\title{Calibration of a Thermometer}\n\\author{A. Author \\and Anna Müller}\n\n\\begin{document}\n\\maketitle\n\n\\section{Introduction}\nA thermometer is calibrated at two fixed points of water. We compare the\nreading with the new reference sensor in a stirred bath.\n\n\\input{chapters/method}\n\n\\section{Results}\nThe deviation is at most \\SI{0.3}{\\celsius}, which is good enough for\nthe following experiments. The slope is close to one.\n\n\\end{document}\n';
  const method = '\\section{Method}\nThe bath is heated slowly to \\SI{90}{\\celsius}. Both sensors are read\nevery \\SI{30}{\\second}.\n';
  const at = (t, s) => { const i = t.indexOf(s); if (i < 0) throw new Error(s); return i; }, u = (id, first_name, last_name, email) => ({id, first_name, last_name, email});
  const anna = u(ANNA, 'Anna', 'Müller', 'anna@example.org'), me = u(ME, 'Test', 'User', 'me@example.org'), t0 = NOW - 26 * 36e5;
  const cm = (t, n, c) => ({id:T(n), op:{c, p:at(t, c), t:T(n)}}), ch = (n, op, user, h) => ({id:C(n), op, metadata:{user_id:user, ts:new Date(NOW - h * 36e5).toISOString()}});
  const f = fakeOverleaf({
    docs:{
      [D1]:{path:'main.tex', text:main, v:7, comments:[cm(main, 1, 'two fixed points'), cm(main, 2, 'at most \\SI{0.3}{\\celsius}'), cm(main, 3, 'The slope is close to one')],
        changes:[ch(1, {i:'new ', p:at(main, 'new reference')}, ANNA, 20), ch(2, {d:'really ', p:at(main, 'good enough')}, ME, 9)]},
      [D2]:{path:'chapters/method.tex', text:method, v:3, comments:[], changes:[ch(3, {i:'slowly ', p:at(method, 'slowly ')}, ANNA, 4), ch(4, {d:'quickly ', p:at(method, 'slowly ') + 7}, ANNA, 4)]},
      [D3]:{path:'refs.bib', text:'', v:1, comments:[], changes:[]}
    },
    threads:{
      [T(1)]:{messages:[{id:M(1), content:'Which two points? Please name them.', timestamp:t0, user_id:ANNA, user:anna}, {id:M(2), content:'Ice point and boiling point, I will add it.', timestamp:t0 + 36e5, user_id:ME, user:me}]},
      [T(2)]:{messages:[{id:M(3), content:'Is this one standard deviation?', timestamp:t0 + 72e5, user_id:ANNA, user:anna}]},
      [T(3)]:{messages:[{id:M(4), content:'Give the number here.', timestamp:t0 - 36e5, user_id:ANNA, user:anna}], resolved:true, resolved_at:new Date(t0).toISOString(), resolved_by_user_id:ME, resolved_by_user:me}
    }
  });
  const site = await f.listen(), R = path.join(HOME, 'ol'), REM = R + '/remotes', WORK = R + '/work', bare = REM + '/' + P;
  fs.rmSync(R, {recursive:true, force:true}); fs.mkdirSync(REM, {recursive:true}); fs.rmSync(OLP, {recursive:true, force:true});
  const git = (cwd, ...a) => cp.execFileSync('git', ['-c', 'user.name=Overleaf', '-c', 'user.email=ol@example.org', '-c', 'core.autocrlf=false', '-c', 'commit.gpgsign=false', ...a], {cwd, encoding:'utf8', stdio:['ignore', 'pipe', 'pipe']});
  git(R, 'init', '-q', '--bare', '-b', 'master', bare); git(R, 'init', '-q', '-b', 'master', WORK); git(WORK, 'remote', 'add', 'origin', bare);
  const push = msg => { for (const d of Object.values(f.S.docs)) { const p = path.join(WORK, d.path); fs.mkdirSync(path.dirname(p), {recursive:true}); fs.writeFileSync(p, d.text); } git(WORK, 'add', '-A'); if (git(WORK, 'status', '--porcelain').trim()) { git(WORK, 'commit', '-q', '-m', msg); git(WORK, 'push', '-q', 'origin', 'HEAD:master'); } };
  const pull = () => { git(WORK, 'fetch', '-q', 'origin'); if (git(WORK, 'rev-parse', 'HEAD') === git(WORK, 'rev-parse', 'origin/master')) return; git(WORK, 'reset', '-q', '--hard', 'origin/master'); for (const d of Object.values(f.S.docs)) { const t = fs.readFileSync(path.join(WORK, d.path), 'utf8'); if (t !== d.text) { d.text = t; d.v++; } } };
  push('initial'); f.S.pull = () => { try { pull(); } catch(e) {} }; f.S.onText = () => { try { pull(); push('live edit'); } catch(e) {} };
  git(R, 'clone', '-q', '--origin', 'overleaf', bare, OLP);
  for (const [k, v] of [['user.name', 'Test User'], ['user.email', 'me@example.org'], ['core.autocrlf', 'false'], ['commit.gpgsign', 'false']]) git(OLP, 'config', k, v);
  fs.writeFileSync(OLP + '/.git/cortex-sync.json', JSON.stringify({projectId:P, lastSync:NOW - 5 * 36e5}));
  return OL = {f, S:f.S, site, REM, push, pull, ids, git};
}

/* ---------------- computed styles ---------------- */
const PROPS = ['fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'textTransform', 'color', 'backgroundColor', 'backgroundImage', 'padding', 'margin', 'border', 'borderBottom', 'borderRadius', 'boxShadow', 'opacity', 'gap', 'backdropFilter'];
async function styles(group, f, sels){
  const r = await f.evaluate(([sels, PROPS]) => { const o = {}; for (const s0 of sels) { const [s, ps] = s0.split('::'), e = [...document.querySelectorAll(s)].find(x => x.getClientRects().length); if (!e) continue; const c = getComputedStyle(e, ps ? '::' + ps : null), b = e.getBoundingClientRect(), d = {box:[b.left, b.top, b.width, b.height].map(x => +x.toFixed(2))}; for (const p of PROPS) if (c[p] && !['none', 'normal', '0px', 'auto', '1'].includes(c[p])) d[p] = c[p]; o[s0] = d; } return o; }, [sels, PROPS]);
  STYLES[group] = {...(STYLES[group] || {}), ...r};
}
const MAIN_SELS = ['html', 'body', '#top', '#sideBtn', '#ptabs', '.pthome', '.pt', '.pt.on', '.pt .dot', '.pt .nm', '.pt .x', '.ptplus', '.switch', '.switch i', '.switch input:checked+i', '.switch .lbl', '.seg2', '#compileBtn', '#cleanBtn', '#status', '#status .dot', '#claudeBtn', '.tbsep', '#layBtn', '#setBtn',
  '#wrap', '.pane', '.gut', '#side', '#side .phd', '#side .phd b', '#sideProj', '#side .phd .ib', '#tree', '#tree .row', '#tree .row.on', '#tree .row.sel', '#tree .row .fi', '.dz', '#outline', '#outline div', '#outline .on',
  '#edpane', '#tabs', '#tabs .tab', '#tabs .tab.on', '#tabs .tab.pinbib', '#tabs .tab .badge', '#tabs .tab [data-x]', '#findBtn', '#edscroll', '#hl', '#hl .ln', '#hl .ln::before', '#hl .ln.cur', '#hl .ln.cur::before', '#caret', '#hl .k', '#hl .k.s', '#hl .b', '#hl .e', '#hl .a', '#hl .m', '#hl .md', '#hl .o', '#hl .h', '#hl .c', '#hl .sp', '#edfoot', '#edfoot .lnk', '#fpath', '#pos',
  '#pv', '#pvbar', '#pvbar .grip', '#pvbar .ib', '#pvbar .z', '#zfit', '.pg', '#logBtn', '#pvtabs', '#pvtabs .ptb', '#pvtabs .ptb.on', '#pages', '#pages .page'];

/* ---------------- groups ---------------- */
const G = {
  async home(){
    await H.launch({settings:SET()});
    await H.open(PEND); await H.page.evaluate(() => window.CortexShell.showHome()); await sleep(800);
    await shot('home-dark-slate', 'Home screen, dark Slate: actions, tools, recent projects (local, Overleaf, missing folder); one project tab open');
    const h = H.home();
    await styles('home', h, ['body', '#top', '#ptabs', '.brand', '.brand .logo', '.act', '.act.pri', '.act .ai', '.act b', '.act small', '.tool', '.tool .t', '.tool .st', 'h1', '.search', '.search input', '.chip', '.chip[aria-pressed=true]', '.list', '.row', '.row .pic', '.row .nm b', '.row .nm small', '.badge', '.badge.loc', '.badge.warn', '.meta', '.foot button']);
    await part('home-row-hover', async () => { await H.hover(h, '.row[data-k="0"] .rb button', .5, .5).catch(async () => { await H.hover(h, '.row[data-k="0"]', .3, .5); }); await sleep(500); await H.hover(h, '.row[data-k="0"] .rb button', .5, .5); await shot('home-row-hover', 'Home: mouse over a project row, action icons slide in, label of the icon under the mouse above them'); });
    // Copy and Archive are clicked at their lower edge: the hidden date lies over the middle of both icons (a bug of 2.0.3)
    await part('home-copy', async () => { await H.hover(h, '.row[data-k="0"]', .3, .5); await sleep(700); await H.click(h, '.row[data-k="0"] [data-a=cp]', {dy:.96}); await shot('home-copy-dialog', 'Home: "Copy project" dialog'); await styles('home', h, ['.ov', '.dlg', '.dlg h2', '.dlg label', '.dlg input', '.dlg .hint', '.dlg .btn', '.dlg .btn.pri']); await esc(); });
    await part('home-missing', async () => { await sleep(200); await H.click(h, '.row.gone .nm'); await shot('home-folder-not-found-dialog', 'Home: "Project folder not found" dialog for a moved folder'); await esc(); });
    await part('home-search', async () => { await sleep(200); await H.click(h, '#q'); await H.page.keyboard.type('opt'); await shot('home-search', 'Home: search filters the list'); await h.fill('#q', ''); await H.click(h, '.chip[data-f=ol]').catch(() => {}); await shot('home-filter-overleaf', 'Home: filter chip "Overleaf"'); await H.click(h, '.chip[data-f=all]'); });
    await part('home-archive', async () => { await H.hover(h, '.row[data-k="2"]', .3, .5); await sleep(700); await H.click(h, '.row[data-k="2"] [data-a=ar]', {dy:.96}); await sleep(300); await H.click(h, '#archBtn'); await shot('home-archived', 'Home: archived projects, with a toast at the bottom'); });
    await menu('project tab (single tab)', () => H.menuOn(h, '.pt'));
    await menu('project tab strip, empty area / Home button', () => H.menuOn(h, '.pthome'));
    await H.launch({settings:SET({theme:'light'})}); await sleep(600);
    await shot('home-light-stone', 'Home screen, light Stone, no project open');
    await H.launch({settings:SET({recent:[]})}); await sleep(600);
    await shot('home-empty', 'Home screen without recent projects');
  },
  async project(){
    freshSample();
    await H.launch({settings:SET()});
    const f = await H.open(PEND); const C = s => f.evaluate(s);
    await C(() => { const c = __cortex; return c.openFile('chapters/introduction.tex').then(() => c.openFile('chapters/theory.tex')).then(() => c.openFile('main.tex')); });
    await C(() => { __cortex.st.exp.add('chapters'); __cortex.st.exp.add('figures'); return __cortex.refreshTree(); });
    await C(() => __cortex.gotoLine(12, 4)); await sleep(700); await H.move(1000, 500);
    await shot('project-dark-slate', 'Project open, dark Slate: file tree + outline, editor (3 tabs, line 12), compiled PDF; the default layout');
    await styles('main dark slate', f, MAIN_SELS);
    await C(() => __cortex.openFile('chapters/theory.tex')); await C(() => __cortex.gotoLine(6, 10)); await sleep(500);
    await shot('project-dark-slate-math', 'Same, chapters/theory.tex: colours of equations, labels, commands; bracket pairs coloured');
    await C(() => __cortex.openFile('chapters/results.tex')); await C(() => __cortex.gotoLine(6, 2)); await sleep(500);
    await shot('project-dark-slate-table', 'Same, chapters/results.tex: table and figure environments, indentation guides, fold arrows area');
    await part('gutter', async () => { const p = await H.at(f, '#hl', 0, 0); await H.move(p.b.x + 40, p.b.y + 200); await H.move(p.b.x + 30, p.b.y + 230); await shot('editor-gutter-hover-fold-arrows', 'Mouse over the gutter: fold arrows next to the line numbers'); await C(() => __cortex.foldAll(false)); await shot('editor-folded', 'All blocks folded (⋯ after folded lines)'); await C(() => __cortex.foldAll(true)); });
    await part('selection', async () => { await C(() => { const t = document.querySelector('#ta'); t.focus(); const a = t.value.indexOf('\\begin{table}'), b = t.value.indexOf('\\toprule'); t.setSelectionRange(a, b); }); await shot('editor-selection', 'Multi-line selection in the editor (white-space dots inside the selection)'); });
    await part('image tab', async () => { await C(() => __cortex.openFile('figures/setup.png')); await shot('editor-image-tab', 'An image file opened as an editor tab'); await C(() => __cortex.openFile('figures/decay.pdf')); await shot('editor-pdf-file-tab', 'A PDF file of the project opened as an editor tab', {wait:900}); await C(() => __cortex.openFile('references.bib')); await shot('editor-bib-tab', 'references.bib: the pinned bibliography tab at the left of the tab row'); });
    await part('changed tab', async () => { await C(() => __cortex.openFile('main.tex')); await C(() => { const c = __cortex; c.S.auto = false; }); });
    for (const [n, sel, dx, dy] of [['editor text', '#hl .ln:nth-child(12)', .1], ['tree: .tex file (not the main file)', '#tree .row[data-rel="preamble.tex"]'], ['tree: main file', '#tree .row[data-rel="main.tex"]'], ['tree: image / PDF file', '#tree .row[data-rel="figures/decay.pdf"]'], ['tree: .bib file', '#tree .row[data-rel="references.bib"]'], ['tree: folder', '#tree .row[data-rel="chapters"]'], ['tree: empty area', '#tree', .5, .97], ['outline entry', '#outline [data-ln]'], ['editor tab', '#tabs .tab[data-rel="chapters/theory.tex"]'], ['editor tab: pinned bibliography', '#tabs .tab.pinbib'], ['PDF page', '#pages .page', .5, .3], ['PDF bar', '#pvbar .grip'], ['toolbar (general menu)', '#status'], ['editor footer (general menu)', '#edfoot #fpath']]) await menu(n, () => H.menuOn(f, sel, dx, dy));
    await menu('editor text with a selection', async () => { await C(() => { const t = document.querySelector('#ta'); t.focus(); t.setSelectionRange(150, 170); }); const p = await f.evaluate(() => { const r = document.querySelector('#edscroll').getBoundingClientRect(); return {x:r.left + 200, y:r.top + 200}; }); return H.menuAt(p.x, p.y); });
    await menu('project tab', () => H.menuOn(f, '#ptabs .pt'));
    await menu('project tab strip: + button', () => H.menuOn(f, '#ptabs .ptplus'));
    // colours of every style and one editor scheme each
    for (const [theme, ui] of [['dark', 'jade'], ['dark', 'ember'], ['dark', 'rose'], ['dark', 'graphite'], ['light', 'stone'], ['light', 'mist'], ['light', 'linen'], ['light', 'daylight']]) await part(ui, async () => {
      if (ui === 'jade') { await C(() => { const c = __cortex; c.st.open = ['main.tex', 'chapters/introduction.tex', 'chapters/theory.tex']; return c.openFile('main.tex'); }); await C(() => __cortex.gotoLine(12, 4)); }
      await H.page.evaluate(([t, u]) => { const S = CortexShell.S; S.theme = t; S[t === 'dark' ? 'uiDark' : 'uiLight'] = u; CortexShell.applyTheme(); }, [theme, ui]); await sleep(500); await H.move(1000, 500);
      await shot(`project-${theme}-${ui}`, `Project open, ${theme} style ${ui}` + (ui === 'stone' ? ' (the default light style)' : ''));
      if (ui === 'stone') await styles('main light stone', f, MAIN_SELS);
    });
    await part('schemes', async () => { for (const sc of ['calm', 'github', 'dracula', 'monokai', 'solarized', 'nord', 'mono']) for (const th of ['dark', 'light']) { await H.page.evaluate(([s, t]) => { const S = CortexShell.S; S.theme = t; S.uiDark = 'slate'; S.uiLight = 'stone'; S.edScheme = s; CortexShell.applyTheme(); }, [sc, th]); const b = (await H.at(f, '#edpane')).b; if (th === 'dark') await shot(`editor-scheme-${sc}`, `Editor colour scheme "${sc}" on dark Slate`, {wait:250, clip:b}); } });
  },
  async details(){
    freshSample();
    for (const th of ['dark', 'light']) {
      await H.launch({settings:SET({theme:th}), scale:2}); const f = await H.open(PEND);
      await f.evaluate(async () => { const c = __cortex; await c.openFile('chapters/theory.tex'); await c.openFile('main.tex'); c.st.exp.add('chapters'); await c.refreshTree(); c.gotoLine(12, 4); }); await sleep(700); await H.move(1000, 600);
      const top = (await H.at(f, '#top')).b, side = (await H.at(f, '#side')).b, ed = (await H.at(f, '#edpane')).b, pv = (await H.at(f, '#pvbar')).b, foot = (await H.at(f, '#edfoot')).b;
      await shot(`detail-toolbar-left-${th}@2x`, `Toolbar, left half, 2x, ${th}`, {clip:rect(0, 0, 720, top.height)});
      await shot(`detail-toolbar-right-${th}@2x`, `Toolbar, right half, 2x, ${th}`, {clip:rect(720, 0, 720, top.height)});
      await shot(`detail-sidebar-${th}@2x`, `File panel: header, tree, outline, 2x, ${th}`, {clip:side});
      await shot(`detail-editor-${th}@2x`, `Editor: tab row, line numbers, current line, colours, 2x, ${th}`, {clip:{...ed, height:420}});
      await shot(`detail-editor-footer-${th}@2x`, `Editor footer, 2x, ${th}`, {clip:foot});
      await shot(`detail-pdf-bar-${th}@2x`, `PDF bar, 2x, ${th}`, {clip:pv});
    }
  },
  async settings(){
    H.override['os:platform'] = e => /host=1/.test(e.senderFrame.url) ? 'win32' : 'linux';      // placeholder texts of the Windows app
    for (const th of ['dark', 'light']) {
      await H.launch({settings:SET({theme:th})});
      await H.page.evaluate(() => window.CortexShell.dialog('settings')); await sleep(900); const h = H.host();
      const names = await h.locator('.stnav button').allInnerTexts();
      for (let i = 0; i < names.length; i++) { const n = names[i].replace(/^\W+/, '').trim(); await part('settings ' + n, async () => { await H.click(h, `.stnav button[data-i="${i}"]`); await H.move(1300, 850); if (th === 'dark' || n === 'Appearance') await shot(`settings-${n.toLowerCase()}-${th}`, `Settings, tab ${n}, ${th} (opened from Home)`); }); }
      if (th === 'dark') {
        await styles('settings dialog', h, ['#ov', '.dlg', '.dlg h2', '.stnav', '.stnav button', '.stnav button.on', '.stnav .si', '.stbody', '.stbody h3', '.seg', '.seg span', '.seg input:checked+span', '.stc', '.stc.on', '.stc b', '.stc small', '.fld label', '.fld select', '.fld input', '.edprev', '.ft', '.ft .btn', '.ft .btn.pri', '.hint', '.tog']);
        for (const [i, sel] of [[0, '.stbody'], [1, '.stbody'], [2, '.stbody'], [3, '.stbody']]) await part('settings scroll ' + i, async () => { await H.click(h, `.stnav button[data-i="${i}"]`); const more = await h.evaluate(s => { const b = document.querySelector(s); if (b.scrollHeight <= b.clientHeight + 4) return false; b.scrollTop = 9999; return true; }, sel); if (more) await shot(`settings-${names[i].replace(/^\W+/, '').trim().toLowerCase()}-dark-scrolled`, `Settings, tab ${names[i].replace(/^\W+/, '').trim()}, scrolled to the end`); });
        await part('dictionary', async () => { fs.writeFileSync(HOME + '/Cortex/dictionary.txt', 'cortex\npendulum\nsiunitx\n'); await H.launch({settings:SET(), keep:false}); await H.page.evaluate(() => window.CortexShell.dialog('settings')); await sleep(900); const h2 = H.host(); await H.click(h2, '.stnav button[data-i="1"]'); await h2.evaluate(() => document.querySelector('#sDict').scrollIntoView()); await H.click(h2, '#sDict'); await shot('dictionary-dialog', '"My dictionary" dialog above Settings'); });
        await part('token', async () => { await H.launch({settings:SET()}); await H.page.evaluate(() => window.CortexShell.dialog('settings')); await sleep(900); const h2 = H.host(); await H.click(h2, '.stnav button[data-i="3"]'); await H.click(h2, '#sOlSet'); await shot('overleaf-token-dialog', '"Overleaf Git token" dialog above Settings'); });
        for (const [n, u] of [['available', {state:'available', mode:'app', version:'2.0.4', size:3.2e6}], ['downloading', {state:'downloading', mode:'app', version:'2.0.4', percent:42}], ['ready', {state:'ready', mode:'app', version:'2.0.4', percent:100}]]) await part('update ' + n, async () => {
          const o = H.override['upd:state']; H.override['upd:state'] = () => ({...u, current:'2.0.3', unsupported:null}); await H.launch({settings:SET()});
          if (n === 'available') { H.emitAll('upd:event', {...u, current:'2.0.3'}); await shot('home-update-available', 'Home: the update row in the left column when an update is available (stand-in state)'); }
          await H.page.evaluate(() => window.CortexShell.dialog('settings')); await sleep(900); const h2 = H.host(); await H.click(h2, '.stnav button[data-i="4"]'); await shot(`settings-updates-${n}`, `Settings, tab Updates, state "${n}" (stand-in state)`); H.override['upd:state'] = o; });
      }
    }
    delete H.override['os:platform'];
  },
  async dialogs(){
    freshSample(); H.openDirectory = OPT;
    await H.launch({settings:SET()});
    await H.page.evaluate(() => window.CortexShell.dialog('new')); await sleep(900); const h = H.host();
    await shot('new-project-template', 'New project dialog (from Home) with a template selected: all cover page fields');
    await styles('new project dialog', h, ['.dlg', '.dlg h2', '.dlg .sub', '.dlg .bd', '.dlg h3', '.fld', '.fld label', '.fld input', '.fld textarea', '.fld select', '.seg span', '.locrow .btn', '.ft']);
    await h.evaluate(() => { document.querySelector('.dlg .bd').scrollTop = 9999; }); await shot('new-project-template-scrolled', 'New project dialog, scrolled to the end (author, date, language, citation style)');
    await h.evaluate(() => { document.querySelector('.dlg .bd').scrollTop = 0; document.querySelector('input[name=tp][value=none]').click(); }); await sleep(100); await h.fill('#nN', 'My new report'); await shot('new-project-no-template', 'New project dialog, "No template", with a name typed');
    await part('overleaf clone dialog', async () => { await H.page.evaluate(() => window.CortexShell.dialog('ol')); await shot('overleaf-clone-dialog', '"Sync a project with Overleaf" dialog (Get from Overleaf on Home)', {wait:700}); await h.fill('#olRef', 'https://www.overleaf.com/project/5f0000000000000000000001'); await shot('overleaf-clone-dialog-filled', 'The same with a project link pasted'); });
    const f = await H.open(PEND);
    await f.evaluate(() => { __cortex.projectsDlg(); }); await shot('projects-dialog', 'Projects dialog (Ctrl+O) inside a project', {wait:700});
    await styles('projects dialog', f, ['.dlg', '.search', '.plist', '.prow', '.prow .pn', '.prow small', '.prow.gone', '.dlg .ft .btn', '.dlg .ft .btn.pri']);
    await H.click(f, '#pI'); await shot('import-dialog', 'Import project dialog', {wait:600});
    await H.click(f, '#imFolder'); await shot('import-review-dialog', 'Import: review step (main document, compiler) after choosing a folder', {wait:900});
    await f.evaluate(() => { document.querySelector('#irB').click(); }); await sleep(300); await esc(); await sleep(500);
    await part('figure', async () => {
      await f.evaluate(async () => { await __cortex.openFile('chapters/results.tex'); __cortex.gotoLine(32, 0); __cortex.figureDlg('figures/decay.pdf', document.querySelector('#ta').selectionStart); });
      await shot('figure-dialog', 'Insert figure dialog (an image dropped into the editor) with live code and preview', {wait:1500}); await styles('figure dialog', f, ['.dlg', '.figgrid', '.rng', '.codeprev', '.figprev', '.figprev .pw', '.fld input', '.fld textarea']);
      await H.click(f, '#fgX');
    });
    await part('rename', async () => { await sleep(400); await H.menuOn(f, '#tree .row[data-rel="notes.txt"]'); await H.pick('Rename'); await shot('rename-dialog', 'One-line input dialog (rename a file; the same dialog asks for new file and folder names)'); await esc(); await sleep(400);
      await H.menuOn(f, '#tree .row[data-rel="notes.txt"]'); await H.pick('Move to Trash'); await shot('confirm-dialog', 'Confirm dialog (move a file to the trash)'); await H.sleep(300); await H.click(f, '#ov2 .ft .btn:not(.pri)'); await sleep(400); });
    await part('settings in project', async () => { await sleep(400); await f.evaluate(() => { __cortex.settingsDlg(); }); await sleep(1500); await H.click(f, '.stnav button[data-i="2"]'); await shot('settings-compiling-in-project', 'Settings opened inside a project: tab Compiling has the extra field "Compiler for …"'); await H.click(f, '#sC'); });
  },
  async editor(){
    freshSample(); await H.launch({settings:SET({auto:false})}); const f = await H.open(PEND);
    const at = async (rel, line, text = '') => { await f.evaluate(async ([r, l]) => { await __cortex.openFile(r); __cortex.gotoLine(l, 0); document.querySelector('#ta').focus(); }, [rel, line]); await K.press('End'); if (text) await K.type(text, {delay:25}); await sleep(500); };
    const orig = fs.readFileSync(PEND + '/main.tex', 'utf8');
    const undo = async () => { await esc(); for (let i = 0; i < 40 && await f.evaluate(() => document.querySelector('#ta').value) !== orig; i++) await K.press('Control+z'); if (await f.evaluate(() => document.querySelector('#ta').value) !== orig) throw new Error('text not restored'); };
    await part('ac command', async () => { await at('main.tex', 32, '\\se'); await shot('autocomplete-command', 'Autocomplete popup for a command (\\se)'); await styles('autocomplete', f, ['#ac', '#ac>div', '#ac .on', '#ac b', '#ac small', '#ac span', '#acinfo', '#acprev']); await undo(3); });
    await part('ac env', async () => { await at('main.tex', 32, '\\begin{e'); await shot('autocomplete-environment', 'Autocomplete for \\begin{e'); await undo(12); await f.evaluate(() => 0); });
    await part('ac cite', async () => { await at('main.tex', 23, ' \\cite{'); await shot('autocomplete-cite-preview', 'Autocomplete inside \\cite{ with the preview card of the highlighted source'); await K.press('ArrowDown'); await shot('autocomplete-cite-preview-2', 'The same, second entry highlighted'); await undo(9); });
    await part('ac ref', async () => { await at('main.tex', 23, ' \\cref{'); await shot('autocomplete-ref-preview', 'Autocomplete inside \\cref{ with a preview card (equation)', {wait:700}); await K.type('tab'); await shot('autocomplete-ref-preview-table', 'The same for a table label', {wait:700}); await undo(12); });
    await part('ac words', async () => { await at('main.tex', 23, ' gravi'); await shot('autocomplete-words', 'Word suggestions while typing'); await undo(7); });
    await part('ac option', async () => { await at('main.tex', 32, '\\includegraphics['); await shot('autocomplete-options', 'Suggestions for the [options] of \\includegraphics'); await undo(18); });
    freshSample(); await H.launch({settings:SET({auto:false})}); let g = await H.open(PEND);
    const hov = async (rel, s, name, what) => part(name, async () => {
      await H.move(1100, 700);
      const p = await g.evaluate(async ([rel, s]) => { await __cortex.openFile(rel); const t = document.querySelector('#ta').value, i = t.indexOf(s); if (i < 0) throw new Error(s); const ln = t.slice(0, i).split('\n').length; __cortex.gotoLine(ln, 0); await new Promise(r => setTimeout(r, 400)); const e = __cortex.lineEl(ln - 1), col = i - t.lastIndexOf('\n', i - 1) - 1 + Math.floor(s.length / 2); const w = document.createTreeWalker(e, 4); let n, c = col; while ((n = w.nextNode())) { if (c < n.length) break; c -= n.length; } const r = document.createRange(); r.setStart(n, c); r.setEnd(n, c + 1); const b = r.getBoundingClientRect(); return {x:b.left + b.width / 2, y:b.top + b.height / 2}; }, [rel, s]);
      await H.move(p.x - 2, p.y); await H.move(p.x, p.y); await shot(name, what, {wait:1100}); });
    await hov('chapters/theory.tex', '\\frac{\\diff^2', 'hover-formula', 'Mouse over a formula: rendered preview');
    await hov('chapters/theory.tex', '\\gamma < \\omega_0', 'hover-inline-math', 'Mouse over inline math');
    await hov('chapters/results.tex', 'eq:decay}.}', 'hover-ref-equation', 'Mouse over \\cref to an equation');
    await hov('main.tex', 'tab:periods', 'hover-ref-table', 'Mouse over \\cref to a table');
    await hov('main.tex', 'fig:decay', 'hover-ref-figure', 'Mouse over \\cref to a figure (image + caption)');
    await hov('chapters/introduction.tex', 'sec:theory', 'hover-ref-section', 'Mouse over \\cref to a section');
    await hov('main.tex', 'taylor1997', 'hover-cite', 'Mouse over \\cite: the bibliography entry');
    await hov('chapters/results.tex', 'decay.pdf', 'hover-image', 'Mouse over \\includegraphics: the image');
    await styles('hover card', g, ['#hov', '#hov .hvh', '#hov .hvk', '#hov b', '#hov img']);
    await part('find', async () => {
      await H.move(1100, 700); await g.evaluate(async () => { await __cortex.openFile('chapters/results.tex'); __cortex.gotoLine(1, 0); document.querySelector('#ta').focus(); });
      await K.press('Control+f'); await sleep(200); await K.type('the'); await K.press('Enter'); await shot('find-bar', 'Find & replace bar (Ctrl+F) with marked hits', {wait:600}); await styles('find bar', g, ['#find', '#find input', '#fcnt', '#find .btn', '#find .ib']);
      await g.fill('#fq', 'xyzzy'); await shot('find-bar-no-match', 'Find bar without a match'); await K.press('Escape');
    });
    await part('spelling', async () => { freshSample(); fs.writeFileSync(PEND + '/main.tex', fs.readFileSync(PEND + '/main.tex', 'utf8').replace('describes the data in', 'describes the mesured valeus in')); await H.launch({settings:SET({auto:false})}); g = await H.open(PEND); await sleep(1500); await shot('editor-spelling', 'Unknown words underlined in the editor'); });
    await menu('editor text on an unknown word', async () => { const p = await g.evaluate(() => { const t = document.querySelector('#ta'), i = t.value.search(/valeus/); if (i < 0) return null; t.focus(); const s = i + 3; t.setSelectionRange(s, s); const ln = t.value.slice(0, i).split('\n').length, e = __cortex.lineEl(ln - 1), w = document.createTreeWalker(e, 4); let n, c = s - t.value.lastIndexOf('\n', s - 1) - 1; while ((n = w.nextNode())) { if (c < n.length) break; c -= n.length; } const r = document.createRange(); r.setStart(n, c); r.setEnd(n, c + 1); const b = r.getBoundingClientRect(); return {x:b.left + 2, y:b.top + b.height / 2}; }); if (!p) throw new Error('word not found'); return H.menuAt(p.x, p.y); });
    await part('external change', async () => { freshSample(); await H.launch({settings:SET({auto:false})}); const x = await H.open(PEND); await x.evaluate(() => __cortex.openFile('main.tex')); await sleep(400); const p = PEND + '/main.tex', t = fs.readFileSync(p, 'utf8'); fs.writeFileSync(p, t.replace('A longer string would', 'A heavier bob or a longer string would').replace('% ------', 'New line from another program.\n% ------')); await shot('editor-external-change', 'Lines changed by another program are marked, with a toast', {wait:3500}); });
  },
  async errors(){
    freshSample(); const p = PEND + '/chapters/results.tex'; fs.writeFileSync(p, fs.readFileSync(p, 'utf8').replace('Every value is the mean', 'Every \\valuee is the mean').replace('\\cite{taylor1997}', '\\cite{taylor1997,missing2000}'));
    await H.launch({settings:SET({auto:false})}); const f = await H.open(PEND);
    await f.evaluate(async () => { await __cortex.openFile('chapters/results.tex'); }); await sleep(700);
    await shot('compile-error', 'After a compile with an error: status, tab dot, red line in the editor, count on the Logs button');
    await f.evaluate(() => __cortex.toggleLog(true)); await shot('log-issues-panel', 'Logs & issues panel (Ctrl+L), tab Issues: one error and warnings', {wait:600});
    await styles('log panel', f, ['#log', '#logtabs', '#logtabs .btn', '#logtabs .btn.on', '#logFix', '#issues', '#issues [data-i]', '#issues .err', '#issues .warn', '#raw', '#status', '#status .dot', '#lb', '#hl .ln.er', '#hl .ln.err']);
    await menu('issue', () => H.menuOn(f, '#issues [data-i]'));
    await H.click(f, '[data-lt=raw]'); await shot('log-raw-panel', 'Logs panel, tab Raw log'); await menu('raw log', () => H.menuOn(f, '#raw')); await f.evaluate(() => __cortex.toggleLog(false));
    await part('error hover', async () => { const li = await f.evaluate(() => { const l = document.querySelector('#ta').value.split('\n').findIndex(x => x.includes('valuee')); const b = __cortex.lineEl(l).getBoundingClientRect(); return {x:b.left + 260, y:b.top + b.height / 2}; }); await H.move(li.x, li.y); await shot('error-hover', 'Mouse resting 2 s on a red line: the full error message', {wait:2700}); await styles('error hover', f, ['#hov', '#hov .hver', '#hov .hver b', '#hov pre']); });
    await part('compiling', async () => { await H.move(1000, 600); f.evaluate(() => { __cortex.compile(true); }).catch(() => {}); await shot('compiling', 'While a compile runs: glowing ring around Recompile, status "…"', {wait:700}); await styles('compiling', f, ['#compileBtn', '#status', '#status .dot']); });
  },
  async pdf(){
    freshSample(); await H.launch({settings:SET({auto:false, pdfRefs:{[PEND]:[{path:PEND + '/literature/reference.pdf', name:'reference.pdf'}]}})}); const f = await H.open(PEND); await sleep(500);
    await shot('pdf-tabs', 'PDF pane with a tab row: the compiled PDF (green) and a reference PDF');
    await H.click(f, '#pvtabs .ptb:not([data-pt=main])'); await H.move(1000, 850); await shot('pdf-reference-tab', 'Reference PDF shown in the PDF pane', {wait:1500});
    await menu('PDF tab: reference PDF', () => H.menuOn(f, '#pvtabs .ptb:not([data-pt=main])')); await menu('PDF tab: compiled PDF', () => H.menuOn(f, '#pvtabs .ptb[data-pt=main]')); await menu('PDF page of a reference PDF', () => H.menuOn(f, '#xpages .page', .5, .2));
    await part('colour', async () => { await H.menuOn(f, '#pvtabs .ptb:not([data-pt=main])'); await H.pick('Change color', 'Orange'); await H.menuOn(f, '#tabs .tab[data-rel="main.tex"]'); await H.pick('Change color', 'Purple'); await shot('tab-colors', 'Tab colours: reference PDF orange, editor tab purple'); });
    await part('search', async () => { await H.click(f, '#pvtabs .ptb[data-pt=main]'); await sleep(600); await H.click(f, '#pfBtn'); await K.type('period'); await K.press('Enter'); await shot('pdf-search', 'Search in the PDF: bar with count, hits marked on the page', {wait:1500}); await styles('pdf search', f, ['#pfind', '#pfind input', '#pfcnt', '.textLayer .highlight', '.textLayer .highlight.selected']); await K.press('Escape'); });
    await part('pdf selection', async () => { const b = await f.evaluate(() => { for (const s of document.querySelectorAll('#pages .textLayer span')) { const r = s.getBoundingClientRect(); if (r.top > 250 && r.width > 150 && s.textContent.startsWith('A pendulum')) return {x:r.x, y:r.y, width:r.width, height:r.height}; } }); await H.move(b.x + 2, b.y + b.height / 2); await H.page.mouse.down(); await H.move(b.x + Math.min(300, b.width), b.y + 30, {steps:8}); await H.page.mouse.up(); await shot('pdf-text-selection', 'Selected text in the PDF'); });
    await part('synctex', async () => { await f.evaluate(async () => { await __cortex.openFile('chapters/theory.tex'); __cortex.gotoLine(12, 4); document.querySelector('#ta').focus(); }); await K.press('Control+Shift+Y'); await shot('synctex-forward', 'Show line in PDF (Ctrl+Shift+Y): the place is marked in the PDF', {wait:900}); });
    await part('pdf in editor', async () => { await f.evaluate(() => __cortex.setDock(true)); await shot('pdf-as-editor-tab', 'PDF docked as a tab inside the editor', {wait:1200}); await menu('editor tab: docked PDF', () => H.menuOn(f, '#tabs .tab.pdft')); await f.evaluate(() => __cortex.setDock(false)); await sleep(500); });
    await part('pdf window', async () => { await H.click(f, '#popBtn'); for (let i = 0; i < 60 && !H.popups.length; i++) await sleep(100); const p = H.popups[0]; await p.waitForSelector('.page', {timeout:20000}); await shot('pdf-own-window', 'The PDF in its own window (pdfwin.html; Windows draws a normal title bar above it)', {page:p, wait:1500}); await shot('pdf-own-window-main', 'The main window while the PDF is in its own window'); });
  },
  async switchers(){
    freshSample(); await H.launch({settings:SET({auto:false, pdfRefs:{[PEND]:[{path:PEND + '/literature/reference.pdf', name:'reference.pdf'}]}})});
    await H.open(OPT); const f = await H.open(PEND);
    await f.evaluate(async () => { const c = __cortex; await c.openFile('references.bib'); await c.openFile('chapters/theory.tex'); await c.openFile('main.tex'); document.querySelector('#ta').focus(); }); await sleep(500);
    await shot('two-projects-as-tabs', 'Two projects open: tabs in the toolbar');
    await K.down('Control'); await K.press('Tab'); await shot('switcher-ctrl-tab', 'Ctrl+Tab switcher: editor tabs, PDF tabs, panels, projects'); await styles('switcher', f, ['#iswov', '#iswov .swbox', '#iswov .swt', '#iswov .swit', '#iswov .swit.on', '#iswov .swic', '#iswov .swit b', '#iswov .swit small', '#iswov .swhint']); await K.press('Escape'); await K.up('Control'); await sleep(300);
    await K.down('Control'); await K.down('Shift'); await K.press('Tab'); await shot('switcher-ctrl-shift-tab', 'Ctrl+Shift+Tab switcher: open projects and Home'); await styles('project switcher', H.page.mainFrame(), ['#swov', '.swbox', '.swit', '.swit.on', '.swit b', '.swit small', '.swhint']); await K.press('Tab'); await K.press('Tab'); await K.up('Shift'); await K.up('Control'); await sleep(600);
    await menu('project tab, two tabs open', () => H.menuOn(f, '#ptabs .pt.on'));
    await part('split', async () => {
      await H.page.evaluate(() => { const L = CortexShell.tabList(); CortexShell.setSplit([L[1].id, L[0].id]); }); await sleep(1200); await shot('split-view-dark', 'Two projects side by side (one toolbar, one file panel, the PDF is a tab in each editor)');
      await menu('project tab in split view', () => H.menuOn(f, '#ptabs .pt.on'));
      await H.click(H.frame(OPT), '#edscroll', {dx:.6, dy:.5}); await sleep(600); await shot('split-view-right-active', 'Side by side with the right project active: toolbar and files follow');
      await styles('split view', H.page.mainFrame(), ['#sgut', '#sfoc']);
      await H.page.evaluate(() => { CortexShell.S.theme = 'light'; CortexShell.applyTheme(); }); await shot('split-view-light', 'Side by side, light Stone'); });
  },
  async panes(){
    freshSample(); await H.launch({settings:SET({auto:false})}); const f = await H.open(PEND);
    await f.evaluate(() => __cortex.toggleClaude(true)); await sleep(1500);
    const drag = (p, target, zone) => f.evaluate(([p, target, zone]) => { const dt = window.__dt = new DataTransfer(), ev = (el, t) => el.dispatchEvent(new DragEvent(t, {bubbles:true, cancelable:true, dataTransfer:dt})); ev([...document.querySelectorAll(`[data-pane-drag="${p}"]`)].find(e => e.getClientRects().length), 'dragstart'); ev(document.querySelector(`.dropov[data-for="${target}"] [data-z="${zone}"]`), 'dragover'); }, [p, target, zone]);
    const drop = (target, zone) => f.evaluate(([target, zone]) => { document.querySelector(`.dropov[data-for="${target}"] [data-z="${zone}"]`).dispatchEvent(new DragEvent('drop', {bubbles:true, cancelable:true, dataTransfer:window.__dt})); }, [target, zone]);
    const end = () => f.evaluate(() => document.dispatchEvent(new KeyboardEvent('keydown', {key:'Escape', bubbles:true})));
    for (const [z, w] of [['left', 'left edge'], ['right', 'right edge'], ['top', 'top edge'], ['bottom', 'bottom edge'], ['tab', 'middle (PDF becomes an editor tab)']]) await part('drop ' + z, async () => { await drag('pv', 'ed', z); await shot('pane-drag-pdf-over-editor-' + z, `Dragging the PDF pane over the editor, ${w}: drop preview`); if (z === 'left') await styles('pane drag', f, ['.dropov', '.dropov .dprev', '.dropov [data-z=left]']); await end(); await sleep(150); });
    await part('drop tab', async () => { await drag('cl', 'pv', 'tab'); await shot('pane-drag-claude-over-pdf-tab', 'Dragging the Claude panel onto the middle of the PDF pane: "as a tab"'); await drop('pv', 'tab'); await shot('pane-group-tabs', 'Two panes in one area: strip of pills on top (PDF, Claude)', {wait:700}); await styles('pane group', f, ['.pgrp', '.ptabs', '.ptabs>*', '.ptabs .on']); });
    await part('drop bottom', async () => { await drag('cl', 'ed', 'bottom'); await drop('ed', 'bottom'); await shot('pane-claude-below-editor', 'The Claude panel placed below the editor', {wait:900}); });
    await part('fold', async () => { await H.click(f, '#layBtn'); await sleep(500); await f.evaluate(() => __cortex.toggleClaude(false)); await H.page.keyboard.press('Control+b'); await H.move(700, 500); await sleep(4500); await shot('sidebar-hidden', 'File panel hidden (Ctrl+B)', {wait:600}); await H.move(300, 500); await H.move(1, 500, {steps:4}); await shot('sidebar-peek', 'Hidden file panel slides in over the editor when the mouse touches the left window edge', {wait:600}); await styles('sidebar peek', f, ['#side.peek', '.peek', '#sidez']); });
  },
  async claude(){
    freshSample(); await H.launch({settings:SET({auto:false})}); const f = await H.open(PEND);
    await K.press('Control+j'); await sleep(2000); await shot('claude-terminal', 'Claude panel, terminal mode (the default). The program inside is a stand-in, not Claude Code');
    await styles('claude terminal', f, ['#claude', '#claude .phd', '#cpHist', '#cpNew', '#cpTermBtn', '#cpTabs', '.cpt', '.cpt.on', '.cpti', '.cptadd', '#cpTermBody', '.xterm']);
    await menu('Claude terminal: + button', async () => { await H.click(f, '.cptadd'); for (let i = 0; i < 40 && !H.lastMenu; i++) await sleep(50); return H.lastMenu; });
    await part('second tab', async () => { H.lastMenu = null; await H.click(f, '.cptadd'); for (let i = 0; i < 40 && !H.lastMenu; i++) await sleep(50); await H.pick('New terminal'); await sleep(1200); await K.type('ls\r', {delay:20}); await shot('claude-terminal-shell-tab', 'Claude panel: a second terminal tab with a plain shell (cmd on Windows, bash here)', {wait:900}); });
    await menu('Claude terminal tab', () => H.menuOn(f, '.cpt')); await menu('Claude terminal body', () => H.menuOn(f, '#cpTermBody', .5, .8));
    await H.click(f, '#cpTermBtn'); await sleep(900); await H.move(700, 500); await shot('claude-chat-welcome', 'Claude panel, chat mode: welcome with suggestions and earlier chats');
    await styles('claude chat', f, ['.cpwelcome', '.cpwelcome .cplogo', '.sugg button', '.cprecent .rl', '.cprecent button', '#cpIn', '#cpQ', '.cpsel', '#cpFix', '#cpSend', '#cpHint']);
    await menu('Claude chat', () => H.menuOn(f, '#cpChat', .5, .9));
    await part('history', async () => { await H.click(f, '#cpHist'); await shot('claude-chat-history', 'Chat history popup under the chat title', {wait:700}); await styles('claude chat', f, ['.cphist', '.cphist input', '.cphist button', '.cphist .hnew']); await esc(); });
    await part('chat', async () => {
      await H.click(f, '#cpQ'); await K.type('/'); await shot('claude-chat-commands', 'Chat input: "/" lists the commands of Claude Code', {wait:700}); await K.press('Backspace'); await K.type('@th'); await shot('claude-chat-mention', 'Chat input: "@" lists project files', {wait:500}); await esc(); for (let i = 0; i < 3; i++) await K.press('Backspace');
      await K.type('Make the abstract shorter'); await shot('claude-chat-typed', 'Chat input with text, send button active'); await K.press('Enter');
      await f.waitForSelector('.perm', {timeout:20000}); await shot('claude-chat-messages', 'Chat with an answer, tool cards and an approval card at the end', {wait:800});
      await styles('claude chat', f, ['.msg.user', '.msg.bot', '.msg.bot code', '.msg.bot pre', '.think', '.tool', '.perm', '.perm .ph', '.perm .pi', '.perm .pb .btn', '.perm .pb .btn.pri', '#cpSend']);
      await f.evaluate(() => { document.querySelector('#cpChat').style.scrollBehavior = 'auto'; document.querySelector('#cpChat').scrollTop = 0; document.querySelectorAll('#cpChat details').forEach(d => { d.open = true; }); }); await shot('claude-chat-messages-top', 'The same chat scrolled to the top, tool cards unfolded (diff of an edit)');
      await f.evaluate(() => { document.querySelector('.perm [data-a=y]').scrollIntoView({block:'center'}); }); await sleep(400); await H.click(f, '.perm [data-a=y]'); await sleep(900); await f.evaluate(() => { const c = document.querySelector('#cpChat'); c.scrollTop = c.scrollHeight; }); await shot('claude-chat-approved', 'After Allow: the card shows "Allowed"');
      await H.click(f, '#cpQ'); await K.type('Ask me a question'); await K.press('Enter'); await f.waitForFunction(() => document.querySelector('.perm:not(.done) .aq'), null, {timeout:20000}); await shot('claude-chat-question', 'A question from Claude with options', {wait:600}); await f.evaluate(() => document.querySelector('.perm:not(.done) [data-a=n]').click()); await sleep(600);
      await H.click(f, '#cpQ'); await K.type('Make a plan'); await K.press('Enter'); await f.waitForFunction(() => document.querySelector('.perm:not(.done) .plan'), null, {timeout:20000}); await shot('claude-chat-plan', 'A plan from Claude (plan mode) with its buttons', {wait:600}); });
    await part('offline', async () => { H.override['claude:find'] = () => null; await H.launch({settings:SET({auto:false})}); const x = await H.open(PEND); await K.press('Control+j'); await sleep(2000); await shot('claude-not-installed', 'Claude panel when Claude Code is not installed: note with the install command, a plain terminal below'); delete H.override['claude:find']; });
    await part('light', async () => { await H.launch({settings:SET({auto:false, theme:'light'})}); const x = await H.open(PEND); await K.press('Control+j'); await sleep(1500); await H.click(x, '#cpTermBtn'); await sleep(900); await shot('claude-chat-light', 'Claude panel, chat mode, light Stone'); });
  },
  async window(){
    freshSample(); await H.launch({settings:SET({auto:false})}); let f = await H.open(PEND);
    await H.move(700, 300); await H.move(700, 2, {steps:6}); await shot('title-bar-slid-out', 'The hidden title bar slides down when the mouse touches the top edge', {wait:700}); await styles('title bar', H.page.mainFrame(), ['#tbar', '#tbar .tt', '#tbar .tt img', '#tbar button']);
    await part('close hover', async () => { await H.hover(H.page.mainFrame(), '#tbX'); await shot('title-bar-close-hover', 'Title bar, mouse over Close (red)'); });
    await H.launch({settings:SET({auto:false}), width:960, height:900}); f = await H.open(PEND); await H.move(500, 600); await shot('narrow-960', 'Narrow window, 960 px: toolbar shows icons only'); await styles('narrow 960', f, ['#top', '#compileBtn', '#cleanBtn', '#status', '#claudeBtn', '#side', '#edpane', '#pv']);
    await H.launch({settings:SET({auto:false}), width:960, height:600}); f = await H.open(PEND); await f.evaluate(() => __cortex.toggleClaude(true)); await H.move(500, 400); await shot('narrow-960x600-claude', 'The smallest window, 960x600, with the Claude panel open', {wait:1500});
    await H.launch({settings:SET(), width:960, height:600}); await sleep(400); await shot('narrow-960x600-home', 'Home in the smallest window');
  },
  async review(){
    const o = await overleaf(), {D1} = o.ids;
    H.overleafSession = true; await H.handlers.get('ol:tokenSet')({}, 'olp_standin_token_123');
    await H.launch({settings:SET({auto:false})}); let f = await H.open(OLP); await sleep(1500);
    await shot('overleaf-project', 'Overleaf project, Review panel closed: Edit/Review switch, Overleaf button, Comments button; comments yellow, insertions green, deletions red in the text');
    await part('menu', async () => { await H.click(f, '#olMore'); await shot('overleaf-info-card', 'Info card under the arrow of the Overleaf button'); await styles('overleaf', f, ['#olMode', '#olMode button', '#olMode .on', '#olGrp', '#olBtn', '#olBtn b', '#olSub', '#olBadge', '#olMore', '#rvwBtn', '#rvwBtn .cnt', '#olPop', '#olPop dl', '#olPop .btn']); await H.click(f, '#olMore'); });
    await f.evaluate(() => __cortex.rvToggle(true)); await f.waitForFunction(() => !__cortex.RV.busy); await H.move(700, 850); await shot('review-panel', 'Review panel: comments with replies and tracked changes of the current file', {wait:900});
    await styles('review panel', f, ['#rv', '#rv .phd', '.rvbar', '.rvseg button', '.rvseg .on', '.rvbar select', '#rvAdd', '#rvList', '#rvList>*', '.rvc', '.rvc.on', '.rvc .rvh', '.rvc .rvq', '.rvc .rvm', '.rvc .btn']);
    await part('select', async () => { await f.evaluate(() => { const i = __cortex.rvItems('main.tex').find(i => i.kind === 'c'); __cortex.rvSelect(i.id, true); }); await shot('review-comment-selected', 'A comment selected: card and place in the text highlighted, reply box and actions', {wait:700}); await f.evaluate(() => { const i = __cortex.rvItems('main.tex').find(i => i.kind === 'ins'); __cortex.rvSelect(i.id, true); }); await shot('review-change-selected', 'A tracked insertion selected: Accept / Reject', {wait:700}); });
    await menu('review: ⋯ of a comment message', async () => { await f.evaluate(() => { const i = __cortex.rvItems('main.tex').find(i => i.kind === 'c'); __cortex.rvSelect(i.id, true); }); await sleep(300); H.lastMenu = null; const b = await f.evaluate(() => { const e = [...document.querySelectorAll('#rvList button')].filter(b => /⋯|more/i.test(b.textContent + b.title + (b.dataset.a || ''))).pop(); if (!e) return null; e.click(); return true; }); for (let i = 0; i < 30 && !H.lastMenu; i++) await sleep(50); return H.lastMenu; });
    await part('menus on text', async () => { for (const [n, s] of [['editor text on a comment', 'two fixed'], ['editor text on a tracked insertion', 'new ref']]) await menu(n, async () => { const p = await f.evaluate(s => { const t = document.querySelector('#ta'), i = t.value.indexOf(s) + 2; t.focus(); t.setSelectionRange(i, i); const ln = t.value.slice(0, i).split('\n').length, e = __cortex.lineEl(ln - 1), w = document.createTreeWalker(e, 4); let n, c = i - t.value.lastIndexOf('\n', i - 1) - 1; while ((n = w.nextNode())) { if (c < n.length) break; c -= n.length; } const r = document.createRange(); r.setStart(n, c); r.setEnd(n, c + 1); const b = r.getBoundingClientRect(); return {x:b.left + 2, y:b.top + b.height / 2}; }, s); if (s === 'two fixed') { await H.move(p.x + 1, p.y); await shot('review-hover-comment', 'Mouse over a commented place: the thread', {wait:900}); } return H.menuAt(p.x, p.y); }); });
    await part('new comment', async () => { await f.evaluate(() => { const t = document.querySelector('#ta'); t.focus(); const i = t.value.indexOf('stirred bath'); t.setSelectionRange(i, i + 12); }); await H.click(f, '#rvAdd'); await sleep(400); await K.type('How large is the bath?'); await shot('review-new-comment', 'Writing a new comment on selected text'); await esc(); });
    await part('overview', async () => { await H.click(f, '.rvseg [data-t=all]'); await shot('review-overview', 'Review panel, Overview: all files'); await H.click(f, '.rvseg [data-t=file]'); await f.selectOption('#rvS', 'all'); await shot('review-with-resolved', 'Filter "Open + resolved": a resolved thread'); });
    await part('review mode', async () => { await f.selectOption('#rvS', 'open'); f.evaluate(() => { __cortex.rvlSetMode('review'); }); await sleep(700); if (await f.locator('#ov2.open .dlg').count()) { await shot('review-mode-dialog', 'Question when Review mode is switched on'); await f.evaluate(() => (document.querySelector('#cC') || document.querySelector('#ov2 .btn')).click()); await sleep(500); }
      await f.evaluate(() => { const t = document.querySelector('#ta'); t.focus(); const i = t.value.indexOf('compare the'); t.setSelectionRange(i, i); }); await K.type('carefully ', {delay:30}); await sleep(1800); await shot('review-mode-own-suggestion', 'Review mode: own typing is a tracked insertion'); });
    await part('light', async () => { await H.page.evaluate(() => { CortexShell.S.theme = 'light'; CortexShell.applyTheme(); }); await shot('review-panel-light', 'Review panel, light Stone'); });
    // a collision: the same line changed on Overleaf and here
    await part('conflict', async () => {
      await H.close(); o.pull(); const d = o.S.docs[D1]; d.text = d.text.replace('which is good enough for', 'which is sufficient for'); d.v++; d.changes = []; o.push('colleague');
      const lp = OLP + '/main.tex'; fs.writeFileSync(lp, fs.readFileSync(lp, 'utf8').replace('which is good enough for', 'and that is precise enough for'));
      o.git(OLP, 'config', 'user.name', 'Test User');
      const s = {auto:false, olMode:{}}; await H.launch({settings:SET(s)}); await H.page.evaluate(d => CortexShell.openProject(d), OLP); for (let i = 0; i < 100 && !H.frame(OLP); i++) await sleep(50); const x = H.frame(OLP);
      await x.waitForSelector('#olRows .olrow', {timeout:30000}); await H.move(700, 880); await shot('overleaf-conflict-dialog', 'Conflict dialog: choose per file which version to keep', {wait:700}); await styles('conflict dialog', x, ['.dlg', '.olrow', '.olrow b', '.olrow .btn', '.dlg .ft .btn', '.dlg .ft .btn.pri']);
      await H.click(x, '[data-c=cmp]'); await shot('overleaf-conflict-compare', 'Conflict: Compare, both versions side by side', {wait:600}); await H.click(x, '#olCx'); await sleep(400);
      await H.click(x, '[data-c=mine]'); await shot('overleaf-conflict-decided', 'Conflict dialog after all files are decided', {wait:700}); await H.click(x, '#olLater'); await sleep(500); await shot('overleaf-conflict-pending', 'Conflict postponed (Later): the Overleaf button warns');
      await H.close(); });
    // back to Overleaf's state, otherwise the next sync collides again
    try { o.git(OLP, 'merge', '--abort'); } catch(e) {} o.git(OLP, 'fetch', '-q', 'overleaf'); o.git(OLP, 'reset', '-q', '--hard', 'overleaf/master');
    await part('close with pending', async () => { await H.close(); const lp = OLP + '/main.tex'; await H.launch({settings:SET({auto:false})}); const x = await H.open(OLP); await x.evaluate(() => { const t = document.querySelector('#ta'); t.focus(); const i = t.value.indexOf('Introduction'); t.setSelectionRange(i, i); document.execCommand('insertText', false, 'Short '); }); await x.waitForFunction(() => __cortex.OLS.status && __cortex.OLS.status.localChanges > 0, null, {timeout:60000, polling:300}); await H.click(x, '#ptabs .pt .x'); await shot('overleaf-close-pending-dialog', 'Closing a project with changes that are not on Overleaf yet', {wait:1500}); });
    await part('error', async () => { H.override['ol:sync'] = async () => { throw Object.assign(new Error('Overleaf did not accept the token. Create a new one and enter it again.'), {code:'auth', detail:'remote: HTTP Basic: Access denied'}); }; await H.launch({settings:SET({auto:false})}); await H.page.evaluate(d => CortexShell.openProject(d), OLP); for (let i = 0; i < 100 && !H.frame(OLP); i++) await sleep(50); const x = H.frame(OLP); await x.waitForSelector('#ov2.open .dlg, #ov2 .dlg', {timeout:20000}); await shot('overleaf-sync-error-dialog', '"Overleaf sync did not work" dialog (stand-in error)', {wait:600}); delete H.override['ol:sync']; });
    H.overleafSession = false; await H.handlers.get('ol:tokenClear')({});
  },
  // every UI style: the resolved colour variables of theme.css and of the editor schemes
  async tokens(){
    await H.launch({settings:SET()});
    const t = await H.page.evaluate(async () => {
      const css = await (await fetch('theme.css')).text(), names = [...new Set([...css.matchAll(/(--[\w-]+)\s*:/g)].map(m => m[1]))], out = {styles:{}, editorSchemes:CortexTheme.EDITOR, styleList:CortexTheme.STYLES};
      const p = document.body.appendChild(document.createElement('div'));
      for (const mode of ['dark', 'light']) for (const [id] of CortexTheme.STYLES[mode]) { CortexTheme.apply({theme:mode, uiDark:id, uiLight:id, edScheme:'cortex'}, document.documentElement, true); const o = {}; for (const n of [...names, '--edbg', '--edfs']) { const raw = getComputedStyle(document.documentElement).getPropertyValue(n).trim(); if (!raw) continue; p.style.color = ''; p.style.color = `var(${n})`; const c = CSS.supports('color', raw) ? getComputedStyle(p).color : null; o[n] = c || raw; } out.styles[mode + '/' + id] = o; }
      p.remove(); return out; });
    fs.writeFileSync(path.join(OUT, 'tokens.json'), JSON.stringify(t, null, 1));
  }
};

(async () => {
  const pick = process.argv.slice(2), run = pick.length ? pick : Object.keys(G);
  prepare(); const o = await overleaf(); process.env.CORTEX_OVERLEAF_WEB = o.site; process.env.CORTEX_OVERLEAF_BASE = 'file://' + o.REM;
  await H.start();
  H.override['net:online'] = () => true;
  H.override['upd:state'] = H.override['upd:check'] = () => ({state:'latest', version:'2.0.3', current:'2.0.3', percent:0, unsupported:null});      // like the installed Windows app
  for (const g of run) { console.log(g); await part(g, G[g]); }
  await H.stop();
  MENUS._about = {roles:'Electron fills in the text of role entries: cut = "Cut" Ctrl+X, copy = "Copy" Ctrl+C, paste = "Paste" Ctrl+V, selectAll = "Select All" Ctrl+A', linux:'Recorded on Linux. On Windows "Show in file manager" reads "Show in Explorer" and "New terminal (shell)" reads "New terminal (cmd)".', accelerator:'CmdOrCtrl = Ctrl on Windows', fields:'Input fields, selects and dialogs have no context menu'};
  fs.writeFileSync(path.join(OUT, '.index.json'), JSON.stringify(INDEX, null, 1));
  fs.writeFileSync(path.join(OUT, 'menus.json'), JSON.stringify(MENUS, null, 1));
  fs.writeFileSync(path.join(OUT, 'styles.json'), JSON.stringify(STYLES, null, 1));
  const files = Object.keys(INDEX).filter(f => fs.existsSync(path.join(OUT, f))).sort();
  fs.writeFileSync(path.join(OUT, 'INDEX.md'), '# Reference: Cortex 2.0.3 (Electron app, run in Chromium on Linux)\n\n1440x900 at scale 1 unless the name says otherwise (@2x = scale 2). Fonts Inter and JetBrains Mono are the bundled ones; symbols such as ✳ ✕ come from a Linux font.\n\n' + files.map(f => `- ${f} — ${INDEX[f]}`).join('\n') + '\n- menus.json — templates of all native menus that were opened\n- styles.json — computed styles and boxes [left, top, width, height] of the main elements, per view\n- tokens.json — colour variables of every UI style, editor colour schemes\n');
  console.log('\nfailed:', FAIL.length ? '\n  ' + FAIL.join('\n  ') : 'none'); console.log('page errors:', [...new Set(H.errors)].slice(0, 12));
  process.exit(0);
})();
