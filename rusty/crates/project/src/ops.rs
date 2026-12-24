//! File operations in the project: new, move/rename with updated references, bin, duplicate, import. They block (worker
//! thread) and expect that all open files are saved (`Docs::settled`). Error texts are ready for a toast.
use crate::{config::Config, re, under, Files, Node};
use rc_core::{fsio, util};
use std::{path::{Path, PathBuf}, sync::Arc};

pub const MAIN_DELETE: &str = "This is the main document — set another main file first.";
pub const MAIN_IN_FOLDER: &str = "This folder contains the main document — set another main file first.";
pub const SYNC_RUNS: &str = "Overleaf sync is running – please wait";

/// Checks a typed path: relative, inside the project, no empty parts.
fn inside(rel: &str) -> Result<String, String> {
    let r = rel.replace('\\', "/"); let mut o: Vec<&str> = vec![];
    for p in r.trim_start_matches('/').split('/') { match p.trim() { "" | "." => {} ".." => return Err(format!("“{rel}” is outside the project")), p => o.push(p) } }
    if o.is_empty() || o[0].len() == 2 && o[0].ends_with(':') { return Err(format!("“{rel}” is not a valid name")); }
    Ok(o.join("/"))
}
fn text(e: std::io::Error) -> String { e.to_string() }
fn there(p: &Path) -> bool { p.symlink_metadata().is_ok() }
fn parents(p: &Path) -> Result<(), String> { p.parent().map_or(Ok(()), |d| std::fs::create_dir_all(d).map_err(text)) }

/// Creates a file (`rel` may contain folders); returns its clean path.
pub fn new_file(files: &Files, rel: &str) -> Result<String, String> {
    use std::io::Write;
    let rel = inside(rel)?; let p = files.path(&rel); if there(&p) { return Err("That file already exists".into()); } parents(&p)?;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map_err(text)?;
    if util::ext_of(&rel) == "tex" { write!(f, "% {rel}\n\n").map_err(text)?; }
    Ok(rel)
}
pub fn new_folder(files: &Files, rel: &str) -> Result<String, String> { let rel = inside(rel)?; std::fs::create_dir_all(files.path(&rel)).map_err(text)?; Ok(rel) }

#[derive(Clone, Debug)]
pub struct Moved { pub from: String, pub to: String, /// the main document now (it may have moved too)
    pub main: String, /// number of updated references (toast `Moved::toast`)
    pub refs: usize, /// changed files (rel, old text, new text): give them to `Docs::apply_own`
    pub edits: Vec<(String, Arc<str>, Arc<str>)> }
impl Moved { pub fn toast(&self) -> Option<String> { (self.refs > 0).then(|| format!("Updated {} reference{} to the moved file", self.refs, if self.refs > 1 { "s" } else { "" })) } }

