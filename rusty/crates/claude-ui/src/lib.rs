//! The Claude panel (`ClaudePanel`): Claude Code in terminal tabs, plain shells, and Claude Code as a chat.
//!
//! ```ignore
//! let mut p = ClaudePanel::new(waker);              // one per project tab, starts nothing yet
//! // every frame:
//! let acts = if visible { p.ui(ui, &cx) } else { p.poll(ctx) };
//! for a in acts { match a { ClaudeAction::Toast(t) => …, ClaudeAction::Setting(s) => { s.apply(&mut settings); save() } … } }
//! // shortcuts of the app: skip those the focused terminal keeps
//! if !p.takes_key(modifiers, key) { … }
//! p.focus();              // when the panel is opened by the user (Ctrl+J), after a pane switch
//! p.fix(info);            // "Fix with Claude"; open the panel first
//! p.attach(paths);        // dropped files (`ClaudeCx::drop_at` shows the overlay while dragging)
//! p.stop_all();           // project closed; dropping the panel does the same
//! ```
pub mod chatui;
pub mod keys;
pub mod list;
pub mod md;
mod panel;
pub mod view;
pub use panel::{gradient, logo, star, ClaudeAction, ClaudeCx, ClaudePanel, Kind, ProjectCx, Setting};
pub use rc_term::chat::FixInfo;
