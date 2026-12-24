//! Where the files of one compile job are.
use crate::{re, read_lossy};
use rc_core::{paths, util};
use std::{collections::HashMap, path::{Path, PathBuf}};

/// One main document of a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job { /// project folder
    pub project: PathBuf, /// main document, relative to the project, `/`
    pub main: String }
impl Job {
    pub fn new(project: impl Into<PathBuf>, main: &str) -> Self { Job { project: project.into(), main: main.replace('\\', "/") } }
    /// Folder of the main document relative to the project ("" at the top).
    pub fn main_dir(&self) -> &str { util::dir_of(&self.main) }
    pub fn main_base(&self) -> &str { util::base_name(&self.main) }
    /// TeX's job name.
    pub fn name(&self) -> &str { let b = self.main_base(); b.strip_suffix(".tex").unwrap_or(b) }
    /// TeX runs here: the folder of the main document.
    pub fn cwd(&self) -> PathBuf { if self.main_dir().is_empty() { self.project.clone() } else { self.project.join(self.main_dir()) } }
    /// Output folder, outside the project. A main document in a subfolder gets its own folder inside `build_dir(project)`,
    /// because the build files mirror the folder tree seen from the main document.
    pub fn build_dir(&self) -> PathBuf {
        let b = paths::build_dir(&self.project);
        if self.main_dir().is_empty() { b } else { b.join(format!("_{}", self.main_dir().replace('/', "_"))) }
    }
    /// `<build>/<job><ext>`, e.g. `file(".aux")`.
    pub fn file(&self, ext: &str) -> PathBuf { self.build_dir().join(format!("{}{ext}", self.name())) }
    pub fn pdf(&self) -> PathBuf { self.file(".pdf") }
    pub fn log(&self) -> PathBuf { self.file(".log") }
    /// A path as TeX or SyncTeX writes it → path relative to the project. Files elsewhere (TeX tree, build folder) stay absolute.
    pub fn rel_file(&self, f: &str) -> String {
        let f = f.replace('\\', "/"); let d = paths::norm(&self.project);
        let absolute = f.starts_with('/') || f.as_bytes().get(1) == Some(&b':');
        if let Some(r) = strip_dir(&f, &d) { return clean(r); }
        if absolute { return f.replace("/./", "/"); }
        clean(&util::join_rel(self.main_dir(), &f))
    }
}
/// `f` relative to the folder `d` (Windows: ignoring case).
pub(crate) fn strip_dir<'a>(f: &'a str, d: &str) -> Option<&'a str> {
    let head = f.get(..d.len())?; let rest = f[d.len()..].strip_prefix('/').or_else(|| d.ends_with('/').then_some(&f[d.len()..]))?;
    (head == d || cfg!(windows) && head.to_lowercase() == d.to_lowercase()).then_some(rest)
}
/// Resolves `.` and `..` of a relative path; one that leaves the project keeps its leading `..`.
pub(crate) fn clean(p: &str) -> String {
    let mut o: Vec<&str> = vec![];
    for s in p.split('/') { match s { "" | "." => {} ".." if o.last().is_some_and(|x| *x != "..") => { o.pop(); } s => o.push(s) } }
    o.join("/")
}
pub(crate) fn slash(p: &Path) -> String { p.to_string_lossy().replace('\\', "/") }

/// Numbers shown for `\cite` keys, from the last build (`loadCiteNums`). Empty for author–year styles. Reads files.
pub fn cite_numbers(job: &Job, main_text: &str) -> HashMap<String, u32> {
    let mut m: HashMap<String, u32> = HashMap::new();
    let opt = re!(r"\\usepackage\[([^\]]*)\]\{biblatex\}").captures(main_text).map_or("", |c| c.get(1).unwrap().as_str());
    let style = re!(r"(?:^|,)\s*(?:bib)?style\s*=\s*([^,\s]+)").captures(opt).map_or("", |c| c.get(1).unwrap().as_str());
    if re!(r"(?i)authoryear|authortitle|alphabetic|verbose|apa|chicago|mla|reading|draft|debug|nature-?a").is_match(style) { return m; }
    let bbl = read_lossy(&job.file(".bbl"));
    let mut count = |m: &mut HashMap<String, u32>, it: &mut dyn Iterator<Item = String>| { let mut n = 0; for k in it { m.entry(k).or_insert_with(|| { n += 1; n }); } };
    if let Some(dl) = re!(r"(?s)\\datalist\[entry\]\{[^}]*\}(.*?)\\enddatalist").captures(&bbl) {
        count(&mut m, &mut re!(r"\\entry\{([^}]+)\}").captures_iter(&dl[1]).map(|c| c[1].to_string()));
    } else {
        for c in re!(r"\\bibcite\{([^}]+)\}\{\{?(\d+)\}?").captures_iter(&read_lossy(&job.file(".aux"))) { if let Ok(n) = c[2].parse() { m.insert(c[1].into(), n); } }
        if m.is_empty() { count(&mut m, &mut re!(r"\\bibitem(?:\[[^\]]*\])?\{([^}]+)\}").captures_iter(&bbl).map(|c| c[1].to_string())); }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_of_a_job() {
        let j = Job::new("/p/My Thesis", "tex/main.tex");
        assert_eq!((j.main_dir(), j.main_base(), j.name()), ("tex", "main.tex", "main"));
        assert!(j.build_dir().starts_with(paths::build_dir(Path::new("/p/My Thesis"))) && j.build_dir().ends_with("_tex"));
        assert_eq!(j.rel_file("./a/b.tex"), "tex/a/b.tex");
        assert_eq!(j.rel_file("../chapters/b.tex"), "chapters/b.tex");
        assert_eq!(j.rel_file("/p/My Thesis/./chapters/b.tex"), "chapters/b.tex");
        assert_eq!(j.rel_file("/usr/x.sty"), "/usr/x.sty");
        assert_eq!(j.rel_file("C:\\tl\\x.sty"), "C:/tl/x.sty");
        assert_eq!(Job::new("/p", "main.tex").rel_file(".\\chapters\\b.tex"), "chapters/b.tex");
        assert_eq!(strip_dir("/päx/a", "/pä"), None);
    }
}
