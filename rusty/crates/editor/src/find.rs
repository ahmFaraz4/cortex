//! Find and replace bar and its hits. One bar per editor pane; it stays open when another file is shown.
use egui::*;
use rc_text::{Buffer, Pos, Sel};
use rc_ui::{alpha, font, icon_btn, input, th, Btn};

const UP: &str = r#"<path d="m6 15 6-6 6 6"/>"#;
const DOWN: &str = r#"<path d="m6 9 6 6 6-6"/>"#;
/// A hit: line and bytes in it.
pub type Hit = (usize, usize, usize);

#[derive(Clone, Debug, Default)]
pub struct FindBar { open: bool, q: String, r: String, /// hits for (text revision, search text, first line's address)
    hits: Vec<Hit>, key: (u64, String, usize), stale_since: Option<f64>, counter: String, focus_q: bool, pub(crate) pop: f64, opened: f64 }

/// Plain search ignoring case, hits do not overlap. `q` in lower case.
fn find_line(l: &str, line: usize, q: &str, out: &mut Vec<Hit>) {
    if q.is_ascii() && l.is_ascii() {
        let (b, k) = (l.as_bytes(), q.as_bytes()); if b.len() < k.len() { return; } let mut i = 0;
        while i + k.len() <= b.len() { if b[i].to_ascii_lowercase() == k[0] && b[i..i + k.len()].eq_ignore_ascii_case(k) { out.push((line, i, i + k.len())); i += k.len(); } else { i += 1; } }
        return;
    }
    let (mut low, mut at) = (String::with_capacity(l.len()), Vec::with_capacity(l.len() + 1));
    for (i, c) in l.char_indices() { for x in c.to_lowercase() { let n = low.len(); low.push(x); at.resize(low.len(), i); debug_assert!(n < low.len()); } } at.push(l.len());
    let mut i = 0; while let Some(k) = low[i..].find(q) { let (a, e) = (i + k, i + k + q.len()); let z = at[e]; if at[a] < z { out.push((line, at[a], z)); } i = e; }
}
pub fn find_all(b: &Buffer, q: &str) -> Vec<Hit> { let mut v = vec![]; let q = q.to_lowercase(); if !q.is_empty() { for (i, l) in b.lines().iter().enumerate() { find_line(l, i, &q, &mut v); } } v }

