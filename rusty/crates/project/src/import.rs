//! Importing projects: an Overleaf .zip or an existing folder. Blocks.
use crate::{analyze, ops, templates::iso_now, Analysis, Config};
use rc_core::paths;
use std::{io, path::{Path, PathBuf}};

/// Unpacks into a new folder `<zip name>` (`-2`, `-3` …) inside `parent` and returns the project folder. No entry can leave
/// that folder. A single top-level folder is used directly.
pub fn unpack_zip(zip: &Path, parent: &Path) -> Result<PathBuf, String> {
    let name: String = zip.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default().chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
    let name = match name.trim().trim_end_matches('.') { "" => "Overleaf-Projekt", n => n };
    let dir = std::iter::once(parent.join(name)).chain((2..).map(|n| parent.join(format!("{name}-{n}")))).find(|d| !d.exists()).unwrap();
    if let Err(e) = extract(zip, &dir) { let _ = std::fs::remove_dir_all(&dir); return Err(format!("Could not unpack the .zip: {e}")); }     // `dir` was created here
    let l: Vec<_> = analyze::entries(&dir).into_iter().filter(|(n, _)| !n.starts_with('.')).collect();
    Ok(match &l[..] { [(n, true)] => dir.join(n), _ => dir })
}
fn extract(zip: &Path, dir: &Path) -> io::Result<()> {
    let mut z = zip::ZipArchive::new(io::BufReader::new(std::fs::File::open(zip)?))?; std::fs::create_dir_all(dir)?;
    for i in 0..z.len() {
        let mut e = z.by_index(i)?; let n = e.name().replace('\\', "/"); if e.is_symlink() { continue; }
        let parts: Vec<String> = n.split('/').filter(|p| !p.is_empty() && *p != ".").map(|p| if cfg!(windows) { p.chars().map(|c| if "<>:\"|?*".contains(c) || c.is_control() { '_' } else { c }).collect::<String>().trim_end_matches([' ', '.']).to_string() } else { p.into() }).collect();
        if parts.is_empty() || n.starts_with('/') || n.split('/').any(|p| p == "..") || parts.iter().any(|p| p.is_empty() || p.contains(':') && cfg!(windows)) || parts[0] == "__MACOSX" { continue; }
        let to = dir.join(parts.join("/")); if e.is_dir() || n.ends_with('/') { std::fs::create_dir_all(&to)?; continue; }
        std::fs::create_dir_all(to.parent().unwrap())?; io::copy(&mut e, &mut std::fs::File::create(&to)?)?;
    }
    Ok(())
}
/// Message when [`Analysis::main`] is `None`.
pub fn no_document(dir: &Path) -> String { format!("No LaTeX document (\\documentclass … \\begin{{document}}) found in {}", paths::tilde(&paths::norm(dir))) }
/// `Import & open`: stores main document and compiler. `trash_junk` moves the old build files of the analysis to the bin.
/// Nothing else in the folder changes (build files are kept outside, so `.gitignore` needs no entry).
pub fn finish_import(dir: &Path, main: &str, engine: &str, source: &str, junk: &Analysis, trash_junk: bool) -> io::Result<Config> {
    let mut l = vec![("main", main.into()), ("engine", engine.into()), ("imported", if source.is_empty() { "folder" } else { source }.into())];
    if Config::read(dir).is_none_or(|c| c.get("created").is_none()) { l.push(("created", iso_now().into())); }
    let c = Config::update(dir, &l)?; if trash_junk { for f in &junk.root_junk { let _ = ops::to_bin(&dir.join(f)); } } Ok(c)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn zip(p: &Path, l: &[(&str, &str)]) { let mut z = zip::ZipWriter::new(std::fs::File::create(p).unwrap()); for (n, t) in l { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(t.as_bytes()).unwrap(); } z.finish().unwrap(); }
    #[test]
    fn zips() {
        let d = crate::testdir("zip"); let z = d.join("Mein Bericht.zip");
        zip(&z, &[("main.tex", "\\documentclass{a}\\begin{document}"), ("fig/ä b.txt", "x"), ("../evil.txt", "e"), ("/abs.txt", "e"), ("a/../../evil2.txt", "e"), ("..\\evil3.txt", "e")]);
        let p = unpack_zip(&z, &d).unwrap(); assert_eq!(p, d.join("Mein Bericht")); assert!(p.join("fig/ä b.txt").is_file()); assert_eq!(unpack_zip(&z, &d).unwrap(), d.join("Mein Bericht-2"));
        assert!(!["evil.txt", "evil2.txt", "evil3.txt"].iter().any(|n| d.join(n).exists()) && !Path::new("/abs.txt").exists()); assert_eq!(analyze::entries(&p).len(), 2);
        zip(&d.join("one.zip"), &[("Top/main.tex", "x"), ("__MACOSX/x", "")]); assert_eq!(unpack_zip(&d.join("one.zip"), &d).unwrap(), d.join("one/Top"));
        std::fs::write(d.join("bad.zip"), "no zip").unwrap(); assert!(unpack_zip(&d.join("bad.zip"), &d).unwrap_err().starts_with("Could not unpack the .zip: ")); assert!(!d.join("bad").exists());
        let a = analyze::analyze(&p); let c = finish_import(&p, "main.tex", a.engine, "Overleaf", &a, false).unwrap(); assert_eq!((c.engine(), c.get("imported")), (Some("pdflatex"), Some("Overleaf"))); assert!(c.get("created").is_some());
    }
}
