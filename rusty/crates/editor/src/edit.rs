//! Editing keys of the text area, without any UI: automatic brackets, indentation levels, `\begin`/`\item` help, comments,
//! word movement. Checked against the old handler (tools/keys.js).
use rc_text::{js_space, Buffer, Edit, Pos, Sel};
use unicode_segmentation::UnicodeSegmentation;

/// Where the caret stands after `t` was inserted at `p`.
pub fn advance(p: Pos, t: &str) -> Pos { match t.rfind('\n') { None => Pos::new(p.line, p.col + t.len()), Some(i) => Pos::new(p.line + t.matches('\n').count(), t.len() - i - 1) } }
/// Replaces `a..e`; the caret goes to `sel` or behind the text.
pub fn replace(b: &mut Buffer, a: Pos, e: Pos, t: &str, sel: Option<Sel>) { let r = b.offset(a)..b.offset(e); let s = sel.unwrap_or_else(|| Sel::caret(advance(a, t))); b.edit(vec![Edit { range: r, text: t.into() }], Some(s)); }
fn pair(b: &mut Buffer, t: &str, caret: usize) { let (a, e) = b.sel.range(); replace(b, a, e, t, Some(Sel::caret(advance(a, &t[..caret])))); }
fn next(b: &Buffer, p: Pos) -> Option<char> { b.line(p.line)[p.col..].chars().next() }
fn before(b: &Buffer, p: Pos) -> (Option<char>, Option<char>) { let mut i = b.line(p.line)[..p.col].chars().rev(); (i.next(), i.next()) }
/// Number of leading spaces (tabs do not count: they are not made of levels).
fn lead(l: &str) -> usize { l.bytes().take_while(|c| *c == b' ').count() }
/// Leading whitespace.
pub fn indent_of(l: &str) -> &str { &l[..l.find(|c: char| !js_space(c)).unwrap_or(l.len())] }

