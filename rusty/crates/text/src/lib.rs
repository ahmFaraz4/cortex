//! Text model of the editor: buffer with undo, highlighting, folding, diffs. No UI.
pub mod buffer;
// owned by the editor agent
pub mod brackets;
pub mod fold;
pub mod highlight;
// owned by the Overleaf agent
pub mod diff;
pub mod marks;
pub mod review;

pub use buffer::{denormalize, normalize, Buffer, Change, Edit, Eol, Pos, Sel, Snapshot};

/// Characters matched by `\s` in the old JavaScript.
pub fn js_space(c: char) -> bool { c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}') }
