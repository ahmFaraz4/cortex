//! Suggestion list: context, entries, accepting.
use crate::service::Doc;
use rc_text::Pos;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Cite, Ref, Acro, Env, End, Tex, Img, Pkg, Arg, Cmd, Word }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// shown text; the first occurrence (ignoring case) of `Completion::typed` in it is drawn bold in accent
    pub label: String,
    /// inserted text, `#` = caret (commands only)
    pub ins: String,
    /// muted text on the right
    pub desc: String,
    /// citation number column: `None` = no column for this entry ("" = empty column); if any entry has `Some`, all get the column
    pub num: Option<String>,
    /// already typed out exactly: Enter makes a normal new line instead of accepting
    pub exact: bool,
    pub(crate) more: bool, pub(crate) wrap: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Completion { pub kind: Kind, /// the text before the caret that an entry replaces
    pub typed: String, pub items: Vec<Item>, /// selected entry; change it with ↑ ↓
    pub sel: usize,
    /// true when this list continues `prev` with the same selected entry: keep the scroll position
    pub kept: bool }

/// Result of accepting: replace `from..to` by `text` as one undo step, then put the caret at `caret` (position after the edit).
/// `reopen`: ask `complete` again right away (`\ref{` → labels, figure → images); otherwise do not open the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Accept { pub from: Pos, pub to: Pos, pub text: String, pub caret: Pos, pub reopen: bool }

impl Completion {
    /// Bottom line of the list.
    pub fn hint(&self) -> &'static str { if self.kind == Kind::Word { "Tab accept · ↑↓ choose · Esc close" } else { "↵ or Tab accept · ↑↓ choose · Esc close" } }
    pub fn next(&mut self) { self.sel = (self.sel + 1) % self.items.len(); }
    pub fn prev(&mut self) { self.sel = (self.sel + self.items.len() - 1) % self.items.len(); }
    /// Does Enter accept the selected entry (else: close the list and insert a new line)?
    pub fn enter_accepts(&self) -> bool { self.kind != Kind::Word && !self.items.get(self.sel).is_some_and(|i| i.exact) }
    /// `tab`: spaces per indent level (2 or 4).
    pub fn accept(&self, i: usize, doc: Doc, tab: usize) -> Option<Accept> { let _ = (i, doc, tab); None }
}
/// Insert menu: an environment with its body template at the caret (`insertEnv`). `before`: the line up to the caret.
/// Returns (text, byte offset of the caret in it).
pub fn env_snippet(name: &str, before: &str, tab: usize) -> (String, usize) { let _ = (name, before, tab); Default::default() }
/// `\section{#}` → (text without `#`, caret offset; end if there is no `#`).
pub fn snippet(t: &str) -> (String, usize) { match t.find('#') { Some(i) => (t.replacen('#', "", 1), i), None => (t.into(), t.len()) } }
