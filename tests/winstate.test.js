// Cortex – where the main window opens (electron/winstate.js). Run: node --test tests/winstate.test.js
'use strict';
const test = require('node:test'), assert = require('node:assert');
const {isSnapped, restore, tracker} = require('../electron/winstate.js');
const WA = {x:0, y:0, width:1920, height:1032}, WA2 = {x:1920, y:0, width:2560, height:1392};

test('snapped halves, thirds and quarters are recognised; free windows are not', () => {
  assert.equal(isSnapped({x:0, y:0, width:960, height:1032}, WA), true, 'left half');
  assert.equal(isSnapped({x:960, y:0, width:960, height:1032}, WA), true, 'right half');
  assert.equal(isSnapped({x:-7, y:0, width:974, height:1039}, WA), true, 'left half with the invisible Windows border');
  assert.equal(isSnapped({x:1280, y:0, width:640, height:1032}, WA), true, 'right third');
  assert.equal(isSnapped({x:0, y:516, width:960, height:516}, WA), true, 'bottom-left quarter');
  assert.equal(isSnapped({x:240, y:66, width:1440, height:900}, WA), false, 'free window');
  assert.equal(isSnapped({x:0, y:0, width:1920, height:1032}, WA), false, 'as large as the screen: maximized, not snapped');
  assert.equal(isSnapped({x:0, y:100, width:900, height:700}, WA), false, 'free window touching the left edge');
});

test('restore: free bounds come back; snapped or lost bounds do not', () => {
  assert.deepEqual(restore({x:100, y:50, width:1200, height:800, max:false}, [WA]), {bounds:{x:100, y:50, width:1200, height:800}, maximize:false});
  assert.equal(restore({x:100, y:50, width:1200, height:800, max:true}, [WA]).maximize, true);
  // the bug: window.json from a snapped window (left half) → maximized, never half the screen at the left edge
  const r = restore({x:0, y:0, width:960, height:1032, max:false}, [WA]);
  assert.equal(r.maximize, true); assert.ok(r.bounds.width > 960 && r.bounds.x > 0, JSON.stringify(r.bounds));
  // on a second screen that is no longer connected
  const g = restore({x:2500, y:100, width:1400, height:900, max:false}, [WA]);
  assert.ok(g.bounds.x >= 0 && g.bounds.x + g.bounds.width <= 1920);
  assert.deepEqual(restore({x:2500, y:100, width:1400, height:900, max:false}, [WA, WA2]).bounds, {x:2500, y:100, width:1400, height:900});
  // first start: centered, maximized on small screens
  const f = restore(null, [WA]); assert.equal(f.bounds.x + f.bounds.width / 2, 960); assert.equal(f.maximize, false);
  assert.equal(restore(null, [{x:0, y:0, width:1366, height:728}]).maximize, true);
  assert.equal(restore({x:1, y:1}, [WA]).bounds.width, 1440, 'broken file');
  // larger than the screen now (other resolution): fits
  const b = restore({x:0, y:0, width:3000, height:2000, max:false}, [WA]).bounds; assert.ok(b.width <= 1920 && b.height <= 1032);
});

test('tracker: remembers the free size; snapped and maximized windows keep it and save max', () => {
  let b = {x:100, y:50, width:1200, height:800}, max = false, min = false;
  const w = {getBounds:() => b, isMaximized:() => max, isMinimized:() => min, isFullScreen:() => false};
  const t = tracker(w, () => WA, b, false);
  b = {x:200, y:60, width:1300, height:850}; t.update(); assert.deepEqual(t.state(), {...b, max:false});
  b = {x:0, y:0, width:960, height:1032}; t.update(); assert.deepEqual(t.state(), {x:200, y:60, width:1300, height:850, max:true}, 'snapped left');
  max = true; b = {x:0, y:0, width:1920, height:1032}; assert.deepEqual(t.state(), {x:200, y:60, width:1300, height:850, max:true}, 'maximized');
  min = true; max = false; b = {x:-32000, y:-32000, width:160, height:28}; assert.deepEqual(t.state(), {x:200, y:60, width:1300, height:850, max:true}, 'minimized keeps maximized');
  min = false; b = {x:300, y:70, width:1000, height:700}; assert.deepEqual(t.state(), {...b, max:false});
  // what is saved opens again at the same place
  assert.deepEqual(restore(t.state(), [WA]), {bounds:b, maximize:false});
});
