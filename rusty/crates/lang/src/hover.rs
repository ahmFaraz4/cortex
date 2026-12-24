//! What is under the mouse, the data of the preview card, and drawing of formulas and pictures (worker thread).
use crate::{index::{re, Project, ProjectIndex}, service::Lang, tex::{self, brace_arg, bracket_arg, opt_val, skip_ws}};
use parking_lot::Mutex;
use rc_core::Waker;
use regex::Regex;
use std::{collections::HashMap, ops::Range, path::{Path, PathBuf}, sync::{atomic::{AtomicU64, Ordering::SeqCst}, mpsc, Arc, LazyLock}, time::SystemTime};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Formula { pub tex: String, pub display: bool }

#[derive(Clone, Debug, PartialEq)]
pub enum HoverTarget {
    /// `tex` is ready for drawing; `range`: bytes of the text
    Math { formula: Formula, range: Range<usize> },
    /// `\ref`-like, `\label` or `label=`
    Label(String),
    Cite(String),
    Image(String),
}
impl HoverTarget {
    /// Same id = same card, do not reopen it.
    pub fn id(&self) -> String {
        match self { HoverTarget::Math { formula, range } => format!("math:{}:{}", range.start, formula.tex.len()), HoverTarget::Label(k) => format!("ref:{k}"), HoverTarget::Cite(k) => format!("cite:{k}"), HoverTarget::Image(k) => format!("img:{k}") }
    }
}

/// How a piece of a caption or title looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style { pub bold: bool, pub italic: bool, /// monospace
    pub code: bool, /// a reference key: monospace 0.92 em in accent
    pub key: bool }
#[derive(Clone, Debug, PartialEq)]
pub enum Inline { Text(String, Style), Math(Formula) }

#[derive(Clone, Debug, PartialEq)]
pub enum Picture { File(PathBuf), /// muted text instead ("Image not found: …", "… — no preview for .eps")
    Note(String) }

/// Rows of the card, top to bottom (CSS classes of the old app in brackets).
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// [hvh] chip `kind` (upper case, accent on --sel), bold monospace `key`, right-aligned muted `right` ("page 3", year)
    Head { kind: String, key: String, right: String },
    /// [hvmath] formula, 1.08 × the card font × KaTeX's 1.21
    Math(Formula),
    /// [hvimg] picture, at most 280 px high, on white, centred
    Image(Picture),
    /// [hvcap]
    Caption(Vec<Inline>),
    /// [hvtitle] weight 600
    Title(Vec<Inline>),
    /// [hvau] opacity .85
    Authors(String),
    /// [hvm] muted
    Muted(String),
    /// [hvf] muted, 11 px, 6 px above
    Foot(String),
    /// [hvtab] rows of cells
    Table(Vec<Vec<Vec<Inline>>>),
    /// [hvcode] lines with numbers from `first`
    Code { first: usize, lines: Vec<String> },
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card { pub blocks: Vec<Block> }

/// Not premultiplied RGBA.
#[derive(Clone, PartialEq)]
pub struct RgbaImage { pub w: usize, pub h: usize, pub rgba: Vec<u8> }
impl std::fmt::Debug for RgbaImage { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "RgbaImage {}x{}", self.w, self.h) } }
/// A drawn formula with transparent background, 1 pixel of padding. `baseline`: pixels from the top to the baseline (for formulas
/// inside text). A formula that cannot be read is drawn as its source text in red, an unknown command as its red name.
#[derive(Clone, Debug, PartialEq)]
pub struct MathImage { pub img: RgbaImage, pub baseline: f32 }

