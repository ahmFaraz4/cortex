//! Suggestion list: context, entries, accepting.
use crate::{dict::Dict, index::{re, ProjectIndex}, service::Doc, spell::{cap_first, skip_ctx, starts_up, wch}, tables::*, tex};
use rc_text::Pos;
use regex::Regex;
use rustc_hash::{FxHashMap, FxHashSet};
use std::{borrow::Cow, cmp::Ordering, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Cite, Ref, Acro, Env, End, Tex, Img, Pkg, Arg, Cmd, Word }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// shown text; the first occurrence (ignoring case) of `Completion::typed` in it is drawn bold in accent
    pub label: String,
    /// inserted text, `#` = caret (commands only)
    pub ins: String,
    /// muted text on the right
    pub desc: String,
    /// citation number column: `None` = no column for this entry ("" = empty column); if any entry has `Some`, all get the column
    pub num: Option<String>,
    /// already typed out exactly: Enter makes a normal new line instead of accepting
    pub exact: bool,
    pub(crate) more: bool, pub(crate) wrap: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Completion { pub kind: Kind, /// the text before the caret that an entry replaces
    pub typed: String, pub items: Vec<Item>, /// selected entry; change it with ↑ ↓
    pub sel: usize,
    /// true when this list continues `prev` with the same selected entry: keep the scroll position
    pub kept: bool }

/// Result of accepting: replace `from..to` by `text` as one undo step, then put the caret at `caret` (position after the edit).
/// `reopen`: ask `complete` again right away (`\ref{` → labels, figure → images); otherwise do not open the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Accept { pub from: Pos, pub to: Pos, pub text: String, pub caret: Pos, pub reopen: bool }

impl Completion {
    /// Bottom line of the list.
    pub fn hint(&self) -> &'static str { if self.kind == Kind::Word { "Tab accept · ↑↓ choose · Esc close" } else { "↵ or Tab accept · ↑↓ choose · Esc close" } }
    pub fn next(&mut self) { self.sel = (self.sel + 1) % self.items.len(); }
    pub fn prev(&mut self) { self.sel = (self.sel + self.items.len() - 1) % self.items.len(); }
    /// Does Enter accept the selected entry (else: close the list and insert a new line)?
    pub fn enter_accepts(&self) -> bool { self.kind != Kind::Word && !self.items.get(self.sel).is_some_and(|i| i.exact) }
    /// `tab`: spaces per indent level (2 or 4). `doc` must still be the state the list was made for.
    pub fn accept(&self, i: usize, doc: Doc, tab: usize) -> Option<Accept> {
        let it = self.items.get(i)?; let s = doc.caret; let l = doc.lines.get(s.line)?;
        let a = s.col.checked_sub(self.typed.len())?; let next = l.get(s.col..)?.chars().next();
        let done = |from: usize, to: usize, text: String, caret: usize, reopen: bool| Some(Accept { from: Pos::new(s.line, from), to: Pos::new(s.line, to), caret: after(Pos::new(s.line, from), &text, caret), text, reopen });
        if self.kind == Kind::Env {
            let ind = &l[..a]; let ind = &ind[..ind.len() - ind.trim_start().len()];
            let (t, hash) = env_body(&it.ins, ind, tab); let mut text = format!("{}}}", it.ins); let base = text.len(); text += &t.replacen('#', "", 1);
            return done(a, s.col + (next == Some('}')) as usize, text, base + hash.unwrap_or(0), hash.is_some());
        }
        let caret = it.ins.find('#'); let mut ins = it.ins.replacen('#', "", 1);
        if it.wrap && self.kind == Kind::Cmd {   // math command outside a formula → $\alpha$
            let c = caret.map_or(ins.len() + 2, |c| c + 2); return done(a - 1, s.col, format!("$\\{ins}$"), c, false);
        }
        let braced = matches!(self.kind, Kind::Cite | Kind::Ref | Kind::Tex | Kind::Img | Kind::End | Kind::Pkg);
        if braced && !matches!(next, Some('}' | ',')) { ins.push('}'); }
        let c = caret.unwrap_or(ins.len());
        let reopen = it.more || self.kind == Kind::Cmd && (if c == 0 { &l[..a] } else { &ins[..c] }).ends_with(['[', '{']);
        // the caret goes behind a closing brace that is already there
        if braced && caret.is_none() && next == Some('}') { ins.push('}'); let n = ins.len(); return done(a, s.col + 1, ins, n, reopen); }
        done(a, s.col, ins, c, reopen)
    }
}
/// Position of byte `off` of `text` when it is inserted at `p`.
fn after(p: Pos, text: &str, off: usize) -> Pos { let t = &text[..off]; match t.rfind('\n') { Some(i) => Pos::new(p.line + t.matches('\n').count(), t.len() - i - 1), None => Pos::new(p.line, p.col + off) } }
/// What follows `\begin{name}`: options, indented body with `#`, `\end{name}`; and the place of the `#`.
fn env_body(name: &str, ind: &str, tab: usize) -> (String, Option<usize>) {
    let mut body = ENVBODY.iter().find(|e| e.0 == name).map_or("#", |e| e.1); let mut opt = "";
    let e = match body.as_bytes()[0] { b'[' => body.find(']'), b'{' => body.find(['}', '\n']).filter(|e| body.as_bytes()[*e] == b'}'), _ => None };
    if let Some(e) = e { opt = &body[..=e]; body = &body[e + 1..]; body = body.strip_prefix('\n').unwrap_or(body); }
    let u = " ".repeat(tab); let mut t = format!("{opt}\n"); for l in body.split('\n') { t += ind; t += &u; t += l; t.push('\n'); }
    t += ind; t += "\\end{"; t += name; t.push('}'); let h = t.find('#'); (t, h)
}
/// Insert menu: an environment with its body template at the caret (`insertEnv`). `before`: the line up to the caret.
/// Returns (text, byte offset of the caret in it).
pub fn env_snippet(name: &str, before: &str, tab: usize) -> (String, usize) {
    let ind = &before[..before.len() - before.trim_start().len()];
    let lead = if before.trim().is_empty() { String::new() } else { format!("\n{ind}") };
    snippet(&format!("{lead}\\begin{{{name}}}{}", env_body(name, ind, tab).0))
}
/// `\section{#}` → (text without `#`, caret offset; end if there is no `#`).
pub fn snippet(t: &str) -> (String, usize) { match t.find('#') { Some(i) => (t.replacen('#', "", 1), i), None => (t.into(), t.len()) } }

