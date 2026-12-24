//! What the view knows about the lines: rows, math state, brackets, folds. Everything follows the buffer's line changes, so
//! an edit costs its own lines; colours and rows of text are only worked out for lines on screen.
use crate::wrap::{self, Metrics};
use rc_lang::SpellSpan;
use rc_text::{brackets::Brackets, fold::Folds, highlight::{highlight, math_after, Span}, Buffer, Change, Pos};
use std::{collections::{BTreeSet, HashMap}, ops::Range, sync::Arc};

pub struct Row { pub a: usize, pub b: usize, pub galley: Option<Arc<egui::Galley>> }
/// A line that was on screen: its rows, colours and spelling marks.
pub struct Lay {
    pub rows: Vec<Row>, /// x where rows after the first start
    pub hang: f32,
    /// x of every byte offset (from the start of its row), only for lines with tabs or other than ASCII characters
    xs: Option<Vec<f32>>, cw: f32,
    pub spans: Vec<Span>, math: bool, br_rev: u64, br_sig: u64,
    /// (language revision, caret column if it is on this line) → marks
    pub spell: Option<((u64, Option<usize>), Vec<SpellSpan>)>,
}
impl Lay {
    pub fn row_of(&self, col: usize) -> usize { self.rows.partition_point(|r| r.a <= col).max(1) - 1 }
    pub fn indent(&self, row: usize) -> f32 { if row == 0 { 0.0 } else { self.hang } }
    /// x of `col` (which must lie in `row` or at its end), from the text edge.
    pub fn x(&self, row: usize, col: usize) -> f32 {
        let r = &self.rows[row]; let i = self.indent(row);
        match &self.xs { None => i + (col - r.a) as f32 * self.cw, Some(x) => i + if col == r.b && row + 1 < self.rows.len() { x[x.len() - self.rows.len() + row] } else { x[col] } }
    }
    /// Column of the character edge nearest to `x`. The end of a wrapped row counts as the place before its last character.
    pub fn col_at(&self, l: &str, row: usize, x: f32) -> usize {
        let r = &self.rows[row]; let t = &l[r.a..r.b]; let end = if row + 1 < self.rows.len() { r.b - t.chars().next_back().map_or(0, char::len_utf8) } else { r.b };
        if self.xs.is_none() { return (r.a + ((x - self.indent(row)) / self.cw).round().max(0.0) as usize).min(end); }
        let (mut best, mut d) = (r.a, f32::MAX);
        for (i, _) in t.char_indices().map(|(i, c)| (r.a + i, c)).chain([(end, ' ')]) { if i > end { break; } let k = (self.x(row, i) - x).abs(); if k < d { d = k; best = i; } }
        best
    }
}
pub struct Ln { rows: u32, /// inside math at the start of the line
    math: bool, pub hid: bool, dirty: bool, pub lay: Option<Box<Lay>> }

pub struct Model {
    pub ln: Vec<Ln>, rev: u64, /// address of the lines: another buffer with the same revision is noticed
    src: usize, tops: Vec<u32>, tops_ok: usize, pub m: Metrics, size: f32,
    /// math states have to be checked from `.0`; before `.1` they are unknown
    math: (usize, usize), pub br: Option<Brackets>, pub br_rev: u64,
    folds_ix: Option<Folds>, pub folded: BTreeSet<usize>,
    /// lines that may have a `Lay`
    laid: Range<usize>, widths: HashMap<char, f32>,
}
impl Default for Model { fn default() -> Self { Model { ln: vec![], rev: 0, src: 0, tops: vec![0], tops_ok: 0, m: Metrics { w: 0.0, cw: 0.0, tab: 4 }, size: 0.0, math: (0, 0), br: None, br_rev: 0, folds_ix: None, folded: Default::default(), laid: 0..0, widths: HashMap::new() } } }

