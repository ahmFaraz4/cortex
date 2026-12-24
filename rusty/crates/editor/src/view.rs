//! The view: geometry, keys, scrolling and painting of the text pane.
use crate::{cards::Tex, draw, edit, hover::Hover, model::Model, mouse::Drag, popup::Ac, wrap::Metrics, Cmd, EditorAction, EditorCx, Hint, MenuInfo, ReviewKind, ReviewMark};
use rc_lang::{grammar, WordHint};
use egui::*;
use rc_text::{js_space, Buffer, Pos, Sel};
use rc_ui::{alpha, code_w, rgb, rgba, th, Theme};
use std::{ops::Range, sync::Arc};

pub(crate) const TOP: f32 = 12.0;
pub(crate) const LEFT: f32 = 60.0;
const RIGHT: f32 = 20.0;
pub(crate) const BAR: f32 = 11.0;
const BLINK: f64 = 0.53;

/// Place and sizes of the text on screen, valid after the first frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geo { pub area: Rect, /// row height
    pub lh: f32, pub cw: f32, pub size: f32, pub ppp: f32, /// a scroll bar is shown
    pub bar: bool }

pub struct EditorView {
    pub(crate) id: Id, pub(crate) m: Model, pub(crate) g: Geo,
    pub(crate) scroll: f64, /// x that ↑ ↓ keep
    pub(crate) goal: Option<f32>, pub(crate) drag: Option<Drag>, /// bring the caret into view
    pub(crate) reveal: bool, pub(crate) repaint: bool, pub(crate) want_focus: bool,
    /// put the caret's line one third below the top
    center: bool, moved_at: f64, last_sel: Sel, clicks: (u32, f64, Pos2), font_mark: usize, theme: usize, preedit: String, bar_grab: Option<f32>, pan: Option<Pos2>,
    /// typed word that autocorrect just changed: (start, end, original); Backspace brings it back
    undo_ac: Option<(Pos, Pos, String)>,
    /// text was edited in this frame in a way that opens suggestions
    pub(crate) ac_pend: bool, pub(crate) ac_force: bool, pub(crate) had_focus: bool, pub(crate) max_scroll: f64,
    /// this edit must not open suggestions
    pub(crate) quiet: bool, pub(crate) ac: Option<Ac>, pub(crate) acprev: Option<Rect>, pub(crate) tex: Tex, pub(crate) hov: Hover, gr_rev: u64, ghosts: Vec<(String, Rect)>, info_until: Option<f64>,
}
impl Default for EditorView { fn default() -> Self { Self::new() } }

/// One visible line while painting.
pub(crate) struct Vis { pub line: usize, /// visible row number of its first row
    pub top: usize, rows: Range<usize> }

