//! What every part of the app shares: settings, messages from worker threads, actions, menu, toast, names for the tests.
use crate::layout::{Pane, Zone};
use egui::*;
use rc_core::{Settings, Waker};
use rc_ui::{Menu, MenuItem, Toasts};

/// Everything a button, menu entry, shortcut or test can ask for. `u64`s are project tabs.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    // window
    Home, Activate(u64), CloseTab(u64), CloseOthers(u64), CloseProject, Split(u64, u64), SplitOff, MoveTab(u64, u64), Select(u64, bool, bool), TabMenu(Option<u64>, bool), Focus(u64),
    OpenProject(String), OpenFolder, CycleProjects, NthTab(usize), CloseActive,
    // dialogs above everything (settings_ui.rs)
    Settings(Option<rc_dialogs::Tab>), NewProject, ImportProject, CloneProject, /// signed in to Overleaf, signed out, or another token
    AccountChanged, Projects, Dictionary, InstallUpdate, TexChanged, SettingsSaved(Option<u64>, Option<String>), Words(Vec<String>),
    // project
    Compile, Clean, Auto, ToggleSide, ResetLayout, Front(Pane), Drop(Pane, Pane, Zone), Undock, PdfTab(bool), CycleTabs(bool), Esc,
    // files
    NewFile(Option<String>), NewFolder(Option<String>), Upload, Refresh, Open(String), Goto(String, usize, usize), SetMain(String), InsertPath(String), Rename(String), Duplicate(String), Trash(String), Copy(String), OpenDefault(String), Explorer(String), ToggleBuild, Toggle(String), Reveal(String), MoveInto(String, String), Import(Vec<std::path::PathBuf>, Option<String>), Section(usize),
    Close(String), CloseOtherFiles(String), CloseAllFiles, Color(String, String), Find,
    Create(String, bool), DropFile(String),
    // compile, PDF, editor
    Claude(Option<bool>), Fix(Option<usize>), Attach(Vec<String>), Logs, LogsOff, Issue(usize), Forward, Reload, PdfFind, PopOut, PdfRef(u32), Autocorrect, AddWord(String), RawAll, Ed(rc_editor::Cmd), Paste, HintClick(rc_editor::Hint), Grammar, GrIgnore(usize), /// Overleaf: the Review panel, a new comment, an entry of the editor menu
    Review, Comment, OlMenu(rc_review_ui::MenuAct),
}
/// What is being dragged with the mouse.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag { File { proj: u64, rel: String, dir: bool }, Pane(u64, Pane) }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Dot { #[default] Idle, Run, Ok, Warn, Err }
impl Dot { pub fn color(self, t: &rc_ui::Theme) -> Color32 { match self { Dot::Idle => rc_ui::alpha(t.mut_(), 0.6), Dot::Run => t.acc, Dot::Ok => t.ok, Dot::Warn => t.warn, Dot::Err => t.err } } }
/// A project tab as the strip and the switchers see it.
#[derive(Clone, Debug)]
pub struct TabInfo { pub id: u64, pub name: String, pub dir: String, pub dot: Dot }

