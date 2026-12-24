//! Crash safety. Texts that differ from the disk are registered here; if the program dies, or a file cannot be saved while
//! closing, they go to `~/RustyCortex/.state/recovery` and are offered at the next start.
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::PathBuf};
use rc_text::Snapshot;

static OPEN: Mutex<BTreeMap<String, (String, Snapshot)>> = Mutex::new(BTreeMap::new());
/// `path`: absolute, `project`: its folder. Cheap: only shares the text.
pub fn unsaved(project: &str, path: &str, text: Snapshot) { OPEN.lock().insert(path.into(), (project.into(), text)); }
pub fn saved(path: &str) { OPEN.lock().remove(path); }
pub fn dir() -> PathBuf { rc_core::paths::state().join("recovery") }

#[derive(Clone, Debug, PartialEq)]
pub struct Lost { pub project: String, pub path: String, pub text: String, pub t: f64, pub file: PathBuf }
/// Writes one text to the recovery folder.
pub fn keep(project: &str, path: &str, text: &str) -> bool {
    let d = dir(); if std::fs::create_dir_all(&d).is_err() { return false; }
    let f = d.join(format!("{}.json", rc_core::util::hash(path)));
    std::fs::write(f, json!({"project": project, "path": path, "text": text, "t": rc_core::util::now_ms() as f64}).to_string()).is_ok()
}
/// Everything still registered; how many files.
pub fn keep_all() -> usize { let m = match OPEN.try_lock_for(std::time::Duration::from_millis(500)) { Some(m) => m.clone(), None => return 0 }; m.iter().filter(|(p, (d, t))| keep(d, p, &t.text())).count() }
/// Texts of the last crash that are not on the disk by now. Reads files: worker thread.
pub fn lost() -> Vec<Lost> {
    let mut v = vec![];
    for e in std::fs::read_dir(dir()).into_iter().flatten().flatten() {
        let Some(j) = std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let s = |k: &str| j[k].as_str().unwrap_or("").to_string();
        let l = Lost { project: s("project"), path: s("path"), text: s("text"), t: j["t"].as_f64().unwrap_or(0.0), file: e.path() };
        let disk = rc_core::fsio::read_text(l.path.as_ref()).ok().map(|t| rc_text::normalize(&t).0);
        if l.text.is_empty() || disk.as_deref() == Some(l.text.as_str()) { let _ = std::fs::remove_file(&l.file); } else { v.push(l); }
    }
    v.sort_by(|a, b| a.path.cmp(&b.path)); v
}
pub fn install() {
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        let n = keep_all(); let d = rc_core::paths::state(); let _ = std::fs::create_dir_all(&d);
        let f = d.join("crash.log"); if std::fs::metadata(&f).is_ok_and(|m| m.len() > 200_000) { let _ = std::fs::rename(&f, d.join("crash.old.log")); }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
            use std::io::Write;
            let _ = writeln!(f, "---- {} v{} thread {:?}, {n} unsaved file(s) kept\n{i}\n{}", rc_core::util::now_ms(), rc_core::VERSION, std::thread::current().name(), std::backtrace::Backtrace::force_capture());
        }
        old(i);
    }));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_and_finds_texts() {
        let h = std::env::temp_dir().join(format!("rc-crash-{}", std::process::id())); std::fs::create_dir_all(&h).unwrap();
        unsafe { std::env::set_var("RUSTYCORTEX_HOME", &h) };
        let (a, b) = (h.join("a.tex"), h.join("b.tex")); std::fs::write(&a, "old").unwrap(); std::fs::write(&b, "same").unwrap();
        let s = |p: &PathBuf| p.to_string_lossy().into_owned();
        let t = |t: &str| rc_text::Buffer::new(t).snapshot(); unsaved("p", &s(&a), t("new text")); unsaved("p", &s(&b), t("same")); unsaved("p", "gone", t("x")); saved("gone");
        assert_eq!(keep_all(), 2); let l = lost(); assert_eq!(l.len(), 1); assert_eq!((l[0].text.as_str(), l[0].path.clone()), ("new text", s(&a)));
        std::fs::remove_dir_all(&h).unwrap();
    }
}
