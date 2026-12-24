// Cortex – closing editor tabs never loses text (development only): node tests/e2e-close.js [appDir]
'use strict';
const path = require('path'), {setup} = require('./e2e-app.js');
let failed = 0; const check = (ok, what) => { console.log(ok ? '  ok  ' : '  FAIL', what); if (!ok) failed++; };
const SCRIPT = `(async () => {
  const {C, W, d, ta} = await ready(), r = {}, D = await window.claude.use('desktop'), read = f => D.fs.readFile(PROJ + '/' + f, 'utf8'), st = C.st;
  const type = (s, at = 0) => { ta.focus(); ta.setSelectionRange(at, at); d.execCommand('insertText', false, s); };
  const open = async (...l) => { for (const f of l) await C.openFile(f); await sleep(150); }, A = 'chapters/a.tex', B = 'chapters/b.tex', b0 = await read(B);
  await open(B, A); type('EINS '); C.closeTabs(B); type('ZWEI ', 5); await until(() => st.cur === B && ta.value.includes('Datei B'), 5000).catch(() => {}); await sleep(900);
  r.others = await read(A); r.keepDisk = (await read(B)) === b0; r.keepShown = ta.value === b0; r.open1 = st.open.join();
  await open(A); type('DREI '); C.closeTabs(null); await until(() => !st.cur, 5000).catch(() => {}); await sleep(700); r.all = await read(A); r.open2 = st.open.length;
  await open(B, A); type('VIER '); d.querySelector('#tabs .tab[data-rel="' + A + '"] [data-x]').click(); await until(() => st.cur === B, 5000).catch(() => {}); await sleep(700); r.x = await read(A); r.xKeep = (await read(B)) === b0; r.open3 = st.open.join();
  // the file cannot be saved: ask, never drop the text silently
  await open('weg/c.tex'); await D.fs.rm(PROJ + '/weg', {recursive:true, force:true}); type('FUENF ');
  C.closeTabs(B); const yes = () => [...d.querySelectorAll('#ov.open button, #ov2.open button')].find(q => /close/i.test(q.textContent)), no = () => [...d.querySelectorAll('#ov.open button, #ov2.open button')].find(q => /cancel/i.test(q.textContent));
  await until(no, 5000).catch(() => {}); r.asked = !!no(); no()?.click(); await sleep(500); r.stays = !!st.bufs['weg/c.tex']?.text.startsWith('FUENF ');
  C.closeTabs(B); await until(yes, 5000).catch(() => {}); yes()?.click(); await sleep(700); r.gone = !st.open.includes('weg/c.tex') && st.cur === B;
  return r;
})()`;
(async () => {
  const a = await setup({'chapters/a.tex':'Datei A.\n', 'chapters/b.tex':'Datei B.\nZweite Zeile.\n', 'weg/c.tex':'Datei C.\n'}, path.resolve(process.argv[2] || path.join(__dirname, '..')));
  const r = await a.run(SCRIPT, {settings:{theme:'dark'}, timeout:80000}); if (r.error) console.log(r);
  check(r.others?.includes('EINS ') && r.others.includes('ZWEI '), 'Close others saves what was just typed: ' + JSON.stringify(r.others)); check(r.keepDisk && r.keepShown, 'the kept file is unchanged on disk and shown'); check(r.open1 === 'chapters/b.tex', 'only it is open: ' + r.open1);
  check(r.all?.includes('DREI ') && r.open2 === 0, 'Close all saves: ' + JSON.stringify(r.all)); check(r.x?.includes('VIER ') && r.xKeep && r.open3 === 'chapters/b.tex', 'the x saves: ' + JSON.stringify(r.x));
  check(r.asked && r.stays, 'a file that cannot be saved: asks, and stays open on Cancel'); check(r.gone, 'closes when confirmed');
  a.close(); console.log(failed ? failed + ' FAILED' : 'all ok'); process.exit(failed ? 1 : 0);
})();
