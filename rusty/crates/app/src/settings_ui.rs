//! The dialogs that lie above Home and the projects: Settings, new project, import, projects, dictionary.
use crate::{g::*, proj::Proj, update_ui::Update};
use egui::Context;
use rc_dialogs::*;
use rc_core::Jobs;
use rc_review_ui::{sign_in_toast, CloneDlg, TokenDlg};

/// Whether this build offers Overleaf (tests get it with a local stand-in, see `ol::services`).
pub const OVERLEAF: bool = false;

enum Top { Settings(Box<SettingsDlg>), New(Box<NewProjectDlg>), Import(Box<ImportDlg>), Projects(Box<ProjectsDlg>), Clone(Box<CloneDlg>) }
/// What Settings show about Overleaf, found out on threads.
enum Web { Token(bool), Account(Account), Signed(Result<Option<String>, String>), Out }
pub struct Dialogs { top: Option<Top>, /// the project it was opened in
    pid: Option<u64>, /// opened from the list of projects: "Back" returns there
    back: bool, dict: Option<DictDlg>, /// for the dictionary while no project is open
    lang: Option<rc_lang::Lang>, pub update: Update, pub sys: Sys, web: Jobs<Web>, token: bool, account: Account, /// above Settings
    ask_token: Option<TokenDlg> }
pub fn home_action(g: &mut G, a: HomeAction) {
    match a {
        HomeAction::Open(p) => g.act(0, Act::OpenProject(p)), HomeAction::NewProject | HomeAction::Templates => g.act(0, Act::NewProject), HomeAction::OpenFolder => g.act(0, Act::OpenFolder), HomeAction::Settings => g.act(0, Act::Settings(None)),
        HomeAction::ShowFolder(p) => g.act(0, Act::Explorer(p)), HomeAction::Url(u) => g.ctx.open_url(egui::OpenUrl::new_tab(u)), HomeAction::Toast(t) => g.toast(t), HomeAction::Save => g.save(), HomeAction::Overleaf => g.act(0, Act::CloneProject)
    }
}
/// Native file dialogs. In a test the next line of `picks.txt` in the test folder is the answer.
pub fn sys(test: bool) -> Sys {
    if !test { return Sys::default(); } let n = std::sync::atomic::AtomicUsize::new(0);
    Sys::new(move |_| { let d = std::path::PathBuf::from(std::env::var_os("RUSTYCORTEX_TEST_DIR")?); let t = std::fs::read_to_string(d.join("picks.txt")).ok()?; let l = t.lines().nth(n.fetch_add(1, std::sync::atomic::Ordering::SeqCst))?; (!l.is_empty()).then(|| d.join(l)) })
}
impl Dialogs {
    pub fn new(g: &G, sys: Sys) -> Dialogs { Dialogs { top: None, pid: None, back: false, dict: None, lang: None, update: Update::new(g), sys, web: Jobs::new(g.waker.clone()), token: false, account: Account::Checking, ask_token: None } }
    pub fn open(&self) -> bool { self.top.is_some() || self.dict.is_some() }
    pub fn lang(&self) -> Option<&rc_lang::Lang> { self.lang.as_ref() }
    pub fn settings_open(&self) -> bool { matches!(self.top, Some(Top::Settings(_))) }
    /// Something runs whose result would get lost.
    pub fn busy(&self) -> bool { match &self.top { Some(Top::New(d)) => d.busy(), Some(Top::Import(d)) => d.busy(), Some(Top::Clone(d)) => d.busy(), _ => false } }
    /// Closes everything, like Cancel.
    pub fn cancel(&mut self, g: &mut G) { if self.busy() { return; } if let Some(Top::Settings(d)) = &self.top && d.cancel(&mut g.s) { g.save(); } self.top = None; self.dict = None; self.ask_token = None; }
    pub fn name(&self) -> Option<&'static str> { if self.dict.is_some() { return Some("dictionary"); } Some(match self.top.as_ref()? { Top::Settings(_) => "settings", Top::New(_) => "new", Top::Import(_) => "import", Top::Projects(_) => "projects", Top::Clone(_) => "clone" }) }

