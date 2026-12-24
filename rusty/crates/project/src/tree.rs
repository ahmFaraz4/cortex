//! The file tree of a project.
use rc_core::util;
use std::{cmp::Ordering, path::Path};
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node { pub name: String, /// path relative to the project, `/`
    pub rel: String, pub dir: bool, pub kids: Vec<Node> }

/// Reads the tree: folders first, natural order, 7 levels. Hidden: dot files, LaTeX by-products, and the `build` folder of
/// the old app at the top unless `show_build`.
pub fn read_tree(project: &Path, show_build: bool) -> Vec<Node> { level(project, "", 0, show_build) }
fn level(dir: &Path, rel: &str, depth: usize, show_build: bool) -> Vec<Node> {
    let mut out = vec![]; let in_build = rel == "build" || rel.starts_with("build/");
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned(); let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        if name.starts_with('.') || rel.is_empty() && name == "build" && !show_build || !is_dir && !in_build && util::is_hidden_aux(&name) { continue; }
        let r = util::join_rel(rel, &name);
        out.push(Node { kids: if is_dir && depth < 6 { level(&e.path(), &r, depth + 1, show_build) } else { vec![] }, name, rel: r, dir: is_dir });
    }
    out.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| natural_cmp(&a.name, &b.name))); out
}
/// Files the project index and the watcher read: `.tex .bib .sty .cls` outside `build`.
pub fn project_texts(tree: &[Node]) -> Vec<String> {
    let mut v = vec![]; fn go(l: &[Node], v: &mut Vec<String>) { for n in l { if n.dir { if n.rel != "build" { go(&n.kids, v); } } else if matches!(util::ext_of(&n.name).as_str(), "tex" | "bib" | "sty" | "cls") { v.push(n.rel.clone()); } } }
    go(tree, &mut v); v
}
/// Like `localeCompare(…, {numeric: true})`: "Kapitel 2" before "kapitel 10", "ä" next to "a".
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let key = |s: &str| s.nfd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).flat_map(char::to_lowercase).collect::<Vec<char>>();
    let (x, y) = (key(a), key(b)); let (mut i, mut j) = (0, 0);
    let class = |c: char| if c.is_alphabetic() { 2 } else if c.is_numeric() { 1 } else { 0 };          // punctuation, digits, letters
    while i < x.len() && j < y.len() {
        if x[i].is_ascii_digit() && y[j].is_ascii_digit() {
            let run = |v: &[char], k: &mut usize| { while *k < v.len() && v[*k] == '0' { *k += 1; } let s = *k; while *k < v.len() && v[*k].is_ascii_digit() { *k += 1; } v[s..*k].to_vec() };
            let (m, n) = (run(&x, &mut i), run(&y, &mut j)); match m.len().cmp(&n.len()).then_with(|| m.cmp(&n)) { Ordering::Equal => {} o => return o }
        } else { match class(x[i]).cmp(&class(y[j])).then_with(|| x[i].cmp(&y[j])) { Ordering::Equal => { i += 1; j += 1; } o => return o } }
    }
    (x.len() - i).cmp(&(y.len() - j)).then_with(|| b.cmp(a))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order_and_hidden_files() {
        let d = crate::testdir("tree");
        for f in ["main.tex", "main.aux", "main.synctex.gz", ".hidden", "b10.tex", "B2.tex", "übung.tex", "zz.tex", "build/main.pdf", "sub/build/x.tex", "sub/x.log", "fig/a.png", "1/2/3/4/5/6/7/8/x.tex"] { let p = d.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, "").unwrap(); }
        let t = read_tree(&d, false); let n: Vec<_> = t.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(n, ["1", "fig", "sub", "B2.tex", "b10.tex", "main.tex", "übung.tex", "zz.tex"]); assert_eq!(t[2].kids[0].kids[0].rel, "sub/build/x.tex"); assert_eq!(t[2].kids.len(), 1);
        assert!(!project_texts(&t).iter().any(|r| r.contains('8')));
        assert!(read_tree(&d, true).iter().any(|n| n.rel == "build" && n.kids[0].name == "main.pdf"));
    }
}
