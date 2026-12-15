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

/* ---------------- text differences (Review mode: Cortex tracks its own edits) ---------------- */

// line diff [{s, e, lines}] of two arrays of lines: a[s, e) is replaced by `lines` (used by anchor() and the editor)
function lineHunks(a, b){
  let p = 0; while (p < a.length && p < b.length && a[p] === b[p]) p++;
  let s = 0; while (s < a.length - p && s < b.length - p && a[a.length - 1 - s] === b[b.length - 1 - s]) s++;
  const A = a.slice(p, a.length - s), B = b.slice(p, b.length - s);
  if (!A.length && !B.length) return [];
  if (A.length * B.length > 2.5e6 || !A.length || !B.length) return [{s:p, e:p + A.length, lines:B}];
  const n = A.length, m = B.length, L = new Uint16Array((n + 1) * (m + 1)), W = m + 1;     // LCS table (from the end)
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) L[i * W + j] = A[i] === B[j] ? L[(i + 1) * W + j + 1] + 1 : Math.max(L[(i + 1) * W + j], L[i * W + j + 1]);
  const out = []; let i = 0, j = 0, cur = null;
  const flush = () => { if (cur) { out.push(cur); cur = null; } };
  while (i < n || j < m) {
    if (i < n && j < m && A[i] === B[j]) { flush(); i++; j++; }
    else if (j < m && (i >= n || L[i * W + j + 1] >= L[(i + 1) * W + j])) { cur = cur || {s:p + i, e:p + i, lines:[]}; cur.lines.push(B[j++]); }
    else { cur = cur || {s:p + i, e:p + i, lines:[]}; i++; cur.e = p + i; }
  }
  flush(); return out;
}

// Myers' O((n+m)·D) diff of two arrays → replaced ranges [{as, ae, bs, be}], or null when more than maxD steps are needed
function seqDiff(A, B, maxD){
  const n = A.length, m = B.length, off = maxD + 1, V = new Int32Array(2 * maxD + 3), trace = [];
  let found = -1;
  for (let d = 0; d <= maxD && found < 0; d++) {
    trace.push(V.slice());
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && V[off + k - 1] < V[off + k + 1]) ? V[off + k + 1] : V[off + k - 1] + 1, y = x - k;
      while (x < n && y < m && A[x] === B[y]) { x++; y++; }
      V[off + k] = x;
      if (x >= n && y >= m) { found = d; break; }
    }
  }
  if (found < 0) return null;
  // walk back: every step is one deleted or inserted element; neighbouring steps form one range
  const steps = []; let x = n, y = m;
  for (let d = found; d > 0; d--) {
    const v = trace[d], k = x - y, down = k === -d || (k !== d && v[off + k - 1] < v[off + k + 1]), pk = down ? k + 1 : k - 1, px = v[off + pk], py = px - pk;
    while (x > px + (down ? 0 : 1) && y > py + (down ? 1 : 0)) { x--; y--; }
    if (down) steps.push({a:px, b:py, del:false}); else steps.push({a:px, b:py, del:true});
    x = px; y = py;
  }
  const out = [];
  for (const st of steps.reverse()) {
    const last = out[out.length - 1], as = st.a, bs = st.b, ae = as + (st.del ? 1 : 0), be = bs + (st.del ? 0 : 1);
    if (last && last.ae === as && last.be === bs) { last.ae = ae; last.be = be; } else out.push({as, ae, bs, be});
  }
  return out;
}

const hi = c => c >= 0xd800 && c <= 0xdbff, lo = c => c >= 0xdc00 && c <= 0xdfff;
/* a → b as edits [{p, d, i}] (p = position in a, a.slice(p, p + d.length) === d is replaced by i), sorted, apart from
   each other, never splitting a character made of two UTF-16 units. raw: character exact (merge3 needs the same edit
   to look the same in two diffs). Otherwise readable like typed suggestions: whole words where words were replaced,
   only the typed letters where a word just grew or shrank, short equal pieces between changes absorbed. Large changes
   go line by line. */
