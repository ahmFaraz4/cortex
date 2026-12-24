//! Overleaf in the app: one [`Overleaf`] per project does the Git sync, Overleaf's comments and tracked changes and the
//! user's own suggestions (Review mode), and draws everything that belongs to them.
//!
//! ```ignore
//! let sv = Services::system(sys);                                   // once per app
//! let mut ol = Overleaf::new(&ctx, sv.clone(), &dir, &name);        // when a project opens; do not compile before `Opened`
//! // every frame, also in the background:
//! for a in ol.poll(&mut Cx { ctx, docs, settings, cur, top, focused, panel }) { … }        // see [`OlAction`]
//! // toolbar: ol.mode(ui); ol.group(ui); ol.comments(ui, open, open_and_in_front)      (nothing without Overleaf)
//! // editor:  EditorCx { review: ol.marks(rel, dark), read_only: ol.read_only(), .. }, then ol.scrim(ui, editor_rect)
//! // panel:   ol.panel(ui, rect) returns the grip while it is dragged      over everything: ol.windows(ctx)
//! // new, rename, move, delete, import: refuse while `ol.busy()` (rc_project::ops::SYNC_RUNS)
//! // compile: refuse with `ol.compile_blocked()`          close: ol.start_close(), then wait for `MayClose`
//! ```
//! For Settings and Home without a project: [`Services`], [`TokenDlg`], [`CloneDlg`], [`ErrorDlg`].
mod bar;
mod date;
mod dialogs;
mod disk;
mod engine;
mod flow;
mod flows;
mod panel;
mod services;
mod state;
#[cfg(test)]
mod tests;

pub use dialogs::{CloneDlg, ErrorDlg, TokenDlg};
pub use engine::{Cx, MenuAct, OlAction, Overleaf};
pub use flows::SyncRes;
pub use services::{sign_in_toast, Login, Services};
pub use state::{Item, Live, Say};
