//! Where rustyCortex keeps its data. It never writes to `~/Cortex` (the Electron app's folder).
use std::path::{Path, PathBuf};

/// The user's home folder. `RUSTYCORTEX_HOME` replaces it for tests.
pub fn home() -> PathBuf {
    let var = |k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("RUSTYCORTEX_HOME").or_else(|| var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })).unwrap_or_else(|| PathBuf::from("."))
}
/// Own data folder: settings, dictionary, templates, build files, state.
pub fn data() -> PathBuf { home().join("RustyCortex") }
/// Internal state (window position, tokens, logs).
pub fn state() -> PathBuf { data().join(".state") }
/// Data folder of the Electron app. READ ONLY, used once to import settings, dictionary and templates.
pub fn old_data() -> PathBuf { home().join("Cortex") }
/// Templates (`Vorlagen`), user-editable.
pub fn templates() -> PathBuf { data().join("Vorlagen") }

/// Build files of a project live outside of it (`~/RustyCortex/build/<name>-<hash>`), so they can never clash with the
/// `build/` folder of the Electron app and never reach git or Overleaf.
pub fn build_dir(project: &Path) -> PathBuf {
    let full = norm(project);
    let key = if cfg!(windows) { full.to_lowercase() } else { full.clone() };
    let name: String = full.rsplit('/').next().unwrap_or("project").chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(40).collect();
    data().join("build").join(format!("{name}-{}", crate::util::hash(&key)))
}
/// Forward slashes, no trailing slash. This is how paths are stored in settings and shown.
pub fn norm(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let t = s.trim_end_matches('/');
    if t.is_empty() { "/".into() } else if t.ends_with(':') { format!("{t}/") } else { t.into() }
}
/// `~/x` → absolute path.
pub fn expand(p: &str) -> PathBuf {
    if p == "~" { return home(); }
    match p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) { Some(r) => home().join(r), None => PathBuf::from(p) }
}
/// Absolute path → `~/x` for display.
pub fn tilde(p: &str) -> String {
    let h = norm(&home());
    let p = p.replace('\\', "/");
    match p.strip_prefix(&h) { Some(r) if r.is_empty() || r.starts_with('/') => format!("~{r}"), _ => p }
}
/// Are two paths the same folder? (Windows ignores case.)
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (norm(Path::new(a)), norm(Path::new(b)));
    if cfg!(windows) { a.eq_ignore_ascii_case(&b) || a.to_lowercase() == b.to_lowercase() } else { a == b }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn build_dir_is_outside_the_project() {
        let p = Path::new("/tmp/My Project");
        let b = build_dir(p);
        assert!(!b.starts_with(p) && b.starts_with(data()));
        assert_ne!(build_dir(Path::new("/a/x")), build_dir(Path::new("/b/x")));
    }
    #[test]
    fn norm_paths() {
        assert_eq!(norm(Path::new("C:\\a\\b\\")), "C:/a/b");
        assert_eq!(norm(Path::new("C:/")), "C:/");
        assert_eq!(norm(Path::new("/")), "/");
    }
}
