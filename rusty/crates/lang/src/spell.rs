//! Which words are known, underlines of one line, corrections.
use crate::{dict::{Dict, DictLang}, index::ProjectIndex, tex};
use rustc_hash::{FxHashMap, FxHashSet};
use std::{ops::Range, sync::LazyLock};

/// A word to underline (bytes of the line).
#[derive(Clone, Debug, PartialEq)]
pub struct SpellSpan { pub range: Range<usize>, /// false: unknown word (error colour), true: known word with wrong capitals (warning colour)
    pub case: bool }
/// The word at the caret or under the mouse button.
#[derive(Clone, Debug, PartialEq)]
pub enum WordHint {
    /// Footer: `+ Add “word” to dictionary`; menu: `Lang::suggestions(word)` + "Add … to dictionary"
    Unknown { word: String, range: Range<usize> },
    /// Footer: `Capitalisation → „fix“ (click to apply)`; replace `range` by `fix`
    Case { word: String, range: Range<usize>, fix: String },
}
impl WordHint {
    /// Text of the footer hint (`#spellHint`).
    pub fn footer(&self) -> String {
        match self { WordHint::Unknown { word, .. } => format!("+ Add “{word}” to dictionary"), WordHint::Case { fix, .. } => format!("Capitalisation → „{fix}“ (click to apply)") }
    }
}
/// Autocorrect result: replace `range` of the line by `to`. Footer: [`Correction::info`]; Backspace as the next key restores `from`.
#[derive(Clone, Debug, PartialEq)]
pub struct Correction { pub range: Range<usize>, pub from: String, pub to: String }
impl Correction { pub fn info(&self) -> String { format!("{} → {}  (⌫ undo)", self.from, self.to) } }

