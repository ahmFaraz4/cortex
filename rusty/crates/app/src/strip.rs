//! Project tabs: Home button, one tab per open project, "+". Drawn inside the toolbar of the visible view.
use crate::g::*;
use egui::*;
use rc_ui::{alpha, elided, font_w, icon_at, icon_btn_sized, icons, th};

const HOME: &str = r#"<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9.5V20a1 1 0 0 0 1 1h4v-6h4v6h4a1 1 0 0 0 1-1V9.5"/>"#;
#[derive(Default)]
pub struct Strip { scroll: f32, /// active tab and room for the tabs in the last frame
    seen: (Option<u64>, f32), drag: Option<u64>, born: Vec<(u64, f64)> }
impl Strip {
    /// Uses at most the width that is left in `ui`.
    pub fn ui(&mut self, ui: &mut Ui, g: &mut G) {
        let t = th(ui.ctx()); ui.spacing_mut().item_spacing.x = 5.0;
        let h = icon_btn_sized(ui, HOME, g.home, "Home (Ctrl+Shift+H)", 18.0, 5.0); g.name(|| "home".into(), h.rect); if h.clicked() { g.act(0, Act::Home); }
        let (r, _) = ui.allocate_exact_size(vec2(7.0, 18.0), Sense::hover()); ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, t.line2));
        let max_w = if g.narrow <= 900.0 { 140.0 } else { 220.0 }; let many = g.tabs.len() > 1;
        let tabs = g.tabs.clone();
        let gal: Vec<_> = tabs.iter().map(|x| { let on = Some(x.id) == g.active && !g.home; let name = if x.name.is_empty() { "New project" } else { &x.name }; elided(ui.painter(), name, font_w(12.5, if on { 600 } else { 500 }), t.ink, max_w - 60.0) }).collect();
        let w: Vec<f32> = gal.iter().map(|x| x.size().x + 60.0).collect(); let total: f32 = w.iter().sum::<f32>() + 5.0 * w.len().max(1) as f32;
        let room = (ui.available_width() - 34.0).max(40.0); let vis = total.min(room);
        let (area, _) = ui.allocate_exact_size(vec2(vis, 36.0), Sense::hover());
        if ui.rect_contains_pointer(area) && total > room { let d = ui.input(|i| i.smooth_scroll_delta()); self.scroll -= if d.x.abs() > d.y.abs() { d.x } else { d.y }; }
        // better than old: the active tab does not stay cut off
        if self.seen != (g.active, vis) { self.seen = (g.active, vis); if let Some(i) = tabs.iter().position(|x| Some(x.id) == g.active) { let a = w[..i].iter().sum::<f32>() + 5.0 * i as f32; self.scroll = self.scroll.min(a).max(a + w[i] - vis); } }
        self.scroll = self.scroll.clamp(0.0, (total - vis).max(0.0));
        let p = ui.painter().with_clip_rect(area.expand(3.0)); let ptr = ui.input(|i| i.pointer.latest_pos()); let mut over = None;
        let mut x = area.left() - self.scroll;
        for (i, tab) in tabs.iter().enumerate() {
            let mut r = Rect::from_min_size(pos2(x, area.center().y - 15.0), vec2(w[i], 30.0)); x += w[i] + 5.0;
            let (on, sel) = (Some(tab.id) == g.active && !g.home, g.sel.len() > 1 && g.sel.contains(&tab.id));
            let q = ui.interact(r.intersect(area), Id::unique(("ptab", tab.id)), Sense::click_and_drag());
            let xr = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), Vec2::splat(20.0)); let xq = ui.interact(xr.intersect(area), Id::unique(("ptabx", tab.id)), Sense::click()).on_hover_text("Close (Ctrl+W)");
            g.name(|| format!("ptab:{}", tab.name), r.intersect(area)); g.name(|| format!("ptabx:{}", tab.name), xr);
            let hov = q.hovered() || xq.hovered();
            let born = match self.born.iter().find(|b| b.0 == tab.id) { Some(b) => b.1, None => { self.born.push((tab.id, g.now)); g.now } };
            let age = if g.calm { 1.0 } else { ((g.now - born) / 0.3).min(1.0) as f32 }; if age < 1.0 { ui.ctx().request_repaint(); }
            let lift = ui.ctx().animate_bool_with_time(q.id.with("h"), hov, if g.calm { 0.0 } else { 0.14 });
            let ink = alpha(if on || hov { t.ink } else { t.mut_() }, age); r = r.translate(vec2(0.0, 6.0 * (1.0 - age).powi(2) - lift));
            if on { p.add(t.shadow(t.sh1).as_shape(r, 10)); p.rect(r, 10.0, alpha(t.raise, age), Stroke::new(1.0, t.line2), StrokeKind::Outside); } else if hov { p.rect_filled(r, 10.0, t.hov); }
            if sel { p.rect(r, 10.0, alpha(t.acc, 0.10), Stroke::new(1.0, alpha(t.acc, 0.55)), StrokeKind::Inside); }
            dot(&p, pos2(r.left() + 14.5, r.center().y), 7.0, tab.dot, g.now, false);
            p.galley_with_override_text_color(pos2(r.left() + 26.0, r.center().y - gal[i].size().y / 2.0), gal[i].clone(), ink);
            let xr = xr.translate(vec2(0.0, -lift)); if xq.hovered() { p.rect_filled(xr, 7.0, t.hov); }
            icon_at(&p, Rect::from_center_size(xr.center(), Vec2::splat(12.0)), icons::CLOSE, alpha(if xq.hovered() { t.ink } else { t.mut_() }, if on || hov { 1.0 } else { 0.45 }));
            if self.drag.is_some_and(|d| d != tab.id) && ptr.is_some_and(|c| r.contains(c)) { over = Some(tab.id); p.rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 2.0, t.acc); }
            let m = ui.input(|i| i.modifiers);
            if xq.clicked() || q.middle_clicked() { g.act(0, Act::CloseTab(tab.id)); }
            else if q.clicked() { g.act(0, if m.command || m.shift { Act::Select(tab.id, m.command, m.shift) } else { Act::Activate(tab.id) }); }
            else if q.secondary_clicked() { g.act(0, Act::TabMenu(Some(tab.id), m.command)); }
            if q.drag_started_by(PointerButton::Primary) { self.drag = Some(tab.id); }
            if self.drag.is_none() { q.on_hover_text(format!("{}{}", rc_core::paths::norm(tab.dir.as_ref()), if many { " — Ctrl+click another tab, then right-click → Side by side" } else { "" })); }
        }
        if let Some(d) = self.drag { ui.ctx().set_cursor_icon(CursorIcon::Grabbing); if ui.input(|i| i.pointer.any_released() || !i.pointer.any_down()) { if let Some(o) = over { g.act(0, Act::MoveTab(d, o)); } self.drag = None; } }
        // the icon of "+" turns by 90° under the mouse
        let (r, q) = ui.allocate_exact_size(vec2(27.0, 27.0), Sense::click()); let q = q.on_hover_text("Home: open or create a project (Ctrl+T)"); g.name(|| "plus".into(), r);
        let a = ui.ctx().animate_bool_with_time_and_easing(q.id, q.hovered(), if g.calm { 0.0 } else { 0.35 }, emath::easing::back_out);
        if q.hovered() { ui.painter().rect_filled(r, 8.0, t.hov); }
        icons::icon_rot(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(17.0)), icons::PLUS, if q.hovered() { t.ink } else { t.mut_() }, a * std::f32::consts::FRAC_PI_2);
        if q.clicked() { g.act(0, Act::Home); }
        let rest = ui.available_rect_before_wrap(); if ui.interact(rest, Id::unique("ptabs-rest"), Sense::click()).secondary_clicked() { g.act(0, Act::TabMenu(None, false)); }
    }
}