/// Moves or renames a file or folder. `\input`, `\includegraphics` … in all .tex files follow it, unless the main document
/// itself moved (then every relative path changes). `.cortex.json` gets the new main document.
/// Afterwards on the UI thread: `Docs::moved(from, to)`, then `Docs::apply_own` for each edit.
pub fn move_path(files: &Files, from: &str, to: &str, main: &str) -> Result<Moved, String> {
    let to = inside(to)?; if from == to || from.is_empty() { return Err(String::new()); }
    if under(&to, from) { return Err("A folder cannot be moved into itself".into()); }
    let (a, b) = (files.path(from), files.path(&to));
    // changing only upper/lower case finds the file itself on Windows
    let same_file = a.parent() == b.parent() && from.to_lowercase() == to.to_lowercase() && matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y);
    if there(&b) && !same_file { return Err(format!("“{to}” already exists – nothing was moved")); }
    parents(&b)?; std::fs::rename(&a, &b).map_err(text)?; files.moved(from, &to);
    let mut m = Moved { main: if under(main, from) { format!("{to}{}", &main[from.len()..]) } else { main.into() }, from: from.into(), to, refs: 0, edits: vec![] };
    if m.main != main { let _ = Config::update(files.dir(), &[("main", m.main.as_str().into())]); return Ok(m); }
    let texs: Vec<String> = crate::project_texts(&crate::read_tree(files.dir(), false)).into_iter().filter(|r| util::ext_of(r) == "tex").collect();
    let gp = graphics_paths(files, main, &texs); let md = util::dir_of(main);
    let pairs = ref_pairs(&rel_to_main(from, md), &rel_to_main(&m.to, md), &gp);
    for f in texs {
        let mut n = 0; if let Ok(Some((was, now))) = files.edit(&f, |t| { let (s, k) = fix_refs(t, &pairs); n = k; (k > 0).then_some(s) }) { m.refs += n; m.edits.push((f, was, now)); }
    }
    Ok(m)
}
/// Path as written in the main document: relative to its folder.
pub fn rel_to_main(rel: &str, main_dir: &str) -> String {
    if main_dir.is_empty() { return rel.into(); }
    match rel.strip_prefix(main_dir).and_then(|r| r.strip_prefix('/')) { Some(r) => r.into(), None => format!("{}{rel}", "../".repeat(main_dir.split('/').count())) }
}
/// `\graphicspath` entries, longest first (main document first, then the other files).
pub fn graphics_paths(files: &Files, main: &str, texs: &[String]) -> Vec<String> {
    let read = |f: &str| fsio::read(&files.path(f)).map(|b| crate::decode(&b).0).unwrap_or_default();
    let hit = std::iter::once(main).chain(texs.iter().map(String::as_str).filter(|f| *f != main)).find_map(|f| re!(r"(?m)^[^%\n]*\\graphicspath\s*\{((?:\s*\{[^}]*\})+)\s*\}").captures(&read(f)).map(|c| c[1].to_string()));
    let mut v: Vec<String> = hit.iter().flat_map(|h| re!(r"\{([^}]*)\}").captures_iter(h)).map(|c| { let g = c[1].trim().replace('\\', "/"); let g = g.strip_prefix("./").unwrap_or(&g).trim_end_matches('/'); format!("{g}/") }).filter(|g| g != "/").collect();
    v.sort_by_key(|g| std::cmp::Reverse(g.len())); v
}
/// How `\includegraphics` names a file: shortened by a matching `\graphicspath` entry.
pub fn graphics_ref(rel_main: &str, gp: &[String]) -> String { gp.iter().find(|g| rel_main.starts_with(*g) && rel_main.len() > g.len()).map_or(rel_main, |g| &rel_main[g.len()..]).into() }
fn ref_pairs(a: &str, b: &str, gp: &[String]) -> Vec<(String, String)> {
    let short = graphics_ref(a, gp); let mut v = vec![(a.to_string(), b.to_string())]; if short != a { v.insert(0, (short, graphics_ref(b, gp))); }
    let cut = |x: &str| re!(r"(?i)\.(tex|pdf|png|jpe?g|eps|svg|gif|bmp|webp|bib|sty|cls)$").replace(x, "").into_owned();
    for (x, y) in v.clone() { if cut(&x) != x { v.push((cut(&x), cut(&y))); } } v
}
/// Replaces `{old}`, `,old` and `{old/…` by the new path. Unlike the old app it leaves alone what is no file name, e.g.
/// `\label{theory}` or `\cite{theory}` when `theory.tex` moves.
fn fix_refs(t: &str, pairs: &[(String, String)]) -> (String, usize) {
    let b = t.as_bytes(); let (mut out, mut last, mut n, mut i) = (String::new(), 0, 0, 0);
    while i < b.len() {
        if b[i] != b'{' && b[i] != b',' { i += 1; continue; }
        let lead = i; i += 1; let mut s = i; while s < b.len() && b[s].is_ascii_whitespace() { s += 1; }
        for (x, y) in pairs {
            let Some(rest) = t.get(s..).and_then(|r| r.strip_prefix(x.as_str())) else { continue };
            if !(rest.starts_with('/') || rest.trim_start().starts_with(['}', ','])) { continue; }
            let bare = !x.contains('/') && !x.contains('.') && !rest.starts_with('/');
            if !takes_file(t, lead, bare) { continue; }
            out += &t[last..s]; out += y; last = s + x.len(); i = last; n += 1; break;
        }
    }
    out += &t[last..]; (out, n)
}
/// Is the argument that starts at (or contains) `lead` one of a command that names files? `bare`: the name could be anything.
fn takes_file(t: &str, lead: usize, bare: bool) -> bool {
    let b = t.as_bytes(); let mut i = lead;
    while b[i] != b'{' { if i == 0 || b[i] == b'}' || lead - i > 2000 { return !bare; } i -= 1; }
    loop {                                                                                   // over earlier arguments, back to the command
        while i > 0 && (b[i - 1].is_ascii_whitespace() || b[i - 1] == b'{') { i -= 1; }
        if i == 0 { return !bare; }
        let (o, c) = match b[i - 1] { b'}' => (b'{', b'}'), b']' => (b'[', b']'), _ => break };
        let mut d = 0; loop { if i == 0 { return !bare; } i -= 1; if b[i] == c { d += 1; } else if b[i] == o { d -= 1; if d == 0 { break; } } }
    }
    let end = i; while i > 0 && (b[i - 1].is_ascii_alphabetic() || b[i - 1] == b'*' || b[i - 1] == b'@') { i -= 1; }
    if i == 0 || b[i - 1] != b'\\' || i == end { return !bare; }
    let c = t[i..end].trim_end_matches('*').to_lowercase();
    if re!(r"label$|ref$|cite|^hyper|section$|caption$|^text|^begin$|^end$|^gls|^ac").is_match(&c) { return false; }
    !bare || re!(r"input|include|import|graphic|file|bibliography$|bibresource|package|pdf|svg|img|image|fig|plot|tikz|listing|minted|subfile|documentclass").is_match(&c)
}

