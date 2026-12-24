//! The Claude panel in a project: open and close, "Fix with Claude", files for it, and what happens when Claude changed files.
use crate::{g::*, layout::Pane, proj::{Msg, Proj}};
use egui::*;
use rc_claude_ui::{ClaudeAction, ClaudeCx, ClaudePanel, FixInfo, ProjectCx};
use rc_core::paths;
use rc_tex::Kind;

pub struct Claude { pub p: ClaudePanel, pub open: bool, /// drawn in this frame; otherwise only `poll` runs
    drawn: bool, /// PATH with the TeX folders, made once per TeX folder (looks at the disk)
    pub env: Option<(String, std::ffi::OsString)> }
impl Claude {
    pub fn new(w: rc_core::Waker, open: bool) -> Claude {
        // tests never start the real program
        let p = ClaudePanel::new(w); let p = if crate::testing::script().is_some() { p.with_cli(std::env::var_os("RUSTYCORTEX_FAKE_CLAUDE").map(Into::into), true) } else { p }; Claude { p, open, drawn: false, env: None }
    }
}
impl Proj {
    /// Which panes exist now: files and editor always, the PDF unless it is a tab or has its own window.
    pub fn visible(&self) -> impl Fn(Pane) -> bool + use<> { let (pdf, cl, rv) = (!self.pdf_win && !self.docked(), self.claude.open, self.lay.review && self.ol.linked()); move |p| match p { Pane::Side | Pane::Ed => true, Pane::Pv => pdf, Pane::Cl => cl, Pane::Rv => rv } }
    pub fn shown(&self, p: Pane) -> bool { let v = self.visible(); v(p) && !(self.half.is_none() && self.lay.folded(p)) && self.lay.is_front(p, &v) }
    /// Ctrl+J: opens it, brings it to the front when it is hidden, else closes it.
    pub fn toggle_claude(&mut self, on: Option<bool>, g: &mut G) {
        let on = on.unwrap_or(!self.shown(Pane::Cl)); self.claude.open = on; if g.s.claude_open != on { g.s.claude_open = on; g.save(); }
        if on { self.front(Pane::Cl, g); self.claude.p.focus(); self.set_last(Pane::Cl, g); } else { self.set_last(Pane::Ed, g); self.focus(g); }
    }
    pub fn claude_pane(&mut self, ui: &mut Ui, r: Rect, ext: Option<Pos2>, g: &mut G) {
        g.name(|| "cl".into(), r); self.claude.drawn = true; if self.claude.env.as_ref().is_none_or(|e| e.0 != g.s.texbin) { self.claude.env = Some((g.s.texbin.clone(), Default::default())); let b = g.s.texbin.clone(); self.jobs.spawn(move || { let p = rc_tex::tex_path(&b); Msg::Env(b, p) }); }
        if self.claude.env.as_ref().is_none_or(|e| e.1.is_empty()) { ui.painter().rect_filled(r, 0.0, rc_ui::th(ui.ctx()).side); return; }
        let (dir, build) = (paths::expand(&self.dir), paths::norm(&self.job().build_dir())); let tree = &self.tree; let files = move || { let mut v = vec![]; crate::proj::all_files(tree, &mut v); v };
        let line = self.cur.as_ref().and_then(|c| self.docs.get(c)).map(|d| d.buf.sel.head.line + 1); let drag = match &g.drag { Some(Drag::File { proj, .. }) if *proj == self.id => ui.input(|i| i.pointer.latest_pos()), _ => None };
        let cx = ClaudeCx { settings: &g.s, project: Some(ProjectCx { dir: &dir, name: &self.name, main: &self.main }), file: self.cur.as_deref(), line, build_dir: &build, files: &files, path_env: self.claude.env.as_ref().map(|e| e.1.as_os_str()), blocked: g.menu.is_some() || g.modal, drop_at: ext.or(drag) };
        let mut u = ui.new_child(UiBuilder::new().id_salt("cl").max_rect(r)); u.set_clip_rect(r.intersect(u.clip_rect())); let l = self.claude.p.ui(&mut u, &cx); self.claude_do(l, g);
    }
    /// Every frame, after the panes: a hidden panel goes on working.
    pub fn claude_poll(&mut self, ctx: &Context, g: &mut G) { if !std::mem::take(&mut self.claude.drawn) { let l = self.claude.p.poll(ctx); self.claude_do(l, g); } }
    fn claude_do(&mut self, l: Vec<ClaudeAction>, g: &mut G) {
        for a in l { match a {
            ClaudeAction::Toast(t) => g.toast(t), ClaudeAction::Hide => g.act(self.id, Act::Claude(Some(false))), ClaudeAction::Fix => g.act(self.id, Act::Fix(None)), ClaudeAction::Setting(s) => { s.apply(&mut g.s); g.save(); }
            ClaudeAction::Grip(r) => { if r.drag_started() { g.drag = Some(Drag::Pane(self.id, Pane::Cl)); } r.on_hover_text("Drag to move the Claude panel"); }
            ClaudeAction::AttachDialog => { let d = paths::expand(&self.dir); self.jobs.spawn(move || Msg::Attach(rfd::FileDialog::new().set_title("Attach files").set_directory(d).pick_files().unwrap_or_default().iter().map(|p| paths::norm(p)).collect())); }
            ClaudeAction::Touched { edit } => { self.docs.check_now(); if edit { self.refresh(g); self.comp.at = Some(g.now + 0.7); g.ctx.request_repaint_after_secs(0.7); } }
        } }
    }
    /// Error `i` of the list, or the first one.
    pub fn fix(&mut self, i: Option<usize>, g: &mut G) {
        let e = match i { Some(i) => self.comp.issues.get(i), None => self.comp.issues.iter().find(|x| x.kind == Kind::Error) }.cloned(); let first = self.comp.raw.lines().find(|l| l.starts_with('!')).map(String::from);
        let Some(message) = e.as_ref().map(|e| e.msg.clone()).or(first) else { return g.toast("No compile error to fix") }; let file = e.as_ref().and_then(|e| e.file.clone()).unwrap_or(self.main.clone());
        let f = FixInfo { message, line: e.and_then(|e| e.line).map(|l| l as usize), source: String::new(), log: String::new(), main: self.main.clone(), engine: self.cfg.engine().map(str::to_string).unwrap_or(g.s.engine.clone()), build_dir: paths::norm(&self.job().build_dir()), file: file.clone() };
        // the text comes from the open buffer, else from the disk
        let (open, p, log) = (self.docs.get(&file).map(|d| d.buf.snapshot()), self.path(&file), self.comp.raw.clone()); self.jobs.spawn(move || { let t = match open { Some(s) => s.text().to_string(), None => rc_core::fsio::read_text(&p).unwrap_or_default() }; Msg::Fix(Box::new(f.excerpts(&t, &log))) });
    }
    pub fn send_fix(&mut self, f: FixInfo, g: &mut G) { if !self.shown(Pane::Cl) { self.toggle_claude(Some(true), g); } self.claude.p.fix(f); }
}
