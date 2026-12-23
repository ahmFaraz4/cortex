//! Foldable places (`foldRanges` in index.html): `\begin{x}` … `\end{x}` and headings up to the next one of the same or a
//! higher level. Each line is scanned once and keeps its few tokens, so an edit rescans only its own lines.
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, PartialEq)]
enum T { Begin(Box<str>), End(Box<str>), Head(u8) }
#[derive(Clone, Debug, Default, PartialEq)]
struct L { t: Option<Box<[T]>>, blank: bool }

/// Fold tokens of a file. `ranges()`: first line → last hidden line.
#[derive(Clone, Debug, Default)]
pub struct Folds { lines: Vec<L>, ranges: Option<BTreeMap<usize, usize>> }

/// Without the comment: `l.replace(/(^|[^\\])%.*$/, '$1')`
pub fn strip_comment(l: &str) -> &str {
    let b = l.as_bytes(); let mut p = 0;
    while let Some(k) = l[p..].find('%') { let k = p + k; if k == 0 || b[k - 1] != b'\\' { return &l[..k]; } p = k + 1; }
    l
}
const HEADS: [&str; 7] = ["part", "chapter", "section", "subsection", "subsubsection", "paragraph", "subparagraph"];
fn scan(line: &str) -> L {
    let blank = line.trim_matches(crate::js_space).is_empty();
    if !line.contains('\\') { return L { t: None, blank }; }
    let l = strip_comment(line); let mut t = vec![]; let mut p = 0;
    while let Some(k) = l[p..].find('\\') {
        let k = p + k + 1; let r = &l[k..]; p = k;
        let (begin, r) = if let Some(r) = r.strip_prefix("begin") { (true, r) } else if let Some(r) = r.strip_prefix("end") { (false, r) } else { continue };
        let Some(r) = r.trim_start_matches(crate::js_space).strip_prefix('{') else { continue }; let Some(e) = r.find('}') else { continue };
        t.push(if begin { T::Begin(r[..e].into()) } else { T::End(r[..e].into()) }); p = l.len() - r.len() + e + 1;
    }
    if let Some(r) = l.trim_start_matches(crate::js_space).strip_prefix('\\') {
        let e = r.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(r.len());
        if let Some(lv) = HEADS.iter().position(|h| *h == &r[..e]) { let r = &r[e..]; let r = r.strip_prefix('*').unwrap_or(r).trim_start_matches(crate::js_space); if r.starts_with(['[', '{']) { t.push(T::Head(lv as u8)); } }
    }
    L { t: (!t.is_empty()).then(|| t.into()), blank }
}
impl Folds {
    pub fn new(lines: &[Arc<str>]) -> Self { Folds { lines: lines.iter().map(|l| scan(l)).collect(), ranges: None } }
    /// `old` lines starting at `at` became `new`.
    pub fn splice(&mut self, at: usize, old: usize, new: &[Arc<str>]) {
        let v: Vec<L> = new.iter().map(|l| scan(l)).collect();
        if self.lines[at..at + old] == v[..] { return; }
        self.lines.splice(at..at + old, v); self.ranges = None;
    }
    /// First line → last hidden line. Worked out only when asked for after a change that matters.
    pub fn ranges(&mut self) -> &BTreeMap<usize, usize> { if self.ranges.is_none() { self.ranges = Some(self.compute()); } self.ranges.as_ref().unwrap() }
    fn compute(&self) -> BTreeMap<usize, usize> {
        let (mut r, n) = (BTreeMap::new(), self.lines.len()); let mut doc_end = n;
        let (mut stack, mut heads): (Vec<(&str, usize)>, Vec<(usize, u8)>) = (vec![], vec![]);
        for (i, l) in self.lines.iter().enumerate() {
            let Some(t) = &l.t else { continue };
            for t in t { match t {
                T::Begin(x) => stack.push((x, i)),
                T::End(x) => { if let Some(k) = stack.iter().rposition(|s| s.0 == &**x) { let s = stack[k].1; stack.truncate(k); if i - s >= 2 { r.entry(s).or_insert(i - 1); } } if &**x == "document" { doc_end = doc_end.min(i); } }
                T::Head(lv) => heads.push((i, *lv)),
            } }
        }
        // the end of a heading is the next heading of the same or a higher level: walk backwards with the last seen per level
        let mut next = [usize::MAX; 7];
        for &(i, lv) in heads.iter().rev() {
            let nx = next[..=lv as usize].iter().min().unwrap(); let mut e = doc_end as isize - 1; if *nx != usize::MAX { e = e.min(*nx as isize - 1); }
            while e > i as isize && self.lines[e as usize].blank { e -= 1; }
            if e > i as isize { r.insert(i, e as usize); }
            next[lv as usize] = i;
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_as_old() {
        let f: serde_json::Value = serde_json::from_str(include_str!("../tests/data/docs.json")).unwrap(); let mut n = 0;
        for d in f.as_array().unwrap() {
            let v: Vec<Arc<str>> = d["t"].as_str().unwrap().split('\n').map(Arc::from).collect();
            let want: BTreeMap<usize, usize> = d["folds"].as_array().unwrap().iter().map(|p| (p[0].as_u64().unwrap() as usize, p[1].as_u64().unwrap() as usize)).collect();
            assert_eq!(*Folds::new(&v).ranges(), want, "{}", d["t"].as_str().unwrap());
            // the same through edits: grow the text line by line from both ends
            let mut f = Folds::new(&v[..1]); for (i, _) in v.iter().enumerate().skip(1) { f.splice(i - 1, 1, &v[i - 1..=i]); f.ranges(); } assert_eq!(*f.ranges(), want); n += 1;
        }
        assert!(n > 100);
    }
}