impl EditorView {
    pub fn new() -> Self {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = Id::unique(("rc-editor", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        EditorView { id, m: Model::default(), g: Geo { area: Rect::NOTHING, lh: 21.6, cw: 8.1, size: 13.5, ppp: 1.0, bar: false }, scroll: 0.0, goal: None, drag: None, reveal: false, repaint: false, want_focus: false, center: false, moved_at: 0.0, last_sel: Sel::default(),
            clicks: (0, -9.0, Pos2::ZERO), font_mark: 0, theme: 0, preedit: String::new(), bar_grab: None, pan: None, undo_ac: None, ac_pend: false, ac_force: false, had_focus: false, max_scroll: 0.0, quiet: false, ac: None, acprev: None, tex: Tex::default(), hov: Hover::default(), gr_rev: 0, ghosts: vec![], info_until: None }
    }
    /// Id of the text area for `memory().has_focus(id)`.
    pub fn id(&self) -> Id { self.id }
    pub fn geo(&self) -> Geo { self.g }
    /// The text had the keyboard in the last frame.
    pub fn had_keys(&self) -> bool { self.had_focus }
    /// Text position under a point of the screen (dropped files), `None` outside the text area.
    pub fn hit(&mut self, ctx: &Context, buf: &Buffer, p: Pos2) -> Option<Pos> { if !self.g.area.contains(p) || self.m.ln.len() != buf.line_count() { return None; } let f = code_w(self.g.size, 400); Some(self.pos_at(buf, p, &|c| ctx.fonts_mut(|x| x.glyph_width(&f, c)))) }
    /// Screen point (top left of the character) of a place that was drawn in the last frame.
    pub fn point(&self, buf: &Buffer, p: Pos) -> Option<Pos2> { let l = self.m.ln.get(p.line)?.lay.as_ref()?; let p = buf.clamp(p); let r = l.row_of(p.col); let t = self.m.top_known(p.line)?; Some(pos2(self.g.area.left() + LEFT + l.x(r, p.col), self.row_y(t + r))) }
    /// Takes the keyboard in the next frame.
    pub fn focus(&mut self) { self.want_focus = true; }
    /// Puts the caret on a place (0-based) and shows it one third below the top; takes the keyboard.
    pub fn goto(&mut self, buf: &mut Buffer, line: usize, col: usize) { let line = line.min(buf.line_count() - 1); let p = buf.clamp(Pos::new(line, col)); self.select(buf, p, p); }
    /// Selects a range and shows it one third below the top; takes the keyboard.
    pub fn select(&mut self, buf: &mut Buffer, a: Pos, b: Pos) { self.show(buf, a, b); self.want_focus = true; }
    /// The same without taking the keyboard.
    pub(crate) fn show(&mut self, buf: &mut Buffer, a: Pos, b: Pos) { buf.sel = Sel { anchor: buf.clamp(a), head: buf.clamp(b) }; buf.break_undo(); self.center = true; self.goal = None; }
    /// "Ln x, Col y" of the footer: 1-based, start of the selection, columns in UTF-16 units.
    pub fn status(&self, buf: &Buffer) -> (usize, usize) { let p = buf.sel.range().0; (p.line + 1, buf.line(p.line)[..p.col].encode_utf16().count() + 1) }
    pub fn scroll_top(&self) -> f64 { self.scroll }
    pub fn set_scroll_top(&mut self, y: f64) { self.scroll = y; }
    /// First lines of closed folds.
    pub fn folds(&self) -> Vec<usize> { self.m.folded.iter().copied().collect() }
    /// (something can be folded, something is folded) for the editor menu.
    pub fn fold_state(&mut self, buf: &Buffer) -> (bool, bool) { (self.m.foldable(buf), !self.m.folded.is_empty()) }

    /// Runs a command of a menu or button on the text; `true` if the text changed. Copy and cut need the context.
    pub fn run(&mut self, ctx: &Context, buf: &mut Buffer, tab: usize, cmd: Cmd) -> bool {
        let r = buf.rev(); self.reveal = true; self.goal = None; self.want_focus = true; buf.break_undo();
        match cmd {
            Cmd::Undo => { buf.undo(); } Cmd::Redo => { buf.redo(); }
            Cmd::Copy | Cmd::Cut => if !buf.sel.is_empty() { ctx.copy_text(buf.selected()); if cmd == Cmd::Cut { buf.insert(""); } }
            Cmd::Paste(t) => if !t.is_empty() { buf.insert(&rc_text::normalize(&t).0); }
            Cmd::SelectAll => { let l = buf.line_count() - 1; buf.sel = Sel { anchor: Pos::default(), head: Pos::new(l, buf.line(l).len()) }; self.reveal = false; }
            Cmd::Wrap(a, b) => edit::wrap_sel(buf, &a, &b), Cmd::InsertEnv(n) => edit::insert_env(buf, &n, tab),
            Cmd::Insert(t, more) => { edit::insert_snippet(buf, &t); self.ac_pend = more; }
            Cmd::ToggleComment => edit::toggle_comment(buf),
            Cmd::FoldAll => self.m.fold_all(buf), Cmd::UnfoldAll => self.m.unfold_all(buf),
            Cmd::ReplaceWord(w, t) => { let l = buf.sel.range().0.line; edit::replace(buf, Pos::new(l, w.start), Pos::new(l, w.end), &t, None); self.quiet = true; }
        }
        buf.break_undo(); buf.rev() != r
    }

    /// The entries of the editor menu that depend on the caret.
    pub fn menu(&mut self, buf: &mut Buffer, cx: &EditorCx) -> MenuInfo {
        let p = buf.sel.range().0; let sel = !buf.sel.is_empty(); let mut m = MenuInfo { selection: sel, foldable: self.m.foldable(buf), folded: !self.m.folded.is_empty(), ..Default::default() }; if sel { return m; }
        if let Some(g) = cx.grammar.as_deref() && let Some(i) = grammar::at(g, buf.offset(p)) { let (a, b) = g[i].menu(); m.grammar = Some((i, a, b)); }
        if let Some(l) = cx.lang { match l.word_hint(buf.line(p.line), p.col) { Some(WordHint::Case { word, range, fix }) => m.case = Some((range, word, fix)), Some(WordHint::Unknown { word, range }) => { let s = l.suggestions(&word); m.unknown = Some((range, word, s)); } None => {} } }
        m
    }
    /// Text of the footer's hint while the caret is in an unknown word or a grammar suggestion.
    pub fn hint(&self, buf: &mut Buffer, cx: &EditorCx) -> Option<(String, Hint)> {
        if !self.had_focus { return None; } let p = buf.sel.range().0;
        if let Some(g) = cx.grammar.as_deref() && !g.is_empty() && let Some(i) = grammar::at(g, buf.offset(p)) { return Some((g[i].footer(), Hint::Grammar(i))); }
        let h = cx.lang?.footer_hint(buf.line(p.line), p.col)?; let t = h.footer(); Some((t, match h { WordHint::Case { range, fix, .. } => Hint::Case(range, fix), WordHint::Unknown { word, .. } => Hint::Unknown(word) }))
    }
    /// Does what the hint says; handle the actions like those of `ui`.
    pub fn apply_hint(&mut self, ctx: &Context, buf: &mut Buffer, cx: &mut EditorCx, h: Hint) -> Vec<EditorAction> {
        match h { Hint::Grammar(i) => self.apply_grammar(buf, cx, i), Hint::Case(r, t) => { self.run(ctx, buf, 4, Cmd::ReplaceWord(r, t)); vec![EditorAction::Changed] } Hint::Unknown(w) => { self.want_focus = true; vec![EditorAction::Toast(format!("“{w}” added to your dictionary")), EditorAction::AddWord(w)] } }
    }
    /// Replaces the text of grammar suggestion `i` as one edit and removes the suggestion.
    pub fn apply_grammar(&mut self, buf: &mut Buffer, cx: &mut EditorCx, i: usize) -> Vec<EditorAction> {
        let Some(g) = cx.grammar.as_deref_mut().filter(|g| i < g.len()) else { return vec![] }; let t = buf.text(); grammar::validate(g, &t); if i >= g.len() { return vec![]; } let it = g[i].clone();
        if t.get(it.a..it.end()) != Some(&*it.find) { return vec![]; } g.remove(i); let (a, b) = (buf.pos(it.a), buf.pos(it.end())); buf.break_undo(); edit::replace(buf, a, b, &it.replace, None); buf.break_undo(); self.quiet = true; self.reveal = true; self.want_focus = true; vec![EditorAction::Changed]
    }

    // ---- geometry
    fn metrics(&self, tab: usize) -> Metrics { Metrics { w: (self.g.area.width() - LEFT - RIGHT).max(self.g.cw * 4.0), cw: self.g.cw, tab } }
    fn height(&mut self, win: f32) -> f64 { TOP as f64 + self.m.rows() as f64 * self.g.lh as f64 + 0.4 * win as f64 }
    pub(crate) fn clamp_scroll(&mut self) { self.scroll = self.scroll.clamp(0.0, self.max_scroll); }
    pub(crate) fn snap(&self, y: f32) -> f32 { (y * self.g.ppp).round() / self.g.ppp }
    /// Top of a visible row on screen.
    pub(crate) fn row_y(&self, r: usize) -> f32 { let s = (self.scroll * self.g.ppp as f64).round() / self.g.ppp as f64; self.snap((self.g.area.top() as f64 + TOP as f64 + r as f64 * self.g.lh as f64 - s) as f32) }
    /// Text position under a point of the screen.
    pub(crate) fn pos_at(&mut self, buf: &Buffer, p: Pos2, adv: &dyn Fn(char) -> f32) -> Pos {
        let y = (p.y - self.g.area.top()) as f64 + self.scroll - TOP as f64; if y < 0.0 { return Pos::default(); }
        let n = self.m.rows(); let r = (y / self.g.lh as f64) as usize; let (i, row) = self.m.at_row(r);
        if r >= n { return Pos::new(i, buf.line(i).len()); }
        self.pos_in(buf, i, row, p.x - self.g.area.left() - LEFT, adv)
    }
    fn pos_in(&mut self, buf: &Buffer, i: usize, row: usize, x: f32, adv: &dyn Fn(char) -> f32) -> Pos {
        let u = self.m.m.tab; let l = buf.line(i); let mut c = self.m.lay(buf, i, adv).col_at(l, row, x);
        // leading spaces are made of whole levels
        let lead = l.bytes().take_while(|c| *c == b' ').count(); if c < lead { c = lead.min((c + u / 2) / u * u); }
        Pos::new(i, c)
    }
    /// Visible row number and x (from the text edge) of a position.
    pub(crate) fn place(&mut self, buf: &Buffer, p: Pos, adv: &dyn Fn(char) -> f32) -> (usize, f32) { let t = self.m.top(p.line); let l = self.m.lay(buf, p.line, adv); let r = l.row_of(p.col); (t + r, l.x(r, p.col)) }
    pub(crate) fn caret_rect(&mut self, buf: &Buffer, p: Pos, adv: &dyn Fn(char) -> f32) -> Rect {
        let (r, x) = self.place(buf, p, adv); let (y, h) = (self.row_y(r), 1.32 * self.g.size); Rect::from_min_size(pos2(self.g.area.left() + LEFT + x, self.snap(y + (self.g.lh - h) / 2.0)), vec2(0.0, h))
    }
    /// Is the point on the "⋯" behind a folded line?
    pub(crate) fn on_chip(&mut self, buf: &Buffer, p: Pos2, adv: &dyn Fn(char) -> f32) -> Option<usize> {
        if self.m.folded.is_empty() { return None; } let y = (p.y - self.g.area.top()) as f64 + self.scroll - TOP as f64; if y < 0.0 { return None; }
        let r = (y / self.g.lh as f64) as usize; if r >= self.m.rows() { return None; } let (i, row) = self.m.at_row(r); if !self.m.is_folded(i) { return None; }
        let end = buf.line(i).len(); let l = self.m.lay(buf, i, adv); if row + 1 != l.rows.len() { return None; } let x = l.x(row, end) + self.g.area.left() + LEFT;
        (p.x > x + 2.0 && p.x < x + 2.6 * self.g.cw + 2.0).then_some(i)
    }

    // ---- keys
    fn vertical(&mut self, buf: &mut Buffer, dir: i32, shift: bool, page: bool, adv: &dyn Fn(char) -> f32) {
        let f = buf.sel.head; let (r, x) = self.place(buf, f, adv); let goal = *self.goal.get_or_insert(x); let n = self.m.rows();
        let step = if page { let h = (self.g.area.height() - self.g.lh * 2.0).max(self.g.lh); self.scroll += (dir as f32 * h) as f64; self.clamp_scroll(); (h / self.g.lh).round().max(1.0) as i64 } else { 1 };
        let t = r as i64 + dir as i64 * step;
        let mut p = if t < 0 { Pos::default() } else if t >= n as i64 { let l = buf.line_count() - 1; Pos::new(l, buf.line(l).len()) } else { let (i, row) = self.m.at_row(t as usize); self.pos_in(buf, i, row, goal, adv) };
        if p == f { p = if dir < 0 { Pos::default() } else { let l = buf.line_count() - 1; Pos::new(l, buf.line(l).len()) }; }
        edit::set_head(buf, p, shift);
    }
    fn row_edge(&mut self, buf: &mut Buffer, end: bool, shift: bool, adv: &dyn Fn(char) -> f32) {
        let f = buf.sel.head; let l = buf.line(f.line); let lay = self.m.lay(buf, f.line, adv); let row = lay.row_of(f.col); let r = &lay.rows[row];
        let c = if end { let e = if row + 1 < lay.rows.len() { lay.col_at(l, row, 1e6) } else { l.len() }; if e == f.col { l.len() } else { e } }
            else { let first = l.len() - l.trim_start_matches([' ', '\t']).len(); if r.a <= first { if f.col == first { 0 } else { first } } else { r.a } };
        edit::set_head(buf, Pos::new(f.line, c), shift);
    }
    /// Ctrl+↑ / Ctrl+↓: line by line of the file, keeping x.
    fn paragraph(&mut self, buf: &mut Buffer, dir: i32, shift: bool, adv: &dyn Fn(char) -> f32) {
        let f = buf.sel.head; let (_, x) = self.place(buf, f, adv); let goal = *self.goal.get_or_insert(x); let n = buf.line_count();
        let mut i = f.line as i64 + dir as i64; while i >= 0 && (i as usize) < n && self.m.ln[i as usize].hid { i += dir as i64; }
        let p = if i < 0 { Pos::default() } else if i as usize >= n { Pos::new(n - 1, buf.line(n - 1).len()) } else { self.pos_in(buf, i as usize, 0, goal, adv) };
        edit::set_head(buf, p, shift);
    }
    /// Autocorrect of the word before the caret, just before a separator is typed.
    fn autocorrect(&mut self, buf: &mut Buffer, cx: &EditorCx, acts: &mut Vec<EditorAction>) {
        let Some(lang) = cx.lang.filter(|_| buf.sel.is_empty()) else { return }; let p = buf.sel.head;
        let Some(c) = lang.autocorrect(buf.line(p.line), p.col) else { return };
        let (a, e) = (Pos::new(p.line, c.range.start), Pos::new(p.line, c.range.end)); let z = Pos::new(p.line, a.col + c.to.len()); let head = Pos::new(p.line, p.col - (e.col - a.col) + c.to.len());
        edit::replace(buf, a, e, &c.to, Some(Sel::caret(head))); buf.break_undo();
        self.undo_ac = Some((a, z, c.from.clone())); acts.push(EditorAction::AutoInfo(c.info())); self.info_until = Some(f64::MAX);
    }
    fn typed(&mut self, buf: &mut Buffer, t: &str, cx: &EditorCx, acts: &mut Vec<EditorAction>) {
        let mut it = t.chars(); let (Some(c), None) = (it.next(), it.next()) else { if !t.is_empty() { buf.insert(t); } return };
        if c.is_control() { return; }
        self.undo_ac = None; if " .,;:!?)".contains(c) { self.autocorrect(buf, cx, acts); }
        edit::type_char(buf, c);
    }
    /// One event for the text; `false`: not for the editor.
    fn event(&mut self, ui: &Ui, e: &Event, buf: &mut Buffer, cx: &EditorCx, adv: &dyn Fn(char) -> f32, acts: &mut Vec<EditorAction>) -> bool {
        let ro = cx.read_only; let u = self.m.m.tab;
        match e {
            Event::Text(t) => { if !ro { self.typed(buf, t, cx, acts); self.goal = None; self.ac_pend = true; } true }
            Event::Ime(ImeEvent::Preedit { text, .. }) => { self.preedit = if ro { String::new() } else { text.clone() }; true }
            Event::Ime(ImeEvent::Commit(t)) => { self.preedit.clear(); if !ro { self.typed(buf, t, cx, acts); self.goal = None; self.ac_pend = true; } true }
            Event::Copy => { if !buf.sel.is_empty() { ui.ctx().copy_text(buf.selected()); } true }
            Event::Cut => { if !buf.sel.is_empty() { ui.ctx().copy_text(buf.selected()); if !ro { buf.insert(""); buf.break_undo(); self.ac_pend = true; } } true }
            Event::Paste(t) => { if !ro && !t.is_empty() { buf.break_undo(); buf.insert(&rc_text::normalize(t).0); buf.break_undo(); self.goal = None; self.ac_pend = true; } true }
            Event::Key { key, pressed: true, modifiers: m, .. } => {
                let (c, s) = (m.command, m.shift); if m.alt && !(*key == Key::Enter && !c) { return false; }
                let vert = matches!(key, Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown); if !vert { self.goal = None; }
                if *key == Key::Tab && !s && !c && !ro && edit::ii(buf) { self.ac = None; return true; }
                if self.ac_key(*key, *m, buf, u) { return true; }
                let undo_ac = self.undo_ac.take(); let win = true;
                match key {
                    Key::Tab if c => return false,
                    Key::Tab => if !ro { edit::tab(buf, s, u); self.ac_pend = true; },
                    Key::ArrowUp | Key::ArrowDown if c => self.paragraph(buf, if *key == Key::ArrowUp { -1 } else { 1 }, s, adv),
                    Key::ArrowUp | Key::ArrowDown => self.vertical(buf, if *key == Key::ArrowUp { -1 } else { 1 }, s, false, adv),
                    Key::PageUp | Key::PageDown if !c => self.vertical(buf, if *key == Key::PageUp { -1 } else { 1 }, s, true, adv),
                    Key::Home if c => edit::set_head(buf, Pos::default(), s),
                    Key::End if c => { let l = buf.line_count() - 1; edit::set_head(buf, Pos::new(l, buf.line(l).len()), s) }
                    Key::Home | Key::End => self.row_edge(buf, *key == Key::End, s, adv),
                    Key::ArrowLeft if c => { let p = edit::word_left(buf, buf.sel.head); edit::set_head(buf, p, s) }
                    Key::ArrowRight if c => { let p = edit::word_right(buf, buf.sel.head, win); edit::set_head(buf, p, s) }
                    Key::ArrowLeft => edit::arrow(buf, -1, s, u), Key::ArrowRight => edit::arrow(buf, 1, s, u),
                    Key::Backspace if !ro => {
                        if let Some((a, z, orig)) = undo_ac && !c && buf.sel.is_empty() && buf.sel.head == Pos::new(z.line, z.col + 1) {
                            edit::replace(buf, a, z, &orig, Some(Sel::caret(Pos::new(a.line, a.col + orig.len() + 1)))); buf.break_undo();
                            acts.extend([EditorAction::AddWord(orig.clone()), EditorAction::Toast(format!("“{orig}” restored and added to your dictionary")), EditorAction::AutoInfo(String::new())]); self.info_until = None; self.quiet = true;
                        } else {
                            if c && buf.sel.is_empty() { let p = buf.sel.head; let a = edit::word_left(buf, p); if a != p { edit::replace(buf, a, p, "", None); buf.break_undo(); } } else { edit::backspace(buf, u); }
                            self.ac_pend = true;
                        }
                    }
                    Key::Delete if !ro => { if c && buf.sel.is_empty() { let p = buf.sel.head; let z = edit::word_right(buf, p, win); if z != p { edit::replace(buf, p, z, "", None); buf.break_undo(); } } else { edit::delete(buf, u); } self.ac_pend = true; }
                    Key::Enter if !ro && !c => { if s || m.alt { buf.insert("\n"); } else { self.autocorrect(buf, cx, acts); edit::enter(buf, u); } self.ac_pend = true; }
                    Key::Backspace | Key::Delete | Key::Enter => return !c,
                    Key::A if c && !s => { self.run(ui.ctx(), buf, u, Cmd::SelectAll); }
                    Key::Z if c => { if !ro { buf.break_undo(); if s { buf.redo(); } else { buf.undo(); } } }
                    Key::Y if c && !s => { if !ro { buf.redo(); } }
                    Key::B if c && s => { if !ro { edit::wrap_sel(buf, "\\textbf{", "}"); } }
                    Key::I if c && !s => { if !ro { edit::wrap_sel(buf, "\\textit{", "}"); } }
                    Key::T if c && !s => { if !ro { edit::wrap_sel(buf, "\\text{", "}"); } }
                    Key::Slash if c => { if !ro { edit::toggle_comment(buf); } }
                    Key::Escape => return false,
                    Key::Space if c => { self.ac_pend = true; self.ac_force = true; }
                    _ => { self.undo_ac = undo_ac; return false; }
                }
                true
            }
            _ => false,
        }
    }

    // ---- frame
    /// Draws the pane in the rest of `ui` and handles its input. Handled key events are taken out of egui's input, so the
    /// app can look at the remaining ones for its own shortcuts afterwards.
    pub fn ui(&mut self, ui: &mut Ui, buf: &mut Buffer, cx: &mut EditorCx) -> Vec<EditorAction> {
        let ctx = ui.ctx().clone(); let t = th(&ctx); let mut acts = vec![];
        if let Some(f) = cx.find.as_deref_mut().filter(|f| f.is_open()) {
            ui.spacing_mut().item_spacing.y = 0.0; let r = buf.rev(); let (go, close, toast) = f.ui(ui, buf, cx.read_only);
            if let Some((a, b)) = go { self.show(buf, a, b); } if close { self.want_focus = true; } acts.extend(toast.map(EditorAction::Toast)); if buf.rev() != r { acts.push(EditorAction::Changed); }
        }
        let area = ui.available_rect_before_wrap(); ui.advance_cursor_after_rect(area); let resp = ui.interact(area, self.id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::Text);
        // ---- sizes, caches
        let size = cx.settings.ed_font; let tab = (cx.settings.tab_size as usize).clamp(1, 8); let f = code_w(size, 400);
        let adv = |c: char| ctx.fonts_mut(|x| x.glyph_width(&f, c)); let cw = adv('0'); let ppp = ctx.pixels_per_point();
        // egui forgets its laid out texts when the font atlas is rebuilt; ours are invalid then, too
        let mark = Arc::as_ptr(&ctx.fonts_mut(|x| x.layout_no_wrap("rc-editor".into(), f.clone(), Color32::PLACEHOLDER))) as usize; let theme = Arc::as_ptr(&t) as usize;
        if mark != self.font_mark || theme != self.theme || ppp != self.g.ppp { self.m.drop_galleys(); self.font_mark = mark; self.theme = theme; }
        let win = ctx.content_rect().height(); let bar = self.g.bar;
        let geo = |bar: bool| Geo { area: Rect::from_min_max(area.min, pos2(area.right() - if bar { BAR } else { 0.0 }, area.bottom())), lh: size * 1.6, cw, size, ppp, bar };
        self.g = geo(bar); let brackets = cx.settings.brackets.unwrap_or(true);
        let m = self.metrics(tab); self.m.sync(buf, &m, size, brackets, &adv);
        if (self.height(win) > area.height() as f64) != bar { self.g = geo(!bar); let m = self.metrics(tab); self.m.sync(buf, &m, size, brackets, &adv); }
        self.max_scroll = (self.height(win) - area.height() as f64).max(0.0); self.clamp_scroll();
        let now = ui.input(|i| i.time); let rev0 = buf.rev(); let sel0 = buf.sel; self.repaint = false; let scroll0 = self.scroll;

        // ---- mouse
        if self.want_focus { self.want_focus = false; resp.request_focus(); }
        let (ptr, press, right, middle, dt, shift) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.button_pressed(PointerButton::Primary), i.pointer.button_pressed(PointerButton::Secondary), i.pointer.button_pressed(PointerButton::Middle), i.stable_dt, i.modifiers.shift));
        let over = resp.contains_pointer(); let on_bar = self.g.bar && ptr.is_some_and(|p| p.x >= self.g.area.right());
        let track = Rect::from_min_max(pos2(self.g.area.right(), area.top()), area.max);
        if let Some(p) = ptr {
            if press && over && !on_bar {
                resp.request_focus(); self.pan = None;
                self.clicks = if now - self.clicks.1 < 0.5 && self.clicks.2.distance(p) < 5.0 { (self.clicks.0 + 1, now, p) } else { (1, now, p) };
                self.ac = None; self.press(buf, p, self.clicks.0, shift, &adv); self.moved_at = now; self.undo_ac = None;
                if let Some(e) = cx.ext.as_deref_mut() { e.click(buf, buf.sel.head.line); }
            } else if self.drag.is_some() { if ui.input(|i| i.pointer.primary_down()) { self.drag_to(buf, p, dt, &adv); } else { self.drag = None; } }
            if right && over && !on_bar { self.ac = None; resp.request_focus(); self.goal = None; let q = self.pos_at(buf, p, &adv); let (a, b) = buf.sel.range(); if q < a || q > b || a == b { buf.sel = Sel::caret(q); buf.break_undo(); } }
            // middle button: scroll with the distance from where it was pressed
            if middle && over { self.pan = if self.pan.is_some() { None } else { Some(p) }; }
            if let Some(o) = self.pan { let d = p.y - o.y; if d.abs() > 12.0 { self.scroll += (d * dt.min(0.05) * 6.0) as f64; self.clamp_scroll(); } self.repaint = true; ctx.set_cursor_icon(CursorIcon::AllScroll); }
        }
        if resp.secondary_clicked() && let Some(p) = resp.interact_pointer_pos().or(ptr) && !on_bar { acts.push(EditorAction::ContextMenu(p)); }
        if over { let d = ui.input(|i| i.smooth_scroll_delta().y); if d != 0.0 { self.scroll -= d as f64; self.clamp_scroll(); self.pan = None; } }

        // ---- keyboard
        let focus = resp.has_focus(); 
        let mut keyed = false;
        if focus {
            ui.memory_mut(|m| m.set_focus_lock_filter(self.id, EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
            let mut evs = ui.input_mut(|i| std::mem::take(&mut i.events)); let mut rest = vec![];
            for e in evs.drain(..) {
                keyed |= matches!(e, Event::Key { pressed: true, .. } | Event::Text(_));
                if self.event(ui, &e, buf, cx, &adv, &mut acts) { let m = self.metrics(tab); self.m.sync(buf, &m, size, brackets, &adv); self.m.reveal(buf, [buf.sel.anchor.line, buf.sel.head.line]); if !matches!(e, Event::Copy) { self.moved_at = now; } } else { rest.push(e); }
            }
            ui.input_mut(|i| { rest.append(&mut i.events); i.events = rest; });
        } else { self.preedit.clear(); }
        self.had_focus = focus;
        // suggestions: only after edits, not after corrections and accepted entries
        if std::mem::take(&mut self.quiet) { self.ac_pend = false; self.ac = None; } else if self.ac_pend || (focus && buf.rev() != rev0) { self.ac_update(buf, cx, now); if self.ac.is_some() { self.want_focus |= !focus; } }
        if self.info_until == Some(f64::MAX) { self.info_until = Some(now + 4.0); } if let Some(u) = self.info_until { if now >= u { self.info_until = None; acts.push(EditorAction::AutoInfo(String::new())); } else { ctx.request_repaint_after_secs((u - now) as f32 + 0.01); } }
        if let Some(g) = cx.grammar.as_deref_mut() && !g.is_empty() && self.gr_rev != buf.rev() { let t = buf.text(); grammar::validate(g, &t); } self.gr_rev = buf.rev();
        if buf.sel != sel0 || buf.rev() != rev0 { self.moved_at = now; self.reveal |= self.drag.is_none() && focus && buf.sel != sel0; }
        if buf.rev() != rev0 { acts.push(EditorAction::Changed); }

        // ---- settle: heights may have changed
        self.m.reveal(buf, [buf.sel.anchor.line, buf.sel.head.line]);
        self.max_scroll = (self.height(win) - area.height() as f64).max(0.0);
        if std::mem::take(&mut self.center) { let r = self.m.top(buf.sel.range().0.line); self.scroll = r as f64 * self.g.lh as f64 + TOP as f64 - self.g.area.height() as f64 / 3.0; self.reveal = false; self.moved_at = now; }
        self.clamp_scroll();
        if std::mem::take(&mut self.reveal) {
            let c = self.caret_rect(buf, buf.sel.head, &adv); let v = self.g.area;
            if c.top() < v.top() + 8.0 { self.scroll -= (v.top() + 8.0 - c.top()) as f64; } else if c.bottom() > v.bottom() - 8.0 { self.scroll += (c.bottom() - v.bottom() + 8.0) as f64; } self.clamp_scroll();
        }
        self.last_sel = buf.sel;

        // ---- paint
        let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect())); p.rect_filled(area, 0.0, t.ed_bg());
        let gutter = over && ptr.is_some_and(|q| q.x < area.left() + LEFT) && !on_bar;
        if gutter { ctx.set_cursor_icon(CursorIcon::Default); } else if over && let Some(q) = ptr && self.on_chip(buf, q, &adv).is_some() { ctx.set_cursor_icon(CursorIcon::PointingHand); }
        let blink = focus && ui.input(|i| i.focused) && buf.sel.is_empty(); let phase = ((now - self.moved_at) / BLINK).max(0.0);
        self.paint(&p, buf, cx, &t, &adv, gutter, blink && phase as u64 % 2 == 0);
        if blink { ctx.request_repaint_after_secs((BLINK - phase.fract() * BLINK).max(0.01) as f32); }
        if focus && !cx.read_only { let c = self.caret_rect(buf, buf.sel.head, &adv); ctx.output_mut(|o| o.ime = Some(output::IMEOutput { purpose: IMEPurpose::Normal, rect: self.g.area, cursor_rect: c, should_interrupt_composition: false })); }
        if self.g.bar { self.scrollbar(ui, &p, track, win, &t); }
        if self.ac_ui(ui, buf, cx, tab, &adv) { acts.push(EditorAction::Changed); }
        let scrolled = self.scroll != scroll0; if scrolled { self.hov.hide(); }
        self.hover_ui(ui, buf, cx, over && !on_bar && !scrolled, keyed, &t, &adv, &mut acts);
        if self.repaint || self.want_focus { ctx.request_repaint(); }
        acts
    }

