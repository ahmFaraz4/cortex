//! Project templates: `~/RustyCortex/Vorlagen/<name>/template.json` plus a shared base folder (`_basis`). Same rules as
//! `Vorlagen/render_template.py`. Everything here reads or writes files except the helpers on texts.
use crate::{analyze::entries, re};
use rc_core::{fsio, paths, util, Settings};
use serde_json::{json, Map, Value};
use std::{collections::BTreeMap, io, path::{Path, PathBuf}};

macro_rules! bundled { ($($f:literal),* $(,)?) => { &[$(($f, include_bytes!(concat!("../vorlagen/", $f)))),*] } }
const BUNDLED: &[(&str, &[u8])] = bundled!["Cortex/template.json", "Cortex/titlepage.tex", "_basis/appendix.tex", "_basis/chapters/01_einleitung.tex", "_basis/chapters/02_theorie.tex", "_basis/chapters/03_methodik.tex", "_basis/chapters/04_ergebnisse.tex", "_basis/chapters/05_diskussion.tex", "_basis/chapters/06_fazit.tex", "_basis/code/.keep", "_basis/declaration.tex", "_basis/figures/.keep", "_basis/main.tex", "_basis/preamble.tex", "_basis/references.bib", "render_template.py"];

/// Puts the bundled templates into the user's folder. One that exists there is never touched. Call it at every start.
pub fn install_templates() -> io::Result<()> { install_into(&paths::templates()) }
fn install_into(dst: &Path) -> io::Result<()> {
    let mut tops: Vec<&str> = BUNDLED.iter().map(|(f, _)| f.split('/').next().unwrap()).collect(); tops.dedup();
    for t in tops { if dst.join(t).exists() { continue; } for (f, d) in BUNDLED.iter().filter(|(f, _)| f.split('/').next() == Some(t)) { let p = dst.join(f); std::fs::create_dir_all(p.parent().unwrap())?; std::fs::write(p, d)?; } }
    Ok(())
}

pub type Values = BTreeMap<String, String>;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Template { /// folder name, the key in the settings
    pub dir: String, pub label: String, pub description: String, base: String, overrides: Option<Vec<String>>, /// LANG, CITESTYLE, FONTSIZE
    pub settings: Values, /// prefilled fields
    pub initial: Values }
fn values(v: &Value) -> Values { v.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| if v.is_null() { String::new() } else { v.to_string() }, Into::into))).collect() }
/// All templates of the user: "Cortex" first, then "My template", then by label.
pub fn load_templates() -> Vec<Template> { load_from(&paths::templates()) }
fn load_from(dir: &Path) -> Vec<Template> {
    let mut v: Vec<Template> = entries(dir).into_iter().filter(|(n, d)| *d && !n.starts_with(['_', '.'])).filter_map(|(n, _)| {
        let j: Value = serde_json::from_str(fsio::read_text(&dir.join(&n).join("template.json")).ok()?.trim_start_matches('\u{feff}')).ok()?; if !j.is_object() { return None; }
        let s = |k: &str| j[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        Some(Template { label: s("label").or_else(|| s("name")).unwrap_or_else(|| n.clone()), description: s("description").unwrap_or_default(), base: s("base").unwrap_or_else(|| "_basis".into()), overrides: j["overrides"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(Into::into)).collect()), settings: values(&j["settings"]), initial: values(&j["initialValues"]), dir: n })
    }).collect();
    let rank = |t: &Template| if t.dir == "Cortex" { 0 } else if t.label == "My template" { 1 } else { 2 };
    v.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| crate::natural_cmp(&a.label, &b.label))); v
}