/// Several changes as one: (first line, old lines, new lines).
fn union(ch: &[Change]) -> (usize, usize, usize) {
    let (mut s, mut o, mut n) = (ch[0].line, ch[0].old_lines, ch[0].new_lines);
    for c in &ch[1..] { let ns = s.min(c.line); let e = (s + n).max(c.line + c.old_lines); o += (s - ns) + (e - (s + n)); n = e - ns + c.new_lines - c.old_lines; s = ns; }
    (s, o, n)
}
impl Model {
    /// Follows the buffer. `adv` gives the width of characters outside ASCII. Returns false if nothing changed.
    pub fn sync(&mut self, buf: &mut Buffer, m: &Metrics, size: f32, brackets: bool, adv: &dyn Fn(char) -> f32) -> bool {
        let ch = buf.take_changes(); let n = buf.line_count(); let mut did = false;
        let src = buf.lines().as_ptr() as usize; if self.rev == buf.rev() && src != self.src { *self = Model { tops: vec![0], widths: std::mem::take(&mut self.widths), m: self.m.clone(), size: self.size, ..Default::default() }; } self.src = src;
        let known = !ch.is_empty() && ch[0].rev == self.rev + 1 && ch.last().unwrap().rev == buf.rev() && !self.ln.is_empty();
        if self.rev != buf.rev() || self.ln.is_empty() {
            did = true;
            let (s, o, k) = if known { union(&ch) } else { (0, self.ln.len(), n) };
            let new = (0..k).map(|_| Ln { rows: 1, math: false, hid: false, dirty: true, lay: None });
            let first_math = self.ln.get(s).is_some_and(|l| l.math);
            self.ln.splice(s..s + o, new); self.ln[s].math = first_math; debug_assert_eq!(self.ln.len(), n);
            let shift = |i: usize| if i <= s { i } else if i >= s + o { i + k - o } else { s + k };
            self.laid = shift(self.laid.start)..shift(self.laid.end);
            self.math = if self.math.0 < self.math.1 { (self.math.0.min(s), shift(self.math.1).max(s + k)) } else { (s, s + k) };
            if let Some(f) = &mut self.folds_ix { f.splice(s, o, &buf.lines()[s..s + k]); }
            if let Some(b) = &mut self.br { b.splice(buf.lines(), s, o, k); self.br_rev += 1; }
            if !self.folded.is_empty() { self.folded = self.folded.iter().filter_map(|f| if *f <= s || o == k { Some(*f) } else if *f >= s + o { Some(f + k - o) } else { None }).collect(); self.apply_folds(buf); }
            self.rev = buf.rev(); self.tops_ok = self.tops_ok.min(s);
            if *m == self.m && size == self.size { self.wrap(buf, s..s + k, adv); }
        }
        if *m != self.m || size != self.size {
            did = true; if self.size != size || self.m.cw != m.cw { self.widths.clear(); }
            self.m = m.clone(); self.size = size; self.drop_lays(0..0); for l in &mut self.ln { l.dirty = true; } self.wrap(buf, 0..n, adv); self.tops_ok = 0;
        }
        if brackets != self.br.is_some() { self.br = brackets.then(|| Brackets::new(buf.lines())); self.br_rev += 1; did = true; }
        if let Some(b) = &mut self.br { b.update(); }
        did
    }
    fn wrap(&mut self, buf: &Buffer, r: Range<usize>, adv: &dyn Fn(char) -> f32) {
        let mut out = vec![]; let w = &mut self.widths;
        for i in r { let l = &mut self.ln[i]; if !l.dirty { continue; } let t = buf.line(i); l.dirty = false;
            l.rows = if wrap::fits(t, &self.m) { 1 } else { wrap::wrap(t, &self.m, &mut |c| *w.entry(c).or_insert_with(|| adv(c)), &mut out); out.len() as u32 + 1 }; }
    }
    /// Forgets rows and colours of all lines outside `keep`.
    pub fn drop_lays(&mut self, keep: Range<usize>) {
        for i in self.laid.clone() { if !keep.contains(&i) && let Some(l) = self.ln.get_mut(i) { l.lay = None; } }
        self.laid = keep.start.max(self.laid.start)..keep.end.min(self.laid.end); if self.laid.start >= self.laid.end { self.laid = 0..0; }
    }
    /// Forgets the laid out text only (font atlas renewed, colours changed).
    pub fn drop_galleys(&mut self) { for i in self.laid.clone() { if let Some(l) = self.ln.get_mut(i).and_then(|l| l.lay.as_mut()) { for r in &mut l.rows { r.galley = None; } } } }
    /// Keeps the store small after long jumps.
    pub fn trim(&mut self, vis: Range<usize>) { if self.laid.len() > vis.len() + 600 { self.drop_lays(vis.start.saturating_sub(250)..vis.end + 250); } }

