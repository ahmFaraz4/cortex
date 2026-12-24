//! The window: project tabs, side-by-side view, Home, keyboard, closing.
use crate::{crash, g::*, home::Home, proj::Proj, settings_ui::{self, Dialogs}, single, strip::Strip, switcher::{Entry, Switcher}, testing::{self, Test}, titlebar::{self, TitleBar}, winstate, update_ui::{step, Step}};
use egui::*;
use rc_core::{paths, settings::Recent, Settings};
use rc_ui::{MenuItem, Theme};
use serde_json::{json, Value};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc};

/// Results of worker threads that concern the window.
enum Msg { Folder(Option<String>), Opened(String, Result<rc_project::home::Opened, String>), Gone(Vec<String>), Lost(Vec<crash::Lost>), /// git holds no lock and no merge is open in the projects that still sync
    Rest(bool) }
pub struct App {
    pub g: G, projs: Vec<Proj>, home: Home, dlgs: Dialogs, strip: Strip, title: TitleBar, sw: Option<Switcher>, used: Vec<u64>, nid: u64, jobs: rc_core::Jobs<Msg>, from: mpsc::Receiver<single::Msg>,
    look: (Option<Theme>, bool), shown_title: String, win: winstate::Tracker, win_at: Option<f64>, win_seen: (Option<Rect>, bool), was_focused: bool, ctrl: bool, closing: Option<f64>, close_ok: bool, /// projects that are asked before the window closes
    /// closing waits for an Overleaf sync; `rest`: what git left on the disk when that took too long
    finishing: bool, rest: Rest,
    ask: Vec<u64>, opening: Vec<String>, lost: Vec<crash::Lost>,
    test: Option<Test>, failed: Arc<AtomicBool>, quit: bool, trace: bool, frames: u64, folder_open: bool, /// project shown now and since when, for the fade
    front: (Option<u64>, f64), /// keys held down, to tell a repeated press from a new one (winit's flag does not reach us here)
    down: std::collections::HashSet<Key>, typing: crate::quiet::Typing, /// the surroundings of the editor before the keys of this frame
    before: Option<String>, /// tests: the last frame got typed keys and ordered no second one; its picture is compared with the next
    quiet: bool, stale: Option<testing::StaleRef>,
}
const HOME_ID: u64 = 0;
#[derive(Clone, Copy, PartialEq)]
enum Rest { Unknown, Asked, Yes }
/// The installer waits 20 s for the window. After this time the app leaves as soon as git is only on the network, which does
/// no harm: a fetch or push that is cut off, or ends by itself, leaves no half merge.
const SYNC_LIMIT: f64 = 12.0;
fn at_rest(dir: &std::path::Path) -> bool { !["index.lock", "HEAD.lock", "MERGE_HEAD"].iter().any(|f| dir.join(".git").join(f).exists()) }
#[cfg(test)]
mod tests {
    #[test]
    fn git_at_rest() {
        let d = std::env::temp_dir().join(format!("rc-rest-{}", std::process::id())); std::fs::create_dir_all(d.join(".git")).unwrap(); assert!(super::at_rest(&d));
        for f in ["index.lock", "MERGE_HEAD"] { let p = d.join(".git").join(f); std::fs::write(&p, "").unwrap(); assert!(!super::at_rest(&d), "{f}"); std::fs::remove_file(p).unwrap(); } std::fs::remove_dir_all(&d).unwrap();
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext, open: Option<String>, test: Option<std::path::PathBuf>, failed: Arc<AtomicBool>) -> Result<App, String> {
        let ctx = &cc.egui_ctx; rc_ui::install(ctx); ctx.options_mut(|o| { o.zoom_with_keyboard = false; o.input_options.line_scroll_speed = 100.0; o.input_options.max_click_duration = f64::INFINITY; /* as in a browser, and slow drawing must not eat clicks */ });
        let mut g = G::new(ctx, rc_project::home::load_or_import(), test.is_some()); let (tx, from) = mpsc::channel(); let c = ctx.clone(); single::listen(tx, move || c.request_repaint());
        let test = test.map(|t| Test::load(ctx, &t)).transpose()?; let jobs = rc_core::Jobs::new(g.waker.clone());
        if let Some(p) = open { g.act(0, Act::OpenProject(p)); } let sys = settings_ui::sys(test.is_some()); g.sv = crate::ol::services(&sys, test.is_some()); let home = Home::new(&g, sys.clone()); let dlgs = Dialogs::new(&g, sys);
        let win = winstate::load(); let win = winstate::Tracker { max: win["max"].as_bool().unwrap_or(false), normal: (|| Some(winstate::b(win["x"].as_f64()?, win["y"].as_f64()?, win["width"].as_f64()?, win["height"].as_f64()?)))() };
        let mut a = App { g, projs: vec![], home, dlgs, strip: Strip::default(), title: TitleBar::default(), sw: None, used: vec![HOME_ID], nid: 0, jobs, from, look: (None, true), shown_title: String::new(), win, win_at: None, win_seen: (None, false), was_focused: true, ctrl: false, closing: None, close_ok: false, finishing: false, rest: Rest::Unknown, ask: vec![], opening: vec![], lost: vec![], test, failed, quit: false, trace: std::env::var_os("RUSTYCORTEX_TRACE").is_some(), frames: 0, folder_open: false, front: (None, 0.0), down: Default::default(), typing: Default::default(), before: None, quiet: false, stale: None }; a.stale = a.test.as_ref().map(|t| t.stale.clone());
        a.check_gone(); a.jobs.spawn(|| Msg::Lost(crash::lost())); Ok(a)
    }
    fn check_gone(&self) { let l: Vec<String> = self.g.s.recent.iter().map(|r| r.path.clone()).collect(); self.jobs.spawn(move || Msg::Gone(l.into_iter().filter(|p| !paths::expand(p).is_dir()).collect())); }
    fn at(&self, id: u64) -> Option<usize> { self.projs.iter().position(|p| p.id == id) }
    fn used(&mut self, id: u64) { self.used.retain(|x| *x != id); self.used.insert(0, id); }
    fn remember(&mut self) { self.g.s.tabs = self.projs.iter().map(|p| json!(p.dir)).collect(); self.g.s.active_tab = json!(self.g.active.and_then(|a| self.at(a)).unwrap_or(0)); self.g.save(); }
    fn sync_tabs(&mut self) { self.g.tabs = self.projs.iter().map(|p| TabInfo { id: p.id, name: p.name.clone(), dir: p.dir.clone(), dot: p.dot }).collect(); }

