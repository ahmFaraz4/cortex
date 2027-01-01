// Cortex – changes by Claude Code or another program show at once and stay marked until clicked (development only):
//   node tests/e2e-extern.js [shot.png]
'use strict';
const {setup} = require('./e2e-app.js');
let failed = 0; const check = (ok, what) => { console.log(ok ? '  ok  ' : '  FAIL', what); if (!ok) failed++; };
let big = ''; for (let i = 0; i < 400; i++) big += `Zeile ${i} mit etwas Text.\n`;
const SCRIPT = `(async () => {
  const {C, W, d, ta} = await ready(), r = {}, D = await window.claude.use('desktop'), p = n => PROJ + '/' + n;
  const marks = k => [...(W.CSS.highlights.get(k || 'ext') || [])].map(x => x.toString()), toastT = () => (document.querySelector('.cards')?.textContent || '');
  const click = i => { const el = C.lineEl(i); el.scrollIntoView({block:'center'}); const q = el.getBoundingClientRect(), o = {clientX:q.left + 90, clientY:q.top + 8, button:0, detail:1, bubbles:true, cancelable:true}; for (const t of ['mousedown', 'mouseup', 'click']) el.dispatchEvent(new W.MouseEvent(t, o)); };
  await C.openFile('chapters/big.tex'); await sleep(4500); r.none = marks().length;
  const L = ta.value.split('\\n'); L[3] = 'Zeile 3 mit neuem Text.'; L.splice(6, 0, 'Ganz neue Zeile.'); L.splice(10, 1); const want = L.join('\\n');
  let t = performance.now(); await D.fs.writeFile(p('chapters/big.tex'), want, 'utf8'); await until(() => ta.value === want, 6000).catch(() => {}); r.ms = Math.round(performance.now() - t); await sleep(200);
  r.shown = ta.value === want; r.marks = marks(); r.del = marks('extd'); r.toast = toastT();
  click(20); await sleep(100); r.afterElsewhere = marks().length;
  ta.focus(); ta.setSelectionRange(0, 0); d.execCommand('insertText', false, 'Neu\\n'); await sleep(200); r.moved = marks();
  await W.cortexFlush(); r.disk = (await D.fs.readFile(p('chapters/big.tex'), 'utf8')) === 'Neu\\n' + want; await sleep(2500); r.ownSave = marks().length;
  if (SHOT) return r;
  click(4); await sleep(100); r.click1 = marks(); click(7); await sleep(100); r.click2 = marks().length; r.delStill = marks('extd').length; click(11); await sleep(100); r.delGone = marks('extd').length;
  // a chapter that is not open
  const o = await D.fs.readFile(p('chapters/zwei.tex'), 'utf8'); await D.fs.writeFile(p('chapters/zwei.tex'), o.replace('alt', 'frisch'), 'utf8'); await sleep(5000); r.toast2 = toastT();
  await C.openFile('chapters/zwei.tex'); await sleep(300); r.closedMarks = marks(); await C.openFile('chapters/big.tex'); await sleep(200); r.other = marks().length;
  await C.openFile('chapters/zwei.tex'); await sleep(200); r.back = marks().length;
  return r;
})()`;
(async () => {
  const shot = process.argv[2], a = await setup({'chapters/big.tex':big, 'chapters/zwei.tex':'Erste Zeile.\nDas ist alt hier.\n'});
  const r = await a.run(SCRIPT.replace('SHOT', shot ? 'true' : 'false'), {settings:{theme:'dark'}, timeout:75000, shot}); if (r.error) console.log(r);
  check(r.none === 0, 'no marks at the start'); check(r.shown && r.ms < 4000, 'shown without typing after ' + r.ms + ' ms');
  check(JSON.stringify(r.marks) === '["neuem","Ganz neue Zeile."]', 'changed words and new lines are marked: ' + JSON.stringify(r.marks)); check(r.del?.length === 1, 'deleted line leaves a mark: ' + r.del);
  check(/changed big\.tex \(line 4\)/.test(r.toast), 'message: ' + r.toast); check(r.afterElsewhere === 2, 'a click elsewhere keeps them');
  check(JSON.stringify(r.moved) === JSON.stringify(r.marks), 'they move with your typing: ' + JSON.stringify(r.moved)); check(r.disk, 'nothing of it is in the file'); check(r.ownSave === 2, 'own saves are not marked');
  if (!shot) {
    check(JSON.stringify(r.click1) === '["Ganz neue Zeile."]', 'a click removes that mark only: ' + JSON.stringify(r.click1)); check(r.click2 === 0 && r.delStill === 1 && r.delGone === 0, 'the others go one by one');
    check(/changed zwei\.tex/.test(r.toast2), 'closed file: ' + r.toast2); check(JSON.stringify(r.closedMarks) === '["frisch"]', 'marked when opened: ' + JSON.stringify(r.closedMarks)); check(r.other === 0 && r.back === 1, 'marks belong to their file');
  }
  a.close(); console.log(failed ? failed + ' FAILED' : 'all ok'); process.exit(failed ? 1 : 0);
})();