/// May this be put into the bin? Ask before showing the question.
pub fn can_delete(rel: &str, main: &str) -> Result<(), &'static str> { if rel == main { Err(MAIN_DELETE) } else if under(main, rel) { Err(MAIN_IN_FOLDER) } else { Ok(()) } }
/// Moves a file or folder to the recycle bin, never deletes it. Afterwards `Docs::removed(rel)`.
pub fn delete(files: &Files, rel: &str, main: &str) -> Result<(), String> {
    can_delete(rel, main)?; let rel = inside(rel)?;
    to_bin(&files.path(&rel)).map_err(|e| format!("Could not move to Trash: {e}"))?; files.removed(&rel); Ok(())
}
pub(crate) fn to_bin(p: &Path) -> Result<(), String> { trash::delete(p).map_err(|e| e.to_string()) }

/// `<name>-copy.ext`, `-copy2`, …; returns the new path (toast `Created <path>`).
pub fn duplicate(files: &Files, rel: &str) -> Result<String, String> {
    let (stem, ext) = split_ext(rel);
    let to = (1..).map(|n| format!("{stem}-copy{}{ext}", if n > 1 { n.to_string() } else { String::new() })).find(|t| !there(&files.path(t))).unwrap();
    let d = fsio::read(&files.path(rel)).map_err(text)?; create(&files.path(&to), &d)?; Ok(to)
}
fn split_ext(rel: &str) -> (&str, &str) { let s = rel.rfind('/').map_or(0, |i| i + 1); match rel[s..].rfind('.') { Some(i) => rel.split_at(s + i), None => (rel, "") } }
fn create(p: &Path, d: &[u8]) -> Result<(), String> { use std::io::Write; std::fs::OpenOptions::new().write(true).create_new(true).open(p).and_then(|mut f| f.write_all(d)).map_err(text) }

/// What to do with files whose name exists in the target folder. Nothing is ever overwritten without asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Existing { /// new name `x-2.png`
    KeepBoth, /// the old file goes to the recycle bin
    Replace, Skip }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Imported { /// new paths in the project
    pub added: Vec<String>, pub skipped: usize, /// ready for a toast
    pub errors: Vec<String> }
