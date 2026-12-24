//! Marks of changes made by Claude Code or another program (EXT in index.html): shown until the user clicks there. They
//! are only drawn, never part of the text. A mark lies inside one line; it moves with edits and disappears when its text is
//! edited. `g` is one changed place (all its marks go together).
use crate::{diff::{common_prefix, common_suffix, delta, line_hunks, Delta}, Buffer, Pos, Snapshot};

/// Bytes `a..e` of `line`. `del`: lines were removed here (drawn as a dotted underline instead of a background).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark { pub line: usize, pub a: usize, pub e: usize, pub del: bool, g: u32 }

/// Marks of one open file.
#[derive(Clone, Debug, Default)]
pub struct Marks { list: Vec<Mark>, snap: Option<Snapshot>, g: u32 }

/// One edit: marks behind it move along, places that were edited themselves are done.
fn shift(list: &mut Vec<Mark>, h: &Delta) {
    let mut gone = vec![];
    for m in list.iter_mut() {
        let (a, e) = (Pos::new(m.line, m.a), Pos::new(m.line, m.e));
        if h.old_end <= a { let p = h.after(a); *m = Mark { line: p.line, a: p.col, e: p.col + m.e - m.a, ..*m }; } else if h.start < e { gone.push(m.g); }
    }
    if !gone.is_empty() { list.retain(|m| !gone.contains(&m.g)); }
}
/// Replaced blocks of lines (start, end, growth), all in positions of the old text.
fn shift_lines(list: &mut Vec<Mark>, hunks: &[(usize, usize, isize)]) {
    let mut gone = vec![];
    for m in list.iter_mut() {
        let l = m.line; let mut d = 0;
        for &(s, e, grow) in hunks { if e <= l { d += grow; } else if s <= l { gone.push(m.g); } }
        m.line = (l as isize + d) as usize;
    }
    if !gone.is_empty() { list.retain(|m| !gone.contains(&m.g)); }
}

