//! Shared look of rustyCortex on egui: theme, fonts, SVG icons, buttons, fields, dialogs, menus, toasts, test screenshots.
pub mod fonts;
pub mod icons;
pub mod menu;
pub mod overlay;
pub mod testing;
pub mod theme;
pub mod widgets;

pub use fonts::{code_w, mono, mono_w, ui as font, ui_w as font_w};
pub use icons::{icon, icon_at};
pub use menu::{Menu, MenuItem};
pub use overlay::{modal, Toasts};
pub use theme::{alpha, mix, rgb, rgba, Theme};
pub use widgets::*;

use std::sync::Arc;

/// Once at start: fonts. Then [`set_theme`] whenever the settings change.
pub fn install(ctx: &egui::Context) { fonts::install(ctx); }

/// Makes `t` the current theme: [`th`] returns it, egui's own widgets follow it.
pub fn set_theme(ctx: &egui::Context, t: Theme) {
    use egui::{style::*, *};
    ctx.set_theme(if t.dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        s.text_styles = [(TextStyle::Body, font(13.5)), (TextStyle::Button, font(13.5)), (TextStyle::Small, font(11.5)), (TextStyle::Heading, font_w(18.0, 700)), (TextStyle::Monospace, mono(13.0))].into();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 5.0);
        s.spacing.scroll = ScrollStyle { bar_width: 6.0, bar_inner_margin: 2.0, bar_outer_margin: 2.0, floating: true, handle_min_length: 24.0, floating_allocated_width: 0.0, floating_width: 6.0, ..ScrollStyle::floating() };
        s.interaction.selectable_labels = false;
        s.interaction.tooltip_delay = 0.5;
        s.url_in_tooltip = false;
        let v = &mut s.visuals;
        *v = if t.dark { Visuals::dark() } else { Visuals::light() };
        v.override_text_color = Some(t.ink);
        v.weak_text_color = Some(t.mut_());
        v.panel_fill = t.bg; v.window_fill = t.panel; v.extreme_bg_color = t.field; v.faint_bg_color = t.hov;
        v.hyperlink_color = t.acc;
        v.selection.bg_fill = alpha(t.acc, 0.35); v.selection.stroke = Stroke::new(1.0, t.ink);
        v.window_stroke = Stroke::new(1.0, t.line2); v.window_corner_radius = theme::R3.into(); v.menu_corner_radius = theme::R1.into();
        v.window_shadow = t.shadow(t.sh3); v.popup_shadow = t.shadow(t.sh2);
        v.text_cursor.stroke = Stroke::new(1.5, t.ink);
        let r = CornerRadius::same(theme::R1);
        for (w, fill, st) in [(&mut v.widgets.noninteractive, t.panel, t.line), (&mut v.widgets.inactive, t.raise, t.line), (&mut v.widgets.hovered, mix(t.raise, t.ink, 0.88), t.line2), (&mut v.widgets.active, mix(t.raise, t.ink, 0.80), t.line2), (&mut v.widgets.open, t.raise, t.line2)] {
            w.bg_fill = fill; w.weak_bg_fill = fill; w.bg_stroke = Stroke::new(1.0, st); w.corner_radius = r; w.expansion = 0.0; w.fg_stroke = Stroke::new(1.0, t.ink);
        }
    });
    ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, Arc::new(t)));
    ctx.request_repaint();
}
/// The current theme.
pub fn th(ctx: &egui::Context) -> Arc<Theme> { ctx.data(|d| d.get_temp(egui::Id::NULL)).unwrap_or_else(|| Arc::new(Theme::by_name("slate", "cortex"))) }
impl Theme { /// `--mut` (muted text)
    pub fn mut_(&self) -> egui::Color32 { self.r#mut } }
