//! Text of one page: characters with boxes, lines, hit test, selection, the word under the mouse, search.
use std::ops::Range;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Rectangle in page coordinates: big points (1/72 inch) from the top-left corner of the visible page, like SyncTeX.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R { pub x0: f32, pub y0: f32, pub x1: f32, pub y1: f32 }
impl R {
    pub fn w(&self) -> f32 { self.x1 - self.x0 }
    pub fn h(&self) -> f32 { self.y1 - self.y0 }
    pub fn contains(&self, x: f32, y: f32) -> bool { x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1 }
    pub fn union(self, o: R) -> R { R { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) } }
}
#[derive(Clone, Copy, Debug)]
pub struct Ch { pub c: char, pub r: R }
/// `range` indexes [`PageText::chars`]; the line break itself is not part of it.
#[derive(Clone, Debug)]
pub struct Line { pub range: Range<usize>, pub r: R }
#[derive(Clone, Debug, Default)]
pub struct PageText { pub chars: Vec<Ch>, pub lines: Vec<Line> }

/// The word under the mouse and up to 4 words before and after it: SyncTeX only knows the line, the editor uses this
/// to put the caret on the exact word (see [`locate_hint`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WordHint { pub word: String, pub before: Vec<String>, pub after: Vec<String> }

/// PDFium reports a hyphen that breaks a word at a line end as U+0002.
pub(crate) const SOFT: char = '\u{2}';
fn is_word(c: char) -> bool { c.is_alphanumeric() || is_combining_mark(c) }
fn words(s: &str) -> Vec<String> { s.nfkc().collect::<String>().split(|c: char| !is_word(c)).filter(|w| !w.is_empty()).map(Into::into).collect() }

