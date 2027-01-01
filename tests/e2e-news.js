// Cortex – cards, Overleaf news, removed text in the line, click → Review card, closing, Ctrl+Tab in the terminal
// (development only): node tests/e2e-news.js [appDir] [only]
'use strict';
const fs = require('fs'), path = require('path'), {setup} = require('./e2e-app.js'), {ids:{ANNA = 'aa0000000000000000000002', ME, T, M, C}} = require('./fake-overleaf.js');
let failed = 0; const check = (ok, what) => { console.log(ok ? '  ok  ' : '  FAIL', what); if (!ok) failed++; };
const t = n => 'cc' + String(n).padStart(22, '0'), m = n => 'ff' + String(n).padStart(22, '0');
const HELP = `const cards = () => [...document.querySelectorAll('.card:not(.out)')].map(e => ({k:e.className.split(' ')[1], t:e.querySelector('.ctx').innerText, e})); const txt = () => cards().map(c => c.k + ': ' + c.t.replace(/\\n+/g, ' | ')); const clear = () => window.CortexCards.clear();`;
const CARDS = `(async () => { ${HELP}
  const {C, W, d, ta} = await ready(), r = {}; clear(); ta.focus(); const K = window.CortexCards;
  C.toast('eins'); C.toast.warn('zwei'); C.toast.err('drei'); C.toast('eins'); r.list = txt(); r.where = (() => { const q = cards()[0].e.parentElement.getBoundingClientRect(); return [innerWidth - q.right, innerHeight - q.bottom]; })();
  const ev = new MouseEvent('mousedown', {bubbles:true, cancelable:true}); cards()[0].e.dispatchEvent(ev); r.noFocus = ev.defaultPrevented && W.document.activeElement === ta;
  cards()[0].e.querySelector('.cx').click(); r.closed = cards().length; let hit = 0; K.show('klick', {onClick:() => hit++}); cards().at(-1).e.click(); r.clicked = hit;
  for (let i = 0; i < 9; i++) K.show('info ' + i); r.max = cards().length; r.errStays = txt().some(x => x.includes('drei')); clear();
  const S = K.TIME, old = {...S}; r.times = old; S.info = 600; S.err = 900; K.show('kurz'); K.show('halt'); K.show('lang', {kind:'err'}); cards()[1].e.dispatchEvent(new MouseEvent('mouseenter'));
  await sleep(750); r.after = txt(); await sleep(400); r.later = txt(); cards()[0]?.e.dispatchEvent(new MouseEvent('mouseleave')); await sleep(800); r.end = cards().length; Object.assign(S, old);
  window.CortexShell.showHome(); await sleep(300); window.CortexShell.toast('auf Home'); r.home = txt(); return r; })()`;
const REVIEW = `(async () => { ${HELP}
  const {C, W, d, ta} = await ready(), r = {}, hl = d.querySelector('#hl'); await C.openFile('main.tex'); await C.rvRefresh(); await sleep(600);
  const dels = () => [...hl.querySelectorAll('.rvd')], same = () => C.HB().map(b => [...b.el.children].map(x => x.textContent === '\\u200b' ? '' : x.textContent)).flat().join('\\n').replace(/\\u200b/g, '') === ta.value;
  const line = () => dels().map(s => s.closest('.ln').textContent); r.del = dels().map(s => s.dataset.t); r.line = line(); r.same = same();
  const s = dels()[0], q = s.getBoundingClientRect(), p = ta.value.indexOf('gut.'); r.place = Math.abs(C.rectAt(p).left - q.right) < 2 && q.width > 10;
  ta.focus(); ta.setSelectionRange(0, 0); d.execCommand('insertText', false, 'X'); await sleep(300); r.typed = dels().length === 1 && same();
  const a = ta.value.indexOf('Die Messung'); ta.setSelectionRange(a, a); d.execCommand('insertText', false, 'Neu\\n'); await sleep(300); r.moved = line().join(); r.same2 = same(); r.count2 = dels().length;
  // long deletion wraps, several lines become one marker
  const it = C.RV.items.find(x => x.kind === 'del'); const keep = it.text; it.text = ('ein langer entfernter Satz '.repeat(14)) + '\\nzweite Zeile'; C.rvPaint(); await sleep(100); r.rects = dels()[0].getClientRects().length; r.nl = dels()[0].dataset.t.includes('↵'); r.caret = !!C.rectAt(ta.value.length - 3); it.text = keep; C.rvPaint();
  r.pos = (() => { const k = ta.value.indexOf('gut.') + 2, z = C.rectAt(k); return C.posAt(z.left + 1, (z.top + z.bottom) / 2) - k; })();
  // click on the comment: the Review card comes into view, in Overview too, and again when it is already selected
  if (!C.LAY().review) C.rvToggle(true); await sleep(500); const list = d.querySelector('#rv'), sel = () => list.querySelector('.rvc.sel')?.textContent.includes('Bitte prüfen');
  const click = () => { const k = ta.value.indexOf('Wörter') + 2, z = C.rectAt(k), x = z.left + 1, y = (z.top + z.bottom) / 2, o = {clientX:x, clientY:y, button:0, detail:1, bubbles:true, cancelable:true}, el = d.elementFromPoint(x, y); el.dispatchEvent(new W.MouseEvent('mousedown', o)); el.dispatchEvent(new W.MouseEvent('mouseup', o)); return k; };
  list.querySelector('[data-t=all]').click(); await sleep(200); const k = click(); await sleep(700); r.over = sel(); r.caretStays = ta.selectionStart === k; r.tabAll = C.RV.tab;
  const sc = [...list.querySelectorAll('*')].find(e => e.scrollHeight > e.clientHeight + 20 && /auto|scroll/.test(W.getComputedStyle(e).overflowY)); r.scroller = !!sc; if (sc) { sc.scrollTop = 9999; await sleep(300); } click(); await sleep(900);
  const c = list.querySelector('.rvc.sel').getBoundingClientRect(), b = list.getBoundingClientRect(); r.again = c.bottom > b.top && c.top < b.bottom; return r; })()`;
