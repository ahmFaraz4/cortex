//! Shared base of rustyCortex: paths, settings, safe file access, child processes, background jobs. No UI.
pub mod fsio;
pub mod jobs;
pub mod paths;
pub mod proc;
pub mod settings;
pub mod util;

pub use jobs::{Jobs, Waker};
pub use settings::Settings;

/// Shown name of the app. Everything visible (window titles, installer, shortcuts) uses this, never "Cortex" alone.
pub const APP: &str = "rustyCortex";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
