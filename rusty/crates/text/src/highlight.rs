//! Syntax colouring of one line (`hiLine` in index.html). Works on bytes; all delimiters are ASCII, so spans always end on
//! character boundaries. The only state carried from line to line is "inside math".

/// Colour classes; the letters of the old CSS classes are in brackets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tok {
    /// prose, normal ink colour
    Text, /// command (k)
    Cmd, /// `\section` & co., bold (k s)
    Sec, /// `\begin` / `\end`, semibold (k be)
    Env, /// environment name (e)
    EnvName, /// comment, italic (c)
    Com, /// math content (m)
    Math, /// math delimiter, `^`, `_`, bold (md)
    MathD, /// brace (b)
    Brace, /// argument that names something (a)
    Arg, /// heading text, bold (h)
    Head, /// `[options]`, `key =` lines (o)
    Opt, /// code inside a heading: option colour, bold (h o)
    HeadOpt, /// `& ~ # \\`, semibold (sp)
    Sp,
}
impl Tok {
    /// Prose: the parts that are spell-checked.
    pub fn is_prose(self) -> bool { matches!(self, Tok::Text | Tok::Head) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span { pub start: usize, pub end: usize, pub tok: Tok }

const RAWARGS: &[&str] = &["label", "ref", "eqref", "autoref", "cref", "Cref", "pageref", "nameref", "vref", "input", "include", "subfile", "includegraphics", "usepackage", "RequirePackage", "documentclass", "url", "href", "bibliography", "bibliographystyle", "addbibresource", "graphicspath", "hypersetup", "si", "SI", "num", "unit", "qty", "ang", "usetheme", "usecolortheme", "definecolor", "color", "textcolor", "lstinputlisting", "setlength", "setcounter", "newcommand", "renewcommand", "providecommand", "DeclareMathOperator", "newenvironment", "renewenvironment", "pagestyle", "thispagestyle", "pagenumbering", "newpage", "clearpage", "lstset", "geometry", "captionsetup", "setlist"];
const SECCMD: &[&str] = &["part", "chapter", "section", "subsection", "subsubsection", "paragraph", "subparagraph", "title", "frametitle", "framesubtitle"];
/// Commands whose `{…}` names something (labels, files, keys …), without `\` and star.
pub fn is_rawarg(name: &str) -> bool { RAWARGS.contains(&name) || (name.contains("cite") && !name.contains('@')) }
fn is_name(c: u8) -> bool { c.is_ascii_alphabetic() || c == b'@' }

/// `key = value` line inside `\hypersetup{…}` and the like: `/^\s*[A-Za-z@][\w@-]*\s?=/`
fn is_kv(l: &str) -> bool {
    let t = l.trim_start_matches(crate::js_space).as_bytes();
    if !t.first().is_some_and(|c| is_name(*c)) { return false; }
    let mut i = 1; while i < t.len() && (t[i].is_ascii_alphanumeric() || matches!(t[i], b'_' | b'@' | b'-')) { i += 1; }
    if t.get(i) == Some(&b'=') { return true; }
    let rest = &l.trim_start_matches(crate::js_space)[i..]; let mut c = rest.chars();
    c.next().is_some_and(crate::js_space) && c.next() == Some('=')
}
/// `[ … ]` starting at `j` → index of the closing bracket.
fn opt_end(b: &[u8], j: usize) -> Option<usize> {
    if b.get(j) != Some(&b'[') { return None; }
    let mut d = 0; for (e, c) in b.iter().enumerate().skip(j) { match c { b'[' => d += 1, b']' => { d -= 1; if d == 0 { return Some(e); } } _ => {} } }
    None
}
/// `{ … }` with balanced braces starting at `j` → index of the closing brace.
fn grp_end(b: &[u8], j: usize) -> Option<usize> {
    if b.get(j) != Some(&b'{') { return None; }
    let (mut d, mut e) = (0, j);
    while e < b.len() { match b[e] { b'\\' => e += 1, b'{' => d += 1, b'}' => { d -= 1; if d == 0 { return Some(e); } } _ => {} } e += 1; }
    None
}

/// Colours line `l`; `math` = the line starts inside math. The spans cover the line without gaps; returns whether math is
/// still open at the end.
pub fn highlight(l: &str, math: bool, out: &mut Vec<Span>) -> bool {
    out.clear();
    let b = l.as_bytes(); let n = b.len();
    let (mut m, mut i, mut from) = (math, 0usize, 0usize);
    let kv = !math && is_kv(l);
    let (mut bd, mut head_at, mut want_head) = (0u32, 0u32, false);
    fn push(out: &mut Vec<Span>, a: usize, z: usize, tok: Tok) { if a < z { if let Some(p) = out.last_mut() && p.tok == tok && p.end == a { p.end = z; } else { out.push(Span { start: a, end: z, tok }); } } }
    // text of an option/argument: commands keep their colour
    let kw = |out: &mut Vec<Span>, a: usize, z: usize, tok: Tok| {
        let (mut i, mut from) = (a, a);
        while i < z {
            if b[i] == b'\\' && i + 1 < z && is_name(b[i + 1]) { push(out, from, i, tok); let s = i; i += 1; while i < z && is_name(b[i]) { i += 1; } if i < z && b[i] == b'*' { i += 1; } push(out, s, i, Tok::Cmd); from = i; } else { i += 1; }
        }
        push(out, from, z, tok);
    };
    let opt = |out: &mut Vec<Span>, j: usize| -> Option<usize> { let e = opt_end(b, j)?; push(out, j, j + 1, Tok::Brace); kw(out, j + 1, e, Tok::Opt); push(out, e, e + 1, Tok::Brace); Some(e + 1) };
    macro_rules! flush { () => { if from < i { let t = if m { Tok::Math } else if head_at > 0 { if kv { Tok::HeadOpt } else { Tok::Head } } else if kv { Tok::Opt } else { Tok::Text }; push(out, from, i, t); } } }
    while i < n {
        let c = b[i];
        if want_head && c != b'{' && c != b' ' { want_head = false; }
        match c {
            b'%' => { flush!(); push(out, i, n, Tok::Com); i = n; from = n; }
            b'\\' => {
                flush!();
                let nx = b.get(i + 1).copied().unwrap_or(0);
                if matches!(nx, b'(' | b'[' | b')' | b']') { push(out, i, i + 2, Tok::MathD); m = matches!(nx, b'(' | b'['); i += 2; from = i; continue; }
                let mut j = i + 1;
                if is_name(nx) { while j < n && is_name(b[j]) { j += 1; } if j < n && b[j] == b'*' { j += 1; } } else if let Some(c) = l[j..].chars().next() { j += c.len_utf8(); }
                let name = l[i + 1..j].trim_end_matches('*'); let full = &l[i..j]; let word = is_name(nx);
                if full == "\\\\" { push(out, i, j, Tok::Sp); i = j; if !m && let Some(e) = opt(out, i) { i = e; } from = i; continue; }
                if (full == "\\begin" || full == "\\end") && b.get(j) == Some(&b'{') && let Some(k) = l[j..].find('}') {
                    let k = j + k; push(out, i, j, Tok::Env); push(out, j, j + 1, Tok::Brace); push(out, j + 1, k, Tok::EnvName); push(out, k, k + 1, Tok::Brace); i = k + 1;
                    if full == "\\begin" && let Some(e) = opt(out, i) { i = e; } from = i; continue;
                }
                if word && is_rawarg(name) {
                    push(out, i, j, Tok::Cmd); i = j;
                    for _ in 0..4 {
                        if let Some(e) = opt(out, i) { i = e; continue; }
                        let Some(e) = grp_end(b, i) else { break }; push(out, i, i + 1, Tok::Brace); kw(out, i + 1, e, Tok::Arg); push(out, e, e + 1, Tok::Brace); i = e + 1;
                    }
                    from = i; continue;
                }
                if word && SECCMD.contains(&name) { push(out, i, j, Tok::Sec); i = j; if let Some(e) = opt(out, i) { i = e; } from = i; want_head = true; continue; }
                push(out, i, j, Tok::Cmd); i = j;
                if !m && word && !["left", "right", "big", "Big"].iter().any(|p| name.starts_with(p)) && let Some(e) = opt(out, i) { i = e; }
                from = i;
            }
            b'$' => { flush!(); let d = if b.get(i + 1) == Some(&b'$') { 2 } else { 1 }; push(out, i, i + d, Tok::MathD); m = !m; i += d; from = i; }
            b'{' => { flush!(); bd += 1; if want_head { head_at = bd; want_head = false; } push(out, i, i + 1, Tok::Brace); i += 1; from = i; }
            b'}' => { flush!(); if head_at == bd { head_at = 0; } bd = bd.saturating_sub(1); push(out, i, i + 1, Tok::Brace); i += 1; from = i; }
            b'&' | b'~' | b'#' => { flush!(); push(out, i, i + 1, Tok::Sp); i += 1; from = i; }
            b'^' | b'_' if m => { flush!(); push(out, i, i + 1, Tok::MathD); i += 1; from = i; }
            _ => i += 1,
        }
    }
    flush!();
    m
}
/// Only the math state after the line; lines without `$` and `\( \) \[ \]` keep it.
pub fn math_after(l: &str, math: bool, tmp: &mut Vec<Span>) -> bool {
    if !l.contains('$') && !l.as_bytes().windows(2).any(|w| w[0] == b'\\' && matches!(w[1], b'(' | b')' | b'[' | b']')) { return math; }
    highlight(l, math, tmp)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Expected values come from the old `hiLine` (tools/fixtures.js).
    #[test]
    fn same_as_old() {
        let f: serde_json::Value = serde_json::from_str(include_str!("../tests/data/highlight.json")).unwrap(); let mut n = 0;
        for c in f.as_array().unwrap() {
            let (l, m) = (c["l"].as_str().unwrap(), c["m"].as_bool().unwrap()); let mut out = vec![];
            let after = highlight(l, m, &mut out);
            assert_eq!(out.first().map_or(0, |s| s.start), 0); assert_eq!(out.last().map_or(0, |s| s.end), l.len()); assert!(out.windows(2).all(|w| w[0].end == w[1].start));
            let got: Vec<String> = out.iter().map(|s| format!("{}|{}", cls(s.tok), &l[s.start..s.end])).collect();
            let want: Vec<&str> = c["s"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
            assert_eq!(got, want, "line {l:?} math {m}"); assert_eq!(after, c["a"].as_bool().unwrap(), "state after {l:?}");
            assert_eq!(math_after(l, m, &mut out), after); n += 1;
        }
        assert!(n > 500);
    }
    fn cls(t: Tok) -> &'static str { match t { Tok::Text => "", Tok::Cmd => "k", Tok::Sec => "k s", Tok::Env => "k be", Tok::EnvName => "e", Tok::Com => "c", Tok::Math => "m", Tok::MathD => "md", Tok::Brace => "b", Tok::Arg => "a", Tok::Head => "h", Tok::Opt => "o", Tok::HeadOpt => "h o", Tok::Sp => "sp" } }
}