// ---------------------------------------------------------------- where is the caret?
#[derive(Clone, Copy, Debug)]
enum Prov { Kind(&'static str), List(&'static [&'static str]), Keys(&'static [(&'static str, Val)]) }
struct Ctx<'a> { kind: Kind, p: &'a str, /// `\ref`: command and the text before it; keys: the whole option list
    cmd: &'a str, before: &'a str, prov: Option<Prov> }
re! {
    C_CITE r"\\[A-Za-z]*cite[A-Za-z]*\*?(?:\[[^\]]*\])*\{(?:[^}]*,)?\s*([^},\s]*)$";
    C_REF r"\\(ref|eqref|autoref|cref|Cref|pageref|nameref|vref|Vref|labelcref|namecref|subref)\*?\{(?:[^}]*,)?\s*([^},\s]*)$";
    C_ACRO r"\\(ac|acs|acl|acf|acp|acsp|aclp|acfp|Ac|Acs|Acl|Acf|Acp|acsu|aclu|iac|gls|Gls|GLS|glspl|Glspl|glsentryshort|glsentrylong|acrshort|acrlong|acrfull|acrshortpl|acrlongpl|acrfullpl|glsxtrshort|glsxtrlong|glsxtrfull)\*?(?:\[[^\]]*\])?\{([^}]*)$";
    C_ENV r"\\(begin|end)\{([A-Za-z*]*)$"; C_TEX r"\\(?:input|include|subfile)\{([^}]*)$"; C_IMG r"\\includegraphics(?:\[[^\]]*\])?\{([^}]*)$";
    C_PKG r"\\(?:usepackage|RequirePackage)(?:\[[^\]]*\])?\{(?:[^}]*,)?([^},]*)$";
    C_ARG r"\\([A-Za-z@]+)\*?((?:\s*(?:\[[^\[\]]*\]|\{(?:[^{}]|\{[^{}]*\})*\}))*)\s*([\[{])((?:[^\[\]{}]|\{[^{}]*\})*)$";
    C_GROUP r"\[[^\[\]]*\]|\{(?:[^{}]|\{[^{}]*\})*\}"; C_CMD r"\\([A-Za-z@]*\*?)$";
    TEXTONLY r"^(part|chapter|section|subsection|subsubsection|paragraph|subparagraph|item|caption|includegraphics|footnote|usepackage|documentclass|newcommand|renewcommand|title|author|date|maketitle|tableofcontents|listoffigures|listoftables|newpage|clearpage|cite|parencite|textcite|autocite|footcite|input|include|centering|url|href|textbf|textit|emph|underline|textsc|enquote|bibliography|printbibliography|addbibresource|appendix)\*?$";
    ME r"^(aligned|gathered|cases|dcases|pmatrix|bmatrix|vmatrix|Vmatrix|matrix|smallmatrix|array|split|subarray)\*?$";
    W_FIG r"(abb|abbildung|bild|figure|fig)\.?\s*~?$"; W_TAB r"(tab|tabelle|table)\.?\s*~?$"; W_LST r"(listing|code|quelltext|lst)\.?\s*~?$"; W_EQ r"(gl|gleichung|eq|equation|formel)\.?\s*~?$"; W_SEC r"(kap|kapitel|abschnitt|section|chapter|sec)\.?\s*~?$";
    K_EQR r"^(eq|eqn|equation|gl)[:.-]"; K_FIG r"^(fig|abb)[:.-]"; K_TAB r"^(tab|tbl)[:.-]"; K_LST r"^(lst|code|listing)[:.-]"; K_EQ r"^(eq|eqn|gl)[:.-]"; K_SEC r"^(sec|chap|ch|kap)[:.-]"; K_ANY r"(?i)^([a-z]+)[:.-]";
    CAPTION r"\\caption(?:\[[^\]]*\])?\{([^}]*)\}"; GRAPHIC r"\\includegraphics(?:\[[^\]]*\])?\{([^}]*)\}"; HEADING r"\\(part|chapter|section|subsection|subsubsection)\*?(?:\[[^\]]*\])?\{([^}]*)\}"; LOWCMD r"\\[a-z]+\*?";
}
/// Builds the patterns ahead of the first keystroke.
pub(crate) fn warm() { for r in [&*C_CITE, &C_REF, &C_ACRO, &C_ENV, &C_TEX, &C_IMG, &C_PKG, &C_ARG, &C_GROUP, &C_CMD, &TEXTONLY, &ME, &W_FIG, &W_TAB, &W_LST, &W_EQ, &W_SEC, &K_EQR, &K_FIG, &K_TAB, &K_LST, &K_EQ, &K_SEC, &K_ANY, &CAPTION, &GRAPHIC, &HEADING, &LOWCMD] { let _ = r.is_match("\\x{"); } LazyLock::force(&MATH); LazyLock::force(&CMDS_LOW); }
static MATH: LazyLock<FxHashSet<&'static str>> = LazyLock::new(|| MATHONLY.iter().copied().collect());
static CMDS_LOW: LazyLock<Vec<String>> = LazyLock::new(|| CMDS.iter().map(|c| c.0.to_lowercase()).collect());

fn argv(k: &str) -> &'static [(&'static str, &'static str)] { ARGV.iter().find(|a| a.0 == k).map_or(&[], |a| a.1) }
/// The argument the caret is in: `\cmd[…]{…}{<here>`
fn arg_ctx(pre: &str) -> Option<Ctx<'_>> {
    let m = C_ARG.captures(pre)?; let (cmd, cur) = (m.get(1)?.as_str(), m.get(4)?.as_str());
    let groups: Vec<&str> = C_GROUP.find_iter(m.get(2)?.as_str()).map(|g| g.as_str()).collect(); let mut groups = &groups[..];
    let mut spec = ARGS.iter().find(|a| a.0 == cmd);
    if cmd == "begin" && let Some(g) = groups.first() && g.starts_with('{') { spec = ENVARGS.iter().find(|a| a.0 == &g[1..g.len() - 1]); groups = &groups[1..]; }
    let spec = spec?; let prov = if &m[3] == "[" { spec.1 } else { spec.2.get(groups.iter().filter(|g| g.starts_with('{')).count()).copied().flatten() }?;
    let seg = cur.rsplit(',').next().unwrap_or("").trim_start(); let c = |prov, p| Some(Ctx { kind: Kind::Arg, p, cmd, before: cur, prov: Some(prov) });
    if let Some(k) = prov.strip_prefix("keys:") {   // key=value list: only the current item counts
        let set = KEYS.iter().find(|x| x.0 == k)?.1;
        let Some((key, v)) = seg.split_once('=') else { return c(Prov::Keys(set), seg) };
        // trailing blanks count as "nothing typed yet", so the typed part always ends at the caret
        let v = v.trim_start(); if v.ends_with(char::is_whitespace) { return None; }
        return match set.iter().find(|x| x.0 == key.trim())?.1 { Val::Kind(k) => c(Prov::Kind(k), v), Val::List(l) => c(Prov::List(l), v), _ => None };
    }
    let p = match prov { "labelgen" => cur, "unit" => { let a = cur.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len(); &cur[if cur[..a].ends_with('\\') { a - 1 } else { a }..] } _ => seg };
    c(Prov::Kind(prov), p)
}
fn context<'a>(pre: &'a str, next: Option<char>, words: bool, force: bool) -> Option<Ctx<'a>> {
    let c = |kind, p| Some(Ctx { kind, p, cmd: "", before: "", prov: None });
    if pre.contains('\\') {
        let g = |re: &Regex, i: usize| re.captures(pre).and_then(|m| m.get(i)).map(|m| m.as_str());
        if pre.contains('{') || pre.contains('[') {
            if let Some(p) = g(&C_CITE, 1) { return c(Kind::Cite, p); }
            if let Some(m) = C_REF.captures(pre) { return Some(Ctx { kind: Kind::Ref, p: m.get(2)?.as_str(), cmd: m.get(1)?.as_str(), before: &pre[..m.get(0)?.start()], prov: None }); }
            if let Some(p) = g(&C_ACRO, 2) { return c(Kind::Acro, p); }
            if let Some(m) = C_ENV.captures(pre) { return c(if &m[1] == "begin" { Kind::Env } else { Kind::End }, m.get(2)?.as_str()); }
            if let Some(p) = g(&C_TEX, 1) { return c(Kind::Tex, p); }
            if let Some(p) = g(&C_IMG, 1) { return c(Kind::Img, p); }
            if let Some(p) = g(&C_PKG, 1) { return c(Kind::Pkg, p); }
            if let Some(x) = arg_ctx(pre) { return Some(x); }
        }
        if let Some(m) = C_CMD.captures(pre) {   // right after "\" already; not after "\\"
            let b = &pre[..m.get(0)?.start()]; return if (b.len() - b.trim_end_matches('\\').len()) % 2 == 0 { c(Kind::Cmd, m.get(1)?.as_str()) } else { None };
        }
    }
    if !words || next.is_some_and(wch) { return None; }
    let a = pre.char_indices().rev().take_while(|c| wch(c.1)).last()?.0; let p = &pre[a..];
    if p.chars().take(2).count() < if force { 1 } else { 2 } || pre[..a].ends_with('\\') || skip_ctx(pre) { return None; }
    c(Kind::Word, p)
}
/// Environments open at the caret, innermost first.
fn open_envs<'a>(doc: Doc<'a>) -> Vec<&'a str> {
    let mut st: Vec<&str> = vec![];
    for (i, l) in doc.lines[..=doc.caret.line].iter().enumerate() {
        let l: &str = if i == doc.caret.line { &l[..doc.caret.col] } else { l };
        for (a, _) in l.match_indices('\\') {
            let r = &l[a + 1..]; let (b, r) = if let Some(r) = r.strip_prefix("begin{") { (true, r) } else if let Some(r) = r.strip_prefix("end{") { (false, r) } else { continue };
            let Some(e) = r.find('}').filter(|e| *e > 0) else { continue }; let n = &r[..e];
            if b { st.push(n); } else if let Some(k) = st.iter().rposition(|x| *x == n) { st.remove(k); }
        }
    }
    st.reverse(); st
}
/// Is the caret inside math? (open `$ $$ \( \[` in the current paragraph, or an open math environment)
fn in_math(doc: Doc) -> bool {
    if open_envs(doc).iter().any(|e| ["equation", "align", "gather", "multline", "flalign", "alignat", "eqnarray", "math", "displaymath", "dmath", "subequations"].contains(&e.strip_suffix('*').unwrap_or(e))) { return true; }
    let a = doc.lines[..doc.caret.line].iter().rposition(|l| l.is_empty()).map_or(0, |i| i + 1); let mut m = false;
    for k in a..=doc.caret.line {
        let l: &str = &doc.lines[k]; let l = if k == doc.caret.line { &l[..doc.caret.col] } else { l }; let b = &l.as_bytes()[..tex::comment_at(l).unwrap_or(l.len())]; let mut i = 0;
        while i < b.len() { match (b[i], b.get(i + 1)) { (b'\\', n) => { match n { Some(b'(' | b'[') => m = true, Some(b')' | b']') => m = false, _ => {} } i += 2; } (b'$', n) => { m = !m; i += if n == Some(&b'$') { 2 } else { 1 }; } _ => i += 1 } }
    }
    m
}