/* ---- rendering ---- */
fn tex_safe(v: &str) -> String {
    if v.contains('\\') { return v.into(); } let mut o = String::new();
    for c in v.chars() { match c { '&' | '%' | '$' | '#' | '_' | '{' | '}' => { o.push('\\'); o.push(c); } '~' => o += "\\textasciitilde{}", '^' => o += "\\textasciicircum{}", c => o.push(c) } } o
}
fn value(k: &str, v: &str) -> String {
    let v = v.trim();
    match k { "INFO" => v.split('\n').map(str::trim).filter(|x| !x.is_empty()).map(tex_safe).collect::<Vec<_>>().join(" \\\\ "), "LANG" | "CITESTYLE" | "FONTSIZE" => v.into(), _ => tex_safe(v) }
}
/// Replaces `<<KEY>>` and `<<KEY|default>>`; a line whose placeholders without default (except `*_LABEL`) are all empty disappears.
pub fn render(text: &str, v: &Values) -> String {
    let ph = re!(r"<<([A-Z_]+)(?:\|([^>]*))?>>"); let mut out: Vec<String> = vec![];
    for line in text.split('\n') {
        let mut needed = ph.captures_iter(line).filter(|m| m.get(2).is_none() && !m[1].ends_with("_LABEL")).map(|m| v.get(&m[1]).is_none_or(|x| x.trim().is_empty())).peekable();
        if needed.peek().is_some() && needed.all(|e| e) { continue; }
        out.push(ph.replace_all(line, |c: &regex::Captures| { let x = v.get(&c[1]).map(|x| value(&c[1], x)).unwrap_or_default(); if x.is_empty() { c.get(2).map_or(String::new(), |d| d.as_str().into()) } else { x } }).into_owned());
    }
    out.join("\n")
}
fn list(dir: &Path, rel: &str, out: &mut Vec<String>) { for (n, d) in entries(&dir.join(rel)) { let r = util::join_rel(rel, &n); if d { list(dir, &r, out); } else { out.push(r); } } }

