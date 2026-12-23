//! Buttons, switches and fields of theme.css.
use crate::{alpha, font, font_w, icons, mix, th, theme::R1};
use egui::*;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind { #[default] Normal, /// `.btn.pri`
    Primary, /// `.btn.ghost`
    Ghost, /// `.btn.danger`
    Danger }

/// `.btn`: `Btn::new("Save").kind(Kind::Primary).icon(icons::CHECK).show(ui).clicked()`
#[must_use = "call .show(ui)"]
pub struct Btn<'a> { text: &'a str, icon: Option<&'a str>, kind: Kind, enabled: bool, min_h: f32, size: f32, min_w: f32, radius: u8, spin: bool }
impl<'a> Btn<'a> {
    pub fn new(text: &'a str) -> Self { Btn { text, icon: None, kind: Kind::Normal, enabled: true, min_h: 30.0, size: 13.5, min_w: 0.0, radius: R1, spin: false } }
    pub fn primary(text: &'a str) -> Self { Self::new(text).kind(Kind::Primary) }
    pub fn ghost(text: &'a str) -> Self { Self::new(text).kind(Kind::Ghost) }
    pub fn kind(mut self, k: Kind) -> Self { self.kind = k; self }
    pub fn icon(mut self, svg: &'a str) -> Self { self.icon = Some(svg); self }
    pub fn enabled(mut self, e: bool) -> Self { self.enabled = e; self }
    pub fn height(mut self, h: f32) -> Self { self.min_h = h; self }
    pub fn font_size(mut self, s: f32) -> Self { self.size = s; self }
    pub fn min_width(mut self, w: f32) -> Self { self.min_w = w; self }
    pub fn radius(mut self, r: u8) -> Self { self.radius = r; self }
    /// the icon rotates (work in progress)
    pub fn spin(mut self, s: bool) -> Self { self.spin = s; self }
    pub fn show(self, ui: &mut Ui) -> Response {
        let t = th(ui.ctx());
        let f = if self.kind == Kind::Primary { font_w(self.size, 600) } else { font(self.size) };
        let g = ui.painter().layout_no_wrap(self.text.into(), f, Color32::PLACEHOLDER);
        let iw = if self.icon.is_some() { 16.0 + if self.text.is_empty() { 0.0 } else { 6.0 } } else { 0.0 };
        let size = vec2((g.size().x + iw + 24.0).max(self.min_w), self.min_h.max(g.size().y + 10.0));
        let (rect, resp) = ui.allocate_exact_size(size, if self.enabled { Sense::click() } else { Sense::hover() });
        if !ui.is_rect_visible(rect) { return resp; }
        let hov = self.enabled && resp.hovered(); let hv = ui.ctx().animate_bool_with_time(resp.id, hov, 0.15);
        let (mut bg, mut fg, border) = match self.kind {
            Kind::Primary => (mix(Color32::WHITE, t.acc, 0.1 * hv), t.accink, Color32::TRANSPARENT),
            Kind::Ghost => (alpha(t.hov, hv), t.ink, Color32::TRANSPARENT),
            k => (mix(t.raise, t.ink, 1.0 - 0.12 * hv), if k == Kind::Danger { t.err } else { t.ink }, t.line),
        };
        if !self.enabled { bg = alpha(bg, 0.5); fg = alpha(fg, 0.5); }
        let r = if self.enabled && resp.is_pointer_button_down_on() { rect.scale_from_center(0.97) } else { rect };
        let p = ui.painter();
        if self.kind == Kind::Primary && self.enabled { p.add(Shadow { offset: [0, 4], blur: 14, spread: 0, color: alpha(t.acc, 0.3) }.as_shape(r, CornerRadius::same(self.radius))); }
        p.rect(r, self.radius, bg, Stroke::new(1.0, border), StrokeKind::Inside);
        if resp.has_focus() { focus_ring(p, r, self.radius); }
        let mut x = r.center().x - (g.size().x + iw) / 2.0;
        if let Some(svg) = self.icon {
            let ir = Rect::from_min_size(pos2(x, r.center().y - 8.0), Vec2::splat(16.0));
            if self.spin { icons::icon_rot(p, ir, svg, fg, (ui.input(|i| i.time) * std::f64::consts::TAU % std::f64::consts::TAU) as f32); ui.ctx().request_repaint(); } else { icons::icon_at(p, ir, svg, fg); }
            x += iw;
        }
        p.galley(pos2(x, r.center().y - g.size().y / 2.0), g, fg);
        if self.enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
    }
}
/// `:focus-visible`
pub fn focus_ring(p: &Painter, r: Rect, radius: u8) { let t = th(p.ctx()); p.rect_stroke(r.expand(2.0), radius + 1, Stroke::new(2.0, alpha(t.acc, 0.7)), StrokeKind::Middle); }

/// `.ib`: icon button, 28 × 28 for a 16 px icon; `on` = highlighted.
pub fn icon_btn(ui: &mut Ui, svg: &str, on: bool, tip: &str) -> Response { icon_btn_sized(ui, svg, on, tip, 16.0, 6.0) }
pub fn icon_btn_sized(ui: &mut Ui, svg: &str, on: bool, tip: &str, size: f32, pad: f32) -> Response {
    let t = th(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size + 2.0 * pad), Sense::click());
    if ui.is_rect_visible(rect) {
        let r = if resp.is_pointer_button_down_on() { rect.scale_from_center(0.92) } else { rect };
        let (bg, fg) = if on { (t.sel, t.acc) } else if resp.hovered() { (t.hov, t.ink) } else { (Color32::TRANSPARENT, t.mut_()) };
        ui.painter().rect_filled(r, R1, bg);
        icons::icon_at(ui.painter(), r.shrink(pad), svg, fg);
        if resp.has_focus() { focus_ring(ui.painter(), r, R1); }
    }
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
/// `.switch`: iOS-style switch with a label.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let t = th(ui.ctx());
    let g = ui.painter().layout_no_wrap(label.into(), font(12.5), t.mut_());
    let w = 32.0 + if label.is_empty() { 0.0 } else { 8.0 + g.size().x };
    let (rect, mut resp) = ui.allocate_exact_size(vec2(w, 19.0f32.max(g.size().y)), Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    let a = ui.ctx().animate_bool_with_time(resp.id, *on, 0.25);
    let r = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.5), vec2(32.0, 19.0));
    let off = mix(t.mut_(), t.panel, 0.38);
    ui.painter().rect_filled(r, 10, mix(t.ok, off, a));
    ui.painter().circle_filled(pos2(r.left() + 9.5 + 13.0 * a, r.center().y), 7.5, Color32::WHITE);
    ui.painter().galley(pos2(r.right() + 8.0, rect.center().y - g.size().y / 2.0), g, t.mut_());
    if resp.has_focus() { focus_ring(ui.painter(), r, 10); }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
/// `.inp`: single-line field (36 px high) with focus glow.
pub fn input(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response { field(ui, TextEdit::singleline(text).hint_text(hint.to_string()).font(font(14.0)), width) }
/// Frame of `.inp` around any `TextEdit`.
pub fn field(ui: &mut Ui, edit: TextEdit, width: f32) -> Response {
    let t = th(ui.ctx());
    let bg = ui.painter().add(Shape::Noop);
    let r = ui.scope(|ui| ui.add(edit.frame(Frame::NONE.inner_margin(Margin::symmetric(11, 9))).desired_width(width - 22.0))).inner;
    let foc = r.has_focus();
    let st = if foc { alpha(t.acc, 0.6) } else { t.line };
    let mut v = vec![Shape::from(epaint::RectShape::new(r.rect, R1, t.field, Stroke::new(1.0, st), StrokeKind::Inside))];
    if foc { v.push(epaint::RectShape::stroke(r.rect.expand(1.5), R1 + 1, Stroke::new(3.0, alpha(t.acc, 0.22)), StrokeKind::Middle).into()); }
    ui.painter().set(bg, Shape::Vec(v));
    r
}
/// `<select>`: options are (value, label). Returns true when the choice changed.
pub fn select<V: PartialEq + Clone>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, cur: &mut V, opts: &[(V, String)], width: f32) -> bool {
    let label = opts.iter().find(|o| o.0 == *cur).map_or("", |o| o.1.as_str()).to_string();
    let mut ch = false;
    ui.scope(|ui| { ui.spacing_mut().interact_size.y = 36.0;
        ComboBox::from_id_salt(id).width(width - 8.0).selected_text(label).show_ui(ui, |ui| for (v, l) in opts { if ui.selectable_label(v == cur, l).clicked() && v != cur { *cur = v.clone(); ch = true; } });
    });
    ch
}
/// Segmented control (`.seg2` style). Returns true when the choice changed.
pub fn segmented<V: PartialEq + Clone>(ui: &mut Ui, cur: &mut V, opts: &[(V, &str)]) -> bool {
    let t = th(ui.ctx()); let mut ch = false;
    Frame::new().fill(t.field).stroke(Stroke::new(1.0, t.line)).corner_radius(11).inner_margin(2).show(ui, |ui| ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 2.0;
        for (v, l) in opts { let on = v == cur; if Btn::new(l).kind(if on { Kind::Normal } else { Kind::Ghost }).height(28.0).radius(9).font_size(12.5).show(ui).clicked() && !on { *cur = v.clone(); ch = true; } }
    }));
    ch
}
/// `.spinner`
pub fn spinner(ui: &mut Ui, size: f32) -> Response {
    let t = th(ui.ctx()); let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let (c, rad, a0) = (r.center(), size / 2.0 - 1.25, (ui.input(|i| i.time) / 0.8 * std::f64::consts::TAU) as f32);
    ui.painter().circle_stroke(c, rad, Stroke::new(2.5, alpha(t.mut_(), 0.3)));
    ui.painter().line((0..=12).map(|i| c + rad * Vec2::angled(a0 + i as f32 / 12.0 * std::f32::consts::FRAC_PI_2)).collect(), Stroke::new(2.5, t.acc));
    ui.ctx().request_repaint(); resp
}
/// Muted small text.
pub fn muted(ui: &mut Ui, s: &str, size: f32) -> Response { let c = th(ui.ctx()).mut_(); ui.label(RichText::new(s).font(font(size)).color(c)) }
/// One line, cut with … at `max_w`.
pub fn elided(p: &Painter, s: &str, f: FontId, c: Color32, max_w: f32) -> std::sync::Arc<Galley> {
    let mut j = text::LayoutJob::simple_singleline(s.replace('\n', " "), f, c); j.wrap = text::TextWrapping::truncate_at_width(max_w.max(1.0)); p.layout_job(j)
}
