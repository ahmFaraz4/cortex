mod common;
use common::*;
use egui::*;
use egui_kittest::{kittest::Queryable, Harness};
use rc_core::{Settings, Waker};
use rc_dialogs::*;
use rc_lang::Lang;
use rc_update::{Http, State, Status, Updater};
use std::sync::{Arc, Once};

struct Offline;
impl Http for Offline { fn get(&self, _: &str, _: u64, _: &mut dyn FnMut(u64, u64)) -> Result<Vec<u8>, String> { Err("No connection to GitHub.".into()) } }
struct St { s: Settings, up: Updater, dlg: Option<SettingsDlg>, dict: Option<DictDlg>, lang: Lang, token: bool, acc: Account, project: Option<(String, String)>, tab: Tab, ev: Vec<SettingsEvent>, saved: Option<SettingsSaved>, cancelled: bool }
type H = Harness<'static, St>;
fn open(style: &str, tab: Tab, f: impl FnOnce(&mut St)) -> H {
    static HOME: Once = Once::new(); HOME.call_once(|| { let d = tmp("sethome"); unsafe { std::env::set_var("HOME", &d); std::env::set_var("USERPROFILE", &d); } });
    let s = Settings { theme: if style == "slate" { "dark" } else { "light" }.into(), ..Default::default() };
    let mut st = St { s, up: Updater::with(Waker::none(), Arc::new(Offline), "0.1.0", None, tmp("up")), dlg: None, dict: None, lang: Lang::new(Waker::none()), token: false, acc: Account::SignedOut, project: None, tab, ev: vec![], saved: None, cancelled: false }; f(&mut st); let mut first = true;
    win(style, [1440.0, 900.0], st, move |ui, st| {
        let ctx = ui.ctx().clone(); if std::mem::take(&mut first) { let mut d = SettingsDlg::new(&ctx, &st.s, st.project.clone()); d.open_tab(st.tab); st.dlg = Some(d); }
        st.up.poll(); let n = st.ev.len();
        if let Some(d) = &mut st.dlg { let mut cx = SettingsCx { settings: &mut st.s, updater: &mut st.up, words: st.lang.user_words().len(), token: st.token, account: &st.acc, overleaf: true }; match d.ui(&ctx, &mut cx, &mut st.ev) { DlgResult::Open => {} DlgResult::Cancel => { st.dlg = None; st.cancelled = true; } DlgResult::Ok(s) => { st.dlg = None; st.saved = Some(s); } } }
        for e in st.ev[n..].iter() { match e { SettingsEvent::Look => rc_ui::set_theme(&ctx, rc_ui::Theme::from_settings(&st.s, true)), SettingsEvent::OpenDictionary => st.dict = Some(DictDlg::default()), _ => {} } }
        if let Some(d) = &mut st.dict && d.ui(&ctx, &st.lang) != DlgResult::Open { st.dict = None; }
    })
}
#[test]
fn pictures() {
    for style in ["slate", "stone"] {
        for (t, n) in [(Tab::Appearance, "appearance"), (Tab::Editor, "editor"), (Tab::Compiling, "compiling"), (Tab::Overleaf, "overleaf"), (Tab::Updates, "updates"), (Tab::Projects, "projects")] {
            let mut h = open(style, t, |s| { s.up.set_status(Status { state: State::Downloading, current: "0.1.0".into(), version: "0.2.0".into(), percent: 42, ..Default::default() }); if style == "stone" { s.token = true; s.acc = Account::SignedIn("me@example.org".into()); s.project = Some(("Thesis".into(), String::new())); } });
            shot(&mut h, &format!("settings-{n}-{style}.png"));
            if n == "appearance" { hover(&mut h, pos2(800.0, 500.0)); h.event(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -900.0), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: Modifiers::NONE }); h.run_steps(40); shot(&mut h, &format!("settings-appearance2-{style}.png")); }
            if n == "editor" { for w in ["pendulum", "siunitx", "cortex"] { h.state().lang.add_user_word(w); } h.run_steps(2); let l = h.query_all_by_label_contains("My dictionary… (").next().unwrap().rect().center(); click_at(&mut h, l); shot(&mut h, &format!("dictionary-{style}.png")); }
        }
    }
}
#[test]
fn look_is_live_and_cancel_restores() {
    let mut h = open("slate", Tab::Appearance, |_| {}); click(&mut h, "Jade"); assert_eq!((h.state().s.ui_dark.as_str(), h.state().s.theme.as_str()), ("jade", "dark")); assert!(h.state().ev.contains(&SettingsEvent::Look));
    click(&mut h, "Mist"); assert_eq!((h.state().s.ui_light.as_str(), h.state().s.theme.as_str()), ("mist", "light")); click(&mut h, "Match Windows"); click(&mut h, "Ember"); assert_eq!(h.state().s.theme, "system");
    h.state_mut().ev.clear(); key(&mut h, Key::Escape); assert!(h.state().cancelled); assert_eq!(h.state().ev, [SettingsEvent::Look]); assert_eq!(h.state().s, Settings::default());
}
#[test]
fn save_takes_the_form() {
    let mut h = open("slate", Tab::Editor, |s| s.project = Some(("Thesis".into(), "xelatex".into()))); click(&mut h, "Autocorrect"); click(&mut h, "Color bracket pairs"); assert!(h.state().s.autocorrect);
    click(&mut h, "Compiling"); click(&mut h, "Show build folder in file tree"); let r = h.get_by_label("Auto-compile delay").rect(); click_at(&mut h, r.right_center() - vec2(3.0, 0.0)); key(&mut h, Key::ArrowLeft);
    h.state_mut().s.last = "changed meanwhile".into(); click(&mut h, "Save"); let s = &h.state().s; assert!(!s.autocorrect && s.brackets == Some(false) && s.show_build && s.words); assert_eq!((s.delay, s.last.as_str()), (2900, "changed meanwhile")); assert_eq!(h.state().saved, Some(SettingsSaved { project_engine: None }));
}
#[test]
fn choices_in_lists() {
    let mut h = open("slate", Tab::Compiling, |s| s.project = Some(("Thesis".into(), "xelatex".into())));
    let pick = |h: &mut H, list: &str, l: &str| { click(h, list); h.run_steps(5); click(h, l); h.run_steps(5); };
    pick(&mut h, "Default compiler", "LuaLaTeX"); assert_eq!(h.state().s.engine, "pdflatex"); pick(&mut h, "Compiler for “Thesis”", "Same as default"); click(&mut h, "Save");
    assert_eq!((h.state().s.engine.as_str(), h.state().saved.clone()), ("lualatex", Some(SettingsSaved { project_engine: Some(String::new()) })));
}
#[test]
fn overleaf_updates_tools() {
    let mut h = open("slate", Tab::Overleaf, |s| s.token = true); for l in ["Replace token…", "Remove", "Sign in…"] { click(&mut h, l); } assert_eq!(h.state().ev, [SettingsEvent::EnterToken, SettingsEvent::RemoveToken, SettingsEvent::SignIn]); assert!(!has(&h, "Sign out"));
    click(&mut h, "Updates"); click(&mut h, "Check for updates"); until(&mut h, |h| h.state().up.status().state == State::Error); assert!(has(&h, "Try again"));
    h.state_mut().up.set_status(Status { state: State::Ready, version: "0.2.0".into(), ..Default::default() }); h.run_steps(3); click(&mut h, "Restart & update"); assert_eq!(h.state().ev.last(), Some(&SettingsEvent::InstallUpdate));
    click(&mut h, "Projects"); click(&mut h, "Check installation"); until(&mut h, |h| matches!(h.state().ev.last(), Some(SettingsEvent::Tex(_))));
}
#[test]
fn dictionary() {
    let mut h = open("slate", Tab::Editor, |s| { s.dict = Some(DictDlg::default()); }); text(&mut h, "Dosis, Strahl"); key(&mut h, Key::Enter); assert!(["dosis", "strahl"].iter().all(|w| h.state().lang.user_words().iter().any(|x| x == w)));
    text(&mut h, "Foton"); click(&mut h, "Add"); click(&mut h, "Remove dosis"); let w = h.state().lang.user_words(); assert!(w.contains(&"foton".into()) && !w.contains(&"dosis".into()));
    key(&mut h, Key::Escape); assert!(h.state().dict.is_none() && h.state().dlg.is_some());   // only the upper one closes
}