    /// `p`: the project in front, if one is shown.
    pub fn act(&mut self, a: Act, g: &mut G, p: Option<&Proj>) {
        if self.busy() { return; } let back = matches!(self.top, Some(Top::Projects(_))); let ctx = g.ctx.clone();
        if a == Act::Dictionary { self.dict = Some(DictDlg::default()); if p.is_none() && self.lang.is_none() { self.lang = Some(rc_lang::Lang::new(g.waker.clone())); } return; }
        self.cancel(g); self.pid = p.map(|p| p.id); self.back = back && matches!(a, Act::NewProject | Act::ImportProject);
        self.top = Some(match a {
            Act::Settings(t) => { let mut d = SettingsDlg::new(&ctx, &g.s, p.map(|p| (p.name.clone(), p.cfg.engine().unwrap_or("").into()))); if let Some(t) = t { d.open_tab(t); } self.look_up(g); Top::Settings(Box::new(d)) }
            Act::NewProject => Top::New(Box::new(NewProjectDlg::new(&ctx, &g.s, self.sys.clone()))), Act::ImportProject => { let mut d = ImportDlg::new(&ctx, self.sys.clone()); d.overleaf = g.sv.is_some(); Top::Import(Box::new(d)) }
            Act::CloneProject => match &g.sv { Some(s) => Top::Clone(Box::new(CloneDlg::new(&ctx, s.clone(), &g.s))), None => return },
            _ => Top::Projects(Box::new(ProjectsDlg::new(&ctx, &g.s, p.map(|p| (p.name.clone(), p.dir.clone())), self.sys.clone()))),
        });
    }
    /// Asks for the stored token and the account while Settings are open.
    fn look_up(&mut self, g: &G) {
        let Some(s) = g.sv.clone() else { return }; self.account = Account::Checking; let t = s.token.clone(); self.web.spawn(move || Web::Token(t.saved())); self.web.spawn(move || Web::Account(s.account()));
    }
    fn web(&mut self, g: &mut G) {
        for m in self.web.poll() { match m {
            Web::Token(t) => self.token = t, Web::Account(a) => self.account = a, Web::Signed(r) => { g.toast(sign_in_toast(&r)); if matches!(r, Ok(Some(_))) { g.act(0, Act::AccountChanged); } self.look_up(g); } Web::Out => { g.toast("Signed out of Overleaf in rustyCortex"); g.act(0, Act::AccountChanged); self.look_up(g); }
        } }
    }
    /// Draws them; true when the last one was closed.
    pub fn ui(&mut self, ctx: &Context, g: &mut G, projs: &[Proj]) -> bool {
        self.update.poll(g, self.settings_open()); self.web(g); if !self.open() { return false; } let mut out = vec![]; let p = self.pid.and_then(|i| projs.iter().find(|p| p.id == i)); let (mut close, mut next) = (false, None);
        let lang = match p.or(projs.first()) { Some(p) => p.lang.clone(), None => self.lang.get_or_insert_with(|| rc_lang::Lang::new(g.waker.clone())).clone() };
        match &mut self.top {
            None => {}
            Some(Top::Settings(d)) => {
                let mut ev = vec![]; let r = d.ui(ctx, &mut SettingsCx { settings: &mut g.s, updater: &mut self.update.up, words: lang.user_words().len(), token: self.token, account: &self.account, overleaf: g.sv.is_some() }, &mut ev);
                for e in ev { match e {
                    SettingsEvent::Look => { g.save(); ctx.request_repaint(); } SettingsEvent::OpenDictionary => self.dict = Some(DictDlg::default()), SettingsEvent::InstallUpdate => g.act(0, Act::InstallUpdate),
                    SettingsEvent::Tex(_) => { g.save(); g.act(0, Act::TexChanged); } SettingsEvent::EnterToken => self.ask_token = Some(TokenDlg::default()),
                    SettingsEvent::RemoveToken => if let Some(s) = &g.sv { let t = s.token.clone(); self.web.spawn(move || { t.clear(); Web::Token(t.saved()) }); g.toast("Overleaf token removed from this computer"); },
                    SettingsEvent::SignIn => if let Some(s) = g.sv.clone() { self.web.spawn(move || Web::Signed(s.sign_in())); }, SettingsEvent::SignOut => if let Some(s) = g.sv.clone() { self.web.spawn(move || { s.sign_out(); Web::Out }); },
                } }
                match r { DlgResult::Open => {} DlgResult::Cancel => close = true, DlgResult::Ok(s) => { close = true; g.save(); g.act(0, Act::SettingsSaved(self.pid, s.project_engine)); } }
            }
            Some(Top::New(d)) => match d.ui(ctx, &mut g.s, &mut out) { DlgResult::Open => {} DlgResult::Cancel => close = true, DlgResult::Ok(p) => { close = true; self.back = false; g.act(0, Act::OpenProject(p)); } },
            Some(Top::Import(d)) => match d.ui(ctx, &mut g.s, &mut out) { DlgResult::Open => {} DlgResult::Cancel => close = true, DlgResult::Ok(i) => { close = true; self.back = false; match i { Imported::Open(p) => g.act(0, Act::OpenProject(p)), Imported::Overleaf => g.act(0, Act::CloneProject) } } },
            Some(Top::Clone(d)) => match d.ui(ctx, &mut g.s) { DlgResult::Open => {} DlgResult::Cancel => { close = true; self.back = false; g.act(0, Act::ImportProject); } DlgResult::Ok(p) => { g.save(); next = Some(p); } },
            Some(Top::Projects(d)) => match d.ui(ctx, &mut g.s, &mut out) { DlgResult::Open => {} DlgResult::Cancel => close = true, DlgResult::Ok(c) => match c {
                Projects::Open(p) => { close = true; g.act(0, Act::OpenProject(p)); } Projects::Close => { close = true; if let Some(i) = self.pid { g.act(i, Act::CloseProject); } } Projects::New => g.act(0, Act::NewProject), Projects::Import => g.act(0, Act::ImportProject),
            } },
        }
        if let Some(p) = next { let mut d = ImportDlg::cloned(ctx, self.sys.clone(), p); d.overleaf = true; self.top = Some(Top::Import(Box::new(d))); }
        for a in out { home_action(g, a); }
        if close { self.top = None; if std::mem::take(&mut self.back) { g.act(0, Act::Projects); } }
        if let (Some(d), Some(s)) = (&mut self.ask_token, &g.sv) { match d.ui(ctx, s) { DlgResult::Open => {} DlgResult::Cancel => self.ask_token = None, DlgResult::Ok(()) => { self.ask_token = None; self.token = true; g.toast("Overleaf token saved"); g.act(0, Act::AccountChanged); } } }
        if let Some(d) = &mut self.dict {
            // every open project has its own copy of the word list: all of them get the change, so none writes an old list
            let old = lang.user_words(); if !matches!(d.ui(ctx, &lang), DlgResult::Open) { self.dict = None; } let new = lang.user_words();
            if old != new { for l in projs.iter().map(|p| &p.lang).chain(&self.lang) { let have = l.user_words(); for w in new.iter().filter(|w| !old.contains(w) && !have.contains(w)) { l.add_user_word(w); } for w in old.iter().filter(|w| !new.contains(w) && have.contains(w)) { l.remove_user_word(w); } } }
        }
        !self.open()
    }
}
