//! "Projects" (`projectsDlg`): the recent projects and the other folders of the default location, over an open project.
use crate::{frame::{self, DlgResult, B}, home::{fmt_time, HomeAction}, sys::{Pick, Sys}};
use egui::*;
use rc_core::{paths, util, Jobs, Settings};
use rc_project::home::{self as list, Row};
use rc_ui::{alpha, elided, font, font_w, icon_at, icons, th};

#[derive(Clone, Debug, PartialEq)]
pub enum Projects { /// open this folder
    Open(String), /// close the current project
    Close, /// go on with the New project dialog
    New, /// go on with the Import dialog
    Import }
enum Msg { Rows(Vec<Row>), Picked(Option<String>) }
pub struct ProjectsDlg { rows: Option<Vec<Row>>, q: String, current: Option<(String, String)>, picking: bool, jobs: Jobs<Msg>, sys: Sys }
impl ProjectsDlg {
    /// `current`: name and folder of the open project.
    pub fn new(ctx: &Context, s: &Settings, current: Option<(String, String)>, sys: Sys) -> Self {
        let d = ProjectsDlg { rows: None, q: String::new(), current, picking: false, jobs: Jobs::new(frame::waker(ctx)), sys }; let (r, root) = (s.recent.clone(), s.root.clone());
        d.jobs.spawn(move || Msg::Rows(list::project_list(&r, &root))); d
    }
    pub fn ui(&mut self, ctx: &Context, s: &mut Settings, out: &mut Vec<HomeAction>) -> DlgResult<Projects> {
        let mut res = None;
        for m in self.jobs.poll() { match m { Msg::Rows(r) => self.rows = Some(r), Msg::Picked(p) => { self.picking = false; res = p.map(Projects::Open); } } }
        let t = th(ctx); let picking = self.picking;
        let r = frame::run(ctx, "projects", frame::WIDE, |d| {
            d.head("Projects", "Projects live wherever you put them — e.g. in your module folders. Recently opened projects are listed here."); if d.fresh { frame::focus(ctx, "projects-q"); }
            d.body(|ui| {
                let w = ui.available_width(); frame::search(ui, "projects-q", &mut self.q, "Search projects", w); ui.add_space(10.0); let q = self.q.to_lowercase(); let mut remove = None;
                let Some(rows) = &self.rows else { ui.add_space(60.0); return };
                let l: Vec<&Row> = rows.iter().filter(|r| format!("{}{}", r.name, r.path).to_lowercase().contains(&q)).collect();
                if l.is_empty() { ui.add_space(24.0); ui.vertical_centered(|ui| ui.label(RichText::new(if rows.is_empty() { "No projects yet. Create one, or open an existing LaTeX folder." } else { "No match." }).font(font(14.0)).color(t.mut_()))); ui.add_space(24.0); }
                for r in l { match row(ui, r, w) { None => {} Some(Hit::Open) if !r.ok => out.push(HomeAction::Toast("That folder no longer exists".into())), Some(Hit::Open) => res = Some(Projects::Open(r.path.clone())), Some(Hit::Show) => out.push(HomeAction::ShowFolder(r.path.clone())), Some(Hit::Remove) => remove = Some(r.path.clone()) } }
                if let Some(p) = remove { s.recent.retain(|r| !paths::same(&r.path, &p)); out.push(HomeAction::Save); if let Some(r) = &mut self.rows { r.retain(|r| r.path != p); } }
            });
            let mut b = vec![]; let tip; if let Some((n, _)) = &self.current { tip = format!("Close {n}"); b.push(B::new("Close project").left().tip(&tip)); }
            b.extend([B::new("Cancel"), B::new("Import…").tip("VS Code, Overleaf (.zip), TeXstudio …"), B::new("Open existing project…").enabled(!picking), B::pri("+ New project")]); let first = usize::from(self.current.is_some());
            match d.foot(&b) { None => {} Some(0) if first == 1 => res = Some(Projects::Close), Some(i) => match i - first { 0 => return DlgResult::Cancel, 1 => res = Some(Projects::Import), 2 => {
                let start = match &self.current { Some((_, d)) => util::dir_of(d).to_string(), None if !s.last_loc.is_empty() => s.last_loc.clone(), None => "~".into() }; self.picking = true; let sys = self.sys.clone();
                self.jobs.spawn(move || Msg::Picked(sys.pick(&Pick::folder("Open existing project", &start)).map(|p| paths::norm(&p)))); }
                _ => res = Some(Projects::New) } }
            res.take().map_or(DlgResult::Open, DlgResult::Ok)
        }, |c| c.any() && !picking);
        r
    }
}
enum Hit { Open, Show, Remove }
fn row(ui: &mut Ui, e: &Row, w: f32) -> Option<Hit> {
    let t = th(ui.ctx()); let (r, resp) = ui.allocate_exact_size(vec2(w, 56.5), Sense::click()); ui.add_space(3.0); let resp = resp.on_hover_cursor(CursorIcon::PointingHand); resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, &e.name));
    if !ui.is_rect_visible(r) { return None; } let h = ui.ctx().animate_bool_with_time(resp.id, resp.contains_pointer(), 0.15); let r = r.translate(vec2(3.0 * h, 0.0)); let p = ui.painter().clone(); let c = |x: Color32| alpha(x, if e.ok { 1.0 } else { 0.5 }); let cy = r.center().y;
    p.rect_filled(r, 12, alpha(t.hov, h)); icon_at(&p, Rect::from_center_size(pos2(r.left() + 20.0, cy), Vec2::splat(16.0)), icons::FOLDER, c(t.ink));
    let mut x = r.right() - 12.0; let mut hit = None;
    for (tip, ic, a, on) in [("Remove from this list (files stay)", icons::CLOSE, Hit::Remove, true), ("Show in folder", crate::home::WEB, Hit::Show, e.ok)] { if !on { continue; }
        let b = Rect::from_min_size(pos2(x - 25.0, cy - 13.0), vec2(25.0, 26.0)); x -= 27.0; let q = ui.interact(b, resp.id.with(tip), Sense::click()).on_hover_cursor(CursorIcon::PointingHand); q.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{tip}: {}", e.name)));
        if q.hovered() { p.rect_filled(b, 8, t.hov); } icon_at(&p, Rect::from_center_size(b.center(), Vec2::splat(if tip.starts_with('S') { 14.0 } else { 12.0 })), ic, c(if q.hovered() { t.ink } else { t.mut_() })); if q.has_focus() { rc_ui::focus_ring(&p, b, 8); } if q.clicked() { hit = Some(a); } q.on_hover_text(tip); }
    let d = p.layout_no_wrap(if e.ok { fmt_time(e.t) } else { "folder missing".into() }, font(12.0), c(t.mut_())); x -= 8.0 + d.size().x; p.galley(pos2(x, cy - d.size().y / 2.0), d, t.mut_());
    let l = r.left() + 38.0; let w = x - 10.0 - l; let g = elided(&p, &e.name, font_w(13.5, 600), c(t.ink), w); p.galley(pos2(l, cy - 9.0 - g.size().y / 2.0), g, t.ink);
    let g = elided(&p, &paths::tilde(util::dir_of(&e.path)), font(11.5), c(t.mut_()), w); p.galley(pos2(l, cy + 10.0 - g.size().y / 2.0), g, t.mut_());
    if resp.has_focus() { rc_ui::focus_ring(&p, r, 12); } hit.or_else(|| resp.clicked().then_some(Hit::Open))
}
