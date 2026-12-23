// Runs the language code of the OLD app (index.html, headless in jsdom) and stores its answers for the Rust tests.
// Run: NODE_PATH=<folder with jsdom> node tools/golden.js   → testdata/golden.json
const {JSDOM} = require('jsdom'), fs = require('fs'), fsp = require('fs/promises'), path = require('path'), os = require('os');
const APP = path.resolve(__dirname, '../../../..'), DATA = path.join(__dirname, '../testdata');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'rc-golden-')), P = HOME + '/project';
fs.cpSync(DATA + '/project', P, {recursive:true}); fs.renameSync(P + '/buildx', P + '/build');
const ex = p => p.startsWith('~') ? HOME + p.slice(1) : p;
const desktop = {
  install:{state:async () => 'installed'}, permissions:{state:async () => 'granted', request:async () => ({}), manage:async () => {}},
  window:{setOptions:async () => ({}), print:async () => true}, Menu:{setApplicationMenu:async () => {}, popup:async () => {}}, app:{dock:{setIcon:async () => ({written:true})}},
  os:{platform:async () => 'linux', homedir:async () => HOME}, shell:{showItemInFolder:async () => {}, openPath:async () => {}, trashItem:async () => {}},
  fs:{ readFile:async (p, enc) => enc ? fsp.readFile(ex(p), enc === 'base64' ? 'base64' : 'utf8') : new Uint8Array(await fsp.readFile(ex(p))), writeFile:async () => {},
    readdir:async p => (await fsp.readdir(ex(p), {withFileTypes:true})).map(e => ({name:e.name, isFile:e.isFile(), isDirectory:e.isDirectory(), isSymbolicLink:e.isSymbolicLink()})),
    stat:async p => { const s = await fsp.stat(ex(p)); return {size:s.size, mtimeMs:s.mtimeMs, isFile:s.isFile(), isDirectory:s.isDirectory()}; },
    exists:async p => fs.existsSync(ex(p)), copyFile:async () => {}, mkdir:async () => {}, rm:async () => {}, rename:async () => {} },
  childProcess:{spawn:() => ({stdout:{on(){}}, stderr:{on(){}}, on:(e, f) => e === 'close' && setTimeout(() => f(1), 0), kill:async () => {}, write:async () => {}, end:async () => {}})},
};
const html = fs.readFileSync(APP + '/index.html', 'utf8').replace('<script src="uitheme.js"></script>', () => '<script>' + fs.readFileSync(APP + '/uitheme.js', 'utf8') + '</script>').replace('<script src="review.js"></script>', () => '<script>' + fs.readFileSync(APP + '/review.js', 'utf8') + '</script>').replace(/<script src=[^>]*><\/script>/g, '').replace('boot();\n}', 'boot(); window.__ev = s => eval(s);\n}');
const dom = new JSDOM(html, {runScripts:'dangerously', pretendToBeVisual:true, url:'https://example.test/', beforeParse(w){
  w.claude = {use:async n => n === 'desktop' ? desktop : null};
  w.fetch = async u => { const f = APP + '/' + u; return {ok:fs.existsSync(f), text:async () => fs.readFileSync(f, 'utf8')}; };
  w.ResizeObserver = class { observe(){} }; w.document.execCommand = () => false; w.HTMLCanvasElement.prototype.getContext = () => null; w.HTMLCanvasElement.prototype.toDataURL = () => 'data:image/png;base64,';
  w.Range.prototype.getClientRects = () => [{left:100, top:100, bottom:120, height:20}]; w.Range.prototype.getBoundingClientRect = () => ({left:100, top:100, bottom:120, height:20});
  w.requestAnimationFrame = f => setTimeout(f, 0); w.Element.prototype.scrollIntoView = () => {};
}});
const w = dom.window, sleep = ms => new Promise(r => setTimeout(r, ms));
const b8 = (t, i) => Buffer.byteLength(t.slice(0, i));                       // UTF-16 index → bytes
let seed = 12345; const rnd = n => { seed = (seed * 1103515245 + 12345) % 2147483648; return Math.floor(seed / 65536) % n; };
const mutate = s => { const i = rnd(s.length), c = 'abcdefghijklmnopqrstuvwxyzäöüß'[rnd(30)]; return [s.slice(0, i) + s.slice(i + 1), s.slice(0, i) + c + s.slice(i), s.slice(0, i) + c + s.slice(i + 1), i + 1 < s.length ? s.slice(0, i) + s[i + 1] + s[i] + s.slice(i + 2) : s + c][rnd(4)]; };
const HAND = 'Bestrahlungsplanungssystem STrahlung STudy THe fuer ueber Groesse strahlung messung Ergebniss Strahlungg recieve teh Dosimetire Ionisationskamer Ionisationskammer ABC mm der dei udn nciht wiederspiegeln Strasse strasse dass daß Mass Masse iPhone GmbH studies tried making maked running cars glass glasss boxes Photonenspektrometeraufbau Linearbeschleunigers Linearbeschleuniger Kernspintomographie Abhängigkeit abhängigkeit Quantenmechanik quantenmechanik heute Heute gestern ist ISt Äpfel ÄPfel äpfel ÜBerraschung Einflussgroesse Energiedosisleistung Energiedosisleistnug Energiedosisleisttung Teilchenbeschleunigeranlage a ab abc ss sss ung ungen Lösungen lösungen loesungen Loesung Haeufigkeit aktuell Aktuell neue neuen Steuerung Mauer mauer bauen Quelle quelle quer Frequenz frequenz absorbtion Absorbtion Standart standart vorraus Vorraussetzung Addresse addresse adress seperate definately occured untill wich becuase thier langauge Referenz'.split(' ');
const G = {words:{}, spell:[], auto:[], skip:[], complete:[], accept:[], hover:[], cards:[], index:null, envs:[], chunks:[], validate:[]};

