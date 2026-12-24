//! "Import project" (`importDlg`, `importReview`).
use crate::{frame::{self, DlgResult, B}, home::HomeAction, sys::{Pick, Sys}};
use egui::*;
use rc_core::{paths, util, Jobs, Settings};
use rc_project::{analyze, import, Analysis};
use rc_ui::{alpha, font, font_w, icon_at, icons, th};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Imported { /// ready to open
    Open(String), /// go on with "Get from Overleaf"
    Overleaf }
enum Msg { /// project folder, from a .zip, what was found
    Found(PathBuf, bool, Box<Analysis>), Parent(String), None, Unpacking, Failed(String), Done(Result<String, String>) }
struct Review { dir: PathBuf, zip: bool, a: Analysis, main: String, engine: String, junk: bool }
pub struct ImportDlg { /// offer "Overleaf project, kept in sync"
    pub overleaf: bool, /// a folder that came from Overleaf is looked at, nothing to choose
    cloned: bool, review: Option<Review>, busy: bool, jobs: Jobs<Msg>, sys: Sys }
impl ImportDlg {
    pub fn new(ctx: &Context, sys: Sys) -> Self { ImportDlg { overleaf: true, cloned: false, review: None, busy: false, jobs: Jobs::new(frame::waker(ctx)), sys } }
    /// Starts with the review step of a project that was just downloaded from Overleaf.
    pub fn cloned(ctx: &Context, sys: Sys, dir: PathBuf) -> Self {
        let mut d = ImportDlg::new(ctx, sys); d.cloned = true; d.busy = true; d.jobs.spawn(move || { let a = analyze(&dir); Msg::Found(dir, true, Box::new(a)) }); d
    }
    pub fn ui(&mut self, ctx: &Context, s: &mut Settings, out: &mut Vec<HomeAction>) -> DlgResult<Imported> {
        let mut done = None;
        for m in self.jobs.poll() { match m {
            Msg::Unpacking => out.push(HomeAction::Toast("Unpacking…".into())), Msg::Parent(p) => { s.last_loc = p; out.push(HomeAction::Save); }
            Msg::None => self.busy = false, Msg::Failed(e) => { self.busy = false; out.push(HomeAction::Toast(e)); }
            Msg::Found(dir, zip, a) => { self.busy = false; match &a.main { None => out.push(HomeAction::Toast(import::no_document(&dir))), Some(m) => self.review = Some(Review { main: m.clone(), engine: a.engine.into(), dir, zip, a: *a, junk: false }) } }
            Msg::Done(Err(e)) => { self.busy = false; out.push(HomeAction::Toast(format!("Import failed: {e}"))); }
            Msg::Done(Ok(p)) => { if let Some(r) = &self.review { out.push(HomeAction::Toast(format!("Imported — compiling with {}", r.engine))); } done = Some(p); }
        } }
        if let Some(p) = done { frame::fade_out(ctx, "import-review"); return DlgResult::Ok(Imported::Open(p)); }
        if self.cloned && self.busy && self.review.is_none() { return DlgResult::Open; }
        if self.review.is_some() { self.review(ctx) } else { self.choose(ctx, s) }
    }
    /// Unpacks, looks into the folder, or a native dialog is open.
    pub fn busy(&self) -> bool { self.busy }
    fn choose(&mut self, ctx: &Context, s: &Settings) -> DlgResult<Imported> {
        let (busy, ol) = (self.busy, self.overleaf);
        frame::run(ctx, "import", frame::WIDE, |d| {
            d.head("Import project", "Bring in a LaTeX project from VS Code, Overleaf, TeXstudio or any folder. rustyCortex finds the main document and the right compiler; your files stay as they are.");
            let hit = d.body(|ui| { let mut hit = None; let w = (ui.available_width() - 12.0) / 2.0;
                ui.horizontal_top(|ui| { if card(ui, w, 66.0, icons::FOLDER, "Project folder", "e.g. a VS Code / TeXstudio project. Opened where it is — VS Code keeps working with it.", !busy) { hit = Some(0); } ui.add_space(12.0); if card(ui, w, 66.0, ZIP, "Overleaf .zip", "Overleaf → Menu → Download → Source. Unpacked into a new folder you choose.", !busy) { hit = Some(1); } });
                if !ol { return hit; } ui.add_space(12.0); if card(ui, 2.0 * w + 12.0, 51.0, SYNC, "Overleaf project, kept in sync", "Work locally in rustyCortex, exchange changes with colleagues on Overleaf at the click of a button (Overleaf Git integration).", !busy) { hit = Some(2); } hit });
            match hit { Some(0) => self.folder(s), Some(1) => self.zip(s), Some(_) => return DlgResult::Ok(Imported::Overleaf), None => {} }
            if d.foot(&[B::new("Back").enabled(!busy)]).is_some() { DlgResult::Cancel } else { DlgResult::Open }
        }, |c| c.any() && !busy)
    }
    fn folder(&mut self, s: &Settings) {
        self.busy = true; let start = if s.last_loc.is_empty() { "~".into() } else { s.last_loc.clone() }; let sys = self.sys.clone();
        self.jobs.spawn(move || match sys.pick(&Pick::folder("Choose the project folder", &start)) { Some(d) => { let a = analyze(&d); Msg::Found(d, false, Box::new(a)) } None => Msg::None });
    }
    fn zip(&mut self, s: &Settings) {
        self.busy = true; let start = if s.last_loc.is_empty() { s.root.clone() } else { s.last_loc.clone() }; let sys = self.sys.clone();
        self.jobs.spawn_with(move |tx| {
            let zip = sys.pick(&Pick::File { title: "Choose the .zip from Overleaf".into(), start: paths::home().join("Downloads"), kind: "Zip archive".into(), ext: vec!["zip".into()] });
            let Some((zip, parent)) = zip.and_then(|z| Some((z, sys.pick(&Pick::folder("Where should the project folder be created?", &start))?))) else { tx.send(Msg::None); return };
            tx.send(Msg::Unpacking);
            match import::unpack_zip(&zip, &parent) { Err(e) => { tx.send(Msg::Failed(e)); } Ok(d) => { tx.send(Msg::Parent(paths::norm(&parent))); let a = analyze(&d); tx.send(Msg::Found(d, true, Box::new(a))); } }
        });
    }
    fn review(&mut self, ctx: &Context) -> DlgResult<Imported> {
        let Some(r) = &mut self.review else { return DlgResult::Open }; let (mut back, mut go) = (false, false); let busy = self.busy; let t = th(ctx); let a = &r.a; let src = if r.zip { "Overleaf" } else { a.source }; let path = paths::tilde(&paths::norm(&r.dir));
        let res = frame::run(ctx, "import-review", frame::WIDE, |d| {
            d.head(&format!("Import “{}”", util::base_name(&paths::norm(&r.dir))).replace('*', "∗"), &(if src.is_empty() { path } else { format!("{src} project · {path}") }).replace('*', "∗"));
            d.body(|ui| {
                frame::fld(ui, "Main document", |ui| { let o: Vec<(String, &str)> = a.mains.iter().map(|m| (m.clone(), m.as_str())).collect(); frame::select(ui, "im-main", &mut r.main, &o); if a.mains.len() > 1 { ui.add_space(5.0); frame::hint(ui, "Several files have \\documentclass — the one with \\begin{document} and the most \\input is suggested."); } });
                frame::fld(ui, "Compiler", |ui| { frame::select(ui, "im-engine", &mut r.engine, &[("pdflatex".into(), "pdfLaTeX (fastest)"), ("xelatex".into(), "XeLaTeX"), ("lualatex".into(), "LuaLaTeX")]); ui.add_space(5.0); frame::hint(ui, &format!("Detected: {} ({}). Saved for this project only.", a.engine, a.why)); });
                let n = a.root_junk.len();
                if n > 0 { frame::check(ui, &mut r.junk, &format!("Move {n} old build file{} ({}{}) to the Recycle Bin", if n > 1 { "s" } else { "" }, a.root_junk[..n.min(3)].join(", "), if n > 3 { " …" } else { "" }), ""); ui.add_space(4.0); frame::hint(ui, "rustyCortex builds outside the project folder, so these are no longer needed."); ui.add_space(10.0); }
                let o = if a.out_dir.is_empty() { String::new() } else { format!(" VS Code builds into *{}*; that stays untouched.", a.out_dir.replace('*', "∗")) };
                frame::para(ui, &format!("Nothing else is changed: rustyCortex only adds a small *.cortex.json*{}.{o}", if r.zip { "" } else { " (VS Code keeps working as before)" }), font(13.5), t.ink, 20.0);
            });
            match d.foot(&[B::new("Back").enabled(!busy), B::pri("Import & open").enabled(!busy)]) { Some(0) => back = true, Some(_) => go = true, None => {} } DlgResult::Open
        }, |c| c.any() && !busy);
        if go { self.busy = true; let (dir, main, engine, a, junk) = (r.dir.clone(), r.main.clone(), r.engine.clone(), r.a.clone(), r.junk); self.jobs.spawn(move || Msg::Done(import::finish_import(&dir, &main, &engine, src, &a, junk).map(|_| paths::norm(&dir)).map_err(|e| e.to_string()))); }
        if back { self.review = None; } res
    }
}
const ZIP: &str = r#"<path d="M5 3h9l5 5v13H5z"/><path d="M10 3v2M12 5v2M10 7v2M12 9v2"/><rect x="9.5" y="12" width="3" height="4" rx="1"/>"#;
const SYNC: &str = r#"<path d="M4 12a8 8 0 0 1 14-5"/><path d="M20 12a8 8 0 0 1-14 5"/><path d="M18 3v4h-4"/><path d="M6 21v-4h4"/>"#;
/// `.stc` as a button.
fn card(ui: &mut Ui, w: f32, h: f32, icon: &str, title: &str, text: &str, on: bool) -> bool {
    let t = th(ui.ctx()); let (q, resp) = ui.allocate_exact_size(vec2(w, h), if on { Sense::click() } else { Sense::hover() }); let resp = resp.on_hover_cursor(CursorIcon::PointingHand); resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, title));
    let hv = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() && on, 0.2); let q = q.translate(vec2(0.0, -2.0 * hv)); let p = ui.painter(); let o = if on { 1.0 } else { 0.5 }; if hv > 0.0 { let mut x = t.shadow(t.sh2); x.color = alpha(x.color, hv); p.add(x.as_shape(q, CornerRadius::same(14))); }
    p.rect(q, 14, t.raise, Stroke::new(1.0, t.line), StrokeKind::Inside); icon_at(p, Rect::from_center_size(pos2(q.left() + 16.5, q.top() + 17.5), Vec2::splat(14.0)), icon, alpha(t.acc, o)); p.text(pos2(q.left() + 28.0, q.top() + 17.5), Align2::LEFT_CENTER, title, font_w(12.5, 700), alpha(t.ink, o));
    let mut j = text::LayoutJob::default(); j.wrap.max_width = w - 18.0; j.append(text, 0.0, TextFormat { font_id: font(11.0), color: alpha(t.mut_(), o), line_height: Some(14.8), ..Default::default() }); p.galley(pos2(q.left() + 9.0, q.top() + 26.0), p.layout_job(j), t.mut_());
    if resp.has_focus() { rc_ui::focus_ring(p, q, 14); } resp.clicked()
}