    // ---- heights
    /// Visible rows above line `i` (`i` = number of lines: all rows).
    pub fn top(&mut self, i: usize) -> usize {
        let n = self.ln.len(); self.tops.resize(n + 1, 0); let i = i.min(n);
        while self.tops_ok < i { let k = self.tops_ok; self.tops[k + 1] = self.tops[k] + if self.ln[k].hid { 0 } else { self.ln[k].rows }; self.tops_ok += 1; }
        self.tops[i] as usize
    }
    pub fn top_known(&self, i: usize) -> Option<usize> { (i <= self.tops_ok).then(|| self.tops[i] as usize) }
    pub fn rows(&mut self) -> usize { self.top(self.ln.len()) }
    /// Line and row inside it for a visible row number (the last one if `r` is too large).
    pub fn at_row(&mut self, r: usize) -> (usize, usize) {
        let n = self.rows(); let r = r.min(n.max(1) - 1) as u32;
        let i = self.tops.partition_point(|t| *t <= r).max(1) - 1; (i.min(self.ln.len() - 1), (r - self.tops[i]) as usize)
    }

    // ---- lines on screen
    fn math_until(&mut self, buf: &Buffer, i: usize) {
        let mut tmp = vec![];
        while self.math.0 < i.min(self.math.1.max(self.math.0 + 1)) && self.math.0 < self.math.1 {
            let k = self.math.0; let t = buf.line(k); let m = self.ln[k].math;
            let after = if t.bytes().any(|c| c == b'$' || c == b'\\') { math_after(t, m, &mut tmp) } else { m };
            self.math.0 = k + 1; let Some(x) = self.ln.get_mut(k + 1) else { self.math = (0, 0); return };
            // behind the changed lines a state that is right already means that all others are, too
            if k + 1 >= self.math.1 { if x.math == after { self.math = (0, 0); return; } self.math.1 = k + 2; }
            x.math = after;
        }
    }
    /// Rows and colours of line `i`, kept until the line changes.
    pub fn lay(&mut self, buf: &Buffer, i: usize, adv: &dyn Fn(char) -> f32) -> &mut Lay {
        self.math_until(buf, i + 1); let math = self.ln[i].math;
        if self.ln[i].lay.as_ref().is_none_or(|l| l.math != math) {
            let t = buf.line(i); let w = &mut self.widths; let mut adv = |c| *w.entry(c).or_insert_with(|| adv(c));
            let mut st = vec![]; if self.ln[i].rows > 1 { wrap::wrap(t, &self.m, &mut adv, &mut st); }
            let mut rows = Vec::with_capacity(st.len() + 1); let mut a = 0; for b in st.iter().map(|b| *b as usize).chain([t.len()]) { rows.push(Row { a, b, galley: None }); a = b; }
            let xs = (t.contains('\t') || !t.is_ascii()).then(|| {
                let mut v = vec![0.0; t.len() + 1 + rows.len()]; let tab = self.m.tab as f32 * self.m.cw;
                for (k, r) in rows.iter().enumerate() {
                    let mut x = 0.0; for (j, c) in t[r.a..r.b].char_indices() { for q in 0..c.len_utf8() { v[r.a + j + q] = x; } x += if c == '\t' { ((x / tab + 0.001).floor() + 1.0) * tab - x } else if c.is_ascii() { self.m.cw } else { adv(c) }; }
                    if r.b == t.len() { v[r.b] = x; } v[t.len() + 1 + k] = x;
                }
                v
            });
            let mut spans = vec![]; highlight(t, math, &mut spans);
            let hang = wrap::indent(t, self.m.tab) as f32 * self.m.cw;
            self.ln[i].lay = Some(Box::new(Lay { rows, hang, xs, cw: self.m.cw, spans, math, br_rev: 0, br_sig: 0, spell: None }));
            self.laid = if self.laid.is_empty() { i..i + 1 } else { self.laid.start.min(i)..self.laid.end.max(i + 1) };
        }
        let l = self.ln[i].lay.as_mut().unwrap();
        if l.br_rev != self.br_rev {
            l.br_rev = self.br_rev; let sig = self.br.as_ref().map_or(1, |b| b.line(i).iter().fold(7u64, |h, b| (h ^ (b.col as u64 * 8 + (b.cls + 2) as u64)).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23)));
            if sig != l.br_sig { l.br_sig = sig; for r in &mut l.rows { r.galley = None; } }
        }
        l
    }
    /// Inside math at the start of line `i`?
    pub fn math(&mut self, buf: &Buffer, i: usize) -> bool { self.math_until(buf, i + 1); self.ln[i].math }

    // ---- folds
    fn ix(&mut self, buf: &Buffer) -> &mut Folds { self.folds_ix.get_or_insert_with(|| Folds::new(buf.lines())) }
    /// Last hidden line if `i` can be folded.
    pub fn fold_end(&mut self, buf: &Buffer, i: usize) -> Option<usize> { self.ix(buf).ranges().get(&i).copied() }
    pub fn foldable(&mut self, buf: &Buffer) -> bool { !self.ix(buf).ranges().is_empty() }
    pub fn is_folded(&self, i: usize) -> bool { self.folded.contains(&i) }
    fn apply_folds(&mut self, buf: &Buffer) {
        for l in &mut self.ln { l.hid = false; } self.tops_ok = 0;
        let r = self.folds_ix.get_or_insert_with(|| Folds::new(buf.lines())).ranges(); let ln = &mut self.ln;
        self.folded.retain(|f| match r.get(f) { Some(e) => { for l in &mut ln[f + 1..=*e] { l.hid = true; } true } None => false });
    }
    /// Folds or unfolds line `i`; a caret or selection end inside moves to the end of the line.
    pub fn toggle_fold(&mut self, buf: &mut Buffer, i: usize) -> bool {
        let Some(e) = self.fold_end(buf, i) else { return false };
        if !self.folded.remove(&i) { self.folded.insert(i); let s = buf.sel; if [s.anchor, s.head].iter().any(|p| p.line > i && p.line <= e) { buf.sel = rc_text::Sel::caret(Pos::new(i, buf.line(i).len())); } }
        self.apply_folds(buf); true
    }
    pub fn fold_all(&mut self, buf: &mut Buffer) {
        let r = self.ix(buf).ranges().clone(); self.folded = r.keys().copied().filter(|f| !is_document(buf.line(*f))).collect();
        let c = buf.sel.head.line; if let Some(f) = self.folded.iter().find(|f| c > **f && c <= r[f]) { buf.sel = rc_text::Sel::caret(Pos::new(*f, buf.line(*f).len())); }
        self.apply_folds(buf);
    }
    pub fn unfold_all(&mut self, buf: &Buffer) { if !self.folded.is_empty() { self.folded.clear(); self.apply_folds(buf); } }
    /// Opens the folds that hide one of the lines.
    pub fn reveal(&mut self, buf: &Buffer, lines: [usize; 2]) -> bool {
        if !lines.iter().any(|l| self.ln.get(*l).is_some_and(|l| l.hid)) { return false; }
        let r = self.ix(buf).ranges().clone(); self.folded.retain(|f| !r.get(f).is_some_and(|e| lines.iter().any(|l| l > f && l <= e))); self.apply_folds(buf); true
    }
    /// Width of the indentation guides (in characters, whole levels only) of line `i`: blank lines take the smaller one of the lines around them.
    pub fn guide(&self, buf: &Buffer, i: usize) -> usize {
        let ind = |i: usize| { let l = buf.line(i); if l.trim_matches(rc_text::js_space).is_empty() { None } else { Some(wrap::indent(l, self.m.tab) / self.m.tab * self.m.tab) } };
        ind(i).unwrap_or_else(|| { let up = (0..i).rev().find_map(ind); let dn = (i + 1..buf.line_count()).find_map(ind); match (up, dn) { (Some(a), Some(b)) => a.min(b), _ => 0 } })
    }
}
fn is_document(l: &str) -> bool { l.match_indices("\\begin").any(|(i, _)| l[i + 6..].trim_start_matches(rc_text::js_space).starts_with("{document}")) }

