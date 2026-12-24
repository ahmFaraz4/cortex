//! The two lists that stay open while Ctrl is held: Ctrl+Tab (all tabs of a project, grouped) and Ctrl+Shift+Tab (projects).
use crate::g::*;
use egui::*;
use rc_ui::{alpha, elided, font, font_w, icon_at, rgb, th};

#[derive(Clone, Debug)]
pub struct Entry { /// key for the "used before" order
    pub key: String, pub label: String, pub sub: String, pub group: String, /// type badge ("" = status dot instead)
    pub badge: String, pub color: Option<Color32>, pub square: bool, pub dirty: bool, pub dot: Dot, pub act: Act }
impl Entry { pub fn new(key: impl Into<String>, label: impl Into<String>, sub: impl Into<String>, group: &str, badge: &str, act: Act) -> Entry { Entry { key: key.into(), label: label.into(), sub: sub.into(), group: group.into(), badge: badge.into(), color: None, square: false, dirty: false, dot: Dot::Idle, act } } }
pub struct Switcher { pub projects: bool, pub list: Vec<Entry>, pub i: usize, id: u64, mouse: Option<Pos2>, fresh: bool }
impl Switcher {
    pub fn projects(list: Vec<Entry>) -> Switcher { Switcher { projects: true, i: 1 % list.len(), list, id: 0, mouse: None, fresh: true } }
    /// `used`: keys, most recent first; the first step goes to the tab used before the current one.
    pub fn tabs(id: u64, list: Vec<Entry>, cur: &str, used: &[String], back: bool) -> Option<Switcher> {
        if list.len() < 2 { return None; }
        let ci = list.iter().position(|e| e.key == cur).unwrap_or(0);
        let prev = if back { None } else { used.iter().find(|k| *k != cur && list.iter().any(|e| e.key == **k)).and_then(|k| list.iter().position(|e| e.key == *k)) };
        let i = prev.unwrap_or((ci + if back { list.len() - 1 } else { 1 }) % list.len());
        Some(Switcher { projects: false, list, i, id, mouse: None, fresh: true })
    }
    pub fn step(&mut self, back: bool) { self.i = (self.i + if back { self.list.len() - 1 } else { 1 }) % self.list.len(); self.fresh = true; }
    pub fn chosen(&self) -> (u64, Act) { (self.id, self.list[self.i].act.clone()) }
    /// `Some(true)`: open the marked entry, `Some(false)`: cancel.
    pub fn ui(&mut self, ctx: &Context, g: &mut G) -> Option<bool> {
        let t = th(ctx); let scr = ctx.content_rect(); let mut res = None;
        let a = ctx.animate_bool_with_time(Id::unique("swov"), true, if g.calm { 0.0 } else { 0.14 });
        let (rh, wmin, wmax) = if self.projects { (52.0, 340.0f32, 560.0f32.min(scr.width() * 0.9)) } else { (46.0, 320.0, 520.0f32.min(scr.width() * 0.9)) };
        let left = if self.projects { 34.0 } else { 50.0 }; let size = if self.projects { 13.5 } else { 13.0 };
        Area::new(Id::unique("swov-a")).order(Order::Foreground).fixed_pos(scr.min).show(ctx, |ui| {
            let bg = ui.allocate_rect(scr, Sense::click()); let p = ui.painter().clone(); p.rect_filled(scr, 0.0, Color32::from_black_alpha((if self.projects { 71.0 } else { 61.0 } * a) as u8));
            let gl: Vec<_> = self.list.iter().map(|e| (elided(&p, &e.label, font_w(size, 600), t.ink, wmax - left - 40.0), elided(&p, &e.sub, font(11.0), t.mut_(), wmax - left - 30.0))).collect();
            let w = gl.iter().map(|x| x.0.size().x.max(x.1.size().x) + left + 28.0).fold(wmin, f32::max).min(wmax);
            let heads = (0..self.list.len()).filter(|&i| !self.projects && (i == 0 || self.list[i - 1].group != self.list[i].group)).count();
            let full = self.list.len() as f32 * (rh + 2.0) + heads as f32 * 24.0 + 16.0; let hh = full.min(if self.projects { scr.height() - 80.0 } else { scr.height() * 0.7 });
            let b = Rect::from_center_size(scr.center() - vec2(0.0, 12.0), vec2(w, hh)).translate(vec2(0.0, 8.0 * (1.0 - a).powi(2)));
            p.add(t.shadow(t.sh3).as_shape(b, 16)); p.rect(b, 16.0, t.panel, Stroke::new(1.0, t.line), StrokeKind::Inside);
            let hint = if self.projects { "Shift+Tab: next · release Ctrl to open" } else { "Tab: next · Shift+Tab: back · release Ctrl to open · Esc: cancel" };
            p.text(pos2(b.center().x, b.bottom() + 18.0), Align2::CENTER_CENTER, hint, font(11.5), alpha(Color32::WHITE, 0.85));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(b.shrink(8.0))); let ptr = ui.input(|i| i.pointer.latest_pos()); let moved = ptr != self.mouse && self.mouse.is_some(); self.mouse = ptr;
            ScrollArea::vertical().id_salt("swlist").show(&mut ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0; let p = ui.painter().clone();
                for i in 0..self.list.len() {
                    let e = &self.list[i];
                    if !self.projects && (i == 0 || self.list[i - 1].group != e.group) { let (r, _) = ui.allocate_exact_size(vec2(w - 16.0, 22.0), Sense::hover()); p.text(pos2(r.left() + 10.0, r.center().y + 1.0), Align2::LEFT_CENTER, e.group.to_uppercase(), font_w(10.5, 700), t.mut_()); }
                    let (r, q) = ui.allocate_exact_size(vec2(w - 16.0, rh), Sense::click()); g.name(|| format!("switch:{}", e.label), r);
                    let on = i == self.i; if on { p.rect(r, 10.0, t.sel, Stroke::new(1.0, t.acc), StrokeKind::Inside); if self.fresh { ui.scroll_to_rect(r, None); } }
                    let x = r.left() + if on { 3.0 } else { 0.0 };
                    if self.projects { let c = pos2(x + 18.0, r.center().y); dot(&p, c, 8.0, e.dot, g.now, false); } else { badge(&p, Rect::from_center_size(pos2(x + 25.0, r.center().y), Vec2::splat(30.0)), e); }
                    let y = r.center().y; p.galley(pos2(x + left, y - gl[i].0.size().y + 1.0), gl[i].0.clone(), t.ink); p.galley(pos2(x + left, y + 3.0), gl[i].1.clone(), t.mut_());
                    if e.dirty { p.circle_filled(pos2(x + left + gl[i].0.size().x + 9.0, y - 7.0), 3.5, t.warn); }
                    if q.hovered() && moved && self.i != i { self.i = i; ui.ctx().request_repaint(); }
                    if q.clicked() { self.i = i; res = Some(true); }
                }
            });
            self.fresh = false;
            if bg.clicked() && !ptr.is_some_and(|c| b.contains(c)) { res = Some(false); }
        });
        res
    }
    pub fn closed(ctx: &Context) { ctx.animate_bool_with_time(Id::unique("swov"), false, 0.0); }
}
const IMG: &str = r#"<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="2"/><path d="m21 17-5-5-9 8"/>"#;
const BIB: &str = r#"<path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20V3H6.5A2.5 2.5 0 0 0 4 5.5z"/><path d="M4 19.5A2.5 2.5 0 0 0 6.5 22H20v-5"/>"#;
const RV: &str = r#"<path d="M20 14a2 2 0 0 1-2 2H9l-5 4V6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2z"/>"#;
const HOME: &str = r#"<path d="m3 11 9-7 9 7"/><path d="M5 10v10h14V10"/><path d="M10 20v-6h4v6"/>"#;
/// Every kind of tab differs in colour, shape and glyph.
fn badge(p: &Painter, r: Rect, e: &Entry) {
    let t = th(p.ctx()); let k = e.badge.to_lowercase(); let full = |c: u32, rad: f32| { p.rect_filled(r, rad, rgb(c)); }; let glyph = |s: &str| icon_at(p, Rect::from_center_size(r.center(), Vec2::splat(17.0)), s, Color32::WHITE);
    let page = Rect::from_center_size(r.center(), vec2(24.0, 30.0));
    match k.as_str() {
        "tex" => { full(0x0f9d8a, 8.0); p.text(r.center(), Align2::CENTER_CENTER, "TeX", font_w(10.5, 700), Color32::WHITE); }
        "pdf" => { p.rect_filled(page, 3.0, rgb(0xe5484d)); let c = page.right_top(); p.add(Shape::convex_polygon(vec![c, c - vec2(9.0, 0.0), c + vec2(0.0, 9.0)], t.panel, Stroke::NONE)); p.add(Shape::convex_polygon(vec![c - vec2(9.0, 0.0), c + vec2(-9.0, 9.0), c + vec2(0.0, 9.0)], alpha(Color32::WHITE, 0.55), Stroke::NONE)); p.text(page.center() + vec2(0.0, 3.0), Align2::CENTER_CENTER, "PDF", rc_ui::mono_w(9.0, 700), Color32::WHITE); }
        "pdfx" => { let c = rgb(0xe5484d); p.rect_filled(page, 3.0, rc_ui::mix(c, t.panel, 0.14)); let q = [page.left_top(), page.right_top(), page.right_bottom(), page.left_bottom(), page.left_top()]; p.extend(Shape::dashed_line(&q, Stroke::new(1.5, c), 4.0, 3.0)); p.text(page.center(), Align2::CENTER_CENTER, "PDF", rc_ui::mono_w(9.0, 700), c); p.circle(page.right_bottom(), 6.5, c, Stroke::new(2.0, t.panel)); p.text(page.right_bottom(), Align2::CENTER_CENTER, "↗", font(8.0), Color32::WHITE); }
        "ai" => { p.circle_filled(r.center(), 15.0, rgb(0xe38d69)); star(p, r.center(), 7.0, Color32::WHITE); }
        "review" => { full(0xb8860b, 8.0); glyph(RV); } "files" | "proj" => { full(0x7c5cff, 8.0); glyph(rc_ui::icons::FOLDER); } "home" => { full(0x475569, 8.0); glyph(HOME); } "bib" => { full(0xd99a06, 8.0); glyph(BIB); }
        x if rc_core::util::is_img(x) || x == "eps" => { full(0x2f7cf6, 8.0); glyph(IMG); }
        x => { full(0x5b6576, 8.0); let s: String = x.chars().take(4).collect::<String>().to_uppercase(); p.text(r.center(), Align2::CENTER_CENTER, if s.is_empty() { "TXT".into() } else { s }, rc_ui::mono_w(8.5, 700), Color32::WHITE); }
    }
    if let Some(c) = e.color { let q = r.right_top() + vec2(-2.0, 2.0); if e.square { let q = Rect::from_center_size(q, Vec2::splat(10.0)); p.rect(q, 3.0, c, Stroke::new(2.0, t.panel), StrokeKind::Inside); } else { p.circle(q, 4.0, c, Stroke::new(2.0, t.panel)); } }
}
/// The Claude mark ✳ (eight strokes; the bundled fonts have no such glyph).
pub fn star(p: &Painter, c: Pos2, r: f32, col: Color32) { for i in 0..4 { let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * r; p.line_segment([c - v, c + v], Stroke::new(r * 0.24, col)); } }
#[cfg(test)]
mod tests {
    use super::*;
    fn l() -> Vec<Entry> { ["a", "b", "c"].iter().map(|k| Entry::new(*k, *k, "", "g", "tex", Act::Home)).collect() }
    #[test]
    fn quick_ctrl_tab_flips_between_two() {
        let used = ["c".to_string(), "a".into()]; assert_eq!(Switcher::tabs(1, l(), "c", &used, false).unwrap().i, 0); assert_eq!(Switcher::tabs(1, l(), "a", &["a".into(), "c".into()], false).unwrap().i, 2);
        assert_eq!(Switcher::tabs(1, l(), "a", &[], false).unwrap().i, 1); assert_eq!(Switcher::tabs(1, l(), "a", &used, true).unwrap().i, 2); assert!(Switcher::tabs(1, l()[..1].to_vec(), "a", &[], false).is_none());
        let mut s = Switcher::projects(l()); assert_eq!(s.i, 1); s.step(false); s.step(false); assert_eq!(s.i, 0); s.step(true); assert_eq!(s.i, 2);
    }
}