    fn scrollbar(&mut self, ui: &Ui, p: &Painter, track: Rect, win: f32, t: &Theme) {
        let r = ui.interact(track, self.id.with("bar"), Sense::click_and_drag()); let total = self.height(win);
        let h = ((track.height() as f64 / total) as f32 * track.height()).max(24.0); let room = track.height() - h; let k = if self.max_scroll > 0.0 { room as f64 / self.max_scroll } else { 0.0 };
        let mut y = track.top() + (self.scroll * k) as f32;
        if let Some(q) = r.interact_pointer_pos() {
            if r.is_pointer_button_down_on() && self.bar_grab.is_none() {
                // beside the thumb: one page towards the pointer
                if q.y < y || q.y > y + h { if ui.input(|i| i.pointer.primary_pressed()) { self.scroll += if q.y < y { -1.0 } else { 1.0 } * track.height() as f64 * 0.875; self.clamp_scroll(); y = track.top() + (self.scroll * k) as f32; } }
                else { self.bar_grab = Some(q.y - y); }
            }
            if let Some(g) = self.bar_grab { self.scroll = ((q.y - g - track.top()) / k.max(1e-9) as f32) as f64; self.clamp_scroll(); y = track.top() + (self.scroll * k) as f32; ui.ctx().request_repaint(); }
        }
        if !r.is_pointer_button_down_on() { self.bar_grab = None; }
        let c = alpha(t.mut_(), if r.hovered() || self.bar_grab.is_some() { 0.6 } else { 0.35 });
        p.rect_filled(Rect::from_min_max(pos2(track.left() + 3.0, y + 3.0), pos2(track.right() - 3.0, y + h - 3.0)), 3.0, c);
    }

