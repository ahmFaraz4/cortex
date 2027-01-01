// Cortex – headless tests of shell.html (window frame). Run: node --test tests/shell.test.js
'use strict';
const test = require('node:test'), assert = require('node:assert'), fs = require('fs'), path = require('path');
const {JSDOM} = require('jsdom');
const R = path.join(__dirname, '..'), sleep = ms => new Promise(r => setTimeout(r, ms));

async function shell(cursor, focused = true){
  const html = fs.readFileSync(path.join(R, 'shell.html'), 'utf8').replace(/<script src="(uitheme|cards|dictload)\.js"><\/script>/g, (m, f) => '<script>' + fs.readFileSync(path.join(R, f + '.js'), 'utf8') + '</script>');
  const desktop = {fs:{readFile:async () => '{}', writeFile:async () => {}, mkdir:async () => {}}, os:{homedir:async () => 'C:/x'},
    window:{frameless:true, cursor:async () => cursor.at, minimize(){}, toggleMaximize(){}}};
  const dom = new JSDOM(html, {runScripts:'dangerously', pretendToBeVisual:true, url:'https://example.test/shell.html', beforeParse(w){
    w.claude = {use:async () => desktop}; w.document.hasFocus = () => focused;
    w.matchMedia = w.matchMedia || (() => ({matches:false, addEventListener(){}, addListener(){}}));
  }});
  await sleep(100);
  return {w:dom.window, bar:dom.window.document.querySelector('#tbar'), on:() => dom.window.document.querySelector('#tbar').classList.contains('on')};
}
const at = (x, y, max = false) => ({x, y, w:1000, h:700, max});

test('title bar slides in at the top edge of a window that is not maximized, and out again', async () => {
  const c = {at:at(300, 200)}, s = await shell(c);
  await sleep(400); assert.equal(s.on(), false, 'hidden while the mouse is elsewhere');
  c.at = at(300, 2); await sleep(400); assert.equal(s.on(), true, 'shown on the resize border');
  c.at = at(300, 20); await sleep(900); assert.equal(s.on(), true, 'stays while the mouse is on the bar');
  c.at = at(300, 200); await sleep(1100); assert.equal(s.on(), false, 'slides out');
  s.w.close();
});
test('title bar: outside the window or in another program nothing happens', async () => {
  const c = {at:at(300, -5)}, s = await shell(c); await sleep(400); assert.equal(s.on(), false); c.at = at(1200, 3); await sleep(400); assert.equal(s.on(), false); s.w.close();
  const u = await shell({at:at(300, 2)}, false); await sleep(400); assert.equal(u.on(), false, 'window without focus'); u.w.close();
});
test('title bar: leaving the page over the top edge shows it at once; maximized windows still use the hover strip', async () => {
  const c = {at:at(300, 3)}, s = await shell(c, false);
  s.w.document.documentElement.dispatchEvent(new s.w.MouseEvent('mouseleave')); await sleep(50); assert.equal(s.on(), true); s.w.close();
  const m = await shell({at:at(300, 1, true)}); await sleep(400); assert.equal(m.on(), false);
  m.w.document.querySelector('#tbz').dispatchEvent(new m.w.MouseEvent('mouseenter')); assert.equal(m.on(), true); m.w.close();
});
