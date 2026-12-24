//! Clipboard text outside of egui's own copy/paste events. Never called while drawing in the hot path.
pub fn get_text() -> Option<String> { arboard::Clipboard::new().ok()?.get_text().ok() }
/// Own thread: on X11 the clipboard content only lives as long as its owner.
pub fn set_text(t: String) { std::thread::spawn(move || { if let Ok(mut c) = arboard::Clipboard::new() { let _ = c.set_text(t); std::thread::sleep(std::time::Duration::from_millis(if cfg!(windows) { 0 } else { 400 })); } }); }
