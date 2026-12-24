//! Where a line wraps. The font is monospaced, so rows can be worked out without laying out glyphs; the heights of all
//! lines are therefore exact and scrolling never jumps. Break places are those of Chromium (tools/wrap.js).
use std::collections::HashMap;

/// Widths that decide the wrapping. `w`: width of the text column, `cw`: advance of one character, `tab`: 2 or 4.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrics { pub w: f32, pub cw: f32, pub tab: usize }
/// Advance of characters that are not ASCII, in px (other scripts and symbols come from fallback fonts).
pub type Adv<'a> = &'a mut dyn FnMut(char) -> f32;

/// Leading whitespace in columns (tab = up to the next level), at most 40: wrapped rows hang there. 0 for blank lines.
pub fn indent(l: &str, tab: usize) -> usize {
    let mut n = 0; for c in l.bytes() { match c { b' ' => n += 1, b'\t' => n += tab - n % tab, _ => return n.min(40) } } 0
}
/// May a line end between `a` and `b` (both printable ASCII)? `p`: the character before `a`.
fn ascii_break(p: u8, a: u8, b: u8) -> bool {
    match a {
        b'-' => if b.is_ascii_digit() { p.is_ascii_alphanumeric() } else { !matches!(b, b'!' | b'$' | b')' | b',' | b'.' | b'/' | b':' | b';' | b'?' | b']' | b'}') },
        b'?' => !matches!(b, b'!' | b'"' | b'\'' | b')' | b',' | b'.' | b'/' | b':' | b';' | b'?' | b']' | b'}'),
        b'$' | b'\'' | b'(' | b'/' | b'<' | b'@' | b'[' | b'^' | b'_' | b'`' | b'{' => false,
        _ if a.is_ascii_alphanumeric() => false,
        _ => matches!(b, b'(' | b'<' | b'[' | b'{'),
    }
}
/// Byte offsets where rows 1, 2, … start; empty if the line fits.
pub fn wrap(l: &str, m: &Metrics, adv: Adv, out: &mut Vec<u32>) {
    out.clear();
    let b = l.as_bytes();
    let hang = indent(l, m.tab) as f32 * m.cw;
    if fits(l, m) { return; }
    // break places next to other than ASCII characters: Unicode line breaking
    let uni: Vec<usize> = if l.is_ascii() { vec![] } else { unicode_linebreak::linebreaks(l).map(|x| x.0).collect() };
    let (mut start, mut x, mut brk, mut i, mut avail) = (0usize, 0f32, 0usize, 0usize, m.w);
    let mut u = 0;
    while i < b.len() {
        let c = b[i]; let (ch, len) = if c < 128 { (c as char, 1) } else { let ch = l[i..].chars().next().unwrap(); (ch, ch.len_utf8()) };
        if i > start && c != b' ' && c != b'\t' {
            let p = b[i - 1];
            let can = if p == b' ' || p == b'\t' { true } else if p < 128 && c < 128 { ascii_break(if i > 1 { b[i - 2] } else { 0 }, p, c) } else { while u < uni.len() && uni[u] < i { u += 1; } uni.get(u) == Some(&i) };
            if can { brk = i; }
        }
        let w = match ch { ' ' => m.cw, '\t' => { let t = m.tab as f32 * m.cw; ((x / t + 0.001).floor() + 1.0) * t - x } _ if c < 128 => m.cw, ch => adv(ch) };
        // spaces at the end of a row hang over the edge
        if x + w > avail + 0.02 && ch != ' ' && ch != '\t' && i > start {
            start = if brk > start { brk } else { i }; out.push(start as u32); i = start; x = 0.0; avail = (m.w - hang).max(m.cw); u = 0; continue;
        }
        x += w; i += len;
    }
}
/// Quick test for the usual case. Characters of more than one byte are at most as wide as their bytes.
pub fn fits(l: &str, m: &Metrics) -> bool { (l.len() as f32 * m.cw <= m.w) && (!l.contains('\t') || (l.len() + l.bytes().filter(|c| *c == b'\t').count() * (m.tab - 1)) as f32 * m.cw <= m.w) }

/// Remembers widths of characters outside ASCII.
#[derive(Default)]
pub struct Widths { map: HashMap<char, f32>, size: f32 }
impl Widths {
    pub fn get(&mut self, c: char, size: f32, ask: impl FnOnce(char) -> f32) -> f32 { if self.size != size { self.map.clear(); self.size = size; } *self.map.entry(c).or_insert_with(|| ask(c)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Rows as Chromium makes them with the old CSS.
    #[test]
    fn like_chromium() {
        let f: serde_json::Value = serde_json::from_str(include_str!("../tests/data/wrap.json")).unwrap(); let (mut bad, mut n) = (0, 0);
        for c in f.as_array().unwrap() {
            let l = c[0].as_str().unwrap(); let m = Metrics { w: c[1].as_f64().unwrap() as f32 - 80.0, cw: 8.1, tab: c[2].as_u64().unwrap() as usize };
            let mut out = vec![]; wrap(l, &m, &mut |_| 8.1, &mut out);
            let got: Vec<u64> = out.iter().map(|b| l[..*b as usize].encode_utf16().count() as u64).collect(); let want: Vec<u64> = c[3].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
            n += 1; if got != want { bad += 1; if bad < 12 { let a = got.iter().zip(&want).find(|(a, b)| a != b); let s: Vec<u16> = l.encode_utf16().collect(); if let Some((a, b)) = a { println!("got {:?} want {:?} w {} hang {}", String::from_utf16_lossy(&s[(*a as usize).saturating_sub(6)..(*a as usize + 6).min(s.len())]), String::from_utf16_lossy(&s[(*b as usize).saturating_sub(6)..(*b as usize + 6).min(s.len())]), m.w, indent(l, m.tab)); } else { println!("rows {} {}  {l:?}", got.len(), want.len()); } } }
        }
        assert!(bad * 100 <= n * 2, "{bad} of {n} differ");
    }
}
