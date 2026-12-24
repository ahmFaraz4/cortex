//! Context menus. The old app uses native Windows menus; these are drawn by us with the same entries, keyboard use
//! (arrows, Enter, Esc) and submenus, so they can be tested and look the same everywhere.
use crate::{alpha, elided, font, icons, th};
use egui::*;

#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem<A> { Item { label: String, accel: String, enabled: bool, checked: bool, action: A }, Sep, Sub { label: String, items: Vec<MenuItem<A>> } }
impl<A> MenuItem<A> {
    pub fn new(label: impl Into<String>, action: A) -> Self { MenuItem::Item { label: label.into(), accel: String::new(), enabled: true, checked: false, action } }
    pub fn accel(mut self, k: &str) -> Self { if let MenuItem::Item { accel, .. } = &mut self { *accel = k.into() } self }
    pub fn enabled(mut self, e: bool) -> Self { if let MenuItem::Item { enabled, .. } = &mut self { *enabled = e } self }
    pub fn checked(mut self, c: bool) -> Self { if let MenuItem::Item { checked, .. } = &mut self { *checked = c } self }
    pub fn sub(label: impl Into<String>, items: Vec<MenuItem<A>>) -> Self { MenuItem::Sub { label: label.into(), items } }
}
/// An open menu. Keep `Option<Menu<A>>` in your state: `if let Some(m) = &mut self.menu && let Some(r) = m.show(ctx) { … }`.
#[derive(Clone, Debug)]
pub struct Menu<A> { pub pos: Pos2, pub items: Vec<MenuItem<A>>, path: Vec<usize>, sel: Option<usize>, fresh: bool }
/// What happened: closed without a choice, or an entry was chosen. In both cases drop the menu.
#[derive(Debug, PartialEq)]
pub enum MenuResult<A> { Closed, Chosen(A) }
const ROW: f32 = 28.0;
impl<A: Clone> Menu<A> {
    pub fn new(pos: Pos2, items: Vec<MenuItem<A>>) -> Self { Menu { pos, items, path: vec![], sel: None, fresh: true } }
    /// `None` while it stays open.
    pub fn show(&mut self, ctx: &Context) -> Option<MenuResult<A>> {
        if self.items.is_empty() { return Some(MenuResult::Closed); }
        let mut res = None; let mut rects = vec![];
        // keyboard acts on the deepest open level
        let keys = ctx.input_mut(|i| { let mut k = vec![]; for key in [Key::ArrowDown, Key::ArrowUp, Key::ArrowLeft, Key::ArrowRight, Key::Enter, Key::Escape] { if i.consume_key(Modifiers::NONE, key) { k.push(key); } } k });
        for k in keys {
            let lvl = self.level(self.path.len());
            let sel_ok = |i: usize| !matches!(&lvl[i], MenuItem::Sep | MenuItem::Item { enabled: false, .. });
            let n = lvl.len();
            match k {
                Key::Escape if self.path.is_empty() => res = Some(MenuResult::Closed),
                Key::Escape | Key::ArrowLeft => { if let Some(i) = self.path.pop() { self.sel = Some(i); } }
                Key::ArrowDown => { let s = self.sel.map_or(0, |s| s + 1); self.sel = (0..n).map(|d| (s + d) % n).find(|&i| sel_ok(i)); }
                Key::ArrowUp => { let s = self.sel.unwrap_or(0) + n - 1; self.sel = (0..n).map(|d| (s + n - d) % n).find(|&i| sel_ok(i)); }
                Key::ArrowRight | Key::Enter => if let Some(s) = self.sel { match &lvl[s] { MenuItem::Sub { .. } => { self.path.push(s); self.sel = Some(0); } MenuItem::Item { action, enabled: true, .. } if k == Key::Enter => res = Some(MenuResult::Chosen(action.clone())), _ => {} } },
                _ => {}
            }
        }
        let mut pos = self.pos;
        for depth in 0..=self.path.len() {
            let items = self.level(depth).to_vec();
            let (r, rows, act) = self.panel(ctx, depth, pos, &items);
            rects.push(r);
            if let Some(a) = act { res = Some(MenuResult::Chosen(a)); }
            if let Some(&i) = self.path.get(depth) { pos = pos2(r.right() - 4.0, rows.get(i).map_or(r.top(), |q: &Rect| q.top()) - 5.0); }
        }
        let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !rects.iter().any(|r| r.contains(p))));
        if (outside || ctx.input(|i| !i.focused && !self.fresh && i.events.iter().any(|e| matches!(e, Event::WindowFocused(false))))) && !self.fresh { res.get_or_insert(MenuResult::Closed); }
        self.fresh = false;
        res
    }
    fn level(&self, depth: usize) -> &[MenuItem<A>] { let mut l = &self.items[..]; for &i in &self.path[..depth] { if let Some(MenuItem::Sub { items, .. }) = l.get(i) { l = items; } } l }
    fn panel(&mut self, ctx: &Context, depth: usize, pos: Pos2, items: &[MenuItem<A>]) -> (Rect, Vec<Rect>, Option<A>) {
        let t = th(ctx); let f = font(13.0);
        let w = |s: &str| ctx.fonts_mut(|x| x.layout_no_wrap(s.into(), f.clone(), t.ink).size().x);
        let width = items.iter().map(|i| match i { MenuItem::Item { label, accel, .. } => w(label) + if accel.is_empty() { 0.0 } else { w(accel) + 28.0 }, MenuItem::Sub { label, .. } => w(label) + 24.0, _ => 0.0 }).fold(120.0, f32::max).min(460.0) + 58.0;
        let height = items.iter().map(|i| if matches!(i, MenuItem::Sep) { 9.0 } else { ROW }).sum::<f32>() + 10.0;
        let scr = ctx.content_rect();
        let x = if pos.x + width > scr.right() - 4.0 { (if depth > 0 { pos.x - width * 2.0 + 8.0 } else { scr.right() - width - 4.0 }).max(4.0) } else { pos.x };
        let y = pos.y.min(scr.bottom() - height - 4.0).max(4.0);
        let (mut rows, mut act) = (vec![], None);
        let mut hover_path = None;
        let r = Area::new(Id::unique(("rc-menu", depth))).order(Order::Foreground).fixed_pos(pos2(x, y)).constrain(false).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(width, height.min(scr.height() - 8.0)), Sense::click());
            let p = ui.painter();
            p.add(t.shadow(t.sh2).as_shape(rect, 9)); p.rect(rect, 9, t.raise, Stroke::new(1.0, t.line2), StrokeKind::Inside);
            let mut y = rect.top() + 5.0;
            for (i, it) in items.iter().enumerate() {
                if matches!(it, MenuItem::Sep) { p.hline(rect.x_range().shrink(10.0), y + 4.5, Stroke::new(1.0, t.line)); rows.push(Rect::NOTHING); y += 9.0; continue; }
                let row = Rect::from_min_size(pos2(rect.left() + 5.0, y), vec2(width - 10.0, ROW)); rows.push(row); y += ROW;
                let resp = ui.interact(row, Id::unique(("rc-menu-row", depth, i)), Sense::click());
                let moved = ui.input(|q| q.pointer.delta() != Vec2::ZERO);
                let open = self.path.get(depth) == Some(&i);
                if resp.hovered() && moved { hover_path = Some((i, matches!(it, MenuItem::Sub { .. }))); }
                let (label, accel, enabled, checked) = match it { MenuItem::Item { label, accel, enabled, checked, .. } => (label, accel.as_str(), *enabled, *checked), MenuItem::Sub { label, .. } => (label, "", true, false), _ => unreachable!() };
                let hot = enabled && (open || resp.hovered() || (depth == self.path.len() && self.sel == Some(i)));
                if hot { p.rect_filled(row, 6, t.sel); }
                let c = if enabled { t.ink } else { alpha(t.mut_(), 0.6) };
                if checked { icons::icon_at(p, Rect::from_center_size(pos2(row.left() + 14.0, row.center().y), Vec2::splat(13.0)), icons::CHECK, c); }
                let room = width - 56.0 - if accel.is_empty() { 0.0 } else { w(accel) + 28.0 };   // less than the 58 added above, so the longest entry is never cut
                let g = elided(p, label, f.clone(), c, room); p.galley(pos2(row.left() + 28.0, row.center().y - g.size().y / 2.0), g, c);
                if !accel.is_empty() { p.text(pos2(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, accel, font(12.0), t.mut_()); }
                if let MenuItem::Sub { .. } = it { icons::icon_at(p, Rect::from_center_size(pos2(row.right() - 12.0, row.center().y), Vec2::splat(12.0)), icons::CHEVRON_RIGHT, t.mut_()); if resp.clicked() { hover_path = Some((i, true)); } }
                if let MenuItem::Item { action, enabled: true, .. } = it && (resp.clicked() || resp.secondary_clicked()) { act = Some(action.clone()); }
            }
        });
        if let Some((i, sub)) = hover_path { self.path.truncate(depth); if sub { self.path.push(i); self.sel = None; } else { self.sel = Some(i); } }
        (r.response.rect, rows, act)
    }
}