const WORD = /[\p{L}\p{N}_]/u, TOKEN = /[\p{L}\p{N}_]+|\s+|[^]/gu;
function diff(a, b, raw){
  if (a === b) return [];
  const lim = Math.min(a.length, b.length);
  let p = 0; while (p < lim && a.charCodeAt(p) === b.charCodeAt(p)) p++;
  if (p > 0 && hi(a.charCodeAt(p - 1))) p--;
  let s = 0; while (s < lim - p && a.charCodeAt(a.length - 1 - s) === b.charCodeAt(b.length - 1 - s)) s++;
  if (s > 0 && lo(a.charCodeAt(a.length - s))) s--;
  if (p === a.length - s || p === b.length - s) return [{p, d:a.slice(p, a.length - s), i:b.slice(p, b.length - s)}];
  if (!raw) {                                              // both sides changed: whole words at the two ends
    while (p > 0 && WORD.test(a[p - 1])) p--;
    while (s > 0 && WORD.test(a[a.length - s])) s--;
  }
  const A = a.slice(p, a.length - s), B = b.slice(p, b.length - s);
  const ca = raw ? Array.from(A) : A.match(TOKEN), cb = raw ? Array.from(B) : B.match(TOKEN);
  let E, h = ca.length + cb.length <= 400000 ? seqDiff(ca, cb, 300) : null;
  const at = (L, src) => { const o = [0]; for (const c of L) o.push(o[o.length - 1] + c.length); return o; };
  if (h) { const pa = at(ca), pb = at(cb); E = h.map(x => ({p:p + pa[x.as], d:A.slice(pa[x.as], pa[x.ae]), i:B.slice(pb[x.bs], pb[x.be])})); }
  else {
    // too different for a fine diff: lines, and inside each changed block only its common start and end
    const la = A.split(/(?<=\n)/), lb = B.split(/(?<=\n)/), g = seqDiff(la, lb, 3000);
    if (g) {
      const pa = at(la), pb = at(lb);
      E = g.map(x => { const d = A.slice(pa[x.as], pa[x.ae]), i = B.slice(pb[x.bs], pb[x.be]), q = d && i ? diff(d, i, true) : []; return q.length === 1 ? {p:p + pa[x.as] + q[0].p, d:q[0].d, i:q[0].i} : {p:p + pa[x.as], d, i}; });
    } else E = [{p, d:A, i:B}];
  }
  if (raw) return E;
  // a word that only grew or shrank ("war" → "waren"): just the typed letters
  E = E.map(e => {
    if (!e.d || !e.i) return e;
    let q = 0; while (q < e.d.length && q < e.i.length && e.d[q] === e.i[q]) q++;
    let r = 0; while (r < e.d.length - q && r < e.i.length - q && e.d[e.d.length - 1 - r] === e.i[e.i.length - 1 - r]) r++;
    if (q + r < Math.min(e.d.length, e.i.length) || hi(e.d.charCodeAt(q - 1)) || lo(e.d.charCodeAt(e.d.length - r))) return e;
    return {p:e.p + q, d:e.d.slice(q, e.d.length - r), i:e.i.slice(q, e.i.length - r)};
  });
  // short gaps without letters between two replacements are absorbed ("a b c" → "x y z" is one edit, not three)
  for (let k = 0; k + 1 < E.length;) {
    const x = E[k], y = E[k + 1], gap = y.p - (x.p + x.d.length), eq = a.slice(x.p + x.d.length, y.p);
    if (gap <= 4 && !WORD.test(eq) && x.d && x.i && y.d && y.i) E.splice(k, 2, {p:x.p, d:x.d + eq + y.d, i:x.i + eq + y.i});
    else k++;
  }
  // an insertion or deletion that could sit one place further right does ("war| sehr" → "war |sehr "), like typing
  for (let k = 0; k < E.length; k++) {
    const e = E[k], x = e.d || e.i, max = k + 1 < E.length ? E[k + 1].p : a.length; if (e.d && e.i) continue;
    let q = e.p + e.d.length, t = x;
    while (q < max && a[q] === t[0] && !hi(t.charCodeAt(0)) && /\s/.test(t[0])) { t = t.slice(1) + a[q]; q++; }
    if (t !== x) E[k] = e.d ? {p:q - t.length, d:t, i:''} : {p:q, d:'', i:t};
  }
  return E;
}

// applies edits of diff() (positions in the same text) to that text
function apply(t, E){ let out = '', k = 0; for (const e of E) { out += t.slice(k, e.p) + e.i; k = e.p + e.d.length; } return out + t.slice(k); }

