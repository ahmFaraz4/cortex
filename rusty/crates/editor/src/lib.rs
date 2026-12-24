//! The editor pane: `EditorView::ui` draws one `rc_text::Buffer` and handles its keys and mouse. One view per open file (it
//! keeps scroll position and folds); the text, selection and undo history live in the buffer.
//!
//! ```ignore
//! for a in view.ui(ui, &mut buf, &mut EditorCx::new(&settings)) { match a { EditorAction::Changed => …, … } }
//! ```
pub mod edit;
mod draw;
mod mouse;
mod model;
mod view;
pub mod wrap;

pub use view::{EditorView, Geo};

use rc_core::Settings;
use rc_lang::{grammar::GrItem, Lang, Previews};
use rc_text::{marks::Marks, Pos};
use std::{collections::BTreeMap, ops::Range};

/// What the last compile said about a line: message(s) with the lines of the log around them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Issue { /// only the number is coloured
    pub warn: bool, pub text: String, pub log: String }
/// 0-based line → issue
pub type Issues = BTreeMap<usize, Issue>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewKind { Comment, Ins, Del }
/// An Overleaf comment or tracked change, for the text as it was before this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewMark { pub id: String, pub kind: ReviewKind, pub a: Pos, pub b: Pos, /// removed text, or the comment's text
    pub text: String, pub selected: bool, pub author: String, pub color: egui::Color32, pub when: String }

/// Everything the view needs besides the text, borrowed for one frame.
pub struct EditorCx<'a> {
    pub settings: &'a Settings,
    /// Name of the file inside the project (citations and pictures are looked up from it).
    pub file: &'a str,
    pub lang: Option<&'a Lang>, pub previews: Option<&'a Previews>,
    pub issues: Option<&'a Issues>,
    /// Places changed by another program, until clicked.
    pub ext: Option<&'a mut Marks>,
    pub review: &'a [ReviewMark],
    pub grammar: Option<&'a mut Vec<GrItem>>,
    /// While a sync runs: no edits, moving the caret works.
    pub read_only: bool,
}
impl<'a> EditorCx<'a> { pub fn new(settings: &'a Settings) -> Self { EditorCx { settings, file: "", lang: None, previews: None, issues: None, ext: None, review: &[], grammar: None, read_only: false } } }

/// What the app has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum EditorAction {
    /// The user changed the text.
    Changed,
    /// Right-click (the caret is already set): open the editor menu here. Its entries come from `EditorView::menu`.
    ContextMenu(egui::Pos2),
    Toast(String),
    /// Add to the user dictionary.
    AddWord(String),
    /// Text for the footer's autocorrect info (green); empty = clear.
    AutoInfo(String),
    /// Click on a comment or tracked change.
    Review(String),
}

/// Commands of menus and the toolbar, see [`EditorView::run`].
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Undo, Redo, Cut, Copy, Paste(String), SelectAll,
    /// `\textbf{` … `}` around the selection, or empty with the caret inside
    Wrap(String, String),
    /// environment template of the completion list
    InsertEnv(String),
    /// `#` marks the caret; `true`: open the suggestions afterwards
    Insert(String, bool),
    ToggleComment, FoldAll, UnfoldAll,
    /// bytes of the caret's line → text (spelling, capitalisation)
    ReplaceWord(Range<usize>, String),
}
