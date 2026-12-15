// Cortex – side by side with one toolbar and one file panel (#42) in the real app (development only).
//   node tests/e2e-split.js [outdir]
'use strict';
const path = require('path'), fs = require('fs'), {setup} = require('./e2e-app.js');
const OUT = process.argv[2] && path.resolve(process.argv[2]); if (OUT) fs.mkdirSync(OUT, {recursive:true});
let failed = 0; const check = (ok, what) => { console.log(ok ? '  ok  ' : '  FAIL', what); if (!ok) failed++; };
const PRE = `(async () => {
  const a = await ready(PROJ), b = await ready(PROJ.replace(/Fake$/, 'Zwei')), r = {}, SH = window.CortexShell; b.C.CP.claudePath = a.C.CP.claudePath;
  const L = SH.tabList(), id = x => L.find(t => t.dir === x.C.st.dir).id, fr = x => x.W.frameElement, W = innerWidth, H = innerHeight;
  // what the mouse would hit at a point of the window: which project, and which part of it
  const hit = (px, py) => { const f = document.elementFromPoint(px, py); const x = [a, b].find(q => fr(q) === f); if (!x) return (f && (f.id || f.tagName)) || 'none'; const e = x.d.elementFromPoint(px, py); return (x === a ? 'a:' : 'b:') + (e?.closest('#top') ? 'top' : e?.closest('#side') ? 'side' : e?.closest('#rv') ? 'rv' : e?.closest('#edpane') ? 'ed' : e?.closest('#claude') ? 'cl' : e?.closest('#ov') ? 'dlg' : e?.id || e?.tagName); };
  const press = (x, s) => x.d.querySelector(s).dispatchEvent(new x.W.PointerEvent('pointerdown', {bubbles:true, cancelable:true}));
  const map = () => [hit(W * .5, 20), hit(60, 300), hit(W * .4, 300), hit(W * .8, 300)].join(' ');
  const key = (x, k, o = {}) => (x.d.activeElement || x.d.body).dispatchEvent(new x.W.KeyboardEvent('keydown', {key:k, ctrlKey:true, bubbles:true, cancelable:true, ...o}));
`;
const RUN = PRE + `
  SH.setSplit([id(a), id(b)]); await sleep(700);
  r.left = map(); press(b, '#edscroll'); await sleep(250); r.right = map();
  r.treeB = b.d.querySelector('#tree').textContent.includes('zwei.tex'); r.stripB = b.d.querySelectorAll('#ptabs .pt').length; r.onB = b.d.querySelector('#ptabs .pt.on').dataset.id === id(b);
  key(b, 'b'); await sleep(400); r.folded = map(); press(a, '#edscroll'); await sleep(250); r.foldedA = map();
  key(a, 'b'); await sleep(400); r.unfolded = map(); press(b, '#edscroll'); await sleep(250); r.unfoldedB = map();
  // widths: the editors fill their halves, the toolbar the window
  r.bar = [b.d.querySelector('#top').getBoundingClientRect().width, W].join(); const ea = a.d.querySelector('#edpane').getBoundingClientRect(), eb = b.d.querySelector('#edpane').getBoundingClientRect();
  r.halves = ea.right <= eb.left + 1 && ea.width > 250 && eb.width > 250 && Math.abs(eb.right - W) < 2;
  // settings open over the whole window
  key(b, ','); await sleep(700); r.dlg = b.d.querySelector('#ov').classList.contains('open') ? hit(60, H * .5) + ' ' + hit(W * .4, H * .9) : 'host'; b.d.querySelector('#ov #sC')?.click(); await sleep(600); r.dlgGone = map();
  // a dialog of the left project while the right one is active
  a.d.querySelector('#ov').classList.add('open'); await sleep(250); r.dlgA = hit(W * .8, 300); a.d.querySelector('#ov').classList.remove('open'); await sleep(300); r.afterDlg = map();
  b.ta.focus(); press(b, '#edscroll'); await sleep(200); r.typed = (b.d.execCommand('insertText', false, 'x'), b.ta.value.startsWith('x') || b.ta.value.includes('x')); await sleep(300);
  const cr = b.d.querySelector('#caret').getBoundingClientRect(); r.caretIn = cr.left >= eb.left && cr.left < eb.right;
  await sleep(600);
  if (!SINGLE) return r;
  SH.setSplit(null); SH.activate(id(a)); await sleep(600); r.single = [hit(W * .5, 20), hit(60, 300), hit(W * .4, 300)].join(' '); r.full = Math.round(a.d.querySelector('#wrap').getBoundingClientRect().width) === W && !fr(a).style.clipPath; r.noSlot = !a.d.querySelector('.sslot');
  SH.activate(id(b)); await sleep(400); r.singleB = hit(60, 300); return r;
})()`;
(async () => {
  const e = await setup(); const z = e.PROJ.replace(/Fake$/, 'Zwei'); fs.mkdirSync(z); fs.writeFileSync(path.join(z, 'main.tex'), '\\documentclass{article}\n\\begin{document}\nZweites Projekt.\n\\input{zwei}\n\\end{document}\n'); fs.writeFileSync(path.join(z, 'zwei.tex'), 'Text\n');
  const r = await e.run(RUN.replace('!SINGLE', 'false'), {settings:{theme:'dark'}}); if (r.error) console.log(r);
  for (const [k, v] of Object.entries({left:'a:top a:side a:ed b:ed', right:'b:top b:side a:ed b:ed', treeB:true, stripB:2, onB:true, folded:'b:top a:ed a:ed b:ed', foldedA:'a:top a:ed a:ed b:ed', unfolded:'a:top a:side a:ed b:ed', unfoldedB:'b:top b:side a:ed b:ed', halves:true, dlg:'b:dlg b:dlg', dlgGone:'b:top b:side a:ed b:ed', dlgA:'a:dlg', afterDlg:'a:top a:side a:ed b:ed', typed:true, caretIn:true, single:'a:top a:side a:ed', full:true, noSlot:true, singleB:'b:side'})) check(r[k] === v, k + ': ' + JSON.stringify(r[k]));
  if (OUT) { for (const t of ['dark', 'light']) await e.run(RUN.replace('!SINGLE', 'true'), {settings:{theme:t}, shot:path.join(OUT, 'split-' + t + '.png')}); }
  check(Math.abs(r.bar.split(',')[0] - r.bar.split(',')[1]) < 1.5, 'toolbar fills the window: ' + r.bar);
  const errs = (r.log || []).filter(l => !/Security Warning|willReadFrequently/.test(l)); check(!errs.length, 'no page errors ' + errs.slice(0, 4).join(' '));
  e.close(); console.log(failed ? failed + ' FAILED' : 'all ok'); process.exit(failed ? 1 : 0);
})();
