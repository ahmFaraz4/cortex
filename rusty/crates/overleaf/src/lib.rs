//! Overleaf: synchronisation through Git ([`Git`]), comments and tracked changes through the web session ([`Web`]), the
//! encrypted store for token and cookies, and the sign-in window ([`login`]). No UI except that window.
//!
//! All calls block; `rc_review_ui::Overleaf` runs them on worker threads.
pub mod cookies;
#[cfg(any(test, feature = "fake"))]
pub mod fake;
pub mod git;
pub mod login;
pub mod model;
pub mod store;
pub mod web;

pub use git::{parse_ref, Choice, Cloned, Conflict, ConflictKind, Git, Status, Synced, Versions};
pub use cookies::{Cookie, Jar};
pub use model::Review;
pub use store::{Secret, Token, TokenStore};
pub use web::{Fail, ThreadAction, Web};

/// `code` is stable (`offline`, `auth`, `busy` …), `message` is for the user, `detail` is technical (no secrets).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error { pub code: String, pub message: String, pub detail: String }
pub type Result<T> = std::result::Result<T, Error>;
impl Error {
    pub fn new(code: &str, detail: impl Into<String>) -> Self { Error { code: code.into(), message: message(code).into(), detail: detail.into() } }
    pub fn with(code: &str, message: impl Into<String>) -> Self { Error { code: code.into(), message: message.into(), detail: String::new() } }
}
impl From<std::io::Error> for Error { fn from(e: std::io::Error) -> Self { Error::new("unknown", e.to_string()) } }
impl std::fmt::Display for Error { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.message) } }
fn message(code: &str) -> &'static str { match code {
    "nogit" => "Git is not installed. Overleaf sync needs Git for Windows: https://git-scm.com/download/win – install it and restart rustyCortex.",
    "notoken" => "No Overleaf Git token is saved. Create one in Overleaf (Account settings → Git integration) and enter it in rustyCortex.",
    "auth" => "Overleaf rejected the Git token. It may be wrong, expired or revoked – create a new one in Overleaf (Account settings → Git integration).",
    "notfound" => "This Overleaf project was not found, or your account has no access to it. Check the project link and that the project is shared with you.",
    "offline" => "Overleaf cannot be reached. Check your internet connection – your local changes are safe and will be synced next time.",
    "timeout" => "Overleaf did not answer in time. Your local changes are safe – please try again.",
    "rejected" => "A colleague changed the project on Overleaf at the same moment. Please click Sync again.",
    "toolarge" => "Overleaf refused a file that is too large. Remove or shrink large files (Overleaf allows up to 50 MB per file) and sync again.",
    "exists" => "The target folder already exists and is not empty. Choose a new or empty folder.",
    "notlinked" => "This project is not connected to Overleaf.",
    "busy" => "A sync for this project is already running.",
    "unresolved" => "There are still unresolved conflicts. Resolve every file first or abort the sync.",
    "markers" => "This file still contains conflict markers (<<<<<<< ======= >>>>>>>). Remove them, save, and mark the file as resolved again.",
    "badref" => "This is not a valid Overleaf project link or ID. Paste the address from the browser (https://www.overleaf.com/project/…) or the Git link.",
    _ => "Git reported an error.",
} }

/// Appends to `~/RustyCortex/.state/overleaf.log` (commands and results, no content, no secrets); a new file at 1 MB.
pub fn log(line: &str) {
    use std::io::Write; static L: parking_lot::Mutex<()> = parking_lot::Mutex::new(()); let _g = L.lock();
    let f = rc_core::paths::state().join("overleaf.log"); let _ = std::fs::create_dir_all(f.parent().unwrap());
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 1_000_000) { let _ = std::fs::rename(&f, f.with_extension("log.old")); }
    if let Ok(mut h) = std::fs::OpenOptions::new().append(true).create(true).open(&f) { let _ = writeln!(h, "{} {}", jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%S.%3fZ"), line.replace('\n', " / ")); }
}
