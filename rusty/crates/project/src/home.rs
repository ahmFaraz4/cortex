//! Project list (recent, archive), copying and moved project folders, and the first start. Functions that take `&mut Settings`
//! only change the settings (fine on the UI thread, save them afterwards); the others read the disk.
use crate::{analyze::{entries, find_main}, ops::copy_dir, Config};
use rc_core::{fsio, paths, settings::Recent, util, Settings};
use serde_json::{json, Value};
use std::{io, path::{Path, PathBuf}};

/* ---- settings only ---- */
const MAX: usize = 30;
fn sort(s: &mut Settings) { s.recent.sort_by(|a, b| b.t.total_cmp(&a.t)); s.recent.truncate(MAX); }
/// A project was opened: newest first, at most 30, remembered as the last one. It leaves the archive.
pub fn add_recent(s: &mut Settings, path: &str) { s.recent.retain(|r| !paths::same(&r.path, path)); s.recent.insert(0, Recent { path: path.into(), name: util::base_name(path).into(), t: util::now_ms() }); s.recent.truncate(MAX); s.last = path.into(); archived(s); }
/// Archived paths; those in the recent list and doubles are dropped.
pub fn archived(s: &mut Settings) -> Vec<String> {
    let mut v: Vec<String> = vec![]; for p in s.archived.as_array().into_iter().flatten().filter_map(Value::as_str) { if !s.recent.iter().any(|r| paths::same(&r.path, p)) && !v.iter().any(|x| paths::same(x, p)) { v.push(p.into()); } }
    s.archived = json!(v); v
}
/// Time of an archived project (ms), 0 if unknown.
pub fn archived_time(s: &Settings, path: &str) -> f64 { s.archived_t[path].as_f64().unwrap_or(0.0) }
/// Toast: `"<name>" archived. Its files stay on disk.`
pub fn archive(s: &mut Settings, path: &str) {
    let t = s.recent.iter().find(|r| paths::same(&r.path, path)).map_or(0.0, |r| r.t); s.recent.retain(|r| !paths::same(&r.path, path));
    let mut v = vec![path.to_string()]; v.extend(archived(s).into_iter().filter(|x| !paths::same(x, path))); s.archived = json!(v);
    if !s.archived_t.is_object() { s.archived_t = json!({}); } s.archived_t[path] = json!(if t > 0.0 { t } else { util::now_ms() });
}
/// Toast: `"<name>" is back in the list.`
pub fn restore(s: &mut Settings, path: &str) {
    let t = Some(archived_time(s, path)).filter(|t| *t > 0.0).unwrap_or_else(util::now_ms); s.recent.retain(|r| !paths::same(&r.path, path));
    s.recent.push(Recent { path: path.into(), name: util::base_name(path).into(), t }); sort(s); archived(s);
}
/// Takes a project off all lists; its files stay.
pub fn remove(s: &mut Settings, path: &str) {
    s.recent.retain(|r| !paths::same(&r.path, path)); let v: Vec<String> = archived(s).into_iter().filter(|x| !paths::same(x, path)).collect(); s.archived = json!(v);
    s.tabs.retain(|t| t.as_str().is_none_or(|t| !paths::same(t, path)));
}
/// The project folder is at a new place: everything stored under the old path moves with it.
pub fn relocate(s: &mut Settings, old: &str, new: &str) {
    let swap = |p: &str| if paths::same(p, old) { new.to_string() } else { p.to_string() };
    let inside = |p: &str| { let (p2, o) = (p.replace('\\', "/"), paths::norm(Path::new(old)) + "/"); match p2.get(..o.len()) { Some(h) if h == o || cfg!(windows) && h.to_lowercase() == o.to_lowercase() => format!("{new}/{}", &p2[o.len()..]), _ => p.into() } };
    let had = s.recent.iter().find(|r| paths::same(&r.path, old)).cloned(); s.recent.retain(|r| !paths::same(&r.path, old) && !paths::same(&r.path, new));
    if let Some(r) = had { s.recent.push(Recent { path: new.into(), name: util::base_name(new).into(), t: r.t }); sort(s); }
    let mut a: Vec<String> = vec![]; for p in s.archived.as_array().into_iter().flatten().filter_map(Value::as_str) { let p = swap(p); if !a.iter().any(|x| paths::same(x, &p)) { a.push(p); } } if s.archived.is_array() { s.archived = json!(a); }
    for t in &mut s.tabs { if let Some(p) = t.as_str() { *t = json!(swap(p)); } } if let Some(p) = s.active_tab.as_str() { s.active_tab = json!(swap(p)); }
    s.last = swap(&s.last);
    fn mv<V>(m: &mut std::collections::BTreeMap<String, V>, old: &str, new: &str) { for k in m.keys().cloned().collect::<Vec<_>>() { let (d, r) = k.strip_suffix("|split").map_or((k.as_str(), ""), |d| (d, "|split")); if paths::same(d, old) { let v = m.remove(&k).unwrap(); m.insert(format!("{new}{r}"), v); } } }
    mv(&mut s.pdf_refs, old, new); if let Some(l) = s.pdf_refs.get_mut(new) { for r in l { r.path = inside(&r.path); } }
    mv(&mut s.layouts, old, new); mv(&mut s.ed_tabs, old, new); mv(&mut s.tab_colors, old, new);
    for v in [&mut s.archived_t, &mut s.ol_mode, &mut s.ol_show] { if let Some(m) = v.as_object_mut() { for k in m.keys().filter(|k| paths::same(k, old)).cloned().collect::<Vec<_>>() { let x = m.remove(&k).unwrap(); m.insert(new.into(), x); } } }
}

