//! Small TeX text helpers shared by index, suggestions and previews (byte offsets; all delimiters are ASCII).

/// `{…}` starting at `t[i] == '{'` → (content, index after the closing brace).
pub fn brace_arg(t: &str, i: usize) -> (&str, usize) {
    let b = t.as_bytes(); let (mut d, mut j) = (0i32, i);
    while j < b.len() { match b[j] { b'\\' => j += 1, b'{' => d += 1, b'}' => { d -= 1; if d == 0 { return (&t[i + 1..j], j + 1); } } _ => {} } j += 1; }
    (t.get(i + 1..).unwrap_or(""), t.len())
}
/// `[…]` starting at `t[i] == '['` (braces inside are skipped) → (content, index after `]`); (``, i) if it is not closed.
pub fn bracket_arg(t: &str, i: usize) -> (&str, usize) {
    let b = t.as_bytes(); let (mut d, mut j) = (0i32, i + 1);
    while j < b.len() { match b[j] { b'\\' => j += 1, b'{' => d += 1, b'}' => d -= 1, b']' if d <= 0 => return (&t[i + 1..j], j + 1), _ => {} } j += 1; }
    ("", i)
}
/// Value of `k=…` in an option list.
pub fn opt_val<'a>(opts: &'a str, k: &str) -> &'a str {
    let b = opts.as_bytes(); let mut from = 0;
    while let Some(p) = opts[from..].find(k).map(|p| p + from) {
        from = p + k.len();
        let before = opts[..p].trim_end(); if !(before.is_empty() || before.ends_with(',')) { continue; }
        let mut j = skip_ws(opts, from); if b.get(j) != Some(&b'=') { continue; }
        j = skip_ws(opts, j + 1);
        if b.get(j) == Some(&b'{') { return brace_arg(opts, j).0; }
        return opts[j..].split(',').next().unwrap_or("").trim();
    }
    ""
}
pub fn skip_ws(t: &str, mut i: usize) -> usize { while let Some(c) = t[i..].chars().next() && c.is_whitespace() { i += c.len_utf8(); } i }
/// Does a comment start in this piece of a line?
pub fn has_comment(before: &str) -> bool { comment_at(before).is_some() }
/// Index of the `%` that starts the comment of a line (`\%` does not).
pub fn comment_at(l: &str) -> Option<usize> { let b = l.as_bytes(); l.match_indices('%').map(|m| m.0).find(|&i| i == 0 || b[i - 1] != b'\\') }
pub fn in_comment(t: &str, i: usize) -> bool { let ls = t[..i].rfind('\n').map_or(0, |p| p + 1); has_comment(&t[ls..i]) }
/// The text without its comments (line ends stay).
pub fn strip_comments(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for (k, l) in t.split('\n').enumerate() { if k > 0 { o.push('\n'); } o.push_str(comment_at(l).map_or(l, |i| &l[..i])); }
    o
}
/// The last `n` characters.
pub fn last_chars(t: &str, n: usize) -> &str { t.char_indices().rev().nth(n.wrapping_sub(1)).map_or(if n == 0 { "" } else { t }, |(i, _)| &t[i..]) }
/// Environments still open at byte `pos`, outermost first: (name, start of `\begin`, start of the body). Comments are skipped.
pub fn env_stack(t: &str, pos: usize) -> Vec<(&str, usize, usize)> {
    let mut st: Vec<(&str, usize, usize)> = vec![];
    for (begin, name, a, z) in envs(t) {
        if a >= pos { break; }
        if in_comment(t, a) { continue; }
        if begin { st.push((name, a, z)); } else if let Some(k) = st.iter().rposition(|e| e.0 == name) { st.truncate(k); }
    }
    st
}
/// All `\begin{x}` / `\end{x}`: (is begin, name, start, end).
pub fn envs(t: &str) -> impl Iterator<Item = (bool, &str, usize, usize)> {
    t.match_indices('\\').filter_map(move |(i, _)| {
        let r = &t[i + 1..]; let (begin, n) = if r.starts_with("begin") { (true, 6) } else if r.starts_with("end") { (false, 4) } else { return None };
        let j = skip_ws(t, i + n); if t.as_bytes().get(j) != Some(&b'{') { return None; }
        let e = t[j..].find('}')? + j; if e == j + 1 { return None; }
        Some((begin, &t[j + 1..e], i, e + 1))
    })
}
/// Is this byte position not preceded by a letter, `\` or `@` (for `label=` options)?
fn free_before(t: &str, i: usize) -> bool { i == 0 || { let c = t.as_bytes()[i - 1]; !(c.is_ascii_alphabetic() || c == b'\\' || c == b'@') } }
/// `label=key` options: (start, key, end).
pub fn label_opts(t: &str) -> impl Iterator<Item = (usize, &str, usize)> {
    t.match_indices("label").filter_map(move |(i, _)| {
        if !free_before(t, i) { return None; }
        let mut j = skip_ws(t, i + 5); if t.as_bytes().get(j) != Some(&b'=') { return None; }
        j = skip_ws(t, j + 1); if t.as_bytes().get(j) == Some(&b'{') { j = skip_ws(t, j + 1); }
        let e = t[j..].find(|c: char| matches!(c, ',' | ']' | '}') || c.is_whitespace()).map_or(t.len(), |e| e + j);
        (e > j).then(|| (i, &t[j..e], e))
    })
}
pub fn find_from(t: &str, pat: &str, from: usize) -> Option<usize> { t.get(from..)?.find(pat).map(|i| i + from) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn args() {
        assert_eq!(brace_arg(r"x{a{b}\}c}d", 1), (r"a{b}\}c", 10)); assert_eq!(bracket_arg("[a={x]}]z", 0), ("a={x]}", 8)); assert_eq!(bracket_arg("[a", 0), ("", 0));
        assert_eq!(opt_val("xcaption=1, caption={a, b}, label=l", "caption"), "a, b"); assert_eq!(opt_val("a=1, label = l ,b", "label"), "l");
        assert_eq!(strip_comments("a%b\n%c\nd\\%e % f"), "a\n\nd\\%e "); assert_eq!(last_chars("aäb", 2), "äb"); assert_eq!(last_chars("ab", 5), "ab");
        assert_eq!(label_opts("[label={a}, xlabel=b, label = c]").map(|x| x.1).collect::<Vec<_>>(), ["a", "c"]);
    }
}
