//! The terminal widget: paints the cells of a [`Terminal`] and sends it keys, mouse and pastes.
//!
//! The screen is copied only after output, scrolling or a change of selection, colours or size; each row keeps its text layouts
//! until its cells change. So an idle terminal costs a few cached draw calls and heavy output costs one copy per frame.
use crate::keys::{self, Mouse};
use egui::{text::{LayoutJob, LayoutSection}, *};
use rc_term::{names::Tracker, vt::{grid::{Dimensions, Scroll}, index::{Column, Line, Point, Side}, selection::{Selection, SelectionType}, term::{cell::Flags, point_to_viewport, viewport_to_point, TermMode}, vte::ansi::{Color as VC, CursorShape, NamedColor}}, Palette, Terminal};
use rc_ui::{code_w, th, Theme};
use std::{collections::HashMap, sync::Arc};

const SIZE: f32 = 13.0;
pub const PAD: Vec2 = vec2(8.0, 2.0);
/// Space for the scroll bar, as the old terminal kept it.
const BAR: f32 = 14.0;
const BLINK: f64 = 0.6;

/// What happened in the terminal.
#[derive(Clone, Debug, PartialEq)]
pub enum ViewEvent { Copy(String), OpenUrl(String), /// a name for the tab, from the first prompt
    Name(String), Focused }

const BOLD: u8 = 1; const ITALIC: u8 = 2; const UNDER: u8 = 4; const STRIKE: u8 = 8; const WIDE: u8 = 16; const DOUBLE: u8 = 32;
#[derive(Clone, Copy, PartialEq)]
struct Cell { c: char, fg: Color32, bg: Color32, fl: u8, /// index into `Snap::marks` + 1 (combining characters)
    mark: u16 }
#[derive(Clone, Default, PartialEq)]
struct RowCells { cells: Vec<Cell>, marks: Vec<String> }
#[derive(Default)]
struct Row { src: RowCells, runs: Vec<(f32, Arc<LayoutJob>, f32)>, bgs: Vec<(usize, usize, Color32)>, lines: Vec<(usize, usize, Color32, u8)>, boxes: Vec<(usize, char, Color32)> }
#[derive(Clone, Copy, PartialEq, Default)]
struct Key { rev: u64, off: usize, cols: u16, rows: u16, theme: u64, local: u64 }

pub struct TermView {
    pub term: Terminal, rows: Vec<Row>, key: Key, cursor: Option<(usize, usize, CursorShape, bool)>, mode: TermMode, history: usize, offset: usize,
    /// Asks for a name after the first prompt.
    pub tracker: Option<Tracker>, pub claude: bool,
    local: u64, blink0: f64, last_click: (f64, Point, u8), pressing: Option<u8>, mouse_cell: (usize, usize), wheel: f32, was_focused: bool, v_down: bool, preedit: String, bar_until: f64, moved: bool, scroll_at: f64,
    selecting: bool, fits: HashMap<char, bool>, /// frames in which the screen was copied, for tests
    pub copies: u64,
}
impl TermView {
    pub fn new(term: Terminal, claude: bool) -> Self {
        TermView { term, rows: vec![], key: Key::default(), cursor: None, mode: TermMode::default(), history: 0, offset: 0, tracker: claude.then(Tracker::default), claude, local: 1, blink0: 0.0, last_click: (-9.0, Point::new(Line(0), Column(0)), 0), pressing: None, mouse_cell: (usize::MAX, 0), wheel: 0.0, was_focused: false, v_down: false, preedit: String::new(), bar_until: 0.0, moved: false, scroll_at: 0.0, selecting: false, fits: HashMap::new(), copies: 0 }
    }
    /// Size of one cell in points: whole pixels in height, so rows stay sharp.
    pub fn cell(ctx: &Context) -> Vec2 { let ppp = ctx.pixels_per_point(); let w = ctx.fonts_mut(|f| f.glyph_width(&code_w(SIZE, 400), 'M')); vec2(w, ((17.0 * ppp).ceil() * 1.15).floor() / ppp) }
    /// Columns and rows that fit into an area of this size.
    pub fn fit(ctx: &Context, size: Vec2) -> (u16, u16) { let c = Self::cell(ctx); ((((size.x - PAD.x - BAR) / c.x).floor()).clamp(2.0, 999.0) as u16, (((size.y - PAD.y) / c.y).floor()).clamp(2.0, 999.0) as u16) }
    pub fn selection(&self) -> Option<String> { self.term.lock().selection_to_string().filter(|s| !s.is_empty()) }
    pub fn has_selection(&self) -> bool { self.term.lock().selection.as_ref().is_some_and(|s| !s.is_empty()) }
    /// Sends input as typed by the user: jumps to the bottom and restarts the blinking.
    fn input(&mut self, b: Vec<u8>, now: f64, ev: &mut Vec<ViewEvent>) {
        if let Some(t) = &mut self.tracker && let Some(n) = t.input(&String::from_utf8_lossy(&b)) { self.tracker = None; ev.push(ViewEvent::Name(n)); }
        self.blink0 = now; let had = { let mut t = self.term.lock(); let had = t.selection.take().is_some(); if t.grid().display_offset() != 0 { t.scroll_display(Scroll::Bottom); } had };
        if had { self.local += 1; }
        self.term.write(b);
    }
    /// Pastes text as if the user had done it.
    pub fn paste(&mut self, text: &str, submit: bool, ev: &mut Vec<ViewEvent>) {
        if let Some(t) = &mut self.tracker && let Some(n) = t.input(&format!("\x1b[200~{text}\x1b[201~{}", if submit { "\r" } else { "" })) { self.tracker = None; ev.push(ViewEvent::Name(n)); }
        self.term.lock().scroll_display(Scroll::Bottom); self.term.paste(text, submit, self.claude);
    }

