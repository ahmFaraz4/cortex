//! The chat view: welcome screen, messages, input box with attachments and lists, pickers, history.
use crate::{list::{imgsize, List, ListAct}, panel::{gradient, logo, After, Msg}, ClaudeAction, ClaudeCx, ClaudePanel, Setting};
use egui::{text::{CCursor, CCursorRange, LayoutJob}, widgets::text_edit::TextEditState, *};
use rc_core::Waker;
use rc_term::{chat::{context_line, AttKind, Attachment, Body, CardKind, Item, Model, PermAnswer, PlanAnswer, SendCx}, sessions::ago, Chat};
use rc_ui::{alpha, elided, font, font_w, icon_at, icon_btn_sized, icons, menu::MenuResult, mix, mono_w, th, Btn, Menu, MenuItem, Theme};
use serde_json::Value;
use std::{collections::HashMap, sync::Arc};

const CLIP: &str = r#"<path d="m21 11-8.5 8.5a5 5 0 0 1-7-7L14 4a3.5 3.5 0 0 1 5 5l-8.5 8.5a2 2 0 0 1-3-3L15 7"/>"#;
const UP: &str = r#"<path d="M12 19V5M6 11l6-6 6 6"/>"#;
const MODES: [(&str, &str, &str); 4] = [("default", "Ask before edits", "Claude asks before every edit and command"), ("acceptEdits", "Edit automatically", "Claude edits files directly, asks before commands"), ("plan", "Plan mode", "Plan mode: Claude only reads and proposes a plan"), ("bypassPermissions", "Full access", "Full access: Claude edits and runs commands without asking")];
const EFFORTS: [(&str, &str); 6] = [("", "Auto effort"), ("low", "Low effort"), ("medium", "Medium effort"), ("high", "High effort"), ("xhigh", "Extra-high effort"), ("max", "Max effort")];
const SUGG: [(&str, &str); 3] = [("Fix the compile errors", "Fix all compile errors and warnings in this project."), ("Check spelling & grammar", "Check spelling and grammar in the file I have open and fix mistakes directly."), ("Make a LaTeX table from data", "Turn the table data I paste next into a nicely formatted LaTeX table (booktabs).")];

/// The list above the input: "/" commands or "@" files.
#[derive(Clone, Debug)]
struct Pop { items: Vec<PopItem>, i: usize, start: usize, end: usize, scroll: bool }
#[derive(Clone, Debug)]
struct PopItem { label: String, desc: String, ins: Option<String> }
#[derive(Clone, Debug, PartialEq)]
enum Pick { Mode(String), Model(String, String), Effort(String) }
#[derive(Default)]
struct Hist { open: bool, search: String, fresh: bool }