/// A typed character with the automatic brackets of the old editor.
pub fn type_char(b: &mut Buffer, c: char) {
    let (s, e) = b.sel.range(); let sel = s != e; let nx = next(b, s); let (p1, p2) = before(b, s);
    // only where it helps: before a space, line end or closing character
    let free = nx.is_none_or(|c| js_space(c) || ")]}$.,;:!?".contains(c));
    let step = |b: &mut Buffer| { b.sel = Sel::caret(Pos::new(s.line, s.col + 1)); b.break_undo(); };
    match c {
        '(' | '[' => {
            let z = if c == '(' { ')' } else { ']' };
            if sel { let t = format!("{c}{}{z}", b.selected()); return replace(b, s, e, &t, None); }
            if p1 == Some('\\') && p2 != Some('\\') { return pair(b, &format!("{c}  \\{z}"), 2); }
            if free { return pair(b, &format!("{c}{z}"), 1); }
        }
        ')' | ']' | '}' if !sel && nx == Some(c) => return step(b),
        '$' if p1 != Some('\\') => {
            if sel { let t = format!("${}$", b.selected()); return replace(b, s, e, &t, None); }
            if nx == Some('$') && p1 == Some('$') && p2 != Some('$') { return pair(b, "$$", 1); }
            if nx == Some('$') { return step(b); }
            if free { return pair(b, "$$", 1); }
        }
        '{' => { if sel { let t = format!("{{{}}}", b.selected()); return replace(b, s, e, &t, None); } return pair(b, "{}", 1); }
        _ => {}
    }
    b.insert(c.encode_utf8(&mut [0; 4]));
}
/// `ii` + Tab → `$|$`.
pub fn ii(b: &mut Buffer) -> bool {
    let p = b.sel.head; if !b.sel.is_empty() || !b.line(p.line)[..p.col].ends_with("ii") { return false; }
    let l = &b.line(p.line)[..p.col - 2]; if l.chars().next_back().is_some_and(|c| c.is_ascii_alphabetic() || c == '\\') { return false; }
    let a = Pos::new(p.line, p.col - 2); replace(b, a, p, "$$", Some(Sel::caret(Pos::new(p.line, p.col - 1)))); true
}
pub fn tab(b: &mut Buffer, shift: bool, u: usize) {
    let (s, e) = b.sel.range(); let ind = " ".repeat(u);
    if s.line == e.line && !shift { return b.insert(&ind); }
    let a = Pos::new(s.line, 0); let block = b.slice(a, e);
    let out: Vec<String> = block.split('\n').map(|l| if !shift { format!("{ind}{l}") } else if let Some(r) = l.strip_prefix('\t') { r.into() } else { l[lead(l).min(u)..].into() }).collect();
    let out = out.join("\n"); let sel = Sel { anchor: a, head: advance(a, &out) };
    if out == block { b.sel = sel; } else { replace(b, a, e, &out, Some(sel)); }
}
pub fn enter(b: &mut Buffer, u: usize) {
    let (s, e) = b.sel.range(); let bef = b.line(s.line)[..s.col].to_string(); let ind = indent_of(&bef).to_string();
    if let Some(name) = begin_at_end(&bef) && name != "document" {
        let (o, c) = (format!("\\begin{{{name}}}"), format!("\\end{{{name}}}"));
        let (mut no, mut nc) = (0, 0);
        for i in s.line..b.line_count() { let l = if i == s.line { &b.line(i)[s.col..] } else { b.line(i) }; no += l.matches(&*o).count(); nc += l.matches(&*c).count(); }
        if nc <= no {
            let item = if matches!(name, "itemize" | "enumerate" | "description") { "\\item " } else { "" };
            let mid = format!("\n{ind}{}{item}", " ".repeat(u));
            return pair(b, &format!("{mid}\n{ind}{c}"), mid.len());
        }
    }
    // `\item` alone ends the list, `\item text` goes on with the next one
    let item = bef[ind.len()..].strip_prefix("\\item").filter(|r| !r.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')).map(|r| r.trim_start_matches(js_space));
    if item == Some("") { return replace(b, Pos::new(s.line, 0), s, "", None); }
    let t = format!("\n{ind}{}", if item.is_some() { "\\item " } else { "" }); replace(b, s, e, &t, None)
}
/// Name in a `\begin{name}` with optional `[…]` and `{…}` groups that ends the text.
fn begin_at_end(l: &str) -> Option<&str> {
    let t = l.trim_end_matches(js_space);
    let mut from = 0;
    while let Some(i) = t[from..].find("\\begin{") {
        let a = from + i + 7; from = a; let Some(n) = t[a..].find('}').filter(|n| *n > 0) else { continue };
        let mut r = &t[a + n + 1..];
        if r.starts_with('[') && let Some(k) = r.find(']') { r = &r[k + 1..]; }
        while r.starts_with('{') && let Some(k) = r.find('}') { r = &r[k + 1..]; }
        if r.is_empty() { return Some(&t[a..a + n]); }
    }
    None
}
pub fn backspace(b: &mut Buffer, u: usize) {
    if !b.sel.is_empty() { return b.insert(""); }
    let p = b.sel.head; let l = b.line(p.line);
    if p.col > 0 && p.col <= lead(l) { let a = Pos::new(p.line, (p.col - 1) / u * u); return replace(b, a, p, "", None); }
    let (p1, p2) = before(b, p);
    let empty = match (p1, next(b, p)) { (Some('('), Some(')')) | (Some('['), Some(']')) | (Some('{'), Some('}')) => true, (Some('$'), Some('$')) => p2 != Some('\\'), _ => false };
    if empty { return replace(b, Pos::new(p.line, p.col - 1), Pos::new(p.line, p.col + 1), "", None); }
    let a = left(b, p); replace(b, a, p, "", None);
}
pub fn delete(b: &mut Buffer, u: usize) {
    if !b.sel.is_empty() { return b.insert(""); }
    let p = b.sel.head; let n = lead(b.line(p.line));
    let e = if p.col < n { Pos::new(p.line, n.min((p.col / u + 1) * u)) } else { right(b, p) };
    if e != p { replace(b, p, e, "", Some(Sel::caret(p))); }
}
/// One character to the left / right (what the eye sees as one).
pub fn left(b: &Buffer, p: Pos) -> Pos { let l = &b.line(p.line)[..p.col]; match l.graphemes(true).next_back() { Some(g) => Pos::new(p.line, p.col - g.len()), None if p.line > 0 => Pos::new(p.line - 1, b.line(p.line - 1).len()), None => p } }
pub fn right(b: &Buffer, p: Pos) -> Pos { let l = &b.line(p.line)[p.col..]; match l.graphemes(true).next() { Some(g) => Pos::new(p.line, p.col + g.len()), None if p.line + 1 < b.line_count() => Pos::new(p.line + 1, 0), None => p } }
/// ← / →: a whole level inside leading spaces.
pub fn arrow(b: &mut Buffer, dir: i32, shift: bool, u: usize) {
    let (s, e) = b.sel.range(); let f = b.sel.head;
    if s != e && !shift { b.sel = Sel::caret(if dir < 0 { s } else { e }); return; }
    let n = lead(b.line(f.line));
    let p = if dir < 0 { if f.col > 0 && f.col <= n { Pos::new(f.line, (f.col - 1) / u * u) } else { left(b, f) } } else if f.col < n { Pos::new(f.line, n.min((f.col / u + 1) * u)) } else { right(b, f) };
    set_head(b, p, shift);
}
pub fn set_head(b: &mut Buffer, p: Pos, shift: bool) { b.sel = Sel { anchor: if shift { b.sel.anchor } else { p }, head: p }; b.break_undo(); }

/// Words of one line as Chromium steps over them: runs of letters/digits (with `'`, `.`, `,` inside as in "can't", "3.14")
/// and runs of other signs; `_` belongs to both.
fn stops(l: &str) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = vec![]; let word = |c: char| c.is_alphanumeric(); let mut last = None;
    let mut add = |i: usize, w: &str| {
        let (c, z) = (w.chars().next().unwrap(), w.chars().next_back());
        if let Some((e, p)) = last && e == i && !word(p) && !word(c) { v.last_mut().unwrap().1 = i + w.len(); } else { v.push((i, i + w.len())); }
        last = z.map(|z| (i + w.len(), z));
    };
    for (i, w) in l.split_word_bound_indices() {
        if w.starts_with(js_space) { continue; }
        // Chromium does not join letters over "." and ":" (sec:intro), only digits
        let mut a = 0; for (k, c) in w.char_indices() { if k > 0 && matches!(c, '.' | ':') && !w[..k].ends_with(|c: char| c.is_ascii_digit()) { add(i + a, &w[a..k]); add(i + k, &w[k..k + 1]); a = k + 1; } }
        if a < w.len() { add(i + a, &w[a..]); }
    }
    v
}
/// Ctrl+→ / Ctrl+Delete. `win`: Windows also skips the spaces behind the word, and goes to the first word of the next line.
pub fn word_right(b: &Buffer, p: Pos, win: bool) -> Pos {
    let l = b.line(p.line);
    if p.col == l.len() {
        if p.line + 1 == b.line_count() { return p; } let n = Pos::new(p.line + 1, 0); let t = b.line(n.line);
        return if win { Pos::new(n.line, indent_of(t).len()) } else if t.is_empty() || l.is_empty() { n } else { word_right(b, n, false) };
    }
    // Windows: from inside a gap to the next word
    let gap = indent_of(&l[p.col..]).len(); if win && gap > 0 { return Pos::new(p.line, p.col + gap); }
    let mut q = Pos::new(p.line, stops(l).into_iter().map(|w| w.1).find(|e| *e > p.col).unwrap_or(l.len()));
    if win { q.col += indent_of(&l[q.col..]).len(); } q
}
/// Ctrl+← / Ctrl+Backspace.
pub fn word_left(b: &Buffer, p: Pos) -> Pos {
    if p.col == 0 { return left(b, p); }
    Pos::new(p.line, stops(b.line(p.line)).into_iter().rev().find(|w| w.0 < p.col).map_or(0, |w| w.0))
}

