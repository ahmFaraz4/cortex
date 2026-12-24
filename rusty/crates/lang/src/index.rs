//! Project index: labels, citations, commands, words … of all files, built on a worker thread.
use crate::{dict::DictLang, spell::wch, tex};
use regex::Regex;
use rustc_hash::FxHashMap;
use std::{collections::HashMap, path::PathBuf, sync::Arc};

/// Where the project lives. All relative paths use `/`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project { pub dir: PathBuf, /// main file, relative ("chapters/main.tex")
    pub main: String, /// folder with the .aux/.bbl of the last build
    pub build: PathBuf, /// `lang` of the project config ("de"/"en"), if set
    pub lang: Option<String> }
impl Project {
    /// Folder of the main file, relative ("" = project folder).
    pub fn main_dir(&self) -> &str { rc_core::util::dir_of(&self.main) }
    /// Name of the output files without extension.
    pub fn job(&self) -> &str { let b = rc_core::util::base_name(&self.main); b.strip_suffix(".tex").unwrap_or(b) }
    /// Path relative to the main file's folder.
    pub fn rel_to_main(&self, rel: &str) -> String {
        let d = self.main_dir(); if d.is_empty() { return rel.into(); }
        match rel.strip_prefix(d).and_then(|r| r.strip_prefix('/')) { Some(r) => r.into(), None => "../".repeat(d.split('/').count()) + rel }
    }
}

/// Input of a scan. `files`: every file of the tree in tree order (relative paths; the top-level `build/` left out); the
/// index picks .tex/.bib/.sty/.cls and pictures itself. `open`: current text of open buffers, used instead of the disk.
#[derive(Clone, Debug, Default)]
pub struct ScanInput { pub project: Project, pub files: Vec<String>, pub open: HashMap<String, rc_text::Snapshot> }

/// A command defined in the project. `desc`: the first 40 characters of its definition.
#[derive(Clone, Debug, PartialEq)]
pub struct NewCmd { pub name: String, pub args: usize, pub desc: String, pub math: bool, pub file: String }
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Word { pub w: String, pub n: u32, pub lower: String }

#[derive(Clone, Debug, Default)]
pub struct ProjectIndex {
    pub project: Project,
    /// (file, text) of all text files, in tree order
    pub texts: Vec<(String, Arc<str>)>,
    /// (key, file)
    pub labels: Vec<(String, String)>,
    /// (key, "Author year · title")
    pub cites: Vec<(String, String)>,
    /// (key, "short – long")
    pub acronyms: Vec<(String, String)>,
    pub cmds: Vec<NewCmd>, pub colors: Vec<String>, pub counters: Vec<String>, pub bib_files: Vec<String>,
    /// .tex files without extension
    pub tex_files: Vec<String>, pub images: Vec<String>, /// entries of `\graphicspath`, longest first
    pub graphics_paths: Vec<String>,
    /// language from babel or the project config
    pub doc_lang: Option<DictLang>,
    /// `\name` → body, for drawing formulas
    pub macros: HashMap<String, String>, pub(crate) macros_hash: u64,
    /// commands used in the project, most used first
    pub(crate) used: Vec<(String, u32)>, pub(crate) used_n: FxHashMap<String, u32>,
    /// words of the prose, most used first
    pub(crate) words: Vec<Word>, word_at: FxHashMap<String, u32>,
}

