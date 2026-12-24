//! The file panel: tree, drop zone, outline and its menus.
use crate::{g::*, layout::Pane, proj::{Msg, Proj}};
use egui::*;
use rc_core::util;
use rc_project::Node;
use rc_ui::*;
use std::collections::HashSet;

pub const FILE: &str = r#"<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/>"#;
const IMG: &str = r#"<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="2"/><path d="m21 17-5-5-9 8"/>"#;
const REN: &str = r#"<path d="M4 20h4L19 9l-4-4L4 16z"/>"#;
const DEL: &str = r#"<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>"#;
const STAR: &str = r#"<path d="m12 3 2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z"/>"#;
const NEWF: &str = r#"<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5M12 11v6M9 14h6"/>"#;
const NEWD: &str = r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M12 10v6M9 13h6"/>"#;
const UP: &str = r#"<path d="M12 16V4M7 9l5-5 5 5M4 20h16"/>"#;
const REVEAL: &str = r#"<path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>"#;
const REFRESH: &str = r#"<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"/>"#;
pub fn reveal_label() -> &'static str { if cfg!(windows) { "Show in Explorer" } else { "Show in file manager" } }

pub struct Row { pub rel: String, pub name: String, pub dir: bool, pub depth: usize }
#[derive(Default)]
pub struct Side { /// open folders
    pub open: HashSet<String>, /// folder for new files ("" = project)
    pub sel: String, pub rows: Vec<Row>, /// folder opened just now: its rows slide in
    pub fresh: Option<(String, f64)>, /// row to scroll to
    pub show: Option<String> }