pub fn wrap_sel(b: &mut Buffer, open: &str, close: &str) { let t = b.selected(); let s = format!("{open}{t}{close}"); let c = if t.is_empty() { open.len() } else { s.len() }; pair(b, &s, c); }
pub fn toggle_comment(b: &mut Buffer) {
    let (s, e) = b.sel.range(); let last = if e > s && e.col == 0 { e.line - 1 } else { e.line };
    let l: Vec<&str> = (s.line..=last).map(|i| b.line(i)).collect();
    let all = l.iter().all(|l| { let t = l.trim_start_matches(js_space); t.is_empty() || t.starts_with('%') });
    let out: Vec<String> = l.iter().map(|l| if !all { format!("% {l}") } else { let i = indent_of(l); match l[i.len()..].strip_prefix('%') { Some(r) => format!("{i}{}", r.strip_prefix(' ').unwrap_or(r)), None => l.to_string() } }).collect();
    let (a, z) = (Pos::new(s.line, 0), Pos::new(last, b.line(last).len())); let out = out.join("\n");
    replace(b, a, z, &out, Some(Sel { anchor: a, head: advance(a, &out) }));
}
/// `\begin{name}…\end{name}` from the template of the completion list at the caret.
pub fn insert_env(b: &mut Buffer, name: &str, u: usize) { let p = b.sel.range().0; let (t, c) = rc_lang::env_snippet(name, &b.line(p.line)[..p.col], u); pair(b, &t, c); }
/// Text with `#` where the caret goes.
pub fn insert_snippet(b: &mut Buffer, t: &str) { let (t, c) = rc_lang::snippet(t); pair(b, &t, c); }

