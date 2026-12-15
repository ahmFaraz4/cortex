// Cortex – where the main window opens (plain Node, no Electron: tested in tests/winstate.test.js).
//
// Why this exists: Windows reports a window that was snapped to one half of the screen (Win+←, dragging the title bar
// to the screen edge, Snap Layouts) as "not maximized", and Electron's getNormalBounds() then returns the snapped half.
// Saving that made Cortex open half the screen wide at the left edge on every start. So the window's own size is
// remembered only while it floats freely, and a snapped window is remembered as "maximized".
'use strict';

const TOL = 8;                                   // pixels: snapped windows sit on the work-area edges (DPI rounding)
const near = (a, b) => Math.abs(a - b) <= TOL;

// snapped to a half, third or quarter of the work area: on its left or right edge and either the full height or
// exactly one half of it (a quarter), and narrower than the work area
function isSnapped(b, wa){
  if (!b || !wa) return false;
  const left = near(b.x, wa.x), right = near(b.x + b.width, wa.x + wa.width), top = near(b.y, wa.y), bottom = near(b.y + b.height, wa.y + wa.height);
  if (!(left || right) || b.width >= wa.width - TOL) return false;
  if (top && bottom) return true;
  return (top || bottom) && near(b.height, wa.height / 2);
}

const area = (a, b) => Math.max(0, Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y));

/* saved state + the displays' work areas → options for the BrowserWindow and whether to maximize it.
   Saved bounds are used only when most of the window is on a screen that exists now and they do not look snapped
   (state files written by older versions); otherwise a comfortable size in the middle of the primary screen. */
function restore(saved, workAreas, min = {width:960, height:600}){
  const primary = workAreas[0] || {x:0, y:0, width:1440, height:900};
  const s = saved && typeof saved === 'object' ? saved : {};
  const ok = [s.x, s.y, s.width, s.height].every(Number.isFinite) && s.width >= min.width && s.height >= min.height;
  const home = ok && workAreas.find(wa => area(s, wa) >= 0.5 * s.width * s.height);
  if (home && !isSnapped(s, home)) {
    const width = Math.min(s.width, home.width), height = Math.min(s.height, home.height);
    return {bounds:{x:Math.max(home.x, Math.min(s.x, home.x + home.width - width)), y:Math.max(home.y, Math.min(s.y, home.y + home.height - height)), width, height}, maximize:!!s.max};
  }
  const width = Math.max(Math.min(1440, Math.round(primary.width * 0.9)), Math.min(min.width, primary.width)), height = Math.max(Math.min(900, Math.round(primary.height * 0.9)), Math.min(min.height, primary.height));
  const bounds = {x:primary.x + Math.round((primary.width - width) / 2), y:primary.y + Math.round((primary.height - height) / 2), width, height};
  // snapped bounds from an older version open maximized; a first start too when the comfortable size does not fit well
  const max = home ? true : typeof s.max === 'boolean' ? s.max : primary.width < 1600 || primary.height < 950;
  return {bounds, maximize:max};
}

/* Follows a window and remembers its free-floating bounds and whether it is maximized (a snapped window counts as
   maximized). `win` needs getBounds, isMaximized, isMinimized, isFullScreen; `workAreaOf(bounds)` gives the work area
   of the display the window is on. A minimized window keeps what it was before. */
function tracker(win, workAreaOf, initial, initialMax = false){
  let normal = initial ? {...initial} : null, max = !!initialMax;
  function update(){
    if (win.isMinimized()) return;
    const b = win.getBounds(), full = win.isMaximized() || win.isFullScreen(), snapped = !full && isSnapped(b, workAreaOf(b));
    max = full || snapped;
    if (!max) normal = {x:b.x, y:b.y, width:b.width, height:b.height};
  }
  // what is written to window.json
  function state(){ update(); return {...(normal || {}), max}; }
  return {update, state};
}

module.exports = {isSnapped, restore, tracker};