// ---------------------------------------------------------------- what is under the mouse?
re! {
    REFS r"\\([A-Za-z]*(?:ref|cite[a-z]*)|label|includegraphics)\*?\s*(?:\[[^\]]*\]\s*)*\{([^}]*)\}";
    LABELCMD r"\\label\s*\{[^}]*\}"; NOTAG r"\\(nonumber|notag)(?-u:\b)"; COLS r"^\{\d+\}";
    KEYDEF r"\\label\s*\{\s*([^}]*?)\s*\}"; MATHPART r"\$[^$]+\$"; OPTHEAD r"^\s*\[[^\]]*\]";
    T_BOLD r"\\(?:textbf|textsc)\{([^{}]*)\}"; T_ITAL r"\\(?:emph|textit)\{([^{}]*)\}"; T_CODE r"\\texttt\{([^{}]*)\}"; T_REF r"\\[A-Za-z]*ref\*?\{([^{}]*)\}"; T_CITE r"\\[A-Za-z]*cite[a-z]*\*?(?:\[[^\]]*\])*\{([^{}]*)\}";
    T_DOTS r"\\(dots|ldots)(?-u:\b)"; T_SPACE r"\\[,;!: ]"; T_CMD r"\\[A-Za-z@]+\*?";
    NEWLABEL r"\\newlabel\{([^}@]+)\}\{\{([^}]*)\}\{([^}]*)\}"; INPUTAUX r"\\@input\{([^}]+\.aux)\}";
    RANGE r"(\d+)\s*-\s*(\d+)"; FIG r"\\includegraphics\s*(?:\[[^\]]*\])?\s*\{([^}]+)\}"; TABENV r"\\begin\{(tabularx|tabular\*|tabular|longtable|tabulary)\}";
    RULES r"\\(toprule|midrule|bottomrule|hline|cline\{[^}]*\}|cmidrule(\([^)]*\))?\{[^}]*\}|addlinespace(\[[^\]]*\])?)"; ROWEND r"\\\\(\[[^\]]*\])?";
    HEADING r"\\(part|chapter|section|subsection|subsubsection|paragraph)\*?\s*(?:\[[^\]]*\])?\s*\{([^}]*)\}"; FIELD r"^\s*([A-Za-z][0-9A-Za-z_-]*)\s*=\s*"; AND r"(?i)\s+and\s+"; WS r"\s+"; HAS_EXT r"\.[A-Za-z]{2,4}$";
}
fn math_env(e: &str) -> bool { ["equation", "align", "alignat", "flalign", "gather", "multline", "eqnarray", "displaymath", "math"].contains(&e.strip_suffix('*').unwrap_or(e)) }
fn prep_math(t: &str, env: &str) -> String {
    let t = LABELCMD.replace_all(t, ""); let t = NOTAG.replace_all(&t, ""); let t = t.trim();
    match env.strip_suffix('*').unwrap_or(env) {
        "align" | "flalign" | "eqnarray" => format!("\\begin{{aligned}}{t}\\end{{aligned}}"),
        "alignat" => format!("\\begin{{aligned}}{}\\end{{aligned}}", COLS.replace(t, "")),
        "gather" | "multline" => format!("\\begin{{gathered}}{t}\\end{{gathered}}"),
        _ => t.into(),
    }
}
/// The formula around byte `pos`: (range, content, display, environment). Comments and `\$` are skipped.
fn math_at(t: &str, pos: usize) -> Option<(Range<usize>, &str, bool, &str)> {
    let b = t.as_bytes(); let n = b.len(); let mut i = 0;
    while i < n && i <= pos {
        match b[i] {
            b'%' => { i = tex::find_from(t, "\n", i).unwrap_or(n); continue; }
            b'\\' => {
                if let Some(c @ (b'(' | b'[')) = b.get(i + 1) {
                    let Some(e) = tex::find_from(t, if *c == b'(' { "\\)" } else { "\\]" }, i + 2) else { i += 2; continue };
                    if pos < e + 2 { return Some((i..e + 2, &t[i + 2..e], *c == b'[', "")); } i = e + 2; continue;
                }
                if b[i..].starts_with(b"\\begin{") && let Some(k) = b[i + 7..].iter().take(33).position(|c| *c == b'}') && let Some(env) = t.get(i + 7..i + 7 + k) && math_env(env) {
                    let end = format!("\\end{{{env}}}"); let Some(e) = tex::find_from(t, &end, i) else { i += 7; continue };
                    if pos < e + end.len() { return Some((i..e + end.len(), &t[i + 8 + k..e], true, env)); } i = e + end.len(); continue;
                }
                i += 2; continue;
            }
            b'$' => {
                let dbl = b.get(i + 1) == Some(&b'$'); let d = 1 + dbl as usize; let s = i + d; let mut j = s; let mut ok = false;
                while j < n { match b[j] { b'\\' => { j += 2; continue; } b'$' if !dbl || b.get(j + 1) == Some(&b'$') => { ok = true; break; } b'\n' if b.get(j + 1) == Some(&b'\n') => break, _ => j += 1 } }
                if !ok { i = s; continue; }
                if pos < j + d { return Some((i..j + d, &t[s..j], dbl, "")); } i = j + d; continue;
            }
            _ => i += 1,
        }
    }
    None
}
pub(crate) fn target(t: &str, pos: usize) -> Option<HoverTarget> {
    let (before, _) = t.split_at_checked(pos)?; let ls = before.rfind('\n').map_or(0, |i| i + 1); let line = &t[ls..tex::find_from(t, "\n", pos).unwrap_or(t.len())]; let c = pos - ls;
    if tex::has_comment(&line[..c]) { return None; }
    for m in REFS.captures_iter(line) {
        let (all, cmd, arg) = (m.get(0)?, &m[1], m.get(2)?); if c < all.start() || c > all.end() { continue; }
        if cmd == "includegraphics" { return Some(HoverTarget::Image(arg.as_str().into())); }
        let mut off = arg.start(); let mut key = arg.as_str().split(',').next()?.trim();
        for p in arg.as_str().split(',') { if c >= off && c <= off + p.len() { key = p.trim(); break; } off += p.len() + 1; }
        return if key.is_empty() { None } else if cmd.contains("cite") { Some(HoverTarget::Cite(key.into())) } else { Some(HoverTarget::Label(key.into())) };
    }
    if let Some((_, k, _)) = tex::label_opts(line).find(|x| c >= x.0 && c <= x.2) { return Some(HoverTarget::Label(k.into())); }
    let (range, tex, display, env) = math_at(t, pos)?;
    (!tex.trim().is_empty()).then(|| HoverTarget::Math { formula: Formula { tex: prep_math(tex, env), display }, range })
}

