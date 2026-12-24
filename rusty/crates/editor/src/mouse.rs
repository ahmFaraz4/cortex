//! Mouse: click, double and triple click, dragging with scrolling at the edges, line numbers, middle-button scrolling.
use crate::{edit, view::EditorView};
use rc_text::{Buffer, Pos, Sel};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit { Char, Word, Line }
/// Running selection by mouse: the part selected first stays selected.
#[derive(Clone, Copy, Debug)]
pub struct Drag { pub a: Pos, pub b: Pos, pub unit: Unit, pub at: egui::Pos2 }

fn wordc(c: char) -> bool { c.is_ascii_alphanumeric() || "_@ÄÖÜäöüßéèàáóúñç".contains(c) }
pub fn word_l(b: &Buffer, p: Pos) -> Pos {
    let l = &b.line(p.line)[..p.col]; let mut a = l.trim_end_matches(wordc).len(); if l[..a].ends_with('\\') { a -= 1; } Pos::new(p.line, a)
}
pub fn word_r(b: &Buffer, p: Pos) -> Pos { let l = &b.line(p.line)[p.col..]; Pos::new(p.line, p.col + l.len() - l.trim_start_matches(wordc).len()) }
pub fn word(b: &Buffer, p: Pos) -> (Pos, Pos) {
    let a = word_l(b, p); let mut z = word_r(b, if b.line(p.line)[p.col..].starts_with('\\') { Pos::new(p.line, p.col + 1) } else { p }); if a == z { z = edit::right(b, z); } (a, z)
}
pub fn line_end(b: &Buffer, l: usize) -> Pos { if l + 1 < b.line_count() { Pos::new(l + 1, 0) } else { Pos::new(l, b.line(l).len()) } }

impl EditorView {
    /// Left button went down at `at`.
    pub(crate) fn press(&mut self, buf: &mut Buffer, at: egui::Pos2, clicks: u32, shift: bool, adv: &dyn Fn(char) -> f32) {
        let p = self.pos_at(buf, at, adv); self.goal = None; let gx = at.x - self.g.area.left(); let gut = gx < 58.0 && !shift;
        if (gut && gx >= 40.0 && self.m.fold_end(buf, p.line).is_some()) || self.on_chip(buf, at, adv) == Some(p.line) { self.m.toggle_fold(buf, p.line); return; }
        let d = if clicks == 2 && !gut { let (a, b) = word(buf, p); buf.sel = Sel { anchor: a, head: b }; Drag { a, b, unit: Unit::Word, at } }
            else if clicks >= 3 || gut { let (a, b) = (Pos::new(p.line, 0), line_end(buf, p.line)); buf.sel = Sel { anchor: a, head: b }; Drag { a, b, unit: Unit::Line, at } }
            else { let a = if shift { buf.sel.anchor } else { p }; buf.sel = Sel { anchor: a, head: p }; Drag { a, b: a, unit: Unit::Char, at } };
        buf.break_undo(); self.drag = Some(d); self.reveal = true;
    }
    pub(crate) fn drag_to(&mut self, buf: &mut Buffer, at: egui::Pos2, dt: f32, adv: &dyn Fn(char) -> f32) {
        let Some(m) = &mut self.drag else { return }; let moved = m.at != at; m.at = at; let m = *m; let v = self.g.area;
        // past the edge: scroll with the distance, also while the mouse stands still
        let over = if at.y < v.top() { (at.y - v.top()).max(-40.0) } else if at.y > v.bottom() { (at.y - v.bottom()).min(40.0) } else { 0.0 };
        if over != 0.0 { self.scroll += (over * (dt * 60.0).min(3.0) * 0.6) as f64; self.clamp_scroll(); self.repaint = true; } else if !moved { return; }
        let q = self.pos_at(buf, egui::pos2(at.x, at.y.clamp(v.top() + 2.0, v.bottom() - 2.0)), adv);
        let (a, h) = match m.unit {
            Unit::Char => (m.a, q),
            _ if q < m.a => (m.b, if m.unit == Unit::Line { Pos::new(q.line, 0) } else { word_l(buf, q) }),
            u => (m.a, m.b.max(if u == Unit::Word { word_r(buf, q) } else { line_end(buf, q.line) })),
        };
        let s = Sel { anchor: a, head: h }; if buf.sel != s { buf.sel = s; self.reveal = over == 0.0; }
    }
}
