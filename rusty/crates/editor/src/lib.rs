//! The editor pane: `EditorView::ui` draws one `rc_text::Buffer` and handles its keys and mouse. One view per open file (it
//! keeps scroll position and folds); the text, selection and undo history live in the buffer.
//!
//! ```ignore
//! for a in view.ui(ui, &mut buf, &mut EditorCx::new(&settings)) { match a { EditorAction::Changed => …, … } }
//! ```
mod cards;
mod draw;
pub mod edit;
mod find;
mod hover;
mod mouse;
mod model;
mod popup;
mod view;
pub mod wrap;

pub use find::FindBar;
pub use view::{EditorView, Geo};

use rc_core::Settings;
use rc_lang::{grammar::GrItem, Lang, Previews};
use rc_text::{marks::Marks, Pos};
use std::{collections::BTreeMap, ops::Range};

/// What the last compile said about a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Issue { /// only the number is coloured
    pub warn: bool, /// (message, lines of the log around it), shown when the mouse rests on a red line
    pub msgs: Vec<(String, String)> }
/// 0-based line → issue
pub type Issues = BTreeMap<usize, Issue>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewKind { Comment, Ins, Del }
/// An Overleaf comment or tracked change, for the text as it was before this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewMark { pub id: String, pub kind: ReviewKind, pub a: Pos, pub b: Pos, /// removed or added text, or the comment's text
    pub text: String, pub selected: bool, pub author: String, pub color: egui::Color32,
    /// "22/12/2026", "20 h ago · inserted"
    pub when: String, /// muted last line of the card: "1 reply", "Your suggestion · …"
    pub note: String }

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
    /// Find bar of this pane, drawn above the text while it is open.
    pub find: Option<&'a mut FindBar>,
    /// While a sync runs: no edits, moving the caret works.
    pub read_only: bool,
}
impl<'a> EditorCx<'a> { pub fn new(settings: &'a Settings) -> Self { EditorCx { settings, file: "", lang: None, previews: None, issues: None, ext: None, review: &[], grammar: None, find: None, read_only: false } } }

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
    /// "Show in Review panel" on the card of a comment or tracked change.
    Review(String),
}

/// Entries of the editor menu that depend on the caret (`EditorView::menu`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuInfo {
    /// index in `EditorCx::grammar`; label "→ …" and the reason. Run `EditorView::apply_grammar`, or remove it from the list to ignore it
    pub grammar: Option<(usize, String, String)>,
    /// known word with wrong capitals: bytes in the line, word, corrected form
    pub case: Option<(Range<usize>, String, String)>,
    /// unknown word: bytes in the line, word, suggestions (none: "No spelling suggestions")
    pub unknown: Option<(Range<usize>, String, Vec<String>)>,
    pub selection: bool, pub foldable: bool, pub folded: bool,
}
/// Clickable hint in the footer about the place of the caret; a click runs [`EditorView::apply_hint`].
#[derive(Clone, Debug, PartialEq)]
pub enum Hint { Grammar(usize), Case(Range<usize>, String), Unknown(String) }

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