const NEWS = `(async () => { ${HELP}
  const {C, W, d, ta} = await ready(), r = {}; await sleep(1500); clear(); const hf = document.hasFocus.bind(document); document.hasFocus = () => true; if (C.LAY().review) C.rvToggle(false);
  await C.rvPoll(); await sleep(300); r.quiet = txt(); r.seen = C.RV.seen?.size || 0;
  const go = async u => { await fetch(SITE + '/__test/' + u).catch(() => {}); };
  console.log('CORTEX_STEP news'); await until(() => window.__go === 1 || GO('1')); await C.rvPoll(); await sleep(400); r.one = txt(); r.fast = Date.now() - C.RV.newsAt < 5000;
  cards()[0]?.e.click(); await sleep(1200); r.open = C.LAY().review && d.querySelector('#rv .rvc.sel')?.textContent.includes('Bitte Einheit angeben');
  const box = C.RV; await until(() => GO('2')); await C.rvPoll(); await sleep(400); r.many = txt(); clear(); await C.rvPoll(); await sleep(300); r.nothing = txt(); r.text = ta.value.length; document.hasFocus = hf; return r; })()`;
const CLOSE = `(async () => { ${HELP}
  const {C, W, d, ta} = await ready(), r = {}; await C.openFile('main.tex'); await C.olRefresh(); r.clean = C.closePending();
  ta.focus(); ta.setSelectionRange(0, 0); d.execCommand('insertText', false, '% neu\\n'); await sleep(1500); r.dirty = C.closePending(); r.check = await C.closeCheck();
  const id = [...document.querySelectorAll('iframe')].find(f => f.contentWindow === W).src.match(/tab=([^&]+)/)[1]; window.CortexShell.closeTab(id); r.asks = !!(await until(() => d.querySelector('.ov.open, #ov.open, #ov2.open'), 8000).catch(() => null)); r.still = frames().length;
  d.dispatchEvent(new W.KeyboardEvent('keydown', {key:'Escape', bubbles:true})); await sleep(600);
  ta.setSelectionRange(0, 6); d.execCommand('delete'); await sleep(1500); r.back = await C.closeCheck(); return r; })()`;
const TERM = `(async () => { ${HELP}
  const {C, W, d, ta} = await ready(), r = {}; await C.openFile('chapters/intro.tex'); await C.openFile('main.tex'); await C.toggleClaude(true); await sleep(2500);
  const x = d.querySelector('#claude .xterm-helper-textarea'); r.term = !!x; if (!x) return r; x.focus(); const key = (type, key, o = {}) => { const e = new W.KeyboardEvent(type, {key, code:key, keyCode:key === 'Tab' ? 9 : 17, bubbles:true, cancelable:true, ...o}); x.dispatchEvent(e); return e.defaultPrevented; };
  key('keydown', 'Control', {ctrlKey:true}); r.ctrl = key('keydown', 'Tab', {ctrlKey:true}); await sleep(200); r.list = !!d.querySelector('#isw, #iswov, .swbox, .iswbox') || [...d.body.children].some(e => /sw/.test(e.id) && e.offsetHeight > 50); key('keyup', 'Control'); await sleep(500);
  r.left = !d.querySelector('#claude').contains(d.activeElement); return r; })()`;