/* Three-way merge on characters: base → mine and base → theirs. Separate edits are combined, identical edits are
   taken once, two insertions at the same place keep both (theirs first). Where both changed the same text differently
   (a conflict) mine wins – in Review mode that is still only a suggestion that can be rejected. → {text, conflicts} */
function merge3(base, mine, theirs){
  if (mine === base || mine === theirs) return {text:theirs, conflicts:0};
  if (theirs === base) return {text:mine, conflicts:0};
  const all = [...diff(base, mine, true).map(e => ({...e, m:true})), ...diff(base, theirs, true).map(e => ({...e, m:false}))]
    .sort((x, y) => x.p - y.p || (x.d ? 1 : 0) - (y.d ? 1 : 0) || (x.m ? 1 : 0) - (y.m ? 1 : 0));
  let out = '', pos = 0, conflicts = 0;
  for (let g = 0; g < all.length;) {
    let end = all[g].p + all[g].d.length, k = g + 1;
    // the group: edits that touch the same characters (an insertion strictly inside a deleted range counts)
    // (two insertions at the same place also form a group: identical ones are taken once)
    while (k < all.length && (all[k].p < end || (all[k].p === all[g].p && !!all[k].d === !!all[g].d))) { end = Math.max(end, all[k].p + all[k].d.length); k++; }
    const grp = all.slice(g, k), M = grp.filter(e => e.m), T = grp.filter(e => !e.m), from = grp[0].p, seg = base.slice(from, end);
    const run = L => apply(seg, L.map(e => ({...e, p:e.p - from})));
    out += base.slice(pos, from);
    if (!M.length) out += run(T);
    else if (!T.length) out += run(M);
    else { const rm = run(M), rt = run(T); if (rm === rt) out += rm; else if (grp.every(e => !e.d)) out += rt + rm.slice(seg.length); else { conflicts++; out += rm; } }
    pos = end; g = k;
  }
  return {text:out + base.slice(pos), conflicts};
}

// theirs already holds every edit of base → mine, untouched: after a lost answer, did the update arrive after all?
function contains(base, mine, theirs){
  const P = pending(base, mine), E = diff(mine, theirs, true);
  return E.every(e => P.every(x => x.kind === 'ins' ? !(e.p < x.b && e.p + e.d.length > x.a) && !(!e.d && e.p > x.a && e.p < x.b) : !(e.p <= x.a && e.p + e.d.length >= x.a && (e.d || e.p === x.a))));
}

/* Own edits that are not on Overleaf yet, as review items in the current text: base = the text before them.
   [{kind:'ins'|'del', a, b, text, bp, d, i}] – a deletion is a point (a === b) in front of its replacement. */
function pending(base, cur){
  const out = []; let delta = 0;
  for (const e of diff(base, cur)) {
    const a = e.p + delta;
    if (e.d) out.push({kind:'del', a, b:a, text:e.d, bp:e.p, d:e.d, i:e.i});
    if (e.i) out.push({kind:'ins', a, b:a + e.i.length, text:e.i, bp:e.p, d:e.d, i:e.i});
    delta += e.i.length - e.d.length;
  }
  return out;
}

/* Overleaf update ops that turn the text `from` into `to` (sharejs text ops, applied one after the other, so they go
   from the end to the start). An insertion that puts back exactly the text of one of your own tracked deletions at its
   place carries u:true, so Overleaf removes that deletion instead of adding an insertion (undo). */
function trackOps(from, to, changes = [], me = ''){
  const ops = [];
  for (const e of diff(from, to).reverse()) {
    if (e.d) ops.push({p:e.p, d:e.d});
    if (e.i) { const u = !e.d && changes.some(c => typeof c.op?.d === 'string' && c.op.p === e.p && c.op.d.startsWith(e.i) && (!me || String(c.metadata?.user_id || '') === me)); ops.push({p:e.p, i:e.i, ...(u ? {u:true} : {})}); }
  }
  return ops;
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

const api = {anchor, shift, slots, csv, lineHunks, diff, apply, merge3, contains, pending, trackOps};
if (typeof module !== 'undefined' && module.exports) module.exports = api; else root.CortexReview = api;
})(typeof window !== 'undefined' ? window : globalThis);
