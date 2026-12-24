//! The part of a project that belongs to Overleaf, as the app sees it.
use crate::{dialogs::{CompareDlg, ConflictDlg, ErrorDlg, TokenDlg}, flow::{Msg, F}, flows::{self, CloseAnswer}, state::{plural, Item, Say, State}, Services};
use egui::Context;
use rc_core::{paths, util::now_ms, Jobs, Settings};
use rc_dialogs::Confirm;
use rc_editor::{ReviewKind, ReviewMark};
use rc_overleaf::{Conflict, Versions};
use rc_project::Docs;
use rc_text::Pos;
use rc_ui::MenuItem;
use std::{path::PathBuf, sync::mpsc, time::Duration};

/// What the app lends for one frame.
pub struct Cx<'a> { pub ctx: &'a Context, pub docs: &'a mut Docs, pub settings: &'a mut Settings, /// the text file in front
    pub cur: Option<&'a str>, /// its first visible line; the panel follows it
    pub top: usize, /// the window has the focus
    pub focused: bool, /// the Review panel is open and in front
    pub panel: bool }
/// What the app has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum OlAction {
    Toast(String), /// text in the status area of the toolbar
    Status(Say, String),
    /// The project is up to date (or offline, or not linked): compile, the editor is free.
    Opened,
    Compile, /// if automatic compiling is on
    CompileSoon,
    /// Bring this file to the front, also in front of the PDF tab.
    OpenFile(String), /// after `OpenFile`: select it and scroll there
    Select { rel: String, a: Pos, b: Pos },
    FocusEditor, ShowPanel(bool), SaveSettings, OpenFolder(PathBuf),
    /// Deleted by a colleague: its text is gone from `Docs`, close the tab.
    CloseFile(String), /// files on disk changed: read the tree again, reload pictures and PDFs
    FilesChanged, /// we changed the text of an open file: save it like after typing
    Changed(String), /// answer to [`Overleaf::start_close`]
    MayClose(bool),
}
/// Entries of the editor menu.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuAct { Show(String), Accept(Vec<String>), Reject(Vec<String>), Comment }

pub(crate) type Then = Box<dyn FnOnce(&mut State) + Send>;
/// An open window of the engine.
pub(crate) enum Ask { Confirm(Confirm, mpsc::Sender<bool>), Token(TokenDlg, Option<Then>), Error(ErrorDlg, Option<Then>), Conflict(ConflictDlg), Compare(CompareDlg), /// suggestions are not on Overleaf yet
    Waiting, Close { merging: bool, n: usize, tx: mpsc::Sender<CloseAnswer> } }
impl Ask {
    pub fn confirm(t: &str, m: &str, ok: &str, tx: mpsc::Sender<bool>) -> Ask { Ask::Confirm(Confirm::new(t, m, ok), tx) }
    pub fn token(then: Option<Then>) -> Ask { Ask::Token(TokenDlg::default(), then) }
    pub fn error(e: rc_overleaf::Error, retry: Option<Then>) -> Ask { Ask::Error(ErrorDlg::new(e, retry.is_some()), retry) }
    pub fn conflict(l: Vec<Conflict>) -> Ask { Ask::Conflict(ConflictDlg::new(l)) }
    pub fn compare(file: String, v: Versions) -> Ask { Ask::Compare(CompareDlg::new(file, v)) }
}

pub struct Overleaf { pub(crate) s: State, q: Jobs<Msg>, waits: Vec<Box<dyn FnMut(&mut State, &mut Cx) -> bool + Send>>, pub(crate) card: bool, pub(crate) heights: std::collections::HashMap<String, (f32, f32)>, pub(crate) menu: Option<rc_ui::Menu<crate::panel::MsgAct>>, follow: Option<(usize, f64)>, pub(crate) cur: String, /// the list is still settling after a jump
    pub(crate) aim: bool }
