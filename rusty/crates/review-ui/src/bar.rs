//! Toolbar: Overleaf button with info card, Edit / Review switch, Comments button; the scrim over the editor while a sync runs.
use crate::{date::{ago, date_time}, flows, state::{plural, State, COMMENT, INS}, OlAction, Overleaf};
use egui::*;
use rc_core::{paths, util::now_ms};
use rc_ui::{alpha, elided, focus_ring, font, font_w, icons, mix, mono, th, Kind};

#[derive(Clone, Copy, PartialEq)]
enum Look { Ok, Pend, Warn }
/// Colour, line under "Overleaf", badge.
fn look(s: &State) -> (Look, String, String) {
    let Some(x) = &s.status else { return (Look::Ok, String::new(), String::new()) };
    if x.merging { return (Look::Warn, "Conflicts to resolve".into(), "!".into()); } if x.last_error.is_some() { return (Look::Warn, "Last sync failed — retry".into(), "!".into()); }
    let n = if x.local_changes > 0 { x.local_changes } else { x.unpushed }; if n > 0 { return (Look::Pend, format!("{} to upload", plural(n, "change")), n.to_string()); }
    (Look::Ok, format!("Up to date · {}", ago(x.last_sync.unwrap_or(0.0) as i64, now_ms())), String::new())
}
/// `.btn` in small: `pad` left and right of the text.
pub(crate) fn small(ui: &mut Ui, s: &str, kind: Kind, h: f32, pad: f32, on: bool, tip: &str) -> Response {
    let t = th(ui.ctx()); let g = ui.painter().layout_no_wrap(s.into(), if kind == Kind::Primary { font_w(12.0, 600) } else { font(12.0) }, Color32::PLACEHOLDER);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * pad + 2.0, h), if on { Sense::click() } else { Sense::hover() }); resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, s));
    let hv = ui.ctx().animate_bool_with_time(resp.id, on && resp.hovered(), 0.15); let (bg, fg, line) = match kind { Kind::Primary => (mix(Color32::WHITE, t.acc, 0.1 * hv), t.accink, Color32::TRANSPARENT), Kind::Ghost => (alpha(t.hov, hv), t.ink, Color32::TRANSPARENT), _ => (mix(t.raise, t.ink, 1.0 - 0.12 * hv), t.ink, t.line) };
    let f = if on { 1.0 } else { 0.5 }; let q = if on && resp.is_pointer_button_down_on() { r.scale_from_center(0.97) } else { r }; let p = ui.painter();
    p.rect(q, 8, alpha(bg, f), Stroke::new(1.0, line), StrokeKind::Inside); if resp.has_focus() { focus_ring(p, q, 8); } p.galley(q.center() - g.size() / 2.0, g, alpha(fg, f));
    let resp = if on { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }; if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
fn badge(p: &Painter, left: f32, cy: f32, s: &str, size: f32, h: f32, bg: Color32, fg: Color32) -> f32 {
    let g = p.layout_no_wrap(s.into(), font_w(size, 700), fg); let w = (g.size().x + 8.0).max(h); let r = Rect::from_min_size(pos2(left, cy - h / 2.0), vec2(w, h)); p.rect_filled(r, 8, bg); p.galley(r.center() - g.size() / 2.0, g, fg); w
}
fn badge_w(ui: &Ui, s: &str, size: f32, h: f32) -> f32 { (ui.painter().layout_no_wrap(s.into(), font_w(size, 700), Color32::WHITE).size().x + 8.0).max(h) }

