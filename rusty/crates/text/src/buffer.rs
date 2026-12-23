//! The text of one open file: one `Arc<str>` per line (without line end). A snapshot for a worker thread costs one pointer
//! copy per line; an edit touches only its own lines, whatever the length of the file.
use std::{ops::Range, sync::Arc, time::{Duration, Instant}};

/// 0-based line, `col` in bytes (always on a char boundary).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos { pub line: usize, pub col: usize }
impl Pos { pub const fn new(line: usize, col: usize) -> Self { Pos { line, col } } }

/// Selection: `anchor` stays, `head` is the caret.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sel { pub anchor: Pos, pub head: Pos }
impl Sel {
    pub fn caret(p: Pos) -> Self { Sel { anchor: p, head: p } }
    pub fn is_empty(&self) -> bool { self.anchor == self.head }
    /// (start, end)
    pub fn range(&self) -> (Pos, Pos) { if self.anchor <= self.head { (self.anchor, self.head) } else { (self.head, self.anchor) } }
}

/// Replacement of a byte range of the whole text.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit { pub range: Range<usize>, pub text: String }

/// What an edit did to the lines: `old_lines` starting at `line` became `new_lines`. Caches and marks shift with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change { pub rev: u64, pub line: usize, pub old_lines: usize, pub new_lines: usize }

/// Immutable copy of the text for worker threads.
#[derive(Clone, Debug)]
pub struct Snapshot { pub rev: u64, pub lines: Arc<Vec<Arc<str>>> }
impl Snapshot { pub fn text(&self) -> String { self.lines.join("\n") } }

#[derive(Clone, Debug)]
struct Step { edits: Vec<(usize, String, String)>, /// selection before / after
    before: Sel, after: Sel, t: Instant, typing: bool }

#[derive(Clone, Debug)]
pub struct Buffer {
    lines: Arc<Vec<Arc<str>>>,
    /// byte offset of each line start; valid up to `starts.len()`, extended on demand
    starts: Vec<usize>,
    rev: u64, text: Option<(u64, Arc<str>)>,
    pub sel: Sel,
    undo: Vec<Step>, redo: Vec<Step>, group: bool,
    changes: Vec<Change>,
}
impl Default for Buffer { fn default() -> Self { Self::new("") } }
fn split(t: &str) -> Vec<Arc<str>> { t.split('\n').map(Arc::from).collect() }

impl Buffer {
    /// `t` must use LF only (see `normalize`).
    pub fn new(t: &str) -> Self { Buffer { lines: Arc::new(split(t)), starts: vec![0], rev: 1, text: None, sel: Sel::default(), undo: vec![], redo: vec![], group: false, changes: vec![] } }
    /// Changes with every edit.
    pub fn rev(&self) -> u64 { self.rev }
    pub fn line_count(&self) -> usize { self.lines.len() }
    pub fn line(&self, i: usize) -> &str { self.lines.get(i).map_or("", |l| l) }
    pub fn line_arc(&self, i: usize) -> Arc<str> { self.lines.get(i).cloned().unwrap_or_else(|| Arc::from("")) }
    pub fn lines(&self) -> &[Arc<str>] { &self.lines }
    pub fn snapshot(&self) -> Snapshot { Snapshot { rev: self.rev, lines: self.lines.clone() } }
    /// The whole text (LF), built once per revision.
    pub fn text(&mut self) -> Arc<str> {
        if self.text.as_ref().is_none_or(|t| t.0 != self.rev) { self.text = Some((self.rev, Arc::from(self.lines.join("\n")))); }
        self.text.as_ref().unwrap().1.clone()
    }
    pub fn len(&mut self) -> usize { let l = self.lines.len() - 1; self.line_start(l) + self.lines[l].len() }
    pub fn is_empty(&self) -> bool { self.lines.len() == 1 && self.lines[0].is_empty() }
    pub fn line_start(&mut self, i: usize) -> usize {
        while self.starts.len() <= i.min(self.lines.len() - 1) { let k = self.starts.len() - 1; self.starts.push(self.starts[k] + self.lines[k].len() + 1); }
        self.starts[i.min(self.lines.len() - 1)]
    }
    pub fn offset(&mut self, p: Pos) -> usize { let p = self.clamp(p); self.line_start(p.line) + p.col }
    pub fn pos(&mut self, off: usize) -> Pos {
        let last = self.lines.len() - 1; self.line_start(last);
        let line = self.starts.partition_point(|s| *s <= off) - 1;
        self.clamp(Pos { line, col: off - self.starts[line] })
    }
    /// Nearest valid position.
    pub fn clamp(&self, p: Pos) -> Pos {
        if p.line >= self.lines.len() { let l = self.lines.len() - 1; return Pos { line: l, col: self.lines[l].len() }; }
        let l = &self.lines[p.line]; let mut c = p.col.min(l.len()); while !l.is_char_boundary(c) { c -= 1; }
        Pos { line: p.line, col: c }
    }
    pub fn slice(&self, a: Pos, b: Pos) -> String {
        let (a, b) = (self.clamp(a.min(b)), self.clamp(a.max(b)));
        if a.line == b.line { return self.lines[a.line][a.col..b.col].into(); }
        let mut s = self.lines[a.line][a.col..].to_string();
        for l in &self.lines[a.line + 1..b.line] { s.push('\n'); s.push_str(l); }
        s.push('\n'); s.push_str(&self.lines[b.line][..b.col]); s
    }
    pub fn selected(&self) -> String { let (a, b) = self.sel.range(); self.slice(a, b) }
    /// Line changes since the last call; the editor widget uses them to keep its caches.
    pub fn take_changes(&mut self) -> Vec<Change> { std::mem::take(&mut self.changes) }

