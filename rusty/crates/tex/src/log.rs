//! Reads errors, warnings and boxes from a TeX log (`parseLog`).
use crate::{job::Job, re};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind { Error, Warning, Box }
impl Kind { /// Text of the coloured tag.
    pub fn tag(self) -> &'static str { match self { Kind::Error => "error", Kind::Warning => "warning", Kind::Box => "Box" } } }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub kind: Kind, /// relative to the project; absolute for files outside of it; `None`: unknown (shown as the main document)
    pub file: Option<String>, /// 1-based
    pub line: Option<u32>, pub msg: String, /// source context of an error ("" if none)
    pub ctx: String }
impl Issue {
    /// `file · line N`
    pub fn location(&self, main: &str) -> String { let f = self.file.as_deref().unwrap_or(main); self.line.map_or_else(|| f.to_string(), |l| format!("{f} · line {l}")) }
}
/// Shown when the list is empty.
pub const NO_ISSUES: &str = "No errors or warnings. Clean build.";
const NO_START: &str = "The TeX program could not be started. Check Settings → TeX installation.";

/// Errors, then warnings, then boxes, each in log order.
pub fn sorted(issues: &[Issue]) -> Vec<&Issue> { let mut v: Vec<_> = issues.iter().collect(); v.sort_by_key(|i| i.kind); v }

/// `raw` is the output of the programs, only needed to notice that TeX could not be started.
pub fn parse_log(job: &Job, log: &str, raw: &str) -> Vec<Issue> {
    let mut out = vec![]; let mut seen: Vec<String> = vec![]; let mut keys: HashSet<String> = HashSet::new();
    let l: Vec<&str> = log.split('\n').map(|x| x.strip_suffix('\r').unwrap_or(x)).collect();
    let num = |m: Option<regex::Match>| m.and_then(|m| m.as_str().parse::<u32>().ok()).filter(|n| *n > 0);
    for (i, s) in l.iter().enumerate() {
        // cheap look at the first bytes: logs are long, most lines are none of these
        if let Some(m) = s.contains(": ").then(|| re!(r"^(.+?\.(?:tex|sty|cls|bib|bbl|ltx)):(\d+): (.*)$").captures(s)).flatten() {
            let key = format!("{}{}{}", &m[1], &m[2], &m[3]); if !keys.insert(key.clone()) { continue; } seen.push(key);
            let ctx = (i + 1..l.len().min(i + 6)).find(|k| re!(r"^l\.\d+").is_match(l[*k])).map(|k| format!("{}\n{}", l[k], l.get(k + 1).unwrap_or(&""))).unwrap_or_default();
            out.push(Issue { kind: Kind::Error, file: Some(job.rel_file(&m[1])), line: num(m.get(2)), msg: m[3].into(), ctx });
        } else if let Some(msg) = s.strip_prefix("! ") {
            if seen.iter().any(|x| x.ends_with(msg)) { continue; } seen.push(format!("!{msg}"));
            let blk = l[i..l.len().min(i + 12)].join("\n");
            out.push(Issue { kind: Kind::Error, file: None, line: re!(r"l\.(\d+)").captures(&blk).and_then(|c| num(c.get(1))), msg: msg.into(), ctx: String::new() });
        } else if let Some(m) = s.contains(" Warning: ").then(|| re!(r"^(?:LaTeX|Package (\S+)|Class (\S+)) Warning: (.*)$").captures(s)).flatten() {
            let mut msg = m[3].to_string();
            for x in l.iter().skip(i + 1).take(5) { let Some(c) = re!(r"^\(\S+\)\s+(.*)$").captures(x) else { break }; msg += " "; msg += c[1].trim(); }
            let line = re!(r"on input line (\d+)").captures(&msg).and_then(|c| num(c.get(1)));
            if let Some(p) = m.get(1).or(m.get(2)) { msg = format!("{}: {msg}", p.as_str()); }
            out.push(Issue { kind: Kind::Warning, file: None, line, msg, ctx: String::new() });
        } else if s.starts_with("Overfull \\") || s.starts_with("Underfull \\") {
            let Some(m) = re!(r"^(?:Overfull|Underfull) \\[hv]box.*?(?:lines (\d+)--\d+|line (\d+))?\s*$").captures(s) else { continue };
            out.push(Issue { kind: Kind::Box, file: None, line: num(m.get(1).or(m.get(2))), msg: s.trim().into(), ctx: String::new() });
        }
    }
    if log.is_empty() && re!(r"(?i)not found|command not found|is not recognized|could not be started").is_match(raw) {
        let n = raw.char_indices().rev().nth(599).map_or(0, |x| x.0);
        out.push(Issue { kind: Kind::Error, file: None, line: None, msg: NO_START.into(), ctx: raw[n..].into() });
    }
    out
}
/// Mark of one editor line: errors win over warnings, boxes count as warnings. `msgs` for the hover card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineMark { /// `Error` or `Warning`
    pub kind: Kind, pub msgs: Vec<String> }
