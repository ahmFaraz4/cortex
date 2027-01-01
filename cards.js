// Cortex – messages as cards at the bottom right (#49). One stack for the whole window: the shell owns it, and Home,
// the project tabs and the dialogs send their messages there. Look: theme.css (.cards).
//   CortexCards.show('Text')                                   information, 10 s
//   CortexCards.show('Text', {kind:'ok' | 'warn' | 'err'})     warnings and errors stay for 30 s
//   CortexCards.show('Text', {title, action, onClick, key})    a click on the card runs onClick; a card with the same
//                                                              key is replaced instead of shown twice
// Cards never take the keyboard focus: pressing the mouse on them does not move it out of the editor.
(() => {
'use strict';
const TIME = {info:10000, ok:10000, warn:30000, err:30000}, MAX = 5;
const ICON = {
  info:'<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 7.8v.2"/>',
  ok:'<circle cx="12" cy="12" r="9"/><path d="m8 12.3 2.8 2.8L16 9.5"/>',
  warn:'<path d="M12 3.5 2.5 20h19z"/><path d="M12 10v4.5M12 17.2v.2"/>',
  err:'<circle cx="12" cy="12" r="9"/><path d="m9 9 6 6M15 9l-6 6"/>'
};
const SVG = p => `<svg class="ic" viewBox="0 0 24 24" aria-hidden="true">${p}</svg>`;
let box = null; const list = [];                            // oldest first

function timer(c){ clearTimeout(c.t); c.at = Date.now(); c.t = setTimeout(() => close(c), c.left); }
function pause(c){ if (c.held) return; c.held = true; clearTimeout(c.t); c.left = Math.max(0, c.left - (Date.now() - c.at)); }
function resume(c){ if (!c.held) return; c.held = false; if (!c.gone) timer(c); }
function close(c){
  if (c.gone) return; c.gone = true; clearTimeout(c.t); list.splice(list.indexOf(c), 1);
  // the others move down smoothly: the card gives up its height while it slides out
  c.el.style.height = c.el.offsetHeight + 'px'; void c.el.offsetHeight; c.el.classList.add('out');
  setTimeout(() => c.el.remove(), 240);
}
function show(text, o = {}){
  text = String(text ?? '').trim(); if (!text && !o.title) return null;
  const kind = TIME[o.kind] ? o.kind : 'info', key = o.key || kind + '|' + (o.title || '') + '|' + text;
  if (!box) { box = document.createElement('div'); box.className = 'cards'; box.setAttribute('role', 'region'); box.setAttribute('aria-label', 'Messages'); box.addEventListener('mousedown', e => e.preventDefault()); document.body.appendChild(box); }
  const same = list.find(c => c.key === key); if (same) close(same);
  // too many at once: the oldest information goes first, warnings and errors only when there is nothing else
  while (list.length >= MAX) close(list.find(c => !c.long && !c.held) || list[0]);
  const el = document.createElement('div'), c = {el, key, left:TIME[kind], long:TIME[kind] > 10000, held:false, gone:false};
  el.className = 'card ' + kind + (o.onClick ? ' act' : ''); el.setAttribute('role', kind === 'err' || kind === 'warn' ? 'alert' : 'status');
  el.innerHTML = `<div class="cin">${SVG(ICON[kind])}<div class="ctx"></div><button class="cx" tabindex="-1" title="Close" aria-label="Close">${SVG('<path d="M6 6l12 12M18 6 6 18"/>')}</button></div>`;
  const body = el.querySelector('.ctx'), add = (tag, cls, t) => { const d = document.createElement(tag); d.className = cls; d.textContent = t; body.appendChild(d); };
  if (o.title) add('b', 'cti', o.title); if (text) add('div', 'cms', text); if (o.onClick && o.action) add('span', 'cgo', o.action);
  el.addEventListener('mouseenter', () => pause(c)); el.addEventListener('mouseleave', () => resume(c));
  el.addEventListener('click', e => {
    if (e.target.closest('.cx')) return close(c);
    if (o.onClick) { close(c); try { o.onClick(); } catch(x) { console.warn('card', x); } }
  });
  list.push(c); box.appendChild(el); timer(c);
  return {close:() => close(c)};
}
window.CortexCards = {show, count:() => list.length, clear:() => [...list].forEach(close), TIME};
})();