    fn splice(&mut self, a: usize, b: usize, t: &str) -> (String, usize) {
        let (pa, pb) = (self.pos(a), self.pos(b)); let old = self.slice(pa, pb);
        let joined = format!("{}{t}{}", &self.lines[pa.line][..pa.col], &self.lines[pb.line][pb.col..]);
        let new = split(&joined); let n = new.len();
        Arc::make_mut(&mut self.lines).splice(pa.line..=pb.line, new);
        self.starts.truncate(pa.line + 1); self.rev += 1;
        self.changes.push(Change { rev: self.rev, line: pa.line, old_lines: pb.line - pa.line + 1, new_lines: n });
        (old, a + t.len())
    }
    /// Applies edits (byte ranges of the CURRENT text, not overlapping, any order) as one undo step and sets `after`
    /// (default: caret behind the last inserted text). Neighbouring single characters typed quickly join one step.
    pub fn edit(&mut self, mut edits: Vec<Edit>, after: Option<Sel>) {
        edits.sort_by_key(|e| std::cmp::Reverse(e.range.start));
        let before = self.sel; let mut done = vec![]; let mut end = None;
        let single = edits.len() == 1;
        for e in edits { let (a, b) = (e.range.start.min(e.range.end), e.range.end); let (old, z) = self.splice(a, b, &e.text); match &mut end { None => end = Some(z), Some(x) => *x = *x + e.text.len() - old.len() } done.push((a, old, e.text)); }
        if done.is_empty() { return; }
        self.sel = after.unwrap_or_else(|| Sel::caret(Pos::default()));
        if after.is_none() { let p = self.pos(end.unwrap()); self.sel = Sel::caret(p); }
        self.sel = Sel { anchor: self.clamp(self.sel.anchor), head: self.clamp(self.sel.head) };
        self.redo.clear();
        let d = &done[0];
        let typing = single && ((d.1.is_empty() && d.2.chars().count() == 1 && d.2 != "\n") || (d.2.is_empty() && d.1.chars().count() == 1));
        if self.group && let Some(s) = self.undo.last_mut() { s.edits.extend(done); s.after = self.sel; return; }
        // join with the running word: same kind, adjacent, no pause, not after a space
        if typing && let Some(s) = self.undo.last_mut() && s.typing && s.after == before && s.t.elapsed() < Duration::from_millis(1000) {
            let l = s.edits.last().unwrap();
            let ins = l.1.is_empty() && d.1.is_empty() && !(l.2 == " " && d.2 != " "); let del = l.2.is_empty() && d.2.is_empty();
            if ins || del { s.edits.extend(done); s.after = self.sel; s.t = Instant::now(); return; }
        }
        self.undo.push(Step { edits: done, before, after: self.sel, t: Instant::now(), typing });
        if self.undo.len() > 5000 { self.undo.drain(..500); }
    }
    /// Replaces the selection.
    pub fn insert(&mut self, t: &str) { let (a, b) = self.sel.range(); let r = self.offset(a)..self.offset(b); self.edit(vec![Edit { range: r, text: t.into() }], None); }
    /// All edits inside `f` join the previous undo step (autocorrect after a typed space, bracket pairs …).
    pub fn joined<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R { let g = std::mem::replace(&mut self.group, true); let r = f(self); self.group = g; r }
    /// The next typed character starts a new undo step.
    pub fn break_undo(&mut self) { if let Some(s) = self.undo.last_mut() { s.typing = false; } }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    pub fn undo(&mut self) -> bool {
        let Some(s) = self.undo.pop() else { return false };
        for (a, old, new) in s.edits.iter().rev() { self.splice(*a, a + new.len(), old); }
        self.sel = Sel { anchor: self.clamp(s.before.anchor), head: self.clamp(s.before.head) }; self.redo.push(s); true
    }
    pub fn redo(&mut self) -> bool {
        let Some(s) = self.redo.pop() else { return false };
        for (a, old, new) in &s.edits { self.splice(*a, a + old.len(), new); }
        self.sel = Sel { anchor: self.clamp(s.after.anchor), head: self.clamp(s.after.head) }; self.undo.push(Step { typing: false, ..s }); true
    }
}

