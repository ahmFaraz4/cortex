//! Home: the toolbar with the project tabs above the start screen of rc-dialogs.
use crate::{g::*, settings_ui, strip::Strip};
use egui::*;
use rc_dialogs::{HomeCx, Sys};

pub struct Home { d: rc_dialogs::Home, /// folders that do not exist (checked on a thread)
    pub gone: Vec<String> }
impl Home {
    pub fn new(g: &G, sys: Sys) -> Home { let mut d = rc_dialogs::Home::new(&g.ctx, &g.s.texbin, sys); d.names = g.names.is_some().then(Vec::new); Home { d, gone: vec![] } }
    pub fn focus(&mut self) { self.d.shown(); }
    pub fn check_tex(&mut self, texbin: &str) { self.d.check_tex(texbin); }
    /// The folder of a project is gone: asks for its new place, then opens it.
    pub fn relocate(&mut self, path: &str) { self.d.relocate(path, true); }
    pub fn dialog_open(&self) -> bool { self.d.dialog_open() }
    pub fn busy(&self) -> bool { self.d.busy() }
    pub fn loading(&self) -> bool { self.d.loading() }
    pub fn cancel(&mut self) { self.d.cancel(); }
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, g: &mut G, strip: &mut Strip, update: &rc_update::Status, covered: bool) {
        let top = Rect::from_min_size(r.min, vec2(r.width(), crate::topbar::TOP)); { let mut u = crate::topbar::frame(ui, top); strip.ui(&mut u, g); }
        let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left(), top.bottom()), r.max)));
        let overleaf = g.sv.is_some(); let icon = Some(crate::app_icon(u.ctx()).id()); let l = self.d.ui(&mut u, &mut HomeCx { settings: &mut g.s, update, icon, covered, overleaf });
        if let (Some(n), Some(to)) = (&self.d.names, &mut g.names) { to.extend(n.iter().map(|(n, r)| (if n == "search" { "homeSearch".into() } else { n.clone() }, *r))); }
        for a in l { settings_ui::home_action(g, a); }
    }
}