    /// Fills `rect`. `blocked`: a menu or dialog lies above, so keys are not for the terminal.
    pub fn ui(&mut self, ui: &mut Ui, id: Id, rect: Rect, blocked: bool) -> Vec<ViewEvent> {
        let mut ev = vec![]; let ctx = ui.ctx().clone(); let t = th(&ctx); let now = ctx.input(|i| i.time);
        let resp = ui.interact(rect, id, Sense::click_and_drag()); let cell = Self::cell(&ctx); let org = rect.min + PAD;
        let (cols, rows) = Self::fit(&ctx, rect.size()); if rect.width() > 40.0 && rect.height() > 20.0 { self.term.resize(cols, rows); }
        let focused = resp.has_focus() && !blocked;
        if resp.has_focus() { ctx.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true })); }
        let win = ctx.input(|i| i.focused); let active = focused && win;
        if active != self.was_focused { self.was_focused = active; self.blink0 = now; if self.mode.contains(TermMode::FOCUS_IN_OUT) { self.term.write(if active { "\x1b[I" } else { "\x1b[O" }); } if active { ev.push(ViewEvent::Focused); } }
        if focused { self.keys(&ctx, now, &mut ev); }
        self.mouse(ui, &resp, rect, org, cell, now, &mut ev);
        self.copy_screen(&ctx, &t);
        // paint
        let p = ui.painter_at(rect); let ppp = ctx.pixels_per_point(); let px = |x: f32| (x * ppp).round() / ppp; p.rect_filled(rect, 0.0, t.side);
        let org = pos2(px(org.x), px(org.y)); let x = |c: usize| px(org.x + c as f32 * cell.x); let sel = self.sel_ranges();
        let dy = px((cell.y - ctx.fonts_mut(|f| f.row_height(&code_w(SIZE, 400)))) / 2.0);
        for (i, r) in self.rows.iter().enumerate() {
            let y = org.y + i as f32 * cell.y; if y > rect.bottom() { break; }
            let area = |a: usize, b: usize| Rect::from_min_max(pos2(x(a), y), pos2(x(b), y + cell.y));
            for &(a, b, c) in &r.bgs { p.rect_filled(area(a, b), 0.0, c); }
            if let Some(Some((a, b))) = sel.get(i) { p.rect_filled(area(*a, *b), 0.0, Color32::from_rgba_unmultiplied(127, 127, 127, 89)); }
            for (cx, job, _) in &r.runs { let g = ctx.fonts_mut(|f| f.layout_job((**job).clone())); p.galley(pos2(org.x + cx, y + dy), g, t.ink); }
            for &(c, ch, col) in &r.boxes { draw_box(&p, area(c, c + 1), ch, col, ppp); }
            for &(a, b, c, k) in &r.lines { let ly = |o: f32| px(y + o); let w = 1.0f32.max(1.0 / ppp); let l = |o: f32| { p.rect_filled(Rect::from_min_size(pos2(x(a), ly(o)), vec2(x(b) - x(a), w)), 0.0, c); }; if k == STRIKE { l(cell.y * 0.52); } else { l(cell.y - 3.0); if k == DOUBLE { l(cell.y - 1.0); } } }
        }
        if let Some((c, r, shape, wide)) = self.cursor {
            let q = Rect::from_min_max(pos2(x(c), org.y + r as f32 * cell.y), pos2(x(c + 1 + wide as usize), org.y + (r + 1) as f32 * cell.y));
            if !active { p.rect_stroke(q, 0.0, Stroke::new(1.0, t.acc), StrokeKind::Inside); }
            else {
                let phase = ((now - self.blink0) / BLINK).max(0.0); if phase as u64 % 2 == 0 {
                    match shape {
                        CursorShape::Beam => { p.rect_filled(Rect::from_min_size(q.min, vec2(1.0, q.height())), 0.0, t.acc); }
                        CursorShape::Underline => { p.rect_filled(Rect::from_min_max(pos2(q.left(), q.bottom() - 1.0), q.max), 0.0, t.acc); }
                        CursorShape::HollowBlock => { p.rect_stroke(q, 0.0, Stroke::new(1.0, t.acc), StrokeKind::Inside); }
                        _ => { p.rect_filled(q, 0.0, t.acc); if let Some(k) = self.rows.get(r).and_then(|x| x.src.cells.get(c)) && k.c != ' ' { p.text(pos2(org.x + c as f32 * cell.x, q.top() + dy), Align2::LEFT_TOP, k.c, code_w(SIZE, if k.fl & BOLD > 0 { 700 } else { 400 }), t.side); } }
                    }
                }
                ctx.request_repaint_after_secs(((1.0 - phase.fract()) * BLINK + 0.002) as f32);
            }
            if focused {
                if !self.preedit.is_empty() { let g = p.layout_no_wrap(self.preedit.clone(), code_w(SIZE, 400), t.ink); let b = Rect::from_min_size(q.min, vec2(g.size().x, cell.y)); p.rect_filled(b, 0.0, t.raise); p.galley(q.min + vec2(0.0, dy), g, t.ink); p.hline(b.x_range(), b.bottom() - 1.0, Stroke::new(1.0, t.acc)); }
                ctx.output_mut(|o| o.ime = Some(output::IMEOutput { purpose: viewport::IMEPurpose::Terminal, rect, cursor_rect: q, should_interrupt_composition: false }));
            }
        }
        self.bar(ui, id, rect, rows as usize, now, &t);
        ev
    }

    fn keys(&mut self, ctx: &Context, now: f64, ev: &mut Vec<ViewEvent>) {
        let (events, m) = ctx.input(|i| (i.events.clone(), i.modifiers)); let mut alt_done = false;
        for e in events {
            match e {
                Event::Text(s) if self.preedit.is_empty() => { if alt_done { alt_done = false; continue; } let mut b = if m.alt && !m.ctrl { vec![27] } else { vec![] }; b.extend(s.as_bytes()); self.input(b, now, ev); }
                Event::Ime(ImeEvent::Commit(s)) => { self.preedit.clear(); if !s.is_empty() { self.input(s.into_bytes(), now, ev); } }
                Event::Ime(ImeEvent::Preedit { text, .. }) => self.preedit = text,
                Event::Copy => if let Some(s) = self.selection() { ev.push(ViewEvent::Copy(s)); } else { self.input(vec![3], now, ev); },
                // Windows also reports Shift+Delete as "cut"
                Event::Cut => { let b = if m.ctrl || m.command { vec![24] } else { b"\x1b[3;2~".to_vec() }; self.input(b, now, ev) }
                Event::Paste(s) => { self.v_down = true; self.blink0 = now; self.paste(&s, false, ev); }
                Event::PasteImage(..) => { self.v_down = true; self.paste_picture(now, ev); }
                Event::Key { key: egui::Key::V, pressed: false, .. } => { if !self.v_down { self.paste_picture(now, ev); } self.v_down = false; }
                Event::Key { key, pressed: true, modifiers, .. } if self.preedit.is_empty() => {
                    if key == egui::Key::V { self.v_down = true; }
                    if modifiers.shift && !modifiers.ctrl && matches!(key, egui::Key::PageUp | egui::Key::PageDown) { self.scroll(if key == egui::Key::PageUp { Scroll::PageUp } else { Scroll::PageDown }, now); continue; }
                    if let Some(b) = keys::encode(key, modifiers, self.mode) { alt_done = modifiers.alt; self.input(b, now, ev); }
                }
                _ => {}
            }
        }
    }
    /// Ctrl+V without text: Claude Code takes the picture from the clipboard itself (Alt+V on Windows).
    fn paste_picture(&mut self, now: f64, ev: &mut Vec<ViewEvent>) { if self.claude { self.input(if cfg!(windows) { b"\x1bv".to_vec() } else { vec![22] }, now, ev); } }
    fn scroll(&mut self, s: Scroll, now: f64) { self.term.lock().scroll_display(s); self.bar_until = now + 0.8; }

    fn mouse(&mut self, ui: &mut Ui, resp: &Response, rect: Rect, org: Pos2, cell: Vec2, now: f64, ev: &mut Vec<ViewEvent>) {
        let ctx = ui.ctx().clone(); let over = resp.contains_pointer(); let (cols, rows) = self.term.size(); let (cols, rows) = (cols as usize, rows as usize);
        if !over && self.pressing.is_none() && !self.selecting { return; }
        let at = |p: Pos2| { let q = (p - org) / cell; ((q.x.floor().max(0.0) as usize).min(cols - 1), (q.y.floor().max(0.0) as usize).min(rows - 1), if q.x.rem_euclid(1.0) < 0.5 && q.x < cols as f32 { Side::Left } else { Side::Right }) };
        let (events, m, pos) = ctx.input(|i| (i.events.clone(), i.modifiers, i.pointer.latest_pos())); let mode = self.mode; let report = mode.intersects(TermMode::MOUSE_MODE);
        let btn = |b: PointerButton| match b { PointerButton::Primary => Some(0u8), PointerButton::Middle => Some(1), PointerButton::Secondary => Some(2), _ => None };
        let bar = Rect::from_min_max(pos2(rect.right() - BAR, rect.top()), rect.max); let link = pos.filter(|p| over && !bar.contains(*p)).and_then(|p| { let a = at(p); self.link(a.0, a.1) });
        for e in events {
            match e {
                Event::PointerButton { pos: p, button, pressed: true, modifiers } if over && rect.contains(p) && !(bar.contains(p) && self.history > 0) => {
                    resp.request_focus(); let (c, r, side) = at(p);
                    if report && !modifiers.shift { if let Some(b) = btn(button) { self.pressing = Some(b); if let Some(x) = keys::mouse(Mouse::Press(b), c, r, modifiers, mode) { self.term.write(x); } } continue; }
                    if button != PointerButton::Primary { continue; }
                    let mut t = self.term.lock(); let pt = viewport_to_point(t.grid().display_offset(), Point::new(r, Column(c)));
                    if modifiers.shift && t.selection.is_some() { if let Some(s) = &mut t.selection { s.update(pt, side); } }
                    else { let n = if now - self.last_click.0 < 0.4 && self.last_click.1 == pt { self.last_click.2 % 3 + 1 } else { 1 }; self.last_click = (now, pt, n);
                        t.selection = Some(Selection::new([SelectionType::Simple, SelectionType::Semantic, SelectionType::Lines][n as usize - 1], pt, side)); }
                    drop(t); self.selecting = true; self.moved = false; self.local += 1;
                }
                Event::PointerButton { pos: p, button, pressed: false, modifiers } => {
                    if let Some(b) = self.pressing.take() { let (c, r, _) = at(p); if btn(button) == Some(b) { if let Some(x) = keys::mouse(Mouse::Release(b), c, r, modifiers, mode) { self.term.write(x); } } else { self.pressing = Some(b); } }
                    if button == PointerButton::Primary && self.selecting { self.selecting = false; let mut t = self.term.lock(); if t.selection.as_ref().is_some_and(|s| s.is_empty()) { t.selection = None; } drop(t); self.local += 1;
                        if !self.moved && let Some((_, _, u, osc)) = &link && (*osc || modifiers.ctrl) { ev.push(ViewEvent::OpenUrl(u.clone())); } }
                }
                Event::PointerMoved(p) => {
                    let (c, r, side) = at(p); let fresh = (c, r) != self.mouse_cell; if fresh { self.mouse_cell = (c, r); self.moved = true; }
                    if report && fresh && !self.selecting && (over || self.pressing.is_some()) { if let Some(x) = keys::mouse(Mouse::Move(self.pressing.unwrap_or(3)), c, r, m, mode) { self.term.write(x); } }
                    if self.selecting { let mut t = self.term.lock(); let pt = viewport_to_point(t.grid().display_offset(), Point::new(r, Column(c))); if let Some(s) = &mut t.selection { s.update(pt, side); } drop(t); self.local += 1; }
                }
                Event::MouseWheel { unit, delta, modifiers, .. } if over && !modifiers.ctrl => {
                    self.wheel += match unit { MouseWheelUnit::Point => delta.y / cell.y, MouseWheelUnit::Line => delta.y * 3.0, MouseWheelUnit::Page => delta.y * rows as f32 };
                    let n = self.wheel.trunc(); self.wheel -= n; if n == 0.0 { continue; } let n = n as i32;
                    let (c, r, _) = pos.map(at).unwrap_or((0, 0, Side::Left));
                    // the program gets one report per notch; without mouse support a full-screen program gets arrow keys
                    if report && !modifiers.shift { if let Some(x) = keys::mouse(Mouse::Wheel(n > 0), c, r, modifiers, mode) { let k = (n.abs() / 3).max(1); for _ in 0..k { self.term.write(x.clone()); } } }
                    else if mode.contains(TermMode::ALT_SCREEN) { if mode.contains(TermMode::ALTERNATE_SCROLL) { let k = keys::encode(if n > 0 { egui::Key::ArrowUp } else { egui::Key::ArrowDown }, Modifiers::NONE, mode).unwrap_or_default(); self.term.write(k.repeat(n.unsigned_abs() as usize)); } }
                    else { self.scroll(Scroll::Delta(n), now); }
                }
                _ => {}
            }
        }
        // a drag beyond the edge scrolls
        if self.selecting && let Some(p) = pos { let d = if p.y < org.y { org.y - p.y } else if p.y > rect.bottom() { rect.bottom() - p.y } else { 0.0 };
            if d != 0.0 { if now >= self.scroll_at { self.scroll_at = now + 0.05; self.scroll(Scroll::Delta((d / cell.y).abs().ceil().min(15.0) as i32 * d.signum() as i32), now); let (c, r, side) = at(p); let mut t = self.term.lock(); let pt = viewport_to_point(t.grid().display_offset(), Point::new(r, Column(c))); if let Some(s) = &mut t.selection { s.update(pt, side); } drop(t); self.local += 1; } ctx.request_repaint_after_secs(0.05); } }
        if over && !self.selecting { if let Some((a, b, u, osc)) = link { let p = ui.painter_at(rect); let y = org.y + (self.mouse_cell.1 as f32 + 1.0) * cell.y - 2.0; let t = th(&ctx);
                // drawn above the text of this frame through a foreground shape
                let q = p.with_layer_id(LayerId::new(Order::Foreground, resp.id.with("link"))); q.hline(org.x + a as f32 * cell.x..=org.x + b as f32 * cell.x, y, Stroke::new(1.0, t.ink));
                if osc || m.ctrl { ctx.set_cursor_icon(CursorIcon::PointingHand); } else { ctx.set_cursor_icon(CursorIcon::Text); } resp.clone().on_hover_text_at_pointer(if osc { u } else { format!("{u}\nCtrl+click to open") }); }
            else if !report && !pos.is_some_and(|p| bar.contains(p) && self.history > 0) { ctx.set_cursor_icon(CursorIcon::Text); } }
    }
    /// Link under a cell: columns, address, and whether the program marked it (OSC 8) instead of us finding it in the text.
    fn link(&self, c: usize, r: usize) -> Option<(usize, usize, String, bool)> {
        { let t = self.term.lock(); let l = Line(r as i32 - t.grid().display_offset() as i32); if r < t.screen_lines() && c < t.columns() { let row = &t.grid()[l];
            if let Some(h) = row[Column(c)].hyperlink() { let same = |i: usize| row[Column(i)].hyperlink().is_some_and(|x| x == h); let mut a = c; while a > 0 && same(a - 1) { a -= 1; } let mut b = c + 1; while b < t.columns() && same(b) { b += 1; } return Some((a, b, h.uri().to_string(), true)).filter(|x| x.2.starts_with("http")); } } }
        let row: Vec<char> = self.rows.get(r)?.src.cells.iter().map(|c| c.c).collect(); let ok = |c: char| !c.is_whitespace() && !matches!(c, '"' | '\'' | '<' | '>' | '`' | '│' | '|'); if !ok(*row.get(c)?) { return None; }
        let mut a = c; while a > 0 && ok(row[a - 1]) { a -= 1; } let mut b = c; while b < row.len() && ok(row[b]) { b += 1; }
        let w: String = row[a..b].iter().collect(); let i = w.find("https://").or_else(|| w.find("http://"))?; a += w[..i].chars().count(); let u = w[i..].trim_end_matches(['.', ',', ';', ':', ')', ']', '}', '!', '?']); let b = a + u.chars().count(); (a <= c && c < b && u.len() > 10).then(|| (a, b, u.to_string(), false))
    }
    /// Selected columns of each visible row.
    fn sel_ranges(&self) -> Vec<Option<(usize, usize)>> {
        let t = self.term.lock(); let Some(r) = t.selection.as_ref().and_then(|s| s.to_range(&t)) else { return vec![] }; let off = t.grid().display_offset() as i32; let cols = t.columns();
        (0..t.screen_lines() as i32).map(|i| { let l = i - off; if l < r.start.line.0 || l > r.end.line.0 { return None; } Some((if l == r.start.line.0 { r.start.column.0 } else { 0 }, if l == r.end.line.0 { (r.end.column.0 + 1).min(cols) } else { cols })) }).collect()
    }

    fn copy_screen(&mut self, ctx: &Context, t: &Theme) {
        self.term.take_dirty();
        let theme = { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); (t.side, t.ink, t.acc).hash(&mut h); h.finish() };
        if theme != self.key.theme { let c = |c: Color32| [c.r(), c.g(), c.b()]; self.term.set_palette(Palette { fg: c(t.ink), bg: c(t.side), cursor: c(t.acc), ..Default::default() }); }
        let (cols, rows) = self.term.size(); let rev = self.term.revision(); let key = Key { rev, off: 0, cols, rows, theme, local: self.local };
        if key == (Key { off: 0, ..self.key }) && self.term.lock().grid().display_offset() == self.key.off { return; }
        self.copies += 1; let pal = self.term.palette();
        let mut out: Vec<RowCells> = Vec::with_capacity(rows as usize);
        {
            let term = self.term.lock(); let g = term.grid(); let off = g.display_offset(); self.key = Key { off, ..key }; self.offset = off; self.history = g.history_size(); self.mode = *term.mode(); let over = term.colors();
            let col = |i: usize| { if let Some(c) = over[i] { return Color32::from_rgb(c.r, c.g, c.b); } let c = pal.color(i); Color32::from_rgb(c[0], c[1], c[2]) };
            let conv = |c: VC, bold: bool, fg: bool| match c {
                VC::Spec(c) => Color32::from_rgb(c.r, c.g, c.b), VC::Indexed(i) => col(if fg && bold && i < 8 { i as usize + 8 } else { i as usize }),
                VC::Named(n) => match n { NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::DimForeground => col(256), NamedColor::Background => col(257), NamedColor::Cursor => col(258), n if (n as usize) < 16 => col(if fg && bold && (n as usize) < 8 { n as usize + 8 } else { n as usize }), n => col((n as usize).saturating_sub(NamedColor::DimBlack as usize).min(7)) },
            };
            for i in 0..term.screen_lines() as i32 {
                let row = &g[Line(i - off as i32)]; let mut r = RowCells { cells: Vec::with_capacity(cols as usize), marks: vec![] };
                for c in &row[..] {
                    let f = c.flags; let bold = f.contains(Flags::BOLD); let mut fg = conv(c.fg, bold, true); let mut bg = conv(c.bg, false, false);
                    if f.contains(Flags::INVERSE) { std::mem::swap(&mut fg, &mut bg); }
                    if f.contains(Flags::DIM) { fg = rc_ui::mix(fg, bg, 0.5); }
                    if bg == t.side { bg = Color32::TRANSPARENT; }
                    let mut fl = 0; for (a, b) in [(Flags::BOLD, BOLD), (Flags::ITALIC, ITALIC), (Flags::STRIKEOUT, STRIKE), (Flags::WIDE_CHAR, WIDE), (Flags::DOUBLE_UNDERLINE, DOUBLE)] { if f.contains(a) { fl |= b; } } if f.intersects(Flags::ALL_UNDERLINES) || c.hyperlink().is_some() { fl |= UNDER; }
                    let hide = f.intersects(Flags::HIDDEN | Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) || c.c < ' ';
                    let mark = c.zerowidth().filter(|z| !z.is_empty()).map_or(0, |z| { r.marks.push(z.iter().collect()); r.marks.len() as u16 });
                    r.cells.push(Cell { c: if hide { ' ' } else { c.c }, fg, bg, fl, mark });
                }
                out.push(r);
            }
            let pt = g.cursor.point; let shape = term.cursor_style().shape;
            self.cursor = point_to_viewport(off, pt).filter(|p| p.line < rows as usize && self.mode.contains(TermMode::SHOW_CURSOR) && shape != CursorShape::Hidden).map(|p| (p.column.0.min(cols as usize - 1), p.line, shape, g[pt.line][pt.column].flags.contains(Flags::WIDE_CHAR)));
        }
        let cw = Self::cell(ctx).x; self.rows.resize_with(out.len(), Row::default);
        for (row, src) in self.rows.iter_mut().zip(out) { if row.src != src || row.runs.is_empty() && !row.src.cells.is_empty() { build(ctx, row, src, cw, &mut self.fits); } }
    }

    fn bar(&mut self, ui: &mut Ui, id: Id, rect: Rect, rows: usize, now: f64, t: &Theme) {
        if self.history == 0 || self.mode.contains(TermMode::ALT_SCREEN) { return; }
        let track = Rect::from_min_max(pos2(rect.right() - BAR, rect.top()), rect.max); let r = ui.interact(track, id.with("bar"), Sense::click_and_drag());
        let total = (self.history + rows) as f32; let h = (track.height() * rows as f32 / total).max(20.0); let room = track.height() - h; let y = track.top() + room * (1.0 - self.offset as f32 / self.history as f32);
        if (r.dragged() || r.clicked() || r.is_pointer_button_down_on()) && let Some(p) = r.interact_pointer_pos() { let want = ((1.0 - (p.y - h / 2.0 - track.top()) / room.max(1.0)).clamp(0.0, 1.0) * self.history as f32).round() as i32; let d = want - self.offset as i32; if d != 0 { self.scroll(Scroll::Delta(d), now); ui.ctx().request_repaint(); } }
        let hot = r.hovered() || r.dragged(); let show = hot || now < self.bar_until || self.offset > 0; if now < self.bar_until { ui.ctx().request_repaint_after_secs((self.bar_until - now) as f32 + 0.01); }
        let a = ui.ctx().animate_bool_with_time(id.with("bara"), show, 0.15); if a > 0.0 { ui.painter().rect_filled(Rect::from_min_size(pos2(track.left(), y), vec2(BAR, h)), 0.0, rc_ui::alpha(t.ink, a * if hot { 0.32 } else { 0.2 })); }
    }
    /// Rows as they are drawn (tests).
    pub fn lines(&self) -> Vec<String> { self.rows.iter().map(|r| r.src.cells.iter().map(|c| c.c).collect::<String>().trim_end().to_string()).collect() }
}

