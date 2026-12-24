//! Home: recent projects and opening a folder. Simple own version until the full one of rc-dialogs is wired in.
use crate::{g::*, strip::Strip};
use egui::*;
use rc_ui::*;

#[derive(Default)]
pub struct Home { pub query: String, /// folders that do not exist (checked on a thread)
    pub gone: Vec<String>, focus: bool }
impl Home {
    pub fn focus(&mut self) { self.focus = true; }
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, g: &mut G, strip: &mut Strip) {
        let t = th(ui.ctx()); let top = Rect::from_min_size(r.min, vec2(r.width(), crate::topbar::TOP));
        { let mut u = crate::topbar::frame(ui, top); strip.ui(&mut u, g); }
        let body = Rect::from_min_max(pos2(r.left(), top.bottom()), r.max); ui.painter().rect_filled(body, 0.0, t.bg);
        let left = Rect::from_min_size(body.min, vec2(260.0, body.height())); ui.painter().rect_filled(left, 0.0, t.side); ui.painter().vline(left.right(), left.y_range(), Stroke::new(1.0, t.line));
        let mut u = ui.new_child(UiBuilder::new().max_rect(left.shrink2(vec2(16.0, 22.0)))); let u = &mut u;
        u.horizontal(|u| { let ic = crate::app_icon(u.ctx()); u.add(Image::new((ic.id(), Vec2::splat(38.0)))); u.vertical(|u| { u.spacing_mut().item_spacing.y = 0.0; u.label(RichText::new(rc_core::APP).font(font_w(17.0, 700))); muted(u, &format!("LaTeX with live PDF · v{}", rc_core::VERSION), 11.5); }); });
        u.add_space(14.0);
        let q = Btn::primary("Open folder").icon(icons::FOLDER).height(38.0).min_width(228.0).show(u).on_hover_text("Any folder with a .tex file"); g.name(|| "openFolder".into(), q.rect); if q.clicked() { g.act(0, Act::OpenFolder); }
        let main = Rect::from_min_max(pos2(left.right() + 1.0, body.top()), body.max).shrink2(vec2(26.0, 22.0)); let w = main.width().min(1000.0); let main = Rect::from_center_size(main.center(), vec2(w, main.height()));
        let mut u = ui.new_child(UiBuilder::new().max_rect(main)); let u = &mut u;
        u.horizontal(|u| { u.label(RichText::new("Projects").font(font_w(20.0, 700))); u.with_layout(Layout::right_to_left(Align::Center), |u| { let q = input(u, &mut self.query, "Search projects", 280.0); g.name(|| "homeSearch".into(), q.rect); if std::mem::take(&mut self.focus) { q.request_focus(); } if q.lost_focus() && u.input(|i| i.key_pressed(Key::Enter)) && let Some(x) = self.list(g).first() { g.act(0, Act::OpenProject(x.path.clone())); } }); });
        u.add_space(10.0); let list = self.list(g); let row = 72.0;
        Frame::new().fill(t.panel).stroke(Stroke::new(1.0, t.line)).corner_radius(12).show(u, |u| { u.set_width(w - 2.0); u.spacing_mut().item_spacing.y = 0.0;
            if list.is_empty() { u.add_space(22.0); u.vertical_centered(|u| muted(u, if self.query.is_empty() { "No projects yet" } else { "No project matches" }, 13.5)); u.add_space(22.0); return; }
            ScrollArea::vertical().max_height(u.available_height()).show_rows(u, row, list.len(), |u, range| for i in range {
                let x = &list[i]; let (r, q) = u.allocate_exact_size(vec2(w - 2.0, row), Sense::click()); g.name(|| format!("project:{}", x.name), r); let p = u.painter(); let gone = self.gone.contains(&x.path); let f = if gone { 0.6 } else { 1.0 };
                if q.hovered() { p.rect_filled(r, 0.0, t.hov); } if i > 0 { p.hline(r.x_range(), r.top(), Stroke::new(1.0, t.line)); }
                let pic = Rect::from_center_size(pos2(r.left() + 34.0, r.center().y), vec2(40.0, 48.0)); p.rect(pic, 5.0, t.raise, Stroke::new(1.0, t.line2), StrokeKind::Inside);
                for (y, e, c) in [(8.0, 14.0, alpha(t.mut_(), 0.6)), (14.0, 7.0, t.line2), (19.0, 7.0, t.line2), (24.0, 12.0, t.line2), (32.0, 7.0, t.line2), (37.0, 18.0, t.line2)] { p.rect_filled(Rect::from_min_max(pic.min + vec2(7.0, y), pos2(pic.right() - e, pic.top() + y + 2.0)), 1.0, c); }
                let g1 = elided(p, &x.name, font_w(13.5, 600), alpha(t.ink, f), w - 130.0); let g2 = elided(p, &rc_core::paths::tilde(&x.path), mono(11.0), alpha(t.mut_(), f), w - 130.0);
                p.galley(pos2(r.left() + 68.0, r.center().y - g1.size().y), g1, t.ink); p.galley(pos2(r.left() + 68.0, r.center().y + 2.0), g2, t.mut_());
                if gone { p.text(pos2(r.right() - 16.0, r.center().y), Align2::RIGHT_CENTER, "Folder not found", font(11.5), t.warn); }
                if q.clicked() { g.act(0, Act::OpenProject(x.path.clone())); } else if q.secondary_clicked() { let p = x.path.clone(); g.popup(0, vec![MenuItem::new("Open", Act::OpenProject(p.clone())), MenuItem::new("Show in Explorer", Act::Explorer(p.clone())), MenuItem::Sep, MenuItem::new("Remove from this list", Act::Forget(p))]); }
            });
        });
    }
    fn list(&self, g: &G) -> Vec<rc_core::settings::Recent> { let q = self.query.trim().to_lowercase(); g.s.recent.iter().filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q) || r.path.to_lowercase().contains(&q)).cloned().collect() }
}
