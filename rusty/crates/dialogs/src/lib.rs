//! Dialogs and the Home screen. Everything returns what the user decided; the app does the rest.
//!
//! * Keep an open dialog in an `Option` and call `ui(ctx, …)` every frame. It answers [`DlgResult`]: `Open`, `Cancel` or `Ok(T)`;
//!   after the last two drop it. Dialogs shown later in a frame lie above the earlier ones. Call [`ghosts`] once after all.
//! * No dialog blocks: files, native dialogs and programs run on threads that repaint the window when they are done.
//! * Native file dialogs go through [`Sys`], which tests replace.
pub mod ask;
pub mod dictionary;
pub mod frame;
pub mod home;
pub mod settings;
pub mod sys;

pub use ask::{Ask, Confirm};
pub use dictionary::DictDlg;
pub use frame::{ghosts, waker, DlgResult};
pub use home::{Home, HomeAction, HomeCx, TexState};
pub use settings::{Account, SettingsCx, SettingsDlg, SettingsEvent, SettingsSaved, Tab};
pub use sys::{Pick, Sys};
