//! Dialogs (`.dlg` over a dimmed background) and toasts.
use crate::{font, th};
use egui::*;

pub struct ModalResponse<R> { pub inner: R, /// Esc or a click on the dimmed background: the caller closes the dialog
    pub dismissed: bool }
/// Centred dialog, `width` px wide, spring-in animation. Only the topmost dialog reacts to Esc / background clicks.
pub fn modal<R>(ctx: &Context, id: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> ModalResponse<R> {
    let t = th(ctx); let id = Id::unique(("rc-modal", id));
    let a = ctx.animate_bool_with_time_and_easing(id, true, 0.2, emath::easing::cubic_out);
    let r = Modal::new(id).backdrop_color(Color32::from_black_alpha((if t.dark { 120.0 } else { 70.0 } * a) as u8))
        .frame(Frame::new().fill(t.panel).stroke(Stroke::new(1.0, t.line2)).corner_radius(18).inner_margin(Margin::symmetric(24, 22)).shadow(t.shadow(t.sh3)))
        .show(ctx, |ui| {
            ui.set_opacity(a);
            let w = width.min(ctx.content_rect().width() - 80.0) - 48.0; ui.set_width(w);
            let max_h = ctx.content_rect().height() - 110.0; ui.set_max_height(max_h);
            add(ui)
        });
    let dismissed = r.should_close();
    ModalResponse { inner: r.inner, dismissed }
}
/// Call when a dialog closes, so that it animates again next time.
pub fn modal_closed(ctx: &Context, id: &str) { ctx.animate_bool_with_time(Id::unique(("rc-modal", id)), false, 0.0); }
/// Heading of a dialog.
pub fn dlg_title(ui: &mut Ui, s: &str) { ui.label(RichText::new(s).font(crate::font_w(18.0, 700))); }

/// `toast()`: one short message at the bottom, 2.4 s.
#[derive(Default)]
pub struct Toasts { msg: String, until: f64 }
impl Toasts {
    pub fn show(&mut self, ctx: &Context, msg: impl Into<String>) { self.msg = msg.into(); self.until = ctx.input(|i| i.time) + 2.4; ctx.request_repaint(); }
    pub fn text(&self) -> &str { &self.msg }
    /// Once per frame, at the end.
    pub fn ui(&self, ctx: &Context) {
        let now = ctx.input(|i| i.time); let on = now < self.until;
        let a = ctx.animate_bool_with_time(Id::unique("rc-toast"), on, 0.2);
        if on { ctx.request_repaint_after(std::time::Duration::from_secs_f64((self.until - now).max(0.01))); }
        if a <= 0.0 { return; }
        let t = th(ctx);
        Area::new(Id::unique("rc-toast-a")).order(Order::Tooltip).interactable(false).anchor(Align2::CENTER_BOTTOM, [0.0, -26.0 + 10.0 * (1.0 - a)]).show(ctx, |ui| {
            ui.set_opacity(a);
            Frame::new().fill(t.ink).corner_radius(20).inner_margin(Margin::symmetric(16, 9)).shadow(t.shadow(t.sh2)).show(ui, |ui| ui.add(Label::new(RichText::new(&self.msg).font(font(13.0)).color(t.bg)).extend()));
        });
    }
}
