//! Where Overleaf's comments and tracked changes sit in the local text, and the user's own suggestions (review.js).
//!
//! Overleaf's positions refer to Overleaf's current text ("base"). The local text may already be different, so every item is
//! looked up again: through the line diff where the lines are unchanged, otherwise by its text (comments, insertions) or by
//! the text around it (deletions are not part of the text any more). An item that cannot be placed with confidence is `None`:
//! a missing marker is better than one at the wrong place.
//! Positions are bytes; Overleaf counts UTF-16 code units: [`from_u16`], [`to_u16`].
use crate::{diff::{diff, line_hunks, Delta, TextEdit}, Pos};
use std::collections::{BTreeMap, BTreeSet};

/// Byte offsets of UTF-16 offsets (`None`: behind the end or inside a character).
pub fn from_u16(t: &str, at: &[usize]) -> Vec<Option<usize>> {
    if t.is_ascii() { return at.iter().map(|p| (*p <= t.len()).then_some(*p)).collect(); }
    let mut order: Vec<usize> = (0..at.len()).collect(); order.sort_by_key(|i| at[*i]);
    let mut out = vec![None; at.len()]; let (mut u, mut it) = (0, t.char_indices()); let mut cur = it.next();
    for i in order {
        while u < at[i] && let Some((_, c)) = cur { u += c.len_utf16(); cur = it.next(); }
        if u == at[i] { out[i] = Some(cur.map_or(t.len(), |c| c.0)); }
    }
    out
}
/// UTF-16 offset of a byte offset.
pub fn to_u16(t: &str, byte: usize) -> usize { let h = &t[..byte]; if h.is_ascii() { byte } else { h.encode_utf16().count() } }
pub fn len_u16(t: &str) -> usize { to_u16(t, t.len()) }

/// Line starts of a text, to go from offsets to line and column and back.
pub struct Lines(Vec<usize>, usize);
impl Lines {
    pub fn new(t: &str) -> Self { Lines(std::iter::once(0).chain(t.match_indices('\n').map(|x| x.0 + 1)).collect(), t.len()) }
    pub fn line(&self, off: usize) -> usize { self.0.partition_point(|s| *s <= off) - 1 }
    pub fn pos(&self, off: usize) -> Pos { let l = self.line(off); Pos::new(l, off - self.0[l]) }
    pub fn off(&self, p: Pos) -> usize { self.0.get(p.line).map_or(self.1, |s| (s + p.col).min(self.1)) }
}

/// Something to place: `p` = byte offset in the base, `text` = its text, `del` = tracked deletion (no width).
#[derive(Clone, Debug, PartialEq)]
pub struct Anchor<'a> { pub p: Option<usize>, pub text: &'a str, pub del: bool }

const CTX: usize = 30; const NEAR: usize = 3000;
/// How many characters around the two places agree (up to CTX on each side).
fn context(base: &str, p: usize, e: usize, cur: &str, a: usize, b: usize) -> usize {
    base[..p].chars().rev().zip(cur[..a].chars().rev()).take(CTX).take_while(|(x, y)| x == y).count() + base[e..].chars().zip(cur[b..].chars()).take(CTX).take_while(|(x, y)| x == y).count()
}
/// `n` characters back / forward from `p`.
fn back(t: &str, p: usize, n: usize) -> usize { if n == 0 { p } else { t[..p].char_indices().rev().nth(n - 1).map_or(0, |x| x.0) } }
fn fwd(t: &str, p: usize, n: usize) -> usize { t[p..].char_indices().nth(n).map_or(t.len(), |x| p + x.0) }
/// All starts of `w` in `t` from `from` to `to`, overlapping ones too.
fn finds<'a>(t: &'a str, w: &'a str, from: usize, to: usize) -> impl Iterator<Item = usize> + 'a {
    let mut at = from; std::iter::from_fn(move || { let k = at + t.get(at..)?.find(w)?; at = fwd(t, k, 1).max(k + 1); (k <= to).then_some(k) })
}