/// Line ends of a file: text with LF for the buffer, and how to write it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Eol { pub crlf: bool, pub bom: bool }
pub fn normalize(raw: &str) -> (String, Eol) {
    let (bom, t) = match raw.strip_prefix('\u{feff}') { Some(t) => (true, t), None => (false, raw) };
    let crlf = t.matches("\r\n").count() * 2 > t.matches('\n').count();
    (if t.contains('\r') { t.replace("\r\n", "\n").replace('\r', "\n") } else { t.into() }, Eol { crlf, bom })
}
pub fn denormalize(t: &str, e: Eol) -> String { let s = if e.crlf { t.replace('\n', "\r\n") } else { t.into() }; if e.bom { format!("\u{feff}{s}") } else { s } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_undo_redo() {
        let mut b = Buffer::new("one\ntwo\nthree"); b.sel = Sel::caret(Pos::new(1, 3));
        b.insert("X"); b.insert("\n"); b.insert("ä");
        assert_eq!(&*b.text(), "one\ntwoX\nä\nthree"); assert_eq!(b.sel.head, Pos::new(2, 2));
        while b.undo() {} assert_eq!(&*b.text(), "one\ntwo\nthree"); assert_eq!(b.sel.head, Pos::new(1, 3));
        while b.redo() {} assert_eq!(&*b.text(), "one\ntwoX\nä\nthree");
    }
    #[test]
    fn typing_joins_words() {
        let mut b = Buffer::new(""); for c in "hello world".chars() { b.insert(&c.to_string()); }
        assert!(b.undo()); assert_eq!(&*b.text(), "hello "); assert!(b.undo()); assert_eq!(&*b.text(), "");
    }
    #[test]
    fn many_edits_one_step() {
        let mut b = Buffer::new("a a a"); b.edit(vec![Edit { range: 0..1, text: "bb".into() }, Edit { range: 4..5, text: "bb".into() }], None);
        assert_eq!(&*b.text(), "bb a bb"); assert_eq!(b.sel.head.col, 7); b.undo(); assert_eq!(&*b.text(), "a a a"); b.redo(); assert_eq!(&*b.text(), "bb a bb");
    }
    /// Random edits against a plain String.
    #[test]
    fn random_against_string() {
        let (mut b, mut s, mut r) = (Buffer::new("x"), String::from("x"), 12345u64);
        let mut n = |m: usize| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % m as u64) as usize };
        for _ in 0..3000 {
            let (mut a, mut z) = (n(s.len() + 1), n(s.len() + 1)); if a > z { std::mem::swap(&mut a, &mut z); } z = z.min(a + 9);
            while !s.is_char_boundary(a) { a -= 1; } while !s.is_char_boundary(z) { z += 1; }
            let t = ["", "ä", "\n", "ab\ncd\n", "xyz"][n(5)];
            s.replace_range(a..z, t); b.edit(vec![Edit { range: a..z, text: t.into() }], None);
            assert_eq!(b.len(), s.len()); let q = n(s.len() + 1); if s.is_char_boundary(q) { let p = b.pos(q); assert_eq!(b.offset(p), q); }
        }
        assert_eq!(&*b.text(), s); while b.undo() {} assert_eq!(&*b.text(), "x"); while b.redo() {} assert_eq!(&*b.text(), s);
    }
    #[test]
    fn eol() { for t in ["a\r\nb\r\n", "a\nb", "\u{feff}a\r\nb"] { let (l, e) = normalize(t); assert!(!l.contains('\r')); assert_eq!(denormalize(&l, e), t); } }
}