impl Imported { pub fn toast(&self, dir: &str) -> String { let n = self.added.len(); format!("{n} file{} added{}", if n == 1 { "" } else { "s" }, if dir.is_empty() { String::new() } else { format!(" to {dir}") }) } }
/// Names of `paths` that exist already in the folder `dir` with other content: ask the user, then call [`import_files`].
pub fn import_conflicts(files: &Files, paths: &[PathBuf], dir: &str) -> Vec<String> {
    paths.iter().filter_map(|p| { let n = p.file_name()?.to_string_lossy().into_owned(); let to = files.path(&util::join_rel(dir, &n)); (there(&to) && !same_content(p, &to)).then_some(n) }).collect()
}
fn same_content(a: &Path, b: &Path) -> bool { matches!((std::fs::metadata(a), std::fs::metadata(b)), (Ok(x), Ok(y)) if x.is_file() && y.is_file() && x.len() == y.len()) && matches!((std::fs::read(a), std::fs::read(b)), (Ok(x), Ok(y)) if x == y) }
/// Copies files (and folders) from anywhere into the project folder `dir` ("" = top).
pub fn import_files(files: &Files, paths: &[PathBuf], dir: &str, existing: Existing) -> Imported {
    let mut r = Imported::default();
    for p in paths {
        let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        let one = || -> Result<Option<String>, String> {
            if !dir.is_empty() { inside(dir)?; } let mut rel = util::join_rel(dir, &name); let folder = p.is_dir();
            if folder && files.dir().starts_with(p) { return Err("a folder cannot be copied into itself".into()); }
            if there(&files.path(&rel)) {
                if same_content(p, &files.path(&rel)) { return Ok(Some(rel)); }
                match existing {
                    Existing::Skip => return Ok(None),
                    Existing::Replace if !folder => to_bin(&files.path(&rel))?,
                    _ => { let (s, e) = split_ext(&rel); rel = (2..).map(|n| format!("{s}-{n}{e}")).find(|t| !there(&files.path(t))).unwrap(); }
                }
            }
            let to = files.path(&rel); parents(&to)?;
            if folder { copy_dir(p, &to, &|_| true, &mut |_| {}).map_err(text)?; } else { create(&to, &std::fs::read(p).map_err(text)?)?; }
            Ok(Some(rel))
        };
        match one() { Ok(Some(rel)) => r.added.push(rel), Ok(None) => r.skipped += 1, Err(e) => r.errors.push(format!("Upload failed: {name}: {e}")) }
    }
    r
}
/// Copies a folder; `keep` gets the name of each subfolder. Symbolic links are left out. Returns the number of files.
pub(crate) fn copy_dir(from: &Path, to: &Path, keep: &dyn Fn(&str) -> bool, on: &mut dyn FnMut(usize)) -> std::io::Result<usize> {
    fn go(from: &Path, to: &Path, keep: &dyn Fn(&str) -> bool, n: &mut usize, on: &mut dyn FnMut(usize)) -> std::io::Result<()> {
        let list: Vec<_> = std::fs::read_dir(from)?.collect::<Result<_, _>>()?; std::fs::create_dir_all(to)?;
        for e in list { let t = e.file_type()?; let dst = to.join(e.file_name());
            if t.is_dir() { if keep(&e.file_name().to_string_lossy()) { go(&e.path(), &dst, keep, n, on)?; } } else if t.is_file() { std::fs::copy(e.path(), dst)?; *n += 1; on(*n); } }
        Ok(())
    }
    let mut n = 0; go(from, to, keep, &mut n, on)?; Ok(n)
}
/// All folders above `rel`, to expand them in the tree.
pub fn ancestors(rel: &str) -> Vec<String> { rel.match_indices('/').map(|(i, _)| rel[..i].to_string()).collect() }
/// Is dropping `rel` on the folder `dir` a real move?
pub fn drop_ok(rel: &str, dir: &str) -> bool { !rel.is_empty() && dir != util::dir_of(rel) && !under(dir, rel) }
/// Finds a node of the tree.
pub fn find<'a>(tree: &'a [Node], rel: &str) -> Option<&'a Node> { tree.iter().find_map(|n| if n.rel == rel { Some(n) } else if n.dir && under(rel, &n.rel) { find(&n.kids, rel) } else { None }) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir;
    fn proj(n: &str, l: &[(&str, &str)]) -> Files { let d = testdir(n); for (f, t) in l { let p = d.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); } Files::new(d) }
    fn rd(f: &Files, r: &str) -> String { std::fs::read_to_string(f.path(r)).unwrap() }
    #[test]
    fn new_and_duplicate() {
        let f = proj("ops-new", &[("main.tex", "x")]);
        assert_eq!(new_file(&f, "/chapters/a b.tex").unwrap(), "chapters/a b.tex"); assert_eq!(rd(&f, "chapters/a b.tex"), "% chapters/a b.tex\n\n");
        assert_eq!(new_file(&f, "main.tex").unwrap_err(), "That file already exists"); assert_eq!(rd(&f, "main.tex"), "x");
        for bad in ["../x.tex", "a/../../x", "", "/", "C:/x"] { assert!(new_file(&f, bad).is_err(), "{bad}"); }
        assert_eq!(new_folder(&f, "fig/raw").unwrap(), "fig/raw"); assert!(f.path("fig/raw").is_dir());
        assert_eq!((duplicate(&f, "main.tex").unwrap().as_str(), duplicate(&f, "main.tex").unwrap().as_str()), ("main-copy.tex", "main-copy2.tex"));
    }
    #[test]
    fn move_updates_references() {
        let main = "\\graphicspath{{figures/}}\n\\input{chapters/theory}\n\\include{ chapters/theory.tex }\n\\includeonly{x,chapters/theory}\n\\label{chapters/theory}\\ref{theory}\n\\includegraphics[width=1cm]{plot}\\includegraphics{figures/plot.png}\\myfig{plot.png}\\cite{plot}\\textbf{plot}\n";
        let f = proj("ops-move", &[("main.tex", main), ("chapters/theory.tex", "\\input{chapters/theory2}"), ("figures/plot.png", "")]);
        let m = move_path(&f, "chapters/theory.tex", "parts/t1.tex", "main.tex").unwrap(); assert_eq!((m.refs, m.edits.len()), (3, 1)); assert_eq!(m.toast().unwrap(), "Updated 3 references to the moved file");
        let t = rd(&f, "main.tex"); assert!(t.contains("\\input{parts/t1}\n\\include{ parts/t1.tex }\n\\includeonly{x,parts/t1}\n\\label{chapters/theory}\\ref{theory}"), "{t}");
        assert_eq!(rd(&f, "parts/t1.tex"), "\\input{chapters/theory2}");
        let m = move_path(&f, "figures/plot.png", "figures/raw/p.png", "main.tex").unwrap(); let t = rd(&f, "main.tex");
        assert!(m.refs == 3 && t.contains("[width=1cm]{raw/p}\\includegraphics{figures/raw/p.png}\\myfig{raw/p.png}\\cite{plot}\\textbf{plot}"), "{t}");
        move_path(&f, "figures", "img", "main.tex").unwrap(); assert!(rd(&f, "main.tex").starts_with("\\graphicspath{{img/}}")); assert!(rd(&f, "main.tex").contains("{img/raw/p.png}"));
        assert!(move_path(&f, "img", "img/raw/img", "main.tex").unwrap_err().contains("into itself")); assert!(move_path(&f, "img", "main.tex", "main.tex").unwrap_err().contains("already exists"));
        let m = move_path(&f, "main.tex", "tex/main.tex", "main.tex").unwrap(); assert_eq!((m.main.as_str(), m.refs), ("tex/main.tex", 0)); assert_eq!(Config::read(f.dir()).unwrap().main().unwrap(), "tex/main.tex");
        assert_eq!(rel_to_main("img/a.png", "tex/x"), "../../img/a.png");
    }
    #[test]
    fn main_document_is_protected() {
        let f = proj("ops-del", &[("tex/main.tex", "x"), ("a.txt", "y")]);
        assert_eq!(delete(&f, "tex/main.tex", "tex/main.tex").unwrap_err(), MAIN_DELETE); assert_eq!(delete(&f, "tex", "tex/main.tex").unwrap_err(), MAIN_IN_FOLDER); assert!(f.path("tex/main.tex").exists());
        assert!(can_delete("te", "tex/main.tex").is_ok());
        // a machine without a bin: the file must still be there
        match delete(&f, "a.txt", "tex/main.tex") { Ok(()) => assert!(!f.path("a.txt").exists()), Err(e) => { println!("no bin here: {e}"); assert!(f.path("a.txt").exists()) } }
    }
    #[test]
    fn import_never_overwrites() {
        let f = proj("ops-imp", &[("fig/a.png", "old"), ("fig/same.png", "s")]); let src = testdir("ops-imp-src"); for (n, t) in [("a.png", "new"), ("same.png", "s"), ("b.png", "b")] { std::fs::write(src.join(n), t).unwrap(); } std::fs::create_dir(src.join("d")).unwrap(); std::fs::write(src.join("d/x"), "x").unwrap();
        let p: Vec<PathBuf> = ["a.png", "same.png", "b.png", "d", "missing"].iter().map(|n| src.join(n)).collect();
        assert_eq!(import_conflicts(&f, &p, "fig"), ["a.png"]);
        let r = import_files(&f, &p, "fig", Existing::KeepBoth); assert_eq!(r.added, ["fig/a-2.png", "fig/same.png", "fig/b.png", "fig/d"]); assert_eq!(r.errors.len(), 1); assert_eq!((rd(&f, "fig/a.png").as_str(), rd(&f, "fig/a-2.png").as_str(), rd(&f, "fig/d/x").as_str()), ("old", "new", "x"));
        assert_eq!(import_files(&f, &p[..1], "fig", Existing::Skip).skipped, 1); assert_eq!(rd(&f, "fig/a.png"), "old"); assert_eq!(r.toast("fig"), "4 files added to fig");
    }
    #[test]
    fn small_ones() { assert_eq!(ancestors("a/b/c.tex"), ["a", "a/b"]); assert!(drop_ok("a/x", "") && !drop_ok("a/x", "a") && !drop_ok("a", "a/b") && !drop_ok("a", "a") && drop_ok("a", "ab")); }
}