pub(crate) fn wch(c: char) -> bool { c.is_ascii_alphabetic() || matches!(c, 'Ä' | 'Ö' | 'Ü' | 'ä' | 'ö' | 'ü' | 'ß') }
fn up(c: char) -> bool { c.is_ascii_uppercase() || matches!(c, 'Ä' | 'Ö' | 'Ü') }
fn low(c: char) -> bool { c.is_ascii_lowercase() || matches!(c, 'ä' | 'ö' | 'ü' | 'ß') }
pub(crate) fn cap_first(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
pub(crate) fn starts_up(s: &str) -> bool { s.chars().next().is_some_and(up) }
fn camel(w: &str) -> bool { w.chars().zip(w.chars().skip(1)).any(|(a, b)| low(a) && up(b)) }
/// "STrahlung": two capitals, then two or more small letters
fn two_caps(w: &str) -> bool { let mut c = w.chars(); c.next().is_some_and(up) && c.next().is_some_and(up) && c.clone().count() >= 2 && c.all(low) }
/// The word (letters only) that ends at / contains byte `col`.
pub(crate) fn word_at(l: &str, col: usize) -> Range<usize> {
    let a = l[..col].char_indices().rev().take_while(|c| wch(c.1)).last().map_or(col, |c| c.0);
    let b = l[col..].char_indices().find(|c| !wch(c.1)).map_or(l.len(), |c| col + c.0);
    a..b
}

// ---------------------------------------------------------------- which parts of a line are prose (hiLine)
const RAW: &[&str] = &["label", "ref", "eqref", "autoref", "cref", "Cref", "pageref", "nameref", "vref", "input", "include", "subfile", "includegraphics", "usepackage", "RequirePackage", "documentclass", "url", "href", "bibliography", "bibliographystyle", "addbibresource", "graphicspath", "hypersetup", "si", "SI", "num", "unit", "qty", "ang", "usetheme", "usecolortheme", "definecolor", "color", "textcolor", "lstinputlisting", "setlength", "setcounter", "newcommand", "renewcommand", "providecommand", "DeclareMathOperator", "newenvironment", "renewenvironment", "pagestyle", "thispagestyle", "pagenumbering", "newpage", "clearpage", "lstset", "geometry", "captionsetup", "setlist"];
const SEC: &[&str] = &["part", "chapter", "section", "subsection", "subsubsection", "paragraph", "subparagraph", "title", "frametitle", "framesubtitle"];
/// `[ … ]` at `j` → index behind it
fn opt(b: &[u8], j: usize) -> Option<usize> {
    if b.get(j) != Some(&b'[') { return None; }
    let mut d = 0; for (e, c) in b.iter().enumerate().skip(j) { match c { b'[' => d += 1, b']' => { d -= 1; if d == 0 { return Some(e + 1); } } _ => {} } } None
}
fn grp(b: &[u8], j: usize) -> Option<usize> {
    if b.get(j) != Some(&b'{') { return None; }
    let (mut d, mut e) = (0, j); while e < b.len() { match b[e] { b'\\' => e += 1, b'{' => d += 1, b'}' => { d -= 1; if d == 0 { return Some(e + 1); } } _ => {} } e += 1; } None
}
/// `  key = value` inside a multi-line `\hypersetup{…}`: code, not prose
fn key_value(l: &str) -> bool {
    let t = l.trim_start(); let b = t.as_bytes();
    if !b.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'@') { return false; }
    let n = b.iter().position(|c| !(c.is_ascii_alphanumeric() || matches!(c, b'_' | b'@' | b'-'))).unwrap_or(b.len());
    b.get(n) == Some(&b'=') || b.get(n).is_some_and(|c| *c == b' ' || *c == b'\t') && b.get(n + 1) == Some(&b'=')
}
fn walk(l: &str, mut m: bool, mut out: impl FnMut(Range<usize>)) -> bool {
    let b = l.as_bytes(); let kv = !m && key_value(l); let (mut i, mut s) = (0, 0);
    macro_rules! flush { () => { if s < i && !m && !kv { out(s..i) } } }
    let letter = |c: u8| c.is_ascii_alphabetic() || c == b'@';
    while i < b.len() {
        match b[i] {
            b'%' => { flush!(); return m; }
            b'\\' => {
                flush!(); let n = b.get(i + 1).copied().unwrap_or(0);
                if matches!(n, b'(' | b'[') { m = true; i += 2; s = i; continue; }
                if matches!(n, b')' | b']') { m = false; i += 2; s = i; continue; }
                let mut j = i + 1;
                if letter(n) { while j < b.len() && letter(b[j]) { j += 1; } } else { j = l[i + 1..].chars().next().map_or(l.len(), |c| i + 1 + c.len_utf8()); }
                let name = &l[i + 1..j]; if letter(n) && b.get(j) == Some(&b'*') { j += 1; }
                i = j;
                if name == "\\" { if !m && let Some(e) = opt(b, i) { i = e; } }
                else if (name == "begin" || name == "end") && b[j - 1] != b'*' && b.get(j) == Some(&b'{') && let Some(k) = l[j..].find('}') { i = j + k + 1; if name == "begin" && let Some(e) = opt(b, i) { i = e; } }
                else if RAW.contains(&name) || name.contains("cite") && !name.contains('@') { for _ in 0..4 { match opt(b, i).or_else(|| grp(b, i)) { Some(e) => i = e, None => break } } }
                else if SEC.contains(&name) { if let Some(e) = opt(b, i) { i = e; } }
                else if !m && letter(n) && !["left", "right", "big", "Big"].iter().any(|p| name.starts_with(p)) && let Some(e) = opt(b, i) { i = e; }
                s = i;
            }
            b'$' => { flush!(); m = !m; i += if b.get(i + 1) == Some(&b'$') { 2 } else { 1 }; s = i; }
            b'{' | b'}' | b'&' | b'~' | b'#' => { flush!(); i += 1; s = i; }
            b'^' | b'_' if m => { i += 1; s = i; }
            _ => i += 1,
        }
    }
    flush!(); m
}
/// The parts of a line that count as prose (spell-checked), as the old highlighter saw them. `math`: the line starts inside `$…`/`\[…`.
pub fn prose(line: &str, math: bool) -> Vec<Range<usize>> { let mut v = vec![]; walk(line, math, |r| v.push(r)); v }
/// Is the end of the line inside math? (State for the next line, same rule as the highlighter.)
pub fn line_math_after(line: &str, math: bool) -> bool { walk(line, math, |_| {}) }