macro_rules! re { ($($n:ident $p:expr;)*) => { $(static $n: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new($p).unwrap());)* } }
pub(crate) use re;
re! {
    GPATH r"(?m)^[^%\n]*\\graphicspath\s*\{((?:\s*\{[^}]*\})+)\s*\}";
    BRACES r"\{([^}]*)\}";
    BIB r"@([0-9A-Za-z_]+)\s*\{\s*([^,\s]+)\s*,"; BIB_END r"\n\s*@";
    AUTHOR r#"(?i)(?-u:\b)author\s*=\s*[{"]?([^\n]*)"#; YEAR r#"(?i)(?-u:\b)year\s*=\s*[{"]?([^\n]*)"#; TITLE r#"(?i)(?-u:\b)title\s*=\s*[{"]?([^\n]*)"#;
    AND r"(?i)\s+and\s+";
    LABEL r"\\label\{([^}]+)\}";
    MATHY r"\\math|\\frac|\\operatorname|[_^]|\\left|\\ensuremath";
    NEWCMD r"\\(?:(?:re)?new|provide)command\*?\s*\{?\s*\\([A-Za-z@]+)\s*\}?\s*(?:\[(\d)\])?(?:\[[^\]]*\])?\s*\{([^\n]*)";
    NEWDOC r"\\(?:New|Renew|Provide|Declare)(?:Expandable)?DocumentCommand\s*\{?\s*\\([A-Za-z@]+)\s*\}?\s*\{((?:[^{}]|\{[^{}]*\})*)\}\s*\{([^\n]*)";
    DOCOPT r"[ODEe][^\sA-Za-z{]*(?:\{[^{}]*\})+"; DOCARG r"[mrRvb](?-u:\b)|m";
    ROBUST r"\\DeclareRobustCommand\*?\s*\{?\s*\\([A-Za-z@]+)\s*\}?\s*(?:\[(\d)\])?\s*\{([^\n]*)";
    DEF r"\\(?:g|e|x)?def\s*\\([A-Za-z@]+)((?:#\d)*)\s*\{([^\n]*)";
    MATHOP r"\\DeclareMathOperator\*?\s*\{?\s*\\([A-Za-z@]+)\s*\}?\s*\{([^}]*)\}";
    DELIM r"\\DeclarePairedDelimiter\s*\{?\s*\\([A-Za-z@]+)\s*\}?";
    LET r"\\let\s*\\([A-Za-z@]+)\s*=?\s*(\\[A-Za-z@]+)";
    COLOR r"\\(?:definecolor|colorlet)\{([^}]+)\}"; COUNTER r"\\newcounter\{([^}]+)\}";
    ACRONYM r"\\newacronym(?:\[[^\]]*\])?\{([^}]+)\}\{([^}]*)\}\{([^}]*)\}"; ACRO r"\\acro\{([^}]+)\}(?:\[([^\]]*)\])?\{([^}]*)\}";
    DECLACR r"\\DeclareAcronym\{([^}]+)\}\{((?s:.*?))\n?\s*\}"; GLOSS r"\\newglossaryentry\{([^}]+)\}\{((?s:.*?))\n?\s*\}";
    ANYCMD r"\\[A-Za-z@]+\*?(\[[^\]]*\])?(\{[^}]*\})?";
    BABEL r"\\usepackage\[([^\]]*)\]\{babel\}";
    M_NEW r"\\(?:(?:re)?new|provide)command\*?\s*\{?\s*(\\[A-Za-z@]+)\s*\}?\s*(?:\[\d\])?(?:\[[^\]]*\])?\s*\{";
    M_OP r"\\DeclareMathOperator(\*?)\s*\{?\s*(\\[A-Za-z@]+)\s*\}?\s*\{"; M_DEF r"\\def\s*(\\[A-Za-z@]+)(?:#\d)*\s*\{";
    BIBLATEX r"\\usepackage\[([^\]]*)\]\{biblatex\}"; STYLE r"(?:^|,)\s*(?:bib)?style\s*=\s*([^,\s]+)";
    NONUM r"(?i)authoryear|authortitle|alphabetic|verbose|apa|chicago|mla|reading|draft|debug|nature-?a";
    DATALIST r"\\datalist\[entry\]\{[^}]*\}((?s:.*?))\\enddatalist"; ENTRY r"\\entry\{([^}]+)\}";
    BIBCITE r"\\bibcite\{([^}]+)\}\{\{?(\d+)\}?"; BIBITEM r"\\bibitem(?:\[[^\]]*\])?\{([^}]+)\}";
}
const NAMING: &[&str] = &["label", "ref", "eqref", "cite", "input", "include", "includegraphics", "usepackage", "documentclass", "begin", "end", "url", "href"];

