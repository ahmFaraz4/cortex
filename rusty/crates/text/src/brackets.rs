//! Bracket pairs and colours (`brScan` in index.html). Each line keeps its brackets; the pairing over the whole file is
//! only done again when the kind or order of brackets changed, not while typing normal text.
use std::sync::Arc;

const KINDS: [&str; 7] = ["verbatim", "verbatim*", "Verbatim", "Verbatim*", "lstlisting", "minted", "comment"];
/// `cls`: 1–3 = colour by depth, -1 = brace without partner (red), 0 = plain. `mate`: index of the partner or `u32::MAX`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Br { pub col: u32, pub ch: u8, pub cls: i8, pub mate: u32 }
#[derive(Clone, Debug, Default)]
pub struct Brackets { /// first entry of each line in `ent`, one more at the end
    first: Vec<u32>, ent: Vec<Br>, /// verbatim state at the end of each line (0 = none, else index into KINDS + 1)
    state: Vec<u8>, stale: bool }

/// Brackets of one line. `st`: inside a verbatim-like environment at the start; returns the state at the end.
fn scan(l: &str, mut st: u8, out: &mut Vec<Br>) -> u8 {
    let b = l.as_bytes(); let (n, mut i) = (b.len(), 0);
    loop {
        if st > 0 { let end = format!("\\end{{{}}}", KINDS[st as usize - 1]); let Some(k) = l[i..].find(&end) else { return st }; i += k + end.len(); st = 0; }
        while i < n {
            match b[i] {
                b'%' => return 0,
                b'\\' => {
                    let r = &l[i..];
                    if let Some(x) = r.strip_prefix("\\begin{") && let Some(k) = KINDS.iter().position(|k| x.strip_prefix(k).is_some_and(|y| y.starts_with('}'))) { i += 8 + KINDS[k].len(); st = k as u8 + 1; break; }
                    if r.starts_with("\\verb") && !b.get(i + 5).is_some_and(|c| c.is_ascii_alphabetic()) {
                        let s0 = i + if b.get(i + 5) == Some(&b'*') { 6 } else { 5 };
                        let Some(d) = l.get(s0..).and_then(|x| x.chars().next()) else { return 0 };
                        let a = s0 + d.len_utf8(); i = l[a..].find(d).map_or(a, |k| a + k + d.len_utf8()); continue;
                    }
                    i += 1 + l[i + 1..].chars().next().map_or(0, char::len_utf8);
                }
                c @ (b'{' | b'}' | b'[' | b']' | b'(' | b')') => { out.push(Br { col: i as u32, ch: c, cls: 0, mate: u32::MAX }); i += 1; }
                _ => i += 1,
            }
        }
        if st == 0 { return 0; }
    }
}
impl Brackets {
    pub fn new(lines: &[Arc<str>]) -> Self {
        let mut s = Brackets { first: Vec::with_capacity(lines.len() + 1), ent: vec![], state: Vec::with_capacity(lines.len()), stale: true };
        let mut st = 0; for l in lines { s.first.push(s.ent.len() as u32); st = scan(l, st, &mut s.ent); s.state.push(st); } s.first.push(s.ent.len() as u32); s
    }
    /// `old` lines starting at `at` became `lines[at..at + new]`; `lines` is the whole new text.
    pub fn splice(&mut self, lines: &[Arc<str>], at: usize, old: usize, new: usize) {
        let mut st = if at == 0 { 0 } else { self.state[at - 1] };
        let (mut ent, mut cnt, mut state) = (vec![], vec![], vec![]);
        for l in &lines[at..at + new] { let k = ent.len(); st = scan(l, st, &mut ent); cnt.push(ent.len() - k); state.push(st); }
        // a verbatim environment was opened or closed: the lines below change, too
        let mut gone = old; let mut i = at + new; while i < lines.len() && st != self.state[at + gone - 1] { let k = ent.len(); st = scan(&lines[i], st, &mut ent); cnt.push(ent.len() - k); state.push(st); gone += 1; i += 1; }
        let (a, z) = (self.first[at] as usize, self.first[at + gone] as usize);
        if ent.len() == z - a && ent.iter().zip(&self.ent[a..z]).all(|(x, y)| x.ch == y.ch) { for (x, y) in ent.iter().zip(&mut self.ent[a..z]) { y.col = x.col; } }
        else { let d = ent.len() as i64 - (z - a) as i64; self.ent.splice(a..z, ent); if d != 0 { for f in &mut self.first[at + gone..] { *f = (*f as i64 + d) as u32; } } self.stale = true; }
        let mut p = a as u32; let f: Vec<u32> = cnt.iter().map(|c| { let q = p; p += *c as u32; q }).collect();
        self.first.splice(at..at + gone, f); self.state.splice(at..at + gone, state);
    }
    /// Pairs brackets again if needed. Call once before `line` / `mate`.
    pub fn update(&mut self) {
        if !std::mem::take(&mut self.stale) { return; }
        let e = &mut self.ent; let mut stack: Vec<u32> = vec![];
        for i in 0..e.len() {
            e[i].cls = 0; e[i].mate = u32::MAX; let c = e[i].ch;
            if matches!(c, b'{' | b'[' | b'(') { stack.push(i as u32); continue; }
            let want = match c { b'}' => b'{', b']' => b'[', _ => b'(' };
            // [ and ( never pair across an enclosing brace
            let j = stack.iter().rposition(|&o| { let t = e[o as usize].ch; t == want || (c != b'}' && t == b'{') }).filter(|&j| e[stack[j] as usize].ch == want);
            let Some(j) = j else { if c == b'}' { e[i].cls = -1; } continue };
            for &q in &stack[j + 1..] { if e[q as usize].ch == b'{' { e[q as usize].cls = -1; } }
            let (o, d) = (stack[j] as usize, (j % 3) as i8 + 1);
            e[o].cls = d; e[i].cls = d; e[o].mate = i as u32; e[i].mate = o as u32; stack.truncate(j);
        }
        for q in stack { if e[q as usize].ch == b'{' { e[q as usize].cls = -1; } }
    }
    /// Brackets of a line, in order.
    pub fn line(&self, i: usize) -> &[Br] { match (self.first.get(i), self.first.get(i + 1)) { (Some(a), Some(z)) => &self.ent[*a as usize..*z as usize], _ => &[] } }
    /// Is line `i` completely inside a verbatim-like environment?
    pub fn verbatim(&self, i: usize) -> bool { i > 0 && self.state.get(i - 1).is_some_and(|s| *s > 0) }
    /// The bracket right behind the caret, else the one right before it, and its partner: (line, col) of both.
    pub fn at_caret(&self, line: usize, col: usize) -> Option<[(usize, usize); 2]> {
        let find = |c: usize| self.line(line).iter().find(|b| b.col as usize == c && b.mate != u32::MAX);
        let b = find(col).or_else(|| col.checked_sub(1).and_then(find))?;
        let l = self.first.partition_point(|f| *f <= b.mate) - 1;
        Some([(line, b.col as usize), (l, self.ent[b.mate as usize].col as usize)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flat(b: &Brackets, n: usize) -> Vec<(usize, usize, i8, Option<(usize, usize)>)> {
        (0..n).flat_map(|l| b.line(l).iter().map(move |x| (l, x))).map(|(l, x)| (l, x.col as usize, x.cls, (x.mate != u32::MAX).then(|| { let m = b.first.partition_point(|f| *f <= x.mate) - 1; (m, b.ent[x.mate as usize].col as usize) }))).collect()
    }
    #[test]
    fn same_as_old() {
        let f: serde_json::Value = serde_json::from_str(include_str!("../tests/data/docs.json")).unwrap(); let mut n = 0;
        for d in f.as_array().unwrap() {
            let t = d["t"].as_str().unwrap(); let v: Vec<Arc<str>> = t.split('\n').map(Arc::from).collect();
            let mut b = Brackets::new(&v); b.update();
            // old: [offset in UTF-16, class, partner or -1]; the documents are ASCII here
            let starts: Vec<usize> = std::iter::once(0).chain(t.match_indices('\n').map(|x| x.0 + 1)).collect();
            let lc = |o: usize| { let l = starts.partition_point(|s| *s <= o) - 1; (l, o - starts[l]) };
            let want: Vec<_> = d["br"].as_array().unwrap().iter().map(|x| { let (l, c) = lc(x[0].as_u64().unwrap() as usize); let m = x[2].as_i64().unwrap(); (l, c, x[1].as_i64().unwrap() as i8, (m >= 0).then(|| lc(m as usize))) }).collect();
            assert_eq!(flat(&b, v.len()), want, "{t}"); n += 1;
        }
        assert!(n > 100);
    }
    /// Random edits: the kept state always equals a fresh scan.
    #[test]
    fn edits_like_fresh() {
        let mut r = 99u64; let mut rnd = |m: usize| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % m as u64) as usize };
        let parts = ["{", "}", "[", "]", "(", ")", "a", " ", "%", "\\", "\\begin{verbatim}", "\\end{verbatim}", "\\verb|{|", "text", "ä", "\\begin{comment}", "\\end{comment}"];
        let mut v: Vec<Arc<str>> = vec!["".into()]; let mut b = Brackets::new(&v);
        for _ in 0..4000 {
            let at = rnd(v.len()); let old = 1 + rnd((v.len() - at).min(3)); let k = 1 + rnd(3);
            let new: Vec<Arc<str>> = (0..if v.len() > 60 { 1 } else { k }).map(|_| (0..rnd(6)).map(|_| parts[rnd(parts.len())]).collect::<String>().into()).collect(); let k = new.len();
            v.splice(at..at + old, new); b.splice(&v, at, old, k); b.update();
            let mut f = Brackets::new(&v); f.update(); assert_eq!(b.ent, f.ent); assert_eq!(b.first, f.first); assert_eq!(b.state, f.state);
        }
    }
}