// ---------------------------------------------------------------- contexts without spelling
static DOLLAR: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(^|[^\\])\$").unwrap());
static RAWARG: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\\(label|ref|eqref|autoref|cref|Cref|pageref|nameref|vref|[a-zA-Z]*cite[a-zA-Z]*|input|include|subfile|includegraphics|usepackage|RequirePackage|documentclass|url|href|begin|end|bibliography|bibliographystyle|addbibresource|graphicspath|newcommand|renewcommand|providecommand|newenvironment|hypersetup|si|SI|num|unit|qty|ang|usetheme|usecolortheme|definecolor|color|textcolor|setlength|setcounter|pagestyle|thispagestyle|lstinputlisting)\*?(\[[^\]]*\])*\{[^}]*$").unwrap());
/// Comment, inline math or an argument that names something: no autocorrect, no word suggestions, no spelling hint.
pub(crate) fn skip_ctx(before: &str) -> bool {
    let open = |a: &str, z: &str| before.rfind(a).is_some_and(|i| !before[i + 2..].contains(z));
    tex::has_comment(before) || before.contains('$') && DOLLAR.find_iter(before).count() % 2 == 1 || open("\\(", "\\)") || open("\\[", "\\]") || before.contains('\\') && RAWARG.is_match(before)
}
pub(crate) fn warm() { LazyLock::force(&DOLLAR); LazyLock::force(&RAWARG); }

// ---------------------------------------------------------------- words
/// Everything a spelling question depends on.
pub(crate) struct Speller<'a> { pub dict: &'a Dict, pub user: &'a FxHashSet<String>, pub ix: &'a ProjectIndex, pub nouns: bool, pub cache: &'a parking_lot::Mutex<FxHashMap<Box<str>, bool>> }

/// Calls `f` with every string one edit away (delete, swap, replace, insert) until it returns true. Order as in the old app.
fn edits1(w: &str, al: &[char], mut f: impl FnMut(&str) -> bool) {
    let c: Vec<char> = w.chars().collect(); let n = c.len(); let mut s = String::with_capacity(w.len() + 4);
    for i in 0..=n {
        let mut put = |mid: &[char], skip: usize| { s.clear(); s.extend(&c[..i]); s.extend(mid); s.extend(&c[i + skip..]); f(&s) };
        if i < n && put(&[], 1) { return; }
        if i + 1 < n && put(&[c[i + 1], c[i]], 2) { return; }
        for a in al { if i < n && put(&[*a], 1) || put(&[*a], 0) { return; } }
    }
}
fn umlauts(lw: &str) -> String { lw.replace("ae", "ä").replace("oe", "ö").replace("ue", "ü") }
const NOUNSUF: &[&str] = &["ung", "ungen", "heit", "heiten", "keit", "keiten", "schaft", "schaften", "tion", "tionen", "ität", "itäten", "ismus", "nis", "nisse", "tum", "ling", "linge"];

