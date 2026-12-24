//! Finds the main document and the compiler of a project from VS Code, Overleaf, TeXstudio … Reads files: use a worker thread.
use crate::{config::Config, decode, re};
use rc_core::{fsio, util};
use std::path::Path;

/// One .tex file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Candidate { pub rel: String, text: String, code: String, pub doc: bool, pub body: bool, pub standalone: bool, root: Option<String>, incl: usize }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analysis {
    pub main: Option<String>, /// all files with `\documentclass`, best first
    pub mains: Vec<String>, /// pdflatex | xelatex | lualatex
    pub engine: &'static str, /// reason, shown as `Detected: <engine> (<why>)`
    pub why: &'static str, /// "VS Code", "Texpad", "Overleaf" or ""
    pub source: &'static str, /// old build files in the project folder
    pub root_junk: Vec<String>, /// VS Code's own output folder, "" if none
    pub out_dir: String }
fn read(p: &Path) -> String { fsio::read(p).map(|b| decode(&b).0).unwrap_or_default() }
/// Entries of a folder as (name, is folder), sorted by name.
pub(crate) fn entries(p: &Path) -> Vec<(String, bool)> { let mut v: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.file_type().is_ok_and(|t| t.is_dir()))).collect(); v.sort(); v }

/// The .tex files up to two folders deep, without build folders.
pub fn candidates(dir: &Path) -> Vec<Candidate> {
    fn go(dir: &Path, rel: &str, depth: usize, out: &mut Vec<Candidate>) {
        for (name, is_dir) in entries(&dir.join(rel)) {
            if name.starts_with('.') || re!(r"(?i)^(build|out|output|node_modules|_minted.*|auxil|aux)$").is_match(&name) { continue; }
            let r = util::join_rel(rel, &name); if is_dir { if depth < 2 { go(dir, &r, depth + 1, out); } continue; }
            if util::ext_of(&name) != "tex" { continue; }
            let text = read(&dir.join(&r)); let code = rc_tex::strip_comments(&text);
            out.push(Candidate { doc: code.contains("\\documentclass"), body: code.contains("\\begin{document}"), standalone: re!(r"\\documentclass(\[[^\]]*\])?\{standalone\}").is_match(&code),
                root: re!(r"(?im)^\s*%\s*!\s*TEX\s+root\s*=\s*(.+?)\s*$").captures(&text).map(|c| c[1].into()), incl: re!(r"\\(input|include|subfile|addbibresource|bibliography)\{").find_iter(&code).count(), rel: r, text, code });
        }
    }
    let mut v = vec![]; go(dir, "", 0, &mut v); v
}
fn rank(c: &Candidate) -> i64 {
    let usual = re!(r"^(main|thesis|bericht|report|paper|arbeit|masterarbeit|bachelorarbeit|dokument|document)\.tex$").is_match(&util::base_name(&c.rel).to_lowercase());
    (if c.doc && c.body { 100 } else { 0 }) - if c.standalone { 60 } else { 0 } + c.incl as i64 * 3 + if usual { 25 } else { 0 } - c.rel.split('/').count() as i64 * 4
}
pub fn analyze(dir: &Path) -> Analysis { analyze_for(dir, None) }
/// `chosen`: main document the user has set; the compiler is detected for it.
fn analyze_for(dir: &Path, chosen: Option<&str>) -> Analysis {
    let c = candidates(dir);
    // a "% !TEX root = ../main.tex" in any file points straight at the main document
    let mut main = chosen.map(String::from).or_else(|| c.iter().find_map(|x| {
        let t = util::join_rel(util::dir_of(&x.rel), &x.root.as_ref()?.replace('\\', "/")); let mut o: Vec<&str> = vec![];
        for p in t.split('/') { match p { "" | "." => {} ".." => { o.pop(); } p => o.push(p) } } let t = o.join("/"); c.iter().any(|y| y.rel == t).then_some(t)
    }));
    let mut mains: Vec<&Candidate> = c.iter().filter(|x| x.doc).collect(); mains.sort_by_key(|x| -rank(x));
    if main.is_none() { main = mains.first().map(|x| x.rel.clone()); }
    let mc = c.iter().find(|x| Some(&x.rel) == main.as_ref());
    let vs = read(&dir.join(".vscode/settings.json")); let mk = [".latexmkrc", "latexmkrc"].iter().map(|f| read(&dir.join(f))).find(|t| !t.is_empty()).unwrap_or_default();
    let source = if !vs.is_empty() { "VS Code" } else if dir.join(".texpadtmp").exists() { "Texpad" } else if !c.is_empty() && dir.join("latexmkrc").exists() { "Overleaf" } else { "" };
    let recipe = |e: &str| regex::Regex::new(&format!(r#"(?i)"latex-workshop\.latex\.recipe\.default"\s*:\s*"[^"]*{e}"#)).unwrap().is_match(&vs);
    let magic = mc.and_then(|m| re!(r"(?im)^\s*%\s*!\s*TEX\s+(?:TS-)?program\s*=\s*(\w+)").captures(&m.text)).map(|m| m[1].to_lowercase()).filter(|m| matches!(m.as_str(), "xelatex" | "lualatex" | "pdflatex"));
    // magic comment > VS Code recipe > .latexmkrc > packages that need XeLaTeX/LuaLaTeX
    let (engine, why) = if let Some(m) = &magic { (rc_tex::engine_name(m), "% !TEX program") }
        else if recipe("xelatex") || re!(r#"(?is)latex-workshop.*"name"\s*:\s*"[^"]*xelatex"#).is_match(&vs) && !vs.to_lowercase().contains("pdflatex") { ("xelatex", "VS Code recipe") }
        else if recipe("lualatex") { ("lualatex", "VS Code recipe") }
        else if re!(r"(?i)\$pdf_mode\s*=\s*5|xelatex").is_match(&mk) { ("xelatex", ".latexmkrc") }
        else if re!(r"(?i)\$pdf_mode\s*=\s*4|lualatex").is_match(&mk) { ("lualatex", ".latexmkrc") }
        else if mc.is_some() && c.iter().any(|x| x.code.contains("\\directlua") || re!(r"\\usepackage(\[[^\]]*\])?\{[^}]*\b(luacode|luatextra|lua-ul)\b").is_match(&x.code)) { ("lualatex", "uses Lua packages") }
        else if mc.is_some() && c.iter().any(|x| re!(r"\\usepackage(\[[^\]]*\])?\{[^}]*\b(fontspec|unicode-math|polyglossia|xeCJK|xltxtra)\b").is_match(&x.code)) { ("xelatex", "uses fontspec / unicode-math") }
        else { ("pdflatex", "default") };
    let root_junk = entries(dir).into_iter().filter(|(n, d)| !d && re!(r"(?i)\.(aux|log|out|toc|lof|lot|fls|fdb_latexmk|synctex\.gz|bbl|blg|bcf|run\.xml|nav|snm|xdv)$").is_match(n)).map(|e| e.0).collect();
    let out_dir = re!(r#""latex-workshop\.latex\.outDir"\s*:\s*"([^"]+)""#).captures(&vs).map_or(String::new(), |c| c[1].into());
    Analysis { mains: mains.iter().map(|x| x.rel.clone()).collect(), main, engine, why, source, root_junk, out_dir }
}
/// Main document and config for opening a folder; `None`: no LaTeX document in it. Writes nothing.
pub fn find_main(dir: &Path) -> Option<(String, Config)> {
    let stored = Config::read(dir); let main = stored.as_ref().and_then(|c| c.main()).filter(|m| dir.join(m).is_file());
    if let (Some(m), Some(c)) = (&main, &stored) && c.0.contains_key("engine") { return Some((m.clone(), c.clone())); }
    // the stored values win over the detected ones, but one of them alone does not hide the others
    let a = analyze_for(dir, main.as_deref()); let set = main.is_some(); let m = main.or(a.main)?; let mut c = Config::default();
    if a.engine != "pdflatex" { c.0.insert("engine".into(), a.engine.into()); } if !a.source.is_empty() && !set { c.0.insert("imported".into(), a.source.into()); }
    for (k, v) in stored.into_iter().flat_map(|s| s.0) { if k != "main" || set { c.0.insert(k, v); } }
    Some((m, c))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn proj(n: &str, l: &[(&str, &str)]) -> std::path::PathBuf { let d = crate::testdir(n); for (f, t) in l { let p = d.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); } d }
    #[test]
    fn stored_and_detected_values_together() {
        const X: &str = "\\documentclass{article}\\usepackage{fontspec}\\begin{document}x\\end{document}"; let e = |d: &Path| { let (m, c) = find_main(d).unwrap(); (m, c.0.get("engine").and_then(|e| e.as_str()).map(String::from)) }; let x = |m: &str, e: &str| (m.to_string(), Some(e.to_string()));
        let d = proj("an-both", &[("main.tex", DOC), ("x.tex", X)]); let put = |t: &str| std::fs::write(d.join(".cortex.json"), t).unwrap();
        put(r#"{"engine":"lualatex"}"#); assert_eq!(e(&d), x("main.tex", "lualatex"));                 // only the compiler was set
        put(r#"{"main":"x.tex"}"#); assert_eq!(e(&d), x("x.tex", "xelatex"));                          // only the main document was set
        put(r#"{"main":"x.tex","engine":"pdflatex"}"#); assert_eq!(e(&d), x("x.tex", "pdflatex"));
        put(r#"{"main":"main.tex"}"#);
    }
    const DOC: &str = "\\documentclass{article}\\begin{document}x\\end{document}";
    #[test]
    fn main_document() {
        let d = proj("an-main", &[("fig/plot.tex", "\\documentclass{standalone}\\begin{document}\\end{document}"), ("bericht.tex", "\\documentclass[a4paper]{article}\n\\begin{document}\n\\input{kapitel/a}\n\\end{document}"), ("kapitel/a.tex", "A"), ("notes.tex", "% \\documentclass{x}\n"), ("other.tex", DOC), ("a/b/c/deep.tex", DOC), ("build/main.tex", DOC), ("main.log", "")]);
        let a = analyze(&d); assert_eq!(a.main.as_deref(), Some("bericht.tex")); assert_eq!(a.mains, ["bericht.tex", "other.tex", "fig/plot.tex"]); assert_eq!((a.engine, a.why, a.source, a.root_junk.len()), ("pdflatex", "default", "", 1));
        let (m, c) = find_main(&d).unwrap(); assert_eq!(m, "bericht.tex"); assert!(c.0.is_empty() && !d.join(".cortex.json").exists());
        std::fs::write(d.join(".cortex.json"), r#"{"main":"other.tex","x":1}"#).unwrap(); assert_eq!(find_main(&d).unwrap().0, "other.tex");
        std::fs::write(d.join(".cortex.json"), r#"{"main":"gone.tex"}"#).unwrap(); assert_eq!(find_main(&d).unwrap().0, "bericht.tex");
        assert!(find_main(&proj("an-none", &[("a.tex", "x")])).is_none());
        let d = proj("an-root", &[("main.tex", DOC), ("tex/real.tex", DOC), ("tex/ch/a.tex", "% !TEX root = ../real.tex\nA")]); assert_eq!(analyze(&d).main.as_deref(), Some("tex/real.tex"));
    }
    #[test]
    fn compiler() {
        let e = |n: &str, l: &[(&str, &str)]| { let mut l = l.to_vec(); if !l.iter().any(|x| x.0 == "main.tex") { l.push(("main.tex", DOC)); } let a = analyze(&proj(n, &l)); (a.engine, a.why, a.source) };
        assert_eq!(e("e1", &[("main.tex", &format!("% !TeX program = lualatex\n{DOC}")), (".latexmkrc", "$pdf_mode = 5;")]), ("lualatex", "% !TEX program", ""));
        assert_eq!(e("e2", &[(".vscode/settings.json", r#"{"latex-workshop.latex.recipe.default": "latexmk (xelatex)"}"#)]), ("xelatex", "VS Code recipe", "VS Code"));
        assert_eq!(e("e3", &[("latexmkrc", "$pdf_mode = 4;")]), ("lualatex", ".latexmkrc", "Overleaf"));
        assert_eq!(e("e4", &[("pre.tex", "\\usepackage{amsmath, fontspec}")]), ("xelatex", "uses fontspec / unicode-math", ""));
        assert_eq!(e("e5", &[("pre.tex", "\\directlua{x}% \\usepackage{fontspec}")]), ("lualatex", "uses Lua packages", ""));
        assert_eq!(e("e6", &[("pre.tex", "% \\usepackage{fontspec}")]).0, "pdflatex");
    }
}