(async () => {
  while (!w.__ev) await sleep(20);
  const ev = s => w.__ev(s); await sleep(800);
  w.__G = {}; const E = ev, set = (t, pos, cur = 'main.tex') => { w.__G.t = t; w.__G.p = pos; w.__G.f = cur; E('st.cur = __G.f; st.bufs = {[__G.f]:{kind:"text", text:__G.t, saved:__G.t}}; ta.value = __G.t; ta.setSelectionRange(__G.p, __G.p)'); };
  E('schedulePaint = () => {}; markCur = () => {}; renderTabs = () => {}; scheduleOutline = scheduleScan2 = () => {}; onInput = () => { st.bufs[st.cur].text = ta.value; }; acRender = () => {}');
  E('Object.assign(S, {ac:true, words:true, autocorrect:true, nouns:true, spell:true, dictLang:"auto"})');
  // ---- words, empty project
  const D = f => fs.readFileSync(APP + '/dict/' + f, 'utf8').split('\n').filter(x => x.length >= 3);
  for (const lang of ['de', 'en']) {
    await E(`loadDict('${lang}')`); E('PW.clear(); UD.clear(); KC.clear(); UD.add("eigenwort"); UD.add("sonderfall")');
    const list = [...HAND, 'eigenwort', 'Eigenwort', 'eigenwrt', 'Sonderfal'], top = D(lang + '.txt'), st = D(lang + '_stems.txt');
    for (let i = 0; i < 260; i++) { const a = top[rnd(i % 2 ? 3000 : top.length)], b = st[rnd(st.length)], c = i % 3 ? a : b; list.push(c, mutate(c)); if (i % 4 === 0) list.push(c[0].toUpperCase() + c.slice(1), mutate(c[0].toUpperCase() + c.slice(1)), b + a, st[rnd(st.length)] + (lang === 'de' ? 's' : '') + b.toLowerCase()); }
    G.words[lang] = [...new Set(list)].filter(x => /^[A-Za-zÄÖÜäöüß]+$/.test(x)).map(x => { w.__G.w = x; return [x, E('known(__G.w)'), E('correction(__G.w)'), E('caseFix(__G.w)'), x.length > 2 && !E('known(__G.w)') ? E('suggestions(__G.w)') : null]; });
  }
  // ---- spelling of lines (German, empty project)
  await E("loadDict('de')"); E('KC.clear(); KC.clear()');
  const LINES = ['Die STrahlung ist wichtg und die dosimetrie auch.', '\\section{Einleitng in die Strahlung} Text \\label{sec:einleitng}', 'Ein \\textbf{fettes Wrot} und \\emph{kursivs} $x = falshc$ dann wietier', 'in \\[ falshc \\] weiter falshc', '% komentar falshc', 'Text 50\\% falshc % komentar', 'width = falshc wert', '  keyname=falshc', 'foo_barr abcc1 2abcc abcc: abcc@def http://abccd.de/xyzz .abccd abccd.', 'NASA camelCase iPhonne GmbH', '\\begin{figure}[htbbp] textt \\end{figure}', '\\includegraphics[width=2cmm]{bildd} textt', '\\item[abccd] textt \\hspace*{abccd} \\foo[abccd]{abccd}', 'a & bccd ~ cddde \\\\[2mmm] eeeffg', 'Straße~mit falshc{klammer falshc}', '\\"uber falshc \\ss abccd', 'x^falshc $x^falshc$ falshc', '$$falshc$$ falshc $a$b', '\\left[abccd] $\\left[abccd]$', '\\newcommand{\\abccd}[1]{textt} textt', '\\si{\\metter} \\SI{3}{metter} \\cite[siehe][abccd]{abccd} falshc', 'offen \\cite{abccd falshc', '\\caption[Kurzz]{Lang falshc} \\(abccd\\) falshc', 'Öfenn äpfel Äpfell', 'falshc', '\\title{Mein Titl} \\part*{Abschnit}', '\\textcolor{redd}{textt} \\enquote{falshc}', 'a\\_bccde f\\&gghh ijj\\#kll'];
  for (const l of LINES) for (const m of [false, true]) { w.__G.l = l; w.__G.m = m;
    for (const cc of [-1, ...(m ? [] : [l.length, l.indexOf('falshc') + 2])]) { w.__G.c = cc; const r = E('hiLine(__G.l, __G.m, __G.c)');
      const div = w.document.createElement('div'); div.innerHTML = r.h; if (div.textContent !== l) throw new Error(l);
      const sp = []; let off = 0; const walk = n => { if (n.nodeType === 3) { off += n.nodeValue.length; return; } const a = off; n.childNodes.forEach(walk); if (n.classList?.contains('spx')) sp.push([b8(l, a), b8(l, off), n.classList.contains('cas')]); }; walk(div);
      G.spell.push({l, m, c:cc < 0 ? null : b8(l, cc), sp, m2:r.m}); } }
  // ---- autocorrect + skipCtx
  for (const l of ['Das ist teh', 'Die STrahlung', 'Hier fuer', 'x\\fuer', '% fuer', '$fuer', '$a$ fuer', '\\(fuer', '\\(a\\) fuer', '\\label{fuer', '\\begin{itemze', '\\textbf{fuer', 'a-fuer', '3fuer', '/fuer', ' strahlung', 'Ergebniss', '\\cite[siehe]{fuer', '50\\% fuer', 'a \\$ fuer', '$$ fuer', 'nichts ', 'Wrot', 'ü fuer', '\\href{a}{fuer', '\\textcolor{red}{fuer', '\\[ x \\] fuer', '\\[ fuer']) {
    set('Vorher.\n' + l, 8 + l.length); E('lastAC = null; autocorrect()'); const L = E('lastAC'); G.auto.push({l, r:L ? {a:b8(l, L.start - 8), from:L.orig, text:E('ta.value').slice(8)} : null, skip:(w.__G.l = l, E('skipCtx(__G.l)'))}); }
  // ---- project
  E('st.proj = {name:"x"}; st.dir = ' + JSON.stringify(P) + '; st.main = "main.tex"; st.cfg = {}; UD.clear()');
  E('mathHtml = async (t, d) => "<m d=\\"" + (d ? 1 : 0) + "\\">" + esc(t) + "</m>"'); E('imgHtml0 = imgHtml');
  await E('refreshTree()'); await E('scanProject()'); await sleep(300);
  G.files = []; { const walk = l => l.forEach(n => n.dir ? walk(n.kids) : G.files.push(n.rel)); walk(E('st.tree')); }
  G.index = JSON.parse(E('JSON.stringify({LABELS, CITES, NEWCMDS, USED:[...USEDCMDS], ACROS, USERCOLORS, USERCOUNTERS, BIBFILES, TEXFILES, GPATHS, IMGRELS, IMGFILES, CITENUM:[...CITENUM], PW:[...PW], lang:st.docLang, macros:userMacros()})'));
  // ---- suggestions: text with ¦ = caret
  const base = fs.readFileSync(P + '/main.tex', 'utf8'), PRE = '\\documentclass{article}\n\\begin{document}\n', CTX = ['\\', '\\a', '\\al', '\\alpha', '\\se', '\\section', '\\ci', '\\frac', '\\fr', '\\in', '\\inc', '\\Dos', '\\d', '\\dd', '\\mess', '\\te', '\\text', '\\ref', '\\be', '\\begin', '\\x', '\\item', '\\sum', '\\le', '\\eq', '\\\\', '\\\\s', 'a\\\\\\se', '\\sti', '\\tilde', '\\section*', '\\zz', '\\mathr', '\\phi',
    '$\\', '$\\a', '$x + \\fr', '$\\se', '$\\Dos', '$\\te', '$\\ma', '\\(\\al', '\\[\\su', '$a$ \\al', '$$\\in', '\\begin{align}\n\\al', '\\begin{align}\nx\n\\end{align}\n\\al', '% $\n\\al', '\\$ \\al', '$a\n\n\\al', '\\begin{subequations} \\te',
    '\\begin{', '\\begin{f', '\\begin{fi', '\\begin{figure', '\\begin{a', '\\begin{e', '\\begin{F', '$\\begin{', '$\\begin{c', '\\[\\begin{p', '\\begin{zz', '\\begin{itemize}\n\\end{', '\\begin{itemize}\\begin{center}\n\\end{', '\\begin{itemize}\\begin{center}\n\\end{it', '\\begin{a}\\begin{b}\\end{a}\\end{', '\\end{',
    '\\cite{', '\\cite{m', '\\cite{knuth1984,', '\\cite{knuth1984, mu', '\\parencite[S.~3][]{al', '\\citeauthor*{2', '\\cite{zzz', '\\textcite{E', '\\ref{', '\\ref{e', '\\ref{fig', '\\eqref{', '\\cref{sec:einleitung,', 'siehe Abbildung~\\ref{', 'siehe Abb. \\ref{', 'in Tabelle \\ref{', 'Gleichung \\ref{', 'Listing~\\ref{', 'Kapitel \\ref{', 'Abschnitt~\\autoref{', '\\vref*{l', 'Tabelle \\ref{e', '\\ref{zzz',
    '\\ac{', '\\gls{p', '\\acrshort[x]{l', '\\ac{zz', '\\input{', '\\input{ch', '\\include{t', '\\includegraphics{', '\\includegraphics{k', '\\includegraphics[width=2cm]{au', '\\includegraphics{sub', '\\includegraphics{o', '\\includegraphics{main', '\\usepackage{', '\\usepackage{a', '\\usepackage[x]{amsmath, ti', '\\usepackage{amsmath,ti', '\\RequirePackage{tikz', '\\usepackage{float',
    '\\textcolor{', '\\textcolor{h', '\\color{gr', '\\color{red', '\\fcolorbox{red}{b', '\\setcounter{', '\\setcounter{v', '\\setcounter{sec', '\\si{', '\\si{\\', '\\si{\\kilo\\gr', '\\SI{3}{', '\\SI{3}{\\mi', '\\SI{3', '\\SI{', '\\hspace{', '\\hspace*{-', '\\setlength{\\par', '\\setlength{\\parindent}{', '\\documentclass[', '\\documentclass[a4paper,', '\\documentclass[a4', '\\documentclass[a4paper]{', '\\documentclass{scr', '\\pagestyle{f', '\\bibliographystyle{', '\\bibliography{', '\\addbibresource{', '\\addbibresource{r', '\\selectlanguage{', '\\lstinputlisting[', '\\lstinputlisting[lang', '\\lstinputlisting[language=', '\\lstinputlisting[language=P', '\\lstinputlisting[language=Python, num', '\\lstinputlisting[language=Python, numbers=', '\\lstinputlisting[caption=', '\\lstinputlisting{', '\\lstinputlisting[x=1]{co', '\\lstset{', '\\lstset{breaklines=', '\\usetikzlibrary{', '\\usetikzlibrary{calc,', '\\includegraphics[', '\\includegraphics[wi', '\\includegraphics[width=', '\\includegraphics[width=0.', '\\includegraphics[width=\\li', '\\includegraphics[width=2cm,', '\\includegraphics[clip', '\\geometry{', '\\geometry{margin=2cm,le', '\\hypersetup{link', '\\hypersetup{linkcolor=', '\\hypersetup{linkcolor=ha', '\\captionsetup{', '\\captionsetup{font=', '\\captionsetup{justification=c',
    '\\begin{figure}[', '\\begin{figure}[h', '\\begin{table*}[!', '\\begin{tabular}{', '\\begin{tabular}[', '\\begin{tabular}[t]{', '\\begin{tabular}{l', '\\begin{tabularx}{', '\\begin{tabularx}{\\linewidth}{', '\\begin{minipage}{', '\\begin{minipage}[', '\\begin{lstlisting}[', '\\begin{lstlisting}[language=C', '\\begin{multicols}{', '\\begin{wrapfigure}{', '\\begin{foo}[', '\\foo{', '\\foo[', '\\rule{1cm}{', '\\parbox{', '\\makebox[', '\\foreignlanguage{en', '\\lstset{language=Python,%',
    '\\label{', '\\label{se', '\\begin{figure}\n\\includegraphics{abc/Mein_Bild-3.png}\n\\label{', '\\begin{figure}\n\\caption{Der Aufbau für die Messung mit \\emph{Größe} am Gerät}\n\\label{', '\\begin{equation}\n\\label{', '\\section{Über die Größe von Äpfeln und Birnen}\nText\n\\label{', '\\chapter{Anhang}\n\\label{', '\\section{Einleitung}\\label{', '\\begin{table}\n\\caption{Ergebnisse}\n\\label{tab:', '\\begin{lstlisting}\n\\label{', '\\begin{align}\n\\label{e', '\\section{Einleitung}\\label{sec:einleitung-2',
    'Strah', 'strah', 'St', 'S', 'Kali', 'Die', 'Dosi', 'dosim', 'Photonenspek', 'xqzz', 'Ab', '$Strah', '% Strah', '\\label{Strah', '\\emph{Strah', 'x\\Strah', 'einge', 'ü', 'üb', 'Üb', 'Straße', 'Straß', 'Quantenmech', 'wissensch', '3Strah', 'the', 'Ergebnisse der Mess'];
  const run = (t, force, tag, more) => { const i = t.indexOf('¦'), txt = t.replace('¦', ''); set(txt, i, 'neu.tex'); w.__G.force = force; E('acForce = __G.force; AC = null; acPend = false; acSuppress = false; __G.r = null; { const c = acContext(); acForce = false; if (c && (c.kind === "word" || S.ac)) { const it = acItems(c); if (it.length) __G.r = {kind:c.kind, p:c.p, ctx:c, items:it}; } }');
    const r = w.__G.r; G.complete.push({tag, t, force, r:r && {kind:r.kind, p:r.p, items:r.items.map(x => [x.label, x.ins, x.d || '', x.num ? x.n : null, !!x.exact, !!x.more, !!x.wrap])}});
    if (r && more) for (const k of [...new Set([0, 1, r.items.length - 1])]) if (r.items[k]) { set(txt, i, 'neu.tex'); w.__G.k = k; E('AC = {ctx:__G.r.ctx, items:__G.r.items, sel:__G.k}; acPend = false; acAccept()'); const v = E('ta.value'), c = E('ta.selectionStart'); G.accept.push({t, tab:4, k, text:v.slice(0, c) + '¦' + v.slice(c), reopen:E('acPend')}); } };
  for (const c of CTX) { run(PRE + 'Text ' + c + '¦', false, 'project', true); run(PRE + '  ' + c + '¦} und\nweiter $x$', false, 'project', true); }
  for (const c of ['S', 'ü', 'Stra', 'z', '3a']) run(PRE + c + '¦', true, 'project', false);
  for (const c of ['Stra¦h', 'Stra¦.', '\\cite{k¦, web1}', '\\ref{¦,x}', '\\begin{fi¦ x', '\\alp¦ha', '\\ref{¦}']) run(PRE + c, false, 'project', true);
  E('S.words = false'); run(PRE + 'Strah¦', false, 'nowords'); E('S.words = true; S.ac = false'); run(PRE + 'Strah¦', false, 'noac'); run(PRE + '\\al¦', false, 'noac'); E('S.ac = true');
  // environments from the Insert menu
  for (const e of ['figure', 'table', 'equation', 'align', 'itemize', 'enumerate', 'minipage', 'frame', 'foo', 'tabular', 'columns']) for (const b of ['', '  ', '  Text ']) { set(b, b.length); w.__G.e = e; E('insertEnv(__G.e)'); G.envs.push([e, b, E('ta.value').slice(b.length), b8(E('ta.value').slice(b.length), E('ta.selectionStart') - b.length)]); }
  // ---- hover: every position of a few texts
  const thy = fs.readFileSync(P + '/chapters/theorie.tex', 'utf8'), H = {'main.tex':base, 'chapters/theorie.tex':thy, 'extra':'a $x$ b $$y$$ \\$ $z\n\nq$ r$ \\(a\\) \\[b\n c\\] % $x$ \\ref{a}\n\\ref{a,  b ,c} \\label{x} \\autocite[3][4]{k1,k2} \\includegraphics [width=1] {pic} $ $ \\begin{gather*} u \\label{l}\\\\ v \\end{gather*} \\begin{alignat}{2} a&b \\end{alignat}\nlabel=foo, xlabel=bar [label = {baz}] \\ref{} ü$ü$ü \\begin{math}m\\end{math} \\(offen'};
  E('IMGC.clear()'); const targets = new Map();
  for (const [f, t] of Object.entries(H)) { set(t, 0, f); const runs = []; let last = '\0';
    for (let i = 0; i <= t.length; i++) { w.__G.i = i; const g = E('hoverTarget(ta.value, __G.i)'); let r = null; if (g) { if (g.kind === 'math') { w.__G.g = g; r = ['math', E('prepMath(__G.g.r.tex, __G.g.r.env)'), !!g.r.display, b8(t, g.r.a), b8(t, g.r.b)]; } else { r = [g.kind, g.key]; targets.set(g.kind + ':' + g.key, [g.kind, g.key, f]); } }
      const k = JSON.stringify(r); if (k !== last) { runs.push([b8(t, i), r]); last = k; } }
    G.hover.push({f, t, runs}); }
  for (const k of ['sec:theorie', 'chap:anhang', 'tab:lang', 'eq-2', 'abb:falsch', 'lst:alt', 'nur:backup', 'lst:minted', 'eq:ab', 'sec:kommentar', 'gibtsnicht', 'fig:kurve', 'ende', 'lst:datei', 'sec:zusammen']) targets.set('ref:' + k, ['ref', k, 'main.tex']);
  for (const k of ['web1', 'leer2', 'Alpha2019', 'KNUTH1984', 'nix']) targets.set('cite:' + k, ['cite', k, 'main.tex']);
  for (const k of ['kurve-10', 'unten', 'logo.svg', 'nix.png', 'nix', 'figures/aufbau.png', 'Bild_1']) targets.set('img:' + k, ['img', k, 'main.tex']);
  // card HTML → the block structure of the Rust side
  const inl = n => { const out = [], put = (t, s) => { if (!t) return; const l = out[out.length - 1]; if (l && l[0] === 't' && l[2] === s) l[1] += t; else out.push(['t', t, s]); }; const go = (x, s) => { if (x.nodeType === 3) return put(x.nodeValue, s); const tag = x.tagName; if (tag === 'M') return out.push(['m', x.textContent]); const s2 = [...new Set([...s, ...(tag === 'B' ? 'b' : tag === 'I' ? 'i' : tag === 'CODE' ? 'c' : x.classList.contains('hvref') ? 'k' : '')])].sort().join(''); x.childNodes.forEach(y => go(y, s2)); }; n.childNodes.forEach(x => go(x, '')); return out; };
  const blocks = h => { const d = w.document.createElement('div'); d.innerHTML = h; return [...d.children].map(n => { const c = n.classList[0], t = n.textContent; switch (c) {
    case 'hvh': return ['head', n.querySelector('.hvk').textContent, n.querySelector('b').textContent, n.querySelector('.hvp')?.textContent || ''];
    case 'hvmath': return ['math', n.querySelector('m').textContent]; case 'hvimg': return ['img', n.getAttribute('data-p') || '?']; case 'hvcap': return ['cap', inl(n)]; case 'hvtitle': return ['title', inl(n)];
    case 'hvau': return ['au', t]; case 'hvm': return ['mut', t]; case 'hvf': return ['foot', t]; case 'hvtab': return ['tab', [...n.querySelectorAll('tr')].map(r => [...r.children].map(inl))];
    case 'hvcode': { const ls = n.innerHTML.split('\n').map(x => { const e = w.document.createElement('div'); e.innerHTML = x; const nr = e.firstChild.textContent; e.firstChild.remove(); return [nr, e.textContent]; }); return ['code', +ls[0][0], ls.map(x => x[1])]; }
    default: throw new Error('block ' + c + ' ' + h); } }); };
  // pictures: show which file was found instead of its content
  E('IMGC.clear(); readBytes = async p => { throw 0; }');
  const img = E('imgHtml0'); w.__G.img = async (ref, from) => { let found = ''; const ex0 = desktop.fs.exists; desktop.fs.exists = async p => { const r = await ex0(p); if (r) found = p; return r; }; w.__G.a = [ref, from]; let h = await E('imgHtml0(...__G.a)'); desktop.fs.exists = ex0; return found && !/no preview/.test(h) ? `<img class="hvimg" data-p="${path.relative(P, found)}">` : h; };
  E('imgHtml = __G.img');
  for (const [kind, key, f] of targets.values()) { set(H[f] || base, 0, f === 'extra' ? 'main.tex' : f); if (f === 'extra') set(base, 0, 'main.tex'); w.__G.k = key;
    const h = kind === 'img' ? `<div class="hvh"><span class="hvk">Image</span><b>${E('esc(__G.k)')}</b></div>` + await E('imgHtml(__G.k, st.cur)') : kind === 'cite' ? await E('citePreview(__G.k)') : await E('labelPreview(__G.k)');
    G.cards.push([kind, key, f === 'extra' ? 'main.tex' : f, blocks(h)]); }
  // ---- grammar: parts and re-anchoring
  const long = '\\begin{document}\n' + Array.from({length:60}, (_, i) => 'Absatz ' + i + ' über Größe. ' + 'Wörter sind hier. '.repeat(3 + i % 13)).join('\n\n') + '\n\\end{document} Rest';
  for (const t of [long, base, '\\textbf{} $x$', 'Kurz genug', 'x'.repeat(7000), 'ab\n\n' + '% nur Kommentar'.repeat(3)]) { w.__G.t = t; G.chunks.push([t, E('grChunks(__G.t)').map(c => [b8(t, c.off), Buffer.byteLength(c.text)])]); }
  for (const [t, L] of [['abc def abc def', [['def', 4], ['def', 7], ['def', 9], ['xyz', 3], ['abc', 0]]], ['ä'.repeat(3100) + 'def', [['def', 0], ['def', 200], ['ä', 5]]], ['def' + 'ü'.repeat(4000), [['def', 3000], ['def', 3001]]]]) { set(t, 0); w.__G.L = L.map(([find, a]) => ({find, a})); E('GR.files[st.cur] = __G.L; grValidate()'); G.validate.push([t, L.map(([f, a]) => [f, b8(t, a)]), w.__G.L.map(x => [x.find, b8(t, x.a)])]); }
  fs.writeFileSync(DATA + '/golden.json', JSON.stringify(G).replace(/\],\["/g, '],\n["').replace(/\},\{"/g, '},\n{"') + '\n');
  console.log(Object.entries(G).map(([k, v]) => k + ':' + (Array.isArray(v) ? v.length : Object.values(v).map(x => x?.length))).join('  ')); fs.rmSync(HOME, {recursive:true}); process.exit(0);
})().catch(e => { console.error(e); process.exit(1); });