    /// Boxes of the bytes `a..b` of a visible line, one per row.
    fn boxes(&self, v: &Vis, a: usize, b: usize, mut f: impl FnMut(Rect)) {
        let Some(l) = &self.m.ln[v.line].lay else { return }; let x0 = self.g.area.left() + LEFT;
        for r in v.rows.clone() {
            let row = &l.rows[r]; let (s, e) = (a.max(row.a), b.min(row.b)); if s >= e { continue; }
            let (y, y1) = (self.row_y_of(v, r), self.row_y_of(v, r + 1));
            f(Rect::from_min_max(pos2(x0 + l.x(r, s), y), pos2(x0 + if e == row.b { l.x(r, row.b).max(l.x(r, s)) } else { l.x(r, e) }, y1)));
        }
    }
    fn paint(&mut self, p: &Painter, buf: &mut Buffer, cx: &mut EditorCx, t: &Theme, adv: &dyn Fn(char) -> f32, gutter: bool, caret: bool) {
        let g = self.g; let v = g.area; let (sa, sb) = buf.sel.range(); let x0 = v.left() + LEFT; let dark = t.dark;
        let n = self.m.rows(); let r0 = (((self.scroll - TOP as f64) / g.lh as f64).floor().max(0.0) as usize).min(n - 1); let r1 = (((self.scroll + v.height() as f64) / g.lh as f64) as usize + 1).min(n);
        // the lines on screen
        let mut vis: Vec<Vis> = Vec::with_capacity(r1 - r0); let (mut i, _) = self.m.at_row(r0); let lines = buf.line_count();
        while i < lines {
            if !self.m.ln[i].hid { let top = self.m.top(i); if top >= r1 { break; } self.m.lay(buf, i, adv); let k = self.m.ln[i].lay.as_ref().unwrap().rows.len(); vis.push(Vis { line: i, top, rows: r0.saturating_sub(top)..k.min(r1 - top) }); }
            i += 1;
        }
        self.m.trim(vis.first().map_or(0, |v| v.line)..vis.last().map_or(0, |v| v.line + 1));
        if let Some(l) = cx.lang { let rev = l.rev(); let c = buf.sel.head;
            for x in &vis { let at = (buf.sel.is_empty() && x.line == c.line).then_some(c.col); let key = (rev, at); let math = self.m.math(buf, x.line); let lay = self.m.ln[x.line].lay.as_mut().unwrap(); if lay.spell.as_ref().is_none_or(|s| s.0 != key) { lay.spell = Some((key, l.spell_line(buf.line(x.line), math, at))); } } }
        if let Some(e) = cx.ext.as_deref_mut() { e.sync(buf); }

        // ---- behind the text
        let pad = (g.lh - 1.32 * g.size) / 2.0;
        let full = |x: &Vis| Rect::from_min_max(pos2(v.left(), self.row_y_of(x, 0)), pos2(v.right(), self.row_y_of(x, x.rows.end)));
        for x in &vis {
            if cx.issues.and_then(|i| i.get(&x.line)).is_some_and(|i| !i.warn) { p.rect_filled(full(x), 0.0, alpha(t.err, 0.11)); } else if x.line == sa.line { p.rect_filled(full(x), 0.0, alpha(t.acc, 0.07)); }
        }
        if sa != sb {
            let mut rows: Vec<Rect> = vec![];
            for x in &vis { if x.line < sa.line || x.line > sb.line { continue; } let a = if x.line == sa.line { sa.col } else { 0 }; let b = if x.line == sb.line { sb.col } else { buf.line(x.line).len() }; self.boxes(x, a, b, |r| if r.width() > 0.0 { rows.push(r) }); }
            let c = alpha(t.acc, 0.32); let mut mesh = Mesh::default();
            for (i, r) in rows.iter().enumerate() {
                let up = (i > 0).then(|| rows[i - 1]).filter(|u| (u.bottom() - r.top()).abs() < 2.0); let dn = rows.get(i + 1).filter(|d| (d.top() - r.bottom()).abs() < 2.0);
                let q = |o: Option<&Rect>, left: bool| match o { None => true, Some(o) => if left { o.left() > r.left() + 0.5 || o.right() <= r.left() } else { o.right() < r.right() - 0.5 || o.left() >= r.right() } };
                draw::rounded(&mut mesh, *r, [q(up.as_ref(), true), q(up.as_ref(), false), q(dn, false), q(dn, true)], c, g.ppp);
            }
            p.add(mesh);
        }
        if let Some(f) = cx.find.as_deref() && !f.hits().is_empty() {
            let cur = f.current(buf); let hits = f.hits(); let y = rgb(0xffd60a);
            for x in &vis { let i = hits.partition_point(|h| h.0 < x.line); for h in hits[i..].iter().take_while(|h| h.0 == x.line) { if Some(*h) == cur { continue; } self.boxes(x, h.1, h.2, |r| { let r = Rect::from_min_max(pos2(r.left(), r.top() + pad), pos2(r.right(), r.bottom() - pad)); p.rect_filled(r.expand(1.5), 4.0, alpha(y, if dark { 0.55 } else { 0.5 })); }); } }
            if let Some(h) = cur && let Some(x) = vis.iter().find(|x| x.line == h.0) {
                let k = ((p.ctx().input(|i| i.time) - f.pop) / 0.35).clamp(0.0, 1.0) as f32; if k < 1.0 { p.ctx().request_repaint(); } let grow = 1.0 + 0.35 * (1.0 - k).powi(2); let a = if dark { 0.95 } else { 0.7 }; let c = alpha(rgb(0xff9f0a), a);
                self.boxes(x, h.1, h.2, |r| { let r = Rect::from_center_size(r.center(), vec2(r.width(), 1.32 * g.size) * grow); p.add(Shadow { offset: [0, 0], blur: 14, spread: 1, color: alpha(c, 0.8) }.as_shape(r, 3.0)); p.rect_filled(r.expand(2.0), 4.0, c); });
            }
        }
        let guide = alpha(t.mut_(), 0.24); let tw = self.m.m.tab;
        for x in &vis { let w = self.m.guide(buf, x.line); let r = full(x); let mut k = 0; while k < w { let gx = self.snap(x0 + k as f32 * g.cw); p.rect_filled(Rect::from_min_max(pos2(gx, r.top()), pos2(gx + 1.0, r.bottom())), 0.0, guide); k += tw; } }
        // highlights behind the letters: height of the character box
        let bg = |r: Rect, c: Color32| { p.rect_filled(Rect::from_min_max(pos2(r.left(), r.top() + pad), pos2(r.right(), r.bottom() - pad)), 0.0, c); };
        if let Some(e) = cx.ext.as_deref() && !e.is_empty() {
            for x in &vis { for m in e.on_line(x.line) { if m.del { self.boxes(x, m.a, m.e, |r| draw::dotted(p, r.left(), r.right(), r.bottom() - pad + 1.5, rgb(if dark { 0xe58a6b } else { 0xc2552f }))); } else { self.boxes(x, m.a, m.e, |r| bg(r, rgba(0xd97757, if dark { 0.36 } else { 0.26 }))); } } }
        }
        let (insc, delc) = if dark { (rgb(0x4ac26b), rgb(0xff6b6b)) } else { (rgb(0x1a7f37), rgb(0xcf222e)) };
        let part = |x: &Vis, a: Pos, b: Pos| (a.line <= x.line && b.line >= x.line).then(|| (if a.line == x.line { a.col } else { 0 }, if b.line == x.line { b.col } else { buf.line(x.line).len() }));
        for r in cx.review { if r.kind == ReviewKind::Del { continue; }
            for x in &vis { if let Some((a, b)) = part(x, r.a, r.b) { self.boxes(x, a, b, |q| match (r.kind, r.selected) {
                (ReviewKind::Comment, s) => bg(q, match (dark, s) { (true, false) => rgba(0xe3b341, 0.26), (true, true) => rgba(0xe3b341, 0.5), (false, false) => rgba(0xffcc00, 0.32), _ => rgba(0xffbb00, 0.62) }),
                (_, s) => { bg(q, match (dark, s) { (true, false) => rgba(0x4ac26b, 0.17), (true, true) => rgba(0x4ac26b, 0.36), (false, false) => rgba(0x1a7f37, 0.13), _ => rgba(0x1a7f37, 0.3) }); let y = q.bottom() - pad - 0.5; p.rect_filled(Rect::from_min_max(pos2(q.left(), y), pos2(q.right(), y + 2.0)), 0.0, insc); }
            }); } } }
        if let Some(b) = &self.m.br {
            for x in &vis { for k in b.line(x.line).iter().filter(|k| k.cls < 0) { self.boxes(x, k.col as usize, k.col as usize + 1, |r| bg(r, draw::red_bg(dark))); } }
            if sa == sb && let Some(two) = b.at_caret(sa.line, sa.col) { for (l, c) in two { for x in vis.iter().filter(|x| x.line == l) { self.boxes(x, c, c + 1, |r| bg(r, if dark { rgba(0x62b6ff, 0.28) } else { rgba(0x0969da, 0.2) })); } } }
        }

        // ---- text
        let base = |s: f32| { let (a, d) = ((1.02 * s * g.ppp).round(), (0.3 * s * g.ppp).round()); ((1.6 * s * g.ppp - a - d) / 2.0 + a) / g.ppp }; let b0 = base(g.size); let small = 0.88 * g.size; let b1 = base(small);
        for x in &vis {
            let ys: Vec<f32> = x.rows.clone().map(|r| self.row_y_of(x, r)).collect(); let l = buf.line(x.line); let br = self.m.br.as_ref().map_or(&[][..], |b| b.line(x.line)); let lay = self.m.ln[x.line].lay.as_mut().unwrap();
            for r in x.rows.clone() {
                let (a, b) = (lay.rows[r].a, lay.rows[r].b); if a == b { continue; }
                if lay.rows[r].galley.is_none() { let job = draw::row_job(l, a, b, &lay.spans, br, g.size, t, &|i| lay.x(r, i + 1) - lay.x(r, i)); lay.rows[r].galley = Some(p.layout_job(job)); }
                let gal = lay.rows[r].galley.as_ref().unwrap(); let Some(q) = gal.rows.first().and_then(|w| w.glyphs.first().map(|c| w.pos.y + c.pos.y)) else { continue };
                let y = ((ys[r - x.rows.start] + b0) * g.ppp).round() / g.ppp; p.galley(pos2(x0 + lay.indent(r), y - q), gal.clone(), t.ink);
            }
        }
        // ---- numbers, folds
        let show = p.ctx().animate_bool_with_time(self.id.with("gut"), gutter, 0.15);
        for x in &vis {
            let y = self.row_y_of(x, 0);
            if x.rows.start == 0 {
                let is = cx.issues.and_then(|i| i.get(&x.line)); let (c, w) = match is { Some(i) if !i.warn => (t.err, 700), Some(_) => (t.warn, 400), None if x.line == sa.line => (t.acc, 400), None => (alpha(t.mut_(), 0.5), 400) };
                let gal = p.layout_no_wrap((x.line + 1).to_string(), code_w(small, w), c); let q = gal.rows.first().and_then(|w| w.glyphs.first().map(|c| w.pos.y + c.pos.y)).unwrap_or(0.0);
                p.galley(pos2(v.left() + 42.0 - gal.size().x, y + (b1 * g.ppp).round() / g.ppp - q), gal, c);
                if self.m.is_folded(x.line) { draw::chevron(p, x0, y, g.size, true, t.acc); } else if show > 0.0 && self.m.fold_end(buf, x.line).is_some() { draw::chevron(p, x0, y, g.size, false, alpha(t.mut_(), 0.85 * show)); }
            }
            if self.m.is_folded(x.line) {
                let lay = self.m.ln[x.line].lay.as_ref().unwrap(); let r = lay.rows.len() - 1; if !x.rows.contains(&r) { continue; } let gx = x0 + lay.x(r, buf.line(x.line).len()) + 0.6 * g.cw; let y = self.row_y_of(x, r);
                let c = Rect::from_min_max(pos2(gx, y + pad), pos2(gx + 2.0 * g.cw, y + g.lh - pad)); p.rect_filled(c, 4.0, alpha(t.acc, 0.18)); p.text(c.center(), Align2::CENTER_CENTER, "⋯", code_w(g.size, 400), t.acc);
            }
        }
        // ---- over the text
        for x in &vis {
            let lay = self.m.ln[x.line].lay.as_ref().unwrap();
            if let Some((_, s)) = &lay.spell { for s in s { self.boxes(x, s.range.start, s.range.end, |r| draw::wave(p, r.left(), r.right(), r.bottom() - pad + 1.5, if s.case { alpha(t.warn, 0.85) } else { alpha(t.err, 0.75) })); } }
        }
        if let Some(gr) = cx.grammar.as_deref() { for i in gr { let (a, b) = (buf.pos(i.a), buf.pos(i.end())); for x in &vis { if a.line <= x.line && b.line >= x.line { let s = if a.line == x.line { a.col } else { 0 }; let e = if b.line == x.line { b.col } else { buf.line(x.line).len() }; self.boxes(x, s, e, |r| draw::wave(p, r.left(), r.right(), r.bottom() - pad + 1.0, rgb(if i.is_style() { 0x2fb37a } else { 0x3b8bff }))); } } } }
        self.ghosts.clear(); self.deletions(p, buf, cx.review, &vis, delc);
        if sa != sb {
            let mut left = 4000; let c = alpha(t.mut_(), 0.75);
            for x in &vis {
                if x.line < sa.line || x.line > sb.line { continue; } let l = buf.line(x.line); let a = if x.line == sa.line { sa.col } else { 0 }; let b = if x.line == sb.line { sb.col } else { l.len() };
                for (k, ch) in l[a..b].bytes().enumerate() { if (ch != b' ' && ch != b'\t') || left == 0 { continue; } left -= 1; self.boxes(x, a + k, a + k + 1, |r| if ch == b' ' { p.circle_filled(r.center(), 1.5, c); } else { p.text(r.center(), Align2::CENTER_CENTER, "→", code_w(0.85 * g.size, 400), c); }); }
            }
        }
        if !self.preedit.is_empty() {
            let c = self.caret_rect(buf, buf.sel.head, adv); let gal = p.layout_no_wrap(self.preedit.clone(), code_w(g.size, 400), t.ink); let r = Rect::from_min_size(c.min, vec2(gal.size().x, c.height()));
            p.rect_filled(r, 0.0, t.ed_bg()); p.galley(r.min, gal, t.ink); p.hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, t.ink));
        } else if caret { let c = self.caret_rect(buf, buf.sel.head, adv); if c.intersects(v.expand(4.0)) { p.rect_filled(Rect::from_min_max(pos2(self.snap(c.left() - 1.0), c.top()), pos2(self.snap(c.left() - 1.0) + 2.0, c.bottom())), 1.0, t.acc); } }
    }
    /// y of row `r` of a visible line
    fn row_y_of(&self, x: &Vis, r: usize) -> f32 { self.row_y(x.top + r) }
    /// Tracked deletions: a mark where the text was, the text itself struck through behind the end of that row.
    fn deletions(&mut self, p: &Painter, buf: &Buffer, review: &[ReviewMark], vis: &[Vis], c: Color32) {
        let g = self.g; let x0 = g.area.left() + LEFT; let pad = (g.lh - 1.32 * g.size) / 2.0; let mut ends: Vec<(usize, usize, f32)> = vec![]; let mut ghosts = vec![];
        for d in review.iter().filter(|d| d.kind == ReviewKind::Del) {
            let Some(x) = vis.iter().find(|x| x.line == d.a.line) else { continue }; let l = buf.line(x.line); let a = buf.clamp(d.a); let lay = self.m.ln[x.line].lay.as_ref().unwrap(); let r = lay.row_of(a.col); if !x.rows.contains(&r) { continue; }
            let y = self.row_y_of(x, r); let px = x0 + lay.x(r, a.col); let w = if d.selected { 3.0 } else { 2.0 };
            p.rect_filled(Rect::from_min_max(pos2(px, y + pad), pos2(px + w, y + g.lh - pad)), 0.0, c); p.add(Shape::convex_polygon(vec![pos2(px - 2.0, y + pad - 1.0), pos2(px + 4.0, y + pad - 1.0), pos2(px + 1.0, y + pad + 3.0)], c, Stroke::NONE));
            let e = match ends.iter_mut().find(|e| (e.0, e.1) == (x.line, r)) { Some(e) => e, None => { ends.push((x.line, r, x0 + lay.x(r, if r + 1 < lay.rows.len() { lay.rows[r].b } else { l.len() }) + 8.0)); ends.last_mut().unwrap() } };
            let max = if d.selected { 60 } else { 30 }; let one = d.text.replace(['\n', '\t'], " "); let mut s: String = one.chars().take(max).collect(); if one.chars().count() > max { s.pop(); s.push('…'); } if s.trim_matches(js_space).is_empty() { s = "␣".into(); }
            let job = text::LayoutJob::single_section(s, TextFormat { font_id: code_w(0.84 * g.size, 500), color: c, strikethrough: Stroke::new(1.0, c), ..Default::default() }); let gal = p.layout_job(job);
            let r = Rect::from_min_size(pos2(e.2, y + (g.lh - gal.size().y) / 2.0 - 1.0), gal.size() + vec2(10.0, 2.0)); p.rect(r, 5.0, alpha(c, 0.12), Stroke::new(1.0, if d.selected { c } else { alpha(c, 0.35) }), StrokeKind::Inside); p.galley(r.min + vec2(5.0, 1.0), gal, c); ghosts.push((d.id.clone(), r)); e.2 = r.right() + 5.0;
        }
        self.ghosts = ghosts;
    }
    pub(crate) fn on_deletion(&self, p: Pos2, id: &str) -> bool { self.ghosts.iter().any(|g| g.0 == id && g.1.contains(p)) }
}