/// Text runs, backgrounds and lines of one row.
fn build(ctx: &Context, row: &mut Row, src: RowCells, cw: f32, fits: &mut HashMap<char, bool>) {
    let c = &src.cells; let n = c.len(); let (mut runs, mut bgs, mut lines, mut boxes) = (vec![], vec![], vec![], vec![]);
    let groups = |same: &dyn Fn(usize, usize) -> bool, f: &mut dyn FnMut(usize, usize)| { let mut a = 0; while a < n { let mut b = a + 1; while b < n && same(a, b) { b += 1; } f(a, b); a = b; } };
    groups(&|a, b| c[a].bg == c[b].bg, &mut |a, b| if c[a].bg != Color32::TRANSPARENT { bgs.push((a, b, c[a].bg)); });
    let lk = UNDER | DOUBLE | STRIKE; groups(&|a, b| c[a].fl & lk == c[b].fl & lk && c[a].fg == c[b].fg, &mut |a, b| { let k = c[a].fl; if k & STRIKE > 0 { lines.push((a, b, c[a].fg, STRIKE)); } if k & (UNDER | DOUBLE) > 0 { lines.push((a, b, c[a].fg, if k & DOUBLE > 0 { DOUBLE } else { UNDER })); } });
    let fmt = |k: &Cell| TextFormat { font_id: code_w(SIZE, if k.fl & BOLD > 0 { 700 } else { 400 }), color: k.fg, italics: k.fl & ITALIC > 0, ..Default::default() };
    // characters as wide as a cell share one layout; all others are placed alone, so nothing shifts the columns
    let mut job = LayoutJob::default(); job.wrap.max_width = f32::INFINITY; let (mut start, mut gap) = (0usize, 0usize);
    let push = |job: &mut LayoutJob, start: usize, runs: &mut Vec<(f32, Arc<LayoutJob>, f32)>| if !job.is_empty() { let j = std::mem::take(job); job.wrap.max_width = f32::INFINITY; runs.push((start as f32 * cw, Arc::new(j), 0.0)); };
    for (i, k) in c.iter().enumerate() {
        if k.c == ' ' && k.mark == 0 { gap += 1; continue; }
        if boxed(k.c) { push(&mut job, start, &mut runs); gap = 0; boxes.push((i, k.c, k.fg)); continue; }
        let fits = k.mark == 0 && k.fl & WIDE == 0 && (k.c.is_ascii() || *fits.entry(k.c).or_insert_with(|| ctx.fonts_mut(|f| (f.glyph_width(&code_w(SIZE, 400), k.c) - cw).abs() < 0.05)));
        if !fits {
            push(&mut job, start, &mut runs); gap = 0; let mut s = k.c.to_string(); if k.mark > 0 { s += &src.marks[k.mark as usize - 1]; }
            let mut f = fmt(k); let room = cw * if k.fl & WIDE > 0 { 2.0 } else { 1.0 }; let w = ctx.fonts_mut(|x| x.glyph_width(&f.font_id, k.c)); if w > room * 1.05 { f.font_id.size *= room / w; f.valign = Align::Center; }
            let w = w.min(room); let mut j = LayoutJob::single_section(s, f); j.wrap.max_width = f32::INFINITY; runs.push((i as f32 * cw + ((room - w) / 2.0).max(0.0), Arc::new(j), 0.0)); continue;
        }
        if job.is_empty() { start = i; } else if gap > 0 { let a = job.text.len(); job.text.extend(std::iter::repeat_n(' ', gap)); let end = job.text.len(); if let Some(s) = job.sections.last_mut() { debug_assert_eq!(s.byte_range.end, a.into()); s.byte_range.end = end.into(); } }
        gap = 0; let a = job.text.len(); job.text.push(k.c); let end = job.text.len(); let f = fmt(k);
        match job.sections.last_mut() { Some(s) if s.format == f => s.byte_range.end = end.into(), _ => job.sections.push(LayoutSection { leading_space: 0.0, wrap_indent: 0.0, byte_range: (a.into())..(end.into()), format: f }) }
    }
    push(&mut job, start, &mut runs); *row = Row { src, runs, bgs, lines, boxes };
}
/// Lines and blocks we draw ourselves: the glyphs of the font leave gaps between rows.
fn boxed(c: char) -> bool { matches!(c, '\u{2580}'..='\u{259f}') || arms(c).is_some() }
/// left, right, up, down: 0 none, 1 light, 2 heavy, 3 double.
fn arms(c: char) -> Option<[u8; 4]> {
    Some(match c { '─' => [1, 1, 0, 0], '━' => [2, 2, 0, 0], '│' => [0, 0, 1, 1], '┃' => [0, 0, 2, 2], '┌' | '╭' => [0, 1, 0, 1], '┏' => [0, 2, 0, 2], '┐' | '╮' => [1, 0, 0, 1], '┓' => [2, 0, 0, 2], '└' | '╰' => [0, 1, 1, 0], '┗' => [0, 2, 2, 0], '┘' | '╯' => [1, 0, 1, 0], '┛' => [2, 0, 2, 0],
        '├' => [0, 1, 1, 1], '┣' => [0, 2, 2, 2], '┤' => [1, 0, 1, 1], '┫' => [2, 0, 2, 2], '┬' => [1, 1, 0, 1], '┳' => [2, 2, 0, 2], '┴' => [1, 1, 1, 0], '┻' => [2, 2, 2, 0], '┼' => [1; 4], '╋' => [2; 4], '╴' => [1, 0, 0, 0], '╵' => [0, 0, 1, 0], '╶' => [0, 1, 0, 0], '╷' => [0, 0, 0, 1],
        '═' => [3, 3, 0, 0], '║' => [0, 0, 3, 3], '╔' => [0, 3, 0, 3], '╗' => [3, 0, 0, 3], '╚' => [0, 3, 3, 0], '╝' => [3, 0, 3, 0], '╠' => [0, 3, 3, 3], '╣' => [3, 0, 3, 3], '╦' => [3, 3, 0, 3], '╩' => [3, 3, 3, 0], '╬' => [3; 4], _ => return None })
}
fn draw_box(p: &Painter, r: Rect, c: char, col: Color32, ppp: f32) {
    let px = |v: f32| (v * ppp).round() / ppp; let u = c as u32; let fill = |x0: f32, y0: f32, x1: f32, y1: f32| { p.rect_filled(Rect::from_min_max(pos2(px(r.left() + r.width() * x0), px(r.top() + r.height() * y0)), pos2(px(r.left() + r.width() * x1), px(r.top() + r.height() * y1))), 0.0, col); };
    match u {
        0x2580 => return fill(0.0, 0.0, 1.0, 0.5), 0x2581..=0x2588 => return fill(0.0, 1.0 - (u - 0x2580) as f32 / 8.0, 1.0, 1.0), 0x2589..=0x258f => return fill(0.0, 0.0, (0x2590 - u) as f32 / 8.0, 1.0), 0x2590 => return fill(0.5, 0.0, 1.0, 1.0),
        0x2591..=0x2593 => { p.rect_filled(r, 0.0, col.gamma_multiply((u - 0x2590) as f32 * 0.25)); return; } 0x2594 => return fill(0.0, 0.0, 1.0, 0.125), 0x2595 => return fill(0.875, 0.0, 1.0, 1.0),
        0x2596..=0x259f => { let q = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14][(u - 0x2596) as usize]; for (i, (x, y)) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)].iter().enumerate() { if q >> i & 1 == 1 { fill(*x, *y, x + 0.5, y + 0.5); } } return; }
        _ => {}
    }
    let Some(a) = arms(c) else { return }; let w1 = (ppp.round().max(1.0)) / ppp; let m = pos2(px(r.center().x - w1 / 2.0) + w1 / 2.0, px(r.center().y - w1 / 2.0) + w1 / 2.0);
    if matches!(c, '╭' | '╮' | '╯' | '╰') {
        let (h, v) = (if a[0] > 0 { r.left() } else { r.right() }, if a[2] > 0 { r.top() } else { r.bottom() }); let k = r.width() / 2.0; let corner = pos2(m.x, m.y + k * (v - m.y).signum()); let s = Stroke::new(w1, col);
        p.line_segment([pos2(m.x, v), corner], s); p.add(epaint::QuadraticBezierShape::from_points_stroke([corner, m, pos2(h, m.y)], false, Color32::TRANSPARENT, s)); return;
    }
    for (i, k) in a.iter().enumerate().filter(|x| *x.1 > 0) {
        let w = if *k == 2 { 2.0 * w1 } else { w1 }; let gap = 1.5 * w1; let offs: &[f32] = if *k == 3 { &[-1.0, 1.0] } else { &[0.0] };
        for o in offs { let o = o * gap; let e = w / 2.0 + if *k == 3 { gap } else { 0.0 };
            // double lines of a corner or crossing meet at the arm on their own side
            let q = match i { 0 => Rect::from_min_max(pos2(r.left(), m.y + o - w / 2.0), pos2(m.x + e, m.y + o + w / 2.0)), 1 => Rect::from_min_max(pos2(m.x - e, m.y + o - w / 2.0), pos2(r.right(), m.y + o + w / 2.0)), 2 => Rect::from_min_max(pos2(m.x + o - w / 2.0, r.top()), pos2(m.x + o + w / 2.0, m.y + e)), _ => Rect::from_min_max(pos2(m.x + o - w / 2.0, m.y - e), pos2(m.x + o + w / 2.0, r.bottom())) };
            p.rect_filled(q, 0.0, col); }
    }
}
