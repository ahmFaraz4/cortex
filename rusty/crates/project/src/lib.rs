//! Projects on disk, without UI: open text files with safe saving and merging of outside changes ([`Docs`]), project config,
//! file tree, file operations, templates, import, project list.
//!
//! * UI thread, never blocks: [`Docs`], and the functions on `Settings` in [`home`] that say so.
//! * Everything else reads or writes files: call it through `rc_core::Jobs`.
//!
//! ```no_run
//! let mut docs = rc_project::Docs::new("/path/project", rc_core::Waker::none());
//! docs.open("main.tex");
//! for n in docs.poll() { if let Some(t) = n.toast("Another program") { println!("{t}"); } }   // each frame
//! docs.save_all();                                                                            // 250 ms after the last key
//! if docs.settled() { /* everything is on disk: compile, close, move files … */ }
//! ```
pub mod analyze;
mod config;
mod docs;
mod files;
pub mod home;
pub mod import;
pub mod ops;
pub mod templates;
mod tree;

pub use analyze::{analyze, find_main, Analysis};
pub use config::Config;
pub use docs::{Doc, DocNote, Docs};
pub use files::{decode, encode, Enc, FileEvent, Files, Loaded, ProjectFiles, SaveResult};
pub use tree::{natural_cmp, project_texts, read_tree, Node};

/// Compiles a regular expression once.
macro_rules! re { ($s:expr) => {{ static R: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new($s).unwrap()); &*R }}; }
pub(crate) use re;
/// Is `k` the path `dir` or inside of it?
pub(crate) fn under(k: &str, dir: &str) -> bool { k == dir || k.strip_prefix(dir).is_some_and(|r| r.starts_with('/')) }

/// Fresh folder for a test.
#[cfg(test)]
pub(crate) fn testdir(n: &str) -> std::path::PathBuf { let d = std::env::temp_dir().join(format!("rc-project-{}", std::process::id())).join(n); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