/// Places items in `cur`: byte ranges, or `None`. `base` = Overleaf's text; if it is unknown only what is unmistakable.
pub fn anchor(base: Option<&str>, cur: &str, items: &[Anchor]) -> Vec<Option<(usize, usize)>> {
    let Some(base) = base else {
        return items.iter().map(|it| {
            if it.del || it.text.is_empty() { return None; } let n = it.text.len();
            if let Some(p) = it.p && cur.get(p..).is_some_and(|t| t.starts_with(it.text)) { return Some((p, p + n)); }
            let k = cur.find(it.text)?; finds(cur, it.text, k, cur.len()).nth(1).is_none().then_some((k, k + n))
        }).collect();
    };
    let valid = |it: &Anchor| it.p.filter(|p| base.get(*p..).is_some_and(|t| it.del || !it.text.is_empty() && t.starts_with(it.text)));
    if base == cur { return items.iter().map(|it| valid(it).map(|p| (p, p + if it.del { 0 } else { it.text.len() }))).collect(); }
    if items.is_empty() { return vec![]; }
    let (bl, cl) = (Lines::new(base), Lines::new(cur));
    let h = line_hunks(&base.split('\n').collect::<Vec<_>>(), &cur.split('\n').collect::<Vec<_>>());
    // line of base → (line of cur, unchanged?)
    let map = |l: usize| { let mut d = 0isize; for h in &h { if l < h.s { break; } if l < h.e { let at = (h.s as isize + d) as usize; return ((at + l - h.s).min(at + h.lines.len().saturating_sub(1)), false); } d += h.lines.len() as isize - (h.e - h.s) as isize; } ((l as isize + d) as usize, true) };
    items.iter().map(|it| {
        let p = valid(it)?; let n = if it.del { 0 } else { it.text.len() };
        let (l1, l2) = (bl.line(p), bl.line(p + n)); let ((m1, ok1), (m2, ok2)) = (map(l1), map(l2));
        let a = cl.0[m1.min(cl.0.len() - 1)] + p - bl.0[l1];
        if ok1 && ok2 && m2 - m1 == l2 - l1 && cur.get(a..).is_some_and(|t| it.del || t.starts_with(it.text)) { return Some((a, a + n)); }
        let guess = cur.floor_char_boundary(a.min(cur.len())); let (from, to) = (back(cur, guess, NEAR), fwd(cur, guess, NEAR));
        let mut best: Option<(usize, usize, usize)> = None;               // place, agreement, distance
        let mut try_at = |k: usize| { let (s, d) = (context(base, p, p + n, cur, k, k + n), k.abs_diff(guess)); if best.is_none_or(|b| s > b.1 || s == b.1 && d < b.2) { best = Some((k, s, d)); } };
        if it.del {
            // a piece of the text before or after the deletion gives the candidates
            for c in [12, 6] {
                let (l, r) = (&base[back(base, p, c)..p], &base[p..fwd(base, p, c)]); let long = |t: &str| t.chars().nth(5).is_some(); let mut any = false;
                if long(l) { for k in finds(cur, l, from, to) { try_at(k + l.len()); any = true; } }
                if long(r) { for k in finds(cur, r, from, to) { try_at(k); any = true; } }
                if any { break; }
            }
            return best.filter(|b| b.1 >= 12).map(|b| (b.0, b.0));
        }
        for k in finds(cur, it.text, from, to) { try_at(k); }
        let room = base[..p].chars().rev().take(CTX).count() + base[p + n..].chars().take(CTX).count();
        best.filter(|b| it.text.chars().nth(19).is_some() || b.1 >= room.min(6)).map(|b| (b.0, b.0 + n))
    }).collect()
}

/// One edit of the text moves an item along. Typing inside makes it longer; an item whose text was removed completely
/// becomes `None`. A deletion mark has `a == b`.
pub fn shift(it: &mut Option<(Pos, Pos)>, h: &Delta) {
    let Some((a, b)) = *it else { return }; let (p, e) = (h.start, h.old_end);
    *it = if a == b { if a >= e { Some((h.after(a), h.after(a))) } else if a > p { None } else { *it } }
        else if b <= p { *it } else if a >= e { Some((h.after(a), h.after(b))) } else if a >= p && b <= e { None }
        else if a <= p && b >= e { Some((a, h.after(b))) } else if a < p { Some((a, p)) } else { Some((h.new_end, h.after(b))) };        // partly removed: the rest stays marked
}

