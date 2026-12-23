//! Which words are known, underlines of one line, corrections.
use std::ops::Range;

/// A word to underline (bytes of the line).
#[derive(Clone, Debug, PartialEq)]
pub struct SpellSpan { pub range: Range<usize>, /// false: unknown word (error colour), true: known word with wrong capitals (warning colour)
    pub case: bool }
/// The word at the caret or under the mouse button.
#[derive(Clone, Debug, PartialEq)]
pub enum WordHint {
    /// Footer: `+ Add “word” to dictionary`; menu: `Lang::suggestions(word)` + "Add … to dictionary"
    Unknown { word: String, range: Range<usize> },
    /// Footer: `Capitalisation → „fix“ (click to apply)`; replace `range` by `fix`
    Case { word: String, range: Range<usize>, fix: String },
}
impl WordHint {
    /// Text of the footer hint (`#spellHint`).
    pub fn footer(&self) -> String {
        match self { WordHint::Unknown { word, .. } => format!("+ Add “{word}” to dictionary"), WordHint::Case { fix, .. } => format!("Capitalisation → „{fix}“ (click to apply)") }
    }
}
/// Autocorrect result: replace `range` of the line by `to`. Footer: [`Correction::info`]; Backspace as the next key restores `from`.
#[derive(Clone, Debug, PartialEq)]
pub struct Correction { pub range: Range<usize>, pub from: String, pub to: String }
impl Correction { pub fn info(&self) -> String { format!("{} → {}  (⌫ undo)", self.from, self.to) } }

/// The parts of a line that count as prose (spell-checked), as the old highlighter saw them. `math`: the line starts inside `$…`/`\[…`.
pub fn prose(line: &str, math: bool) -> Vec<Range<usize>> { let _ = (line, math); vec![] }
/// Is the end of the line inside math? (State for the next line, same rule as the highlighter.)
pub fn line_math_after(line: &str, math: bool) -> bool { let _ = line; math }