impl Overleaf {
    /// `dir`: the project path as in `Settings` (key of the stored mode). Starts at once: state, saved copy, sync.
    pub fn new(ctx: &Context, sv: Services, dir: &str, name: &str) -> Overleaf {
        let q = Jobs::new(rc_dialogs::waker(ctx)); let f = F { tx: q.sender(), sv, dir: paths::expand(dir), sends: Default::default() };
        let s = State::new(f, dir, name); s.go(flows::open);
        Overleaf { s, q, waits: vec![], card: false, heights: Default::default(), menu: None, follow: None, cur: String::new(), aim: false }
    }
    /// Once per frame, before drawing; also for projects in the background.
    pub fn poll(&mut self, cx: &mut Cx) -> Vec<OlAction> {
        let s = &mut self.s; if cx.cur.unwrap_or("") != self.cur { self.cur = cx.cur.unwrap_or("").into(); } s.read_settings(cx.settings); s.look(cx, true); if s.busy || s.opening { cx.docs.set_active(false); }
        for m in self.q.poll() { match m { Msg::Step(f) => f(s, cx), Msg::Wait(w) => self.waits.push(w) } }
        for f in std::mem::take(&mut s.later) { f(s, cx); }
        self.waits.retain_mut(|w| !w(s, cx));
        let now = now_ms(); let due = |t: &mut Option<f64>| t.take_if(|t| now >= *t).is_some();
        if due(&mut s.send_at) { s.go(|f| flows::flush(f).map(drop)); }
        if due(&mut s.retry_at) && s.waiting() > 0 { s.go(|f| flows::flush(f).map(drop)); }
        if cx.focused && now >= s.status_at { flows::status(s); }
        s.look(cx, true); s.caret(cx); if cx.panel { self.follow(cx); }
        if let Some(ms) = self.s.due(cx.focused) { cx.ctx.request_repaint_after(Duration::from_millis(ms as u64 + 1)); }
        if !self.s.later.is_empty() { cx.ctx.request_repaint(); }
        std::mem::take(&mut self.s.out)
    }
    /// The project is a clone of an Overleaf project. Nothing is shown otherwise.
    pub fn linked(&self) -> bool { self.s.linked() }
    /// A sync runs: no typing, no file operations, no saving (`rc_project::ops::SYNC_RUNS`).
    pub fn busy(&self) -> bool { self.s.busy }
    /// The editor takes no input: a sync runs, or it is not known yet whether one has to.
    pub fn read_only(&self) -> bool { self.s.busy || self.s.opening }
    /// Text for the status area if compiling makes no sense now.
    pub fn compile_blocked(&self) -> Option<&'static str> { self.s.merging().then_some("Overleaf: resolve conflicts first") }
    /// Marks for `EditorCx::review`.
    pub fn marks(&mut self, rel: &str, dark: bool) -> &[ReviewMark] { self.s.marks(rel, dark) }
    /// Click on the Overleaf button.
    pub fn sync(&mut self) { flows::sync_click(&mut self.s); }
    /// Look at the folder again (e.g. after a file operation).
    pub fn refresh_status(&mut self) { flows::status(&mut self.s); }
    /// After signing in or out, or a new token, outside of this project (Settings): sends what waited for it, loads comments and changes again.
    pub fn account_changed(&mut self) { let s = &mut self.s; if s.err == Some(rc_overleaf::Fail::NotSignedIn) { s.err = None; s.send_soon(); } flows::refresh(s, true); flows::status(s); }
    /// Asks for `MayClose`. Saves, sends waiting suggestions and lets the user decide about what is not on Overleaf yet.
    pub fn start_close(&mut self) { self.s.go(flows::close); }
    pub fn set_review(&mut self, on: bool) { flows::set_mode(&mut self.s, on); }
    pub fn review(&self) -> bool { self.s.review }
    /// Ctrl+Shift+R and the Comments button. `shown`: the panel is open and in front.
    pub fn toggle_panel(&mut self, shown: bool) {
        if !self.linked() { return self.s.toast("Review shows Overleaf comments and changes — this project is not connected to Overleaf"); }
        self.s.out.push(OlAction::ShowPanel(!shown)); if !shown && !self.s.is_live() { flows::refresh(&mut self.s, true); }
    }
    /// Ctrl+Shift+M.
    pub fn new_comment(&mut self) { self.s.later(flows::new_comment); }
    /// `EditorAction::Review`: opens the panel at this card.
    pub fn reveal(&mut self, id: &str) { self.s.tab = crate::state::Tab::File; self.s.out.push(OlAction::ShowPanel(true)); self.s.select(id, true); }
    /// First entries of the editor's menu for the caret or selection in `rel`.
    pub fn menu(&self, rel: &str, sel: (Pos, Pos)) -> Vec<MenuItem<MenuAct>> {
        let s = &self.s; if !s.linked() { return vec![]; } let mut m = vec![]; let (a, b) = sel;
        if a == b { for i in s.at(rel, a).into_iter().take(3) {
            m.push(MenuItem::new(match i.kind { ReviewKind::Comment => "Show comment".into(), ReviewKind::Ins => format!("Show change (inserted by {})", i.author), ReviewKind::Del => format!("Show change (deleted by {})", i.author) }, MenuAct::Show(i.id.clone())));
            if !i.comment() { let ok = s.can_edit(i); m.push(MenuItem::new("Accept change", MenuAct::Accept(vec![i.id.clone()])).enabled(ok)); m.push(MenuItem::new("Reject change", MenuAct::Reject(vec![i.id.clone()])).enabled(ok)); }
        } } else {
            m.push(MenuItem::new("Add Overleaf comment…", MenuAct::Comment).accel("Ctrl+Shift+M"));
            let l: Vec<String> = s.items(rel).into_iter().filter(|i| s.show && !i.comment() && !i.local && s.can_edit(i) && i.at.is_some_and(|(x, y)| y >= a && x <= b)).map(|i| i.id.clone()).collect();
            if !l.is_empty() { let n = plural(l.len(), "change"); m.push(MenuItem::new(format!("Accept {n} in selection"), MenuAct::Accept(l.clone()))); m.push(MenuItem::new(format!("Reject {n} in selection"), MenuAct::Reject(l))); }
        }
        if !m.is_empty() { m.push(MenuItem::Sep); } m
    }
    pub fn act(&mut self, a: MenuAct) {
        let pick = |s: &State, l: Vec<String>| l.iter().filter_map(|i| s.find(i).cloned()).collect::<Vec<Item>>(); let s = &mut self.s;
        match a { MenuAct::Show(i) => self.reveal(&i), MenuAct::Accept(l) => { let l = pick(s, l); flows::accept(s, l); } MenuAct::Reject(l) => { let l = pick(s, l); flows::reject(s, l); } MenuAct::Comment => self.new_comment() }
    }
    /// Comments and changes of a file, for tests and the overview.
    pub fn items(&self, rel: &str) -> Vec<Item> { self.s.items(rel).into_iter().cloned().collect() }
    /// A window of ours or the menu of a message lies over the app.
    pub fn dialog_open(&self) -> bool { !self.s.dlgs.is_empty() || self.menu.is_some() }
    /// Files with suggestions that are not on Overleaf yet.
    pub fn waiting(&self) -> usize { self.s.waiting() }
    /// The panel follows the text while it is not used itself: 140 ms after scrolling.
    fn follow(&mut self, cx: &Cx) {
        let now = now_ms(); match &mut self.follow { Some((t, at)) if *t == cx.top => if now >= *at && *at > 0.0 { *at = 0.0; } else { if *at > 0.0 { cx.ctx.request_repaint_after(Duration::from_millis((*at - now) as u64 + 1)); } return; }, f => { let first = f.is_none(); *f = Some((cx.top, if first { 0.0 } else { now + 140.0 })); if !first { cx.ctx.request_repaint_after(Duration::from_millis(141)); } return; } }
        let s = &mut self.s; if s.in_use || s.tab != crate::state::Tab::File { return; } let Some(rel) = cx.cur else { return };
        let mut l: Vec<&Item> = s.items(rel).into_iter().filter(|i| i.at.is_some() && s.pass(i)).collect(); l.sort_by_key(|i| i.at); let p = Pos::new(cx.top + 3, 0);
        if let Some(i) = l.iter().find(|i| i.at.unwrap().1 >= p).or(l.last()) { let id = i.id.clone(); s.scroll_to = Some(id); }
    }
}