pub struct G {
    pub ctx: Context, pub s: Settings, save_at: Option<f64>, saver: std::sync::mpsc::Sender<Option<Settings>>, saver_done: Option<std::thread::JoinHandle<()>>,
    pub acts: Vec<(u64, Act)>, pub menu: Option<(u64, Menu<Act>)>, pub sv: Option<rc_review_ui::Services>, pub toast: Toasts, pub toast_log: Vec<String>, pub now: f64, /// only in tests: nothing is saved, for the recovery after a crash
    pub hold_saves: bool, /// keys arrived: the timers of the project are about to be set anew, `Proj::arm` orders the frame for them
    pub hold: bool, /// a dialog is open anywhere
    pub modal: bool, pub focus: bool, pub waker: Waker,
    pub tabs: Vec<TabInfo>, pub active: Option<u64>, pub home: bool, pub split: Option<(u64, u64)>, pub sel: Vec<u64>, pub narrow: f32,
    /// Places on screen by name, only recorded for the tests.
    pub names: Option<Vec<(String, Rect)>>, pub calm: bool, pub drag: Option<Drag>, /// files from another program over the window, and where the mouse is then
    pub hover_files: Option<Pos2>, /// project folder under the mouse while files hover
    pub hover_dir: Option<String>,
}
impl G {
    pub fn new(ctx: &Context, s: Settings, test: bool) -> G {
        let (tx, rx) = std::sync::mpsc::channel::<Option<Settings>>();
        // one thread writes the settings, so an older state can never overwrite a newer one
        let h = std::thread::spawn(move || while let Ok(Some(mut s)) = rx.recv() { let mut end = false; while let Ok(n) = rx.try_recv() { match n { Some(n) => s = n, None => end = true } } if let Err(e) = s.save() { eprintln!("settings: {e}"); } if end { break; } });
        let c = ctx.clone();
        G { ctx: ctx.clone(), s, save_at: None, saver: tx, saver_done: Some(h), acts: vec![], menu: None, sv: None, toast: Toasts::default(), toast_log: vec![], now: 0.0, hold_saves: false, hold: false, modal: false, focus: true, waker: Waker::new(move || c.request_repaint()), tabs: vec![], active: None, home: true, split: None, sel: vec![], narrow: 9999.0, names: test.then(Vec::new), calm: reduce_motion(), drag: None, hover_files: None, hover_dir: None }
    }
    pub fn act(&mut self, id: u64, a: Act) { self.acts.push((id, a)); }
    pub fn toast(&mut self, m: impl Into<String>) { let m = m.into(); if self.names.is_some() { self.toast_log.push(m.clone()); } self.toast.show(&self.ctx, m); }
    /// Settings changed: written 300 ms after the last change.
    pub fn save(&mut self) { self.save_at = Some(self.now + 0.3); self.ctx.request_repaint_after_secs(0.31); }
    pub fn tick(&mut self) { if self.save_at.is_some_and(|t| self.now >= t) { self.save_at = None; let _ = self.saver.send(Some(self.s.clone())); } else if let Some(t) = self.save_at { self.ctx.request_repaint_after_secs((t - self.now) as f32 + 0.005); } }
    /// At the end of the program: waits until the settings are on the disk.
    pub fn finish(&mut self) { let _ = self.saver.send(Some(self.s.clone())); let _ = self.saver.send(None); if let Some(h) = self.saver_done.take() { let _ = h.join(); } }
    pub fn name(&mut self, n: impl FnOnce() -> String, r: Rect) { if let Some(v) = &mut self.names { v.push((n(), r)); } }
    pub fn popup(&mut self, id: u64, items: Vec<MenuItem<Act>>) { if items.is_empty() { return; } let p = self.ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default(); self.menu = Some((id, Menu::new(p, items))); self.ctx.request_repaint(); }
}
#[cfg(windows)]
fn reduce_motion() -> bool { use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION}; let mut on: i32 = 1; unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) }; on == 0 }
#[cfg(not(windows))]
fn reduce_motion() -> bool { false }

/// A timer that is due: cleared, `true` once. Otherwise the next frame is ordered for that time.
pub fn due(t: &mut Option<f64>, g: &G) -> bool { let Some(at) = *t else { return false }; if g.now >= at { *t = None; return true; } if !g.hold { g.ctx.request_repaint_after_secs((at - g.now) as f32 + 0.003); } false }
/// 0..1 of a repeating animation; asks for the next frame at a calm 60 Hz only while it is visible.
pub fn cycle(ctx: &Context, now: f64, secs: f64) -> f32 { ctx.request_repaint_after(std::time::Duration::from_millis(16)); ((now / secs).fract()) as f32 }
/// CSS `@keyframes pulse` (opacity 1 → .35 → 1).
pub fn pulse(ctx: &Context, now: f64) -> f32 { let x = cycle(ctx, now, 1.0); 1.0 - 0.65 * (1.0 - (x * std::f32::consts::TAU).cos()) / 2.0 }
/// A status dot with an optional glow.
pub fn dot(p: &Painter, c: Pos2, d: f32, dot: Dot, now: f64, glow: bool) {
    let t = rc_ui::th(p.ctx()); let mut col = dot.color(&t); if dot == Dot::Run { col = rc_ui::alpha(col, pulse(p.ctx(), now)); }
    if glow && dot != Dot::Idle { p.add(Shadow { offset: [0, 0], blur: 8, spread: 0, color: rc_ui::alpha(col, 0.55) }.as_shape(Rect::from_center_size(c, Vec2::splat(d)), d as u8 / 2)); }
    p.circle_filled(c, d / 2.0, col);
}
