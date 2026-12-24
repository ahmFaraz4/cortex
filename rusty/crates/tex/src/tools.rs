//! Finding TeX: the PATH for all TeX programs and the tool check.
use rc_core::proc::Cmd;
use std::{ffi::OsString, path::PathBuf, sync::LazyLock, time::Duration};

/// Banner in the PDF pane when TeX is missing: bold part and the rest.
pub const NO_TEX_BOLD: &str = "No TeX installation found.";
pub const NO_TEX: &str = if cfg!(target_os = "macos") { "Install MacTeX (or set the TeX bin folder in Settings), then recompile." } else { "Install MiKTeX or TeX Live (or set the TeX bin folder in Settings), then recompile." };

/// Usual TeX folders that are not in PATH, appended so that the PATH order still wins. On Windows only when PATH has no
/// pdflatex at all: installers rewrite PATH, or the app started before TeX was installed. Not cached while nothing is found.
fn extra() -> Vec<PathBuf> {
    static FOUND: LazyLock<parking_lot::Mutex<Vec<PathBuf>>> = LazyLock::new(Default::default);
    let mut f = FOUND.lock(); if !f.is_empty() { return f.clone(); }
    if !cfg!(windows) { *f = ["/Library/TeX/texbin", "/usr/texbin", "/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from).to_vec(); return f.clone(); }
    if rc_core::proc::which("pdflatex").is_some() { return vec![]; }
    let mut cand = vec![];
    let mut years: Vec<String> = std::fs::read_dir("C:\\texlive").map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit())).collect()).unwrap_or_default();
    years.sort(); years.reverse();
    for y in years { for b in ["windows", "win64", "win32"] { cand.push(PathBuf::from("C:\\texlive").join(&y).join("bin").join(b)); } }
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    for base in [var("LOCALAPPDATA").map(|p| p.join("Programs")), Some(var("ProgramFiles").unwrap_or_else(|| "C:\\Program Files".into()))].into_iter().flatten() { cand.push(base.join("MiKTeX").join("miktex").join("bin").join("x64")); }
    *f = cand.into_iter().filter(|d| d.join("pdflatex.exe").is_file()).take(1).collect(); f.clone()
}
/// PATH for TeX programs: the folder from Settings first, then PATH, then the usual TeX folders.
pub fn tex_path(texbin: &str) -> OsString {
    let cur = std::env::var_os("PATH").unwrap_or_default();
    let mut v: Vec<PathBuf> = vec![]; if !texbin.trim().is_empty() { v.push(rc_core::paths::expand(texbin.trim())); }
    v.extend(std::env::split_paths(&cur)); v.extend(extra());
    std::env::join_paths(v).unwrap_or(cur)
}
/// A command that finds TeX programs (180 s limit unless changed).
pub fn tex_command(program: &str, texbin: &str) -> Cmd { Cmd::new(program).env("PATH", tex_path(texbin)) }

#[derive(Clone, Debug, PartialEq)]
pub struct Tool { pub name: &'static str, pub note: &'static str, pub ok: bool, /// first line of its output
    pub info: String }
#[derive(Clone, Debug, PartialEq)]
pub struct Tools { pub list: Vec<Tool> }
impl Tools {
    pub fn tex_ok(&self) -> bool { self.list.first().is_some_and(|t| t.ok) }
    /// The lines shown in Settings: `✓ pdflatex  pdfTeX 3.14…`.
    pub fn text(&self) -> String { self.list.iter().map(|t| format!("{} {}{}  {}\n", if t.ok { "✓" } else { "✗" }, t.name, t.note, if t.ok { &t.info } else { "not found" })).collect() }
}
fn check(cmd: &(&'static str, &str, &'static str), texbin: &str) -> Tool {
    let r = tex_command(cmd.0, texbin).arg(cmd.1).timeout(Duration::from_secs(20)).run();
    let info: String = r.out.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(90).collect();
    Tool { name: cmd.0, note: cmd.2, ok: r.code == 0 || cmd.0 == "synctex" && r.code != -1 && r.out.to_lowercase().contains("synctex"), info }
}
const TOOLS: [(&str, &str, &str); 5] = [("pdflatex", "--version", ""), ("kpsewhich", "mylatexformat.ltx", " (mylatexformat)"), ("biber", "--version", ""), ("latexmk", "-v", ""), ("synctex", "help", "")];
/// Is there a TeX installation? For the banner at the start. Blocks up to 20 s.
pub fn check_tex(texbin: &str) -> bool { check(&TOOLS[0], texbin).ok }
/// All tools, for Settings. Blocks (at most 20 s, they are asked at the same time).
pub fn check_tools(texbin: &str) -> Tools {
    std::thread::scope(|s| { let h: Vec<_> = TOOLS.iter().map(|c| s.spawn(move || check(c, texbin))).collect(); Tools { list: h.into_iter().map(|h| h.join().unwrap()).collect() } })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_folder_first() { let p = tex_path("/my/tex"); assert_eq!(std::env::split_paths(&p).next().unwrap(), PathBuf::from("/my/tex")); }
    #[test]
    fn tools_here() {
        let t = check_tools(""); println!("{}", t.text()); assert_eq!(t.list.len(), 5);
        if t.tex_ok() { assert!(t.text().starts_with("✓ pdflatex  ") && t.text().contains("kpsewhich (mylatexformat)")); } else { println!("skipped: no pdflatex"); }
        assert_eq!(t.tex_ok(), check_tex(""));
    }
}
