// Cortex – panes as tabs (#40) and the Claude terminal as default (#39) in the real app (development only).
//   node tests/e2e-panes.js [outdir]      screenshots go to outdir; exits 1 when a check fails
'use strict';
const path = require('path'), fs = require('fs'), {setup} = require('./e2e-app.js');
const OUT = process.argv[2] && path.resolve(process.argv[2]); if (OUT) fs.mkdirSync(OUT, {recursive:true});
let failed = 0; const check = (ok, what) => { console.log(ok ? '  ok  ' : '  FAIL', what); if (!ok) failed++; };
// run inside an async function, so names never clash with the shell's
const LIB = `(async () => {
const vis = (x, s) => { const e = x.d.querySelector(s); return !!e && e.getClientRects().length > 0; };
const strip = (x, p) => [...x.d.querySelectorAll('.ptabs')].map(s => [...s.children].map(t => t.dataset.pgt + (t.classList.contains('on') ? '*' : '')).join()).join('|');
function drag(x, p, target, zone){
  const ev = (el, t) => el.dispatchEvent(new x.W.DragEvent(t, {bubbles:true, cancelable:true, dataTransfer:dt}));
  const dt = new x.W.DataTransfer(), src = [...x.d.querySelectorAll('[data-pane-drag="' + p + '"]')].find(e => e.getClientRects().length);
  ev(src, 'dragstart'); const z = x.d.querySelector('.dropov[data-for="' + target + '"] [data-z="' + zone + '"]'), on = z.getClientRects().length > 0;
  if (on) { ev(z, 'dragover'); ev(z, 'drop'); } else x.d.dispatchEvent(new x.W.KeyboardEvent('keydown', {key:'Escape', bubbles:true}));
  return on;
}
const key = (x, k, o = {}) => (x.d.activeElement || x.d.body).dispatchEvent(new x.W.KeyboardEvent('keydown', {key:k, ctrlKey:true, bubbles:true, cancelable:true, ...o}));
const pick = async (x, label) => { key(x, 'Tab'); const L = [...x.d.querySelectorAll('#iswov .swit')], e = L.find(i => i.textContent.includes(label)); const names = L.map(i => i.textContent.trim()); if (e) e.dispatchEvent(new x.W.PointerEvent('pointerdown', {bubbles:true, cancelable:true})); else x.C.iswEnd(false); await sleep(350); return names; };
`;
const RUN1 = LIB + `
  const x = await ready(), C = x.C, r = {};
  r.noStrip = strip(x);
  // #39
  key(x, 'j'); await until(() => C.CP.tabs[0] && C.CP.tabs[0].id); await sleep(400);
  r.term = vis(x, '#cpTerm') && !vis(x, '#cpChat') && !vis(x, '#cpIn'); r.oneTerm = C.CP.tabs.length; r.kind = C.CP.act.kind;
  r.termFocus = !!x.d.activeElement.closest('#cpTermBody');
  x.d.querySelector('#cpTermBtn').click(); await sleep(200); r.chat = vis(x, '#cpChat'); x.d.querySelector('#cpTermBtn').click(); await sleep(200); r.back = vis(x, '#cpTerm');
  const pty = C.CP.act.id, seen = () => { const b = C.CP.act.term.buffer.active; let t = ''; for (let i = 0; i < b.length; i++) t += b.getLine(i).translateToString(true); return t; };
  // files dropped on the terminal arrive as paths, "Fix with Claude" sends its prompt there
  { const dt = new x.W.DataTransfer(); dt.setData('text/x-cortex-file', 'chapters/intro.tex'); x.d.querySelector('#claude').dispatchEvent(new x.W.DragEvent('drop', {bubbles:true, cancelable:true, dataTransfer:dt})); }
  await sleep(700); r.dropPath = /chapters.intro\\.tex/.test(seen());
  C.st.issues = [{type:'error', msg:'Undefined control sequence', file:'main.tex', line:3}]; x.d.querySelector('#cpFix').click(); await sleep(1500);
  r.fix = /Undefined control sequence/.test(seen()) && C.CP.act.id === pty && vis(x, '#cpTerm');
  // Review in Ctrl+Tab without ever opening it
  r.names = await pick(x, 'Review'); r.rvOpened = vis(x, '#rv'); r.lastKeyRv = x.d.querySelector('#rv').classList.contains('act');
  // merge Review into the file panel
  r.drop1 = drag(x, 'rv', 'side', 'tab'); await sleep(300); r.s1 = strip(x); r.rvFront = vis(x, '#rv') && !vis(x, '#tree');
  key(x, 'b'); await sleep(200); r.folded = !vis(x, '#rv') && !vis(x, '#tree') && !vis(x, '.ptabs');
  key(x, 'b'); await sleep(200); r.unfolded = vis(x, '#rv') && strip(x) === r.s1;
  key(x, 'b'); await sleep(200); await pick(x, 'Review'); r.unfoldBySwitch = vis(x, '#rv');
  x.d.querySelector('[data-pgt=side]').click(); await sleep(200); r.tree = vis(x, '#tree') && !vis(x, '#rv');
  key(x, 'R', {shiftKey:true}); await sleep(200); r.rvShortcutFront = vis(x, '#rv');
  key(x, 'R', {shiftKey:true}); await sleep(200); r.rvClosed = !vis(x, '#rv') && vis(x, '#tree') && strip(x) === '';
  key(x, 'R', {shiftKey:true}); await sleep(200); r.rvAgain = strip(x);
  // merge Claude into the PDF viewer
  r.drop2 = drag(x, 'cl', 'pv', 'tab'); await sleep(400); r.s2 = strip(x);
  const pl = await pick(x, 'PDF built'); r.pdfFront = vis(x, '#pvbar') && !vis(x, '#cpTerm'); r.alive = C.CP.act.id === pty; r.pvbar = x.d.querySelector('#pvbar').clientHeight >= 30;
  key(x, 'j'); await sleep(300); r.clFront = vis(x, '#cpTerm') && C.CP.act.id === pty && C.CP.tabs.length === 1;
  // the editor is never part of it
  r.edTab = drag(x, 'cl', 'ed', 'tab');
  // out of its own area again, and back
  r.out = drag(x, 'cl', 'cl', 'bottom'); await sleep(300); r.s3 = strip(x); r.both = vis(x, '#pvbar') && vis(x, '#cpTerm');
  drag(x, 'cl', 'pv', 'tab'); await sleep(300);
  // all four in one area, peek from the window edge
  drag(x, 'pv', 'rv', 'tab'); await sleep(200); drag(x, 'cl', 'pv', 'tab'); await sleep(200); r.four = strip(x);
  key(x, 'b'); await sleep(200); x.d.querySelector('#sidez').dispatchEvent(new x.W.MouseEvent('mouseenter')); await sleep(400);
  r.peek = vis(x, '.pgrp.peek .ptabs') && x.d.querySelector('.pgrp.peek').getBoundingClientRect().left === 0;
  key(x, 'b'); await sleep(400); r.peekOff = !x.d.querySelector('.peek') && vis(x, '.ptabs');
  // editor as PDF target still works from inside an area
  x.d.querySelector('[data-pgt=pv]').click(); await sleep(150); r.pdfEd = drag(x, 'pv', 'ed', 'tab'); await sleep(300); r.pdfInEd = vis(x, '#edpane #pvbar'); r.s4 = strip(x);
  C.setDock(false); await sleep(200);
  x.d.querySelector('#layBtn').click(); await sleep(300); r.reset = strip(x);
  C.rvToggle(true); await sleep(200); drag(x, 'rv', 'side', 'tab'); await sleep(150); drag(x, 'cl', 'pv', 'tab'); await sleep(200);
  x.d.querySelector('[data-pgt=side]').click(); await sleep(150); x.d.querySelector('[data-pgt=rv]').click(); x.d.querySelector('[data-pgt=pv]').click();
  r.final = strip(x); await sleep(900); return r;
})()`;
const RUN2 = LIB + ` const x = await ready(), r = {}; await sleep(1200); r.final = strip(x); r.terms = x.C.CP.tabs.length;
  x.d.querySelector('[data-pgt=cl]').click(); await until(() => x.C.CP.tabs[0] && x.C.CP.tabs[0].id); r.started = x.C.CP.tabs.length; await sleep(700);
  return r; })()`;
