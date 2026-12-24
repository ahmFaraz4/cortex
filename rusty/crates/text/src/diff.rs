//! Text differences: line hunks, the merge of outside changes into open files, the word-wise diff and character merge of
//! Review mode (review.js, `merge3` in index.html), and what changed between two states of a [`Buffer`].
//! All positions are BYTES in UTF-8 text on char boundaries (Overleaf's UTF-16 positions: `review::to_u16`).
use crate::{Buffer, Edit, Pos, Sel, Snapshot};

fn prefix(a: &[u8], b: &[u8]) -> usize {
    const B: usize = 64;
    let mut n = a.chunks_exact(B).zip(b.chunks_exact(B)).take_while(|(x, y)| x == y).count() * B;
    while n < a.len() && n < b.len() && a[n] == b[n] { n += 1; }
    n
}
fn suffix(a: &[u8], b: &[u8]) -> usize {
    const B: usize = 64;
    let mut n = a.rchunks_exact(B).zip(b.rchunks_exact(B)).take_while(|(x, y)| x == y).count() * B;
    while n < a.len() && n < b.len() && a[a.len() - 1 - n] == b[b.len() - 1 - n] { n += 1; }
    n
}
/// Length of the common start (whole characters).
pub fn common_prefix(a: &str, b: &str) -> usize { let mut n = prefix(a.as_bytes(), b.as_bytes()); while !(a.is_char_boundary(n) && b.is_char_boundary(n)) { n -= 1; } n }
/// Length of the common end (whole characters).
pub fn common_suffix(a: &str, b: &str) -> usize { let mut n = suffix(a.as_bytes(), b.as_bytes()); while !(a.is_char_boundary(a.len() - n) && b.is_char_boundary(b.len() - n)) { n -= 1; } n }

/* ---------------- lines ---------------- */

/// `a[s..e]` is replaced by `lines`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk<T> { pub s: usize, pub e: usize, pub lines: Vec<T> }

