mod common;
use common::*;
use egui::*;
use rc_dialogs::*;
struct St { ask: Option<Ask>, con: Option<Confirm>, text: Option<String>, hit: Option<usize>, cancelled: bool }
fn open(style: &str, ask: Option<Ask>, con: Option<Confirm>) -> egui_kittest::Harness<'static, St> {
    win(style, [1440.0, 900.0], St { ask, con, text: None, hit: None, cancelled: false }, |ui, s| {
        if let Some(d) = &mut s.ask { match d.ui(ui.ctx()) { DlgResult::Open => {} DlgResult::Cancel => { s.ask = None; s.cancelled = true; } DlgResult::Ok(t) => { s.ask = None; s.text = Some(t); } } }
        if let Some(d) = &mut s.con { match d.ui(ui.ctx()) { DlgResult::Open => {} DlgResult::Cancel => { s.con = None; s.cancelled = true; } DlgResult::Ok(i) => { s.con = None; s.hit = Some(i); } } }
    })
}
#[test]
fn rename() {
    for style in ["slate", "stone"] { let mut h = open(style, Some(Ask::rename("intro.tex")), None); shot(&mut h, &format!("dlg-rename-{style}.png")); }
    let mut h = open("slate", Some(Ask::rename("intro.tex")), None); text(&mut h, "start.tex"); key(&mut h, Key::Enter);  assert_eq!(h.state().text.as_deref(), Some("start.tex"));
    let mut h = open("slate", Some(Ask::rename("intro.tex")), None); key(&mut h, Key::Escape); assert!(h.state().cancelled); h.run_steps(20); assert!(!has(&h, "Cancel"));
}
#[test]
fn confirm() {
    let c = || Some(Confirm::new("Delete intro.tex?", "It goes to the recycle bin.", "Delete"));
    for style in ["slate", "stone"] { let mut h = open(style, None, c()); shot(&mut h, &format!("dlg-confirm-{style}.png")); }
    let mut h = open("slate", None, c()); click(&mut h, "Delete"); assert!(h.state().hit.is_some());
    let mut h = open("slate", None, c()); click_at(&mut h, pos2(5.0, 5.0)); assert!(h.state().cancelled && h.state().hit.is_none());
}