/// A suggestion of the user that is not on Overleaf yet: bytes `a..b` of the current text (a deletion is a point in front
/// of its replacement); `bp`, `d`, `i`: the whole edit in the text before (`d` at `bp` was replaced by `i`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending { pub del: bool, pub a: usize, pub b: usize, pub bp: usize, pub d: String, pub i: String }
impl Pending { pub fn text(&self) -> &str { if self.del { &self.d } else { &self.i } } }
/// The user's own edits, as items in the current text: `base` = the text before them.
pub fn pending(base: &str, cur: &str) -> Vec<Pending> {
    let mut out = vec![]; let mut delta = 0isize;
    for TextEdit { p, d, i } in diff(base, cur, false) {
        let a = (p as isize + delta) as usize; delta += i.len() as isize - d.len() as isize; let (nd, ni) = (d.is_empty(), i.is_empty());
        if !nd { out.push(Pending { del: true, a, b: a, bp: p, d: d.clone(), i: i.clone() }); }
        if !ni { out.push(Pending { del: false, a, b: a + i.len(), bp: p, d, i }); }
    }
    out
}
/// `theirs` already holds every edit of base → mine, untouched: did an update arrive although its answer was lost?
pub fn contains(base: &str, mine: &str, theirs: &str) -> bool {
    let p = pending(base, mine);
    diff(mine, theirs, true).iter().all(|e| { let end = e.p + e.d.len(); p.iter().all(|x|
        if x.del { !(e.p <= x.a && end >= x.a && (!e.d.is_empty() || e.p == x.a)) } else { !(e.p < x.b && end > x.a) && !(e.d.is_empty() && e.p > x.a && e.p < x.b) }) })
}

/// One component of an Overleaf text update; `p` in UTF-16 units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op { Insert { p: usize, i: String, /// takes back a tracked deletion (`u: true`)
    undo: bool }, Delete { p: usize, d: String }, Comment { p: usize, c: String, t: String } }
/// A tracked deletion of the user on Overleaf (`p` in UTF-16 units).
pub struct OwnDeletion<'a> { pub p: usize, pub d: &'a str }
/// Update that turns `from` into `to`, from the end to the start. An insertion that puts back exactly the text of one of the
/// user's own tracked deletions removes that deletion instead of adding an insertion.
pub fn track_ops(from: &str, to: &str, own: &[OwnDeletion]) -> Vec<Op> {
    let mut out = vec![];
    for TextEdit { p, d, i } in diff(from, to, false).into_iter().rev() {
        let p = to_u16(from, p); let undo = d.is_empty() && own.iter().any(|c| c.p == p && c.d.starts_with(&i));
        if !d.is_empty() { out.push(Op::Delete { p, d }); } if !i.is_empty() { out.push(Op::Insert { p, i, undo }); }
    }
    out
}

