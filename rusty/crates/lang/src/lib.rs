//! Language service of the editor: dictionary, spelling, autocorrect, project index, suggestions, hover previews and the
//! grammar check. Logic only, no widgets.
//!
//! * [`Lang`] is a cheap handle (clone it freely). Everything the editor asks while typing (`spell_line`, `word_hint`,
//!   `autocorrect`, `complete`, `hover_target`) answers at once from memory and never touches the disk. Loading, scanning
//!   and saving happen on threads; [`Lang::rev`] changes whenever cached spelling results are out of date.
//! * [`Previews`] turns a [`HoverTarget`] into a [`Card`] and draws formulas and pictures on its own thread.
//! * [`grammar`] talks to the Claude CLI.
//!
//! Positions are `rc_text::Pos` (0-based line, byte column); ranges inside one line are byte ranges.
mod complete;
mod dict;
#[cfg(test)]
mod golden;
pub mod grammar;
mod hover;
mod index;
mod service;
mod spell;
mod tables;
mod tex;

pub use complete::{env_snippet, snippet, Accept, Completion, Item, Kind};
pub use dict::DictLang;
pub use hover::{Block, Card, Formula, HoverTarget, Inline, MathImage, Picture, Previews, RgbaImage, Style};
pub use index::{Project, ProjectIndex, ScanInput};
pub use service::{Doc, Lang};
pub use spell::{line_math_after, prose, Correction, SpellSpan, WordHint};
