//! A plain text editor in the place of `rc_editor::EditorView` (same names) until that crate is finished.
use egui::*;
use rc_text::{Buffer, Edit, Pos, Sel};
use rc_ui::{alpha, mono, th};

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd { Undo, Redo, Cut, Copy, SelectAll }
pub struct EditorCx<'a> { pub settings: &'a rc_core::Settings, pub read_only: bool, pub errors: Option<&'a std::collections::BTreeMap<u32, rc_tex::LineMark>> }
pub enum EditorAction { Changed, ContextMenu }
pub struct EditorView { top: f32, focus: bool, reveal: Option<bool>, pub id: Option<Id>, geo: (Rect, f32, f32) }
impl Default for EditorView { fn default() -> Self { EditorView { top: 0.0, focus: false, reveal: None, id: None, geo: (Rect::NOTHING, 1.0, 1.0) } } }
impl EditorView {
    /// Text position at a point of the screen.
    pub fn pos_at(&self, b: &Buffer, m: Pos2) -> Option<Pos> { let (r, lh, cw) = self.geo; if !r.contains(m) { return None; } let l = (((m.y - r.top() - 12.0 + self.top) / lh).max(0.0) as usize).min(b.line_count() - 1); let c = ((m.x - r.left() - 60.0) / cw).round().max(0.0) as usize; let s = b.line(l); Some(Pos::new(l, s.char_indices().nth(c).map_or(s.len(), |x| x.0))) }
    pub fn focus(&mut self) { self.focus = true; }
    pub fn scroll(&self) -> f32 { self.top }
    pub fn set_scroll(&mut self, y: f32) { self.top = y; }
    pub fn goto(&mut self, b: &mut Buffer, p: Pos) { b.sel = Sel::caret(b.clamp(p)); self.reveal = Some(true); self.focus = true; }
    pub fn run(&mut self, b: &mut Buffer, c: Cmd) -> bool {
        match c {
            Cmd::Undo => b.undo(), Cmd::Redo => b.redo(), Cmd::SelectAll => { let l = b.line_count() - 1; b.sel = Sel { anchor: Pos::new(0, 0), head: Pos::new(l, b.line(l).len()) }; false }
            Cmd::Copy | Cmd::Cut => { let s = b.selected(); if s.is_empty() { return false; } crate::clip::set_text(s); if c == Cmd::Cut { b.insert(""); return true; } false }
        }
    }
    pub fn ui(&mut self, ui: &mut Ui, b: &mut Buffer, cx: &EditorCx) -> Vec<EditorAction> {
        let t = th(ui.ctx()); let size = cx.settings.ed_font; let lh = size * 1.6; let r = ui.available_rect_before_wrap(); let q = ui.interact(r, ui.scope_id().with("ed"), Sense::click_and_drag()); self.id = Some(q.id); let mut out = vec![]; let p = ui.painter().with_clip_rect(r);
        let cw = ui.painter().layout_no_wrap("0".into(), mono(size), t.ink).size().x; self.geo = (r, lh, cw); let max = (b.line_count() as f32 * lh + 12.0 - r.height() * 0.6).max(0.0);
        if std::mem::take(&mut self.focus) { q.request_focus(); } if q.is_pointer_button_down_on() { q.request_focus(); }
        let foc = q.has_focus(); if foc { ui.memory_mut(|m| m.set_focus_lock_filter(q.id, EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false })); }
        let at = |pos: Pos2, b: &Buffer, top: f32| { let l = (((pos.y - r.top() - 12.0 + top) / lh).max(0.0) as usize).min(b.line_count() - 1); let c = ((pos.x - r.left() - 60.0) / cw).round().max(0.0) as usize; let s = b.line(l); Pos::new(l, s.char_indices().nth(c).map_or(s.len(), |x| x.0)) };
        if let Some(pos) = q.interact_pointer_pos() { if q.is_pointer_button_down_on() || q.clicked() || q.secondary_clicked() { let h = at(pos, b, self.top); let keep = q.secondary_clicked() && !b.sel.is_empty(); if !keep { b.sel = if ui.input(|i| i.pointer.any_pressed()) || q.secondary_clicked() { Sel::caret(h) } else { Sel { anchor: b.sel.anchor, head: h } }; b.break_undo(); } } }
        if q.secondary_clicked() { out.push(EditorAction::ContextMenu); }
        let (rev, sel) = (b.rev(), b.sel);
        if foc { for e in ui.input(|i| i.events.clone()) { match e {
            Event::Text(s) | Event::Paste(s) if !cx.read_only => b.insert(&s.replace("\r\n", "\n")), Event::Copy => { self.run(b, Cmd::Copy); } Event::Cut if !cx.read_only => { self.run(b, Cmd::Cut); }
            Event::Key { key, pressed: true, modifiers: m, .. } => { let c = b.sel.head; let ls = b.line(c.line).to_string();
                let go = match key { Key::ArrowUp => Some(Pos::new(c.line.saturating_sub(1), c.col)), Key::ArrowDown => Some(Pos::new(c.line + 1, c.col)), Key::Home => Some(Pos::new(if m.command { 0 } else { c.line }, 0)), Key::End => Some(if m.command { Pos::new(b.line_count() - 1, usize::MAX) } else { Pos::new(c.line, ls.len()) }),
                    Key::ArrowLeft => Some(if c.col > 0 { Pos::new(c.line, ls[..c.col].char_indices().next_back().unwrap().0) } else if c.line > 0 { Pos::new(c.line - 1, usize::MAX) } else { c }), Key::ArrowRight => Some(if c.col < ls.len() { Pos::new(c.line, c.col + ls[c.col..].chars().next().unwrap().len_utf8()) } else { Pos::new(c.line + 1, 0) }), Key::PageUp => Some(Pos::new(c.line.saturating_sub(30), c.col)), Key::PageDown => Some(Pos::new(c.line + 30, c.col)), _ => None };
                if let Some(n) = go { let n = b.clamp(n); b.sel = Sel { anchor: if m.shift { b.sel.anchor } else { n }, head: n }; b.break_undo(); self.reveal = Some(false); }
                match key { Key::A if m.command => { self.run(b, Cmd::SelectAll); } _ if cx.read_only => {} Key::Z if m.command => { self.run(b, if m.shift { Cmd::Redo } else { Cmd::Undo }); } Key::Y if m.command => { self.run(b, Cmd::Redo); } Key::Enter if !m.command => b.insert("\n"), Key::Tab if !m.command => b.insert(&" ".repeat(cx.settings.tab_size as usize)),
                    Key::Backspace | Key::Delete => { if b.sel.is_empty() { let o = b.offset(c); let text = b.text(); let r = if key == Key::Backspace { text[..o].char_indices().next_back().map(|x| x.0..o) } else { text[o..].chars().next().map(|x| o..o + x.len_utf8()) }; if let Some(r) = r { b.edit(vec![Edit { range: r, text: String::new() }], None); } } else { b.insert(""); } } _ => {} } }
            _ => {}
        } } }
        if b.rev() != rev { out.push(EditorAction::Changed); } if (b.rev(), b.sel) != (rev, sel) && self.reveal.is_none() && !q.is_pointer_button_down_on() { self.reveal = Some(false); }
        if q.hovered() { let d = ui.input(|i| i.smooth_scroll_delta().y); self.top -= d; }
        if let Some(mid) = self.reveal.take() { let y = b.sel.head.line as f32 * lh; if mid { self.top = y - r.height() * 0.35; } else if y < self.top { self.top = y; } else if y + 2.0 * lh + 12.0 > self.top + r.height() { self.top = y + 2.0 * lh + 12.0 - r.height(); } }
        self.top = self.top.clamp(0.0, max); let a = (self.top / lh) as usize; let (s0, s1) = b.sel.range();
        for i in a.saturating_sub(1)..(a + (r.height() / lh) as usize + 2).min(b.line_count()) {
            let y = r.top() + 12.0 + i as f32 * lh - self.top; let row = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), lh)); let err = cx.errors.and_then(|e| e.get(&(i as u32 + 1))); let bad = err.is_some_and(|e| e.kind == rc_tex::Kind::Error);
            if bad { p.rect_filled(row, 0.0, alpha(t.err, 0.11)); } else if i == b.sel.head.line { p.rect_filled(row, 0.0, alpha(t.acc, 0.07)); }
            let c = if bad { t.err } else if err.is_some() { t.warn } else if i == b.sel.head.line { t.acc } else { alpha(t.mut_(), 0.5) }; p.text(pos2(r.left() + 42.0, row.center().y), Align2::RIGHT_CENTER, i + 1, mono(size * 0.88), c);
            let g = p.layout_no_wrap(b.line(i).into(), mono(size), t.ink); let x = |col: usize| g.pos_from_cursor(epaint::text::cursor::CCursor::new(b.line(i)[..col].chars().count())).left() + r.left() + 60.0;
            if !b.sel.is_empty() && i >= s0.line && i <= s1.line { let xa = if i == s0.line { x(s0.col) } else { r.left() + 60.0 }; let xb = if i == s1.line { x(s1.col) } else { x(b.line(i).len()) + cw / 2.0 }; p.rect_filled(Rect::from_x_y_ranges(xa..=xb, row.y_range()), 0.0, alpha(t.acc, 0.32)); }
            if foc && i == b.sel.head.line { p.vline(x(b.sel.head.col), row.y_range(), Stroke::new(2.0, t.acc)); }
            p.galley(pos2(r.left() + 60.0, row.center().y - g.size().y / 2.0), g, t.ink);
        }
        out
    }
}