impl FindBar {
    pub fn is_open(&self) -> bool { self.open }
    pub fn query(&self) -> &str { &self.q }
    /// Ctrl+F: opens the bar with the cursor in "Find"; a selection inside one line becomes the search text.
    pub fn open(&mut self, buf: &Buffer) { let (a, b) = buf.sel.range(); if a != b && a.line == b.line { self.q = buf.selected(); } self.open = true; self.focus_q = true; self.key.0 = 0; }
    pub fn close(&mut self) { self.open = false; self.hits.clear(); self.key.0 = 0; }
    pub(crate) fn hits(&self) -> &[Hit] { if self.open { &self.hits } else { &[] } }
    pub(crate) fn current(&self, buf: &Buffer) -> Option<Hit> { let (a, b) = buf.sel.range(); (a.line == b.line && a != b).then_some((a.line, a.col, b.col)).filter(|h| self.hits.binary_search(h).is_ok()) }
    fn count(&mut self, buf: &Buffer) {
        let n = self.hits.len(); let cur = self.current(buf).and_then(|h| self.hits.binary_search(&h).ok());
        self.counter = if self.q.is_empty() { String::new() } else if n == 0 { "No match".into() } else if let Some(i) = cur { format!("{} of {n}", i + 1) } else { format!("{n} match{}", if n == 1 { "" } else { "es" }) };
    }
    fn search(&mut self, buf: &Buffer) { self.hits = find_all(buf, &self.q); self.key = (buf.rev(), self.q.clone(), buf.lines().as_ptr() as usize); self.stale_since = None; }
    fn step(&mut self, buf: &Buffer, back: bool) -> Option<(Pos, Pos)> {
        self.search(buf); let (a, b) = buf.sel.range(); if self.hits.is_empty() { return None; }
        let i = if back { self.hits.partition_point(|h| (h.0, h.1) < (a.line, a.col)).checked_sub(1).unwrap_or(self.hits.len() - 1) } else { let i = self.hits.partition_point(|h| (h.0, h.1) < (b.line, b.col)); if i == self.hits.len() { 0 } else { i } };
        let h = self.hits[i]; Some((Pos::new(h.0, h.1), Pos::new(h.0, h.2)))
    }
    /// Draws the bar at the top of the pane. Returns a range to select and show, whether the bar was closed, and a toast.
    pub(crate) fn ui(&mut self, ui: &mut Ui, buf: &mut Buffer, ro: bool) -> (Option<(Pos, Pos)>, bool, Option<String>) {
        let t = th(ui.ctx()); let now = ui.input(|i| i.time); if self.focus_q { self.opened = now; }
        // new text or search text: at once when typed here, 80 ms after edits
        if self.key.1 != self.q || self.key.0 == 0 { self.search(buf); self.count(buf); }
        else if self.key.0 != buf.rev() { let s = *self.stale_since.get_or_insert(now); if now - s >= 0.08 || self.hits.last().is_some_and(|h| h.0 >= buf.line_count()) { self.search(buf); } else { ui.ctx().request_repaint_after_secs((0.08 - (now - s)) as f32); } }
        let (mut go, mut close, mut toast, mut step) = (None, false, None, None); let none = !self.q.is_empty() && self.hits.is_empty();
        let k = ((now - self.opened) / 0.22).clamp(0.0, 1.0) as f32; if k < 1.0 { ui.ctx().request_repaint(); }
        let f = Frame::new().fill(t.side).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
            ui.set_width(ui.available_width()); ui.multiply_opacity(0.3 + 0.7 * k);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let q = input(ui, &mut self.q, "Find", 190.0);
                if std::mem::take(&mut self.focus_q) { q.request_focus(); if let Some(mut s) = text_edit::TextEditState::load(ui.ctx(), q.id) { s.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(self.q.chars().count())))); s.store(ui.ctx(), q.id); } }
                if none { ui.painter().rect_stroke(q.rect.expand(1.5), 10.0, Stroke::new(3.0, alpha(t.err, 0.2)), StrokeKind::Middle); ui.painter().rect_stroke(q.rect, 9.0, Stroke::new(1.0, t.err), StrokeKind::Inside); }
                let (enter, esc, shift) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape), i.modifiers.shift));
                if q.lost_focus() && enter { step = Some(shift); q.request_focus(); } if (q.has_focus() || q.lost_focus()) && esc { close = true; }
                let (r, _) = ui.allocate_exact_size(vec2(62f32.max(ui.painter().layout_no_wrap(self.counter.clone(), font(12.0), t.ink).size().x), 30.0), Sense::hover()); ui.painter().text(r.left_center(), Align2::LEFT_CENTER, &self.counter, font(12.0), t.mut_());
                if icon_btn(ui, UP, false, "Previous (Shift+Enter)").clicked() { step = Some(true); q.request_focus(); } if icon_btn(ui, DOWN, false, "Next (Enter)").clicked() { step = Some(false); q.request_focus(); }
                let w = input(ui, &mut self.r, "Replace", 190.0); if (w.has_focus() || w.lost_focus()) && esc { close = true; }
                if Btn::new("Replace").enabled(!ro).show(ui).clicked() && !self.q.is_empty() { if self.current(buf).is_some() || buf.selected().to_lowercase() == self.q.to_lowercase() { buf.break_undo(); buf.insert(&self.r); buf.break_undo(); } step = Some(false); q.request_focus(); }
                if Btn::new("All").enabled(!ro).show(ui).clicked() && !self.q.is_empty() { self.replace_all(buf); toast = Some("Replaced all".to_string()); }
                if icon_btn(ui, r#"<path d="M7 7l10 10M17 7 7 17"/>"#, false, "Close (Esc)").clicked() { close = true; }
            });
        });
        let r = f.response.rect; ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, t.line));
        if self.key.1 != self.q { self.search(buf); self.count(buf); }
        if let Some(back) = step { if let Some(s) = self.step(buf, back) { buf.sel = Sel { anchor: s.0, head: s.1 }; self.pop = now; go = Some(s); } self.count(buf); }
        if close { self.close(); }
        (go, close, toast)
    }
    /// Every hit replaced as one undoable edit; the caret goes to the end of the text, as in the old editor.
    pub fn replace_all(&mut self, buf: &mut Buffer) {
        let hits = find_all(buf, &self.q);
        if !hits.is_empty() {
            let mut out = String::new(); let mut k = 0;
            for (i, l) in buf.lines().iter().enumerate() { if i > 0 { out.push('\n'); } let mut p = 0; while let Some(h) = hits.get(k).filter(|h| h.0 == i) { out += &l[p..h.1]; out += &self.r; p = h.2; k += 1; } out += &l[p..]; }
            let n = buf.len(); buf.break_undo(); buf.edit(vec![rc_text::Edit { range: 0..n, text: out }], None); buf.break_undo();
        }
        self.search(buf); self.count(buf);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_and_steps() {
        let mut b = Buffer::new("The the ÄÖ\nxtheTHE äö\n"); assert_eq!(find_all(&b, "THE"), vec![(0, 0, 3), (0, 4, 7), (1, 1, 4), (1, 4, 7)]); assert_eq!(find_all(&b, "äö"), vec![(0, 8, 12), (1, 8, 12)]);
        let mut f = FindBar { open: true, q: "the".into(), r: "a$1".into(), ..Default::default() };
        assert_eq!(f.step(&b, true), Some((Pos::new(1, 4), Pos::new(1, 7)))); let s = f.step(&b, false).unwrap(); b.sel = Sel { anchor: s.0, head: s.1 }; f.count(&b); assert_eq!(f.counter, "1 of 4");
        f.replace_all(&mut b); assert_eq!(&*b.text(), "a$1 a$1 ÄÖ\nxa$1a$1 äö\n"); assert_eq!(f.counter, "No match"); b.undo(); assert_eq!(&*b.text(), "The the ÄÖ\nxtheTHE äö\n");
    }
}
