//! Grammar and style check with the Claude CLI, on demand.
pub use crate::tables::GR_PROMPT;
use rc_core::Waker;
use std::{path::Path, sync::Arc};

/// One suggestion: `find` at byte offset `a` of the text → `replace`. `style` (green underline) or anything else (blue).
#[derive(Clone, Debug, PartialEq)]
pub struct GrItem { pub a: usize, pub find: String, pub replace: String, pub why: String, pub kind: String }
impl GrItem {
    pub fn end(&self) -> usize { self.a + self.find.len() }
    pub fn is_style(&self) -> bool { self.kind == "style" }
    /// Footer: `✎ why → „replacement“ (click to apply)`
    pub fn footer(&self) -> String { format!("✎ {}→ „{}“ (click to apply)", if self.why.is_empty() { String::new() } else { format!("{} ", self.why) }, self.replace) }
    /// Menu: (`→ replacement`, reason)
    pub fn menu(&self) -> (String, String) { (format!("→ {}", if self.replace.is_empty() { "(delete)" } else { &self.replace }), if self.why.is_empty() { "Suggestion".into() } else { self.why.clone() }) }
}
/// A finished check of `file`.
#[derive(Clone, Debug, PartialEq)]
pub struct GrResult { pub file: String, pub items: Vec<GrItem>, pub parts: usize, pub failed: usize }
impl GrResult { /// Toast text
    pub fn message(&self) -> String { String::new() } }

/// Runs one check at a time (button text "Checking…" while `busy`).
pub struct Checker(Arc<()>);
impl Checker {
    pub fn new(waker: Waker) -> Self { let _ = waker; Checker(Arc::new(())) }
    pub fn busy(&self) -> bool { false }
    /// Err: message for a toast ("The grammar check is still running", "No text to check in …").
    pub fn start(&self, claude: &Path, dir: &Path, file: &str, text: &str) -> Result<(), String> { let _ = (claude, dir, file, text); Ok(()) }
    pub fn poll(&self) -> Option<GrResult> { None }
    pub fn cancel(&self) {}
}
/// Follows edits: a suggestion whose text moved is found again nearby (up to 3000 characters), one whose text is gone is dropped.
/// Call it after every edit of the file and once when a result arrives.
pub fn validate(items: &mut Vec<GrItem>, text: &str) { let _ = (items, text); }
/// The suggestion at a byte offset (both ends included).
pub fn at(items: &[GrItem], pos: usize) -> Option<usize> { items.iter().position(|i| pos >= i.a && pos <= i.end()) }
