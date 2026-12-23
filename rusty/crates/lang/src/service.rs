//! `Lang`: the shared state behind all synchronous questions of the editor.
use crate::{complete::Completion, dict::DictLang, hover::HoverTarget, index::{Project, ProjectIndex, ScanInput}, spell::{Correction, SpellSpan, WordHint}};
use rc_core::{Settings, Waker};
use rc_text::Pos;
use std::sync::Arc;

/// The open text and the caret: `Doc { lines: buf.lines(), caret: buf.sel.head }`.
#[derive(Clone, Copy, Debug)]
pub struct Doc<'a> { pub lines: &'a [Arc<str>], pub caret: Pos }

/// Handle to the language service; clones share the same state.
#[derive(Clone)]
pub struct Lang(Arc<()>);
impl Lang {
    /// Starts loading the user dictionary (`~/RustyCortex/dictionary.txt`, on the first start a copy of `~/Cortex/dictionary.txt`)
    /// and the German word lists on threads. `waker` is called when something new is ready.
    pub fn new(waker: Waker) -> Self { let _ = waker; Lang(Arc::new(())) }
    /// Takes over `ac`, `words`, `autocorrect`, `nouns`, `spell`, `dict_lang`. Call it at the start and after every settings change.
    pub fn set_options(&self, s: &Settings) { let _ = s; }
    /// Changes whenever `spell_line` may answer differently (dictionary loaded, word added, index renewed, settings).
    pub fn rev(&self) -> u64 { 0 }
    pub fn dict_lang(&self) -> Option<DictLang> { None }
    /// The word lists are loaded.
    pub fn ready(&self) -> bool { false }
    /// Footer chip: ("Deutsch · Autocorrect on", tooltip)
    pub fn chip(&self) -> (String, &'static str) { (String::new(), "") }

    // user dictionary
    pub fn user_words(&self) -> Vec<String> { vec![] }
    pub fn add_user_word(&self, w: &str) { let _ = w; }
    pub fn remove_user_word(&self, w: &str) { let _ = w; }

    // project
    /// Reads and indexes the project on a thread, then loads the fitting dictionary and the citation numbers. Call it 1.2 s after
    /// the last edit, after opening a project and after Settings. A newer call wins over a running one.
    pub fn scan(&self, input: ScanInput) { let _ = input; }
    /// For tests and for callers that scan themselves (`ProjectIndex::scan`).
    pub fn set_index(&self, ix: ProjectIndex) { let _ = ix; }
    pub fn index(&self) -> Arc<ProjectIndex> { Default::default() }
    pub fn close_project(&self) {}
    /// After a compile: reads the citation numbers from the build folder again (thread).
    pub fn build_finished(&self) {}
    pub fn project(&self) -> Project { Default::default() }
    /// Path to write into `\includegraphics{…}` for a project file: relative to the main file, shortened by `\graphicspath`.
    pub fn gfx_ref(&self, rel: &str) -> String { rel.into() }

    // spelling
    /// Words of the line to underline. `math`: state at the start of the line; `caret`: byte column if the caret is in this line
    /// (its word is left out). Empty when the setting is off or the dictionary is not loaded.
    pub fn spell_line(&self, line: &str, math: bool, caret: Option<usize>) -> Vec<SpellSpan> { let _ = (line, math, caret); vec![] }
    /// Misspelled or wrongly capitalised word at a byte column (footer hint and right-click menu).
    pub fn word_hint(&self, line: &str, col: usize) -> Option<WordHint> { let _ = (line, col); None }
    /// Up to 5 suggestions for an unknown word.
    pub fn suggestions(&self, word: &str) -> Vec<String> { let _ = word; vec![] }
    pub fn known(&self, word: &str) -> bool { let _ = word; true }
    /// Call it before Space, Enter or `. , ; : ! ? )` is inserted at `col` (no selection, no Ctrl/Alt).
    pub fn autocorrect(&self, line: &str, col: usize) -> Option<Correction> { let _ = (line, col); None }

    // suggestions
    /// The suggestion list for the caret, or None if nothing fits. `force`: Ctrl+Space (words from 1 letter). Pass the list that is
    /// open as `prev`: the same typed text keeps the picked entry.
    pub fn complete(&self, doc: Doc, force: bool, prev: Option<&Completion>) -> Option<Completion> { let _ = (doc, force, prev); None }

    // previews
    /// What is under the mouse. `text`: the whole text, `pos`: byte offset.
    pub fn hover_target(&self, text: &str, pos: usize) -> Option<HoverTarget> { let _ = (text, pos); None }
}