impl Overleaf {
    /// Edit / Review. Labels are hidden below 1000 px window width.
    pub fn mode(&mut self, ui: &mut Ui) {
        if !self.linked() { return; } let t = th(ui.ctx()); let lbl = ui.ctx().content_rect().width() > 1000.0; let (s, ins) = (&mut self.s, INS[t.dark as usize]); let n = s.waiting(); let cnt = if n > 0 { n.to_string() } else { String::new() };
        let tw = |ui: &Ui, x: &str| ui.painter().layout_no_wrap(x.into(), font_w(12.0, 600), Color32::WHITE).size().x; let wb = |ui: &Ui, x: &str| 35.0 + if lbl { tw(ui, x) + 6.0 } else { 0.0 };
        let (w1, w2) = (wb(ui, "Edit"), wb(ui, "Review") + if n > 0 { badge_w(ui, &cnt, 10.0, 15.0) + 6.0 } else { 0.0 });
        let (r, _) = ui.allocate_exact_size(vec2(w1 + w2 + 8.0, 34.0), Sense::hover()); ui.painter().rect(r, 11, t.field, Stroke::new(1.0, t.line), StrokeKind::Inside); let mut x = r.left() + 3.0;
        for (review, w, name, svg, tip) in [(false, w1, "Edit", icons::EDIT, "Edit: your changes are normal edits — they reach Overleaf with the next sync"), (true, w2, "Review", icons::REVIEW, "Review: every change you make is a tracked change (a suggestion) — shown at once and sent to Overleaf right away, like Reviewing mode in Overleaf")] {
            let q = Rect::from_min_size(pos2(x, r.top() + 3.0), vec2(w, 28.0)); x += w + 2.0; let resp = ui.interact(q, ui.scope_id().with(("ol-mode", review)), Sense::click()); let on = s.review == review; resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, name)); let p = ui.painter();
            let c = if on { p.add(t.shadow(t.sh1).as_shape(q, 8)); p.rect_filled(q, 8, if review { mix(ins, t.raise, 0.18) } else { t.raise }); if review { ins } else { t.ink } } else if resp.hovered() { t.ink } else { t.mut_() }; if resp.has_focus() { focus_ring(p, q, 8); }
            icons::icon_at(p, Rect::from_min_size(pos2(q.left() + 10.0, q.center().y - 7.5), Vec2::splat(15.0)), svg, c); let mut e = q.left() + 31.0; if lbl { let g = p.layout_no_wrap(name.into(), font_w(12.0, 600), c); e += g.size().x + 6.0; p.galley(pos2(q.left() + 31.0, q.center().y - g.size().y / 2.0), g, c); }
            let mut tip = tip.to_string(); if review && n > 0 { badge(p, e, q.center().y, &cnt, 10.0, 15.0, if s.err.is_some() { t.warn } else { ins }, Color32::WHITE); if ui.rect_contains_pointer(Rect::from_min_max(pos2(e - 2.0, q.top()), q.max)) { tip = format!("Your suggestions in {n} file{} not on Overleaf yet — {}", if n > 1 { "s are" } else { " is" }, if s.err.is_some() { s.why() } else { "sending in a moment".into() }); } }
            if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked() { flows::set_mode(s, review); }
        }
    }
    /// Overleaf button with state and ▾. Status line hidden below 1100 px window width, all text below 900 px.
    pub fn group(&mut self, ui: &mut Ui) {
        if !self.linked() { self.card = false; return; } let t = th(ui.ctx()); let w = ui.ctx().content_rect().width(); let busy = self.s.busy; let (k, sub, bdg) = look(&self.s); let sub = if busy { "Syncing…".into() } else { sub }; let col = match k { Look::Ok => t.ok, Look::Pend => t.acc, Look::Warn => t.warn };
        let p = ui.painter(); let head = p.layout_no_wrap("Overleaf".into(), font_w(12.0, 600), t.ink); let line = p.layout_no_wrap(sub.clone(), font(10.5), if k == Look::Warn { t.warn } else { t.mut_() });
        let tx = if w <= 900.0 { 0.0 } else if w <= 1100.0 { head.size().x + 8.0 } else { head.size().x.max(line.size().x) + 8.0 }; let main = 9.0 + 16.0 + tx + if bdg.is_empty() { 0.0 } else { 8.0 + badge_w(ui, &bdg, 10.5, 16.0) } + 10.0;
        let (r, _) = ui.allocate_exact_size(vec2(main + 31.0, 34.0), Sense::hover()); let a = Rect::from_min_size(r.min + vec2(1.0, 1.0), vec2(main, 32.0)); let b = Rect::from_min_max(pos2(a.right(), a.top()), r.max - vec2(1.0, 1.0));
        let ra = ui.interact(a, ui.scope_id().with("olBtn"), if busy { Sense::hover() } else { Sense::click() }); let rb = ui.interact(b, ui.scope_id().with("olMore"), Sense::click()); ra.widget_info(|| WidgetInfo::labeled(Role::Button, !busy, "Overleaf")); rb.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Overleaf project info"));
        let p = ui.painter(); p.rect_filled(r, 11, t.raise); if ra.hovered() && !busy { p.rect_filled(a, CornerRadius { nw: 10, sw: 10, ne: 0, se: 0 }, t.hov); } if rb.hovered() || self.card { p.rect_filled(b, CornerRadius { ne: 10, se: 10, nw: 0, sw: 0 }, t.hov); }
        p.rect_stroke(r, 11, Stroke::new(1.0, t.line), StrokeKind::Inside); p.vline(b.left() + 0.5, b.y_range(), Stroke::new(1.0, t.line)); if ra.has_focus() { focus_ring(p, a, 10); } if rb.has_focus() { focus_ring(p, b, 10); }
        let ic = Rect::from_min_size(pos2(a.left() + 9.0, a.center().y - 8.0), Vec2::splat(16.0)); if busy { icons::icon_rot(p, ic, icons::SYNC, col, (ui.input(|i| i.time) * std::f64::consts::TAU % std::f64::consts::TAU) as f32); ui.ctx().request_repaint(); } else { icons::icon_at(p, ic, icons::SYNC, col); }
        let x = ic.right() + 8.0; if w > 1100.0 { p.galley(pos2(x, a.top() + 9.95 - head.size().y / 2.0), head, t.ink); p.galley(pos2(x, a.top() + 22.9 - line.size().y / 2.0), line, t.mut_()); } else if w > 900.0 { p.galley(pos2(x, a.center().y - head.size().y / 2.0), head, t.ink); }
        if !bdg.is_empty() { badge(p, a.right() - 10.0 - badge_w(ui, &bdg, 10.5, 16.0), a.center().y, &bdg, 10.5, 16.0, if k == Look::Warn { t.warn } else { t.acc }, Color32::WHITE); }
        icons::icon_at(p, Rect::from_center_size(b.center(), Vec2::splat(16.0)), icons::CHEVRON_DOWN, t.mut_());
        if ra.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if self.s.merging() { "Some files collide with your colleagues’ changes — click to resolve" } else { "Sync now: download your colleagues’ changes from Overleaf and upload yours" }).clicked() { self.sync(); }
        if rb.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Overleaf project info").clicked() { self.card = !self.card; } if self.card { self.info(ui.ctx(), r, b, k, &sub); }
    }
    fn info(&mut self, ctx: &Context, anchor: Rect, more: Rect, k: Look, sub: &str) {
        let t = th(ctx); let scr = ctx.content_rect(); let s = &mut self.s; let Some(x) = s.status.clone() else { return }; let mut close = false; let t0 = ctx.animate_value_with_time(Id::unique("ol-card"), 1.0, 0.15);
        let area = Area::new(Id::unique("ol-card")).order(Order::Foreground).fixed_pos(pos2((anchor.right() - 340.0).min(scr.right() - 348.0).max(scr.left() + 8.0), anchor.bottom() + 6.0)).constrain(false).show(ctx, |ui| { ui.set_opacity(t0); Frame::new().fill(t.panel).stroke(Stroke::new(1.0, t.line)).corner_radius(14).shadow(t.shadow(t.sh3)).inner_margin(14).show(ui, |ui| {
            ui.set_width(310.0); ui.spacing_mut().item_spacing = Vec2::ZERO; let f = font(12.5); let lh = 18.125; let para = |ui: &mut Ui, x: &str| rc_dialogs::frame::para(ui, x, font(12.5), t.ink, lh);
            ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(20.0, 36.25), Sense::hover()); ui.painter().circle_filled(pos2(r.left() + 5.0, r.center().y), 5.0, match k { Look::Ok => t.ok, Look::Pend => t.acc, Look::Warn => t.warn }); ui.vertical(|ui| { para(ui, &format!("*{}*", s.name.replace('*', "∗"))); para(ui, &format!("Overleaf project · {}", x.project_id.as_deref().unwrap_or(""))); }); });
            ui.add_space(10.0);
            let mut rows = vec![("Status", sub.to_string(), 0), ("Last sync", x.last_sync.map_or("never".into(), |t| date_time(t as i64)), 0), ("Not uploaded", format!("{} changed file{}{}", x.local_changes, if x.local_changes == 1 { "" } else { "s" }, if x.unpushed > 0 { format!(" + {}", plural(x.unpushed, "saved change set")) } else { String::new() }), 0)];
            if let Some((c, at)) = &x.last_error { rows.push(("Last error", format!("{c} · {}", ago(*at as i64, now_ms())), 1)); } rows.push(("Folder", paths::tilde(&s.dir), 2));
            let kw = rows.iter().map(|r| ui.painter().layout_no_wrap(r.0.into(), f.clone(), t.ink).size().x).fold(0.0, f32::max) + 12.0; let n = rows.len();
            for (i, (k, v, style)) in rows.into_iter().enumerate() {
                let g = ui.painter().layout(v, if style == 2 { mono(11.5) } else { f.clone() }, if style == 1 { t.err } else { t.ink }, 310.0 - kw); let (r, resp) = ui.allocate_exact_size(vec2(310.0, g.size().y.max(lh)), Sense::hover()); resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{k}: {}", g.text())));
                ui.painter().text(r.min + vec2(0.0, lh / 2.0), Align2::LEFT_CENTER, k, f.clone(), t.mut_()); let y = if g.rows.len() == 1 { r.top() + (lh - g.size().y) / 2.0 } else { r.top() }; ui.painter().galley(pos2(r.left() + kw, y), g, t.ink); if i + 1 < n { ui.add_space(5.0); }
            }
            ui.add_space(12.0); let mut on = s.show; let l = "Show Overleaf comments and changes"; let tip = "Comments are marked yellow, added text green, removed text red";
            let ch = ui.horizontal(|ui| { let a = rc_ui::switch(ui, &mut on, "").on_hover_text(tip).changed(); ui.add_space(8.0); let g = ui.painter().layout_no_wrap(l.into(), font(12.5), t.ink); let (r, resp) = ui.allocate_exact_size(vec2(g.size().x, 19.0), Sense::click()); resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, l)); ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, t.ink); let b = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked(); if b { on = !on; } a || b }).inner; if ch { set_show(s, on); }
            ui.add_space(8.0); para(ui, &format!("{} Switch with *Edit / Review* in the toolbar.", if s.review { "*Review mode*: your changes are suggestions (tracked changes), sent to Overleaf right away." } else { "*Edit mode*: your changes are normal edits, uploaded with the next sync." })); ui.add_space(2.0);
            ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0;
                if small(ui, if x.merging { "Resolve conflicts" } else { "Sync now" }, Kind::Primary, 28.0, 10.0, !s.busy, "").clicked() { close = true; flows::sync_click(s); }
                if small(ui, "Open in Overleaf", Kind::Normal, 28.0, 10.0, true, "").clicked() { close = true; ui.ctx().open_url(OpenUrl::new_tab(format!("https://www.overleaf.com/project/{}", x.project_id.as_deref().unwrap_or("")))); }
                if small(ui, "Show folder", Kind::Ghost, 28.0, 10.0, true, "").clicked() { close = true; s.out.push(OlAction::OpenFolder(s.f.dir.clone())); } });
            ui.add_space(8.0); para(ui, "Sync downloads your colleagues’ changes and uploads yours. Nothing is overwritten — collisions are shown to you.");
        }); });
        let out = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !more.contains(p))); if close || out || ctx.input(|i| i.key_pressed(Key::Escape)) { self.card = false; ctx.request_repaint(); }
    }
    /// "Comments" with the number of open ones. `on`: the panel is open.
    pub fn comments(&mut self, ui: &mut Ui, on: bool, shown: bool) {
        if !self.linked() { return; } let t = th(ui.ctx()); let lbl = ui.ctx().content_rect().width() > 900.0; let n = self.s.open_comments(); let cnt = if n > 0 { n.to_string() } else { String::new() };
        let g = ui.painter().layout_no_wrap("Comments".into(), font(13.5), t.ink); let w = 26.0 + 16.0 + if lbl { 6.0 + g.size().x } else { 0.0 } + if n > 0 { 6.0 + badge_w(ui, &cnt, 10.5, 16.0) } else { 0.0 };
        let (r, resp) = ui.allocate_exact_size(vec2(w, 31.6), Sense::click()); resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, "Comments")); let hv = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15); let p = ui.painter(); p.rect_filled(r, 8, if on { t.sel } else { alpha(t.hov, hv) }); if resp.has_focus() { focus_ring(p, r, 8); }
        icons::icon_at(p, Rect::from_min_size(pos2(r.left() + 13.0, r.center().y - 8.0), Vec2::splat(16.0)), icons::COMMENT, t.ink); if lbl { p.galley(pos2(r.left() + 35.0, r.center().y - g.size().y / 2.0), g, t.ink); } if n > 0 { badge(p, r.right() - 13.0 - badge_w(ui, &cnt, 10.5, 16.0), r.center().y, &cnt, 10.5, 16.0, COMMENT[t.dark as usize], Color32::from_rgb(29, 29, 31)); }
        if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Review panel: Overleaf comments and tracked changes (Ctrl+Shift+R)").clicked() { self.toggle_panel(shown); }
    }
    /// Over the editor while a sync runs: takes the mouse, shows what happens. Scrolling the text still works.
    pub fn scrim(&self, ui: &mut Ui, r: Rect) {
        if !self.s.busy { return; } let t = th(ui.ctx()); let p = ui.painter().with_clip_rect(r); p.rect_filled(r, 0, alpha(t.panel, 0.55));
        let g = elided(&p, self.s.lock, font(12.5), t.mut_(), r.width() - 60.0); let w = g.size().x + 32.0 + 28.0; let b = Rect::from_min_size(pos2(r.center().x - w / 2.0, r.top() + 28.0), vec2(w, 40.0)); p.add(t.shadow(t.sh3).as_shape(b, 12)); p.rect(b, 12, t.panel, Stroke::new(1.0, t.line), StrokeKind::Inside);
        let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(b.left() + 16.0, b.center().y - 9.0), Vec2::splat(18.0)))); rc_ui::spinner(&mut u, 18.0); p.galley(pos2(b.left() + 44.0, b.center().y - g.size().y / 2.0), g, t.mut_());
        ui.interact(r, ui.scope_id().with("ol-scrim"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Progress);
    }
    /// The checkbox of the settings and of the info card.
    pub fn set_show(&mut self, on: bool) { set_show(&mut self.s, on); }
}
fn set_show(s: &mut State, on: bool) { s.later(move |s, c| { c.settings.ol_show = on.into(); s.out.push(OlAction::SaveSettings); s.read_settings(c.settings); if on && s.data.is_none() { flows::refresh(s, true); } }); }
