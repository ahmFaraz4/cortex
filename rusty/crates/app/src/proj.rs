//! One open project. It keeps its whole state while another tab is shown.
use crate::{g::*, layout::{self, Layout}, strip::Strip};
use egui::{Context, Key, Rect, Ui, vec2};
use serde_json::{json, Value};

pub struct Proj { pub id: u64, pub dir: String, pub name: String, pub dot: Dot, pub status: String, pub status_tip: String, pub lay: Layout, closed: bool }
impl Proj {
    pub fn new(id: u64, dir: &str, g: &mut G) -> Proj { Proj { id, dir: dir.into(), name: rc_core::util::base_name(dir).into(), dot: Dot::Idle, status: "Idle".into(), status_tip: String::new(), lay: g.s.layouts.get(dir).map(Layout::parse).unwrap_or_default(), closed: false } }
    pub fn side_shown(&self, _: &G) -> bool { !self.lay.side_hidden }
    pub fn act(&mut self, _a: Act, _g: &mut G) {}
    pub fn poll(&mut self, _g: &mut G) {}
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, g: &mut G, strip: &mut Strip) { let top = Rect::from_min_size(r.min, vec2(r.width(), crate::topbar::TOP)); crate::topbar::ui(ui, top, self, g, strip); }
    pub fn state(&self) -> Value { json!({"name": self.name}) }
    pub fn idle(&self) -> bool { true }
    pub fn flush(&mut self) {}
    pub fn settled(&self) -> bool { true }
    pub fn keep_unsaved(&mut self) {}
    pub fn shutdown(&mut self, _g: &mut G) {}
    pub fn focus(&mut self, _g: &mut G) {}
    pub fn focused(&mut self) {}
    pub fn set_split(&mut self, _half: Option<bool>, _g: &mut G) {}
    pub fn start_close(&mut self, _g: &mut G) { self.closed = true; }
    pub fn closed(&self) -> bool { self.closed }
    pub fn refused(&mut self) -> Option<(String, String)> { None }
    pub fn overview(&self, _g: &G, _back: bool) -> Option<crate::switcher::Switcher> { None }
    pub fn shortcut(&self, _k: Key, _shift: bool) -> Option<Act> { None }
    pub fn editor_focus(&self, _c: &Context) -> bool { false }
    pub fn dialog_open(&self) -> bool { false }
    pub fn cancel_dialogs(&mut self) {}
    pub fn overlays(&mut self, _c: &Context, _g: &mut G) {}
    pub fn command(&mut self, k: &str, _v: &Value, _g: &mut G) -> Result<bool, String> { Err(format!("unknown step {k}")) }
}