/// File → 1-based line → mark. Issues without a file count for the main document.
pub fn line_marks(issues: &[Issue], main: &str) -> HashMap<String, BTreeMap<u32, LineMark>> {
    let mut m: HashMap<String, BTreeMap<u32, LineMark>> = HashMap::new();
    for it in issues {
        let Some(l) = it.line else { continue }; let kind = if it.kind == Kind::Error { Kind::Error } else { Kind::Warning };
        let e = m.entry(it.file.clone().unwrap_or_else(|| main.into())).or_default().entry(l).or_insert_with(|| LineMark { kind, msgs: vec![] });
        if kind < e.kind { e.kind = kind; e.msgs.clear(); }
        if kind == e.kind { e.msgs.push(it.msg.clone()); }
    }
    m
}
/// The first real error of a log ("" if none): the reason why there is no PDF.
pub fn first_error(log: &str) -> String {
    re!(r"(?m)^(?:! |[^\n]+?:\d+: )(.+)$").captures_iter(log).map(|c| c[1].trim().to_string()).find(|t| !t.starts_with("==> Fatal error") && !t.starts_with("Emergency stop")).unwrap_or_default()
}
pub fn is_fatal(log: &str) -> bool { re!(r"Fatal error occurred|no output PDF file produced|\(job aborted|Emergency stop").is_match(log) }

#[cfg(test)]
mod tests {
    use super::*;
    const LOG: &str = "This is pdfTeX\r\n./chapters/a.tex:12: Undefined control sequence.\r\nl.12 Text \\foo\r\n              bar\r\n\r\n./chapters/a.tex:12: Undefined control sequence.\n! Undefined control sequence.\n! Missing $ inserted.\n<inserted text>\nl.33 x_1\nLaTeX Warning: Reference `x' on page 1 undefined on input line 7.\nPackage hyperref Warning: Token not allowed in a PDF string\n(hyperref)                removing `math shift' on input line 9.\n\nClass foo Warning: Old.\nOverfull \\hbox (12.0pt too wide) in paragraph at lines 20--24\nUnderfull \\vbox (badness 10000) has occurred while \\output is active []\nOverfull \\hbox (3.0pt too wide) detected at line 41\nC:\\tl\\tex\\x.sty:3: Bad\n";
    #[test]
    fn all_kinds() {
        let v = parse_log(&Job::new("/p", "main.tex"), LOG, "");
        let s: Vec<_> = v.iter().map(|i| (i.kind, i.file.as_deref(), i.line, i.msg.as_str())).collect();
        use Kind::*;
        assert_eq!(s, vec![
            (Error, Some("chapters/a.tex"), Some(12), "Undefined control sequence."), (Error, None, Some(33), "Missing $ inserted."),
            (Warning, None, Some(7), "Reference `x' on page 1 undefined on input line 7."), (Warning, None, Some(9), "hyperref: Token not allowed in a PDF string removing `math shift' on input line 9."), (Warning, None, None, "foo: Old."),
            (Box, None, Some(20), "Overfull \\hbox (12.0pt too wide) in paragraph at lines 20--24"), (Box, None, None, "Underfull \\vbox (badness 10000) has occurred while \\output is active []"), (Box, None, Some(41), "Overfull \\hbox (3.0pt too wide) detected at line 41"),
            (Error, Some("C:/tl/tex/x.sty"), Some(3), "Bad")]);
        assert_eq!(v[0].ctx, "l.12 Text \\foo\n              bar"); assert_eq!(v[0].location("main.tex"), "chapters/a.tex · line 12");
        assert_eq!(sorted(&v)[2].msg, "Bad");
        let m = line_marks(&v, "main.tex"); assert_eq!((m["main.tex"][&33].kind, m["main.tex"][&20].kind, m["chapters/a.tex"].len()), (Error, Warning, 1));
    }
    #[test]
    fn not_started_and_fatal() {
        let v = parse_log(&Job::new("/p", "main.tex"), "", "$ pdflatex main.tex\npdflatex could not be started"); assert_eq!(v[0].msg, NO_START);
        assert_eq!(first_error("x\n./a.tex:3: LaTeX Error: File `x.sty' not found.\n! Emergency stop."), "LaTeX Error: File `x.sty' not found.");
        assert_eq!(first_error("! Emergency stop.\n./a.tex:9:  ==> Fatal error occurred, no output PDF file produced!"), "");
        assert!(is_fatal("a.tex:9:  ==> Fatal error occurred"));
    }
}