/// First 40 characters of a definition, without the closing braces that belong to the command around it.
fn short_def(b: &str) -> String {
    let mut b = b.trim(); let n = |s: &str, c| s.matches(c).count();
    while b.ends_with('}') && n(b, '}') > n(b, '{') { b = &b[..b.len() - 1]; }
    b.chars().take(40).collect()
}
fn field(re: &Regex, body: &str) -> String {
    let Some(m) = re.captures(body) else { return String::new() };
    let s = m[1].replace(['{', '}', '"'], ""); let t = s.trim_end(); t.strip_suffix(',').unwrap_or(t).trim().into()
}
/// `k = value` inside an acronym definition
fn acr_field(body: &str, k: &str) -> String {
    for (i, _) in body.match_indices(k) {
        let j = tex::skip_ws(body, i + k.len()); if body.as_bytes().get(j) != Some(&b'=') { continue; }
        let mut j = tex::skip_ws(body, j + 1); if body.as_bytes().get(j) == Some(&b'{') { j += 1; }
        return body[j..].split([',', '}']).next().unwrap_or("").into();
    }
    String::new()
}
fn ext(f: &str, list: &[&str]) -> bool { list.contains(&rc_core::util::ext_of(f).as_str()) }

impl ProjectIndex {
    /// Reads the files (open ones from memory) and builds the index. Worker thread only.
    pub fn scan(input: &ScanInput) -> Self {
        let texts = input.files.iter().filter(|f| ext(f, &["tex", "bib", "sty", "cls"]) && !f.starts_with("build/"))
            .filter_map(|f| Some((f.clone(), Arc::from(match input.open.get(f) { Some(s) => s.text(), None => rc_text::normalize(&rc_core::fsio::read_text(&input.project.dir.join(f)).ok()?).0 })))).collect();
        Self::from_texts(input.project.clone(), &input.files, texts)
    }
    pub fn from_texts(project: Project, files: &[String], texts: Vec<(String, Arc<str>)>) -> Self {
        let mut x = ProjectIndex { project, texts, ..Default::default() };
        let main = x.project.main.clone(); let pdf = main.to_lowercase().strip_suffix(".tex").map(|_| format!("{}.pdf", &main[..main.len() - 4]));
        for f in files.iter().filter(|f| !f.starts_with("build/")) {
            if ext(f, &["bib"]) { x.bib_files.push(f.clone()); } else if ext(f, &["tex"]) { x.tex_files.push(f[..f.len() - 4].into()); }
            else if ext(f, &["png", "jpg", "jpeg", "pdf", "eps", "svg"]) && pdf.as_ref() != Some(f) { x.images.push(f.clone()); }
        }
        let texts = x.texts.clone();
        // \graphicspath{{figures/}{img/}}: main file first; paths relative to the main file's folder
        let mut order: Vec<&Arc<str>> = texts.iter().filter(|t| t.0 == main).map(|t| &t.1).collect(); order.extend(texts.iter().filter(|t| t.0 != main && !ext(&t.0, &["bib"])).map(|t| &t.1));
        if let Some(m) = order.iter().find_map(|t| GPATH.captures(t)) {
            for g in BRACES.captures_iter(&m[1]) { let g = g[1].trim().replace('\\', "/"); let g = g.strip_prefix("./").unwrap_or(&g); if !g.is_empty() { x.graphics_paths.push(if g.ends_with('/') { g.into() } else { format!("{g}/") }); } }
            x.graphics_paths.sort_by_key(|g| std::cmp::Reverse(g.chars().count()));
        }
        let mut words: Vec<Word> = vec![];
        for (f, t) in &texts { if ext(f, &["bib"]) { x.bib(t) } else { x.tex(f, t, &mut words) } }
        x.used.sort_by_key(|u| std::cmp::Reverse(u.1)); x.used_n = x.used.iter().cloned().collect();
        words.sort_by_key(|w| std::cmp::Reverse(w.n)); x.word_at = words.iter().enumerate().map(|(i, w)| (w.lower.clone(), i as u32)).collect(); x.words = words;
        let babel = texts.iter().find_map(|t| BABEL.captures(&t.1)).map(|m| { let l = m[1].rsplit(',').next().unwrap_or("").to_string(); if ["german", "austrian", "swiss"].iter().any(|g| l.contains(g)) { DictLang::De } else { DictLang::En } });
        x.doc_lang = Some(x.project.lang.as_deref().filter(|l| !l.is_empty()).map(DictLang::parse).or(babel).unwrap_or(DictLang::En));
        x.collect_macros(); x
    }
    fn bib(&mut self, t: &str) {
        let mut at = 0;
        while let Some(m) = BIB.captures_at(t, at) {
            let a = m.get(0).unwrap().end(); let e = BIB_END.find_at(t, a).map_or(t.len(), |e| e.start()); at = e.max(a);
            if ["comment", "string", "preamble"].contains(&m[1].to_lowercase().as_str()) { continue; }
            let body = &t[a..e]; let au = field(&AUTHOR, body); let au = AND.split(&au).next().unwrap_or("").split(',').next().unwrap_or("").trim();
            let year = field(&YEAR, body); let title = field(&TITLE, body);
            let mut d = [au, &year].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "); if !title.is_empty() { d += " · "; d += &title; }
            self.cites.push((m[2].into(), d));
        }
    }
    fn add_cmd(&mut self, f: &str, name: &str, args: usize, body: &str, math: bool) {
        if !self.cmds.iter().any(|c| c.name == name) { self.cmds.push(NewCmd { name: name.into(), args, math: math || MATHY.is_match(body), desc: short_def(body), file: f.into() }); }
    }
    fn tex(&mut self, f: &str, t: &str, words: &mut Vec<Word>) {
        let code = tex::strip_comments(t); let code = code.as_str();
        for m in LABEL.captures_iter(t) { self.labels.push((m[1].into(), f.into())); }
        // labels given as an option: listings, minted, tcolorbox … (options may span several lines)
        for (_, k, _) in tex::label_opts(code) { if !self.labels.iter().any(|l| l.0 == k) { self.labels.push((k.into(), f.into())); } }
        let num = |m: Option<regex::Match>| m.map_or(0, |m| m.as_str().parse().unwrap_or(0));
        for m in NEWCMD.captures_iter(code) { self.add_cmd(f, &m[1], num(m.get(2)), &m[3], false); }
        for m in NEWDOC.captures_iter(code) { let spec = DOCOPT.replace_all(&m[2], " "); self.add_cmd(f, &m[1], DOCARG.find_iter(&spec).count(), &m[3], false); }
        for m in ROBUST.captures_iter(code) { self.add_cmd(f, &m[1], num(m.get(2)), &m[3], false); }
        for m in DEF.captures_iter(code) { self.add_cmd(f, &m[1], m[2].matches('#').count(), &m[3], false); }
        for m in MATHOP.captures_iter(code) { self.add_cmd(f, &m[1], 0, &m[2], true); }
        for m in DELIM.captures_iter(code) { self.add_cmd(f, &m[1], 1, "", true); }
        for m in LET.captures_iter(code) { self.add_cmd(f, &m[1], 0, &m[2], false); }
        for m in COLOR.captures_iter(code) { if !self.colors.contains(&m[1].into()) { self.colors.push(m[1].into()); } }
        for m in COUNTER.captures_iter(code) { if !self.counters.contains(&m[1].into()) { self.counters.push(m[1].into()); } }
        for m in ACRONYM.captures_iter(code) { self.acronyms.push((m[1].into(), format!("{} – {}", &m[2], &m[3]))); }
        for m in ACRO.captures_iter(code) { let s = m.get(2).map(|s| s.as_str()).filter(|s| !s.is_empty()).unwrap_or(&m[1]); self.acronyms.push((m[1].into(), format!("{s} – {}", &m[3]))); }
        for m in DECLACR.captures_iter(code) { self.acronyms.push((m[1].into(), format!("{} – {}", acr_field(&m[2], "short"), acr_field(&m[2], "long")))); }
        for m in GLOSS.captures_iter(code) { let (n, d) = (acr_field(&m[2], "name"), acr_field(&m[2], "description")); self.acronyms.push((m[1].into(), if d.is_empty() { n } else { format!("{n} – {d}") })); }
        // commands in use (also in comments, as before)
        let b = t.as_bytes(); let mut i = 0;
        while let Some(p) = t[i..].find('\\') {
            let a = i + p + 1; let e = b[a..].iter().position(|c| !c.is_ascii_alphabetic()).map_or(b.len(), |e| a + e); i = e;
            if e > a { let c = &t[a..e]; match self.used_n.get(c) { Some(k) => self.used[*k as usize].1 += 1, None => { self.used_n.insert(c.into(), self.used.len() as u32); self.used.push((c.into(), 1)); } } }
        }
        // prose: commands removed, their argument kept unless it names something
        let prose = ANYCMD.replace_all(code, |m: &regex::Captures| {
            let s = &m[0][1..]; if NAMING.iter().any(|n| s.starts_with(n)) { return " ".to_string(); }
            let s = s.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '@'); let s = s.strip_prefix('*').unwrap_or(s); let s = m.get(1).map_or(s, |o| &s[o.len()..]);
            let s = s.strip_prefix('{').unwrap_or(s); format!(" {} ", s.strip_suffix('}').unwrap_or(s))
        });
        for w in prose.split(|c| !wch(c)) {
            if w.chars().take(4).count() < 4 { continue; }
            let lower = w.to_lowercase();
            match self.word_at.get(&lower) { Some(i) => words[*i as usize].n += 1, None => { self.word_at.insert(lower.clone(), words.len() as u32); words.push(Word { w: w.into(), n: 1, lower }); } }
        }
    }
    /// The project's own macros for formulas.
    fn collect_macros(&mut self) {
        let mut m: HashMap<String, String> = HashMap::new();
        for (f, t) in &self.texts {
            if ext(f, &["bib"]) { continue; }
            let t = tex::strip_comments(t); let body = |c: &regex::Captures| tex::brace_arg(&t, c.get(0).unwrap().end() - 1).0.to_string();
            for c in M_NEW.captures_iter(&t) { m.entry(c[1].into()).or_insert_with(|| body(&c)); }
            for c in M_OP.captures_iter(&t) { m.insert(c[2].into(), format!("\\operatorname{}{{{}}}", &c[1], body(&c))); }
            for c in M_DEF.captures_iter(&t) { m.entry(c[1].into()).or_insert_with(|| body(&c)); }
        }
        let mut k: Vec<_> = m.iter().collect(); k.sort();
        self.macros_hash = { use std::hash::{Hash, Hasher}; let mut h = rustc_hash::FxHasher::default(); k.hash(&mut h); h.finish() };
        self.macros = m;
    }
    pub(crate) fn word(&self, lw: &str) -> Option<&Word> { self.word_at.get(lw).map(|i| &self.words[*i as usize]) }
    pub fn text(&self, f: &str) -> Option<&Arc<str>> { self.texts.iter().find(|t| t.0 == f).map(|t| &t.1) }
    /// The path to write into `\includegraphics{…}`: relative to the main file, shortened by a matching `\graphicspath` entry.
    pub fn gfx_ref(&self, rel: &str) -> String {
        let r = self.project.rel_to_main(rel);
        match self.graphics_paths.iter().find(|g| r.starts_with(*g) && r.len() > g.len()) { Some(g) => r[g.len()..].into(), None => r }
    }
    /// Citation numbers of the last build (numeric styles only): biblatex entry order in the .bbl, else `\bibcite` in the .aux,
    /// else `\bibitem` order. Worker thread only.
    pub(crate) fn cite_numbers(&self) -> FxHashMap<String, u32> {
        let mut m = FxHashMap::default(); let p = &self.project; if p.main.is_empty() { return m; }
        let opts = self.text(&p.main).and_then(|t| BIBLATEX.captures(t)).map_or(String::new(), |c| c[1].into());
        if STYLE.captures(&opts).is_some_and(|s| NONUM.is_match(&s[1])) { return m; }
        let read = |e: &str| rc_core::fsio::read_text(&p.build.join(format!("{}.{e}", p.job()))).unwrap_or_default();
        let bbl = read("bbl"); let count = |re: &Regex, t: &str, m: &mut FxHashMap<String, u32>| for e in re.captures_iter(t) { let n = m.len() as u32 + 1; m.entry(e[1].to_string()).or_insert(n); };
        if let Some(d) = DATALIST.captures(&bbl) { count(&ENTRY, &d[1], &mut m); }
        else { for e in BIBCITE.captures_iter(&read("aux")) { if let Ok(n) = e[2].parse() { m.insert(e[1].into(), n); } } if m.is_empty() { count(&BIBITEM, &bbl, &mut m); } }
        m
    }
}
