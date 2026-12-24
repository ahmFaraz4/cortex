//! The Claude panel: header, terminal tabs, and the chat ([`crate::chatui`]).
use crate::{chatui::ChatUi, view::{TermView, ViewEvent}};
use egui::*;
use rc_core::{Jobs, Settings, Waker};
use rc_term::{chat::{ChatEvent, FixInfo, Model}, names::{short_name, Tracker}, sessions::{self, Session}, SpawnOpts, TermEvent, Terminal};
use rc_ui::{alpha, elided, font, font_w, icon_btn_sized, icons, mono_w, rgb, th, Btn, menu::MenuResult, Menu, MenuItem};
use serde_json::Value;
use std::{ffi::OsStr, path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};

pub const CLAUDE_A: Color32 = Color32::from_rgb(0xd9, 0x77, 0x57); pub const CLAUDE_B: Color32 = Color32::from_rgb(0xe8, 0xa0, 0x7e);

#[derive(Clone, Copy)]
pub struct ProjectCx<'a> { pub dir: &'a Path, pub name: &'a str, /// main document, relative
    pub main: &'a str }
/// What the panel needs to know in this frame.
#[derive(Clone, Copy)]
pub struct ClaudeCx<'a> {
    pub settings: &'a Settings, pub project: Option<ProjectCx<'a>>, /// open file (relative) and the caret line, from 1; `None` for pictures
    pub file: Option<&'a str>, pub line: Option<usize>, pub build_dir: &'a str, /// all project files, relative; only called when the "@" list opens
    pub files: &'a dyn Fn() -> Vec<String>, /// PATH including the TeX folders
    pub path_env: Option<&'a OsStr>, /// a menu or dialog of the app lies above: keys are not for the panel
    pub blocked: bool, /// where the mouse is while files are dragged over the window (Explorer or file tree)
    pub drop_at: Option<Pos2>,
}
/// A setting the user changed in the panel. Apply it with [`Setting::apply`] and save.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting { Mode(String), Model(String), Effort(String), Models(Vec<Model>) }
impl Setting {
    pub fn apply(&self, s: &mut Settings) { match self {
        Setting::Mode(m) => s.cp_mode = m.clone(), Setting::Model(m) => s.cp_model = Some(m.clone()), Setting::Effort(e) => s.cp_effort = Some(e.clone()).filter(|e| !e.is_empty()),
        Setting::Models(l) => s.cp_models = Value::Array(l.iter().map(|m| serde_json::json!({"value": m.value, "displayName": m.name, "description": m.description})).collect()),
    } }
}
#[derive(Clone, Debug)]
pub enum ClaudeAction {
    Toast(String), /// ✕: close the panel (as Ctrl+J)
    Hide, /// the handle in the header is being dragged: start moving the pane on `drag_started()`
    Grip(Response), Setting(Setting), /// collect the first compile error and call [`ClaudePanel::fix`], or toast "No compile error to fix"
    Fix, /// show the native dialog for several files, then call [`ClaudePanel::attach`]
    AttachDialog, /// Claude changed files or ran a command (`edit` = false): check the disk now; if `edit` or something changed, refresh the tree and compile 700 ms later
    Touched { edit: bool },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Claude, Shell }
struct Tab { key: u64, kind: Kind, name: String, view: TermView, /// text for a fresh Claude tab: sent when the program runs and this long has passed
    send: Option<(String, Instant)>, /// when it was opened
    born: Instant, looked: Instant, /// its Claude Code was seen running
    ran: bool }
#[derive(Clone, Debug)]
struct NewTab { kind: Kind, name: String, resume: Option<String>, focus: bool, send: Option<String> }
#[derive(Clone, Debug, PartialEq)]
enum MenuAct { New(Kind), Resume(String, String), Copy(String), Attach, Fix, NewHere, Switch, Hide }
pub(crate) enum Msg { Cli(Option<PathBuf>, After), Online(bool), Sessions(PathBuf, Vec<Session>), Transcript(PathBuf, String, String, Vec<Value>), Files(Vec<(String, Result<Vec<u8>, String>)>), ClipFiles(Vec<PathBuf>), Thumb(usize, Option<TextureHandle>) }
/// What to do when the program was found (or not).
#[derive(Clone, Debug)]
pub(crate) enum After { None, Tabs, Send(String, bool), Open(String, String) }
enum Todo { Fix(Box<FixInfo>), Attach(Vec<String>) }
#[derive(Clone, Copy, PartialEq)]
enum Note { None, NoProject, Missing, Offline }