/* ---- disk ---- */
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub path: String, pub name: String, pub t: f64, /// false: folder missing
    pub ok: bool }
/// Rows of the Projects dialog: the recent projects, then the other folders of the default location (`t` = 0).
pub fn project_list(recent: &[Recent], root: &str) -> Vec<Row> {
    let mut v: Vec<Row> = recent.iter().map(|r| Row { ok: paths::expand(&r.path).is_dir(), path: r.path.clone(), name: r.name.clone(), t: r.t }).collect(); let root = paths::expand(root);
    for (n, d) in entries(&root) { let p = paths::norm(&root.join(&n)); if d && !n.starts_with('.') && !v.iter().any(|r| paths::same(&r.path, &p)) { v.push(Row { path: p, name: n, t: 0.0, ok: true }); } } v
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info { /// the folder exists
    pub ok: bool, /// Overleaf project id
    pub overleaf: Option<String>, /// the built PDF, the newer one of this app and the old one
    pub pdf: Option<PathBuf> }
pub fn info(path: &str) -> Info {
    let d = paths::expand(path); if !d.is_dir() { return Info::default(); }
    let ol = fsio::read_text(&d.join(".git/cortex-sync.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| match &v["projectId"] { Value::String(s) if !s.is_empty() => Some(s.clone()), Value::Number(n) => Some(n.to_string()), _ => None });
    Info { ok: true, overleaf: ol, pdf: built_pdf(&d) }
}
fn built_pdf(d: &Path) -> Option<PathBuf> {
    let mut v = vec![]; if let Some((m, _)) = find_main(d) { let j = rc_tex::Job::new(d, &m); v.push(j.pdf()); v.push(j.cwd().join("build").join(format!("{}.pdf", j.name()))); }
    let best = v.into_iter().filter_map(|p| Some((std::fs::metadata(&p).ok().filter(|m| m.is_file())?.modified().ok()?, p))).max_by_key(|x| x.0).map(|x| x.1);
    best.or_else(|| { let l: Vec<_> = entries(&d.join("build")).into_iter().filter(|(n, x)| !x && util::ext_of(n) == "pdf").collect(); match &l[..] { [(n, _)] => Some(d.join("build").join(n)), _ => None } })
}
/// `<name> copy`, `<name> copy 2` …: the first free name beside the project.
pub fn copy_name(path: &str) -> String { let d = paths::expand(path); let n = util::base_name(path); let p = d.parent().unwrap_or(&d); (1..).map(|i| if i == 1 { format!("{n} copy") } else { format!("{n} copy {i}") }).find(|x| !p.join(x).exists()).unwrap() }
/// Copies a project beside itself, without `.git` and `build` folders. `on` gets the number of files so far. Returns the new
/// path (then `add_recent` without opening) and the count; toast `Copied to <path> (<n> files)`.
pub fn copy_project(path: &str, name: &str, mut on: impl FnMut(usize)) -> Result<(String, usize), String> {
    let name: String = name.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect(); let name = name.trim().trim_end_matches(['.', ' ']); if name.is_empty() { return Err("Please enter a name.".into()); }
    let d = paths::expand(path); let to = d.parent().unwrap_or(&d).join(name); if to.exists() { return Err(format!("\"{name}\" already exists there. Choose another name.")); }
    let n = copy_dir(&d, &to, &|n| n != ".git" && n != "build", &mut on).map_err(|e| format!("Copy failed: {e}"))?; Ok((paths::norm(&to), n))
}
pub fn is_project(dir: &Path) -> bool { dir.join(".cortex.json").is_file() || dir.join(".galley.json").is_file() || find_main(dir).is_some() }
/// Nearest parent folder that still exists, where the folder dialog starts.
pub fn nearest_dir(path: &str) -> PathBuf { paths::expand(path).ancestors().skip(1).find(|d| d.is_dir()).map_or_else(paths::home, Into::into) }
/// Project folders beside a missing one that are not in `known` (recent and archived paths), similar names first.
pub fn siblings(old: &str, known: &[String]) -> Vec<String> {
    let o = paths::expand(old); let Some(parent) = o.parent().filter(|p| p.is_dir()) else { return vec![] };
    let mut v: Vec<String> = entries(parent).into_iter().filter(|(n, d)| *d && !n.starts_with('.')).take(60).map(|(n, _)| paths::norm(&parent.join(n))).filter(|p| !known.iter().any(|k| paths::same(k, p)) && is_project(Path::new(p))).take(6).collect();
    let on = util::base_name(old).to_lowercase(); let score = |p: &String| { let n = util::base_name(p).to_lowercase(); (if n.contains(&on) || on.contains(&n) { 2 } else { 0 }) + i32::from(n.chars().next() == on.chars().next()) };
    v.sort_by_key(|p| -score(p)); v
}
#[derive(Clone, Debug)]
pub struct Opened { /// normalised absolute path, the key in all settings
    pub path: String, pub name: String, pub main: String, pub config: Config }
/// Checks a folder before it is opened; the error is a toast text.
pub fn open_project(path: &str) -> Result<Opened, String> {
    let d = paths::expand(path); let p = paths::norm(&d); if !d.is_dir() { return Err(format!("Folder not found: {}", paths::tilde(&p))); }
    let (main, config) = find_main(&d).ok_or("No LaTeX document (\\documentclass) found in that folder")?; Ok(Opened { name: util::base_name(&p).into(), path: p, main, config })
}

/* ---- first start ---- */
/// Settings for this start. On the very first one the old app's settings, dictionary and templates are copied (its folder is
/// only read), so the recent projects show up and open where they are. Also installs the bundled templates. Blocks shortly.
pub fn load_or_import() -> Settings {
    if let Some(s) = Settings::load() { let _ = crate::templates::install_templates(); return s; }
    let s = import_from(&paths::old_data()); let _ = crate::templates::install_templates();
    // a broken settings.json is not lost
    let f = paths::data().join("settings.json"); if f.exists() { let _ = std::fs::rename(&f, paths::data().join("settings.broken.json")); }
    let _ = s.save(); s
}
fn import_from(old: &Path) -> Settings {
    let raw = std::fs::read(old.join("settings.json")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut s = Settings::parse(&raw).unwrap_or_default(); let has_root = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')).is_ok_and(|v| v["root"].is_string());
    if !has_root && old.join("Projects").is_dir() { s.root = "~/Cortex/Projects".into(); }
    let _ = std::fs::create_dir_all(paths::data());
    let copy = |n: &str| -> io::Result<()> { let to = paths::data().join(n); if to.exists() { return Ok(()); } std::fs::copy(old.join(n), to).map(|_| ()) }; let _ = copy("dictionary.txt");
    let _ = std::fs::create_dir_all(paths::templates()); for (n, d) in entries(&old.join("Vorlagen")) { let to = paths::templates().join(&n); if d && !to.exists() { let _ = copy_dir(&old.join("Vorlagen").join(&n), &to, &|_| true, &mut |_| {}); } }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    fn paths_of(s: &Settings) -> Vec<&str> { s.recent.iter().map(|r| r.path.as_str()).collect() }
    #[test]
    fn lists() {
        let mut s = Settings::default(); for p in ["/p/a", "/p/b", "/p/a"] { add_recent(&mut s, p); } assert_eq!((paths_of(&s), s.last.as_str()), (vec!["/p/a", "/p/b"], "/p/a"));
        s.recent[0].t = 20.0; s.recent[1].t = 10.0; archive(&mut s, "/p/a"); let a = archived(&mut s); assert_eq!((paths_of(&s), a, archived_time(&s, "/p/a")), (vec!["/p/b"], vec!["/p/a".to_string()], 20.0));
        restore(&mut s, "/p/a"); assert_eq!(paths_of(&s), ["/p/a", "/p/b"]); assert!(archived(&mut s).is_empty()); archive(&mut s, "/p/b"); add_recent(&mut s, "/p/b"); assert!(archived(&mut s).is_empty());
        for i in 0..40 { add_recent(&mut s, &format!("/q/{i}")); } assert_eq!(s.recent.len(), 30); remove(&mut s, "/q/39"); assert_eq!(s.recent.len(), 29);
    }
    #[test]
    fn moved_folder_takes_its_settings_along() {
        let mut s = Settings::parse(r#"{"recent":[{"path":"/p/old","name":"old","t":5}],"tabs":["/p/old","/x"],"last":"/p/old","archived":["/p/old"],"archivedT":{"/p/old":3},"pdfRefs":{"/p/old":[{"path":"/p/old/lit/a.pdf"},{"path":"/else/b.pdf"}]},"layouts":{"/p/old":1,"/p/old|split":2,"/p/older":3},"edTabs":{"/p/old":{"open":["m.tex"]}}}"#).unwrap();
        relocate(&mut s, "/p/old", "/q/new"); assert_eq!(paths_of(&s), ["/q/new"]); assert_eq!((s.recent[0].name.as_str(), s.recent[0].t, s.last.as_str()), ("new", 5.0, "/q/new")); assert_eq!(s.tabs, [json!("/q/new"), json!("/x")]); assert_eq!(s.archived_t, json!({"/q/new":3}));
        let r = &s.pdf_refs["/q/new"]; assert_eq!((r[0].path.as_str(), r[1].path.as_str()), ("/q/new/lit/a.pdf", "/else/b.pdf")); assert_eq!(s.layouts.keys().collect::<Vec<_>>(), ["/p/older", "/q/new", "/q/new|split"]); assert!(s.ed_tabs.contains_key("/q/new"));
    }
    #[test]
    fn copies_and_neighbours() {
        let d = crate::testdir("home"); for f in ["P/main.tex", "P/.git/x", "P/build/main.pdf", "P/sub/build/x", "P/sub/y", "P/.cortex.json", "P new/main.tex", "Other/notes.txt"] { let p = d.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, "\\documentclass{a}\\begin{document}").unwrap(); }
        let p = paths::norm(&d.join("P")); assert_eq!(copy_name(&p), "P copy"); let (to, n) = copy_project(&p, " P: copy. ", |_| {}).unwrap(); assert_eq!((to.as_str(), n), (paths::norm(&d.join("P copy")).as_str(), 3)); assert_eq!(copy_name(&p), "P copy 2"); assert!(!d.join("P copy/.git").exists());
        assert!(copy_project(&p, "P copy", |_| {}).unwrap_err().contains("already exists")); assert_eq!(copy_project(&p, " ..", |_| {}).unwrap_err(), "Please enter a name.");
        assert_eq!(siblings(&paths::norm(&d.join("P2")), std::slice::from_ref(&p)), [paths::norm(&d.join("P copy")), paths::norm(&d.join("P new"))]); assert_eq!(nearest_dir(&format!("{p}/a/b")), d.join("P"));
        assert_eq!(info(&p).pdf, Some(d.join("P/build/main.pdf"))); assert!(!info("/no/such").ok); assert!(open_project(&p).is_ok_and(|o| o.main == "main.tex" && o.name == "P")); assert!(open_project("/no/such").unwrap_err().starts_with("Folder not found")); assert!(open_project(&paths::norm(&d.join("Other"))).unwrap_err().contains("documentclass"));
        assert_eq!(project_list(&[Recent { path: p.clone(), name: "P".into(), t: 1.0 }, Recent { path: "/gone".into(), name: "gone".into(), t: 0.5 }], &paths::norm(&d)).iter().map(|r| (r.name.as_str(), r.ok)).collect::<Vec<_>>(), [("P", true), ("gone", false), ("Other", true), ("P copy", true), ("P new", true)]);
    }
}
