//! A dialog whose content gets longer (templates loaded) has its new size at once: its buttons must not move away under the mouse.
mod common;
use common::*;
use egui_kittest::kittest::Queryable;
use std::{cell::Cell, rc::Rc};
#[test]
fn grows_at_once() {
    let n = Rc::new(Cell::new(2)); let m = n.clone();
    let mut h = win("slate", [1000.0, 800.0], (), move |ui, _| {
        rc_dialogs::frame::show(ui.ctx(), "g", 600.0, |d| { d.head("Title", ""); d.body(|ui| for i in 0..m.get() { ui.add_space(20.0); ui.label(format!("row {i}")); }); d.foot(&[rc_dialogs::frame::B::new("Back")]).is_some() });
    });
    for _ in 0..5 { h.step(); }
    n.set(60); h.step(); h.step(); h.step();
    let y = h.get_by_label("Back").rect().center().y;
    for _ in 0..20 { h.step(); }
    assert_eq!(y, h.get_by_label("Back").rect().center().y); assert!(y > 700.0, "{y}");
}
