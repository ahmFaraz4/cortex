//! The chat view (work in progress in this file: state only).
use egui::*;
use rc_core::Waker;
use rc_term::{chat::{Attachment, SendCx}, Chat};
use serde_json::Value;

pub struct ChatUi { pub chat: Chat, pub(crate) queue: Vec<(String, bool)>, pub(crate) atts: Vec<Attachment> }
impl ChatUi {
    pub fn new(w: Waker) -> Self { ChatUi { chat: Chat::new(w), queue: vec![], atts: vec![] } }
    pub fn reset(&mut self) { self.chat.reset(); self.atts.clear(); self.queue.clear(); }
    pub fn open(&mut self, id: &str, title: &str, m: &[Value]) { self.chat.open(id, title, m); }
    pub fn attach_bytes(&mut self, n: &str, b: Vec<u8>) -> Option<String> { match Attachment::from_bytes(n, b) { Some(a) => { self.atts.push(a); None } None => Some(format!("{n}: this file type cannot be sent to Claude")) } }
    pub fn toggle_history(&mut self) {}
    pub fn selection(&self) -> Option<String> { None }
}
impl crate::ClaudePanel {
    pub(crate) fn chat_view(&mut self, _ui: &mut Ui, _r: Rect, _panel: Rect, _cx: &crate::ClaudeCx, _blocked: bool, _out: &mut Vec<crate::ClaudeAction>) { let _ = SendCx::default(); }
}
