//! Questions: a text (`ask()`), a confirmation (`confirmDlg()`), and one with several answers. They lie above the other dialogs.
use crate::frame::{self, DlgResult, B};
use egui::*;
use rc_ui::{font, th};

/// One line of text, e.g. "Rename", "New file". `Ok` is trimmed and never empty (empty counts as Cancel).
#[derive(Clone, Debug)]
pub struct Ask { title: String, sub: String, ph: String, pub text: String }
impl Ask {
    pub fn new(title: &str, sub: &str, placeholder: &str, value: &str) -> Self { Ask { title: title.into(), sub: sub.into(), ph: placeholder.into(), text: value.into() } }
    pub fn rename(rel: &str) -> Self { Self::new("Rename", rel, rc_core::util::base_name(rel), rc_core::util::base_name(rel)) }
    /// New file or folder inside `folder` ("" = project root).
    pub fn new_entry(folder: &str, is_dir: bool) -> Self { Self::new(if is_dir { "New folder" } else { "New file" }, &if folder.is_empty() { "In the project root".to_string() } else { format!("Inside “{folder}”") }, if is_dir { "figures" } else { "chapters/new-section.tex" }, "") }
    pub fn ui(&mut self, ctx: &Context) -> DlgResult<String> {
        frame::run(ctx, "ask", frame::NARROW, |d| {
            d.head(&self.title, &self.sub);
            if d.fresh { frame::select_all(ctx, "ask", &self.text); }
            let enter = d.body(|ui| { let r = frame::inp(ui, "ask", &mut self.text, &self.ph); ui.add_space(12.0); r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) });
            let hit = d.foot(&[B::new("Cancel"), B::pri("OK")]);
            if hit == Some(0) { DlgResult::Cancel } else if enter || hit == Some(1) { let v = self.text.trim(); if v.is_empty() { DlgResult::Cancel } else { DlgResult::Ok(v.to_string()) } } else { DlgResult::Open }
        }, |c| c.any())
    }
}

/// A question with buttons. `Ok(i)` is the index in `buttons`; the last one is highlighted and has the focus (Enter).
#[derive(Clone, Debug)]
pub struct Confirm { title: String, msg: String, buttons: Vec<String> }
impl Confirm {
    /// `Cancel` and `ok`; the answer is always `Ok(0)`.
    pub fn new(title: &str, msg: &str, ok: &str) -> Self { Self::choice(title, msg, &[ok]) }
    /// `Cancel` plus these answers, e.g. `["Close without syncing", "Sync & close"]`.
    pub fn choice(title: &str, msg: &str, buttons: &[&str]) -> Self { Confirm { title: title.into(), msg: msg.into(), buttons: buttons.iter().map(|s| s.to_string()).collect() } }
    pub fn ui(&mut self, ctx: &Context) -> DlgResult<usize> {
        frame::run(ctx, "confirm", frame::NARROW, |d| {
            d.head(&self.title, "");
            d.body(|ui| { let c = th(ui.ctx()).mut_(); frame::para(ui, &self.msg.replace('*', "∗"), font(13.5), c, 19.6); });
            let mut b = vec![B::new("Cancel")]; let n = self.buttons.len();
            b.extend(self.buttons.iter().enumerate().map(|(i, s)| if i + 1 == n { B::pri(s).focus() } else { B::new(s) }));
            match d.foot(&b) { Some(0) => DlgResult::Cancel, Some(i) => DlgResult::Ok(i - 1), None => DlgResult::Open }
        }, |c| c.any())
    }
}