/// Line diff of two lists of lines (longest common subsequence; one block when the changed part is huge).
pub fn line_hunks<T: PartialEq + Clone>(a: &[T], b: &[T]) -> Vec<Hunk<T>> {
    let p = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let s = a[p..].iter().rev().zip(b[p..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[p..a.len() - s], &b[p..b.len() - s]);
    let (n, m) = (x.len(), y.len());
    if n == 0 && m == 0 { return vec![]; }
    if n == 0 || m == 0 || n * m > 2_500_000 { return vec![Hunk { s: p, e: p + n, lines: y.to_vec() }]; }
    let w = m + 1; let mut l = vec![0u16; (n + 1) * w];                    // LCS table from the end
    for i in (0..n).rev() { for j in (0..m).rev() { l[i * w + j] = if x[i] == y[j] { l[(i + 1) * w + j + 1] + 1 } else { l[(i + 1) * w + j].max(l[i * w + j + 1]) }; } }
    let mut out = vec![]; let (mut i, mut j) = (0, 0); let mut cur: Option<Hunk<T>> = None;
    while i < n || j < m {
        if i < n && j < m && x[i] == y[j] { out.extend(cur.take()); i += 1; j += 1; continue; }
        let h = cur.get_or_insert_with(|| Hunk { s: p + i, e: p + i, lines: vec![] });
        if j < m && (i >= n || l[i * w + j + 1] >= l[(i + 1) * w + j]) { h.lines.push(y[j].clone()); j += 1; } else { i += 1; h.e = p + i; }
    }
    out.extend(cur); out
}

/// Result of [`merge3`]: the merged text and the editor's lines that had to give way ("" = nothing lost).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged { pub text: String, pub lost: String }

/// Three-way merge by lines for OUTSIDE changes of an open file: `base` = text last read or written, `mine` = the editor,
/// `theirs` = the disk. Where both touched the same lines the disk wins and the editor's lines are returned in `lost`
/// (the app copies them to the clipboard). Two insertions at the same place keep both, theirs first.
pub fn merge3(base: &str, mine: &str, theirs: &str) -> Merged {
    let whole = |t: &str| Merged { text: t.into(), lost: String::new() };
    if mine == base { return whole(theirs); }
    if theirs == base || theirs == mine { return whole(mine); }
    let split = |t| str::split(t, '\n').collect::<Vec<&str>>();
    let o = split(base);
    let mut all: Vec<(bool, Hunk<&str>)> = line_hunks(&o, &split(mine)).into_iter().map(|h| (true, h)).chain(line_hunks(&o, &split(theirs)).into_iter().map(|h| (false, h))).collect();
    all.sort_by_key(|(_, h)| (h.s, h.e));
    fn run<'a>(o: &[&'a str], mine: bool, g: &[(bool, Hunk<&'a str>)], gs: usize, ge: usize) -> Vec<&'a str> {
        let mut r = vec![]; let mut k = gs;
        for (_, h) in g.iter().filter(|x| x.0 == mine) { r.extend(&o[k..h.s]); r.extend(&h.lines); k = h.e; }
        r.extend(&o[k..ge]); r
    }
    let (mut out, mut lost): (Vec<&str>, Vec<String>) = (vec![], vec![]); let (mut pos, mut g) = (0, 0);
    while g < all.len() {
        let (gs, mut ge, mut k) = (all[g].1.s, all[g].1.e, g + 1);
        while k < all.len() && { let h = &all[k].1; h.s < ge || (h.s == ge && (h.s == h.e || ge == gs)) || h.s == gs } { ge = ge.max(all[k].1.e); k += 1; }
        let grp = &all[g..k]; let (m, t) = (grp.iter().any(|x| x.0), grp.iter().any(|x| !x.0));
        out.extend(&o[pos..gs]);
        if !m { out.extend(run(&o, false, grp, gs, ge)); } else if !t { out.extend(run(&o, true, grp, gs, ge)); }
        else if grp.iter().all(|(_, h)| h.s == h.e) { for side in [false, true] { for (_, h) in grp.iter().filter(|x| x.0 == side) { out.extend(&h.lines); } } }
        else { let (rm, rt) = (run(&o, true, grp, gs, ge), run(&o, false, grp, gs, ge)); if rm != rt { lost.push(rm.join("\n")); } out.extend(rt); }
        pos = ge; g = k;
    }
    out.extend(&o[pos..]);
    Merged { text: out.join("\n"), lost: lost.join("\n…\n") }
}

/// Puts new text into a buffer as one undo step made of the changed lines only: caret and selection stay at their text,
/// marks and caches outside the changed lines are not touched. Returns false if nothing changed.
pub fn set_text(buf: &mut Buffer, new: &str) -> bool {
    let old = buf.text(); if &*old == new { return false; }
    let (o, n): (Vec<&str>, Vec<&str>) = (old.split('\n').collect(), new.split('\n').collect());
    let mut st = vec![0usize]; for l in &o { st.push(st[st.len() - 1] + l.len() + 1); }
    // a hunk as a byte range; a block at the very end of the text takes the line break in front of it
    let mut edits: Vec<Edit> = vec![];
    for h in line_hunks(&o, &n) {
        let mut t = h.lines.join("\n"); let (mut a, mut e) = (st[h.s], st[h.e]);
        if h.e < o.len() { if !h.lines.is_empty() { t.push('\n'); } }
        else if h.s == 0 { e -= 1; }                                       // everything is replaced
        else { a -= 1; e -= 1; if !h.lines.is_empty() { t.insert(0, '\n'); } }
        let d = &old[a..e]; let p = common_prefix(d, &t); let s = common_suffix(&d[p..], &t[p..]);
        let (a, e, t) = (a + p, e - s, &t[p..t.len() - s]);
        match edits.last_mut() { Some(l) if l.range.end == a => { l.range.end = e; l.text.push_str(t); } _ => if e > a || !t.is_empty() { edits.push(Edit { range: a..e, text: t.into() }); } }
    }
    let map = |c: usize| { let mut d = 0isize; for e in &edits { if c <= e.range.start { break; } if c < e.range.end { return (c as isize + d).min(e.range.start as isize + d + e.text.len() as isize) as usize; } d += e.text.len() as isize - e.range.len() as isize; } (c as isize + d) as usize };
    let sel = buf.sel; let (x, y) = (buf.offset(sel.anchor), buf.offset(sel.head)); let (x, y) = (map(x), map(y));
    // positions in the new text
    let at = |mut c: usize| { while !new.is_char_boundary(c) { c -= 1; } let b = &new[..c]; Pos::new(b.matches('\n').count(), c - b.rfind('\n').map_or(0, |i| i + 1)) };
    let after = Sel { anchor: at(x), head: at(y) };
    buf.break_undo(); buf.edit(edits, Some(after)); buf.break_undo(); true
}

/* ---------------- one change between two states of a buffer ---------------- */

/// The text from `start` to `old_end` became the text from `start` to `new_end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delta { pub start: Pos, pub old_end: Pos, pub new_end: Pos }
impl Delta {
    /// Moves a position at or behind the changed text.
    pub fn after(&self, p: Pos) -> Pos {
        if p.line == self.old_end.line { Pos::new(self.new_end.line, self.new_end.col + p.col - self.old_end.col) } else { Pos::new(p.line + self.new_end.line - self.old_end.line, p.col) }
    }
}
/// Compares two snapshots; unchanged lines are recognised by their pointer, so this is fast for long files. `caret` = the
/// caret after typing: tells which of several equal letters was typed.
pub fn delta(old: &Snapshot, new: &Snapshot, caret: Option<Pos>) -> Option<Delta> {
    if old.rev == new.rev { return None; }
    let (o, n) = (&old.lines[..], &new.lines[..]); let eq = |i: usize, j: usize| std::sync::Arc::ptr_eq(&o[i], &n[j]) || o[i] == n[j];
    let lim = o.len().min(n.len());
    let smax = caret.map_or(lim, |c| n.len().saturating_sub(c.line + 1).min(lim));
    let (mut p, mut s) = (0, 0);
    if caret.is_none() { while p < lim && eq(p, p) { p += 1; } }
    while s < smax.min(lim - p) && eq(o.len() - 1 - s, n.len() - 1 - s) { s += 1; }
    if caret.is_some() { while p < lim - s && eq(p, p) { p += 1; } }
    if p + s == o.len() && p + s == n.len() { return None; }
    // both sides need at least one line, so that a whole inserted or removed line shows up with its line break
    if p + s == lim { if s > 0 { s -= 1; } else { p -= 1; } }
    let (a, b) = (o[p..o.len() - s].join("\n"), n[p..n.len() - s].join("\n"));
    let (x, y);
    match caret {
        Some(c) => {
            let k = if c.line < p { 0 } else { n[p..c.line.min(n.len() - s)].iter().map(|l| l.len() + 1).sum::<usize>() + c.col };
            let rest = &b[b.floor_char_boundary(k.min(b.len()))..]; y = common_suffix(&a, rest); x = common_prefix(&a[..a.len() - y], &b[..b.len() - y]);
        }
        None => { x = common_prefix(&a, &b); y = common_suffix(&a[x..], &b[x..]); }
    }
    let at = |t: &str, k: usize| { let h = &t[..k]; Pos::new(p + h.matches('\n').count(), k - h.rfind('\n').map_or(0, |i| i + 1)) };
    Some(Delta { start: at(&a, x), old_end: at(&a, a.len() - y), new_end: at(&b, b.len() - y) })
}

/* ---------------- characters and words (Review mode) ---------------- */

/// Myers' O((n+m)·D) diff → replaced ranges (as, ae, bs, be), or `None` when more than `max` steps are needed.
fn seq_diff<T: PartialEq>(a: &[T], b: &[T], max: usize) -> Option<Vec<[usize; 4]>> {
    let (n, m, off) = (a.len() as isize, b.len() as isize, max as isize + 1);
    let mut v = vec![0isize; 2 * max + 3]; let mut trace: Vec<Vec<isize>> = vec![]; let mut found = None;
    'o: for d in 0..=max as isize {
        trace.push(v[(off - d - 1) as usize..=(off + d + 1) as usize].to_vec());
        let mut k = -d;
        while k <= d {
            let mut x = if k == -d || (k != d && v[(off + k - 1) as usize] < v[(off + k + 1) as usize]) { v[(off + k + 1) as usize] } else { v[(off + k - 1) as usize] + 1 };
            let mut y = x - k;
            while x < n && y < m && y >= 0 && a[x as usize] == b[y as usize] { x += 1; y += 1; }
            v[(off + k) as usize] = x;
            if x >= n && y >= m { found = Some(d); break 'o; }
            k += 2;
        }
    }
    // walk back: every step is one deleted or inserted element; neighbouring steps form one range
    let mut steps = vec![]; let (mut x, mut y, mut d) = (n, m, found?);
    while d > 0 {
        let v = &trace[d as usize]; let at = |k: isize| v[(k + d + 1) as usize]; let k = x - y;
        let down = k == -d || (k != d && at(k - 1) < at(k + 1)); let pk = if down { k + 1 } else { k - 1 };
        let px = at(pk); let py = px - pk;
        steps.push((px as usize, py as usize, !down)); (x, y) = (px, py); d -= 1;
    }
    let mut out: Vec<[usize; 4]> = vec![];
    for (a, b, del) in steps.into_iter().rev() {
        let (ae, be) = (a + del as usize, b + !del as usize);
        match out.last_mut() { Some(l) if l[1] == a && l[3] == b => { l[1] = ae; l[3] = be; } _ => out.push([a, ae, b, be]) }
    }
    Some(out)
}

/// At `p` the text `d` is replaced by `i`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEdit { pub p: usize, pub d: String, pub i: String }
impl TextEdit { pub fn new(p: usize, d: &str, i: &str) -> Self { TextEdit { p, d: d.into(), i: i.into() } } fn end(&self) -> usize { self.p + self.d.len() } }

pub(crate) fn is_word(c: char) -> bool { c.is_alphanumeric() || c == '_' }
fn is_space(c: char) -> bool { c.is_whitespace() && c != '\u{85}' || c == '\u{feff}' }
/// words, runs of white space, single other characters
fn tokens(t: &str) -> Vec<&str> {
    let mut out = vec![]; let mut a = 0; let mut last = 0u8;
    for (i, c) in t.char_indices() { let k = if is_word(c) { 1 } else if is_space(c) { 2 } else { 3 }; if i > a && (k != last || k == 3) { out.push(&t[a..i]); a = i; } last = k; }
    if a < t.len() { out.push(&t[a..]); } out
}
fn chars(t: &str) -> Vec<&str> { t.char_indices().map(|(i, c)| &t[i..i + c.len_utf8()]).collect() }
fn ends(l: &[&str]) -> Vec<usize> { let mut o = vec![0]; for x in l { o.push(o[o.len() - 1] + x.len()); } o }

/// a → b as sorted edits that do not touch. `raw`: exact by characters (the merge needs the same edit to look the same in
/// two diffs). Otherwise readable like typed suggestions: whole words where words were replaced, only the typed letters
/// where a word just grew or shrank, short equal pieces between changes absorbed. Large changes go line by line.
pub fn diff(a: &str, b: &str, raw: bool) -> Vec<TextEdit> {
    if a == b { return vec![]; }
    let mut p = common_prefix(a, b); let mut s = common_suffix(&a[p..], &b[p..]);
    if p == a.len() - s || p == b.len() - s { return vec![TextEdit::new(p, &a[p..a.len() - s], &b[p..b.len() - s])]; }
    if !raw {                                                              // both sides changed: whole words at the two ends
        while let Some(c) = a[..p].chars().next_back().filter(|c| is_word(*c)) { p -= c.len_utf8(); }
        while let Some(c) = a[a.len() - s..].chars().next().filter(|c| is_word(*c)) { s -= c.len_utf8(); }
    }
    let (x, y) = (&a[p..a.len() - s], &b[p..b.len() - s]);
    let (ca, cb) = if raw { (chars(x), chars(y)) } else { (tokens(x), tokens(y)) };
    let cut = |l: &[&str], r: &[&str], h: Vec<[usize; 4]>| { let (pa, pb) = (ends(l), ends(r)); h.into_iter().map(|[a0, a1, b0, b1]| TextEdit::new(p + pa[a0], &x[pa[a0]..pa[a1]], &y[pb[b0]..pb[b1]])).collect::<Vec<_>>() };
    let fine = if ca.len() + cb.len() <= 400_000 { seq_diff(&ca, &cb, 300) } else { None };
    let mut e: Vec<TextEdit> = match fine {
        Some(h) => cut(&ca, &cb, h),
        None => {
            // too different for a fine diff: lines, and inside each changed block only its common start and end
            let (la, lb): (Vec<&str>, Vec<&str>) = (x.split_inclusive('\n').collect(), y.split_inclusive('\n').collect());
            match seq_diff(&la, &lb, 3000) {
                Some(h) => cut(&la, &lb, h).into_iter().map(|t| {
                    if t.d.is_empty() || t.i.is_empty() { return t; }
                    let mut q = diff(&t.d, &t.i, true); if q.len() == 1 { let mut z = q.remove(0); z.p += t.p; z } else { t }
                }).collect(),
                None => vec![TextEdit::new(p, x, y)],
            }
        }
    };
    if raw { return e; }
    // a word that only grew or shrank ("war" → "waren"): just the typed letters
    for t in &mut e {
        if t.d.is_empty() || t.i.is_empty() { continue; }
        let q = common_prefix(&t.d, &t.i); let r = common_suffix(&t.d[q..], &t.i[q..]);
        if q + r >= t.d.len().min(t.i.len()) { *t = TextEdit::new(t.p + q, &t.d[q..t.d.len() - r], &t.i[q..t.i.len() - r]); }
    }
    // short gaps without letters between two replacements are absorbed ("a b c" → "x y z" is one edit, not three)
    let mut out: Vec<TextEdit> = vec![];
    for t in e {
        if let Some(l) = out.last_mut() && !(l.d.is_empty() || l.i.is_empty() || t.d.is_empty() || t.i.is_empty()) {
            let eq = &a[l.end()..t.p];
            if eq.encode_utf16().count() <= 4 && !eq.contains(is_word) { l.d = format!("{}{eq}{}", l.d, t.d); l.i = format!("{}{eq}{}", l.i, t.i); continue; }
        }
        out.push(t);
    }
    // an insertion or deletion that could sit one place further right does ("war| sehr" → "war |sehr "), like typing
    for k in 0..out.len() {
        let max = out.get(k + 1).map_or(a.len(), |n| n.p); let t = &out[k];
        if !t.d.is_empty() && !t.i.is_empty() { continue; }
        let del = t.i.is_empty(); let mut x = if del { t.d.clone() } else { t.i.clone() }; let mut q = t.end(); let q0 = q;
        while q < max && let Some(c) = a[q..].chars().next() && x.starts_with(c) && is_space(c) { x.drain(..c.len_utf8()); x.push(c); q += c.len_utf8(); }
        if q > q0 { out[k] = if del { TextEdit { p: q - x.len(), d: x, i: String::new() } } else { TextEdit { p: q, d: String::new(), i: x } }; }
    }
    out
}
/// Applies edits of [`diff`] to the text they were made for.
pub fn apply(t: &str, e: &[TextEdit]) -> String {
    let mut out = String::with_capacity(t.len()); let mut k = 0;
    for x in e { out.push_str(&t[k..x.p]); out.push_str(&x.i); k = x.end(); }
    out.push_str(&t[k..]); out
}

/// Three-way merge by characters for REVIEW mode (review.js `merge3`): separate edits are combined, identical ones taken
/// once, two insertions at the same place keep both (theirs first). Where both changed the same text differently mine wins,
/// because it is only a suggestion that can be rejected. → (text, number of such conflicts)
pub fn merge3_chars(base: &str, mine: &str, theirs: &str) -> (String, usize) {
    if mine == base || mine == theirs { return (theirs.into(), 0); }
    if theirs == base { return (mine.into(), 0); }
    let mut all: Vec<(bool, TextEdit)> = diff(base, mine, true).into_iter().map(|e| (true, e)).chain(diff(base, theirs, true).into_iter().map(|e| (false, e))).collect();
    all.sort_by_key(|(m, e)| (e.p, !e.d.is_empty(), *m));
    let (mut out, mut pos, mut conflicts, mut g) = (String::new(), 0, 0, 0);
    while g < all.len() {
        // the group: edits that touch the same characters; two insertions at the same place also form a group
        let (from, mut end, mut k) = (all[g].1.p, all[g].1.end(), g + 1);
        while k < all.len() && (all[k].1.p < end || (all[k].1.p == from && all[k].1.d.is_empty() == all[g].1.d.is_empty())) { end = end.max(all[k].1.end()); k += 1; }
        let grp = &all[g..k]; let seg = &base[from..end];
        let run = |mine: bool| { let l: Vec<TextEdit> = grp.iter().filter(|x| x.0 == mine).map(|(_, e)| TextEdit { p: e.p - from, ..e.clone() }).collect(); (!l.is_empty()).then(|| apply(seg, &l)) };
        out.push_str(&base[pos..from]);
        match (run(true), run(false)) {
            (Some(m), Some(t)) if m != t => if grp.iter().all(|x| x.1.d.is_empty()) { out += &t; out += &m; } else { conflicts += 1; out += &m; },
            (Some(x), _) | (_, Some(x)) => out += &x,
            _ => {}
        }
        pos = end; g = k;
    }
    out.push_str(&base[pos..]); (out, conflicts)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// small deterministic random numbers
    pub fn rng(mut r: u64) -> impl FnMut(usize) -> usize { move |m| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % m as u64) as usize } }
    fn e(p: usize, d: &str, i: &str) -> TextEdit { TextEdit::new(p, d, i) }

    #[test]
    fn diff_words_exact_and_large() {
        let ok = |a: &str, b: &str| { let e = diff(a, b, false); assert_eq!(apply(a, &e), b); e };
        assert_eq!(ok("Die Messung war gut.", "Die Messung war sehr gut."), [e(16, "", "sehr ")]);
        assert_eq!(ok("Die Messung war gut.", "Die Daten waren gut."), [e(4, "Messung", "Daten"), e(15, "", "en")]);
        assert_eq!(ok("foo bar", "foo baz"), [e(4, "bar", "baz")]);
        assert_eq!(ok("a😀b", "a😁b"), [e(1, "😀", "😁")]); assert_eq!(ok("a 😀 b", "a 😁 b"), [e(2, "😀", "😁")]); assert_eq!(ok("x😀", "x😀😀"), [e(5, "", "😀")]);
        assert_eq!(ok("Grüße", ""), [e(0, "Grüße", "")]);
        let big: String = (0..4000).map(|i| format!("Zeile {i} mit Text\n")).collect();
        ok(&big, &big.split('\n').enumerate().map(|(i, l)| if i % 3 > 0 { l.into() } else { format!("{l}!") }).collect::<Vec<_>>().join("\n"));
        ok(&big, &big.replacen("Zeile 7 ", "Line 7 ", 1).replacen("Zeile 3999", "Z", 1));
        let mut n = rng(99); let mut r = |k| (0..k).map(|_| ['a', 'b', ' ', 'c', '\n', 'ä'][n(6)]).collect::<String>();
        for _ in 0..2000 { let (a, b) = (r(30), r(30)); ok(&a, &b); assert_eq!(apply(&a, &diff(&a, &b, true)), b); }
    }
    #[test]
    fn merge_chars() {
        let m = |a, b, c| merge3_chars(a, b, c); let r = |t: &str, n| (t.to_string(), n);
        assert_eq!(m("a b c d", "a X c d", "a b c Y"), r("a X c Y", 0)); assert_eq!(m("a b c d", "a X c d", "a X c d"), r("a X c d", 0));
        assert_eq!(m("a b c d", "a X c d", "a Z c d"), r("a X c d", 1)); assert_eq!(m("ab", "aXb", "aYb"), r("aYXb", 0));
        assert_eq!(m("Die Messung war gut.", "Die Messung war sehr gut.", "Die Messung war sehr gut. Neu."), r("Die Messung war sehr gut. Neu.", 0));
        let al: Vec<char> = "abcdefghijklmnopqrstuvwxyz  \n".chars().collect(); let mut n = rng(5);
        for _ in 0..300 { let b: String = (0..200).map(|_| al[n(al.len())]).collect(); let (x, y, z) = (&b[..50], &b[50..150], &b[150..]); assert_eq!(merge3_chars(&b, &format!("{x}MINE{y}{z}"), &format!("{x}{y}THEIRS{z}")).0, format!("{x}MINE{y}THEIRS{z}")); }
    }
    #[test]
    fn hunks() {
        let f = |a: &str, b: &str| line_hunks(&a.split(' ').collect::<Vec<_>>(), &b.split(' ').collect::<Vec<_>>()).into_iter().map(|h| (h.s, h.e, h.lines.join(" "))).collect::<Vec<_>>();
        assert_eq!(f("a b c", "a b c"), []); assert_eq!(f("a b c", "a x c"), [(1, 2, "x".into())]); assert_eq!(f("a b c", "a c"), [(1, 2, "".into())]);
        assert_eq!(f("a b c d e", "a X c Y d e"), [(1, 2, "X".into()), (3, 3, "Y".into())]);
    }
    #[test]
    fn merge_lines_like_the_old_app() {
        let m = |a, b, c| { let r = merge3(a, b, c); (r.text, r.lost) }; let r = |t: &str, l: &str| (t.to_string(), l.to_string());
        assert_eq!(m("1\n2\n3", "1\n2\n3", "1\nX\n3"), r("1\nX\n3", ""));                       // only outside
        assert_eq!(m("1\n2\n3", "1\nM\n3", "1\n2\n3"), r("1\nM\n3", ""));                       // only mine
        assert_eq!(m("1\n2\n3\n4\n5", "M\n2\n3\n4\n5", "1\n2\n3\n4\nT"), r("M\n2\n3\n4\nT", "")); // different lines
        assert_eq!(m("1\n2\n3", "1\nM\n3", "1\nT\n3"), r("1\nT\n3", "M"));                      // the same line: the disk wins, mine is returned
        assert_eq!(m("1\n2", "1\nM\n2", "1\nT\n2"), r("1\nT\nM\n2", ""));                       // both inserted at the same place
        assert_eq!(m("1\n2\n3", "1\nX\n3", "1\nX\n3\n4"), r("1\nX\n3\n4", ""));                 // the same change on both sides
        assert_eq!(m("a\nb\nc\nd\ne", "a\nB\nc\nd\nE", "a\nQ\nc\nd\nW"), r("a\nQ\nc\nd\nW", "B\n…\nE"));
    }
    #[test]
    fn delta_between_snapshots() {
        let mut n = rng(17); let mut b = Buffer::new("eins\nzwei\nzwei\n\ndrei ä\nvier");
        for _ in 0..4000 {
            let old = b.snapshot(); let len = b.len(); let t = b.text(); let (mut a, mut z) = (n(len + 1), n(len + 1)); if a > z { std::mem::swap(&mut a, &mut z); } z = z.min(a + 8);
            while !t.is_char_boundary(a) { a -= 1; } while !t.is_char_boundary(z) { z += 1; }
            b.edit(vec![Edit { range: a..z, text: ["", "zwei", "\n", "ä", "zwei\n", "\nzwei"][n(6)].into() }], None);
            let new = b.snapshot();
            for c in [None, Some(b.sel.head)] {
                let Some(d) = delta(&old, &new, c) else { assert_eq!(old.text(), new.text()); continue };
                let o = Buffer::new(&old.text()); let end = Pos::new(usize::MAX, 0);
                // unchanged before and behind, and the positions behind are moved correctly
                assert_eq!(o.slice(Pos::default(), d.start), b.slice(Pos::default(), d.start)); assert_eq!(o.slice(d.old_end, end), b.slice(d.new_end, end));
                assert_eq!(d.after(o.clamp(end)), b.clamp(end));
                if c.is_some() { assert!(d.new_end >= b.sel.head); }
            }
        }
    }
    #[test]
    fn set_text_keeps_the_caret() {
        let mut b = Buffer::new("one\ntwo\nthree\nfour"); b.sel = Sel::caret(Pos::new(2, 3));
        assert!(set_text(&mut b, "zero\none\ntwo\nthree\nFOUR\nfive")); assert_eq!(b.sel.head, Pos::new(3, 3)); assert_eq!(&*b.text(), "zero\none\ntwo\nthree\nFOUR\nfive");
        assert!(b.undo()); assert_eq!(&*b.text(), "one\ntwo\nthree\nfour"); assert!(!b.can_undo()); assert!(!set_text(&mut b, "one\ntwo\nthree\nfour"));
        let mut n = rng(3); let mut r = || { let k = n(9); (0..k).map(|_| ["a", "b", "", "ä b", "c"][n(5)]).collect::<Vec<_>>().join("\n") };
        for _ in 0..3000 { let (x, y) = (r(), r()); let mut b = Buffer::new(&x); b.sel = Sel::caret(b.clamp(Pos::new(3, 1))); set_text(&mut b, &y); assert_eq!(&*b.text(), y, "{x:?}"); while b.undo() {} assert_eq!(&*b.text(), x); }
    }
}
