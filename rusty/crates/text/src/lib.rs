//! Text model of the editor: buffer with undo, highlighting, folding, diffs. No UI.
pub mod buffer;
pub use buffer::{Buffer, Change, Edit, Pos, Sel, Snapshot};