impl Marks {
    pub fn is_empty(&self) -> bool { self.list.is_empty() }
    /// All marks, sorted by line after [`Marks::sync`].
    pub fn all(&self) -> &[Mark] { &self.list }
    /// Marks of one line, for painting.
    pub fn on_line(&self, line: usize) -> impl Iterator<Item = &Mark> { let a = self.list.partition_point(|m| m.line < line); self.list[a..].iter().take_while(move |m| m.line == line) }
    pub fn clear(&mut self) { self.list.clear(); self.snap = None; }
    /// Takes over the user's own typing since the last call. Call it before painting when `buf.rev()` is new; costs nothing
    /// without marks.
    pub fn sync(&mut self, buf: &Buffer) {
        if self.list.is_empty() { self.snap = None; return; }
        match &self.snap { Some(s) if s.rev == buf.rev() => return, Some(s) => if let Some(d) = delta(s, &buf.snapshot(), None) { shift(&mut self.list, &d); }, None => {} }
        self.snap = Some(buf.snapshot());
    }
    /// Marks everything that differs between `was` (the text before the outside change, same as the buffer had) and the
    /// buffer, which holds the new text now. Returns the first changed line (1-based) or 0.
    pub fn changed(&mut self, was: &Snapshot, buf: &Buffer) -> usize {
        let now = buf.snapshot();
        if let Some(s) = &self.snap && !self.list.is_empty() && let Some(d) = delta(s, was, None) { shift(&mut self.list, &d); }
        let (o, n) = (&was.lines[..], &now.lines[..]); let (mut hunks, mut add) = (vec![], vec![]); let (mut d, mut first) = (0isize, 0);
        for h in line_hunks(o, n) {
            let (n0, cnt) = ((h.s as isize + d) as usize, h.lines.len()); self.g += 1; let g = self.g; if first == 0 { first = n0 + 1; }
            let grow = cnt as isize - (h.e - h.s) as isize; hunks.push((h.s, h.e, grow)); d += grow;
            let mut whole = |i: usize, del| add.push(Mark { line: i, a: 0, e: n[i].len(), del, g });
            if cnt == 0 { whole(n0.min(n.len() - 1), true); continue; }                 // lines were deleted: the line that is there now
            if cnt != h.e - h.s { for k in 0..cnt { whole(n0 + k, false); } continue; }
            for k in 0..cnt {                                                           // same number of lines: only the words that changed
                let (x, y) = (&*n[n0 + k], &*o[h.s + k]); if x == y { continue; }
                let mut p = common_prefix(x, y); let mut q = x.len() - common_suffix(&x[p..], &y[p..]);
                if q <= p { add.push(Mark { line: n0 + k, a: 0, e: x.len(), del: true, g }); continue; }
                while let Some(c) = x[..p].chars().next_back().filter(|c| c.is_alphanumeric()) { p -= c.len_utf8(); }
                while let Some(c) = x[q..].chars().next().filter(|c| c.is_alphanumeric()) { q += c.len_utf8(); }
                add.push(Mark { line: n0 + k, a: p, e: q, del: false, g });
            }
        }
        shift_lines(&mut self.list, &hunks); self.list.append(&mut add); self.list.sort_by_key(|m| (m.line, m.a));
        self.snap = Some(now); first
    }
    /// The same with the old text as a string (a file that was not open when it changed).
    pub fn changed_from(&mut self, was: &str, buf: &Buffer) -> usize { let mut s = Buffer::new(was).snapshot(); s.rev = 0; self.changed(&s, buf) }
    /// A click into `line`: the changed places there are seen, all their marks go. Returns true if something changed.
    pub fn click(&mut self, buf: &Buffer, line: usize) -> bool {
        self.sync(buf); let seen: Vec<u32> = self.on_line(line).map(|m| m.g).collect();
        self.list.retain(|m| !seen.contains(&m.g)); !seen.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{diff::set_text, Edit, Sel};
    fn shown(m: &Marks, b: &Buffer) -> Vec<String> { m.all().iter().map(|m| format!("{}{}:{}", if m.del { "-" } else { "" }, m.line, &b.line(m.line)[m.a..m.e])).collect() }
    fn outside(m: &mut Marks, b: &mut Buffer, t: &str) -> usize { let was = b.snapshot(); set_text(b, t); m.changed(&was, b) }
    fn ed(b: &mut Buffer, a: usize, z: usize, t: &str) { b.edit(vec![Edit { range: a..z, text: t.into() }], None); }
    #[test]
    fn marks_words_new_lines_and_deleted_lines() {
        let mut b = Buffer::new("one two three
x
y
last"); let mut m = Marks::default();
        assert_eq!(outside(&mut m, &mut b, "one TWO three
x
y
last"), 1); assert_eq!(shown(&m, &b), ["0:TWO"]);
        assert_eq!(outside(&mut m, &mut b, "one TWO three
x
new line
y
last"), 3); assert_eq!(shown(&m, &b), ["0:TWO", "2:new line"]);
        assert_eq!(outside(&mut m, &mut b, "one TWO three
new line
y
last"), 2); assert_eq!(shown(&m, &b), ["0:TWO", "1:new line", "-1:new line"]);
        assert!(m.click(&b, 1)); assert_eq!(shown(&m, &b), ["0:TWO"]); assert!(!m.click(&b, 2)); assert!(m.click(&b, 0)); assert!(m.is_empty());
        assert_eq!(outside(&mut m, &mut b, "one TWO three
new line
y
last"), 0);
        // letters removed inside a word: the word that is there now
        outside(&mut m, &mut b, "one TWO thee
new line
y
last"); assert_eq!(shown(&m, &b), ["-0:one TWO thee"]);
    }
    #[test]
    fn marks_move_with_typing_and_go_when_edited() {
        let mut b = Buffer::new("ä one two three
x"); let mut m = Marks::default(); outside(&mut m, &mut b, "ä one TWO three
x
new");
        assert_eq!(shown(&m, &b), ["0:TWO", "2:new"]);
        ed(&mut b, 0, 0, "a"); m.sync(&b); assert_eq!(shown(&m, &b), ["0:TWO", "2:new"]);
        ed(&mut b, 4, 4, "\n\n"); m.sync(&b); assert_eq!(shown(&m, &b), ["2:TWO", "4:new"]);                     // Enter in front of it
        ed(&mut b, 3, 6, ""); m.sync(&b); assert_eq!(shown(&m, &b), ["0:TWO", "2:new"]);                         // and back
        let p = b.text().find("TWO").unwrap(); ed(&mut b, p + 3, p + 3, "!"); ed(&mut b, p, p, "?"); m.sync(&b); // several edits at once: one block
        assert_eq!(shown(&m, &b), ["2:new"]);
        let l = b.len(); ed(&mut b, l - 1, l, ""); m.sync(&b); assert!(m.is_empty()); assert!(m.snap.is_some()); m.sync(&b); assert!(m.snap.is_none());
    }
    #[test]
    fn never_out_of_the_text() {
        let mut r = 7u64; let mut n = |k: usize| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % k as u64) as usize };
        let mut b = Buffer::new("a b
c"); let mut m = Marks::default();
        for i in 0..5000 {
            let t = b.text().to_string(); let (mut a, mut z) = (n(t.len() + 1), n(t.len() + 1)); if a > z { std::mem::swap(&mut a, &mut z); } z = z.min(a + 6);
            while !t.is_char_boundary(a) { a -= 1; } while !t.is_char_boundary(z) { z += 1; }
            let x = ["", "ä", "\n", "ab\ncd\n", "xyz ", "a"][n(6)];
            if i % 5 == 0 { let mut t2 = t.clone(); t2.replace_range(a..z, x); outside(&mut m, &mut b, &t2); } else { b.sel = Sel::default(); ed(&mut b, a, z, x); if n(3) > 0 { m.sync(&b); } else { continue; } }
            for k in m.all() { assert!(k.line < b.line_count() && b.line(k.line).get(k.a..k.e).is_some(), "{k:?}"); }
            if i % 37 == 0 { m.click(&b, n(b.line_count())); }
        }
    }
}