static UID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
type Finder = Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>;
/// One per project tab. Call [`Self::ui`] while the panel is visible and [`Self::poll`] in all other frames.
/// Nothing is started before the first `ui`.
pub struct ClaudePanel {
    pub(crate) jobs: Jobs<Msg>, find: Finder, online: Arc<dyn Fn() -> bool + Send + Sync>, pub(crate) cli: Option<PathBuf>, dir: Option<PathBuf>,
    tabs: Vec<Tab>, act: Option<u64>, seq: u64, starting: Vec<NewTab>, opened: bool, term_mode: bool, note: Note, pub(crate) want_focus: bool,
    menu: Option<Menu<MenuAct>>, add_at: Option<Pos2>, rename: Option<(u64, String, bool)>, tabs_x: f32, show_tab: bool, todo: Vec<Todo>, size: Option<(u16, u16)>, has_focus: bool, sel: Option<String>,
    pub(crate) sessions: Option<Vec<Session>>, pub chat: ChatUi, env: Option<std::ffi::OsString>, uid: u64, pname: String, pub(crate) toast: Option<String>,
}
impl Tab {
    /// Its Claude Code has not been seen yet; after 20 s it will not come any more.
    fn starting(&self) -> bool { !self.ran && self.born.elapsed() < Duration::from_secs(20) && (!self.view.term.is_started() || self.view.term.is_running()) }
}
impl ClaudePanel {
    pub fn new(waker: Waker) -> Self {
        ClaudePanel { jobs: Jobs::new(waker.clone()), find: Arc::new(rc_term::cli::find), online: Arc::new(rc_term::cli::online), cli: None, dir: None, tabs: vec![], act: None, seq: 0, starting: vec![], opened: false, term_mode: true, note: Note::None, want_focus: false,
            menu: None, add_at: None, rename: None, tabs_x: 0.0, show_tab: false, todo: vec![], size: None, has_focus: false, sel: None, sessions: None, chat: ChatUi::new(waker), env: None, uid: UID.fetch_add(1, std::sync::atomic::Ordering::Relaxed), pname: String::new(), toast: None }
    }
    /// For tests: uses this program instead of searching for Claude Code, and this answer instead of asking the network.
    pub fn with_cli(mut self, cli: Option<PathBuf>, online: bool) -> Self { self.find = Arc::new(move || cli.clone()); self.online = Arc::new(move || online); self }

    /// Moves the keyboard focus to the terminal or the input box in the next frame.
    pub fn focus(&mut self) { self.want_focus = true; }
    /// Ends all terminals and the chat with everything they started: when the project is closed.
    pub fn stop_all(&mut self) { self.tabs.clear(); self.starting.clear(); self.act = None; self.opened = false; self.note = Note::None; self.chat.reset(); self.dir = None; self.sessions = None; }
    /// Sends a compile error to Claude. The panel must be (or become) visible.
    pub fn fix(&mut self, f: FixInfo) { self.todo.push(Todo::Fix(Box::new(f))); }
    /// Files dropped on the panel, or chosen for [`ClaudeAction::AttachDialog`]: absolute paths, or project files relative to the project.
    pub fn attach(&mut self, paths: Vec<String>) { self.todo.push(Todo::Attach(paths)); self.want_focus = true; }
    /// Is this key kept by the focused terminal, so that it must not trigger a shortcut of the app? True also for Ctrl+C, X and V.
    pub fn takes_key(&self, m: Modifiers, k: Key) -> bool { self.has_focus && self.term_mode && crate::keys::takes(k, m) }
    /// Is something running that ends with the project (a chat turn or a terminal)?
    pub fn is_busy(&self) -> bool { self.chat.chat.busy }
    pub fn in_terminal(&self) -> bool { self.term_mode }
    pub fn set_terminal(&mut self, on: bool) { if self.term_mode != on { self.term_mode = on; self.opened = false; self.want_focus = true; } }
    /// Tab names and which one is active (tests).
    pub fn tab_names(&self) -> Vec<(String, Kind, bool)> { self.tabs.iter().map(|t| (t.name.clone(), t.kind, Some(t.key) == self.act)).collect() }
    /// Earlier chats known for this project (tests).
    pub fn session_count(&self) -> usize { self.sessions.as_ref().map_or(0, Vec::len) }
    /// The active terminal.
    pub fn view(&mut self) -> Option<&mut TermView> { let a = self.act; self.tabs.iter_mut().find(|t| Some(t.key) == a).map(|t| &mut t.view) }