impl PageText {
    /// Groups characters into lines: `'\n'` from PDFium ends one, so does a jump up/down or far back to the left.
    pub(crate) fn build(chars: Vec<Ch>) -> PageText {
        let mut t = PageText { chars, lines: vec![] };
        let (mut a, mut r): (usize, Option<R>) = (0, None);
        for i in 0..=t.chars.len() {
            let c = t.chars.get(i).copied();
            let solid = c.is_some_and(|c| c.r.w() > 0.0 && c.c != ' ' && c.c != '\n');
            let brk = match (c, r) {
                (None, _) => true, (Some(c), _) if c.c == '\n' => true,
                // half a line height away from the line so far, both ways (indices and fractions overlap it)
                (Some(c), Some(r)) if solid => c.r.y0 > r.y1 - 0.15 * r.h().min(c.r.h()) || c.r.y1 < r.y0 + 0.15 * r.h().min(c.r.h()),
                _ => false,
            };
            if brk { if let Some(r) = r.take() && a < i { t.lines.push(Line { range: a..i, r }); } a = if c.is_some_and(|c| c.c == '\n') { i + 1 } else { i }; }
            if solid { let c = c.unwrap().r; r = Some(r.map_or(c, |r| r.union(c))); }
        }
        t
    }
    /// Caret position (index into `chars`) nearest to a point, `None` on a page without text.
    pub fn caret_at(&self, x: f32, y: f32) -> Option<usize> {
        let d = |a: f32, b: f32, v: f32| (a - v).max(v - b).max(0.0);
        // a line at the same height wins (dragging right of a short last line selects to its end), then the nearest one
        let l = self.lines.iter().min_by(|a, b| { let s = |l: &Line| { let (dx, dy) = (d(l.r.x0, l.r.x1, x), d(l.r.y0, l.r.y1, y)); if dy == 0.0 && dx < 250.0 { dx * 0.01 } else { 10.0 + dx + dy * 4.0 } }; s(a).total_cmp(&s(b)) })?;
        let mut best = (f32::MAX, l.range.start);
        for i in l.range.clone() { let r = self.chars[i].r; if r.w() <= 0.0 { continue; }
            let mid = (r.x0 + r.x1) / 2.0; let e = (x - mid).abs(); if e < best.0 { best = (e, if x > mid { i + 1 } else { i }); } }
        Some(best.1)
    }
    /// Is there text under the point (for the text cursor and for the word hint)?
    pub fn over_text(&self, x: f32, y: f32) -> bool { self.lines.iter().any(|l| l.r.contains(x, y)) }
    /// One rectangle per line for the characters `range`.
    pub fn rects(&self, range: Range<usize>) -> Vec<R> {
        self.lines.iter().skip_while(|l| l.range.end <= range.start).take_while(|l| l.range.start < range.end).filter_map(|l| {
            let (a, b) = (l.range.start.max(range.start), l.range.end.min(range.end));
            let r = self.chars[a..b].iter().filter(|c| c.r.w() > 0.0).map(|c| c.r).reduce(R::union)?;
            // whole line height, so that a selection has no steps at formulas
            Some(R { y0: l.r.y0, y1: l.r.y1, ..r })
        }).collect()
    }
    /// Text for the clipboard; ligatures are written out.
    pub fn text(&self, range: Range<usize>) -> String {
        let mut s = String::new();
        for c in &self.chars[range.start.min(self.chars.len())..range.end.min(self.chars.len())] { match c.c { SOFT => s.push('-'), '\u{fb00}'..='\u{fb4f}' => s.extend(std::iter::once(c.c).nfkc()), c => s.push(c) } }
        s
    }
    /// The word around caret position `i` (double-click in a PDF without SyncTeX).
    pub fn word_at(&self, i: usize) -> Range<usize> {
        let w = |i: usize| self.chars.get(i).is_some_and(|c| is_word(c.c));
        let (mut a, mut b) = (i, i);
        while a > 0 && w(a - 1) { a -= 1; } while w(b) { b += 1; }
        a..b
    }
    pub fn line_at(&self, i: usize) -> Range<usize> { self.lines.iter().find(|l| i <= l.range.end).map_or(i..i, |l| l.range.clone()) }
    /// `wordAt()` of viewer.js. A word broken over two lines is put together again.
    pub fn hint_at(&self, x: f32, y: f32) -> Option<WordHint> {
        if !self.over_text(x, y) { return None; }
        // without the line break inside words: (char, original index)
        let mut t: Vec<(char, usize)> = Vec::with_capacity(self.chars.len());
        let mut soft = false;
        for (i, c) in self.chars.iter().enumerate() { match c.c { SOFT => soft = true, '\n' if soft => {} '\n' => t.push((' ', i)), c => { soft = false; t.push((c, i)) } } }
        let at = self.caret_at(x, y)?; let at = t.partition_point(|p| p.1 < at);
        let (mut a, mut b) = (at, at);
        while a > 0 && is_word(t[a - 1].0) { a -= 1; } while b < t.len() && is_word(t[b].0) { b += 1; }
        if a == b { return None; }
        let s = |r: Range<usize>| t[r].iter().map(|p| p.0).collect::<String>();
        let before = words(&s(a.saturating_sub(200)..a)); let after = words(&s(b..(b + 200).min(t.len())));
        Some(WordHint { word: s(a..b).nfkc().collect(), before: before[before.len().saturating_sub(4)..].to_vec(), after: after.into_iter().take(4).collect() })
    }
}

/// Finds the clicked word in the source around the SyncTeX `line` (1-based): `locateHint()` of index.html.
/// Returns (line 1-based, byte column).
pub fn locate_hint(text: &str, line: usize, hint: &WordHint) -> Option<(usize, usize)> {
    if hint.word.is_empty() { return None; }
    // only the lines around are needed; `split` is lazy, so a long file costs nothing after them
    let from = line.saturating_sub(9).max(1);
    let lines: Vec<&str> = text.split('\n').skip(from - 1).take(line + 9 - from + 1).collect();
    let get = |n: usize| if n < from { None } else { lines.get(n - from).copied() };
    let w = hint.word.strip_suffix('-').unwrap_or(&hint.word);
    let mut best: Option<(f32, usize, usize)> = None;
    for d in 0..=6usize { for ln in if d == 0 { vec![line] } else { vec![line.wrapping_sub(d), line + d] } {
        if ln == 0 || ln > line + 6 { continue; }
        let Some(src) = get(ln) else { continue }; if src.trim_start().starts_with('%') { continue; }
        for (at, _) in src.match_indices(w) {
            if src[..at].chars().next_back().is_some_and(is_word) { continue; }
            let ctx = |a: usize, b: usize| (a..b).filter_map(get).collect::<Vec<_>>().join(" ");
            let pre = words(&format!("{} {}", ctx(ln.saturating_sub(2).max(1), ln), &src[..at])); let pre = &pre[pre.len().saturating_sub(6)..];
            let post: Vec<String> = words(&format!("{} {}", &src[at + w.len()..], ctx(ln + 1, ln + 3))).into_iter().take(6).collect();
            let mut score = -(d as f32) * 0.6 + if src[at..].starts_with(&hint.word) { 0.5 } else { 0.0 };
            let nb = hint.before.len();
            for (i, b) in hint.before.iter().enumerate() { if pre.contains(b) { score += 1.0 + if (pre.len() + i).checked_sub(nb).and_then(|k| pre.get(k)) == Some(b) { 1.0 } else { 0.0 }; } }
            for (i, a) in hint.after.iter().enumerate() { if post.contains(a) { score += 1.0 + if post.get(i) == Some(a) { 1.0 } else { 0.0 }; } }
            if best.is_none_or(|b| score > b.0) { best = Some((score, ln, at)); }
        }
    } }
    best.map(|b| (b.1, b.2))
}

