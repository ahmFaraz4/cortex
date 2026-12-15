/* Cortex – positions of Overleaf comments and tracked changes in the local text (no DOM, used by index.html and by
   tests/review.test.js).

   Overleaf's positions refer to Overleaf's current text ("base"). The local text may already be different, so every
   item is looked up again: through the line diff where the lines are unchanged, otherwise by its text (comments,
   insertions) or by the text around it (deletions are not part of the text any more). An item that cannot be placed
   with confidence gets a = null ("unlocated") – a missing marker is better than one at the wrong place. */
(function(root){
'use strict';
const CTX = 30, NEAR = 3000;

const starts = t => { const nl = [0]; for (let i = t.indexOf('\n'); i >= 0; i = t.indexOf('\n', i + 1)) nl.push(i + 1); return nl; };
const lineAt = (nl, p) => { let lo = 0, hi = nl.length - 1; while (lo < hi) { const m = (lo + hi + 1) >> 1; if (nl[m] <= p) lo = m; else hi = m - 1; } return lo; };
// how many characters around the two positions agree (up to CTX on each side)
function context(base, p, e, cur, a, b){
  let n = 0, i = 0; while (i < CTX && p - 1 - i >= 0 && a - 1 - i >= 0 && base[p - 1 - i] === cur[a - 1 - i]) { i++; n++; }
  i = 0; while (i < CTX && e + i < base.length && b + i < cur.length && base[e + i] === cur[b + i]) { i++; n++; }
  return n;
}

/* items: [{p, text, del}] – p position in base, text = its text, del = tracked deletion (zero width).
   hunks(a, b) = line diff [{s, e, lines}] of two arrays of lines. Returns [{a, b}] with a = null when not found. */
function anchor(base, cur, items, hunks){
  const none = {a:null, b:null};
  if (base == null) {                                       // Overleaf's text is unknown: only what is unmistakable
    return items.map(it => {
      if (it.del || !it.text) return none;
      if (cur.startsWith(it.text, it.p)) return {a:it.p, b:it.p + it.text.length};
      const k = cur.indexOf(it.text); return k >= 0 && cur.indexOf(it.text, k + 1) < 0 ? {a:k, b:k + it.text.length} : none;
    });
  }
  const len = it => it.del ? 0 : it.text.length;
  const valid = it => it.p >= 0 && it.p <= base.length && (it.del || (it.text && base.startsWith(it.text, it.p)));
  if (base === cur) return items.map(it => valid(it) ? {a:it.p, b:it.p + len(it)} : none);
  const bl = starts(base), cl = starts(cur), H = hunks(base.split('\n'), cur.split('\n'));
  // line of base → [line of cur, unchanged?]
  const map = l => { let d = 0; for (const h of H) { if (l < h.s) break; if (l < h.e) return [Math.min(h.s + d + (l - h.s), h.s + d + Math.max(0, h.lines.length - 1)), false]; d += h.lines.length - (h.e - h.s); } return [l + d, true]; };
  return items.map(it => {
    if (!valid(it)) return none;
    const n = len(it), l1 = lineAt(bl, it.p), l2 = lineAt(bl, it.p + n), [m1, ok1] = map(l1), [m2, ok2] = map(l2);
    const a = (cl[Math.min(m1, cl.length - 1)] || 0) + it.p - bl[l1];
    if (ok1 && ok2 && m2 - m1 === l2 - l1 && (it.del || cur.startsWith(it.text, a))) return {a, b:a + n};
    const guess = Math.max(0, Math.min(a, cur.length)), from = Math.max(0, guess - NEAR), to = Math.min(cur.length, guess + NEAR);
    let best = null;
    const tryAt = k => { const s = context(base, it.p, it.p + n, cur, k, k + n), d = Math.abs(k - guess); if (!best || s > best.s || (s === best.s && d < best.d)) best = {k, s, d}; };
    if (it.del) {
      // a piece of the text before or after the deletion gives the candidates
      for (const c of [12, 6]) {
        const L = base.slice(Math.max(0, it.p - c), it.p), R = base.slice(it.p, it.p + c);
        if (L.length >= 6) for (let k = cur.indexOf(L, from); k >= 0 && k <= to; k = cur.indexOf(L, k + 1)) tryAt(k + L.length);
        if (R.length >= 6) for (let k = cur.indexOf(R, from); k >= 0 && k <= to; k = cur.indexOf(R, k + 1)) tryAt(k);
        if (best) break;
      }
      return best && best.s >= 12 ? {a:best.k, b:best.k} : none;
    }
    for (let k = cur.indexOf(it.text, from); k >= 0 && k <= to; k = cur.indexOf(it.text, k + 1)) tryAt(k);
    const room = Math.min(CTX, it.p) + Math.min(CTX, base.length - it.p - n);
    return best && (n >= 20 || best.s >= Math.min(6, room)) ? {a:best.k, b:best.k + n} : none;
  });
}

/* One edit of the text (old → cur, caret = cursor position after it): moves the items along. Typing inside an item
   makes it longer; an item whose text was removed completely becomes unlocated. Changes the items in place. */
function shift(items, old, cur, caret){
  if (old === cur) return;
  const lim = Math.min(old.length, cur.length), sMax = Math.min(lim, Math.max(0, cur.length - (caret ?? 0)));
  // whole blocks first: long texts are compared in microseconds
  const B = 2048, o = old.length, c = cur.length;
  let s = 0; while (s + B <= sMax && old.slice(o - s - B, o - s) === cur.slice(c - s - B, c - s)) s += B;
  while (s < sMax && old[old.length - 1 - s] === cur[cur.length - 1 - s]) s++;
  let p = 0; while (p + B <= lim - s && old.slice(p, p + B) === cur.slice(p, p + B)) p += B;
  while (p < lim - s && old[p] === cur[p]) p++;
  const e = old.length - s, d = cur.length - old.length;          // old[p, e) was replaced
  for (const it of items) {
    if (it.a == null) continue;
    if (it.a === it.b) { if (it.a >= e) it.a = it.b = it.a + d; else if (it.a > p) it.a = it.b = null; continue; }   // deletion marker
    if (it.b <= p) continue;
    if (it.a >= e) { it.a += d; it.b += d; continue; }
    if (it.a >= p && it.b <= e) { it.a = it.b = null; continue; }
    if (it.a <= p && it.b >= e) { it.b += d; continue; }
    if (it.a < p) it.b = p; else { it.a = e + d; it.b += d; }       // partly removed: the rest stays marked
  }
}

// colour slot per author: stable for a user, different for different users as long as there are free slots
function slots(userIds, n){
  const out = {}, used = new Set();
  for (const id of [...new Set(userIds)].sort()) { let h = 0; for (const c of String(id)) h = (h * 31 + c.charCodeAt(0)) >>> 0; let k = h % n; for (let i = 0; i < n && used.has(k); i++) k = (k + 1) % n; used.add(k); out[id] = k; }
  return out;
}

// CSV for spreadsheets: a cell that starts like a formula is prefixed, so nothing written by others is executed
const cell = v => { let s = String(v ?? ''); if (/^[=+\-@\t\r]/.test(s)) s = "'" + s; return /[";\n\r,]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s; };
function csv(data){
  const iso = t => t ? new Date(t).toISOString().slice(0, 16).replace('T', ' ') : '';
  const rows = [['File', 'Line', 'Type', 'Text', 'Author', 'Time (UTC)', 'Message', 'Resolved']];
  for (const file of Object.keys(data.files).sort()) {
    const f = data.files[file], line = p => f.text == null ? '' : f.text.slice(0, p).split('\n').length, L = [];
    for (const c of f.comments) for (const m of data.threads[c.threadId]?.messages || []) L.push([c.p, [file, line(c.p), 'Comment', c.text, m.author, iso(m.ts), m.content, data.threads[c.threadId].resolved ? 'yes' : 'no']]);
    for (const c of f.changes) L.push([c.p, [file, line(c.p), c.kind === 'ins' ? 'Insertion' : 'Deletion', c.text, c.author, iso(c.ts), '', '']]);
    L.sort((a, b) => a[0] - b[0]); rows.push(...L.map(x => x[1]));
  }
  return '﻿' + rows.map(r => r.map(cell).join(';')).join('\r\n') + '\r\n';
}

const api = {anchor, shift, slots, csv};
if (typeof module !== 'undefined' && module.exports) module.exports = api; else root.CortexReview = api;
})(typeof window !== 'undefined' ? window : globalThis);
