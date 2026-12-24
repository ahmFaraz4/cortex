//! The small Markdown of the chat: code blocks, inline code, bold, italic, headings, lists, links. Same rules as the old app.
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub enum Md { Para(Inline), Head(Inline), /// number (0 = bullet), first and last item of its list
    Item(usize, bool, bool, Inline), Pre(String) }
/// Text with marked byte ranges.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inline { pub text: String, pub marks: Vec<(Range<usize>, u8)>, pub links: Vec<(Range<usize>, String)> }
pub const B: u8 = 1; pub const I: u8 = 2; pub const CODE: u8 = 4;

pub fn parse(src: &str) -> Vec<Md> {
    let mut out = vec![];
    for (i, p) in src.split("```").enumerate() {
        if i % 2 == 1 { let c = p.split_once('\n').map_or(p, |x| x.1); out.push(Md::Pre(c.strip_suffix('\n').unwrap_or(c).into())); continue; }
        let mut para: Vec<&str> = vec![]; let mut list: Vec<(&str, &str)> = vec![];
        for l in p.lines().chain([""]) {
            let t = l.trim(); let li = item(l); let h = head(l);
            if li.is_none() { flush_list(&mut list, &mut out, t.is_empty()); }
            if (t.is_empty() || li.is_some() || h.is_some()) && !para.is_empty() { out.push(Md::Para(inline(&para.join("\n")))); para.clear(); }
            if t.is_empty() { continue; } if let Some(h) = h { out.push(Md::Head(inline(h))); } else if let Some(x) = li { list.push(x); } else { para.push(l); }
        }
        flush_list(&mut list, &mut out, true);
    }
    out
}
fn flush_list(l: &mut Vec<(&str, &str)>, out: &mut Vec<Md>, _end: bool) { let n = l.len(); let ol = l.first().is_some_and(|x| x.0.ends_with('.')); for (i, (_, t)) in l.drain(..).enumerate() { out.push(Md::Item(if ol { i + 1 } else { 0 }, i == 0, i + 1 == n, inline(t))); } }
/// `#`, `##`, `###` and a blank.
fn head(l: &str) -> Option<&str> { let n = l.bytes().take_while(|b| *b == b'#').count(); if (1..=3).contains(&n) && l[n..].starts_with(char::is_whitespace) { Some(l[n..].trim_start()) } else { None } }
/// Marker and text of a list line.
fn item(l: &str) -> Option<(&str, &str)> {
    let t = l.trim_start(); let m = if let Some(c) = t.chars().next().filter(|c| "-*•".contains(*c)) { c.len_utf8() } else { let d = t.bytes().take_while(u8::is_ascii_digit).count(); if d > 0 && t[d..].starts_with('.') { d + 1 } else { return None } };
    if t[m..].starts_with(char::is_whitespace) { Some((&t[..m], t[m..].trim_start())) } else { None }
}
pub fn inline(s: &str) -> Inline { let mut o = Inline::default(); run(s, 0, &mut o); o }
fn run(s: &str, style: u8, o: &mut Inline) {
    let mut i = 0; let mut from = 0;
    let put = |o: &mut Inline, t: &str, st: u8| if !t.is_empty() { let a = o.text.len(); o.text.push_str(t); if st != 0 { o.marks.push((a..o.text.len(), st)); } };
    while i < s.len() {
        let r = &s[i..]; let mut hit: Option<(usize, usize, usize, u8)> = None;                    // inner start, inner end, whole length, style
        if let Some(q) = r.strip_prefix('`') { if let Some(e) = q.find('`').filter(|e| *e > 0) { hit = Some((1, 1 + e, e + 2, CODE)); } }
        else if let Some(q) = r.strip_prefix("**") { if let Some(e) = q.find('*').filter(|e| *e > 0 && q[*e..].starts_with("**")) { hit = Some((2, 2 + e, e + 4, B)); } }
        else if r.starts_with('*') && !s[..i].ends_with('*') { let q = &r[1..]; if let Some(e) = q.find(['*', '\n']).filter(|e| *e > 0 && q[*e..].starts_with('*')) { hit = Some((1, 1 + e, e + 2, I)); } }
        else if r.starts_with('[') && let Some(k) = r.find("](") && k > 1 && !r[1..k].contains(']') && let Some(e) = r[k + 2..].find(')') { let u = &r[k + 2..k + 2 + e]; if (u.starts_with("https:") || u.starts_with("http:")) && u.len() > 6 && !u.contains(char::is_whitespace) { put(o, &s[from..i], style); let a = o.text.len(); run(&r[1..k], style, o); o.links.push((a..o.text.len(), u.into())); i += k + 3 + e; from = i; continue; } }
        if let Some((a, b, n, st)) = hit { put(o, &s[from..i], style); if st == CODE { put(o, &r[a..b], style | CODE); } else { run(&r[a..b], style | st, o); } i += n; from = i; } else { i += r.chars().next().map_or(1, char::len_utf8); }
    }
    put(o, &s[from..], style);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks() {
        let m = parse("# Title\nline **one**\nline two\n\n- a\n- b `x*y*`\n1. c\n\n```latex\n\\a\n\\b\n```\nend [here](https://x.org/a) and *it* 2*3");
        assert_eq!(m.len(), 7, "{m:?}"); assert!(matches!(&m[0], Md::Head(i) if i.text == "Title")); assert!(matches!(&m[1], Md::Para(i) if i.text == "line one\nline two" && i.marks == [(5..8, B)]));
        assert!(matches!(&m[2], Md::Item(0, true, false, i) if i.text == "a")); assert!(matches!(&m[3], Md::Item(0, false, false, i) if i.text == "b x*y*" && i.marks == [(2..6, CODE)])); assert_eq!(m[5], Md::Pre("\\a\n\\b".into()));
        assert!(matches!(&m[6], Md::Para(i) if i.text == "end here and it 2*3" && i.links == [(4..8, "https://x.org/a".into())] && i.marks == [(13..15, I)]), "{:?}", m[6]);
    }
    #[test]
    fn unfinished_while_streaming() { for s in ["`", "**", "**a", "*", "[a](http", "```", "```x\nab", "ä`ö", "#", "1.", "- "] { parse(s); } assert_eq!(parse("```x\nab"), [Md::Pre("ab".into())]); }
}