#[cfg(test)]
mod tests {
    use super::*;
    use rc_text::Edit;
    /// After any edits the kept state equals a fresh one.
    #[test]
    fn edits_like_fresh() {
        let mut r = 99u64; let mut n = |m: usize| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % m as u64) as usize };
        let parts = ["\n", "\n", "$", "\\[", "\\]", "{", "}", "word word ", "    ", "\\begin{a}\n", "\nx\n\\end{a}", "ä", "\t", "\\section{x}\n", "% c", "\n\n\n", "a long line of text that has to be wrapped somewhere"];
        let mut t = String::new(); for _ in 0..60 { t.push_str(parts[n(parts.len())]); }
        let mut b = Buffer::new(&t); let mut m = Model::default(); let me = Metrics { w: 160.0, cw: 8.0, tab: 4 }; let adv = |_| 9.0;
        for step in 0..3000 {
            for _ in 0..=n(3) {
                let len = b.len(); let (mut a, mut z) = (n(len + 1), 0); z = z.max(a + n(30)).min(len); let t = b.text(); while !t.is_char_boundary(a) { a -= 1; } while !t.is_char_boundary(z) { z += 1; }
                if n(5) == 0 { b.undo(); } else { let x = parts[n(parts.len())]; b.edit(vec![Edit { range: a..if n(2) == 0 { a } else { z }, text: x.into() }], None); }
            }
            m.sync(&mut b, &me, 13.5, true, &adv);
            if n(4) == 0 { let i = n(b.line_count()); m.toggle_fold(&mut b, i); }
            let mut f = Model::default(); let mut c = Buffer::new(&b.text()); f.sync(&mut c, &me, 13.5, true, &adv); f.folded = m.folded.clone(); f.apply_folds(&c);
            assert_eq!(f.folded, m.folded, "step {step}");
            let upto = n(b.line_count() + 1); m.math_until(&b, upto); f.math_until(&c, upto);
            for i in 0..b.line_count() { assert_eq!((m.ln[i].rows, m.ln[i].hid, m.top(i)), (f.ln[i].rows, f.ln[i].hid, f.top(i)), "step {step} line {i}"); if i < upto { assert_eq!(m.ln[i].math, f.ln[i].math, "step {step} math {i} of {upto}"); } }
            if n(9) == 0 { let i = n(b.line_count()); let l = m.lay(&b, i, &adv); let k = l.rows.len() as u32; assert_eq!(k, m.ln[i].rows); }
        }
    }
    #[test]
    fn columns_and_x() {
        let t = "    Größe\tü und so weiter mit vielen Wörtern in der Zeile"; let mut b = Buffer::new(t); let mut m = Model::default(); m.sync(&mut b, &Metrics { w: 160.0, cw: 8.0, tab: 4 }, 13.5, false, &|_| 9.0);
        let l = m.lay(&b, 0, &|_| 9.0); assert!(l.rows.len() > 2); assert_eq!(l.x(0, 4), 32.0); assert_eq!(l.x(1, l.rows[1].a), 32.0);
        for (i, _) in t.char_indices() { let r = l.row_of(i); let x = l.x(r, i); assert_eq!(l.col_at(t, r, x), i, "{i}"); }
        assert_eq!(l.col_at(t, 0, 1e6), l.rows[0].b - 1);
    }
}