pub struct ChatUi {
    pub chat: Chat, /// messages to send: text, and whether it comes from the input box
    pub(crate) queue: Vec<(String, bool)>, pub(crate) atts: Vec<Attachment>, pub input: String, list: List, pop: Option<Pop>, menu: Option<Menu<Pick>>, hist: Hist,
    answers: HashMap<String, Vec<(Vec<bool>, String)>>, seen_card: Option<String>, focus_allow: Option<String>, composing: bool, v_down: bool, sel: Option<String>, caret_to: Option<usize>, input_focus: bool, blur_at: f64, id: Id,
}
impl ChatUi {
    pub fn new(w: Waker) -> Self { ChatUi { chat: Chat::new(w), queue: vec![], atts: vec![], input: String::new(), list: List::new(), pop: None, menu: None, hist: Hist::default(), answers: HashMap::new(), seen_card: None, focus_allow: None, composing: false, v_down: false, sel: None, caret_to: None, input_focus: false, blur_at: 0.0, id: Id::NULL } }
    /// Ends the CLI and shows the welcome screen. Text in the input box stays.
    pub fn reset(&mut self) { self.chat.reset(); self.atts.clear(); self.queue.clear(); self.list.clear(); self.answers.clear(); self.hist = Hist::default(); self.pop = None; self.sel = None; self.seen_card = None; }
    pub fn open(&mut self, id: &str, title: &str, m: &[Value]) { self.reset(); self.chat.open(id, title, m); }
    /// Adds a file; returns a message if its kind cannot be sent.
    pub fn attach_bytes(&mut self, n: &str, b: Vec<u8>) -> Option<String> { match Attachment::from_bytes(n, b) { Some(a) => { self.atts.push(a); None } None => Some(format!("{n}: this file type cannot be sent to Claude")) } }
    pub(crate) fn toggle_history(&mut self) { self.hist = Hist { open: !self.hist.open, search: String::new(), fresh: true }; }
    pub fn selection(&self) -> Option<String> { self.sel.clone() }
    /// How many messages were laid out so far (tests).
    pub fn laid_count(&self) -> u64 { self.list.laid_count }
    /// Scrolls to the newest message and stays there.
    pub fn to_bottom(&mut self) { self.list.follow = true; }
    fn update_pop(&mut self, caret: usize, cx: &ClaudeCx) {
        let before: String = self.input.chars().take(caret).collect(); let word = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || "_:.-".contains(c)); let mut items = vec![]; let mut start = 0;
        if let Some(f) = before.strip_prefix('/').filter(|f| word(f)) {
            let f = f.to_lowercase(); let mut all: Vec<(String, String)> = vec![("clear".into(), "Start a new chat".into()), ("compact".into(), "Summarize the chat so far to free up context".into())];
            for c in self.chat.commands.iter().flatten() { if !all.iter().any(|a| a.0 == c.name) { all.push((c.name.clone(), c.description.clone())); } }
            let mut l: Vec<_> = all.into_iter().filter(|a| a.0.to_lowercase().contains(&f)).collect(); l.sort_by_key(|a| !a.0.to_lowercase().starts_with(&f)); items = l.into_iter().take(40).map(|(n, d)| PopItem { label: format!("/{n}"), desc: if d.chars().count() > 90 { d.chars().take(89).chain(['…']).collect() } else { d }, ins: Some(format!("/{n} ")) }).collect();
            if self.chat.commands.is_none() { items.push(PopItem { label: "More commands appear after the first message".into(), desc: String::new(), ins: None }); }
        } else if let Some(at) = before.rfind('@') && !before[at + 1..].contains(char::is_whitespace) && (at == 0 || before[..at].ends_with(char::is_whitespace)) {
            let f = before[at + 1..].to_lowercase(); start = before[..at].chars().count(); let base = |r: &str| r.rsplit('/').next().unwrap_or(r).to_lowercase().starts_with(&f);
            let mut l: Vec<String> = (cx.files)().into_iter().filter(|r| r.to_lowercase().contains(&f)).collect(); l.sort_by_key(|r| (!base(r), r.len())); items = l.into_iter().take(30).map(|r| PopItem { label: format!("@{r}"), desc: String::new(), ins: Some(format!("@{r} ")) }).collect();
        }
        self.pop = if items.is_empty() { None } else { Some(Pop { items, i: 0, start, end: caret, scroll: true }) };
    }
    fn take_pop(&mut self, i: usize) { let Some(p) = &self.pop else { return }; let Some(ins) = p.items.get(i).and_then(|x| x.ins.clone()) else { return }; let c: Vec<char> = self.input.chars().collect(); let (a, b) = (p.start.min(c.len()), p.end.min(c.len())); self.input = c[..a].iter().collect::<String>() + &ins + &c[b..].iter().collect::<String>(); self.caret_to = Some(a + ins.chars().count()); self.pop = None; }
}
fn models(v: &Value) -> Vec<Model> {
    let l: Vec<Model> = v.as_array().into_iter().flatten().filter_map(|m| { let val = m["value"].as_str()?; Some(Model { value: val.into(), name: m["displayName"].as_str().unwrap_or(val).into(), description: m["description"].as_str().unwrap_or("").into() }) }).collect();
    if l.is_empty() { [("default", "Default"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")].map(|(a, b)| Model { value: a.into(), name: b.into(), description: String::new() }).into() } else { l }
}

impl ClaudePanel {
    /// Sends the input (or `text`); finds the program first when it is not known yet.
    fn submit(&mut self, text: &str, typed: bool) {
        let t = text.trim(); if t.is_empty() && self.chat.atts.is_empty() { return; }
        if t == "/clear" || t == "/new" { self.chat.input.clear(); return self.new_chat(); }
        if self.cli.is_some() { self.chat.queue.push((t.into(), typed)); } else { self.find_cli(false, After::Send(t.into(), typed)); }
    }
    fn send_queue(&mut self, cx: &ClaudeCx) {
        for (t, typed) in std::mem::take(&mut self.chat.queue) {
            let (Some(cli), Some(p)) = (self.cli.clone(), cx.project) else { continue }; let s = cx.settings;
            let c = SendCx { cli, cwd: p.dir.into(), mode: s.cp_mode.clone(), model: s.cp_model.clone(), effort: s.cp_effort.clone(), path_env: cx.path_env.map(Into::into), context: cx.file.map_or(String::new(), |f| context_line(f, cx.line, p.main, cx.build_dir)) };
            if typed { self.chat.input.clear(); self.chat.pop = None; } let a = std::mem::take(&mut self.chat.atts); self.chat.chat.send(&t, a, &c);
        }
    }
    fn open_session(&mut self, id: String, title: String, out: &mut Vec<ClaudeAction>) { if self.chat.chat.busy { out.push(ClaudeAction::Toast("Claude is still working — stop it first".into())); } else { self.find_cli(false, After::Open(id, title)); } }

    pub(crate) fn chat_view(&mut self, ui: &mut Ui, r: Rect, panel: Rect, cx: &ClaudeCx, blocked: bool, out: &mut Vec<ClaudeAction>) {
        let ctx = ui.ctx().clone(); let t = th(&ctx); if self.dir().is_none() { return; } let base = Id::unique(("rc-claude-chat", self.uid())); self.chat.id = base; self.send_queue(cx);
        let blocked = blocked || self.chat.menu.is_some(); let top = self.input_box(ui, r, cx, blocked, out);
        let body = Rect::from_min_max(r.min, pos2(r.right(), top)); let hist_at = Rect::from_min_size(pos2(panel.left() + 8.0, panel.top() + 40.0), vec2(panel.width() - 16.0, panel.height() * 0.6));
        // a new question is brought into view; its first button gets the focus only when the user is already in the chat,
        // so that Enter meant for the text in the editor never approves a command
        let card = self.chat.chat.open_card().map(|c| c.rid.clone()); if card != self.chat.seen_card { self.chat.seen_card = card.clone(); if card.is_some() { self.chat.list.follow = true; if self.chat.input_focus || ctx.memory(|m| m.focused().is_none()) { self.chat.focus_allow = card; } } }
        if self.chat.chat.items.is_empty() { self.welcome(ui, body, cx, blocked || self.chat.hist.open, out); } else { self.messages(ui, body, cx, blocked || self.chat.hist.open); }
        self.history(ui, hist_at, out, &t);
        if let Some(m) = &mut self.chat.menu && let Some(x) = m.show(&ctx) { self.chat.menu = None; if let MenuResult::Chosen(p) = x { self.picked(p, cx, out); } ctx.request_repaint(); }
        self.load_thumbs(&ctx);
    }
    fn picked(&mut self, p: Pick, _cx: &ClaudeCx, out: &mut Vec<ClaudeAction>) {
        match p {
            Pick::Mode(m) => { out.push(ClaudeAction::Setting(Setting::Mode(m.clone()))); self.chat.chat.set_mode(&m); out.push(ClaudeAction::Toast(MODES.iter().find(|x| x.0 == m).map_or(m.clone(), |x| x.2.into()))); }
            Pick::Model(v, n) => { out.push(ClaudeAction::Setting(Setting::Model(v.clone()))); self.chat.chat.set_model(&v, &n); }
            Pick::Effort(e) => { let n = EFFORTS.iter().find(|x| x.0 == e).map_or("Auto", |x| x.1); out.push(ClaudeAction::Toast(format!("Effort: {n}{}", if self.chat.chat.busy { " (from the next message)" } else { "" }))); out.push(ClaudeAction::Setting(Setting::Effort(e))); self.chat.chat.set_effort(); }
        }
    }

    fn messages(&mut self, ui: &mut Ui, r: Rect, cx: &ClaudeCx, blocked: bool) {
        let ctx = ui.ctx().clone(); let id = self.chat.id.with("list"); let cwd = cx.project.map(|p| p.dir.to_path_buf()).unwrap_or_default(); let mut act: Option<(String, CardAct)> = None;
        let c = &mut self.chat; let (answers, focus) = (&mut c.answers, &mut c.focus_allow);
        let l = c.list.ui(ui, id, r, &c.chat.items, c.chat.busy, &cwd, blocked, |ui, it, r| card_foot(ui, it, r, answers, focus, &mut act));
        c.sel = if c.list.has_selection() { c.list.selection(&ctx, &c.chat.items, &cwd) } else { None };
        if ctx.memory(|m| m.has_focus(id)) && !blocked && let Some(s) = &c.sel && ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Copy))) { ctx.copy_text(s.clone()); }
        if ctx.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| r.contains(p))) && ctx.memory(|m| m.focused()) == Some(c.id.with("input")) { ctx.memory_mut(|m| m.request_focus(id)); }
        for ListAct::Url(u) in l { ctx.open_url(OpenUrl::new_tab(u)); }
        if let Some((rid, a)) = act { let why = c.input.trim().to_string(); let used = match a {
            CardAct::Perm(a) => c.chat.answer_permission(&rid, a, &why), CardAct::Plan(a) => c.chat.answer_plan(&rid, a, &why), CardAct::Skip => { c.chat.answer_question(&rid, None); false }
            CardAct::Answer(l) => { if l.is_empty() { self.toast = Some("Pick an answer first".into()); } else { c.chat.answer_question(&rid, Some(l)); } false } };
            let c = &mut self.chat; if used { c.input.clear(); } self.want_focus = true; ctx.request_repaint(); }
    }
    fn welcome(&mut self, ui: &mut Ui, r: Rect, cx: &ClaudeCx, blocked: bool, out: &mut Vec<ClaudeAction>) {
        let ctx = ui.ctx().clone(); let t = th(&ctx); let (ink, mu) = (t.ink, t.mut_()); let w = 290.0f32.min(r.width() - 24.0); let f = |b| TextFormat { font_id: font_w(13.0, if b { 700 } else { 400 }), color: mu, line_height: Some(20.15), ..Default::default() };
        let mut j = LayoutJob { halign: Align::Center, ..Default::default() }; j.wrap.max_width = w; j.append("Ask anything about your document. Paste screenshots, text or files with Ctrl+V — Claude edits the files directly and the PDF updates. Type ", 0.0, f(false)); j.append("/", 0.0, f(true)); j.append(" for commands, ", 0.0, f(false)); j.append("@", 0.0, f(true)); j.append(" to mention a file.", 0.0, f(false));
        let g = ui.painter().layout_job(j); let l = self.sessions.clone().unwrap_or_default(); let n = l.len().min(4); let rows = if n == 0 { 0.0 } else { 16.0 + 22.0 + n as f32 * 35.3 + if l.len() > 4 { 35.3 } else { 0.0 } }; let h = 58.0 + g.size().y + 14.0 + 3.0 * 43.5 - 6.0 + rows; let scroll = h + 18.0 > r.height();
        let mut ui = ui.new_child(UiBuilder::new().max_rect(r).id_salt("welcome")); ui.set_clip_rect(ui.clip_rect().intersect(r)); if blocked { ui.disable(); }
        let fade = ctx.animate_bool_with_time(self.chat.id.with(("fade", self.chat.chat.items.len())), true, 0.5); if fade < 1.0 { ui.set_opacity(fade.max(0.05)); }
        ScrollArea::vertical().id_salt("wel").auto_shrink(false).show(&mut ui, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(r.width(), h.max(r.height() - 1.0)), Sense::hover()); let x = area.center().x; let mut y = if scroll { area.top() + 6.0 } else { area.center().y - h / 2.0 - 3.0 }; let p = ui.painter().clone();
            let name = p.layout_no_wrap(format!("Claude in {}", cx.project.map_or("your project", |p| p.name)), font_w(13.0, 700), ink); let lw = 46.0 + name.size().x; logo(&p, Rect::from_min_size(pos2(x - lw / 2.0, y), Vec2::splat(46.0)), 14.0); p.galley(pos2(x - lw / 2.0 + 46.0, y + 18.0), name, ink); y += 58.0; let gh = g.size().y; p.galley(pos2(x, y), g, mu); y += gh + 14.0;
            for (i, (s, m)) in SUGG.iter().enumerate() { let q = Rect::from_min_size(pos2(x - w / 2.0, y), vec2(w, 37.5)); let b = ui.interact(q, self.chat.id.with(("sugg", i)), Sense::click()); let k = ctx.animate_bool_with_time(b.id, b.hovered(), 0.2); let q = q.translate(vec2(0.0, -k)); if k > 0.0 { p.add(epaint::Shadow { offset: [0, 4], blur: 18, spread: 0, color: alpha(t.acc, 0.25 * k) }.as_shape(q, 11)); } p.rect(q, 11, t.raise, Stroke::new(1.0, t.line), StrokeKind::Inside); let g = p.layout_no_wrap(s.to_string(), font(12.5), mu); p.galley(pos2(q.left() + 13.0, q.center().y - g.size().y / 2.0), g, mu); if b.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.submit(m, true); } y += 43.5; }
            if n > 0 { y += 10.0; let mut j = LayoutJob::default(); j.append("CONTINUE A CHAT", 0.0, TextFormat { font_id: font_w(11.0, 700), color: mu, extra_letter_spacing: 0.66, ..Default::default() }); p.galley(pos2(x - w / 2.0 + 9.0, y + 2.0), p.layout_job(j), mu); y += 22.0;
                for (i, s) in l.iter().take(4).enumerate() { let q = Rect::from_min_size(pos2(x - w / 2.0, y), vec2(w, 33.3)); if row(ui, q, self.chat.id.with(("rec", i)), &s.title, &ago(s.mtime), ink, false, &t) { self.open_session(s.id.clone(), s.title.clone(), out); } y += 35.3; }
                if l.len() > 4 { let q = Rect::from_min_size(pos2(x - w / 2.0, y), vec2(w, 33.3)); if row(ui, q, self.chat.id.with("all"), &format!("All {} chats…", l.len()), "", t.acc, false, &t) { self.chat.toggle_history(); } } }
        });
    }
    fn history(&mut self, ui: &mut Ui, r: Rect, out: &mut Vec<ClaudeAction>, t: &Theme) {
        if !self.chat.hist.open { return; } let ctx = ui.ctx().clone(); let f = self.chat.hist.search.trim().to_lowercase(); let list = self.sessions.clone(); let l: Vec<_> = list.iter().flatten().filter(|s| f.is_empty() || s.title.to_lowercase().contains(&f)).cloned().collect();
        let rows = 1 + l.len(); let want = 50.0 + rows as f32 * 34.0 + if l.is_empty() { 38.0 } else { 0.0 } + 6.0; let r = Rect::from_min_size(r.min, vec2(r.width(), want.min(r.height()))); let mut close = false; let mut pick = None; let mut fresh = false;
        let lay = LayerId::new(Order::Foreground, self.chat.id.with("hist")); let mut ui = ui.new_child(UiBuilder::new().layer_id(lay).max_rect(r).id_salt("hist")); ui.set_clip_rect(ctx.content_rect()); let ui = &mut ui; ui.interact(r, self.chat.id.with("histbg"), Sense::click_and_drag()); let p = ui.painter().clone();
        p.add(t.shadow(t.sh2).as_shape(r, 14)); p.rect(r, 14, t.panel, Stroke::new(1.0, t.line2), StrokeKind::Inside);
        if list.is_none() { p.text(r.center(), Align2::CENTER_CENTER, "Loading…", font(12.0), t.mut_()); }
        let q = Rect::from_min_size(r.min + vec2(9.0, 9.0), vec2(r.width() - 18.0, 32.0)); let id = self.chat.id.with("search"); p.rect(q, 9, t.field, Stroke::new(1.0, t.line), StrokeKind::Inside); let e = ui.put(q.shrink2(vec2(11.0, 6.0)), TextEdit::singleline(&mut self.chat.hist.search).id(id).font(font(12.5)).hint_text("Search chats…").frame(Frame::NONE).margin(Margin::ZERO).desired_width(q.width() - 22.0).align(Align2::LEFT_CENTER));
        if std::mem::take(&mut self.chat.hist.fresh) { e.request_focus(); fresh = true; } if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && let Some(s) = l.first() { pick = Some(s.clone()); } if ui.input(|i| i.key_pressed(Key::Escape)) { close = true; }
        let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left() + 7.0, q.bottom() + 8.0), r.max - vec2(7.0, 7.0)))); c.set_clip_rect(c.max_rect()); let cur = self.chat.chat.session().map(String::from); c.spacing_mut().item_spacing.y = 1.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(&mut c, 33.0, rows, |ui, range| for i in range { let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), 33.0), Sense::hover());
            if i == 0 { if row(ui, q, self.chat.id.with("hnew"), "+ New chat", "", t.acc, false, t) { close = true; self.new_chat(); } } else { let s = &l[i - 1]; if row(ui, q, self.chat.id.with(("h", i)), &s.title, &ago(s.mtime), t.ink, cur.as_deref() == Some(&s.id), t) { pick = Some(s.clone()); } } });
        if l.is_empty() && list.is_some() { p.text(pos2(r.center().x, r.bottom() - 26.0), Align2::CENTER_CENTER, if list.is_some_and(|l| !l.is_empty()) { "No match" } else { "No earlier chats in this project" }, font(12.0), t.mut_()); }
        if !fresh && ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !r.contains(p) && p.y > r.top())) { close = true; }
        if let Some(s) = pick { close = true; self.open_session(s.id, s.title, out); } if close { self.chat.hist = Hist::default(); self.want_focus = true; ctx.request_repaint(); }
    }

    /// Input box at the bottom; returns its upper edge.
    fn input_box(&mut self, ui: &mut Ui, r: Rect, cx: &ClaudeCx, blocked: bool, out: &mut Vec<ClaudeAction>) -> f32 {
        let ctx = ui.ctx().clone(); let t = th(&ctx); let id = self.chat.id.with("input"); let w = r.width() - 20.0; let (ink, mu) = (t.ink, t.mut_()); let s = cx.settings;
        // measure: attachments, text, bar
        let chips: Vec<(Arc<Galley>, f32)> = self.chat.atts.iter().map(|a| { let g = elided(ui.painter(), &a.name, font(11.5), ink, 200.0 - 72.0); let w = g.size().x + 72.0; (g, w) }).collect(); let mut pos = vec![]; let (mut x, mut y) = (0.0f32, 0.0f32); for (_, cw) in &chips { if x > 0.0 && x + cw > w - 22.0 { x = 0.0; y += 44.0; } pos.push(vec2(x, y)); x += cw + 6.0; } let ah = if chips.is_empty() { 0.0 } else { y + 38.0 + 8.0 };
        let job = |s: &str, c: Color32, w: f32| { let mut j = LayoutJob::single_section(s.into(), TextFormat { font_id: font(13.5), color: c, line_height: Some(20.25), ..Default::default() }); j.wrap.max_width = w; j }; const HINT: &str = "Ask Claude… (paste images, text or files with Ctrl+V)";
        let tw = w - 26.0; let th_ = ctx.fonts_mut(|f| f.layout_job(job(if self.chat.input.is_empty() { HINT } else { &self.chat.input }, ink, tw))).size().y; let ih = (th_ + 14.0).clamp(44.0, 220.0);
        let modes: Vec<(String, String)> = MODES.iter().map(|m| (m.0.into(), m.1.into())).collect(); let list = models(&s.cp_models); let mv: Vec<(String, String)> = list.iter().map(|m| (m.value.clone(), m.name.clone())).collect(); let ev: Vec<(String, String)> = EFFORTS.iter().map(|e| (e.0.into(), e.1.into())).collect();
        let width = |l: &[(String, String)]| (l.iter().map(|x| ctx.fonts_mut(|f| f.layout_no_wrap(x.1.clone(), font(11.5), ink)).size().x).fold(0.0, f32::max) + 28.0).min(150.0); let hint = stats(self.chat.chat.ctx_tokens, self.chat.chat.limit5h); let hw = ctx.fonts_mut(|f| f.layout_no_wrap(hint.clone(), font(11.0), mu)).size().x;
        let fw = ctx.fonts_mut(|f| f.layout_no_wrap("Fix error".into(), font(12.0), ink)).size().x + 20.0; let sizes = [28.0, fw, width(&modes), width(&mv), width(&ev)]; let mut at = vec![]; let bw = w - 16.0; let (mut x, mut line) = (0.0f32, 0usize); for z in sizes { if x > 0.0 && x + z > bw { x = 0.0; line += 1; } at.push((x, line)); x += z + 4.0; } if x + 4.0 + hw + 4.0 + 32.0 > bw { line += 1; } let bar = 4.0 + 6.0 + line as f32 * 34.0 + 32.0;
        let h = ah + ih + bar + 2.0; let b = Rect::from_min_size(pos2(r.left() + 10.0, r.bottom() - 10.0 - h), vec2(w, h)); let has = ctx.memory(|m| m.has_focus(id)); let k = ctx.animate_bool_with_time(id.with("f"), has, 0.2); let p = ui.painter().clone();
        p.add(t.shadow(if has { t.sh2 } else { t.sh1 }).as_shape(b, 16)); if k > 0.0 { p.rect_stroke(b, 16, Stroke::new(3.0, alpha(t.acc, 0.18 * k)), StrokeKind::Outside); } p.rect(b, 16, t.panel, Stroke::new(1.0, if has { alpha(t.acc, 0.55) } else { t.line2 }), StrokeKind::Inside);
        // attachments
        let mut del = None; for (i, ((g, cw), o)) in chips.into_iter().zip(pos).enumerate() { let q = Rect::from_min_size(b.min + vec2(11.0, 9.0) + o, vec2(cw, 38.0)); let a = &self.chat.atts[i]; p.rect(q, 10, t.field, Stroke::new(1.0, t.line), StrokeKind::Inside); let ic = Rect::from_min_size(q.min + vec2(5.0, 4.0), Vec2::splat(30.0));
            if let AttKind::Image { data, .. } = &a.kind { let k = Arc::as_ptr(data) as usize; if let Some(Some(x)) = self.chat.list.thumbs.get(&k) { let z = x.resolution_vec2(); let m = z.min_elem(); let c = vec2(1.0 - m / z.x, 1.0 - m / z.y) / 2.0; p.add(epaint::RectShape::filled(ic, 7, Color32::WHITE).with_texture(x.id(), Rect::from_min_max(c.to_pos2(), pos2(1.0 - c.x, 1.0 - c.y)))); } else { p.rect_filled(ic, 7, t.sel); self.chat.list.want.push((k, data.clone())); } }
            else { p.rect_filled(ic, 7, t.sel); let e: String = a.name.rsplit('.').next().unwrap_or("txt").chars().take(4).collect::<String>().to_uppercase(); p.text(ic.center(), Align2::CENTER_CENTER, e, font_w(9.5, 700), t.acc); }
            p.galley(pos2(ic.right() + 6.0, q.center().y - g.size().y / 2.0), g, ink); let xr = Rect::from_center_size(pos2(q.right() - 14.0, q.center().y), vec2(20.0, 22.0)); let xb = ui.interact(xr, id.with(("att", i)), Sense::click()); p.text(xr.center(), Align2::CENTER_CENTER, "✕", font(11.5), if xb.hovered() { t.err } else { mu }); ui.interact(q.with_max_x(xr.left()), id.with(("attn", i)), Sense::hover()).on_hover_text(&a.name); if xb.on_hover_text("Remove").clicked() { del = Some(i); } }
        if let Some(i) = del { self.chat.atts.remove(i); }
        self.edit_field(ui, Rect::from_min_size(pos2(b.left() + 1.0, b.top() + 1.0 + ah), vec2(w - 2.0, ih)), id, cx, blocked, HINT, &job);
        // bar
        let o = pos2(b.left() + 9.0, b.bottom() - 7.0 - 32.0 - line as f32 * 34.0); let cell = |i: usize| Rect::from_min_size(pos2(o.x + at[i].0, o.y + at[i].1 as f32 * 34.0 + 2.0), vec2(sizes[i], 28.0)); let mut put = |r: Rect, f: &mut dyn FnMut(&mut Ui) -> Response| { let mut c = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center))); f(&mut c) };
        if put(cell(0), &mut |u| icon_btn_sized(u, CLIP, false, "Attach files", 16.0, 6.0)).clicked() { out.push(ClaudeAction::AttachDialog); }
        let q = cell(1); let f = put(q, &mut |u| u.interact(q.shrink2(vec2(0.0, 1.0)), id.with("fix"), Sense::click())); if f.hovered() { p.rect_filled(f.rect, 8, t.hov); } let g = p.layout_no_wrap("Fix error".into(), font(12.0), ink); p.galley(pos2(q.left() + 10.0, q.center().y - g.size().y / 2.0), g, ink); if f.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Send the current compile error to Claude").clicked() { out.push(ClaudeAction::Fix); }
        let model = s.cp_model.clone().unwrap_or_else(|| "default".into()); let model = if mv.iter().any(|m| m.0 == model) { model } else { mv[0].0.clone() }; let effort = s.cp_effort.clone().unwrap_or_default();
        for (i, l, cur, tip) in [(2, &modes, &s.cp_mode, "What Claude may do without asking"), (3, &mv, &model, "Model"), (4, &ev, &effort, "Effort: how much Claude thinks")] {
            let q = cell(i).shrink2(vec2(0.0, 1.0)); let e = put(q, &mut |u| u.interact(q, id.with(("sel", i)), Sense::click())); let hov = e.hovered(); if hov { p.rect(q, 8, t.field, Stroke::new(1.0, t.line), StrokeKind::Inside); } let c = if hov { ink } else { mu }; let n = l.iter().find(|x| x.0 == *cur).or(l.first()).map_or("", |x| x.1.as_str()); let g = elided(&p, n, font(11.5), c, q.width() - 26.0); p.galley(pos2(q.left() + 6.0, q.center().y - g.size().y / 2.0), g, c); icon_at(&p, Rect::from_center_size(pos2(q.right() - 11.0, q.center().y), Vec2::splat(13.0)), icons::CHEVRON_DOWN, ink);
            let e = e.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip); if e.clicked() { let items: Vec<MenuItem<Pick>> = l.iter().map(|x| MenuItem::new(x.1.clone(), match i { 2 => Pick::Mode(x.0.clone()), 3 => Pick::Model(x.0.clone(), x.1.clone()), _ => Pick::Effort(x.0.clone()) }).checked(x.0 == *cur)).collect(); self.chat.menu = Some(Menu::new(pos2(q.left(), q.top() - 28.0 * items.len() as f32 - 12.0), items)); } }
        let sb = Rect::from_min_size(pos2(b.right() - 7.0 - 32.0, b.bottom() - 7.0 - 32.0), Vec2::splat(32.0)); p.text(pos2(sb.left() - 4.0, sb.center().y), Align2::RIGHT_CENTER, &hint, font(11.0), mu);
        let empty = self.chat.input.trim().is_empty() && self.chat.atts.is_empty(); let busy = self.chat.chat.busy; let on = busy || !empty; let e = put(sb, &mut |u| u.interact(sb, id.with("send"), if on { Sense::click() } else { Sense::hover() })); let k = if on { ctx.animate_bool_with_time(e.id, e.hovered(), 0.15) } else { 0.0 }; let q = sb.scale_from_center(if on && e.is_pointer_button_down_on() { 0.94 } else { 1.0 + 0.08 * k }); let a = if on { 1.0 } else { 0.4 };
        p.add(epaint::Shadow { offset: [0, 3], blur: 12, spread: 0, color: alpha(t.acc, 0.4 * a) }.as_shape(q, 16)); if busy { p.circle_filled(q.center(), q.width() / 2.0, t.err); p.rect_filled(Rect::from_center_size(q.center(), Vec2::splat(7.5)), 1.5, Color32::WHITE); } else { gradient(&p, q, [16.0; 4], alpha(mix(t.acc, t.panel, a), 1.0), mix(t.acc2, t.panel, a)); icon_at(&p, Rect::from_center_size(q.center(), Vec2::splat(16.0)), UP, alpha(Color32::WHITE, a)); }
        if e.on_hover_cursor(if on { CursorIcon::PointingHand } else { CursorIcon::Default }).on_hover_text(if busy { "Stop (Esc)" } else { "Send (Enter)" }).clicked() { if busy && empty { self.chat.chat.interrupt(); } else { let s = self.chat.input.clone(); self.submit(&s, true); } }
        self.pop_list(ui, b, &t);
        b.top() - 0.5
    }
    fn edit_field(&mut self, ui: &mut Ui, r: Rect, id: Id, cx: &ClaudeCx, blocked: bool, hint: &str, job: &dyn Fn(&str, Color32, f32) -> LayoutJob) {
        let ctx = ui.ctx().clone(); let t = th(&ctx); if std::mem::take(&mut self.want_focus) && !blocked && !self.chat.hist.open { ctx.memory_mut(|m| m.request_focus(id)); }
        let has = ctx.memory(|m| m.has_focus(id)) && !blocked; let now = ctx.input(|i| i.time); if has != self.chat.input_focus { self.chat.input_focus = has; self.chat.blur_at = now; } if !has && self.chat.pop.is_some() { if now - self.chat.blur_at > 0.12 { self.chat.pop = None; } else { ctx.request_repaint_after_secs(0.13); } }
        if has {
            let (mut send, mut paste) = (false, None); let mut pic = None; let mut files = false; let c = &mut self.chat;
            ctx.input_mut(|i| {
                for e in &i.events { match e { Event::Ime(ImeEvent::Preedit { text, .. }) => c.composing = !text.is_empty(), Event::Ime(ImeEvent::Commit(_)) => c.composing = false, Event::Key { key: Key::V, pressed: true, .. } => c.v_down = true, Event::Paste(_) => c.v_down = true, Event::PasteImage(p) => { c.v_down = true; pic = Some(p.clone()); } Event::Key { key: Key::V, pressed: false, .. } => { files |= !c.v_down; c.v_down = false; } _ => {} } }
                // a long text becomes an attachment instead of filling the box
                i.events.retain(|e| if let Event::Paste(s) = e && (s.chars().count() > 4000 || s.split('\n').count() > 60) { paste = Some(s.clone()); false } else { true });
                let shift = i.modifiers.shift; let mut key = |k: Key| !shift && i.consume_key(Modifiers::NONE, k);
                if !c.composing { if let Some(p) = &mut c.pop { let n = p.items.len(); if key(Key::ArrowDown) { p.i = (p.i + 1) % n; p.scroll = true; } if key(Key::ArrowUp) { p.i = (p.i + n - 1) % n; p.scroll = true; } let k = p.i; if p.items[k].ins.is_some() && (key(Key::Enter) || key(Key::Tab)) { c.take_pop(k); } else if key(Key::Escape) { c.pop = None; } }
                    if key(Key::Escape) && c.chat.busy { c.chat.interrupt(); } if key(Key::Enter) { send = true; } }
            });
            if let Some(s) = paste { c.atts.push(Attachment::text(format!("Pasted text ({} lines)", s.split('\n').count()), s.replace("\r\n", "\n"))); }
            if let Some(p) = pic { self.jobs.spawn(move || Msg::Files(vec![("image.png".into(), png(&p))])); }
            if files { self.jobs.spawn(|| Msg::ClipFiles(arboard::Clipboard::new().and_then(|mut c| c.get().file_list()).unwrap_or_default())); }
            if send { let s = self.chat.input.clone(); self.submit(&s, true); }
        }
        if let Some(c) = self.chat.caret_to.take() { let mut s = TextEditState::load(&ctx, id).unwrap_or_default(); s.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(c)))); s.store(&ctx, id); ctx.memory_mut(|m| m.request_focus(id)); }
        let mut c = ui.new_child(UiBuilder::new().max_rect(r).id_salt("edit")); c.set_clip_rect(r.intersect(ui.clip_rect())); let mut lay = |ui: &Ui, s: &dyn TextBuffer, w: f32| ui.fonts_mut(|f| f.layout_job(job(s.as_str(), t.ink, w)));
        let o = ScrollArea::vertical().id_salt("inp").auto_shrink(false).max_height(r.height()).show(&mut c, |ui| TextEdit::multiline(&mut self.chat.input).id(id).hint_text(hint_rich(hint, &t)).font(font(13.5)).frame(Frame::NONE.inner_margin(Margin { left: 12, right: 12, top: 10, bottom: 4 })).margin(Margin { left: 12, right: 12, top: 10, bottom: 4 }).desired_width(r.width()).desired_rows(1).min_size(vec2(0.0, r.height())).return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)).event_filter(EventFilter { tab: self.chat.pop.is_some(), horizontal_arrows: true, vertical_arrows: true, escape: true }).layouter(&mut lay).show(ui)).inner;
        let ch = o.response.response.changed(); if ch { let caret = o.cursor_range.map_or(0, |c| c.primary.index.0); self.chat.update_pop(caret, cx); ctx.request_repaint(); }
    }
    fn pop_list(&mut self, ui: &mut Ui, b: Rect, t: &Theme) {
        let Some(pop) = &mut self.chat.pop else { return }; let ctx = ui.ctx().clone(); let w = b.width() - 2.0; let hs: Vec<(Arc<Galley>, f32)> = pop.items.iter().map(|x| { let mut j = LayoutJob::simple(x.label.clone(), mono_w(12.0, 500), if x.ins.is_some() { t.ink } else { alpha(t.ink, 0.6) }, w - 28.0); j.wrap.break_anywhere = false; let g = ctx.fonts_mut(|f| f.layout_job(j)); let h = 12.0 + g.size().y + if x.desc.is_empty() { 0.0 } else { 18.0 }; (g, h) }).collect(); let total: f32 = hs.iter().map(|x| x.1).sum(); let h = (total + 10.0).min(260.0);
        let r = Rect::from_min_size(pos2(b.left() + 1.0, b.top() - 6.0 - h), vec2(w, h)); let lay = LayerId::new(Order::Foreground, self.chat.id.with("pop")); let mut ui = ui.new_child(UiBuilder::new().layer_id(lay).max_rect(r.shrink(5.0)).id_salt("pop")); ui.set_clip_rect(ctx.content_rect()); ui.interact(r, self.chat.id.with("popbg"), Sense::click_and_drag()); let p = ui.painter().clone(); p.add(t.shadow(t.sh2).as_shape(r, 12)); p.rect(r, 12, t.panel, Stroke::new(1.0, t.line2), StrokeKind::Inside);
        let sc = std::mem::take(&mut pop.scroll); let mut take = None; ui.spacing_mut().item_spacing.y = 0.0; ui.set_clip_rect(r.shrink(5.0));
        ScrollArea::vertical().auto_shrink(false).show(&mut ui, |ui| for (i, (g, h)) in hs.into_iter().enumerate() { let x = &pop.items[i]; let (q, e) = ui.allocate_exact_size(vec2(ui.available_width(), h), if x.ins.is_some() { Sense::click() } else { Sense::hover() }); if i == pop.i { ui.painter().rect_filled(q, 8, t.sel); if sc { ui.scroll_to_rect(q, None); } } let gy = g.size().y; ui.painter().galley(q.min + vec2(9.0, 6.0), g, t.ink); if !x.desc.is_empty() { let d = elided(ui.painter(), &x.desc, font(11.5), t.mut_(), q.width() - 18.0); ui.painter().galley(q.min + vec2(9.0, 8.0 + gy), d, t.mut_()); }
            if x.ins.is_some() { if e.is_pointer_button_down_on() { take = Some(i); } e.on_hover_cursor(CursorIcon::PointingHand); } });
        if let Some(i) = take { self.chat.take_pop(i); ctx.request_repaint(); }
    }
    /// Decodes the pictures that were drawn as empty boxes, on a thread.
    fn load_thumbs(&mut self, ctx: &Context) {
        let l = &mut self.chat.list; for it in &self.chat.chat.items { if let Body::User { atts, .. } = &it.body { for a in atts { if let AttKind::Image { data, .. } = &a.kind { let k = Arc::as_ptr(data) as usize; if !l.thumbs.contains_key(&k) { l.want.push((k, data.clone())); } } } } }
        for (k, d) in std::mem::take(&mut l.want) { if l.thumbs.contains_key(&k) { continue; } l.thumbs.insert(k, None); let c = ctx.clone(); self.jobs.spawn(move || Msg::Thumb(k, thumb(&d).map(|i| c.load_texture("claude-att", i, TextureOptions::LINEAR)))); }
    }
    pub(crate) fn thumb(&mut self, k: usize, t: Option<TextureHandle>) { self.chat.list.thumbs.insert(k, t); }
}
fn hint_rich(s: &str, t: &Theme) -> RichText { RichText::new(s).font(font(13.5)).color(alpha(t.mut_(), 0.75)).line_height(Some(20.25)) }
fn stats(tokens: u64, limit: Option<f64>) -> String { let mut v = vec![]; if tokens > 0 { v.push(if tokens >= 1000 { format!("{}k context", (tokens as f64 / 1000.0).round()) } else { format!("{tokens} context") }); } if let Some(l) = limit { v.push(format!("5h limit {}%", (l * 100.0).round())); } v.join(" · ") }
/// At most 224 px high, twice the size it is shown at.
fn thumb(b: &[u8]) -> Option<ColorImage> { let (w, h) = imgsize(b)?; if w as u64 * h as u64 > 100_000_000 { return None; } let i = image::load_from_memory(b).ok()?.thumbnail(1024, 224).to_rgba8(); Some(ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i)) }
fn png(c: &ColorImage) -> Result<Vec<u8>, String> { let mut o = std::io::Cursor::new(vec![]); let b: Vec<u8> = c.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect(); image::RgbaImage::from_raw(c.resolution()[0] as u32, c.resolution()[1] as u32, b).ok_or("empty picture")?.write_to(&mut o, image::ImageFormat::Png).map_err(|e| e.to_string())?; Ok(o.into_inner()) }
/// A chat in a list: title and age.
fn row(ui: &mut Ui, r: Rect, id: Id, s: &str, right: &str, c: Color32, on: bool, t: &Theme) -> bool {
    let e = ui.interact(r, id, Sense::click()); let p = ui.painter(); if on { p.rect_filled(r, 9, t.sel); } else if e.hovered() { p.rect_filled(r, 9, t.hov); } let a = p.layout_no_wrap(right.into(), font(11.0), t.mut_()); let aw = a.size().x; p.galley(pos2(r.right() - 9.0 - aw, r.center().y - a.size().y / 2.0), a, t.mut_());
    let g = elided(p, s, if s.starts_with("+ New") { font_w(12.5, 600) } else { font(12.5) }, c, r.width() - 26.0 - aw); p.galley(pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, c); e.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
enum CardAct { Perm(PermAnswer), Plan(PlanAnswer), Skip, Answer(Vec<(String, String)>) }
/// Buttons of a permission or plan card, options of a question. Returns the height.
fn card_foot(ui: &mut Ui, it: &Item, r: Rect, answers: &mut HashMap<String, Vec<(Vec<bool>, String)>>, focus: &mut Option<String>, act: &mut Option<(String, CardAct)>) -> f32 {
    let Body::Card(c) = &it.body else { return 0.0 }; let t = th(ui.ctx()); let done = c.done.is_some(); let mut y = r.top();
    if let CardKind::Question { input } = &c.kind {
        let qs = input["questions"].as_array().cloned().unwrap_or_default(); let st = answers.entry(c.rid.clone()).or_insert_with(|| qs.iter().map(|q| (vec![false; q["options"].as_array().map_or(0, Vec::len)], String::new())).collect()); let w = r.width() - 22.0; let x = r.left() + 11.0;
        for (i, q) in qs.iter().enumerate() {
            let mut j = LayoutJob::default(); j.wrap.max_width = w; let hd = q["header"].as_str().unwrap_or(""); if !hd.is_empty() { j.append(&hd.to_uppercase(), 0.0, TextFormat { font_id: font_w(10.5, 600), color: t.acc, extra_letter_spacing: 0.5, line_height: Some(18.75), valign: Align::Center, ..Default::default() }); } j.append(q["question"].as_str().unwrap_or(""), if hd.is_empty() { 0.0 } else { 6.0 }, TextFormat { font_id: font_w(12.5, 600), color: t.ink, line_height: Some(18.75), ..Default::default() }); let g = ui.painter().layout_job(j); let h = g.size().y; ui.painter().galley(pos2(x, y), g, t.ink); y += h + 6.0;
            for (k, o) in q["options"].as_array().into_iter().flatten().enumerate() { let wrap = |s: &str, f: FontId, c: Color32| ui.painter().layout(s.into(), f, c, w - 22.0); let dim = if done { 0.65 } else { 1.0 }; let a = wrap(o["label"].as_str().unwrap_or(""), font_w(12.5, 700), alpha(t.ink, dim)); let d = o["description"].as_str().filter(|d| !d.is_empty()).map(|d| wrap(d, font(11.5), alpha(t.mut_(), dim))); let h = 16.0 + a.size().y + d.as_ref().map_or(0.0, |d| d.size().y + 3.0); let q2 = Rect::from_min_size(pos2(x, y), vec2(w, h)); let e = ui.interact(q2, ui.scope_id().with((i, k)), if done { Sense::hover() } else { Sense::click() }); let on = st[i].0[k];
                ui.painter().rect(q2, 9, if on { mix(t.acc, t.raise, 0.14) } else { t.raise }, Stroke::new(1.0, if on { t.acc } else if e.hovered() && !done { mix(t.acc, t.line, 0.5) } else { t.line }), StrokeKind::Inside); let ah = a.size().y; ui.painter().galley(q2.min + vec2(11.0, 8.0), a, t.ink); if let Some(d) = d { ui.painter().galley(q2.min + vec2(11.0, 11.0 + ah), d, t.mut_()); }
                if !done && e.on_hover_cursor(CursorIcon::PointingHand).clicked() { if !q["multiSelect"].as_bool().unwrap_or(false) { for (n, v) in st[i].0.iter_mut().enumerate() { if n != k { *v = false; } } } st[i].0[k] = !on; } y += h + 4.0; }
            if !done { let q2 = Rect::from_min_size(pos2(x, y), vec2(w, 32.0)); ui.painter().rect(q2, 9, t.field, Stroke::new(1.0, t.line), StrokeKind::Inside); ui.put(q2.shrink2(vec2(11.0, 6.0)), TextEdit::singleline(&mut st[i].1).id(ui.scope_id().with(("other", i))).font(font(12.5)).hint_text("Other answer…").frame(Frame::NONE).margin(Margin::ZERO).desired_width(w - 22.0).align(Align2::LEFT_CENTER)); y += 32.0; } else { y -= 4.0; } y += 8.0;
        }
        if done { return y - r.top(); }
    }
    ui.painter().hline(r.x_range(), y + 0.5, Stroke::new(1.0, t.line)); y += 9.0;
    let labels: Vec<(String, u8)> = match &c.kind { CardKind::Permission { suggestions, .. } => { let mut v = vec![("Allow".to_string(), 0)]; if !suggestions.is_empty() { v.push((rc_term::chat::suggestion_text(suggestions), 1)); } v.push(("Deny".into(), 2)); v } CardKind::Question { .. } => vec![("Send answer".into(), 0), ("Skip".into(), 2)], CardKind::Plan { .. } => vec![("Start — edit automatically".into(), 0), ("Start — ask before edits".into(), 1), ("Keep planning".into(), 2)] };
    let mut x = r.left() + 11.0; let mut hit = None;
    for (n, (s, k)) in labels.iter().enumerate() { let bw = ui.painter().layout_no_wrap(s.clone(), if *k == 0 { font_w(12.0, 600) } else { font(12.0) }, t.ink).size().x + 24.0; if x > r.left() + 11.0 && x + bw > r.right() - 11.0 { x = r.left() + 11.0; y += 34.0; } let q = Rect::from_min_size(pos2(x, y), vec2(bw.min(r.width() - 22.0), 28.0)); x += bw + 6.0;
        let b = match k { 0 => Btn::primary(s), 1 => Btn::new(s), _ => Btn::ghost(s) }.height(28.0).font_size(12.0); let e = ui.scope_builder(UiBuilder::new().id_salt(("b", n)).max_rect(q), |ui| b.show(ui)).inner; if n == 0 && focus.as_deref() == Some(&c.rid) { *focus = None; if matches!(c.kind, CardKind::Permission { .. }) { e.request_focus(); } } if e.clicked() { hit = Some(*k); } }
    if let Some(k) = hit { let a = match (&c.kind, k) { (CardKind::Permission { .. }, 0) => CardAct::Perm(PermAnswer::Allow), (CardKind::Permission { .. }, 1) => CardAct::Perm(PermAnswer::Always), (CardKind::Permission { .. }, _) => CardAct::Perm(PermAnswer::Deny), (CardKind::Plan { .. }, 0) => CardAct::Plan(PlanAnswer::Auto), (CardKind::Plan { .. }, 1) => CardAct::Plan(PlanAnswer::Ask), (CardKind::Plan { .. }, _) => CardAct::Plan(PlanAnswer::KeepPlanning),
        (CardKind::Question { input }, 0) => CardAct::Answer(input["questions"].as_array().into_iter().flatten().zip(answers.get(&c.rid).into_iter().flatten()).filter_map(|(q, (on, other))| { let mut v: Vec<&str> = q["options"].as_array().into_iter().flatten().zip(on).filter(|x| *x.1).filter_map(|x| x.0["label"].as_str()).collect(); let o = other.trim(); if !o.is_empty() { v.push(o); } (!v.is_empty()).then(|| (q["question"].as_str().unwrap_or("").to_string(), v.join(", "))) }).collect()), (CardKind::Question { .. }, _) => CardAct::Skip };
        *act = Some((c.rid.clone(), a)); }
    y + 28.0 + 10.0 - r.top()
}
