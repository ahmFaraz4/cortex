//! Shared by the tests: a window of the size of the reference pictures, driven by mouse and keyboard.
#![allow(dead_code)]
use egui::*;
use egui_kittest::{kittest::Queryable, Harness};
use std::{path::PathBuf, sync::atomic::{AtomicUsize, Ordering}, time::Duration};

pub fn tmp(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("rc-dlg-{}-{}-{name}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))); std::fs::create_dir_all(&d).unwrap(); d
}
pub fn put(d: &std::path::Path, rel: &str, text: &str) { let f = d.join(rel); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, text).unwrap(); }
pub const DOC: &str = "\\documentclass{article}\n\\begin{document}\nHello\n\\end{document}\n";

pub fn win<S: 'static>(style: &str, size: [f32; 2], state: S, mut f: impl FnMut(&mut Ui, &mut S) + 'static) -> Harness<'static, S> {
    let style = style.to_string(); let mut first = true;
    let mut h = Harness::builder().with_size(size).with_max_steps(600).wgpu().build_ui_state(move |ui: &mut Ui, s: &mut S| {
        let ctx = ui.ctx().clone();
        if first { first = false; rc_ui::install(&ctx); rc_ui::set_theme(&ctx, rc_ui::Theme::by_name(&style, "cortex")); ctx.request_repaint(); return; }
        ui.painter().rect_filled(ctx.content_rect(), 0.0, rc_ui::th(&ctx).bg); f(ui, s); rc_dialogs::ghosts(&ctx);
    }, state);
    h.run_steps(25); h
}
/// Runs frames until `ok`, at most 20 s (worker threads need real time).
pub fn until<S>(h: &mut Harness<'static, S>, ok: impl Fn(&Harness<'static, S>) -> bool) { for _ in 0..1000 { h.step(); if ok(h) { h.run_steps(3); return; } std::thread::sleep(Duration::from_millis(20)); } panic!("timed out"); }
pub fn has<S>(h: &Harness<'static, S>, label: &str) -> bool { h.query_all_by_label(label).next().is_some() }
/// A real click in the middle of the last widget with this label (the one on top).
pub fn click<S>(h: &mut Harness<'static, S>, label: &str) { let r = h.query_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).rect(); click_at(h, r.center()); }
pub fn click_at<S>(h: &mut Harness<'static, S>, p: Pos2) { hover(h, p); for pressed in [true, false] { h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }); h.step(); } h.run_steps(3); }
pub fn hover<S>(h: &mut Harness<'static, S>, p: Pos2) { h.event(Event::PointerMoved(p)); h.run_steps(2); }
pub fn key<S>(h: &mut Harness<'static, S>, k: Key) { h.key_press(k); h.run_steps(3); }
pub fn text<S>(h: &mut Harness<'static, S>, s: &str) { h.event(Event::Text(s.into())); h.run_steps(3); }
pub fn shot<S>(h: &mut Harness<'static, S>, name: &str) { h.run_steps(15); h.render().expect("render").save(rc_ui::testing::shot_dir().join(name)).unwrap(); }
