//! Terminal and Claude Code without any UI.
//!
//! - [`Terminal`]: a pseudo-terminal (ConPTY / Unix pty) with an emulated screen (`alacritty_terminal`).
//! - [`Chat`]: one conversation with the Claude Code CLI over its stream-json control protocol.
//! - [`sessions`]: earlier chats from Claude Code's own store `~/.claude/projects`.
//! - [`cli`]: where the CLI is installed, is there a network connection.
//! - [`names`]: short tab names from the first prompt.
//!
//! Nothing here blocks the caller: processes, pipes and files are handled on own threads, which wake the UI through a
//! [`rc_core::Waker`]. `cli::find`, `cli::online`, `sessions::list` and `sessions::transcript` do block, call them in a job.
pub mod chat;
pub mod cli;
pub mod names;
pub mod sessions;
pub mod terminal;

pub use alacritty_terminal as vt;
pub use chat::{Attachment, Chat, ChatEvent, Item, Model, SendCx};
pub use sessions::Session;
pub use terminal::{Palette, SpawnOpts, TermEvent, Terminal};