/// Text folded for searching: lower case, no accents, ligatures written out, words broken by a hyphen joined, every
/// white space one blank. `map[i]` is the index of the original character.
pub(crate) struct Folded { pub text: Vec<char>, pub map: Vec<u32> }
pub(crate) fn fold(chars: impl Iterator<Item = char>) -> Folded {
    let mut f = Folded { text: vec![], map: vec![] }; let mut soft = false;
    for (i, c) in chars.enumerate() {
        if c == SOFT { soft = true; continue; }
        if c.is_whitespace() || c == '\0' { if soft && c == '\n' { continue; } if f.text.last() != Some(&' ') { f.text.push(' '); f.map.push(i as u32); } continue; }
        soft = false;
        // free-standing accents (old font encodings set "¨" and "a" one after the other)
        if matches!(c, '\u{a8}' | '\u{b4}' | '\u{b8}' | '\u{2c6}' | '\u{2dc}' | '\u{2da}') { continue; }
        for d in std::iter::once(c).nfkd().filter(|d| !is_combining_mark(*d)).flat_map(char::to_lowercase).filter(|d| !is_combining_mark(*d)) { f.text.push(d); f.map.push(i as u32); }
    }
    f
}
/// All non-overlapping hits of a folded query, as ranges of original characters.
pub(crate) fn find_all(t: &Folded, q: &[char]) -> Vec<Range<usize>> {
    let mut v = vec![]; if q.is_empty() || t.text.len() < q.len() { return v; }
    let mut i = 0;
    while i + q.len() <= t.text.len() { if t.text[i] == q[0] && t.text[i..i + q.len()] == *q { v.push(t.map[i] as usize..t.map[i + q.len() - 1] as usize + 1); i += q.len(); } else { i += 1; } }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(s: &str) -> Folded { fold(s.chars()) }
    fn q(s: &str) -> Vec<char> { f(s).text }
    #[test]
    fn folding() {
        assert_eq!(q("Größe").iter().collect::<String>(), "große");
        assert_eq!(q("ÉTUDE  été").iter().collect::<String>(), "etude ete");
        assert_eq!(q("eﬃcient ﬁt").iter().collect::<String>(), "efficient fit");
        let t = f("the hyphen\u{2}\nation of words"); assert_eq!(find_all(&t, &q("hyphenation")), vec![4..17]);
        assert_eq!(find_all(&f("aaaa"), &q("aa")).len(), 2);
        assert_eq!(find_all(&f("two\nwords"), &q("two words")), vec![0..9]);
        assert_eq!(find_all(&f("ﬁeld"), &q("fi")), vec![0..1]);
    }
    #[test]
    fn hint_finds_the_word() {
        let src = "% period period\nThe period from the table\ndescribes the data. The period\nis long and the period grows.";
        let h = |w: &str, b: &[&str], a: &[&str]| WordHint { word: w.into(), before: b.iter().map(|s| s.to_string()).collect(), after: a.iter().map(|s| s.to_string()).collect() };
        assert_eq!(locate_hint(src, 2, &h("period", &["The"], &["from", "the"])), Some((2, 4)));
        assert_eq!(locate_hint(src, 2, &h("period", &["long", "and", "the"], &["grows"])), Some((4, 16)));
        assert_eq!(locate_hint(src, 3, &h("data", &[], &[])), Some((3, 14)));
        assert_eq!(locate_hint(src, 3, &h("eriod", &[], &[])), None);
        assert_eq!(locate_hint("a\nüber größe", 2, &h("größe", &["über"], &[])), Some((2, 6)));
        assert_eq!(locate_hint("", 1, &h("x", &[], &[])), None);
        assert_eq!(locate_hint("x", 900, &h("x", &[], &[])), None);
    }
}
