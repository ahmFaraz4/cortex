//! Compiling LaTeX, reading its log, SyncTeX, tool check. No UI; everything that blocks says so.
//!
//! ```no_run
//! let mut c = rc_tex::Compiler::new(rc_core::Waker::none());        // one per open project (own worker thread)
//! c.compile(rc_tex::CompileRequest::new("/path/project", "main.tex"));  // save the files first; never blocks
//! for ev in c.poll() { match ev {                                    // at the start of each frame
//!     rc_tex::CompileEvent::Status(s) => { /* pill: s.state, s.text, s.tip */ }
//!     rc_tex::CompileEvent::Pdf(p) => { /* show p.data (complete PDF in memory; TeX may overwrite the file) */ }
//!     rc_tex::CompileEvent::Done(r) => { /* r.issues, r.raw, r.ms, r.rerun … */ }
//!     _ => {}
//! } }
//! ```
//! Build files are in `rc_core::paths::build_dir(project)`, outside the project: ask [`Job`] for the paths.
mod compile;
mod job;
mod log;
pub mod synctex;
mod tools;

pub use compile::{engine_name, CompileEvent, CompileRequest, CompileResult, Compiler, PdfReady, State, Status};
pub use job::{cite_numbers, Job};
pub use log::{first_error, is_fatal, line_marks, parse_log, sorted, Issue, Kind, LineMark, NO_ISSUES};
pub use tools::{check_tex, check_tools, tex_command, tex_path, Tool, Tools, NO_TEX, NO_TEX_BOLD};

/// Compiles a regular expression once.
macro_rules! re { ($s:expr) => {{ static R: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new($s).unwrap()); &*R }}; }
pub(crate) use re;

/// LaTeX source without comments (`\%` stays).
pub fn strip_comments(t: &str) -> String { re!(r"(?m)(^|[^\\\n])%.*$").replace_all(t, "$1").into_owned() }
/// Reads a build file; missing or broken bytes are no error.
pub(crate) fn read_lossy(p: &std::path::Path) -> String { std::fs::read(p).map(|b| String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())).unwrap_or_default() }