fn flat(l: &[Node], depth: usize, open: &HashSet<String>, out: &mut Vec<Row>) { for n in l { out.push(Row { rel: n.rel.clone(), name: n.name.clone(), dir: n.dir, depth }); if n.dir && open.contains(&n.rel) { flat(&n.kids, depth + 1, open, out); } } }
/// Dots of a header that can be dragged, and its title.
pub fn grip(ui: &mut Ui, title: &str, tip: &str) -> Response {
    let t = th(ui.ctx()); let g = ui.painter().layout_no_wrap(title.to_uppercase(), font_w(11.0, 700), t.mut_()); let (r, q) = ui.allocate_exact_size(vec2(14.0 + g.size().x, 20.0), Sense::click_and_drag());
    for i in 0..6 { ui.painter().circle_filled(pos2(r.left() + 1.5 + (i % 2) as f32 * 4.0, r.center().y - 4.0 + (i / 2) as f32 * 4.0), 1.1, alpha(t.mut_(), 0.8)); }
    ui.painter().galley(pos2(r.left() + 13.0, r.center().y - g.size().y / 2.0), g, t.mut_()); if q.hovered() { ui.ctx().set_cursor_icon(CursorIcon::Grab); } q.on_hover_text(tip)
}
impl Proj {
    pub fn side_ui(&mut self, ui: &mut Ui, r: Rect, g: &mut G) {
        let t = th(ui.ctx()); let id = self.id; ui.painter().rect_filled(r, 0.0, t.side); g.name(|| "side".into(), r);
        let bg = ui.interact(r, ui.scope_id().with("sidebg"), Sense::click());
        let head = Rect::from_min_size(r.min, vec2(r.width(), 42.0)); let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(head.min + vec2(12.0, 3.0), head.max - vec2(8.0, 0.0))).layout(Layout::left_to_right(Align::Center))); let u = &mut u; u.spacing_mut().item_spacing.x = 2.0;
        let q = grip(u, "Files", "Drag to move the file panel"); g.name(|| "grip:side".into(), q.rect); if q.drag_started() { g.drag = Some(Drag::Pane(id, Pane::Side)); }
        if self.half.is_some() && r.right() - u.cursor().left() > 200.0 { let w = r.right() - u.cursor().left() - 6.0 * 27.0 - 14.0; let gl = elided(u.painter(), &self.name, font_w(11.0, 600), t.acc, w); let (x, _) = u.allocate_exact_size(gl.size(), Sense::hover()); u.painter().galley(x.min, gl, t.acc); }
        u.with_layout(Layout::right_to_left(Align::Center), |u| { u.spacing_mut().item_spacing.x = 2.0;
            for (n, svg, tip, a) in [("rfBtn", REFRESH, "Refresh", Act::Refresh), ("rvBtn", REVEAL, "Show project folder", Act::Explorer(self.main.clone())), ("upBtn", UP, "Upload files (or drag & drop)", Act::Upload), ("ndBtn", NEWD, "New folder", Act::NewFolder(None)), ("nfBtn", NEWF, "New file", Act::NewFile(None)), ("hideSide", icons::CHEVRON_LEFT, "Hide sidebar (Ctrl+B)", Act::ToggleSide)] {
                let q = icon_btn_sized(u, svg, false, tip, 15.0, 6.5); g.name(|| n.into(), q.rect); if q.clicked() { g.act(id, a); }
            } });
        // outline at the bottom, drop zone above it, the tree takes the rest
        let oh = if self.outline.is_empty() { 34.0 } else { self.outline.len() as f32 * 27.0 + 9.0 }.min(r.height() * 0.34); let out = Rect::from_min_max(pos2(r.left(), r.bottom() - oh), r.max); let ohead = Rect::from_min_size(pos2(r.left(), out.top() - 38.0), vec2(r.width(), 38.0));
        let dz = ui.painter().layout("Drop files here · drag images into the editor".into(), font(12.0), t.mut_(), r.width() - 44.0); let dzr = Rect::from_min_max(pos2(r.left() + 10.0, ohead.top() - 10.0 - dz.size().y - 20.0), pos2(r.right() - 10.0, ohead.top() - 10.0));
        if dzr.top() > head.bottom() + 40.0 { dashed(ui.painter(), dzr, 12.0, Stroke::new(1.5, t.line2)); let p = pos2(dzr.center().x, dzr.center().y - dz.size().y / 2.0); let mut j = (*dz).clone().job.as_ref().clone(); j.halign = Align::Center; let gl = ui.painter().layout_job(j); ui.painter().galley(p, gl, t.mut_()); }
        let tree = Rect::from_min_max(pos2(r.left(), head.bottom()), pos2(r.right(), if dzr.top() > head.bottom() + 40.0 { dzr.top() - 6.0 } else { ohead.top() })); self.tree_ui(ui, tree, g);
        ui.painter().text(pos2(ohead.left() + 12.0, ohead.center().y + 1.0), Align2::LEFT_CENTER, "OUTLINE", font_w(11.0, 700), t.mut_()); self.outline_ui(ui, out, g);
        if bg.secondary_clicked() { let m = self.side_menu(g); g.popup(id, m); }
    }
    fn tree_ui(&mut self, ui: &mut Ui, r: Rect, g: &mut G) {
        if self.side.rows.is_empty() && !self.tree.is_empty() { flat(&self.tree, 0, &self.side.open, &mut self.side.rows); }
        let t = th(ui.ctx()); let id = self.id; let ptr = ui.input(|i| i.pointer.latest_pos()).filter(|p| r.contains(*p)); let mut drop: Option<String> = None;
        let mut u = ui.new_child(UiBuilder::new().id_salt("tree").max_rect(r)); let u = &mut u; u.set_clip_rect(r.intersect(u.clip_rect())); u.spacing_mut().item_spacing = Vec2::ZERO; g.name(|| "tree".into(), r);
        if self.tree.is_empty() { let gl = u.painter().layout_no_wrap("Empty project".into(), font(12.0), t.mut_()); let x = Rect::from_min_size(r.min + vec2(10.0, 6.0), vec2(r.width() - 20.0, 34.0)); dashed(u.painter(), x, 12.0, Stroke::new(1.5, t.line2)); u.painter().galley(x.center() - gl.size() / 2.0, gl, t.mut_()); }
        let show = self.side.show.take().and_then(|s| self.side.rows.iter().position(|x| x.rel == s)); let anim = self.side.fresh.as_ref().map(|(f, t0)| (format!("{f}/"), ((g.now - t0) / 0.2) as f32)).filter(|x| x.1 < 1.0 && !g.calm); if anim.is_some() { u.ctx().request_repaint(); } else { self.side.fresh = None; }
        let external = g.hover_files; let n = self.side.rows.len(); let mut acts = vec![]; let mut menu = None;
        ScrollArea::vertical().id_salt(("tree", id)).auto_shrink(false).show_rows(u, 30.0, n, |u, range| {
            if let Some(i) = show && !range.contains(&i) { let y = u.min_rect().top() + (i as f32 - range.start as f32) * 30.0; u.scroll_to_rect(Rect::from_min_size(pos2(r.left(), y), vec2(1.0, 30.0)), Some(Align::Center)); }
            for i in range {
                let x = &self.side.rows[i]; let (row, _) = u.allocate_exact_size(vec2(u.available_width(), 30.0), Sense::hover()); let b = Rect::from_min_max(row.min + vec2(8.0, 0.0), row.max - vec2(8.0, 0.0)); let q = u.interact(b, Id::unique(("row", id, &x.rel)), Sense::click_and_drag()); g.name(|| format!("row:{}", x.rel), b);
                let ext = util::ext_of(&x.rel); let main = x.rel == self.main; let on = if x.dir { self.side.sel == x.rel } else { self.cur.as_deref() == Some(&x.rel) }; let over = q.contains_pointer() && g.drag.is_none(); let a = u.ctx().animate_bool_with_time(q.id, over, if g.calm { 0.0 } else { 0.15 }); let p = u.painter().clone();
                let op = anim.as_ref().filter(|x2| x.rel.starts_with(&x2.0)).map_or(1.0, |x| x.1); let col = |c: Color32| if op < 1.0 { alpha(c, op) } else { c }; let b = b.translate(vec2(a * 2.0, (op - 1.0) * 6.0));
                if on { p.rect_filled(b, 9.0, t.sel); let c = p.with_clip_rect(Rect::from_min_size(b.min, vec2(3.0, 30.0)).intersect(p.clip_rect())); c.rect_filled(b, 9.0, t.acc); } else if a > 0.0 { p.rect_filled(b, 9.0, alpha(t.hov, a)); }
                let cy = b.center().y; let mut xx = b.left() + 6.0 + x.depth as f32 * 14.0;
                if x.dir { let o = u.ctx().animate_bool_with_time(q.id.with("car"), self.side.open.contains(&x.rel), if g.calm { 0.0 } else { 0.2 }); icons::icon_rot(&p, Rect::from_center_size(pos2(xx + 6.0, cy), Vec2::splat(12.0)), icons::CHEVRON_RIGHT, col(t.mut_()), o * std::f32::consts::FRAC_PI_2); }
                xx += 18.0; let (svg, c) = if x.dir { (icons::FOLDER, t.mut_()) } else if util::is_img(&x.rel) { (IMG, rgb(0x3b82f6)) } else { (FILE, match ext.as_str() { "tex" => rgb(0x14b8a6), "bib" => rgb(0xe0a30b), _ => t.mut_() }) }; icon_at(&p, Rect::from_center_size(pos2(xx + 8.0, cy), Vec2::splat(16.0)), svg, col(c)); xx += 22.0;
                // buttons keep their place, so names do not move under the mouse
                let mut btns: Vec<(&str, &str, &str, Act)> = vec![]; if ext == "tex" && !main && !x.dir { btns.push(("main", STAR, "Set as main document", Act::SetMain(x.rel.clone()))); } btns.push(("ren", REN, "Rename", Act::Rename(x.rel.clone()))); btns.push(("del", DEL, "Move to Trash", Act::Trash(x.rel.clone())));
                let mut right = b.right() - 8.0; let mut left = right - btns.len() as f32 * 22.0; let mut hot = false;
                if over { for (n, svg, tip, act) in btns { let br = Rect::from_min_size(pos2(left, cy - 11.0), Vec2::splat(22.0)); left += 22.0; let bq = u.interact(br, q.id.with(n), Sense::click()); g.name(|| format!("{n}:{}", x.rel), br); if bq.hovered() { hot = true; p.rect_filled(br, 6.0, t.hov); } icon_at(&p, br.shrink(3.0), svg, if bq.hovered() { t.ink } else { t.mut_() }); if bq.clicked() { acts.push(act); } bq.on_hover_text(tip); } }
                right -= if ext == "tex" && !main && !x.dir { 66.0 } else { 44.0 } + 6.0;
                if main { let gl = p.layout_no_wrap("MAIN".into(), font_w(9.5, 700), col(t.acc)); let m = Rect::from_min_size(pos2(right - gl.size().x - 12.0, cy - 8.0), vec2(gl.size().x + 12.0, 16.0)); p.rect_filled(m, 6.0, alpha(t.acc, 0.14)); p.galley(m.center() - gl.size() / 2.0, gl, t.acc); right = m.left() - 6.0; }
                let gl = elided(&p, &x.name, font(13.5), t.ink, (right - xx).max(12.0)); p.galley_with_override_text_color(pos2(xx, cy - gl.size().y / 2.0), gl, col(t.ink));
                let target = if x.dir { x.rel.clone() } else { util::dir_of(&x.rel).to_string() };
                if ptr.is_some_and(|p| row.contains(p)) && g.drag.is_some() { drop = Some(target.clone()); } if external.is_some_and(|p| row.contains(p) && r.contains(p)) { g.hover_dir = Some(if x.dir { x.rel.clone() } else { String::new() }); }
                if hot { continue; }
                if q.clicked() { if x.dir { acts.push(Act::Toggle(x.rel.clone())); } else { self.side.sel = target; acts.push(Act::Open(x.rel.clone())); } } else if q.secondary_clicked() { menu = Some(i); } else if q.drag_started_by(PointerButton::Primary) { g.drag = Some(Drag::File { proj: id, rel: x.rel.clone(), dir: x.dir }); }
                if q.hovered() { u.ctx().set_cursor_icon(CursorIcon::PointingHand); let tip = if x.dir { "" } else if util::is_img(&x.rel) || ext == "pdf" { "Drag into the editor to insert it as a figure" } else if ext == "tex" { "Drag into the editor to insert \\input" } else { "" }; if !tip.is_empty() { q.on_hover_text(tip); } }
            }
        });
        for a in acts { g.act(id, a); } if let Some(i) = menu { let m = self.row_menu(i); g.popup(id, m); }
        // a file or folder is moved inside the tree
        let mark = if let Some(Drag::File { proj, rel, .. }) = &g.drag && *proj == id && ptr.is_some() { let d = drop.unwrap_or_default(); if rc_project::ops::drop_ok(rel, &d) { if ui.input(|i| i.pointer.any_released()) { let to = util::join_rel(&d, util::base_name(rel)); let a = Act::MoveInto(rel.clone(), to); g.drag = None; g.act(id, a); } Some(d) } else { ui.ctx().set_cursor_icon(CursorIcon::NoDrop); None } } else { g.hover_dir.clone().filter(|_| external.is_some_and(|p| r.contains(p))) };
        if let Some(d) = mark { let x = if d.is_empty() { Some(r) } else { g.names.is_none().then_some(()).and(None).or_else(|| ui.ctx().read_response(Id::unique(("row", id, &d))).map(|q| q.rect)) }; if let Some(x) = x { dashed(ui.painter(), x.intersect(r).shrink(1.0), 9.0, Stroke::new(2.0, t.acc)); } }
    }
    fn outline_ui(&mut self, ui: &mut Ui, r: Rect, g: &mut G) {
        let t = th(ui.ctx()); ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, t.line)); g.name(|| "outline".into(), r); let id = self.id; let mut u = ui.new_child(UiBuilder::new().id_salt("outl").max_rect(r)); let u = &mut u; u.set_clip_rect(r.intersect(u.clip_rect())); u.spacing_mut().item_spacing = Vec2::ZERO;
        let bg = u.interact(r, u.scope_id().with("bg"), Sense::click()); if self.outline.is_empty() { u.painter().text(r.min + vec2(17.0, 17.0), Align2::LEFT_CENTER, "No sections in this file", font(12.0), t.mut_()); } let mut row = None;
        ScrollArea::vertical().id_salt(("outline", id)).auto_shrink(false).show_rows(u, 27.0, self.outline.len(), |u, range| for i in range {
            let o = &self.outline[i]; let (x, q) = u.allocate_exact_size(vec2(u.available_width(), 27.0), Sense::click()); let b = x.shrink2(vec2(8.0, 0.0)); let h = q.hovered(); g.name(|| format!("sec:{}", o.text), b); let a = u.ctx().animate_bool_with_time(q.id, h, if g.calm { 0.0 } else { 0.15 }); let b = b.translate(vec2(2.0 * a, 0.0)); if h { u.painter().rect_filled(b, 8.0, t.hov); u.ctx().set_cursor_icon(CursorIcon::PointingHand); }
            let pad = 8.0 + o.level as f32 * 12.0; let gl = elided(u.painter(), &o.text, font(13.5), t.mut_(), b.width() - pad - 9.0); u.painter().galley_with_override_text_color(pos2(b.left() + pad, b.center().y - gl.size().y / 2.0), gl, if h { t.ink } else { t.mut_() });
            if q.clicked() { g.act(id, Act::Section(i)); } else if q.secondary_clicked() { row = Some(i); }
        });
        if row.is_some() || bg.secondary_clicked() { let mut m = vec![]; if let Some(i) = row { m.push(MenuItem::new("Go to section", Act::Section(i))); m.push(MenuItem::Sep); } m.push(MenuItem::new("Hide file sidebar", Act::ToggleSide)); g.popup(id, m); }
    }
    fn row_menu(&mut self, i: usize) -> Vec<MenuItem<Act>> {
        let x = &self.side.rows[i]; let r = x.rel.clone(); let ext = util::ext_of(&r); let mut m = vec![];
        if x.dir { m.extend([MenuItem::new("New file here…", Act::NewFile(Some(r.clone()))), MenuItem::new("New folder here…", Act::NewFolder(Some(r.clone()))), MenuItem::Sep, MenuItem::new("Rename…", Act::Rename(r.clone())), MenuItem::new("Move to Trash", Act::Trash(r.clone())), MenuItem::Sep, MenuItem::new("Copy path", Act::Copy(r.clone()))]); }
        else {
            m.push(MenuItem::new("Open", Act::Open(r.clone()))); let other = ext == "tex" && r != self.main; if other { m.push(MenuItem::new("Set as main document", Act::SetMain(r.clone()))); }
            if other || util::is_img(&r) || ext == "pdf" || ext == "eps" { m.push(MenuItem::new(if ext == "tex" { "Insert \\input{…} at cursor" } else { "Insert \\includegraphics{…} at cursor" }, Act::InsertPath(r.clone()))); }
            m.extend([MenuItem::Sep, MenuItem::new("Rename…", Act::Rename(r.clone())), MenuItem::new("Duplicate", Act::Duplicate(r.clone())), MenuItem::new("Move to Trash", Act::Trash(r.clone())).enabled(r != self.main), MenuItem::Sep, MenuItem::new("Copy path", Act::Copy(r.clone())), MenuItem::new("Open with default app", Act::OpenDefault(r.clone()))]);
        }
        m.push(MenuItem::new(reveal_label(), Act::Explorer(r))); m
    }
    fn side_menu(&self, g: &G) -> Vec<MenuItem<Act>> { vec![MenuItem::new("New file…", Act::NewFile(Some(String::new()))), MenuItem::new("New folder…", Act::NewFolder(Some(String::new()))), MenuItem::new("Refresh", Act::Refresh), MenuItem::Sep, MenuItem::new(format!("{} (project)", reveal_label()), Act::Explorer(self.main.clone())), MenuItem::new(if g.s.show_build { "Hide build folder" } else { "Show build folder" }, Act::ToggleBuild), MenuItem::Sep, MenuItem::new("Hide file sidebar", Act::ToggleSide), MenuItem::Sep, MenuItem::new("Close project", Act::CloseProject)] }
    pub fn general_menu(&self, g: &G) -> Vec<MenuItem<Act>> { vec![MenuItem::new("Recompile", Act::Compile), MenuItem::new("Clean build (recompile from scratch)", Act::Clean), MenuItem::Sep, MenuItem::new("Projects…", Act::Projects), MenuItem::new("New project…", Act::NewProject), MenuItem::new("Close project", Act::CloseProject), MenuItem::Sep, MenuItem::new(if self.side_shown(g) { "Hide file sidebar" } else { "Show file sidebar" }, Act::ToggleSide), MenuItem::new("Reset panel sizes", Act::ResetLayout), MenuItem::new(if self.comp.log { "Hide logs" } else { "Show logs" }, Act::Logs), MenuItem::new("My dictionary…", Act::Dictionary), MenuItem::new("Settings…", Act::Settings(None))] }
    /// Right click at a place in `r` without a menu of its own. Called after everything in `r` was drawn.
    pub fn general_at(&self, ui: &Ui, r: Rect, g: &mut G) {
        if g.menu.is_some() || g.modal || g.acts.iter().any(|a| matches!(a.1, Act::TabMenu(..))) { return; } let ctx = ui.ctx();
        let Some(p) = ctx.input(|i| i.pointer.secondary_clicked().then(|| i.pointer.interact_pos()).flatten()) else { return }; if r.contains(p) && ctx.layer_id_at(p).is_none_or(|l| l == ui.layer_id()) { let m = self.general_menu(g); g.popup(self.id, m); }
    }
    /// Files of another program were dropped at `at`.
    pub fn dropped(&mut self, l: Vec<std::path::PathBuf>, pdf: bool, dir: Option<String>, g: &mut G) {
        if pdf { let (p, rest): (Vec<_>, Vec<_>) = l.into_iter().partition(|p| util::ext_of(&p.to_string_lossy()) == "pdf"); if !p.is_empty() { self.jobs.spawn(move || Msg::Pick(p.iter().map(|p| rc_core::paths::norm(p)).collect())); } if !rest.is_empty() { self.act(Act::Import(rest, dir), g); } } else { self.act(Act::Import(l, dir), g); }
    }
}
/// Dashed rounded rectangle.
pub fn dashed(p: &Painter, r: Rect, rad: f32, s: Stroke) {
    let rad = rad.min(r.height() / 2.0).min(r.width() / 2.0); let q = std::f32::consts::FRAC_PI_2; let mut v = vec![];
    for (c, a0) in [(pos2(r.right() - rad, r.top() + rad), -q), (pos2(r.right() - rad, r.bottom() - rad), 0.0), (pos2(r.left() + rad, r.bottom() - rad), q), (pos2(r.left() + rad, r.top() + rad), 2.0 * q)] { for i in 0..=6 { v.push(c + Vec2::angled(a0 + q * i as f32 / 6.0) * rad); } }
    v.push(v[0]); p.extend(Shape::dashed_line(&v, s, 4.0, 3.0));
}