    /// Work that also goes on while the panel is hidden. `ui` includes it.
    pub fn poll(&mut self, ctx: &Context) -> Vec<ClaudeAction> {
        let mut out: Vec<ClaudeAction> = self.toast.take().map(ClaudeAction::Toast).into_iter().collect();
        for t in &mut self.tabs {
            for e in t.view.term.poll() { if let TermEvent::Clipboard(s) = e { ctx.copy_text(s); } }
            if t.kind == Kind::Claude && t.starting() && t.looked.elapsed() > Duration::from_millis(250) { t.looked = Instant::now(); t.ran = t.view.term.program_runs(); }
            let Some((_, at)) = &t.send else { continue }; let now = Instant::now(); let left = at.saturating_duration_since(now);
            // the text holds lines of the project: it must never reach a shell, which would run them
            if left.is_zero() && t.view.term.program_runs() { let (s, _) = t.send.take().unwrap(); t.view.paste(&s, true, &mut vec![]); }
            else if now.saturating_duration_since(*at) > Duration::from_secs(20) { t.send = None; out.push(ClaudeAction::Toast("Claude Code did not start — the error was not sent".into())); }
            else { ctx.request_repaint_after(left.max(Duration::from_millis(200))); }
        }
        for m in self.jobs.poll() { self.message(m, &mut out); }
        for e in self.chat.chat.poll() { out.push(match e { ChatEvent::Toast(t) => ClaudeAction::Toast(t), ChatEvent::Touched { edit, .. } => ClaudeAction::Touched { edit }, ChatEvent::Mode(m) => ClaudeAction::Setting(Setting::Mode(m)), ChatEvent::Models(m) => ClaudeAction::Setting(Setting::Models(m)), ChatEvent::TurnDone => { self.load_sessions(); continue } }); }
        if let Some(d) = self.chat.chat.next_deadline() { ctx.request_repaint_after(d + Duration::from_millis(2)); }
        out
    }
    fn message(&mut self, m: Msg, out: &mut Vec<ClaudeAction>) {
        match m {
            Msg::Cli(cli, after) => {
                self.cli = cli; self.note = if self.cli.is_none() { Note::Missing } else if self.note == Note::Offline { Note::Offline } else { Note::None };
                if self.cli.is_some() { let f = self.online.clone(); self.jobs.spawn(move || Msg::Online(f())); }
                match after {
                    After::None => {} After::Tabs => { let l = std::mem::take(&mut self.starting); for n in l { self.start(n); } }
                    After::Send(t, typed) => if self.cli.is_some() { self.chat.queue.push((t, typed)); },
                    After::Open(id, title) => if self.cli.is_some() && let Some(d) = self.dir.clone() { self.jobs.spawn(move || { let m = sessions::transcript(&d, &id); Msg::Transcript(d, id, title, m) }); },
                }
            }
            Msg::Online(on) => if self.note != Note::Missing { self.note = if on { Note::None } else { Note::Offline }; },
            Msg::Sessions(d, l) => if self.dir.as_ref() == Some(&d) { self.sessions = Some(l); if let Some(p) = self.add_at.take() { self.menu = Some(Menu::new(p, self.add_menu())); } },
            Msg::Transcript(d, id, title, m) => if self.dir.as_ref() == Some(&d) { if self.chat.chat.busy { out.push(ClaudeAction::Toast("Claude is still working — stop it first".into())); } else { self.chat.open(&id, &title, &m); self.want_focus = true; } },
            Msg::Files(l) => for (n, r) in l { match r { Ok(b) => if let Some(e) = self.chat.attach_bytes(&n, b) { out.push(ClaudeAction::Toast(e)); }, Err(e) => out.push(ClaudeAction::Toast(format!("{n}: {e}"))) } },
            Msg::Thumb(k, t) => self.thumb(k, t),
            Msg::ClipFiles(l) => if !l.is_empty() { self.read_files(l); },
        }
    }
    pub(crate) fn dir(&self) -> Option<&Path> { self.dir.as_deref() }
    pub(crate) fn uid(&self) -> u64 { self.uid }
    pub(crate) fn read_files(&self, l: Vec<PathBuf>) { self.jobs.spawn(move || Msg::Files(l.into_iter().map(|p| (p.file_name().map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned()), read_limited(&p))).collect())); }
    pub(crate) fn find_cli(&self, again: bool, after: After) { let (f, c) = (self.find.clone(), self.cli.clone().filter(|_| !again)); self.jobs.spawn(move || Msg::Cli(c.or_else(|| f()), after)); }
    pub(crate) fn load_sessions(&self) { if let Some(d) = self.dir.clone() { self.jobs.spawn(move || { let l = sessions::list(&d); Msg::Sessions(d, l) }); } }

    /// Opens a tab, as the "+" menu does. `resume` = id of an earlier chat.
    pub fn new_tab(&mut self, kind: Kind, name: &str, resume: Option<String>) { self.add(NewTab { kind, name: name.into(), resume, focus: true, send: None }); }
    fn add(&mut self, n: NewTab) {
        if self.dir.is_none() { self.note = Note::NoProject; return; }
        if n.kind == Kind::Shell { return self.start(n); }
        self.starting.push(n); if self.starting.len() == 1 { self.find_cli(false, After::Tabs); }
    }
    fn start(&mut self, n: NewTab) {
        let Some(dir) = self.dir.clone() else { return }; let (cols, rows) = self.size.unwrap_or((100, 30));
        let kind = if n.kind == Kind::Claude && self.cli.is_none() { Kind::Shell } else { n.kind };
        let send = n.send.filter(|_| kind == Kind::Claude);                                     // never into a shell
        let mut o = match (&self.cli, kind) { (Some(c), Kind::Claude) => SpawnOpts::claude(c, n.resume.as_deref(), &dir), _ => SpawnOpts::shell(&dir) }.size(cols, rows);
        if let Some(p) = &self.env { o = o.env("PATH", p); }
        let name = if !n.name.is_empty() { n.name.clone() } else if kind == Kind::Claude { "New chat".into() } else {
            let base = format!("cmd · {}", if self.pname.is_empty() { "terminal" } else { &self.pname }); let mut s = base.clone(); let mut i = 1; while self.tabs.iter().any(|t| t.name == s) { i += 1; s = format!("{base} {i}"); } s };
        self.seq += 1; let mut view = TermView::new(Terminal::spawn(o, self.jobs.waker().clone()), kind == Kind::Claude); if !n.name.is_empty() { view.tracker = None; }
        self.tabs.push(Tab { key: self.seq, kind, name, view, send: send.map(|s| (s, Instant::now() + Duration::from_millis(1200))), born: Instant::now(), looked: Instant::now(), ran: false });
        self.act = Some(self.seq); self.show_tab = true; if n.focus { self.want_focus = true; }
    }
    fn close(&mut self, key: u64) {
        let Some(i) = self.tabs.iter().position(|t| t.key == key) else { return }; self.tabs.remove(i);
        if self.act == Some(key) { self.act = self.tabs.get(i.min(self.tabs.len().saturating_sub(1))).map(|t| t.key); self.want_focus = self.act.is_some(); self.show_tab = true; }
    }
    /// The active Claude tab, else the first Claude tab.
    fn claude_tab(&mut self) -> Option<&mut Tab> { let a = self.act; let i = self.tabs.iter().position(|t| Some(t.key) == a && t.kind == Kind::Claude).or_else(|| self.tabs.iter().position(|t| t.kind == Kind::Claude))?; self.tabs.get_mut(i) }
    fn add_menu(&self) -> Vec<MenuItem<MenuAct>> {
        let l = self.sessions.as_deref().unwrap_or(&[]); let mut sub: Vec<_> = l.iter().take(12).map(|s| { let t = if s.title.chars().count() > 60 { s.title.chars().take(58).chain(['…']).collect() } else { s.title.clone() }; MenuItem::new(format!("{t}   · {}", sessions::ago(s.mtime)), MenuAct::Resume(s.id.clone(), s.title.clone())) }).collect();
        if sub.is_empty() { sub.push(MenuItem::new("No earlier chats", MenuAct::Hide).enabled(false)); }
        vec![MenuItem::new("New Claude Code chat", MenuAct::New(Kind::Claude)), MenuItem::sub("Continue a Claude Code chat", sub), MenuItem::Sep, MenuItem::new(if cfg!(windows) { "New terminal (cmd)" } else { "New terminal (shell)" }, MenuAct::New(Kind::Shell))]
    }
    fn new_here(&mut self) { if self.term_mode { self.new_tab(Kind::Claude, "", None); } else { self.new_chat(); } }
    pub(crate) fn new_chat(&mut self) { self.chat.reset(); self.want_focus = true; self.find_cli(true, After::None); self.load_sessions(); }

    fn todo(&mut self, cx: &ClaudeCx, out: &mut Vec<ClaudeAction>) {
        for t in std::mem::take(&mut self.todo) { match t {
            Todo::Fix(f) if self.term_mode => {
                let p = f.prompt(); if self.dir.is_none() { continue; }
                // a tab whose Claude has ended shows a shell: then a new tab
                if let Some(t) = self.claude_tab().filter(|t| t.starting() || t.view.term.program_runs()) { t.view.tracker = t.view.tracker.take().and_then(|_| { if t.name == "New chat" { t.name = "Fix compile error".into(); } None::<Tracker> });
                    // a tab that is just starting gets the text when Claude Code is ready
                    if t.send.is_none() && t.view.term.program_runs() { t.view.paste(&p, true, &mut vec![]); } else { t.send = Some((p, Instant::now() + Duration::from_millis(1200))); } let k = t.key; self.act = Some(k); self.want_focus = true; self.show_tab = true; }
                else if let Some(n) = self.starting.iter_mut().find(|n| n.kind == Kind::Claude) { n.send = Some(p); n.name = "Fix compile error".into(); n.focus = true; }
                else { self.add(NewTab { kind: Kind::Claude, name: "Fix compile error".into(), resume: None, focus: true, send: Some(p) }); }
            }
            Todo::Fix(f) => if self.chat.chat.busy { out.push(ClaudeAction::Toast("Claude is still working — try again when it is done".into())); } else { self.find_cli(false, After::Send(f.prompt(), false)); },
            Todo::Attach(l) if self.term_mode => {
                let l: Vec<String> = l.into_iter().map(|p| { let p = if cfg!(windows) { p.replace('/', "\\") } else { p }; if p.contains(char::is_whitespace) { format!("\"{p}\"") } else { p } }).collect();
                let act = self.act; let t = if self.tabs.iter().any(|t| t.kind == Kind::Claude) { self.claude_tab() } else { self.tabs.iter_mut().find(|t| Some(t.key) == act) };
                match t.filter(|t| t.view.term.is_running() && !l.is_empty()) { Some(t) => { let s = l.join(" ") + " "; t.view.paste(&s, false, &mut vec![]); } None => out.push(ClaudeAction::Toast("Open a Claude Code tab first, then drop the files again".into())) }
            }
            Todo::Attach(l) => { let d = cx.project.map(|p| p.dir.to_path_buf()).unwrap_or_default(); self.read_files(l.into_iter().map(|p| d.join(p)).collect()); }
        } }
    }

    /// Draws the panel into the whole available area.
    pub fn ui(&mut self, ui: &mut Ui, cx: &ClaudeCx) -> Vec<ClaudeAction> {
        let ctx = ui.ctx().clone(); let t = th(&ctx); let area = ui.available_rect_before_wrap(); ui.advance_cursor_after_rect(area);
        // another project in this view: its terminals and its chat end
        let dir = cx.project.map(|p| p.dir.to_path_buf()); if dir != self.dir { if self.dir.is_some() { let f = self.want_focus; let td = std::mem::take(&mut self.todo); self.stop_all(); self.want_focus = f; self.todo = td; } self.dir = dir; self.opened = false; }
        self.env = cx.path_env.map(Into::into); if let Some(p) = cx.project && self.pname != p.name { self.pname = p.name.into(); }
        let mut out = self.poll(&ctx);
        ui.painter().rect_filled(area, 0.0, t.side);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(area).id_salt("claude")); let ui = &mut ui; ui.set_clip_rect(ui.clip_rect().intersect(area)); ui.spacing_mut().item_spacing = Vec2::ZERO;
        let head = Rect::from_min_size(area.min, vec2(area.width(), 43.0)); self.header(ui, head, &mut out);
        let mut y = head.bottom(); if self.dir.is_none() { self.note = Note::NoProject; } else if self.note == Note::NoProject { self.note = Note::None; }
        if self.note != Note::None { y = self.note_box(ui, Rect::from_min_max(pos2(area.left(), y), area.max)); }
        let body = Rect::from_min_max(pos2(area.left(), y), area.max);
        let blocked = cx.blocked || self.menu.is_some() || self.rename.is_some(); self.has_focus = false; self.sel = None;
        if !self.opened && self.dir.is_some() { self.opened = true; if self.term_mode { if self.tabs.is_empty() && self.starting.is_empty() { self.add(NewTab { kind: Kind::Claude, name: String::new(), resume: None, focus: false, send: None }); } } else { self.find_cli(false, After::None); self.load_sessions(); } }
        self.todo(cx, &mut out);
        if self.term_mode { self.terminals(ui, body, blocked, &t); } else { self.chat_view(ui, body, area, cx, blocked, &mut out); }
        if ctx.input(|i| i.pointer.secondary_released()) && !blocked && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| body.contains(p) && ctx.layer_id_at(p) == Some(ui.layer_id())) {
            let sel = if self.term_mode { self.view().and_then(|v| v.selection()) } else { self.chat.selection() }; let p = ctx.input(|i| i.pointer.interact_pos()).unwrap_or_default();
            self.menu = Some(Menu::new(p, vec![MenuItem::new("Copy", MenuAct::Copy(sel.clone().unwrap_or_default())).enabled(sel.is_some()), MenuItem::Sep, MenuItem::new("Attach files…", MenuAct::Attach), MenuItem::new("Fix compile error with Claude", MenuAct::Fix), MenuItem::new("New chat", MenuAct::NewHere), MenuItem::new(if self.term_mode { "Back to the chat" } else { "Open Claude Code terminal" }, MenuAct::Switch), MenuItem::new("Hide panel", MenuAct::Hide)]));
        }
        if let Some(m) = &mut self.menu && let Some(r) = m.show(&ctx) { self.menu = None; self.want_focus |= self.term_mode; if let MenuResult::Chosen(a) = r { match a {
            MenuAct::New(k) => self.new_tab(k, "", None), MenuAct::Resume(id, title) => self.new_tab(Kind::Claude, &short_name(&title), Some(id)), MenuAct::Copy(s) => ctx.copy_text(s), MenuAct::Attach => out.push(ClaudeAction::AttachDialog), MenuAct::Fix => out.push(ClaudeAction::Fix),
            MenuAct::NewHere => self.new_here(), MenuAct::Switch => { let v = !self.term_mode; self.set_terminal(v); } MenuAct::Hide => out.push(ClaudeAction::Hide) } } ctx.request_repaint(); }
        self.rename_dialog(&ctx);
        if cx.drop_at.is_some_and(|p| area.contains(p)) { let r = area.shrink(8.0); let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("rc-claude-drop"))); p.rect_filled(r, 16, alpha(t.acc, 0.1)); dashed(&p, r, 16.0, Stroke::new(2.0, t.acc)); p.text(r.center(), Align2::CENTER_CENTER, "Drop to attach", font_w(13.5, 600), t.acc); }
        out
    }
    fn header(&mut self, ui: &mut Ui, r: Rect, out: &mut Vec<ClaudeAction>) {
        let t = th(ui.ctx()); let cy = r.top() + 9.0 + 14.0; let mut j = text::LayoutJob::default(); j.append("CLAUDE", 0.0, TextFormat { font_id: font_w(11.0, 700), color: Color32::PLACEHOLDER, extra_letter_spacing: 0.66, ..Default::default() }); let g = ui.painter().layout_job(j);
        let q = Rect::from_min_size(pos2(r.left() + 9.0, cy - 11.0), vec2(3.0 + 8.0 + 6.0 + 18.0 + 6.0 + g.size().x + 7.0, 22.0)); let grip = ui.interact(q, ui.scope_id().with("grip"), Sense::click_and_drag()); let hov = grip.hovered() || grip.dragged(); let c = if hov { t.ink } else { t.mut_() }; let p = ui.painter();
        if hov { p.rect_filled(q, 8, t.hov); } for y in 0..3 { for x in 0..2 { p.circle_filled(pos2(q.left() + 5.0 + 4.0 * x as f32, cy - 4.0 + 4.0 * y as f32), 1.2, alpha(c, 0.55)); } }
        logo(p, Rect::from_min_size(pos2(q.left() + 17.0, cy - 9.0), Vec2::splat(18.0)), 6.0); p.galley(pos2(q.left() + 41.0, cy - g.size().y / 2.0), g, c);
        if grip.drag_started() || grip.dragged() || grip.drag_stopped() { out.push(ClaudeAction::Grip(grip.clone())); } let cur = if grip.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab }; grip.on_hover_cursor(cur).on_hover_text("Drag to move the Claude panel");
        let mut b = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(q.right() + 4.0, cy - 14.0), pos2(r.right() - 8.0, cy + 14.0))).layout(Layout::right_to_left(Align::Center))); b.spacing_mut().item_spacing.x = 4.0;
        let (xr, x) = b.allocate_exact_size(Vec2::splat(28.0), Sense::click()); if x.hovered() { b.painter().rect_filled(xr, 8, t.hov); } b.painter().text(xr.center(), Align2::CENTER_CENTER, "✕", font(13.0), if x.hovered() { t.ink } else { t.mut_() });
        if x.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Hide (Ctrl+J)").clicked() { out.push(ClaudeAction::Hide); }
        if icon_btn_sized(&mut b, TERM_ICON, self.term_mode, "Switch between the Claude Code terminal and the chat", 16.0, 6.0).clicked() { let v = !self.term_mode; self.set_terminal(v); }
        if icon_btn_sized(&mut b, icons::PLUS, false, "New chat", 16.0, 6.0).clicked() { self.new_here(); }
        if !self.term_mode { let title = if self.chat.chat.title.is_empty() { "New chat".to_string() } else { self.chat.chat.title.clone() }; let g = elided(b.painter(), &title, font_w(12.0, 600), t.ink, (190.0f32 - 28.0).min(b.available_width() - 28.0).max(20.0));
            let (q, resp) = b.allocate_exact_size(vec2(g.size().x + 28.0, 24.0), Sense::click()); if resp.hovered() { b.painter().rect_filled(q, 8, t.hov); } b.painter().galley(pos2(q.left() + 6.0, q.center().y - g.size().y / 2.0), g, t.ink); rc_ui::icon_at(b.painter(), Rect::from_center_size(pos2(q.right() - 12.5, q.center().y), Vec2::splat(13.0)), icons::CHEVRON_DOWN, t.mut_());
            let tip = if self.chat.chat.title.is_empty() { String::new() } else { title + "\n\n" } + "Chat history — continue an earlier chat"; if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked() && self.dir.is_some() { self.chat.toggle_history(); self.load_sessions(); } }
    }
    fn note_box(&mut self, ui: &mut Ui, r: Rect) -> f32 {
        let t = th(ui.ctx()); let f = |w| TextFormat { font_id: font_w(12.5, w), color: t.ink, line_height: Some(20.0), ..Default::default() }; let mut j = text::LayoutJob::default(); j.wrap.max_width = r.width() - 44.0; let mut cmd = false;
        match self.note { Note::NoProject => j.append("Open a project first — Claude then works in its folder.", 0.0, f(400)), Note::Offline => { j.append("No internet connection.", 0.0, f(700)); j.append(" Claude needs the internet — everything else in rustyCortex keeps working offline.", 0.0, f(400)); }
            _ => { cmd = true; j.append("Claude Code is not installed.", 0.0, f(700)); j.append(if self.term_mode { " Install it once (PowerShell), then open a new Claude Code tab with " } else { " Install it once (PowerShell), then click " }, 0.0, f(400)); j.append("+", 0.0, f(700)); j.append(if self.term_mode { ":" } else { " (new chat):" }, 0.0, f(400)); } }
        let g = ui.painter().layout_job(j); let h = g.size().y + if cmd { 22.0 } else { 0.0 } + 20.0; let q = Rect::from_min_size(pos2(r.left() + 10.0, r.top() + 4.0), vec2(r.width() - 20.0, h)); ui.painter().rect_filled(q, 12, rc_ui::mix(t.warn, t.panel, 0.13));
        let at = q.min + vec2(12.0, 10.0); let y = at.y + g.size().y + 2.0; ui.painter().galley(at, g, t.ink);
        if cmd { let mut s = rc_term::cli::INSTALL_CMD; let r = Rect::from_min_size(pos2(at.x, y), vec2(q.width() - 24.0, 20.0)); let w = ui.painter().layout_no_wrap(s.into(), rc_ui::mono(12.0), t.ink).size().x + 12.0; ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(w.min(r.width()), 19.0)), 5, t.field);
            ui.put(r.shrink2(vec2(6.0, 0.0)), TextEdit::singleline(&mut s).font(rc_ui::mono(12.0)).frame(Frame::NONE).margin(Margin::ZERO).desired_width(r.width() - 12.0)); }
        q.bottom() + 6.0
    }

    fn terminals(&mut self, ui: &mut Ui, r: Rect, blocked: bool, t: &rc_ui::Theme) {
        let ctx = ui.ctx().clone(); let bar = Rect::from_min_size(r.min, vec2(r.width(), 33.4)); let body = Rect::from_min_max(pos2(r.left(), bar.bottom()), r.max); self.size = Some(TermView::fit(&ctx, body.size()));
        // tab bar
        let names: Vec<_> = self.tabs.iter().map(|x| elided(ui.painter(), &x.name, font(12.0), Color32::PLACEHOLDER, 190.0 - 58.0)).collect(); let widths: Vec<f32> = names.iter().map(|g| g.size().x + 58.0).collect(); let total: f32 = widths.iter().map(|w| w + 4.0).sum::<f32>() + 26.0; let room = bar.width() - 16.0;
        let resp = ui.interact(bar, ui.scope_id().with("tabbar"), Sense::hover()); if resp.contains_pointer() { let d = ctx.input(|i| i.smooth_scroll_delta()); self.tabs_x -= d.x + d.y; }
        if std::mem::take(&mut self.show_tab) && let Some(i) = self.tabs.iter().position(|x| Some(x.key) == self.act) { let a: f32 = widths[..i].iter().map(|w| w + 4.0).sum(); let b = a + widths[i]; if b > self.tabs_x + room { self.tabs_x = b - room; } if a < self.tabs_x { self.tabs_x = a; } }
        self.tabs_x = self.tabs_x.clamp(0.0, (total - room).max(0.0)); let mut x = bar.left() + 8.0 - self.tabs_x; let (mut select, mut close, mut ren) = (None, None, None);
        { let mut c = ui.new_child(UiBuilder::new().max_rect(bar)); c.set_clip_rect(c.clip_rect().intersect(bar));
            for ((tab, g), w) in self.tabs.iter().zip(names).zip(widths) {
                let q = Rect::from_min_size(pos2(x, bar.top() + 2.0), vec2(w, 25.4)); x += w + 4.0; if q.right() < bar.left() || q.left() > bar.right() { continue; }
                let on = Some(tab.key) == self.act; let id = c.scope_id().with(("tab", tab.key)); let resp = c.interact(q, id, Sense::click()); let xr = Rect::from_center_size(pos2(q.right() - 13.5, q.center().y), Vec2::splat(17.0)); let xq = c.interact(xr, id.with("x"), Sense::click()); let hov = resp.hovered() || xq.hovered(); let p = c.painter();
                if on { p.add(epaint::Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(46) }.as_shape(q, 9)); p.rect(q, 9, t.raise, Stroke::new(1.0, t.line), StrokeKind::Inside); } else { p.rect_filled(q, 9, alpha(t.field, 0.7)); }
                let ink = if on || hov { t.ink } else { t.mut_() }; tab_icon(p, Rect::from_center_size(pos2(q.left() + 15.5, q.center().y), Vec2::splat(17.0)), tab.kind); p.galley(pos2(q.left() + 30.0, q.center().y - g.size().y / 2.0), g, ink);
                if on || hov { if xq.hovered() { p.rect_filled(xr, 5, t.field); } p.text(xr.center(), Align2::CENTER_CENTER, "✕", font(10.0), if xq.hovered() { ink } else { alpha(ink, 0.65) }); }
                if xq.on_hover_text("Close tab").clicked() || resp.middle_clicked() { close = Some(tab.key); } else if resp.double_clicked() { ren = Some((tab.key, tab.name.clone(), true)); } else if resp.clicked() { select = Some(tab.key); }
                resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("{} — {}\nDouble-click to rename · middle-click to close", tab.name, if tab.kind == Kind::Claude { "Claude Code" } else { "terminal" }));
            }
            let q = Rect::from_min_size(pos2(x, bar.top() + 2.7), vec2(26.0, 24.0)); let add = c.interact(q, c.scope_id().with("add"), Sense::click()); let hov = add.hovered(); if hov { c.painter().rect_stroke(q, 9, Stroke::new(1.0, t.line), StrokeKind::Inside); } else { dashed(c.painter(), q.shrink(0.5), 9.0, Stroke::new(1.0, t.line)); }
            c.painter().text(q.center(), Align2::CENTER_CENTER, "+", font(15.0), if hov { t.ink } else { t.mut_() }); if add.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("New tab — Claude Code chat or terminal").clicked() && self.dir.is_some() { self.add_at = Some(q.left_bottom() + vec2(0.0, 2.0)); self.load_sessions(); }
        }
        if let Some(k) = close { self.close(k); } if let Some(k) = select { self.act = Some(k); self.want_focus = true; self.show_tab = true; } if ren.is_some() { self.rename = ren; }
        // the active terminal
        let act = self.act; let focus = self.want_focus;
        if let Some(tab) = self.tabs.iter_mut().find(|x| Some(x.key) == act) {
            let id = Id::unique(("rc-term", self.uid, tab.key)); if focus && !blocked { self.want_focus = false; ctx.memory_mut(|m| m.request_focus(id)); }
            for e in tab.view.ui(ui, id, body, blocked) { match e { ViewEvent::Copy(s) => ctx.copy_text(s), ViewEvent::OpenUrl(u) => ctx.open_url(OpenUrl::new_tab(u)), ViewEvent::Name(n) => tab.name = n, ViewEvent::Focused => {} } }
            self.has_focus = ctx.memory(|m| m.has_focus(id));
        } else if self.starting.is_empty() && self.dir.is_some() {
            let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(body.center(), vec2(body.width(), 58.0))).layout(Layout::top_down(Align::Center))); rc_ui::muted(&mut c, "No terminal open", 12.5); c.add_space(8.0);
            let mut k = None; let w = 226.0; c.allocate_ui_with_layout(vec2(w, 30.0), Layout::left_to_right(Align::Center), |ui| { ui.spacing_mut().item_spacing.x = 6.0; let b = Btn::new("     Claude Code").show(ui); star(ui.painter(), pos2(b.rect.left() + 21.0, b.rect.center().y), 5.0, t.ink); if b.clicked() { k = Some(Kind::Claude); } if Btn::new(">_ Terminal").show(ui).clicked() { k = Some(Kind::Shell); } });
            if let Some(k) = k { self.new_tab(k, "", None); }
        }
    }
    fn rename_dialog(&mut self, ctx: &Context) {
        let Some((key, text, fresh)) = &mut self.rename else { return }; let key = *key; let first = std::mem::take(fresh); let mut done = None;
        let m = rc_ui::modal(ctx, "rename-tab", 420.0, |ui| {
            rc_ui::overlay::dlg_title(ui, "Rename tab"); ui.add_space(14.0); let w = ui.available_width(); let r = rc_ui::input(ui, text, "", w);
            if first { r.request_focus(); let mut s = widgets::text_edit::TextEditState::default(); s.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(text.chars().count())))); s.store(ui.ctx(), r.id); }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { done = Some(true); }
            ui.add_space(18.0); let w = ui.available_width(); ui.allocate_ui_with_layout(vec2(w, 34.0), Layout::right_to_left(Align::Center), |ui| { ui.spacing_mut().item_spacing.x = 8.0; if Btn::primary("OK").show(ui).clicked() { done = Some(true); } if Btn::new("Cancel").show(ui).clicked() { done = Some(false); } });
        });
        if m.dismissed { done = Some(false); }
        if let Some(ok) = done { let n = text.trim().to_string(); if ok && !n.is_empty() && let Some(t) = self.tabs.iter_mut().find(|t| t.key == key) { t.name = n; t.view.tracker = None; } self.rename = None; self.want_focus = true; rc_ui::overlay::modal_closed(ctx, "rename-tab"); ctx.request_repaint(); }
    }
}
/// Claude's own limit for a file is 32 MB; more would only fill the memory.
fn read_limited(p: &Path) -> Result<Vec<u8>, String> { let m = std::fs::metadata(p).map_err(|e| e.to_string())?; if m.is_dir() { return Err("folders cannot be attached".into()); } if m.len() > 32 << 20 { return Err("this file is too large for Claude (32 MB)".into()); } std::fs::read(p).map_err(|e| e.to_string()) }