/* ---- new project ---- */
/// A field of the New project dialog.
#[derive(Clone, Copy, Debug)]
pub struct Field { pub key: &'static str, pub label: &'static str, pub hint: &'static str, pub kind: FieldKind, /// has a checkbox that shows or hides the line
    pub check: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind { Line, /// half the width
    Half, /// 4 rows
    Area }
const fn f(key: &'static str, label: &'static str, kind: FieldKind, hint: &'static str, check: bool) -> Field { Field { key, label, hint, kind, check } }
use FieldKind::*;
pub const FIELDS: &[(&str, &[Field])] = &[
    ("Cover page — top", &[f("HEADER_LARGE", "Header (large)", Line, "", false), f("HEADER_SMALL", "Header (small)", Line, "", false), f("INFO", "Info block — one line per row", Area, "", false)]),
    ("Title", &[f("DOCTYPE", "Type of document", Line, "e.g. Lab report, Thesis, Seminar paper", false), f("TITLE", "Title", Line, "", false), f("SUBTITLE", "Subtitle", Line, "", false)]),
    ("Author & supervision", &[f("AUTHOR", "Author", Line, "", false), f("AUTHOR_NOTE", "Line under the author", Line, "e.g. student ID — optional", false), f("SUPERVISOR_LABEL", "Supervisor — label", Half, "", false), f("SUPERVISOR", "Supervisor — name", Half, "not known yet? tick the box → red XXXXXXXXX", true), f("DATE_LABEL", "Date — label", Half, "", false), f("DATE", "Date", Half, "e.g. 15. März 2027", true)]),
    ("Other", &[f("PLACE", "Place (for the declaration of authorship)", Line, "", false)]),
];
/// Never remembered for the next project.
pub const NOT_REMEMBERED: [&str; 3] = ["TITLE", "SUBTITLE", "DATE"];
pub const LANGS: [(&str, &str); 2] = [("ngerman", "Deutsch"), ("english", "English")];
pub const CITE_STYLES: [(&str, &str); 4] = [("ieee", "IEEE [1]"), ("numeric-comp", "Numeric [1–3]"), ("authoryear", "Author–year"), ("alphabetic", "Alphabetic [Knu84]")];
/// For a ticked field without text.
pub const TO_FILL_IN: &str = "\\textcolor{red}{XXXXXXXXX}";
/// Prefill of the dialog: template values, then what was used last with this template. Also LANG and CITESTYLE.
pub fn prefill(t: &Template, s: &Settings) -> Values {
    let mem = values(&s.tpl_values[t.dir.as_str()]); let mut v = t.settings.clone(); v.extend(t.initial.clone()); v.extend(mem); for k in NOT_REMEMBERED { v.remove(k); }
    let lang = if v.get("LANG").is_some_and(|l| l.contains("english")) { "english" } else { "ngerman" }; v.insert("LANG".into(), lang.into());
    if !v.get("CITESTYLE").is_some_and(|c| CITE_STYLES.iter().any(|x| x.0 == c)) { v.insert("CITESTYLE".into(), "ieee".into()); } v
}
/// Folder name from the typed name, else from the title; "" = `Give the project a name`.
pub fn folder_name(name: &str, title: &str) -> String {
    let raw = if name.trim().is_empty() { title.trim() } else { name.trim() }; let s: String = raw.chars().filter(|c| !"\\/:*?\"<>|".contains(*c) && !c.is_control()).collect();
    re!(r"\s+").replace_all(&s, "-").trim_start_matches('.').trim_end_matches(['.', ' ']).into()
}
#[derive(Clone, Debug, Default)]
pub struct NewProject { /// existing or new parent folder
    pub parent: PathBuf, /// from [`folder_name`]
    pub name: String, /// `None`: just an empty main.tex
    pub template: Option<Template>, /// field texts plus LANG and CITESTYLE
    pub values: Values, /// ticked checkboxes (keys of fields with `check`)
    pub checked: Vec<String> }
/// Creates the project folder; error texts are ready for a toast.
pub fn create_project(n: &NewProject) -> Result<PathBuf, String> {
    if n.name.is_empty() { return Err("Give the project a name".into()); }
    let dir = n.parent.join(&n.name); if dir.exists() { return Err("A folder with that name already exists there".into()); }
    create_in(&paths::templates(), n, &dir).map_err(|e| format!("Could not create project: {e}"))?; Ok(dir)
}
fn create_in(tpl: &Path, n: &NewProject, dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?; let lang = n.values.get("LANG").map_or("", String::as_str); let english = ["english", "british", "american", "UKenglish", "USenglish"].contains(&lang);
    if let Some(t) = &n.template {
        let mut v = t.settings.clone(); v.extend(t.initial.clone()); v.extend(n.values.clone());
        for f in FIELDS.iter().flat_map(|g| g.1).filter(|f| f.check) { let x = v.entry(f.key.into()).or_default(); if !n.checked.iter().any(|c| c == f.key) { x.clear(); } else if x.trim().is_empty() { *x = TO_FILL_IN.into(); } }
        for (src, only) in [(tpl.join(&t.base), None), (tpl.join(&t.dir), t.overrides.as_ref())] {
            let mut files = vec![]; list(&src, "", &mut files);
            for f in files.into_iter().filter(|f| only.map_or(f != "template.json" && !f.starts_with("original/") && util::ext_of(f) != "svg", |o| o.contains(f))) {
                let to = dir.join(&f); std::fs::create_dir_all(to.parent().unwrap())?;
                if matches!(util::ext_of(&f).as_str(), "tex" | "bib") { fsio::write(&to, render(&fsio::read_text(&src.join(&f))?, &v).as_bytes())?; } else { std::fs::copy(src.join(&f), &to)?; }
            }
        }
        if !dir.join("main.tex").is_file() { return Err(io::Error::new(io::ErrorKind::NotFound, format!("the template has no main.tex ({})", paths::tilde(&paths::norm(&tpl.join(&t.base)))))); }
    } else { fsio::write(&dir.join("main.tex"), format!("\\documentclass[11pt,a4paper]{{article}}\n{}\n\\begin{{document}}\n\n\\end{{document}}\n", if english { "" } else { "\\usepackage[ngerman]{babel}\n" }).as_bytes())?; }
    // `build/` is where the old app builds, if the project is opened there too
    if !dir.join(".gitignore").exists() { fsio::write(&dir.join(".gitignore"), b"build/\n")?; }
    let c = [("main", json!("main.tex")), ("template", json!(n.template.as_ref().map_or("none", |t| &t.dir))), ("lang", json!(if english { "en" } else { "de" })), ("created", json!(iso_now()))];
    crate::Config::update(dir, &c)?; Ok(())
}
/// After a project was created: last template and location, and the values for the next project with this template. No file access.
pub fn remember(s: &mut Settings, n: &NewProject) {
    s.last_tpl = Some(n.template.as_ref().map_or("none".into(), |t| t.dir.clone())); s.last_loc = paths::norm(&n.parent);
    if let Some(t) = &n.template { let m: Map<String, Value> = n.values.iter().filter(|(k, _)| !NOT_REMEMBERED.contains(&k.as_str())).map(|(k, v)| (k.clone(), json!(v))).collect(); if !s.tpl_values.is_object() { s.tpl_values = json!({}); } s.tpl_values[t.dir.as_str()] = m.into(); }
}
/// `2026-12-24T10:00:00.000Z`
pub(crate) fn iso_now() -> String { iso(rc_core::util::now_ms() as i64) }
fn iso(ms: i64) -> String {
    let (d, t) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000)); let z = d + 719_468; let era = z.div_euclid(146_097); let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", yoe + era * 400 + i64::from(m <= 2), doy - (153 * mp + 2) / 5 + 1, t / 3_600_000, t / 60_000 % 60, t / 1000 % 60, t % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn vals(l: &[(&str, &str)]) -> Values { l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }
    #[test]
    fn rendering_rules() {
        let v = vals(&[("TITLE", "A & B_1"), ("INFO", "x\n\n y% \n"), ("RAW", "\\textbf{a}&"), ("LANG", "ngerman"), ("E", " ")]);
        assert_eq!(render("<<TITLE>>\n<<INFO>>\n<<RAW>>|<<LANG>>\ngone <<E>>\n<<D_LABEL>>: <<E>>\n<<E|dflt>> <<TITLE|x>>\n<<X_LABEL>>end\nplain", &v), "A \\& B\\_1\nx \\\\ y\\%\n\\textbf{a}&|ngerman\ndflt A \\& B\\_1\nend\nplain");
    }
    #[test]
    fn names_and_dates() {
        assert_eq!(folder_name(" Versuch 3: a/b ", ""), "Versuch-3-ab"); assert_eq!(folder_name("", "..T?itel. "), "Titel"); assert_eq!(folder_name(" ", ""), "");
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z"); assert_eq!(iso(1_709_210_096_007), "2024-02-29T12:34:56.007Z");
    }
    #[test]
    fn project_from_the_bundled_template() {
        let d = crate::testdir("tpl"); let t = d.join("Vorlagen"); install_into(&t).unwrap();
        std::fs::write(t.join("Cortex/titlepage.tex"), "MINE").unwrap(); std::fs::remove_dir_all(t.join("_basis")).unwrap(); install_into(&t).unwrap(); assert_eq!(std::fs::read_to_string(t.join("Cortex/titlepage.tex")).unwrap(), "MINE");
        std::fs::remove_dir_all(&t).unwrap(); install_into(&t).unwrap();
        let l = load_from(&t); assert_eq!((l.len(), l[0].label.as_str()), (1, "Cortex template"));
        let mut s = Settings::default(); let mut v = prefill(&l[0], &s); assert_eq!((v["SUPERVISOR_LABEL"].as_str(), v["LANG"].as_str()), ("Betreuer", "ngerman")); v.insert("TITLE".into(), "Dosis & Co".into()); v.insert("AUTHOR".into(), "A. Author".into()); v.insert("SUPERVISOR".into(), "ignored".into());
        let n = NewProject { parent: d.clone(), name: "P 1".into(), template: Some(l[0].clone()), values: v, checked: vec!["DATE".into()] }; let p = d.join("P 1"); create_in(&t, &n, &p).unwrap();
        let tp = std::fs::read_to_string(p.join("titlepage.tex")).unwrap() + &std::fs::read_to_string(p.join("main.tex")).unwrap() + &std::fs::read_to_string(p.join("preamble.tex")).unwrap(); assert!(tp.contains("Dosis \\& Co") && tp.contains(TO_FILL_IN) && !tp.contains("ignored") && !tp.contains("<<"), "{tp}");
        assert!(p.join("figures/.keep").exists() && !p.join("template.json").exists()); assert_eq!(std::fs::read_to_string(p.join(".gitignore")).unwrap(), "build/\n"); let c = crate::Config::read(&p).unwrap(); assert_eq!((c.lang(), c.template(), c.main().as_deref()), (Some("de"), Some("Cortex"), Some("main.tex")));
        remember(&mut s, &n); let v = prefill(&l[0], &s); assert!(v["AUTHOR"] == "A. Author" && !v.contains_key("TITLE")); assert_eq!(s.last_tpl.as_deref(), Some("Cortex"));
        let e = NewProject { name: "e".into(), values: vals(&[("LANG", "english")]), ..Default::default() }; create_in(&t, &e, &d.join("e")).unwrap(); assert_eq!(std::fs::read_to_string(d.join("e/main.tex")).unwrap(), "\\documentclass[11pt,a4paper]{article}\n\n\\begin{document}\n\n\\end{document}\n");
    }
}
