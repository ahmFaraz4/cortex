//! The window has no frame. Touching its top edge slides a title bar down; its edges resize it.
use egui::*;
use rc_ui::th;

const H: f32 = 32.0;
/// When the bar is shown (pure, tested).
#[derive(Default)]
pub struct Slide { pub on: bool, hide_at: Option<f64> }
impl Slide {
    /// `y`: mouse position in the window, `None` when it is outside.
    pub fn update(&mut self, now: f64, y: Option<f32>, max: bool, focus: bool) {
        if !self.on { if focus && y.is_some_and(|y| y < if max { 5.0 } else { 8.0 }) { self.on = true; self.hide_at = None; } return; }
        if focus && y.is_some_and(|y| y <= 40.0) { self.hide_at = None; } else if self.hide_at.is_none() { self.hide_at = Some(now + 0.6); }
        if self.hide_at.is_some_and(|t| now >= t) { self.off(); }
    }
    pub fn off(&mut self) { self.on = false; self.hide_at = None; }
}
pub struct TitleBar { pub slide: Slide, /// where the close button is, for the tests
    pub close: Rect }
impl Default for TitleBar { fn default() -> Self { TitleBar { slide: Slide::default(), close: Rect::NOTHING } } }
/// Which window edge is under `p`.
pub fn edge(p: Pos2, r: Rect) -> Option<viewport::ResizeDirection> {
    use viewport::ResizeDirection::*;
    let (w, c) = (4.0, 12.0); if !r.contains(p) { return None; }
    let (l, rt, t, b) = (p.x - r.left(), r.right() - p.x, p.y - r.top(), r.bottom() - p.y);
    if l.min(rt).min(t).min(b) >= w { return None; }
    Some(match (l < c, rt < c, t < c, b < c) { (true, _, true, _) => NorthWest, (_, true, true, _) => NorthEast, (true, _, _, true) => SouthWest, (_, true, _, true) => SouthEast, _ if t < w => North, _ if b < w => South, _ if l < w => West, _ => East })
}
pub fn edge_cursor(d: viewport::ResizeDirection) -> CursorIcon { use viewport::ResizeDirection::*; match d { North | South => CursorIcon::ResizeVertical, East | West => CursorIcon::ResizeHorizontal, NorthEast | SouthWest => CursorIcon::ResizeNeSw, NorthWest | SouthEast => CursorIcon::ResizeNwSe } }

impl TitleBar {
    /// Once per frame, above everything. Returns true when the close button was pressed.
    pub fn ui(&mut self, ctx: &Context, title: &str, window: Option<&std::sync::Arc<winit::window::Window>>) -> bool {
        let (now, y, focus, max) = ctx.input(|i| (i.time, i.pointer.latest_pos().map(|p| p.y), i.focused, i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)));
        self.slide.update(now, y, max, focus);
        if let Some(t) = self.slide.hide_at { ctx.request_repaint_after(std::time::Duration::from_secs_f64((t - now).max(0.0) + 0.005)); }
        let a = ctx.animate_bool_with_time_and_easing(Id::unique("tbar"), self.slide.on, 0.22, emath::easing::cubic_out);
        self.close = Rect::NOTHING; if a <= 0.0 { return false; }
        let t = th(ctx); let r = ctx.content_rect(); let r = Rect::from_min_size(pos2(r.left(), r.top() - H * (1.0 - a)), vec2(r.width(), H));
        let icon = crate::app_icon(ctx).id();
        let mut close = false;
        Area::new(Id::unique("tbar-a")).order(Order::Debug).fixed_pos(r.min).constrain(false).show(ctx, |ui| {
            let p = ui.painter().clone();
            if self.slide.on { p.add(Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(89) }.as_shape(r, 0)); }
            p.rect_filled(r, 0.0, t.panel); p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, t.line));
            let drag = ui.allocate_rect(r, Sense::click_and_drag());
            p.image(icon, Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), Vec2::splat(16.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let g = rc_ui::elided(&p, title, rc_ui::font(12.0), t.mut_(), r.width() - 180.0); p.galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, t.mut_());
            if drag.double_clicked() { ctx.send_viewport_cmd(ViewportCommand::Maximized(!max)); }
            else if drag.drag_started_by(PointerButton::Primary) { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
            #[cfg(windows)]
            if drag.secondary_clicked() && let (Some(w), Some(q)) = (window, ctx.input(|i| i.pointer.latest_pos())) { let s = ctx.pixels_per_point(); w.show_window_menu(winit::dpi::PhysicalPosition::new(q.x * s, q.y * s)); }
            #[cfg(not(windows))]
            let _ = window;
            for (i, name) in ["Minimize", "Maximize", "Close"].iter().enumerate() {
                let b = Rect::from_min_size(pos2(r.right() - 46.0 * (3 - i) as f32, r.top()), vec2(46.0, H)); let q = ui.interact(b, ui.scope_id().with(name), Sense::click()).on_hover_text(*name);
                if i == 2 { self.close = b; } let mut col = t.ink; if q.hovered() { p.rect_filled(b, 0.0, if i == 2 { col = Color32::WHITE; rc_ui::rgb(0xc42b1c) } else { t.hov }); }
                let (c, s) = (b.center(), Stroke::new(1.0, col)); let c = pos2(c.x.floor() + 0.5, c.y.floor() + 0.5);
                match i { 0 => { p.hline(c.x - 5.0..=c.x + 5.0, c.y, s); } 1 => { p.rect_stroke(Rect::from_center_size(c, Vec2::splat(9.0)), 0.0, s, StrokeKind::Middle); } _ => { p.line_segment([c - vec2(5.0, 5.0), c + vec2(5.0, 5.0)], s); p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], s); } }
                if q.clicked() { match i { 0 => { self.slide.off(); ctx.send_viewport_cmd(ViewportCommand::Minimized(true)); } 1 => ctx.send_viewport_cmd(ViewportCommand::Maximized(!max)), _ => close = true } }
            }
        });
        close
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The cases of tests/shell.test.js.
    #[test]
    fn slides_like_the_old_bar() {
        let mut s = Slide::default();
        s.update(0.0, Some(200.0), false, true); assert!(!s.on); s.update(0.1, Some(6.0), false, false); assert!(!s.on, "no focus");
        s.update(0.2, Some(6.0), true, true); assert!(!s.on, "maximized: only 5 px"); s.update(0.3, Some(6.0), false, true); assert!(s.on);
        s.update(1.0, Some(30.0), false, true); s.update(9.0, Some(39.0), false, true); assert!(s.on, "stays while the mouse is on it");
        s.update(10.0, Some(80.0), false, true); s.update(10.5, Some(80.0), false, true); assert!(s.on); s.update(10.55, Some(20.0), false, true); s.update(10.7, Some(90.0), false, true); s.update(11.2, None, false, true); assert!(s.on, "came back, new delay");
        s.update(11.31, None, false, true); assert!(!s.on);
        s.update(12.0, Some(2.0), true, true); s.update(12.1, Some(2.0), true, false); s.update(12.71, Some(2.0), true, false); assert!(!s.on, "focus lost");
    }
    #[test]
    fn edges() { use viewport::ResizeDirection::*; let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 700.0)); assert_eq!([edge(pos2(1., 300.), r), edge(pos2(500., 2.), r), edge(pos2(2., 8.), r), edge(pos2(998., 695.), r), edge(pos2(500., 300.), r)], [Some(West), Some(North), Some(NorthWest), Some(SouthEast), None]); }
}