    fn activate(&mut self, id: u64) {
        if self.at(id).is_none() { return; } self.used(id);
        if self.g.split.is_some_and(|(a, b)| a != id && b != id) { self.set_split(None); }
        self.g.active = Some(id); self.g.sel = vec![id]; self.g.home = false; self.remember(); let i = self.at(id).unwrap(); self.projs[i].focus(&mut self.g);
    }
    fn show_home(&mut self) { self.used(HOME_ID); self.g.home = true; self.home.focus(); self.check_gone(); }
    fn set_split(&mut self, pair: Option<(u64, u64)>) {
        self.g.split = pair; for p in &mut self.projs { let half = pair.and_then(|(a, b)| if p.id == a { Some(false) } else if p.id == b { Some(true) } else { None }); p.set_split(half, &mut self.g); }
        if let Some((a, b)) = pair { self.g.active = Some(a); self.g.sel = vec![a, b]; self.g.home = false; self.used(a); }
    }
    fn open_project(&mut self, p: &str) {
        let dir = paths::norm(&paths::expand(p)); if let Some(t) = self.projs.iter().find(|t| paths::same(&t.dir, &dir)) { let id = t.id; return self.activate(id); }
        if self.opening.contains(&dir) { return; } self.opening.push(dir.clone()); self.jobs.spawn(move || { let r = rc_project::home::open_project(&dir); Msg::Opened(dir, r) });
    }
    fn new_tab(&mut self, o: rc_project::home::Opened) {
        self.nid += 1; let id = self.nid; let p = Proj::new(id, o, &mut self.g); let (name, dir) = (p.name.clone(), p.dir.clone()); let dir = &*dir; self.projs.push(p);
        self.g.s.recent.retain(|r| !paths::same(&r.path, dir)); self.g.s.recent.insert(0, Recent { path: dir.into(), name, t: rc_core::util::now_ms() }); self.g.s.recent.truncate(60); self.g.s.last = dir.into(); self.activate(id);
    }
    /// Asks first where text could be lost; otherwise saves in the background and closes when all is on the disk.
    fn close_tab(&mut self, id: u64) { if let Some(i) = self.at(id) { self.projs[i].start_close(&mut self.g); } }
    fn drop_tab(&mut self, id: u64) {
        let Some(i) = self.at(id) else { return }; if self.g.split.is_some_and(|(a, b)| a == id || b == id) { self.set_split(None); }
        self.projs.remove(i); self.g.sel.retain(|x| *x != id); self.used.retain(|x| *x != id);
        if self.projs.is_empty() { self.g.active = None; self.show_home(); self.remember(); return; }
        if self.g.active == Some(id) { let nx = self.projs[i.min(self.projs.len() - 1)].id; if self.g.home { self.g.active = Some(nx); self.g.sel = vec![nx]; self.remember(); } else { self.activate(nx); } } else { self.remember(); }
    }
    fn tab_menu(&mut self, id: Option<u64>, ctrl: bool) {
        let mut m = vec![];
        if let Some(id) = id {
            if !self.g.sel.contains(&id) { if ctrl { self.g.sel.push(id); } else { self.g.sel = vec![id]; } }
            let picked: Vec<(u64, String)> = self.projs.iter().filter(|p| self.g.sel.contains(&p.id)).map(|p| (p.id, p.name.clone())).collect();
            if picked.len() >= 2 { m.push(MenuItem::new(format!("Show side by side: {}  |  {}", picked[0].1, picked[1].1), Act::Split(picked[0].0, picked[1].0))); }
            if self.g.split.is_some() { m.push(MenuItem::new("Back to single view", Act::SplitOff)); }
            if picked.len() < 2 && self.g.split.is_none() && self.projs.len() >= 2 { m.push(MenuItem::sub("Side by side with…", self.projs.iter().filter(|p| p.id != id).map(|p| MenuItem::new(p.name.clone(), Act::Split(id, p.id))).collect())); }
            if !m.is_empty() { m.push(MenuItem::Sep); }
        }
        m.push(MenuItem::new("Home", Act::Home));
        if let Some(id) = id { m.push(MenuItem::Sep); m.push(MenuItem::new("Close tab", Act::CloseTab(id))); if self.projs.len() > 1 { m.push(MenuItem::new("Close other tabs", Act::CloseOthers(id))); } }
        self.g.popup(0, m);
    }
    fn do_act(&mut self, id: u64, a: Act) {
        match a {
            Act::Home => self.show_home(), Act::Activate(i) => self.activate(i), Act::Focus(i) => if self.g.split.is_some() && !self.g.home && self.g.active != Some(i) { self.g.active = Some(i); self.g.sel = vec![i]; self.used(i); },
            Act::CloseTab(i) => self.close_tab(i), Act::CloseOthers(k) => for i in self.projs.iter().map(|p| p.id).filter(|i| *i != k).collect::<Vec<_>>() { self.close_tab(i); },
            Act::CloseProject => self.close_tab(id), Act::CloseActive => if !self.g.home && let Some(i) = self.g.active { self.close_tab(i); },
            Act::Split(a, b) => self.set_split(Some((a, b))), Act::SplitOff => { let a = self.g.active; self.set_split(None); if let Some(a) = a { self.activate(a); } }
            Act::MoveTab(a, b) => { if let Some(i) = self.at(a) { let p = self.projs.remove(i); let j = self.at(b).unwrap_or(self.projs.len()); self.projs.insert(j, p); self.remember(); } }
            Act::Select(i, ctrl, _) if ctrl => { if self.g.sel.contains(&i) { self.g.sel.retain(|x| *x != i); } else { self.g.sel.push(i); } if self.g.sel.is_empty() { self.g.sel.extend(self.g.active); } }
            Act::Select(i, ..) => { let (a, b) = (self.g.active.and_then(|a| self.at(a)).unwrap_or(0), self.at(i).unwrap_or(0)); self.g.sel = self.projs[a.min(b)..=a.max(b)].iter().map(|p| p.id).collect(); }
            Act::TabMenu(i, c) => self.tab_menu(i, c),
            Act::NthTab(n) => { let i = if n == 9 { self.projs.len().wrapping_sub(1) } else { n - 1 }; if let Some(p) = self.projs.get(i) { let i = p.id; self.activate(i); } }
            Act::OpenProject(p) => self.open_project(&p),
            Act::OpenFolder => if !self.folder_open { self.folder_open = true; let start = [self.g.s.last_loc.clone(), self.g.s.root.clone()].into_iter().filter(|s| !s.is_empty()).map(|s| paths::expand(&s)).find(|p| p.is_dir()); let (sys, start) = (self.dlgs.sys.clone(), start.unwrap_or_else(paths::home)); self.jobs.spawn(move || Msg::Folder(sys.pick(&rc_dialogs::Pick::Folder { title: "Open project folder".into(), start }).map(|p| paths::norm(&p)))); },
            a @ (Act::Settings(_) | Act::NewProject | Act::ImportProject | Act::CloneProject | Act::Projects | Act::Dictionary) => { let p = self.g.active.filter(|_| !self.g.home).and_then(|a| self.at(a)); self.dlgs.act(a, &mut self.g, p.map(|i| &self.projs[i])); }
            Act::AccountChanged => for p in &mut self.projs { if let Some(o) = &mut p.ol.o { o.account_changed(); } },
            Act::InstallUpdate => { self.dlgs.update.installing = true; self.closing = None; self.start_close(); }
            Act::TexChanged => { let t = self.g.s.texbin.clone(); self.home.check_tex(&t); for p in &mut self.projs { p.texbin = t.clone(); p.check_tex(&self.g); } }
            Act::SettingsSaved(pid, engine) => { let t = self.g.s.texbin.clone(); self.home.check_tex(&t); let act = self.g.active; for p in &mut self.projs { let e = if Some(p.id) == pid { engine.clone() } else { None }; p.settings_changed(e, Some(p.id) == act, &mut self.g); } }
            Act::Words(l) => for x in self.projs.iter().map(|p| &p.lang).chain(self.dlgs.lang()) { let have = x.user_words(); for w in l.iter().filter(|w| !have.contains(&w.to_lowercase())) { x.add_user_word(w); } },
            Act::Explorer(p) if id == 0 => explorer(paths::expand(&p)),
            Act::CycleProjects => {
                if let Some(s) = &mut self.sw && s.projects { s.step(false); return; } if self.projs.is_empty() { return; }
                let cur = if self.g.home { HOME_ID } else { self.g.active.unwrap_or(HOME_ID) }; let mut l = vec![cur]; for i in self.used.iter().copied().chain(self.projs.iter().map(|p| p.id)).chain([HOME_ID]) { if !l.contains(&i) && (i == HOME_ID || self.at(i).is_some()) { l.push(i); } }
                let e = l.into_iter().map(|i| match self.at(i) { Some(k) => { let p = &self.projs[k]; let mut e = Entry::new(i.to_string(), &*p.name, &*p.dir, "", "", Act::Activate(i)); e.dot = p.dot; e } None => Entry::new("home", "Home", "Recent projects, new project, Overleaf", "", "", Act::Home) }).collect(); self.sw = Some(Switcher::projects(e));
            }
            Act::CycleTabs(back) => { if let Some(s) = &mut self.sw && !s.projects { s.step(back); return; } if self.g.home { return; } self.sync_tabs(); if let Some(i) = self.g.active.and_then(|a| self.at(a)) { self.sw = self.projs[i].overview(&self.g, back); } }
            a => { let id = if id == 0 { self.g.active.unwrap_or(0) } else { id }; if let Some(i) = self.at(id) { self.projs[i].act(a, &mut self.g); } }
        }
    }
    fn acts(&mut self) -> bool { let mut any = false; for _ in 0..8 { let l = std::mem::take(&mut self.g.acts); if l.is_empty() { break; } any = true; for (id, a) in l { self.do_act(id, a); } } any }

