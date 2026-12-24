//! Overleaf in a project: when it may compile and save, what the engine asks for, the Review pane, closing.
use crate::{app::explorer, g::*, layout::Pane, proj::{Kind, Proj}};
use egui::*;
use rc_review_ui::{Cx, MenuAct, OlAction, Overleaf, Say, Services};
use rc_ui::MenuItem;

const NOT_LINKED: &str = "Review shows Overleaf comments and changes — this project is not connected to Overleaf";
/// `None`: this build offers nothing of Overleaf. A test gets it only with a local stand-in, never the real service.
pub fn services(sys: &rc_dialogs::Sys, test: bool) -> Option<Services> {
    if !test { return crate::settings_ui::OVERLEAF.then(|| Services::system(sys.clone())); }
    use rc_overleaf::{Git, Jar, Token, Web}; use std::sync::Arc;
    let base = std::env::var("RUSTYCORTEX_FAKE_GIT").ok()?; let web = std::env::var("RUSTYCORTEX_FAKE_WEB").unwrap_or("http://127.0.0.1:9".into());
    let (token, jar) = (Arc::new(Token::new()), Arc::new(Jar::memory())); if std::env::var_os("RUSTYCORTEX_FAKE_TOKEN").is_some() { let _ = token.set("test_token_only"); }
    Some(Services::with(Git::with_base(&base, token.clone(), rc_overleaf::log), Web::with_site(&web, jar.clone(), std::time::Duration::from_secs(5), rc_overleaf::log), token, jar, sys.clone(), Arc::new(|_| Err("no sign-in in tests".into())), rc_core::paths::state().join("overleaf-web.json")))
}
pub struct Ol { pub o: Option<Overleaf>, /// the first sync is done (or not needed): compiling is allowed
    pub opened: bool, /// answer to the question before closing
    pub may: Option<bool>, asking: bool, raised: bool }
impl Ol {
    pub fn new(g: &G, dir: &str, name: &str) -> Ol { let o = g.sv.as_ref().map(|s| Overleaf::new(&g.ctx, s.clone(), dir, name)); Ol { opened: o.is_none(), o, may: None, asking: false, raised: false } }
    pub fn linked(&self) -> bool { self.o.as_ref().is_some_and(|o| o.linked()) }
    pub fn busy(&self) -> bool { self.o.as_ref().is_some_and(|o| o.busy()) }
    /// Files must not be written or edited now.
    pub fn read_only(&self) -> bool { self.o.as_ref().is_some_and(|o| o.read_only()) }
    /// Git or the network is at work; not while a dialog waits for the user.
    pub fn working(&self) -> bool { self.busy() && !self.dialog() }
    pub fn dialog(&self) -> bool { self.o.as_ref().is_some_and(|o| o.dialog_open()) }
    /// Asks what is to happen with changes that are not on Overleaf yet; the answer comes in `may`.
    pub fn ask(&mut self) { if self.asking { return; } self.may = None; self.raised = false; match &mut self.o { Some(o) if o.linked() => { self.asking = true; o.start_close(); } _ => self.may = Some(true) } }
}
impl Proj {
    /// Every frame, also in the background.
    pub fn ol_poll(&mut self, g: &mut G) {
        let panel = self.shown(Pane::Rv); let cur = self.cur.clone().filter(|_| !self.pdf_tab); let ctx = g.ctx.clone();
        // first visible line, only needed while the panel follows the text
        let top = match (&cur, panel) { (Some(c), true) => match (self.tabs.iter_mut().find(|t| t.rel == *c), self.docs.get(c)) { (Some(crate::proj::Tab { kind: Kind::Text(v), .. }), Some(d)) => { let a = v.geo().area; v.hit(&ctx, &d.buf, a.left_top() + vec2(80.0, 3.0)).map_or(0, |p| p.line) } _ => 0 }, _ => 0 };
        let Some(o) = &mut self.ol.o else { return };
        let l = o.poll(&mut Cx { ctx: &ctx, docs: &mut self.docs, settings: &mut g.s, cur: cur.as_deref(), top, focused: g.focus, panel });
        if self.ol.asking && !self.ol.raised && self.ol.dialog() { self.ol.raised = true; g.act(0, Act::Activate(self.id)); }
        for a in l { match a {
            OlAction::Toast(t) => g.toast(t), OlAction::Status(k, t) => { self.dot = match k { Say::Idle => Dot::Idle, Say::Run => Dot::Run, Say::Ok => Dot::Ok, Say::Err => Dot::Err }; self.status = t; self.status_tip = String::new(); }
            OlAction::Opened => { self.ol.opened = true; ctx.request_repaint(); } OlAction::Compile => self.compile(false, g), OlAction::CompileSoon => if g.s.auto { self.compile_soon(g); },
            OlAction::OpenFile(r) => self.open(&r, g), OlAction::Select { rel, a, b } => self.select(&rel, a, b, g), OlAction::FocusEditor => { self.pdf_tab = false; self.set_last(Pane::Ed, g); self.focus(g); }
            OlAction::ShowPanel(on) => self.show_review(on, g), OlAction::SaveSettings => g.save(), OlAction::OpenFolder(p) => explorer(p), OlAction::CloseFile(r) => self.gone(&r, g),
            OlAction::FilesChanged => { self.refresh(g); self.scan(); self.reload_shown(g); } OlAction::Changed(r) => self.changed(&r, g), OlAction::MayClose(b) => { self.ol.asking = false; self.ol.may = Some(b); ctx.request_repaint(); }
        } }
    }
    pub fn show_review(&mut self, on: bool, g: &mut G) {
        if self.lay.review != on { self.lay.review = on; self.save_lay(g); } if on { self.front(Pane::Rv, g); self.set_last(Pane::Rv, g); } else { self.set_last(Pane::Ed, g); self.focus(g); } g.ctx.request_repaint();
    }
    pub fn review_pane(&mut self, ui: &mut Ui, r: Rect, g: &mut G) { g.name(|| "rv".into(), r); if let Some(q) = self.ol.o.as_mut().and_then(|o| o.panel(ui, r)) && q.drag_started() { g.drag = Some(Drag::Pane(self.id, Pane::Rv)); } }
    /// The Overleaf entries on top of the editor's menu.
    pub fn review_menu(&self, rel: &str, sel: (rc_text::Pos, rc_text::Pos)) -> Vec<MenuItem<Act>> {
        fn map(m: MenuItem<MenuAct>) -> MenuItem<Act> { match m { MenuItem::Item { label, accel, enabled, checked, action } => MenuItem::Item { label, accel, enabled, checked, action: Act::OlMenu(action) }, MenuItem::Sep => MenuItem::Sep, MenuItem::Sub { label, items } => MenuItem::Sub { label, items: items.into_iter().map(map).collect() } } }
        self.ol.o.as_ref().map(|o| o.menu(rel, sel).into_iter().map(map).collect()).unwrap_or_default()
    }
    pub fn ol_act(&mut self, a: Act, g: &mut G) {
        let shown = self.shown(Pane::Rv); let Some(o) = self.ol.o.as_mut() else { return g.toast(NOT_LINKED) };
        match a { Act::Review => o.toggle_panel(shown), Act::Comment => o.new_comment(), Act::OlMenu(m) => o.act(m), _ => {} }
    }
}