pub const TERM_ICON: &str = r#"<path d="m5 8 4 4-4 4M12 17h7"/>"#;
/// ✳ as strokes: the bundled fonts have no such glyph.
pub fn star(p: &Painter, c: Pos2, r: f32, col: Color32) { for i in 0..4 { let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * r; p.line_segment([c - v, c + v], Stroke::new(r * 0.24, col)); } }
/// Rounded rectangle with a diagonal gradient (`linear-gradient(135deg, a, b)`).
pub fn gradient(p: &Painter, r: Rect, radii: [f32; 4], a: Color32, b: Color32) {
    let mut pts = vec![]; let c = [(r.left_top(), 180.0f32), (r.right_top(), 270.0), (r.right_bottom(), 0.0), (r.left_bottom(), 90.0)]; let feather = 0.5 / p.ctx().pixels_per_point();
    for (i, (k, a0)) in c.iter().enumerate() { let rad = radii[i].min(r.width() / 2.0).min(r.height() / 2.0); let o = *k + vec2(if i == 0 || i == 3 { rad } else { -rad }, if i < 2 { rad } else { -rad }); for s in 0..=8 { let an = (a0 + 90.0 * s as f32 / 8.0).to_radians(); pts.push((o, vec2(an.cos(), an.sin()), rad)); } }
    // CSS: the gradient line of 135° runs through the corners of a box with these sides
    let len = (r.width() + r.height()) / 2.0f32.sqrt(); let col = |q: Pos2| { let d = q - r.center(); let f = ((d.x + d.y) / 2.0f32.sqrt() / len + 0.5).clamp(0.0, 1.0); Color32::from_rgba_premultiplied(lerp(a.r() as f32..=b.r() as f32, f) as u8, lerp(a.g() as f32..=b.g() as f32, f) as u8, lerp(a.b() as f32..=b.b() as f32, f) as u8, lerp(a.a() as f32..=b.a() as f32, f) as u8) };
    let mut m = Mesh::default(); let n = pts.len() as u32; m.colored_vertex(r.center(), col(r.center())); for (o, d, rad) in &pts { let i = *o + *d * (rad - feather); let e = *o + *d * (rad + feather); m.colored_vertex(i, col(i)); m.colored_vertex(e, Color32::TRANSPARENT); }
    for i in 0..n { let k = (i + 1) % n; m.add_triangle(0, 1 + 2 * i, 1 + 2 * k); m.add_triangle(1 + 2 * i, 2 + 2 * i, 1 + 2 * k); m.add_triangle(2 + 2 * i, 2 + 2 * k, 1 + 2 * k); } p.add(m);
}
pub fn logo(p: &Painter, r: Rect, radius: f32) { let k = r.width() / 18.0; p.add(epaint::Shadow { offset: [0, 2], blur: 8, spread: 0, color: alpha(CLAUDE_A, 0.4) }.as_shape(r, radius as u8)); gradient(p, r, [radius; 4], CLAUDE_A, CLAUDE_B); star(p, r.center(), 4.6 * k, Color32::WHITE); }
fn tab_icon(p: &Painter, r: Rect, k: Kind) { if k == Kind::Claude { gradient(p, r, [r.width() / 2.0; 4], CLAUDE_A, CLAUDE_B); star(p, r.center(), 4.0, Color32::WHITE); } else { p.rect(r, 5, rgb(0x2d333b), Stroke::new(1.0, rgb(0x444c56)), StrokeKind::Inside); p.text(r.center(), Align2::CENTER_CENTER, ">_", mono_w(10.0, 700), rgb(0x7ee787)); } }
pub(crate) fn dashed(p: &Painter, r: Rect, rad: f32, s: Stroke) {
    let mut v = vec![]; for (o, a0) in [(pos2(r.left() + rad, r.top() + rad), 180.0f32), (pos2(r.right() - rad, r.top() + rad), 270.0), (pos2(r.right() - rad, r.bottom() - rad), 0.0), (pos2(r.left() + rad, r.bottom() - rad), 90.0)] { for i in 0..=6 { v.push(o + Vec2::angled((a0 + 15.0 * i as f32).to_radians()) * rad); } }
    v.push(v[0]); let d = 3.0 * s.width; p.extend(Shape::dashed_line(&v, s, d, d));
}