// ---------------------------------------------------------------- cards
/// Caption or title: formulas, a few text commands kept, the rest removed.
fn inline(s: &str) -> Vec<Inline> {
    let s = OPTHEAD.replace(s, ""); let mut out: Vec<Inline> = vec![]; let mut at = 0;
    // styles travel as private characters through the replacements
    const MARK: [char; 5] = ['\u{e000}', '\u{e001}', '\u{e002}', '\u{e003}', '\u{e004}'];
    let mut text = |p: &str| {
        if p.is_empty() { return; } let mut t = p.replace(MARK, "");
        for (re, m) in [(&*T_BOLD, MARK[0]), (&T_ITAL, MARK[1]), (&T_CODE, MARK[2]), (&T_REF, MARK[3])] { t = re.replace_all(&t, |c: &regex::Captures| format!("{m}{}{}", &c[1], MARK[4])).into(); }
        t = T_CITE.replace_all(&t, "[$1]").into(); t = T_DOTS.replace_all(&t, "…").replace('~', " "); t = T_SPACE.replace_all(&t, " ").into(); t = T_CMD.replace_all(&t, "").replace(['{', '}'], "");
        let (mut st, mut cur) = (vec![Style::default()], String::new()); let mut v = vec![];
        for c in t.chars() {
            let Some(k) = MARK.iter().position(|m| *m == c) else { cur.push(c); continue };
            if !cur.is_empty() { v.push(Inline::Text(std::mem::take(&mut cur), *st.last().unwrap())); }
            if k == 4 { if st.len() > 1 { st.pop(); } } else { let mut s = *st.last().unwrap(); match k { 0 => s.bold = true, 1 => s.italic = true, 2 => s.code = true, _ => s.key = true } st.push(s); }
        }
        if !cur.is_empty() { v.push(Inline::Text(cur, *st.last().unwrap())); }
        out.extend(v);
    };
    let parts: Vec<_> = MATHPART.find_iter(&s).map(|m| m.range()).collect(); let mut ms = vec![];
    for r in &parts { text(&s[at..r.start]); text("\u{e005}"); ms.push(s[r.start + 1..r.end - 1].to_string()); at = r.end; } text(&s[at..]);
    let mut ms = ms.into_iter(); out.into_iter().map(|i| match i { Inline::Text(t, _) if t == "\u{e005}" => Inline::Math(Formula { tex: ms.next().unwrap_or_default(), display: false }), i => i }).collect()
}
fn caption_of(body: &str) -> &str {
    let Some(i) = body.match_indices("\\caption").map(|m| m.0 + 8).find(|i| !body[*i..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')) else { return "" };
    let b = body.as_bytes(); let mut j = skip_ws(body, i); if b.get(j) == Some(&b'[') { j = bracket_arg(body, j).1; } j = skip_ws(body, j);
    if b.get(j) == Some(&b'{') { brace_arg(body, j).0 } else { "" }
}
#[derive(Clone, Default)]
struct Num { n: String, page: String }
type Aux = HashMap<String, Num>;
/// Numbers and pages of the last build (also of `\include`d files).
fn read_aux(p: &Project) -> Aux {
    let Ok(mut t) = rc_core::fsio::read_text(&p.build.join(format!("{}.aux", p.job()))) else { return Aux::new() };
    for m in INPUTAUX.captures_iter(&t.clone()) { if let Ok(s) = rc_core::fsio::read_text(&p.build.join(m[1].trim_matches('"'))) { t += &s; } }
    NEWLABEL.captures_iter(&t).map(|m| (m[1].to_string(), Num { n: m[2].into(), page: m[3].into() })).collect()
}
/// Everything a card is made from.
struct Src<'a> { ix: &'a ProjectIndex, /// open file (relative) and its current text
    file: &'a str, text: &'a str, aux: &'a Aux }
impl Src<'_> {
    fn text_of<'b>(&'b self, f: &str, t: &'b str) -> &'b str { if f == self.file { self.text } else { t } }
    fn find_label(&self, key: &str) -> Option<(&str, &str, usize)> {
        let mut files: Vec<_> = self.ix.texts.iter().filter(|t| rc_core::util::ext_of(&t.0) == "tex").collect(); files.sort_by_key(|t| t.0.to_lowercase().contains("backup"));
        files.into_iter().find_map(|(f, t)| {
            let t = self.text_of(f, t); if !t.contains(key) { return None; }
            let a = KEYDEF.captures_iter(t).filter(|m| &m[1] == key).map(|m| m.get(0).unwrap().start()).find(|i| !tex::in_comment(t, *i));
            let b = tex::label_opts(t).filter(|x| x.1 == key && x.2 < t.len()).map(|x| x.0).find(|i| !tex::in_comment(t, *i));
            Some((f.as_str(), t, a.into_iter().chain(b).min()?))
        })
    }
    fn picture(&self, r: &str, from: &str) -> Picture {
        let r = r.trim(); let p = &self.ix.project; let cwd = p.dir.join(p.main_dir()); let mut bases = vec![cwd.clone()]; bases.extend(self.ix.graphics_paths.iter().map(|g| cwd.join(g))); bases.push(p.dir.clone()); bases.push(p.dir.join(rc_core::util::dir_of(from)));
        let exts: &[&str] = if HAS_EXT.is_match(r) { &[""] } else { &[".pdf", ".png", ".jpg", ".jpeg", ".eps"] };
        for b in bases { for x in exts {
            let f = b.join(format!("{r}{x}")); if r.is_empty() || !f.is_file() { continue; }
            let e = rc_core::util::ext_of(&f.to_string_lossy()); return if rc_core::util::IMG.contains(&e.as_str()) || e == "pdf" { Picture::File(f) } else { Picture::Note(format!("{r} — no preview for .{e}")) };
        } }
        Picture::Note(format!("Image not found: {r}"))
    }
    fn label(&self, key: &str) -> Vec<Block> {
        let num = self.aux.get(key).cloned().unwrap_or_default();
        let head = |k: &str| Block::Head { kind: if num.n.is_empty() { k.into() } else { format!("{k} {}", num.n) }, key: key.into(), right: if num.page.is_empty() { String::new() } else { format!("page {}", num.page) } };
        let Some((file, t, at)) = self.find_label(key) else { return vec![head("Label"), Block::Muted("This label is not defined in the project.".into())] };
        let place = Block::Foot(format!("{file} · line {}", t[..at].matches('\n').count() + 1)); let cap = |c: &str, v: &mut Vec<Block>| if !c.is_empty() { v.push(Block::Caption(inline(c))); }; let b = t.as_bytes();
        // \lstinputlisting[… label=key …]{file}
        if let Some(li) = t[..at].rfind("\\lstinputlisting") && let Some(ob) = t[li..at].find('[') {
            let (opts, end) = bracket_arg(t, li + ob);
            if end > at {
                let f = t[end..].find('{').map_or("", |i| brace_arg(t, end + i).0.trim()); let rng = opt_val(opts, "linerange"); let first = opt_val(opts, "firstline").parse().ok().or_else(|| RANGE.captures(rng).and_then(|m| m[1].parse().ok())).unwrap_or(1usize).max(1);
                let p = &self.ix.project; let code = [p.dir.join(p.main_dir()).join(f), p.dir.join(f)].iter().find_map(|p| rc_core::fsio::read_text(p).ok()).unwrap_or_default();
                let mut v = vec![head("Listing")]; cap(opt_val(opts, "caption"), &mut v);
                v.push(if code.is_empty() { Block::Muted(f.into()) } else { Block::Code { first, lines: rc_text::normalize(&code).0.split('\n').skip(first - 1).take(14).map(Into::into).collect() } });
                v.extend([Block::Foot(f.into()), place]); return v;
            }
        }
        for (env, _, start) in tex::env_stack(t, at).into_iter().rev() {
            let end = tex::find_from(t, &format!("\\end{{{env}}}"), at).unwrap_or(t.len()); let body = &t[start.min(end)..end]; let mut v = vec![];
            if math_env(env) { return vec![head("Equation"), Block::Math(Formula { tex: prep_math(body, env), display: true }), place]; }
            match env.strip_suffix('*').unwrap_or(env) {
                "figure" | "subfigure" | "wrapfigure" | "SCfigure" => { v.push(head("Figure")); if let Some(g) = FIG.captures(body) { v.push(Block::Image(self.picture(&g[1], file))); } cap(caption_of(body), &mut v); }
                "table" | "wraptable" | "longtable" => { v.push(head("Table")); cap(caption_of(body), &mut v); let r = table(body); if !r.is_empty() { v.push(Block::Table(r)); } }
                e @ ("lstlisting" | "minted" | "verbatim") => {
                    let (mut j, mut opts) = (start, ""); if e == "minted" { if b.get(j) == Some(&b'[') { j = bracket_arg(t, j).1; } if b.get(j) == Some(&b'{') { j = brace_arg(t, j).1; } }
                    if b.get(j) == Some(&b'[') { (opts, j) = bracket_arg(t, j); }
                    v.push(head("Listing")); cap(opt_val(opts, "caption"), &mut v); let c = &t[j.min(end)..end];
                    v.push(Block::Code { first: opt_val(opts, "firstnumber").parse().unwrap_or(1), lines: c.strip_prefix('\n').unwrap_or(c).split('\n').take(14).map(Into::into).collect() });
                }
                _ => continue,
            }
            v.push(place); return v;
        }
        if let Some(m) = HEADING.captures_iter(tex::last_chars(&t[..at], 500)).last() { return vec![head(&crate::spell::cap_first(&m[1])), Block::Title(inline(&m[2])), place]; }
        vec![head("Label"), place]
    }
    fn cite(&self, key: &str) -> Vec<Block> {
        let Some((kind, file, f)) = self.bib_entry(key) else { return vec![Block::Head { kind: "Citation".into(), key: key.into(), right: String::new() }, Block::Muted("Not found in the .bib files of this project.".into())] };
        let raw = |k: &[&str]| k.iter().find_map(|k| f.get(*k).filter(|v| !v.is_empty())).cloned().unwrap_or_default(); let get = |k: &[&str]| raw(k).replace(['{', '}'], "");
        let mut v = vec![Block::Head { kind, key: key.into(), right: get(&["year", "date"]) }];
        let title = raw(&["title"]); if !title.is_empty() { v.push(Block::Title(inline(&title))); }
        let au = get(&["author", "editor"]); let au: Vec<String> = AND.split(&au).map(|a| if a.contains(',') { a.split(',').rev().map(str::trim).collect::<Vec<_>>().join(" ") } else { a.trim().into() }).filter(|a| !a.is_empty()).collect();
        if !au.is_empty() { v.push(Block::Authors(au.iter().take(4).cloned().collect::<Vec<_>>().join(", ") + if au.len() > 4 { " et al." } else { "" })); }
        let venue = get(&["journal", "journaltitle", "booktitle", "publisher", "school", "institution", "howpublished", "organization"]);
        if !venue.is_empty() { let (vol, pp) = (get(&["volume"]), get(&["pages"])); v.push(Block::Muted(venue + &if vol.is_empty() { vol } else { format!(", vol. {vol}") } + &if pp.is_empty() { pp } else { format!(", pp. {pp}") })); }
        let (doi, url) = (get(&["doi"]), get(&["url"])); if !doi.is_empty() { v.push(Block::Foot(format!("doi: {doi}"))); } else if !url.is_empty() { v.push(Block::Foot(url)); }
        v.push(Block::Foot(file.into())); v
    }
    fn bib_entry(&self, key: &str) -> Option<(String, &str, HashMap<String, String>)> {
        let re = Regex::new(&format!(r"(?i)@([0-9A-Za-z_]+)\s*\{{\s*{}\s*,", regex::escape(key))).ok()?;
        self.ix.texts.iter().filter(|t| rc_core::util::ext_of(&t.0) == "bib").find_map(|(f, t)| {
            let t = self.text_of(f, t); let m = re.captures(t)?; let s = m.get(0)?.start(); let body = brace_arg(t, s + t[s..].find('{')?).0; let mut j = body.find(',')? + 1; let mut out = HashMap::new();
            while let Some(m) = FIELD.captures(&body[j..]) {
                j += m[0].len(); let v;
                match body.as_bytes().get(j) { Some(b'{') => (v, j) = brace_arg(body, j), Some(b'"') => { let e = tex::find_from(body, "\"", j + 1).unwrap_or(body.len()); v = &body[j + 1..e]; j = (e + 1).min(body.len()); } _ => { let e = tex::find_from(body, ",", j).unwrap_or(body.len()); v = &body[j..e]; j = e; } }
                out.insert(m[1].to_lowercase(), WS.replace_all(v, " ").trim().to_string());
                match tex::find_from(body, ",", j) { Some(c) => j = c + 1, None => break }
            }
            Some((m[1].to_lowercase(), f.as_str(), out))
        })
    }
    fn card(&self, t: &HoverTarget) -> Card {
        Card { blocks: match t {
            HoverTarget::Math { formula, .. } => vec![Block::Math(formula.clone())], HoverTarget::Label(k) => self.label(k), HoverTarget::Cite(k) => self.cite(k),
            HoverTarget::Image(r) => vec![Block::Head { kind: "Image".into(), key: r.clone(), right: String::new() }, Block::Image(self.picture(r, self.file))],
        } }
    }
}
/// First 6 rows of the tabular in a table body, without rules and column spec.
fn table(body: &str) -> Vec<Vec<Vec<Inline>>> {
    let Some(m) = TABENV.captures(body) else { return vec![] }; let b = body.as_bytes(); let mut j = skip_ws(body, m.get(0).unwrap().end());
    if &m[1] != "tabular" && &m[1] != "longtable" && b.get(j) == Some(&b'{') { j = skip_ws(body, brace_arg(body, j).1); }
    if b.get(j) == Some(&b'[') { j = skip_ws(body, bracket_arg(body, j).1); } if b.get(j) == Some(&b'{') { j = brace_arg(body, j).1; }
    let e = tex::find_from(body, &format!("\\end{{{}}}", &m[1]), j).unwrap_or(body.len()); let t = RULES.replace_all(&body[j..e], "");
    ROWEND.split(&t).map(str::trim).filter(|r| r.contains('&')).take(6).map(|r| r.split('&').map(|c| inline(c.trim())).collect()).collect()
}

// ---------------------------------------------------------------- drawing
const RED: &str = "#cc0000";
/// Source text as something the formula engine can show.
fn quoted(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() { match c { '\\' => o += "\\textbackslash{}", '{' | '}' | '$' | '%' | '&' | '#' | '_' => { o.push('\\'); o.push(c); } '^' => o += "\\textasciicircum{}", '~' => o += "\\textasciitilde{}", c => o.push(c) } }
    format!("\\texttt{{{o}}}")
}
fn draw(f: &Formula, macros: &HashMap<String, String>, color: [u8; 4], px: f32) -> Option<MathImage> {
    let mut unknown: Vec<String> = vec![];
    let parse = |tex: &str, unknown: &[String]| {
        let mut p = ratex_parser::Parser::new(tex);
        for (k, v) in macros { p.gullet.set_text_macro(k, v); }
        for u in unknown { p.gullet.set_text_macro(u, &format!("\\textcolor{{{RED}}}{{{}}}", quoted(u))); }
        p.parse()
    };
    let nodes = loop {
        match parse(&f.tex, &unknown) {
            Ok(n) => break n,
            Err(e) => {
                if let Some(c) = e.message.strip_prefix("Undefined control sequence: ") && unknown.len() < 30 && c.starts_with('\\') && !unknown.iter().any(|u| u == c) { unknown.push(c.into()); continue; }
                break parse(&format!("\\textcolor{{{RED}}}{{\\begin{{gathered}}{}\\end{{gathered}}}}", f.tex.lines().map(|l| quoted(l.trim())).collect::<Vec<_>>().join("\\\\")), &[]).ok()?;
            }
        }
    };
    let c = |i: usize| color[i] as f32 / 255.0;
    let o = ratex_layout::LayoutOptions { color: ratex_types::color::Color::new(c(0), c(1), c(2), c(3)), style: if f.display { ratex_types::math_style::MathStyle::Display } else { ratex_types::math_style::MathStyle::Text }, ..Default::default() };
    let l = ratex_layout::to_display_list(&ratex_layout::layout(&nodes, &o)); let pad = 1.0;
    let png = ratex_render::render_to_png(&l, &ratex_render::RenderOptions { font_size: px, padding: pad, background_color: ratex_types::color::Color::new(0.0, 0.0, 0.0, 0.0), ..Default::default() }).ok()?;
    let im = image::load_from_memory(&png).ok()?.into_rgba8(); Some(MathImage { baseline: pad + l.height as f32 * px, img: RgbaImage { w: im.width() as usize, h: im.height() as usize, rgba: im.into_raw() } })
}
type PdfLoader = Box<dyn Fn(&Path, u32) -> Option<RgbaImage> + Send + Sync>;
/// Pixel width of a loaded picture: the card is at most 560 wide, this is enough for 200 % scaling.
const PIC_W: u32 = 1100;
fn load_picture(p: &Path, pdf: Option<&PdfLoader>) -> Option<RgbaImage> {
    let from = |im: image::RgbaImage| Some(RgbaImage { w: im.width() as usize, h: im.height() as usize, rgba: im.into_raw() });
    match rc_core::util::ext_of(&p.to_string_lossy()).as_str() {
        "pdf" => pdf?(p, PIC_W),
        "svg" => {
            static FONTS: LazyLock<Arc<resvg::usvg::fontdb::Database>> = LazyLock::new(|| { let mut d = resvg::usvg::fontdb::Database::new(); d.load_system_fonts(); Arc::new(d) });
            let t = resvg::usvg::Tree::from_data(&rc_core::fsio::read(p).ok()?, &resvg::usvg::Options { fontdb: FONTS.clone(), resources_dir: p.parent().map(Into::into), ..Default::default() }).ok()?;
            let k = (PIC_W as f32 / t.size().width()).min(840.0 / t.size().height()).min(4.0); let (w, h) = ((t.size().width() * k).ceil().max(1.0) as u32, (t.size().height() * k).ceil().max(1.0) as u32);
            let mut m = resvg::tiny_skia::Pixmap::new(w, h)?; resvg::render(&t, resvg::tiny_skia::Transform::from_scale(k, k), &mut m.as_mut());
            Some(RgbaImage { w: w as usize, h: h as usize, rgba: m.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect() })
        }
        _ => { let im = image::load_from_memory(&rc_core::fsio::read(p).ok()?).ok()?; from(if im.width() > PIC_W { im.thumbnail(PIC_W, PIC_W * 8) } else { im }.into_rgba8()) }
    }
}

// ---------------------------------------------------------------- worker
#[derive(Clone, PartialEq, Eq, Hash)]
struct MathKey { f: Formula, color: [u8; 4], px: u32, macros: u64 }
type Pic = Result<Arc<RgbaImage>, String>;
enum Job { Card { ticket: u64, target: HoverTarget, file: String, text: Arc<str> }, Math(MathKey), Pic(PathBuf) }
struct Shared {
    lang: Lang, waker: Waker, tx: Mutex<mpsc::Sender<Job>>, ticket: AtomicU64, card: Mutex<Option<(u64, Arc<Card>)>>,
    /// None = being drawn; Some(None) = cannot be drawn
    math: Mutex<HashMap<MathKey, Option<Arc<MathImage>>>>, pics: Mutex<HashMap<PathBuf, Option<Pic>>>, pdf: Mutex<Option<Arc<PdfLoader>>>,
}
/// Worker thread for cards, formulas and pictures. All methods return at once; the waker is called when something is ready.
#[derive(Clone)]
pub struct Previews(Arc<Shared>);
fn mtime(p: &Path) -> Option<SystemTime> { std::fs::metadata(p).ok()?.modified().ok() }
impl Previews {
    pub fn new(lang: &Lang, waker: Waker) -> Self {
        let (tx, rx) = mpsc::channel(); let s = Arc::new(Shared { lang: lang.clone(), waker, tx: Mutex::new(tx), ticket: AtomicU64::new(0), card: Default::default(), math: Default::default(), pics: Default::default(), pdf: Default::default() });
        let w = Arc::downgrade(&s);   // the thread ends with the last handle
        std::thread::spawn(move || { let mut st = Worker::default(); while let Ok(j) = rx.recv() { let Some(s) = w.upgrade() else { break }; st.run(&s, j); s.waker.wake(); } });
        Previews(s)
    }
    fn send(&self, j: Job) { let _ = self.0.tx.lock().send(j); }
    /// Draws the first page of a PDF (max. pixel width given); set by the app, which owns PDFium. Called on the worker thread.
    pub fn set_pdf_loader(&self, f: impl Fn(&Path, u32) -> Option<RgbaImage> + Send + Sync + 'static) { *self.0.pdf.lock() = Some(Arc::new(Box::new(f))); }
    /// Starts building a card; `file`: the open file (relative), `text`: its current text. A newer request replaces an unfinished one.
    pub fn request(&self, t: &HoverTarget, file: &str, text: Arc<str>) -> u64 { let ticket = self.0.ticket.fetch_add(1, SeqCst) + 1; self.send(Job::Card { ticket, target: t.clone(), file: file.into(), text }); ticket }
    /// The finished card for the number `request` returned.
    pub fn card(&self, ticket: u64) -> Option<Arc<Card>> { self.0.card.lock().as_ref().filter(|c| c.0 == ticket).map(|c| c.1.clone()) }
    /// The drawn formula, or None while it is being drawn. `px`: font size in physical pixels per em (KaTeX draws at 1.21 × the text
    /// size); `color`: text colour. Cheap when cached: call it every frame.
    pub fn math(&self, f: &Formula, color: [u8; 4], px: f32) -> Option<Arc<MathImage>> { self.math_state(f, color, px).flatten() }
    fn math_state(&self, f: &Formula, color: [u8; 4], px: f32) -> Option<Option<Arc<MathImage>>> {
        let k = MathKey { f: f.clone(), color, px: px.to_bits(), macros: self.0.lang.index().macros_hash }; let mut m = self.0.math.lock();
        match m.get(&k) { Some(Some(i)) => Some(Some(i.clone())), Some(None) => None, None => { if m.len() > 400 { m.clear(); } m.insert(k.clone(), None); drop(m); self.send(Job::Math(k)); None } }
    }
    /// `None`: still loading; `Some(Err)`: text to show instead ("Could not show x"). Kept; when a card is built, a picture whose
    /// file has changed is loaded again.
    pub fn image(&self, p: &Path) -> Option<Pic> {
        let mut m = self.0.pics.lock(); if let Some(r) = m.get(p) { return r.clone(); }
        if m.len() > 60 { m.clear(); } m.insert(p.into(), None); drop(m); self.send(Job::Pic(p.into())); None
    }
    /// Everything on the card is drawn (open the card only then, so that it does not jump).
    pub fn ready(&self, c: &Card, color: [u8; 4], px: f32) -> bool {
        let mut ok = true; let mut line = |l: &[Inline], s: f32| for i in l { if let Inline::Math(f) = i { ok &= self.math(f, color, s).is_some(); } };
        for b in &c.blocks { match b { Block::Caption(l) | Block::Title(l) => line(l, px), Block::Table(r) => r.iter().flatten().for_each(|c| line(c, px)), _ => {} } }
        for b in &c.blocks { match b { Block::Math(f) => ok &= self.math(f, color, px).is_some(), Block::Image(Picture::File(p)) => ok &= self.image(p).is_some(), _ => {} } }
        ok
    }
}
#[derive(Default)]
struct Worker { aux: Option<(PathBuf, Option<SystemTime>, Aux)>, times: HashMap<PathBuf, Option<SystemTime>> }
impl Worker {
    fn run(&mut self, s: &Shared, j: Job) {
        match j {
            Job::Card { ticket, target, file, text } => {
                if s.ticket.load(SeqCst) != ticket { return; }
                let ix = s.lang.index(); let p = &ix.project; let a = p.build.join(format!("{}.aux", p.job())); let t = mtime(&a);
                if self.aux.as_ref().is_none_or(|x| x.0 != a || x.1 != t) { self.aux = Some((a, t, read_aux(p))); }
                let c = Src { ix: &ix, file: &file, text: &text, aux: &self.aux.as_ref().unwrap().2 }.card(&target);
                for b in &c.blocks { if let Block::Image(Picture::File(p)) = b && self.times.get(p).is_some_and(|t| *t != mtime(p)) { s.pics.lock().remove(p); } }
                *s.card.lock() = Some((ticket, Arc::new(c)));
            }
            Job::Math(k) => {
                let ix = s.lang.index(); let r = std::panic::catch_unwind(|| draw(&k.f, &ix.macros, k.color, f32::from_bits(k.px))).ok().flatten();
                // never drawable: an empty picture, so that the card still opens
                s.math.lock().insert(k, Some(Arc::new(r.unwrap_or(MathImage { baseline: 1.0, img: RgbaImage { w: 1, h: 1, rgba: vec![0; 4] } }))));
            }
            Job::Pic(p) => {
                self.times.insert(p.clone(), mtime(&p)); let pdf = s.pdf.lock().clone(); let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| load_picture(&p, pdf.as_deref()))).ok().flatten();
                let r = r.map(Arc::new).ok_or_else(|| format!("Could not show {}", rc_core::util::base_name(&p.to_string_lossy()))); s.pics.lock().insert(p, Some(r));
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn test_card(ix: &ProjectIndex, file: &str, t: &HoverTarget) -> Card { Src { ix, file, text: ix.text(file).map_or("", |t| t), aux: &read_aux(&ix.project) }.card(t) }
#[cfg(test)]
pub(crate) fn test_draw(ix: &ProjectIndex, tex: &str, display: bool, color: [u8; 4]) -> Option<MathImage> { draw(&Formula { tex: tex.into(), display }, &ix.macros, color, 32.0) }