// ---------------------------------------------------------------- the entries
pub(crate) struct Source<'a> { pub dict: Option<&'a Dict>, pub ix: &'a ProjectIndex, pub nums: &'a FxHashMap<String, u32>, /// settings "LaTeX autocomplete" / "Word suggestions"
    pub ac: bool, pub words: bool }

fn item(label: impl Into<String>, desc: impl Into<String>) -> Item { let label = label.into(); Item { ins: label.clone(), label, desc: desc.into(), ..Default::default() } }
fn has(s: &str, lp: &str) -> bool { lp.is_empty() || s.to_lowercase().contains(lp) }
fn starts(s: &str, lp: &str) -> bool { lp.is_empty() || s.to_lowercase().starts_with(lp) }
/// Entries containing the typed text, prefix matches first.
fn pref<'a>(v: &'a [(String, String)], lp: &str) -> Vec<&'a (String, String)> { let mut r: Vec<_> = v.iter().filter(|x| has(&x.0, lp)).collect(); r.sort_by_cached_key(|x| !starts(&x.0, lp)); r }

impl Source<'_> {
    pub fn complete(&self, doc: Doc, force: bool, prev: Option<&Completion>) -> Option<Completion> {
        let l: &str = doc.lines.get(doc.caret.line)?; let (pre, post) = l.split_at_checked(doc.caret.col)?;
        let c = context(pre, post.chars().next(), self.words, force)?; if c.kind != Kind::Word && !self.ac { return None; }
        let items = self.items(&c, doc); if items.is_empty() { return None; }
        // a refresh with the same typed text (new citation numbers …) keeps the picked entry
        let (mut sel, mut kept) = (0, false);
        if let Some(p) = prev && p.kind == c.kind && p.typed == c.p && let Some(it) = p.items.get(p.sel) && let Some(j) = items.iter().position(|x| x.label == it.label) { sel = j; kept = j == p.sel; }
        Some(Completion { kind: c.kind, typed: c.p.into(), items, sel, kept })
    }
    fn items(&self, c: &Ctx, doc: Doc) -> Vec<Item> {
        let (p, lp) = (c.p, c.p.to_lowercase()); let lp = lp.as_str(); let ix = self.ix;
        match c.kind {
            Kind::Cmd => self.commands(p, lp, in_math(doc)),
            Kind::Acro => pref(&ix.acronyms, lp).into_iter().take(12).map(|c| item(&c.0, &c.1)).collect(),
            Kind::Arg => self.args(c, doc),
            Kind::Env => {
                let math = in_math(doc); let mut v: Vec<&str> = ENVS.iter().copied().filter(|e| e.starts_with(lp) || e.starts_with(p)).collect();
                v.sort_by_key(|e| (*e != p, math && !ME.is_match(e)));
                v.into_iter().take(10).map(|e| Item { exact: e == p, ..item(e, if ME.is_match(e) { "math environment" } else { "environment" }) }).collect()
            }
            Kind::End => open_envs(doc).into_iter().filter(|e| e.starts_with(p)).take(6).map(|e| item(e, "close")).collect(),
            Kind::Cite => {
                let mut v = pref(&ix.cites, lp); v.sort_by_cached_key(|c| (lp.is_empty() || !starts(&c.0, lp), self.nums.get(&c.0).copied().unwrap_or(u32::MAX)));
                v.into_iter().take(40).map(|c| Item { num: (!self.nums.is_empty()).then(|| self.nums.get(&c.0).map_or(String::new(), |n| format!("[{n}]"))), ..item(&c.0, &c.1) }).collect()
            }
            Kind::Ref => {
                // labels that fit the words before: \eqref → eq:, "Abbildung/Figure \ref" → fig:, "Tabelle" → tab:, "Kapitel/Abschnitt" → sec:/chap:
                let w = tex::last_chars(c.before, 40).to_lowercase();
                let want = if c.cmd == "eqref" { Some(&*K_EQR) } else { [(&*W_FIG, &*K_FIG), (&W_TAB, &K_TAB), (&W_LST, &K_LST), (&W_EQ, &K_EQ), (&W_SEC, &K_SEC)].into_iter().find(|x| x.0.is_match(&w)).map(|x| x.1) };
                let mut v = pref(&ix.labels, lp); if let Some(r) = want { v.sort_by_cached_key(|x| !r.is_match(&x.0)); }
                v.into_iter().take(12).map(|c| {
                    let k = K_ANY.captures(&c.0).map_or("", |m| m.get(1).unwrap().as_str());
                    let n = match k { "fig" | "abb" => "figure", "tab" => "table", "eq" => "equation", "sec" => "section", "chap" => "chapter", "lst" | "code" | "listing" => "listing", "app" => "appendix", "" => "label", k => k };
                    item(&c.0, format!("{n} · {}", c.1))
                }).collect()
            }
            Kind::Tex => { let m = ix.project.main.strip_suffix(".tex").unwrap_or(&ix.project.main); ix.tex_files.iter().filter(|f| has(f, lp) && *f != m).take(10).map(|f| item(f, "file")).collect() }
            Kind::Img => {
                // every picture of the project (subfolders too), shown and inserted with the path LaTeX needs
                let mut v: Vec<(u8, String, &String)> = ix.images.iter().map(|r| (ix.gfx_ref(r), r)).filter(|x| has(&x.0, lp) || has(x.1, lp)).map(|(f, r)| { let l = f.to_lowercase(); let n = rc_core::util::base_name(&l); (if n.starts_with(lp) { 0 } else if n.contains(lp) { 1 } else { 2 }, f, r) }).collect();
                v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| natural(&a.1, &b.1)));
                v.into_iter().take(60).map(|(_, f, r)| { let e = rc_core::util::ext_of(r).to_uppercase(); let d = if &f != r { format!("{e} · {r}") } else { e }; item(f, d) }).collect()
            }
            Kind::Pkg => { let mut v: Vec<&str> = PKGS.iter().copied().filter(|x| x.starts_with(lp)).collect(); v.sort_by_key(|x| *x != lp); v.into_iter().take(10).map(|x| Item { exact: x == lp, ..item(x, "package") }).collect() }
            Kind::Word => self.word_items(p, lp),
        }
    }
    /// Inside a formula math commands come first and text structure is hidden; your own commands are always on top.
    fn commands(&self, p: &str, lp: &str, math: bool) -> Vec<Item> {
        struct C<'a> { n: &'a str, ins: Cow<'a, str>, d: Cow<'a, str>, u: u32, pre: bool, own: bool, fit: bool, wrap: bool, exact: bool }
        let mut seen: FxHashSet<&str> = Default::default(); let mut out: Vec<C> = vec![]; let mid = lp.chars().take(2).count() == 2;
        let mut add = |n, s: Cow<'_, str>, d: &str, own: Option<bool>| {
            let ln = { let n: &str = n; n.to_lowercase() }; let (pre, exact) = (ln.starts_with(lp), n == p); if !(pre || mid && ln.contains(lp)) || seen.contains(n) { return; }
            let is_math = own.unwrap_or_else(|| MATH.contains(n)); let wrap = !math && is_math && own.is_none();
            if exact && s.is_empty() && own.is_none() && !wrap && !CMDS.iter().zip(CMDS_LOW.iter()).any(|(c, l)| c.0 != n && l.starts_with(&ln)) { return; }   // nothing left to complete and nothing longer to offer
            if math && own.is_none() && TEXTONLY.is_match(n) { return; }
            seen.insert(n);
            let d = if own.is_some() { if d.is_empty() { "your command".into() } else { format!("yours: {d}") } } else if wrap { if d.is_empty() { "→ $…$".into() } else { format!("{d}  → $…$") } } else { d.into() };
            out.push(C { n, ins: format!("{n}{s}").into(), d: d.into(), u: self.ix.used_n.get(n).copied().unwrap_or(0), pre, own: own.is_some(), fit: math == is_math, wrap, exact });
        };
        for c in &self.ix.cmds { add(&c.name, if c.args > 0 { format!("{{#}}{}", "{}".repeat(c.args - 1)).into() } else { "".into() }, &c.desc, Some(c.math)); }
        for c in CMDS.iter().chain(MATHX) { add(c.0, c.1.into(), c.2, None); }
        for c in &self.ix.used { add(&c.0, "".into(), "in project", None); }
        let first = |a: bool, b: bool| b.cmp(&a);
        if p.is_empty() { out.sort_by(|a, b| first(a.own, b.own).then(first(a.fit, b.fit)).then(b.u.cmp(&a.u))); }
        // exactly typed first (Tab keeps what you typed), then your own commands — the ones you use most on top
        else { out.sort_by(|a, b| first(a.exact, b.exact).then(first(a.own, b.own)).then_with(|| if a.own && b.own { first(a.pre, b.pre).then(b.u.cmp(&a.u)) } else { Ordering::Equal }).then(first(a.fit, b.fit)).then(first(a.pre, b.pre)).then(first(a.u > 2, b.u > 2)).then_with(|| a.n.chars().count().cmp(&b.n.chars().count()))); }
        out.into_iter().take(12).map(|c| Item { label: format!("\\{}", c.n), ins: c.ins.into(), desc: c.d.into(), exact: c.exact, wrap: c.wrap, ..Default::default() }).collect()
    }
    fn args(&self, c: &Ctx, doc: Doc) -> Vec<Item> {
        let (ix, lp) = (self.ix, c.p.strip_prefix('\\').unwrap_or(c.p).to_lowercase()); let lp = lp.as_str(); let mid = lp.chars().take(2).count() == 2;
        let hit = |x: &str| { let k = x.strip_prefix('\\').unwrap_or(x).to_lowercase(); k.starts_with(lp) || mid && k.contains(lp) }; let fit = |x: &str| x != c.p && hit(x);
        let kind = match c.prov { None => return vec![],
            Some(Prov::List(l)) => return l.iter().filter(|x| fit(x)).map(|x| item(*x, "value")).collect(),
            Some(Prov::Keys(set)) => {
                let have: Vec<&str> = c.before.split(',').map(|s| s.split('=').next().unwrap_or("").trim()).collect();
                return set.iter().filter(|(k, _)| (!have.contains(k) || *k == c.p) && { let l = k.to_lowercase(); l.starts_with(lp) || mid && l.contains(lp) }).take(12)
                    .map(|(k, v)| if *v == Val::Flag { item(*k, "option") } else { Item { more: true, ..item(format!("{k}="), "option = …") } }).collect();
            }
            Some(Prov::Kind(k)) => k };
        if kind == "labelgen" { return self.label_names(c.p, doc); }
        if let Some(t) = kind.strip_prefix("file:") {
            let all: Vec<String> = match t { "bib" => ix.bib_files.iter().map(|f| f.strip_suffix(".bib").unwrap_or(f).into()).collect(), "bibx" => ix.bib_files.clone(), _ => ix.tex_files.iter().map(|f| format!("{f}.tex")).chain(ix.images.iter().map(|r| ix.gfx_ref(r))).chain(ix.bib_files.iter().cloned()).collect() };
            return all.into_iter().filter(|f| has(f, lp)).take(12).map(|f| item(f, "file")).collect();
        }
        let extra: &[String] = match kind { "color" => &ix.colors, "counter" => &ix.counters, _ => &[] };
        let desc = match kind { "color" => "colour", "cls" => "document class", "pagestyle" => "page style", "bibstyle" => "bibliography style", "lang" | "lstlang" => "language", "tikzlib" => "TikZ library", "counter" => "counter", "length" | "lengthname" => "length", "unit" => "unit", _ => "" };
        extra.iter().map(|x| (x.as_str(), "yours")).chain(argv(kind).iter().map(|x| (x.0, if !x.1.is_empty() { x.1 } else if extra.iter().any(|e| e == x.0) { "yours" } else { desc }))).filter(|x| fit(x.0)).take(12).map(|x| item(x.0, x.1)).collect()
    }
    /// `\label{` → a ready name that fits the place: fig:/tab:/eq:/sec: + words from the caption or heading
    fn label_names(&self, cur: &str, doc: Doc) -> Vec<Item> {
        let envs = open_envs(doc); let base = |e: &str| e.strip_suffix('*').unwrap_or(e).to_string();
        let env = envs.into_iter().find(|e| ["figure", "table", "equation", "align", "gather", "multline", "lstlisting", "subfigure", "wrapfigure"].contains(&base(e).as_str())).unwrap_or("");
        let pfx = if env.contains("figure") { "fig" } else if env.contains("table") { "tab" } else if env.contains("lstlisting") { "lst" } else if env.is_empty() { "" } else { "eq" };
        let slug = |t: &str| { let t = t.to_lowercase(); LOWCMD.replace_all(&t, " ").replace('ä', "ae").replace('ö', "oe").replace('ü', "ue").replace('ß', "ss").split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| w.len() > 2 && !["der", "die", "das", "den", "dem", "des", "und", "oder", "von", "vom", "mit", "fuer", "bei", "zur", "zum", "ein", "eine", "einer", "the", "and", "for", "with", "from", "aus", "auf", "nach"].contains(w)).take(3).collect::<Vec<_>>().join("-") };
        let v = doc.lines.join("\n"); let s = doc.lines[..doc.caret.line].iter().map(|l| l.len() + 1).sum::<usize>() + doc.caret.col;
        let name = if !pfx.is_empty() {
            let a = v[..s].rfind(&format!("\\begin{{{env}}}")).unwrap_or(0); let e = tex::find_from(&v, &format!("\\end{{{env}}}"), s).unwrap_or_else(|| v[s..].char_indices().nth(400).map_or(v.len(), |c| s + c.0)); let body = &v[a..e];
            let cap = CAPTION.captures(body).map_or(String::new(), |m| slug(&m[1]));
            let w = if cap.is_empty() { GRAPHIC.captures(body).map_or(String::new(), |m| { let n = m[1].rsplit('/').next().unwrap_or(""); slug(n.rfind('.').filter(|i| i + 1 < n.len()).map_or(n, |i| &n[..i])) }) } else { cap };
            format!("{pfx}:{w}")
        } else { let Some(m) = HEADING.captures_iter(tex::last_chars(&v[..s], 600)).last() else { return vec![] }; format!("{}:{}", if &m[1] == "chapter" { "chap" } else { "sec" }, slug(&m[2])) };
        let taken = |k: &str| self.ix.labels.iter().any(|l| l.0 == k); let (mut k, mut n) = (name.clone(), 2); while taken(&k) { k = format!("{name}-{n}"); n += 1; }
        if k.starts_with(cur) && k != cur { vec![item(k, "suggested label")] } else { vec![] }
    }
    fn word_items(&self, p: &str, lp: &str) -> Vec<Item> {
        let cap = starts_up(p); let len = |s: &str| s.chars().count(); let n = len(lp); let mut seen: FxHashSet<&str> = [lp].into_iter().collect(); let mut out = vec![];
        for o in self.ix.words.iter().filter(|o| o.lower.starts_with(lp) && o.lower != lp).take(4) { seen.insert(&o.lower); out.push(item(if cap { cap_first(&o.w) } else { o.w.clone() }, "in project")); }
        let Some(d) = self.dict else { return out };
        let cased = |w: &str| { let c = d.cased(w).unwrap_or(w); if cap { cap_first(c) } else { c.into() } };
        for w in d.starting(lp) { if out.len() >= 8 { break; } if len(w) > n && seen.insert(w) { out.push(item(cased(w), "")); } }
        if out.len() < 8 {   // rarer words, shorter first
            let a = d.stems.partition_point(|s| *s < lp); let mut more: Vec<&str> = d.stems[a..].iter().copied().take_while(|s| s.starts_with(lp)).filter(|s| !seen.contains(s) && len(s) > n).take(60).collect();
            more.sort_by_key(|s| len(s)); for w in more.into_iter().take(8 - out.len()) { out.push(item(cased(w), "")); }
        }
        out
    }
}
/// File names in natural order, like `localeCompare(…, {numeric:true})`: punctuation before digits before letters, capitals only
/// decide between otherwise equal names.
pub(crate) fn natural(a: &str, b: &str) -> Ordering {
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    enum K { Punct(usize), Num(usize, String), Letter(char) }
    let key = |s: &str| {
        let mut v = vec![]; let mut it = s.chars().peekable();
        while let Some(c) = it.next() {
            if c.is_ascii_digit() { let mut n = c.to_string(); while let Some(d) = it.next_if(|c| c.is_ascii_digit()) { n.push(d); } let n = n.trim_start_matches('0').to_string(); v.push(K::Num(n.len(), n)); }
                else if c.is_alphanumeric() { let l = c.to_lowercase().next().unwrap_or(c); if l == 'ß' { v.push(K::Letter('s')); } let l = match l { 'ä' | 'á' | 'à' | 'â' => 'a', 'ö' | 'ó' | 'ò' | 'ô' => 'o', 'ü' | 'ú' | 'ù' | 'û' => 'u', 'é' | 'è' | 'ê' => 'e', 'ß' => 's', c => c }; v.push(K::Letter(l)); }
                else { v.push(K::Punct(" _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$".find(c).unwrap_or(99))); }
        }
        v
    };
    key(a).cmp(&key(b)).then_with(|| b.chars().map(|c| c.is_lowercase()).cmp(a.chars().map(|c| c.is_lowercase()))).then_with(|| a.cmp(b))
}