    /// Shortcuts that work everywhere. Handled keys are taken out of the input, so no widget sees them.
    fn shortcut(&mut self, k: Key, m: Modifiers, repeat: bool) -> bool {
        let dlg = self.dialog_open(); let edits = self.g.ctx.memory(|m| m.focused()).is_some();
        if let Some(s) = &self.sw { match k { Key::Escape => { self.end_switch(false); return true; } Key::Tab => { let (p, sh) = (s.projects, m.shift); if !repeat { self.g.act(0, if p { Act::CycleProjects } else { Act::CycleTabs(sh) }); } return true; } _ => {} } }
        if k == Key::F5 && !m.alt && !self.g.home && !dlg { if !repeat { self.g.act(0, Act::Reload); } return true; }
        if !m.command || m.alt { return false; }
        if !self.g.home && !dlg && self.g.active.and_then(|a| self.at(a)).is_some_and(|i| self.projs[i].claude.p.takes_key(m, k)) { return false; }   // the terminal in use keeps this key
        let a = match (k, m.shift) {
            (Key::Tab, false) => { if !repeat && !self.g.home && !dlg { self.g.act(0, Act::CycleTabs(false)); } return true; } (Key::Tab, true) => { if !repeat { self.g.act(0, Act::CycleProjects); } return true; }
            (Key::H, _) => Act::Home, (Key::T, false) if !self.editor_focus() => Act::Home, (Key::W, false) => Act::CloseActive,
            (k, false) if let Some(n) = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9].iter().position(|x| *x == k) => Act::NthTab(n + 1),
            (Key::O, _) => if self.g.home { Act::OpenFolder } else { Act::Projects }, (Key::Comma, _) => Act::Settings(None), (Key::N, true) => Act::NewProject,
            _ => { if self.g.home || dlg { return false; } let _ = edits; let Some(i) = self.g.active.and_then(|a| self.at(a)) else { return false }; let Some(a) = self.projs[i].shortcut(k, m.shift) else { return false }; if repeat { return true; } a }
        };
        if dlg { if self.dlgs.busy() || self.home.busy() { return true; } self.cancel_dialogs(); if a == Act::CloseActive { return true; } }
        self.g.act(0, a); true
    }
    fn editor_focus(&self) -> bool { !self.g.home && self.g.active.and_then(|a| self.at(a)).is_some_and(|i| self.projs[i].editor_focus(&self.g.ctx)) }
    fn dialog_open(&self) -> bool { self.finishing || self.dlgs.open() || self.home.dialog_open() || self.projs.iter().any(|p| p.dialog_open()) }
    fn cancel_dialogs(&mut self) { self.dlgs.cancel(&mut self.g); self.home.cancel(); for p in &mut self.projs { p.cancel_dialogs(); } }
    fn end_switch(&mut self, ok: bool) { if let Some(s) = self.sw.take() { Switcher::closed(&self.g.ctx); if ok { let (i, a) = s.chosen(); let same = !self.g.home && matches!(&a, Act::Activate(i) if Some(*i) == self.g.active) || self.g.home && a == Act::Home; if !same { self.g.act(i, a); } } self.g.ctx.request_repaint(); } }

    fn poll(&mut self, ctx: &Context) {
        for m in self.from.try_iter().collect::<Vec<_>>() { ctx.send_viewport_cmd(ViewportCommand::Minimized(false)); ctx.send_viewport_cmd(ViewportCommand::Focus); if !m.is_empty() { self.g.act(0, Act::OpenProject(m)); } }
        for m in self.jobs.poll() { match m {
            Msg::Folder(p) => { self.folder_open = false; if let Some(p) = p { self.g.s.last_loc = p.rsplit_once('/').map_or(p.clone(), |x| x.0.into()); self.g.save(); self.g.act(0, Act::OpenProject(p)); } }
            Msg::Opened(p, r) => { self.opening.retain(|x| *x != p); match r { Ok(o) => self.new_tab(o), Err(e) => { if !self.g.home { self.show_home(); } if e.starts_with("Folder not found") { self.home.relocate(&p); } else { self.g.toast(e); } self.check_gone(); } } }
            Msg::Gone(l) => self.home.gone = l, Msg::Lost(l) => self.lost = l, Msg::Rest(ok) => self.rest = if ok { Rest::Yes } else { Rest::Unknown },
        } }
        let act = self.g.active; for p in &mut self.projs { self.g.hold = self.before.is_some() && act == Some(p.id); p.poll(&mut self.g); self.g.hold = false; }
        for id in self.projs.iter().filter(|p| p.closed()).map(|p| p.id).collect::<Vec<_>>() { self.drop_tab(id); }
    }
    /// Window position: noted 400 ms after a change.
    fn track(&mut self, ctx: &Context) {
        let (r, max, min) = ctx.input(|i| { let v = i.viewport(); (v.outer_rect.or(v.inner_rect), v.maximized.unwrap_or(false) || v.fullscreen.unwrap_or(false), v.minimized.unwrap_or(false)) });
        if self.win_seen != (r, max) { self.win_seen = (r, max); self.win_at = Some(self.g.now + 0.4); }
        let Some(t) = self.win_at else { return }; if self.g.now < t { ctx.request_repaint_after_secs((t - self.g.now) as f32 + 0.005); return; } self.win_at = None;
        if let Some(r) = r { let b = winstate::b(r.left() as f64, r.top() as f64, r.width() as f64, r.height() as f64); let (areas, s) = winstate::work_areas(); let mid = r.center(); let wa = areas.iter().map(|a| winstate::b(a.x / s, a.y / s, a.w / s, a.h / s)).find(|a| mid.x as f64 >= a.x && (mid.x as f64) < a.x + a.w && mid.y as f64 >= a.y && (mid.y as f64) < a.y + a.h);
            let old = self.win.clone(); self.win.update(b, max, min, wa); if self.win != old { let j = self.win.json().to_string(); std::thread::spawn(move || { let _ = std::fs::create_dir_all(paths::state()); let _ = rc_core::fsio::write(&winstate::file(), j.as_bytes()); }); } }
    }
    /// Closing: every text is saved first; never a dialog when the installer or Windows asks. After 12 s at most, what could
    /// not be saved goes to the recovery folder.
    fn closing(&mut self, ctx: &Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.close_ok { ctx.send_viewport_cmd(ViewportCommand::CancelClose); self.dlgs.update.installing = false; self.start_close(); }
        let Some(t) = self.closing else { return };
        // never leave in the middle of a merge or push: git may still be writing
        let dirs: Vec<_> = self.projs.iter().filter(|p| p.ol.working()).map(|p| paths::expand(&p.dir)).collect();
        if !dirs.is_empty() && self.rest != Rest::Yes {
            self.finishing = true; if self.g.now - t > SYNC_LIMIT && self.rest == Rest::Unknown { self.rest = Rest::Asked; self.jobs.spawn(move || Msg::Rest(dirs.iter().all(|d| at_rest(d)))); }
            return ctx.request_repaint_after_secs(0.05);
        }
        if std::mem::take(&mut self.finishing) { rc_ui::overlay::modal_closed(ctx, "finishing"); self.closing = Some(self.g.now); return ctx.request_repaint(); }   // the time for saving starts now
        for p in self.projs.iter_mut().filter(|p| !p.ol.working()) { p.flush(); }
        if self.dlgs.update.installing {
            let ok = self.projs.iter().all(|p| p.settled()); let r = match step(ok, if ok { self.projs.iter().map(|p| p.unsaved()).sum() } else { 0 }, self.g.now - t) { Step::Wait => return ctx.request_repaint_after_secs(0.03), Step::Stop => Err("Not every file could be saved — the update was not installed".into()), Step::Install => self.dlgs.update.up.install() };
            self.dlgs.update.installing = false; if let Err(e) = r { self.closing = None; self.rest = Rest::Unknown; return self.g.toast(e); }
        }
        if self.projs.iter().all(|p| p.settled()) || self.g.now - t > 12.0 { for p in &mut self.projs { p.keep_unsaved(); p.shutdown(&mut self.g); } self.close_ok = true; self.closing = None; ctx.send_viewport_cmd(ViewportCommand::Close); } else { ctx.request_repaint_after_secs(0.03); }
    }
    /// The ✕ of our own title bar: projects with changes that are not on Overleaf ask first, one after the other. (The installer,
    /// Windows and Alt+F4 close without a question: everything is saved on the disk and goes to Overleaf the next time.)
    fn ask_close(&mut self) { self.ask = self.projs.iter().filter(|p| p.ol.linked()).map(|p| p.id).collect(); if self.projs.iter().any(|p| p.ol.working()) { self.g.toast("Finishing the Overleaf sync…"); } if self.ask.is_empty() { self.start_close(); } }
    fn asking(&mut self) {
        while let Some(&id) = self.ask.first() { let Some(i) = self.at(id) else { self.ask.remove(0); continue }; let o = &mut self.projs[i].ol; match o.may.take() { None => return o.ask(), Some(false) => return self.ask.clear(), Some(true) => { self.ask.remove(0); if self.ask.is_empty() { self.start_close(); } } } }
    }
    fn start_close(&mut self) { if self.closing.is_none() { self.closing = Some(self.g.now); self.g.ctx.request_repaint(); } }
    fn theme(&mut self, ctx: &Context) { let dark = ctx.system_theme().is_none_or(|t| t == egui::Theme::Dark); let t = Theme::from_settings(&self.g.s, dark); if self.look.0 != Some(t) { self.look = (Some(t), dark); rc_ui::set_theme(ctx, t); } }

    fn finishing_ui(&self, ctx: &Context) {
        if self.finishing { rc_ui::modal(ctx, "finishing", 340.0, |ui| { ui.horizontal(|ui| { rc_ui::spinner(ui, 18.0); ui.add_space(6.0); ui.label(RichText::new("Finishing the Overleaf sync…").font(rc_ui::font(13.5))); }); }); }
    }
    fn lost_ui(&mut self, ctx: &Context) {
        if self.lost.is_empty() || self.dialog_open() { return; } let mut res = None;
        rc_ui::modal(ctx, "lost", 560.0, |ui| {
            rc_ui::overlay::dlg_title(ui, "Unsaved text was recovered"); rc_ui::muted(ui, "rustyCortex did not end normally last time. These texts were not saved:", 13.0);
            for l in &self.lost { ui.label(RichText::new(paths::tilde(&l.path)).font(rc_ui::mono(12.0))); }
            ui.add_space(6.0); rc_ui::muted(ui, "“Save beside the files” writes each text next to its file as “….recovered.…”; the files themselves stay as they are.", 12.0); ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| { let q = rc_ui::Btn::primary("Save beside the files").show(ui); self.g.name(|| "lostSave".into(), q.rect); if q.clicked() { res = Some(true); } if rc_ui::Btn::new("Discard").show(ui).clicked() { res = Some(false); } });
        });
        if let Some(save) = res { let l = std::mem::take(&mut self.lost); rc_ui::overlay::modal_closed(ctx, "lost"); if save { self.g.toast(format!("{} recovered file(s) saved", l.len())); }
            std::thread::spawn(move || for l in l { if save { let p = std::path::PathBuf::from(&l.path); let (s, e) = (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default()); let mut to = p.with_file_name(format!("{s}.recovered{e}")); let mut n = 2; while to.exists() { to = p.with_file_name(format!("{s}.recovered{n}{e}")); n += 1; } if rc_core::fsio::write(&to, l.text.as_bytes()).is_err() { continue; } } let _ = std::fs::remove_file(&l.file); }); }
    }
}
/// Shows a file (selected) or folder in the file manager.
pub fn explorer(p: std::path::PathBuf) { std::thread::spawn(move || {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; let s = p.to_string_lossy().replace('/', "\\"); let _ = std::process::Command::new("explorer").raw_arg(if p.is_dir() { format!("\"{s}\"") } else { format!("/select,\"{s}\"") }).spawn(); }
    #[cfg(not(windows))]
    { let d = if p.is_dir() { p } else { p.parent().map(Into::into).unwrap_or(p) }; let _ = std::process::Command::new("xdg-open").arg(d).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(); }
}); }

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        if raw.viewport_id != ViewportId::ROOT { return; }   // the PDF window has its own keys
        if let Some(t) = &mut self.test { t.input(raw); }
        // window edges: the press belongs to resizing, not to the widget below
        let v = raw.viewport().clone(); let free = !v.maximized.unwrap_or(false) && !v.fullscreen.unwrap_or(false); let r = ctx.content_rect();
        if free && self.test.is_none() { raw.events.retain(|e| match e { Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } if let Some(d) = titlebar::edge(*pos, r) => { ctx.send_viewport_cmd(ViewportCommand::BeginResize(d)); false } _ => true }); }
        let ev = std::mem::take(&mut raw.events); raw.events = ev.into_iter().filter(|e| match e { Event::Key { key, pressed: true, modifiers, .. } => { let again = !self.down.insert(*key); !self.shortcut(*key, *modifiers, again) } Event::Key { key, .. } => { self.down.remove(key); true } Event::WindowFocused(_) => { self.down.clear(); true } _ => true }).collect();
        let q = !self.g.home && self.g.split.is_none() && !self.dialog_open() && self.g.menu.is_none() && self.sw.is_none() && self.g.active.and_then(|a| self.at(a)).is_some_and(|i| self.projs[i].in_editor(ctx));
        let mut c = self.ctrl; for e in &raw.events { if let Event::ModifiersChanged(m) = e { c = m.command; } } if self.ctrl && !c { self.end_switch(true); } self.ctrl = c; if raw.events.iter().any(|e| matches!(e, Event::WindowFocused(false))) { self.end_switch(false); }
        if q { self.typing.take(raw); }
    }
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let typed = self.typing.give(ctx);
        if self.quiet && ctx.input(|i| i.time) - self.g.now < 0.2 && !typed && !ctx.requested_repaint_last_pass() && ctx.input(|i| i.events.is_empty()) && let Some(s) = &self.stale { s.lock().check = true; } self.quiet = typed;
        // diagnosis: which frame was painted for what (`RUSTYCORTEX_TRACE=1`)
        if self.trace { let ev: Vec<_> = ctx.input(|i| i.events.iter().map(|e| format!("{e:?}").split(['(', ' ']).next().unwrap_or("").to_string()).collect()); eprintln!("frame {} {:.3} {ev:?} {:?}", self.frames, ctx.input(|i| i.time), ctx.repaint_causes().iter().map(|c| c.to_string()).collect::<Vec<_>>()); }
        self.frames += 1; self.g.now = ctx.input(|i| i.time); self.g.focus = ctx.input(|i| i.focused); self.before = self.g.active.filter(|_| typed).and_then(|a| self.at(a)).map(|i| self.projs[i].around());
        if self.g.focus && !self.was_focused { for p in &mut self.projs { p.focused(); } } self.was_focused = self.g.focus;
        self.g.modal = self.dialog_open(); self.theme(ctx); self.poll(ctx);
        if let Some(mut t) = self.test.take() { t.step(ctx, self); if t.failed.is_some() { self.failed.store(true, Ordering::Relaxed); } self.test = Some(t); }
        if self.quit { self.quit = false; self.start_close(); }
        self.acts(); self.sync_tabs(); self.g.tick(); self.track(ctx); self.asking(); self.closing(ctx);
        let name = self.g.active.filter(|_| !self.g.home).and_then(|a| self.at(a)).map(|i| self.projs[i].name.clone()); let t = name.map_or(rc_core::APP.to_string(), |n| format!("{n} — {}", rc_core::APP)); if t != self.shown_title { ctx.send_viewport_cmd(ViewportCommand::Title(t.clone())); self.shown_title = t; }
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone(); let r = ctx.content_rect(); if let Some(n) = &mut self.g.names { n.clear(); } self.g.narrow = r.width();
        // another project fades in (220 ms), not side by side
        let f = self.g.active.filter(|_| !self.g.home && self.g.split.is_none()); if f != self.front.0 { self.front = (f, self.g.now); } if f.is_some() && !self.g.calm { let k = ((self.g.now - self.front.1) / 0.22) as f32; if k < 1.0 { ui.set_opacity(emath::easing::cubic_out(k.max(0.0))); ctx.request_repaint(); } }
        if self.g.home || self.projs.is_empty() { let c = self.dlgs.open(); self.home.ui(ui, r, &mut self.g, &mut self.strip, self.dlgs.update.status(), c); }
        else if let Some((a, b)) = self.g.split && let (Some(a), Some(b)) = (self.at(a), self.at(b)) { self.split_ui(ui, r, a, b); }
        else if let Some(i) = self.g.active.and_then(|a| self.at(a)) { self.projs[i].ui(ui, r, &mut self.g, &mut self.strip); }
        for p in &mut self.projs { p.overlays(&ctx, &mut self.g); }
        if self.dlgs.ui(&ctx, &mut self.g, &self.projs) { if self.g.home { self.home.focus(); } else if let Some(i) = self.g.active.and_then(|a| self.at(a)) { self.projs[i].focus(&mut self.g); } }
        rc_dialogs::ghosts(&ctx);
        self.lost_ui(&ctx); self.finishing_ui(&ctx);
        if let Some((id, mut m)) = self.g.menu.take() { match m.show(&ctx) { None => { if let Some(n) = &mut self.g.names { n.push(("menu".into(), Rect::NOTHING)); } self.g.menu.get_or_insert((id, m)); } Some(rc_ui::menu::MenuResult::Chosen(a)) => self.g.act(id, a), Some(_) => ctx.request_repaint() } }
        if let Some(mut s) = self.sw.take() { let e = s.ui(&ctx, &mut self.g); self.sw = Some(s); if let Some(ok) = e { self.end_switch(ok); } }
        self.g.toast.ui(&ctx);
        let t = self.shown_title.clone(); if self.title.ui(&ctx, &t, frame.winit_window()) { self.ask_close(); } let c = self.title.close; self.g.name(|| "tbClose".into(), c);
        let v = ctx.input(|i| (i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false), i.pointer.latest_pos())); if !v.0 && let Some(d) = v.1.and_then(|p| titlebar::edge(p, r)) { ctx.set_cursor_icon(titlebar::edge_cursor(d)); }
        if self.acts() { self.sync_tabs(); ctx.request_repaint(); }
        // typed: one more frame only if something drawn before the editor has to change (dot of the tab, status)
        if let Some(b) = self.before.take() && let Some(i) = self.g.active.and_then(|a| self.at(a)) { self.projs[i].arm(&self.g); if self.projs[i].around() != b { self.quiet = false; ctx.request_repaint_after(std::time::Duration::from_millis(1)); } }
    }
    fn clear_color(&self, _: &Visuals) -> [f32; 4] { self.look.0.map_or([0.07, 0.07, 0.08, 1.0], |t| Rgba::from(t.bg).to_array()) }
    fn on_exit(&mut self) { for p in &mut self.projs { p.keep_unsaved(); } self.g.finish(); }
}
impl App {
    /// Two projects side by side: one toolbar and one file panel, both of the project in use.
    fn split_ui(&mut self, ui: &mut Ui, r: Rect, a: usize, b: usize) {
        let ctx = ui.ctx().clone(); let t = rc_ui::th(&ctx); let act = if self.g.active == Some(self.projs[b].id) { b } else { a };
        let top = Rect::from_min_size(r.min, vec2(r.width(), crate::topbar::TOP)); crate::topbar::ui(ui, top, &mut self.projs[act], &mut self.g, &mut self.strip); self.projs[act].general_at(ui, top, &mut self.g);
        let mut r = Rect::from_min_max(pos2(r.left(), top.bottom()), r.max); if self.projs[act].comp.no_tex { r.min.y = self.projs[act].no_tex(ui, r, &mut self.g); }
        let side = split_side(&self.g.s, r.width()); let x0 = r.left() + side; let w = r.width() - side; let pc = self.g.s.split_w.as_f64().unwrap_or(50.0) as f32; let x1 = (x0 + w * pc / 100.0).min(r.right() - 240.0).max(x0 + 240.0).round();
        // the project under a press is the one in use from now on
        let press = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()).filter(|p| ctx.layer_id_at(*p).is_none_or(|l| l == ui.layer_id()));
        for (i, l, rt) in [(a, x0, x1), (b, x1, r.right())] {
            let h = Rect::from_min_max(pos2(l, r.top()), pos2(rt, r.bottom())); self.g.name(|| (if i == a { "half:a" } else { "half:b" }).into(), h); self.projs[i].body(ui, h, &mut self.g);
            if i != act && press.is_some_and(|p| h.contains(p) && (p.x - x1).abs() > 4.5) { self.g.act(0, Act::Focus(self.projs[i].id)); ctx.request_repaint(); }
        }
        let (l, rt) = if act == a { (x0, x1) } else { (x1, r.right()) }; ui.painter().rect_stroke(Rect::from_min_max(pos2(l, r.top()), pos2(rt, r.bottom())), 0.0, Stroke::new(2.0, rc_ui::alpha(t.acc, 0.4)), StrokeKind::Inside);
        if side > 0.0 {
            let x = Rect::from_min_size(r.min, vec2(side, r.height())); let mut u = ui.new_child(UiBuilder::new().id_salt("splitside").max_rect(x)); u.set_clip_rect(x.intersect(u.clip_rect())); self.projs[act].side_ui(&mut u, x, &mut self.g); self.projs[act].general_at(&u, x, &mut self.g); ui.painter().vline(x.right() - 0.5, x.y_range(), Stroke::new(1.0, t.line));
            let grip = Rect::from_min_max(pos2(x.right() - 4.0, x.top()), pos2(x.right() + 4.0, x.bottom())); if let Some(m) = divider(ui, "sgrip", grip, &mut self.g) { let w = m.min(r.width() * 0.35).max(170.0).round(); self.g.s.split_side = json!({"hidden": false, "w": w}); self.g.save(); ctx.request_repaint(); }
        }
        let gut = Rect::from_min_max(pos2(x1 - 4.5, r.top()), pos2(x1 + 4.5, r.bottom())); ui.painter().vline(x1, r.y_range(), Stroke::new(1.0, t.line2));
        if let Some(m) = divider(ui, "sgut", gut, &mut self.g) { self.g.s.split_w = json!(((m - x0) / w * 100.0).clamp(25.0, 80.0)); self.g.save(); ctx.request_repaint(); }
    }
}
/// Width of the shared file panel of the side-by-side view, 0 when it is folded.
pub fn split_side(s: &Settings, width: f32) -> f32 { if s.split_side["hidden"].as_bool().unwrap_or(false) { 0.0 } else { (s.split_side["w"].as_f64().unwrap_or(240.0) as f32).min((width * 0.35).round()) } }
/// Vertical divider; the x position of the mouse while it is dragged.
fn divider(ui: &mut Ui, id: &str, r: Rect, g: &mut G) -> Option<f32> {
    let q = ui.interact(r, Id::unique(id), Sense::drag()); g.name(|| id.into(), r); if !q.hovered() && !q.dragged() { return None; }
    ui.ctx().set_cursor_icon(CursorIcon::ResizeColumn); ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(3.0, r.height())), 2.0, rc_ui::th(ui.ctx()).acc); q.dragged().then(|| q.interact_pointer_pos()).flatten().map(|p| p.x)
}
impl testing::Host for App {
    fn state(&mut self) -> Value {
        let act = self.g.active.and_then(|a| self.at(a)); let p = act.map(|i| self.projs[i].state()).unwrap_or(Value::Null);
        json!({"stale": self.stale.as_ref().map(|s| s.lock().found.clone()), "compared": self.stale.as_ref().map(|s| s.lock().checked), "home": self.g.home, "dlg": self.dlgs.name(), "home_dlg": self.home.dialog_open(), "tabs": self.projs.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), "active": act.map(|i| self.projs[i].name.clone()), "split": self.g.split.is_some(), "splits": self.g.split.map(|(a, b)| [a, b].map(|x| self.at(x).map(|i| self.projs[i].name.clone()))), "split_side": self.g.s.split_side, "split_w": self.g.s.split_w, "toast": self.g.toast.text(), "toasts": self.g.toast_log, "finishing": self.finishing, "title": self.shown_title, "titlebar": self.title.slide.on, "menu": self.g.menu.is_some(), "switcher": self.sw.as_ref().map(|s| s.list[s.i].label.clone()), "switcher_list": self.sw.as_ref().map(|s| s.list.iter().map(|e| format!("{}/{}", e.group, e.label)).collect::<Vec<_>>()), "frames": self.frames, "p": p, "theme": self.look.0.map(|t| t.name), "lost": self.lost.len(), "gone": self.home.gone.len(), "sel": self.g.sel.len()})
    }
    fn place(&self, n: &str) -> Option<Rect> { self.g.names.as_ref()?.iter().rev().find(|x| x.0 == n).map(|x| x.1) }
    fn idle(&mut self) -> bool { self.opening.is_empty() && self.projs.iter().all(|p| p.idle()) && !self.folder_open && !self.dlgs.busy() && !self.home.loading() }
    fn command(&mut self, k: &str, v: &Value) -> Result<bool, String> {
        match k {
            "open" => self.g.act(0, Act::OpenProject(v.as_str().unwrap_or("").into())),
            "settings" => { let mut j = serde_json::to_value(&self.g.s).map_err(|e| e.to_string())?; for (k, x) in v.as_object().into_iter().flatten() { j[k] = x.clone(); } self.g.s = Settings::parse(&j.to_string()).ok_or("bad settings")?; self.g.save(); }
            "update_ready" => self.dlgs.update.up.set_status(rc_update::Status { state: rc_update::State::Ready, version: "9.9.9".into(), ..Default::default() }),
            "hold_saves" => self.g.hold_saves = true, "close" => self.start_close(), "panic" => panic!("test"),
            _ => { let Some(i) = self.g.active.and_then(|a| self.at(a)) else { return Err(format!("unknown step {k}")) }; return self.projs[i].command(k, v, &mut self.g); }
        }
        Ok(true)
    }
    fn quit(&mut self) { self.quit = true; }
}