const want = process.argv[3]?.split(','), A = process.argv[2] && process.argv[2] !== '.' ? path.resolve(process.argv[2]) : undefined, o = {settings:{theme:'dark'}, timeout:80000};
const T1 = {
  async cards(){
    const a = await setup({}, A), r = await a.run(CARDS, o); console.log('cards', JSON.stringify(r)); a.close(); if (!r.list) return check(false, 'cards ran');
    check(r.list.join() === 'warn: zwei,err: drei,info: eins', 'stacked, kinds, the same message only once'); check(r.where[0] === 16 && r.where[1] > 0 && r.where[1] < 60, 'bottom right'); check(r.noFocus, 'the caret stays in the editor');
    check(r.closed === 2 && r.clicked === 1, 'close button and click action'); check(r.max === 5 && r.errStays, 'at most 5, errors are kept'); check(r.times.info === 10000 && r.times.warn === 30000 && r.times.err === 30000, '10 s and 30 s');
    check(r.after.join() === 'info: halt,err: lang' && r.later.join() === 'info: halt' && r.end === 0, 'timers, the mouse holds a card'); check(r.home.join() === 'info: auf Home', 'on Home too');
  },
  async review(){
    const a = await setup({}, A), r = await a.run(REVIEW, o); console.log('review', JSON.stringify(r)); a.close(); if (!r.del) return check(false, 'review ran');
    check(r.del.join() === 'sehr ' && /Messung/.test(r.line[0]) && r.place, 'removed text stands in its line, before the next word'); check(r.same && r.same2, 'the text of the editor is exactly the file'); check(r.typed && r.count2 === 1 && /Messung/.test(r.moved), 'it follows while typing');
    check(r.rects > 1 && r.nl, 'long removed text wraps, line breaks show as ↵'); check(r.pos === 0 && r.caret, 'clicks land on the right character'); check(r.over && r.caretStays && r.tabAll === 'all', 'click on a comment selects its card in Overview, caret stays'); check(r.again, 'a second click shows it again');
  },
  async news(){
    const a = await setup({}, A), S = a.S, go = path.join(a.HOME, 'go'); let n = 0;
    const anna = {id:ANNA, first_name:'Anna', last_name:'Müller'}, msg = (k, c, u = ANNA) => ({id:m(k), content:c, timestamp:Date.now(), user_id:u, user:u === ANNA ? anna : {id:u, first_name:'Test', last_name:'User'}}), D = S.docs.dd0000000000000000000001;
    const tick = setInterval(() => {
      if (n === 0 && fs.existsSync(go + '1.ask')) { n = 1; S.threads[t(50)] = {messages:[msg(50, 'Bitte Einheit angeben')]}; D.comments.push({id:t(50), op:{c:'Daten', p:D.text.indexOf('Daten'), t:t(50)}}); S.threads[t(51)] = {messages:[msg(51, 'von mir', ME)]}; D.comments.push({id:t(51), op:{c:'Die', p:D.text.indexOf('Die'), t:t(51)}}); fs.writeFileSync(go + '1.ok', ''); }
      if (n === 1 && fs.existsSync(go + '2.ask')) { n = 2; S.threads[t(1)].messages.push(msg(52, 'Danke!')); S.threads[t(50)].messages.push(msg(53, 'noch was')); S.threads[t(52)] = {messages:[msg(54, 'Und hier?')]}; D.comments.push({id:t(52), op:{c:'war', p:D.text.indexOf('war'), t:t(52)}}); D.changes.push({id:'ee' + '9'.repeat(22), op:{i:'Daten', p:D.text.indexOf('Daten')}, metadata:{user_id:ANNA, ts:new Date().toISOString()}}); fs.writeFileSync(go + '2.ok', ''); }
    }, 100);
    const g = go.replace(/\\/g, '/'), r = await a.run(NEWS.replace(/GO\('(\d)'\)/g, (x, k) => `(window.__a${k} ||= (C.D.fs.writeFile('${g}${k}.ask', 'x', 'utf8'), 1), window.__b${k} ||= null, C.D.fs.exists('${g}${k}.ok').then(v => { window.__b${k} = v; }), window.__b${k})`).replace(/const go = async.*\n/, ''), o);
    clearInterval(tick); console.log('news', JSON.stringify(r)); a.close(); if (!r.one) return check(false, 'news ran');
    check(r.quiet.length === 0 && r.seen > 0, 'the first load is only remembered'); check(r.one.length === 1 && /Anna Müller commented in main\.tex \| Bitte Einheit angeben/.test(r.one[0]), 'one card for a new comment, none for your own'); check(r.fast, 'looks more often after news'); check(r.open, 'a click opens the comment in Review');
    check(r.many.length === 2 && /2 new comments from Anna Müller/.test(r.many.join()) && /suggested changes in main\.tex/.test(r.many.join()), 'several become one card, tracked changes one card'); check(r.nothing.length === 0, 'nothing new: no card');
  },
  async close(){
    const a = await setup({}, A), r = await a.run(CLOSE, o); console.log('close', JSON.stringify(r)); a.close(); check(r.clean === false, 'nothing to upload: no question'); check(r.dirty && r.check, 'right after an edit it is known'); check(r.asks && r.still === 1, 'the question appears'); check(r.back === false, 'the edit taken back: no question');
  },
  async term(){ const a = await setup({}, A), r = await a.run(TERM, o); console.log('term', JSON.stringify(r)); a.close(); check(r.term && r.ctrl, 'Ctrl+Tab in the terminal reaches Cortex'); check(r.list && r.left, 'the tab list shows and the other tab opens'); }
};
(async () => { for (const k of Object.keys(T1)) if (!want || want.includes(k)) await T1[k](); console.log(failed ? failed + ' FAILED' : 'all ok'); process.exit(failed ? 1 : 0); })();