// layouts saved by older versions
const RUN3 = LIB + ` const x = await ready(), r = {}; r.strip = strip(x); r.panes = ['#tree', '#hl', '#pvbar'].map(s => vis(x, s)).join(); r.k = x.C.LAY().tree.k.join(); return r; })()`;
(async () => {
  const a = await setup(), eq = (r, o) => { for (const [k, v] of Object.entries(o)) check(r[k] === v, `${k}: ${JSON.stringify(r[k])}`); };
  console.log('Run 1'); const r = await a.run(RUN1, {shot:OUT && path.join(OUT, 'panes-dark.png'), settings:{theme:'dark'}});
  if (r.error) { console.log(r); failed++; } else {
    eq(r, {noStrip:'', term:true, oneTerm:1, kind:'claude', termFocus:true, chat:true, back:true, dropPath:true, fix:true, rvOpened:true, lastKeyRv:true, drop1:true, s1:'side,rv*', rvFront:true, folded:true, unfolded:true, unfoldBySwitch:true, tree:true, rvShortcutFront:true, rvClosed:true, rvAgain:'side,rv*', drop2:true, pdfFront:true, pvbar:true, alive:true, clFront:true, edTab:false, out:true, s3:'side,rv*', both:true, peek:true, peekOff:true, pdfEd:true, pdfInEd:true, reset:''});
    check(/pv,cl\*/.test(r.s2), 's2 ' + r.s2); check(r.four.split(',').length === 4, 'four ' + r.four); check(!/pv/.test(r.s4), 's4 ' + r.s4); check(r.names.some(n => /Review/.test(n)), 'Review in the switcher');
  }
  console.log('Run 2 – restart'); const r2 = await a.run(RUN2, {shot:OUT && path.join(OUT, 'panes-light.png'), settings:{theme:'light'}}); if (r2.error) console.log(r2);
  eq(r2, {final:r.final, terms:0, started:1});
  console.log('Run 3 – old saved layout'); const r3 = await a.run(RUN3, {settings:{claudeOpen:false, layouts:{[a.PROJ]:{sw:220, pw:45, order:['side', 'ed', 'pv', 'cl']}}}}); if (r3.error) console.log(r3);
  eq(r3, {strip:'', panes:'true,true,true'});
  const errs = [...r.log, ...r2.log, ...r3.log].filter(l => !/Security Warning|willReadFrequently|Autofill/.test(l)); check(!errs.length, 'no page errors ' + errs.slice(0, 4).join(' '));
  a.close(); console.log(failed ? failed + ' FAILED' : 'all ok'); process.exit(failed ? 1 : 0);
})();
