//! Cards under a resting mouse: preview after 260 ms, error message of a red line after 2 s, comments and tracked changes.
use crate::{cards::{self, Place}, view::{EditorView, LEFT, TOP}, EditorAction, EditorCx, ReviewKind, ReviewMark};
use egui::*;
use rc_text::Buffer;
use rc_ui::{font, font_w, rgb, Theme};

const REST: f64 = 0.26;
const ERR: f64 = 2.0;
#[derive(Clone, PartialEq)]
enum What { Card(u64), Review(Vec<usize>) }
#[derive(Default)]
pub(crate) struct Hover { /// place and time of the last movement, and whether it was looked at
    at: Pos2, since: f64, seen: bool, /// resting place for the error message
    rest: Pos2, rest_since: f64, key: String, want: Option<(What, Pos2)>, shown: Option<(What, Pos2)>, err: Option<(usize, Pos2)>, rect: Option<Rect>, opened: f64 }
impl Hover {
    pub fn hide(&mut self) { self.key.clear(); self.want = None; self.shown = None; self.err = None; self.rect = None; self.rest_since = f64::MAX; self.seen = true; }
}
impl EditorView {
    /// A preview card is open.
    pub fn card_open(&self) -> bool { self.hov.rect.is_some() }
    /// Red line under a point, only between its top and bottom.
    fn red_line(&mut self, cx: &EditorCx, p: Pos2) -> Option<usize> {
        let y = (p.y - self.g.area.top()) as f64 + self.scroll - TOP as f64; if y < 0.0 { return None; } let r = (y / self.g.lh as f64) as usize; if r >= self.m.rows() { return None; }
        let i = self.m.at_row(r).0; cx.issues?.get(&i).filter(|x| !x.warn && !x.msgs.is_empty()).map(|_| i)
    }
    pub(crate) fn hover_ui(&mut self, ui: &Ui, buf: &mut Buffer, cx: &EditorCx, over: bool, keyed: bool, t: &Theme, adv: &dyn Fn(char) -> f32, acts: &mut Vec<EditorAction>) {
        let ctx = ui.ctx().clone(); let (ptr, down, now, moved) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.any_down(), i.time, i.pointer.delta() != Vec2::ZERO || i.pointer.velocity() != Vec2::ZERO));
        let on_card = ptr.is_some_and(|p| self.hov.rect.is_some_and(|r| r.expand(2.0).contains(p))); let _ = moved;
        if keyed || self.ac.is_some() || (down && !on_card) || ptr.is_none() { self.hov.hide(); if let Some(p) = ptr { self.hov.at = p; self.hov.rest = p; } return; }
        let p = ptr.unwrap(); if !over && !on_card { let near = self.hov.rect.is_some_and(|r| Rect::from_two_pos(p, r.center()).height() < r.height() / 2.0 + 24.0 && r.x_range().contains(p.x)); if !near { self.hov.hide(); self.hov.at = p; } }
        if over && !on_card {
            if p != self.hov.at { self.hov.at = p; self.hov.since = now; self.hov.seen = false; }
            // a trembling hand still rests
            if p.distance(self.hov.rest) >= 4.0 || self.hov.rest_since == f64::MAX { if p.distance(self.hov.rest) > 0.0 { self.hov.rest = p; self.hov.rest_since = now; } }
            if !self.hov.seen { let w = now - self.hov.since; if w >= REST { self.hov.seen = true; self.look(buf, cx, p, adv); } else { ctx.request_repaint_after_secs((REST - w) as f32 + 0.002); } }
            if self.hov.err.is_none() && self.hov.rest_since != f64::MAX && let Some(l) = self.red_line(cx, p) { let w = now - self.hov.rest_since; if w >= ERR { self.hov.err = Some((l, p)); self.hov.opened = now; } else { ctx.request_repaint_after_secs((ERR - w) as f32 + 0.002); } }
        }
        // open the card when everything on it is drawn
        if let Some((w, at)) = self.hov.want.clone() {
            let ok = match &w { What::Review(_) => true, What::Card(k) => cx.previews.is_some_and(|pr| pr.card(*k).is_some_and(|c| cards::ready(pr, &c, self.g.ppp, t))) };
            if ok { self.hov.want = None; self.hov.shown = Some((w, at)); self.hov.opened = now; ctx.data_mut(|d| d.remove::<Vec2>(self.id.with("hov").with("size"))); }
        }
        if self.hov.shown.is_none() && self.hov.err.is_none() { self.hov.rect = None; return; }
        let k = ((now - self.hov.opened) / 0.14).clamp(0.0, 1.0) as f32; if k < 1.0 { ctx.request_repaint(); }
        let err = self.hov.err.and_then(|e| cx.issues.and_then(|i| i.get(&e.0)).map(|i| (&i.msgs, e.1))); let shown = self.hov.shown.clone(); let at = err.map(|e| e.1).or(shown.as_ref().map(|s| s.1)).unwrap_or(p); let ppp = self.g.ppp; let mut go = None;
        let (r, _) = cards::area(&ctx, self.id.with("hov"), at, Place::Pointer, None, k, &mut self.tex, ppp, t, |ui, tex| {
            if let Some((m, _)) = err { cards::errors(ui, m, t); if shown.is_some() { ui.add_space(4.0); } }
            match &shown {
                Some((What::Card(k), _)) => if let Some(pr) = cx.previews && let Some(c) = pr.card(*k) { cards::card(ui, &c, pr, tex, t, ppp); },
                Some((What::Review(l), _)) => for (n, i) in l.iter().enumerate() { if let Some(m) = cx.review.get(*i) { if n > 0 { ui.add_space(5.0); let r = ui.max_rect(); ui.painter().hline(r.x_range(), ui.cursor().top(), Stroke::new(1.0, t.line)); ui.add_space(5.0); } if review(ui, m, t) { go = Some(m.id.clone()); } } },
                None => {}
            }
        });
        self.hov.rect = r; if let Some(id) = go { self.hov.hide(); acts.push(EditorAction::Review(id)); }
    }
    /// The mouse has rested at `p`: what is there?
    fn look(&mut self, buf: &mut Buffer, cx: &EditorCx, p: Pos2, adv: &dyn Fn(char) -> f32) {
        if let Some(e) = self.hov.err { if self.red_line(cx, p) == Some(e.0) { return; } self.hov.err = None; }
        let q = self.pos_at(buf, p, adv);
        let rv: Vec<usize> = cx.review.iter().enumerate().filter(|(_, m)| if m.kind == ReviewKind::Del { m.a == q || self.on_deletion(p, &m.id) } else { m.a <= q && q <= m.b }).map(|x| x.0).take(4).collect();
        if !rv.is_empty() { let id = format!("rv:{}", rv.iter().map(|i| cx.review[*i].id.as_str()).collect::<Vec<_>>().join(",")); if self.hov.key != id { self.hov.key = id; self.hov.shown = None; self.hov.want = Some((What::Review(rv), p)); } return; }
        let t = buf.text(); let at = buf.offset(q); let tg = cx.lang.and_then(|l| l.hover_target(&t, at)).filter(|_| p.x > self.g.area.left() + LEFT - 4.0);
        let (Some(tg), Some(pr)) = (tg, cx.previews) else { self.hov.key.clear(); self.hov.want = None; self.hov.shown = None; return };
        let id = tg.id(); if self.hov.key == id && (self.hov.shown.is_some() || self.hov.want.is_some()) { return; }
        self.hov.key = id; self.hov.shown = None; self.hov.want = Some((What::Card(pr.request(&tg, cx.file, t)), p));
    }
}
/// A comment or tracked change; true if "Show in Review panel" was clicked.
fn review(ui: &mut Ui, m: &ReviewMark, t: &Theme) -> bool {
    ui.set_max_width(420.0); let s = 12.5;
    ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(8.0, 16.0), Sense::hover()); ui.painter().circle_filled(r.center(), 4.0, m.color); ui.label(RichText::new(&m.author).font(font_w(s, 700))); ui.label(RichText::new(&m.when).font(font(11.5)).color(t.mut_())); });
    let cut: String = if m.text.chars().count() > 500 { m.text.chars().take(499).chain(['…']).collect() } else { m.text.clone() };
    let mut r = RichText::new(cut).font(font(s)); match m.kind { ReviewKind::Ins => r = r.color(rgb(if t.dark { 0x4ac26b } else { 0x1a7f37 })).underline(), ReviewKind::Del => r = r.color(rgb(if t.dark { 0xff6b6b } else { 0xcf222e })).strikethrough(), _ => {} }
    ui.add(Label::new(r).wrap()); if !m.note.is_empty() { ui.label(RichText::new(&m.note).font(font(11.5)).color(t.mut_())); }
    ui.add(Label::new(RichText::new("Show in Review panel").font(font(12.0)).color(t.acc)).selectable(false).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).clicked()
}