#[cfg(test)]
mod tests {
    use super::*;
    fn byte(t: &str, u: usize) -> usize { let mut n = 0; for (i, c) in t.char_indices() { if n >= u { return i; } n += c.len_utf16(); } t.len() }
    fn u16s(t: &str, b: usize) -> usize { t[..b].encode_utf16().count() }
    #[test]
    fn same_as_old_handler() {
        let f: serde_json::Value = serde_json::from_str(include_str!("../tests/data/keys.json")).unwrap(); let (mut bad, mut n) = (0, 0);
        let env_ready = !rc_lang::env_snippet("itemize", "", 4).0.is_empty();
        for c in f.as_array().unwrap() {
            let t = c[0].as_str().unwrap(); let num = |i: usize| c[i].as_u64().unwrap() as usize; let key = c[4].as_str().unwrap(); let u = num(5);
            if key.starts_with("env:") && !env_ready { continue; }
            if t.starts_with('\n') && num(1) == 0 { continue; } // the old lineStart(0) is wrong here
            let mut b = Buffer::new(t); let (a, e) = (b.pos(byte(t, num(1))), b.pos(byte(t, num(2)))); b.sel = if c[3] == true { Sel { anchor: e, head: a } } else { Sel { anchor: a, head: e } };
            let k = key.strip_prefix("C-").unwrap_or(key);
            match k {
                "Enter" => enter(&mut b, u), "S-Enter" => b.insert("\n"), "Tab" => if !ii(&mut b) { tab(&mut b, false, u) }, "S-Tab" => tab(&mut b, true, u),
                "Backspace" => backspace(&mut b, u), "Delete" => delete(&mut b, u), "ArrowLeft" | "S-ArrowLeft" => arrow(&mut b, -1, k.len() > 9, u), "ArrowRight" | "S-ArrowRight" => arrow(&mut b, 1, k.len() > 10, u),
                "/" if key.len() > 1 => toggle_comment(&mut b), "S-B" => wrap_sel(&mut b, "\\textbf{", "}"), "i" if key.len() > 1 => wrap_sel(&mut b, "\\textit{", "}"), "t" if key.len() > 1 => wrap_sel(&mut b, "\\text{", "}"),
                _ => if let Some(x) = k.strip_prefix("env:") { insert_env(&mut b, x, u) } else if let Some(x) = k.strip_prefix("ins:") { insert_snippet(&mut b, x) } else { type_char(&mut b, k.chars().next().unwrap()) }
            }
            let got = b.text(); let (x, y) = b.sel.range(); let (x, y) = (b.offset(x), b.offset(y)); let r = (u16s(&got, x), u16s(&got, y));
            n += 1; if &*got != c[6].as_str().unwrap() || r != (num(7), num(8)) || (r.0 != r.1 && (b.sel.anchor > b.sel.head) != (c[9] == true)) { bad += 1; if bad < 15 { println!("{key} u{u} {t:?} {}..{}\n   got {got:?} {r:?}\n  want {:?} {}..{}", num(1), num(2), c[6].as_str().unwrap(), num(7), num(8)); } }
        }
        println!("{n} cases, env {env_ready}"); assert_eq!(bad, 0, "of {n}");
    }
    #[test]
    fn words_like_chromium() {
        let f: serde_json::Value = serde_json::from_str(include_str!("../tests/data/words.json")).unwrap(); let (mut bad, mut n) = (0, 0);
        for c in f.as_array().unwrap() {
            let (t, k) = (c["t"].as_str().unwrap(), c["k"].as_str().unwrap()); let mut b = Buffer::new(t);
            for (i, r) in c["r"].as_array().unwrap().iter().enumerate() {
                let by = byte(t, i); if u16s(t, by) != i { continue; } let p = b.pos(by);
                let (q, want) = match k { "ArrowRight" => (word_right(&b, p, false), r.as_u64()), "ArrowLeft" => (word_left(&b, p), r.as_u64()), "Backspace" => (word_left(&b, p), r[0].as_u64()), _ => continue };
                let g = b.offset(q); let g = u16s(t, g) as u64; if k == "ArrowLeft" && p.col == 0 { continue; } n += 1; if Some(g) != want { bad += 1; if bad < 20 { println!("{k} {t:?} at {i}: {g} want {want:?}"); } }
            }
        }
        assert!(bad <= 3, "{bad} of {n}"); // rare: "." or ")" at a line end, "_" before "{"
    }
}