/// Colour slot per author: the same for a user every time, different users differ as long as there are free slots.
pub fn slots<'a>(users: impl IntoIterator<Item = &'a str>, n: usize) -> BTreeMap<String, usize> {
    let (mut out, mut used) = (BTreeMap::new(), BTreeSet::new());
    for id in users.into_iter().collect::<BTreeSet<_>>() {
        let mut k = id.encode_utf16().fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32)) as usize % n;
        for _ in 0..n { if !used.contains(&k) { break; } k = (k + 1) % n; }
        used.insert(k); out.insert(id.to_string(), k);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{diff::delta, Buffer, Edit, Sel};
    const BASE: &str = "Intro line\nThe dose is measured here.\nSome other text with dose in it.\n\nFinal paragraph about the result.\n";
    fn find(t: &str, s: &str) -> usize { t.find(s).unwrap() }
    fn at(s: &str) -> Anchor<'_> { Anchor { p: BASE.find(s), text: s, del: false } }
    fn it(p: usize, text: &str, del: bool) -> Anchor<'_> { Anchor { p: Some(p), text, del } }
    fn one(cur: &str, i: Anchor) -> Option<usize> { anchor(Some(BASE), cur, &[i])[0].map(|x| x.0) }
    fn shown<'a>(cur: &'a str, i: Anchor) -> Option<&'a str> { anchor(Some(BASE), cur, &[i])[0].map(|(a, b)| &cur[a..b]) }

    #[test]
    fn same_text() { let m = find(BASE, "measured"); assert_eq!(anchor(Some(BASE), BASE, &[at("measured")]), [Some((m, m + 8))]); assert_eq!(one(BASE, it(3, "measured", false)), None); assert_eq!(one(BASE, it(9999, "x", true)), None); }
    #[test]
    fn lines_added_or_removed_elsewhere() {
        let cur = format!("New first line\n{}", BASE.replace("Intro line\n", "Intro line\nanother dose\n"));
        assert_eq!(one(&cur, it(BASE.rfind("dose").unwrap(), "dose", false)), cur.rfind("dose"));
        assert_eq!(one(&cur, it(find(BASE, "measured"), "not ", true)), cur.find("measured")); assert_eq!(shown(&cur, at("here.\nSome other")), Some("here.\nSome other"));
    }
    #[test]
    fn the_line_itself_was_edited() {
        let cur = BASE.replace("The dose is", "Today the dose is always"); assert_eq!(shown(&cur, at("measured")), Some("measured")); assert_eq!(one(&cur, at("dose")), cur.find("dose"));
        let c2 = BASE.replace("The dose is measured here.", "The dose is measured here, twice."); assert_eq!(one(&c2, it(find(BASE, "measured"), "never ", true)), c2.find("measured"));
    }
    #[test]
    fn removed_text_is_not_placed_somewhere_else() {
        assert_eq!(one(&BASE.replace("measured", "computed"), at("measured")), None); assert_eq!(one(&BASE.replace("The dose is measured here.", "Nothing."), at("dose")), None);
        assert_eq!(one("Completely different", it(find(BASE, "measured"), "x", true)), None); assert_eq!(one("", at("measured")), None);
    }
    #[test]
    fn unknown_base() {
        let f = |i| anchor(None, BASE, &[i])[0].map(|x| x.0); let m = BASE.find("measured");
        assert_eq!(f(at("measured")), m); assert_eq!(f(it(0, "measured", false)), m); assert_eq!(f(Anchor { p: None, text: "measured", del: false }), m); assert_eq!(f(it(0, "dose", false)), None); assert_eq!(f(it(5, "x", true)), None);
    }
    #[test]
    fn typing_moves_items() {
        let run = |old: &str, (a, z, t): (usize, usize, &str), (x, y): (usize, usize)| {
            let mut b = Buffer::new(old); let s = b.snapshot(); b.edit(vec![Edit { range: a..z, text: t.into() }], None);
            let mut i = Some((Pos::new(0, x), Pos::new(0, y))); shift(&mut i, &delta(&s, &b.snapshot(), Some(b.sel.head)).unwrap()); i.map(|(a, b)| (a.col, b.col))
        };
        assert_eq!(run("abc def", (0, 0, "X"), (4, 7)), Some((5, 8))); assert_eq!(run("abc def", (7, 7, "X"), (4, 7)), Some((4, 7)));       // before; right behind
        assert_eq!(run("abc def", (4, 4, "X"), (4, 7)), Some((5, 8))); assert_eq!(run("abc def", (5, 5, "X"), (4, 7)), Some((4, 8)));       // right in front; inside
        assert_eq!(run("abc def", (4, 7, ""), (4, 7)), None); assert_eq!(run("abc def", (4, 6, ""), (4, 7)), Some((4, 5)));                // removed; partly removed
        assert_eq!(run("aaaa", (2, 2, "a"), (1, 3)), Some((1, 4))); assert_eq!(run("aaaa", (0, 0, "a"), (1, 3)), Some((2, 4)));             // same letters: the caret tells where
        assert_eq!(run("abc", (1, 1, "X"), (2, 2)), Some((3, 3))); assert_eq!(run("abc", (3, 3, "X"), (2, 2)), Some((2, 2)));               // deletion mark
    }
    #[test]
    fn random_typing_outside_keeps_the_text() {
        let mut r = 3u64; let mut n = |k: usize| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % k as u64) as usize };
        for _ in 0..400 {
            let mut b = Buffer::new(BASE); let k = find(BASE, "Some other"); let mut i = Some((b.pos(k), b.pos(k + 10)));
            for _ in 0..15 {
                let (x, y) = i.unwrap(); let (x, y) = (b.offset(x), b.offset(y)); let (lo, hi) = if n(2) > 0 { (0, x) } else { (y, b.len()) };
                let p = lo + n(hi - lo + 1); let t = b.text(); let s = b.snapshot();
                if n(2) > 0 { let w = &"Some ote\n"[n(8)..]; let w = &w[..w.len().min(1 + n(3))]; b.edit(vec![Edit { range: p..p, text: w.into() }], None); } else { let q = (p + n(4)).min(hi); if q == p { continue; } b.sel = Sel::default(); b.edit(vec![Edit { range: p..q, text: "".into() }], None); }
                if let Some(d) = delta(&s, &b.snapshot(), Some(b.sel.head)) { shift(&mut i, &d); }
                let (x, y) = i.unwrap(); assert_eq!(b.slice(x, y), "Some other", "{t:?}");
            }
        }
    }
    #[test]
    fn colours() { let a = slots(["u1", "u2", "u3"], 6); assert_eq!(a.values().collect::<BTreeSet<_>>().len(), 3); assert_eq!(slots(["u3", "u2", "u1", "u1"], 6), a); assert_eq!((slots(["a"], 6)["a"], slots([""], 6)[""]), (1, 0)); }
    #[test]
    fn arrived_after_all() {
        let (b, m) = ("Die Messung war gut.", "Die erste Messung war gut."); let del = "Die war gut.";
        assert!(contains(b, m, m)); assert!(contains(b, m, &format!("{m} Neu."))); assert!(!contains(b, m, b)); assert!(!contains(b, m, &format!("{b} Neu."))); assert!(contains(b, del, del)); assert!(!contains(b, del, b));
    }
    #[test]
    fn pending_and_ops() {
        let b = "Die Messung war gut."; let c = "Die Daten war sehr gut."; let s = String::from;
        assert_eq!(pending(b, c), [Pending { del: true, a: 4, b: 4, bp: 4, d: s("Messung"), i: s("Daten") }, Pending { del: false, a: 4, b: 9, bp: 4, d: s("Messung"), i: s("Daten") }, Pending { del: false, a: 14, b: 19, bp: 16, d: s(""), i: s("sehr ") }]);
        assert_eq!(track_ops(b, c, &[]), [Op::Insert { p: 16, i: s("sehr "), undo: false }, Op::Delete { p: 4, d: s("Messung") }, Op::Insert { p: 4, i: s("Daten"), undo: false }]);
        assert_eq!(track_ops(b, "Die Messung war sehr gut.", &[OwnDeletion { p: 16, d: "sehr " }]), [Op::Insert { p: 16, i: s("sehr "), undo: true }]);
        assert_eq!(track_ops("Größe 😀 x", "Größe 😀 y", &[]), [Op::Delete { p: 9, d: s("x") }, Op::Insert { p: 9, i: s("y"), undo: false }]);
    }
    #[test]
    fn utf16() {
        let t = "aä😀b"; assert_eq!(from_u16(t, &[5, 0, 1, 2, 3, 4, 6]), [Some(8), Some(0), Some(1), Some(3), None, Some(7), None]);
        for (i, _) in t.char_indices() { assert_eq!(from_u16(t, &[to_u16(t, i)]), [Some(i)]); } assert_eq!(len_u16(t), 5);
        let l = Lines::new("a\nbä\n"); assert_eq!((l.pos(5), l.pos(6), l.off(Pos::new(1, 3)), l.off(Pos::new(9, 0))), (Pos::new(1, 3), Pos::new(2, 0), 5, 6));
    }
}