impl Speller<'_> {
    fn de(&self) -> bool { self.dict.lang == DictLang::De }
    pub fn known_lower(&self, lw: &str) -> bool {
        if let Some(r) = self.cache.lock().get(lw) { return *r; }
        let r = self.compute(lw); self.cache.lock().insert(lw.into(), r); r
    }
    fn compute(&self, lw: &str) -> bool { self.user.contains(lw) || self.ix.word(lw).is_some_and(|p| p.n >= 2) || self.dict.suffix_known(lw) || self.de() && self.dict.compound(lw, 0) }
    pub fn known(&self, w: &str) -> bool { self.known_lower(&w.to_lowercase()) }
    /// Known word with the wrong capitals: "STrahlung" → "Strahlung", German noun written small: "strahlung" → "Strahlung"
    pub fn case_fix(&self, w: &str) -> Option<String> {
        if w.chars().take(3).count() < 3 { return None; }
        let lw = w.to_lowercase(); if self.user.contains(&lw) { return None; }
        if two_caps(w) { return self.known_lower(&lw).then(|| { let mut c = w.chars(); c.next().into_iter().chain(c.as_str().to_lowercase().chars()).collect() }); }
        if self.de() && self.nouns && w == lw { return self.dict.cased(&lw).map(Into::into); }
        None
    }
    pub fn line(&self, l: &str, math: bool, caret: Option<usize>) -> Vec<SpellSpan> {
        let mut out = vec![];
        walk(l, math, |r| {
            let t = &l[r.clone()]; let mut it = t.char_indices().peekable();
            while let Some((a, c)) = it.next() {
                if !wch(c) { continue; }
                let mut n = 1; while it.next_if(|x| wch(x.1)).is_some() { n += 1; }
                let b = it.peek().map_or(t.len(), |x| x.0); if n < 3 { continue; }
                let (x, y) = (r.start + a, r.start + b); if caret.is_some_and(|c| c >= x && c <= y) { continue; }
                if t[..a].chars().next_back().is_some_and(|c| c.is_ascii_digit() || "_:@/\\.".contains(c)) || t[b..].chars().next().is_some_and(|c| c.is_ascii_digit() || "_:@/".contains(c)) { continue; }
                let w = &t[a..b];
                let bad = !w.chars().all(up) && !camel(w) && !self.known(w);
                if bad || self.case_fix(w).is_some() { out.push(SpellSpan { range: x..y, case: !bad }); }
            }
        });
        out
    }
    pub fn hint(&self, l: &str, col: usize) -> Option<WordHint> {
        let r = word_at(l, col); let w = &l[r.clone()]; if w.is_empty() { return None; }
        if self.known(w) { let fix = self.case_fix(w)?; return (!skip_ctx(&l[..r.start])).then(|| WordHint::Case { word: w.into(), range: r, fix }); }
        (w.chars().count() >= 3 && !skip_ctx(&l[..r.start])).then(|| WordHint::Unknown { word: w.into(), range: r })
    }
    pub fn suggestions(&self, w: &str) -> Vec<String> {
        let lw = w.to_lowercase(); let mut sc: Vec<(String, u32)> = vec![]; let mut at: FxHashMap<String, usize> = Default::default();
        edits1(&lw, self.dict.lang.alphabet(), |c| {
            let s = match self.dict.entry(c) { Some(e) if e.rank != crate::dict::NONE => e.rank, Some(e) if e.stem => 60_000 + c.chars().count() as u32, _ if self.ix.word(c).is_some_and(|p| p.n >= 2) => 60_000 + c.chars().count() as u32, _ => return false };
            match at.get(c) { Some(i) => sc[*i].1 = sc[*i].1.min(s), None => { at.insert(c.into(), sc.len()); sc.push((c.into(), s)); } } false
        });
        sc.sort_by_key(|x| x.1); sc.truncate(5);
        sc.into_iter().map(|(c, _)| { let o = self.proper(&c); if starts_up(w) { cap_first(&o) } else { o } }).collect()
    }
    /// Dictionary spelling, else the project's, else as it is.
    fn proper(&self, c: &str) -> String { self.dict.cased(c).map(Into::into).or_else(|| self.ix.word(c).map(|p| p.w.clone())).unwrap_or_else(|| c.into()) }

    pub fn correction(&self, w: &str) -> Option<String> {
        let n = w.chars().count(); if !(3..=30).contains(&n) { return None; }
        if two_caps(w) && self.known(w) { return self.case_fix(w); }
        if w.chars().all(up) || camel(w) { return None; }
        let (lw, d, cap) = (w.to_lowercase(), self.dict, starts_up(w)); let fit = |o: String| if cap { cap_first(&o) } else { o };
        let um = umlauts(&lw);
        if self.de() && um != lw || self.de() && ["ae", "oe", "ue"].iter().any(|x| lw.contains(x)) {
            // fuer -> für, ueber -> über, Groesse -> Größe (only when the umlaut form is clearly the common word)
            if !self.user.contains(&lw) {
                let mut b: Option<(String, u32)> = None;
                for u in [um.clone(), um.replace("ss", "ß")] { if let Some(r) = d.rank(&u).or_else(|| d.stem(&u).then_some(45_000)) && u != lw && b.as_ref().is_none_or(|b| r < b.1) { b = Some((u, r)); } }
                if let Some((u, r)) = b && !d.stem(&lw) && d.rank(&lw).is_none_or(|rl| r as u64 * 5 < rl as u64) { return Some(fit(d.cased(&u).unwrap_or(&u).into())); }
            }
        }
        if self.known_lower(&lw) {
            if self.de() && self.nouns && w == lw && !self.user.contains(&lw) {
                if let Some(c) = d.cased(&lw) { return Some(c.into()); }
                if n >= 6 && NOUNSUF.iter().any(|s| lw.ends_with(s)) && !d.stem(&lw) { return Some(cap_first(&lw)); }
            }
            return None;
        }
        let al = d.lang.alphabet(); let mut best: Option<(String, i64)> = None;
        if self.de() && um != lw && d.entry(&um).is_some_and(|e| e.stem || e.rank != crate::dict::NONE) { best = Some((um, -1)); }
        if best.is_none() { edits1(&lw, al, |c| { if let Some(r) = d.rank(c) && best.as_ref().is_none_or(|b| (r as i64) < b.1) { best = Some((c.into(), r as i64)); } false }); }
        if best.as_ref().is_some_and(|b| b.1 > 20_000) { best = None; }
        if best.is_none() { edits1(&lw, al, |c| { let hit = self.ix.word(c).is_some_and(|p| p.n >= 2); if hit { best = Some((c.into(), 0)); } hit }); }
        if best.is_none() {   // rarer words (Dosimetire → Dosimetrie): only if there is a single candidate
            let mut one: Option<String> = None; let mut many = false;
            edits1(&lw, al, |c| { if d.stem(c) || self.user.contains(c) { match &one { Some(o) if o != c => many = true, Some(_) => {} None => one = Some(c.into()) } } many });
            if !many { best = one.map(|o| (o, 0)); }
        }
        if best.is_none() && n >= 8 && self.de() {   // compounds: Ionisationskamer → Ionisationskammer (no replaced letters)
            let c: Vec<char> = lw.chars().collect(); let mut cand: Vec<(String, u8)> = vec![];
            let mut put = |s: String, k: u8| if s != lw { match cand.iter_mut().find(|x| x.0 == s) { Some(x) => x.1 = x.1.min(k), None => cand.push((s, k)) } };
            for i in 0..c.len() {
                let mk = |mid: &[char], skip: usize| c[..i].iter().chain(mid).chain(&c[i + skip..]).collect::<String>();
                put(mk(&[], 1), if c.get(i + 1) == Some(&c[i]) || i > 0 && c[i - 1] == c[i] { 0 } else { 2 });   // doubled letter typed → most likely
                if i + 1 < c.len() { put(mk(&[c[i + 1], c[i]], 2), 1); }                                          // swapped letters
                put(mk(&[c[i]], 0), 2);                                                                            // missing doubled letter
            }
            let mut ok: Vec<_> = cand.into_iter().filter(|x| self.compute(&x.0)).collect(); ok.sort_by_key(|x| x.1);
            if ok.len() == 1 || ok.len() > 1 && ok[0].1 < ok[1].1 { best = Some((ok.swap_remove(0).0, 0)); }
        }
        let (b, r) = best?; if n <= 3 && r > 2000 { return None; }
        let out = fit(self.proper(&b)); (out != w).then_some(out)
    }
    pub fn autocorrect(&self, l: &str, col: usize) -> Option<Correction> {
        let pre = &l[..col]; let a = pre.char_indices().rev().take_while(|c| wch(c.1)).last()?.0; let (before, w) = pre.split_at(a);
        if before.chars().next_back().is_some_and(|c| c.is_ascii_digit() || "\\@_:/.-".contains(c)) || skip_ctx(before) { return None; }
        Some(Correction { range: a..col, from: w.into(), to: self.correction(w)? })
    }
}
