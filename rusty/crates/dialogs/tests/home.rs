mod common;
use common::*;
use egui::*;
use rc_core::{settings::Recent, util, Settings};
use rc_dialogs::*;
use std::{path::Path, sync::{Arc, Mutex}};

struct St { s: Settings, home: Option<Home>, up: rc_update::Status, sys: Sys, got: Vec<HomeAction> }
type H = egui_kittest::Harness<'static, St>;
fn recent(d: &Path, n: &str, ago_h: f64) -> Recent { Recent { path: rc_core::paths::norm(&d.join(n)), name: n.into(), t: util::now_ms() - ago_h * 3.6e6 } }
fn start(style: &str, d: &Path, sys: Sys) -> H {
    for n in ["Thesis", "Lab report", "Poster"] { put(&d.join(n), "main.tex", DOC); } put(&d.join("Thesis"), ".git/cortex-sync.json", "{\"projectId\":\"abc123\"}"); put(&d.join("Thesis"), "build/main.pdf", "%PDF");
    put(&d.join("Moved here"), "main.tex", DOC);
    let s = Settings { recent: vec![recent(d, "Thesis", 0.01), recent(d, "Lab report", 30.0), recent(d, "Poster", 80.0), recent(d, "Moved", 3000.0)], ..Default::default() };
    let st = St { s, home: None, up: rc_update::Status { unsupported: Some("x".into()), ..Default::default() }, sys, got: vec![] };
    let mut h = win(style, [1440.0, 900.0], st, |ui, st| {
        let home = st.home.get_or_insert_with(|| { let mut h = Home::new(ui.ctx(), "", st.sys.clone()); h.names = Some(vec![]); h });
        home.set_tex(TexState::Found("TeX Live 2025".into()));
        let r = ui.ctx().content_rect(); let mut u = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(0.0, 46.0), r.max)));
        let a = home.ui(&mut u, &mut HomeCx { settings: &mut st.s, update: &st.up, icon: None, covered: false, overleaf: true }); st.got.extend(a);
    });
    for _ in 0..60 { h.step(); std::thread::sleep(std::time::Duration::from_millis(5)); } h
}
fn place(h: &H, n: &str) -> Rect { h.state().home.as_ref().unwrap().names.as_ref().unwrap().iter().find(|x| x.0 == n).unwrap_or_else(|| panic!("no {n}")).1 }
fn press(h: &mut H, n: &str) { let c = place(h, n).center(); click_at(h, c); }
fn icon(h: &mut H, proj: &str, tip: &str) { let c = place(h, &format!("project:{proj}")).left_center() + vec2(200.0, 0.0); hover(h, c); h.run_steps(30); press(h, &format!("{tip}:{proj}")); }
fn toasted(h: &H, s: &str) -> bool { h.state().got.iter().any(|a| matches!(a, HomeAction::Toast(t) if t.contains(s))) }
fn none() -> Sys { Sys::new(|_| None) }

#[test]
fn pictures() {
    for style in ["slate", "stone"] {
        let d = tmp("pic"); let mut h = start(style, &d, none()); shot(&mut h, &format!("home-{style}.png"));
        let c = place(&h, "project:Thesis").center(); hover(&mut h, c); shot(&mut h, &format!("home-hover-{style}.png"));
        icon(&mut h, "Thesis", "Copy project"); shot(&mut h, &format!("home-copy-{style}.png")); click(&mut h, "Cancel");
        press(&mut h, "project:Moved"); until(&mut h, |h| has(h, "Choose folder…")); shot(&mut h, &format!("home-missing-{style}.png"));
    }
}
#[test]
fn open_search_filter() {
    let d = tmp("open"); let mut h = start("slate", &d, none());
    press(&mut h, "project:Lab report"); assert_eq!(h.state().got, [HomeAction::Open(rc_core::paths::norm(&d.join("Lab report")))]);
    for (n, a) in [("new", HomeAction::NewProject), ("openFolder", HomeAction::OpenFolder), ("overleaf", HomeAction::Overleaf), ("templates", HomeAction::Templates), ("settings", HomeAction::Settings), ("tex", HomeAction::Settings)] { h.state_mut().got.clear(); press(&mut h, n); assert_eq!(h.state().got, [a]); }
    let shown = |h: &H| h.state().home.as_ref().unwrap().names.as_ref().unwrap().iter().filter_map(|x| x.0.strip_prefix("project:").map(String::from)).collect::<Vec<_>>();
    press(&mut h, "filter:Overleaf"); assert_eq!(shown(&h), ["Thesis"]); press(&mut h, "filter:Local"); assert_eq!(shown(&h).len(), 3); press(&mut h, "filter:All");
    press(&mut h, "search"); text(&mut h, "POST"); assert_eq!(shown(&h), ["Poster"]);
}
#[test]
fn archive_and_back() {
    let d = tmp("arch"); let mut h = start("slate", &d, none()); icon(&mut h, "Poster", "Archive (remove from list)");
    assert!(toasted(&h, "\"Poster\" archived. Its files stay on disk.")); assert_eq!(h.state().s.recent.len(), 3); assert!(d.join("Poster/main.tex").is_file());
    press(&mut h, "archived"); h.state_mut().got.clear(); press(&mut h, "project:Poster"); assert!(toasted(&h, "Restore the project")); icon(&mut h, "Poster", "Restore to recent list"); assert_eq!(h.state().s.recent.len(), 4);
}
#[test]
fn copy() {
    let d = tmp("copy"); let mut h = start("slate", &d, none()); icon(&mut h, "Thesis", "Copy project"); for _ in 0..20 { h.step(); std::thread::sleep(std::time::Duration::from_millis(5)); }
    text(&mut h, "Poster"); click(&mut h, "Copy"); until(&mut h, |h| has(h, "\"Poster\" already exists there. Choose another name."));
    h.key_press_modifiers(Modifiers::COMMAND, Key::A); h.run_steps(2); text(&mut h, "Second"); key(&mut h, Key::Enter); until(&mut h, |h| toasted(h, "(1 files)"));
    assert!(d.join("Second/main.tex").is_file() && !d.join("Second/.git").exists() && !d.join("Second/build").exists()); assert_eq!(h.state().s.recent[0].name, "Second"); assert_eq!(h.state().s.last, "");
}
#[test]
fn missing_folder() {
    let d = tmp("miss"); let to = d.join("Moved here"); let asked = Arc::new(Mutex::new(vec![])); let (a2, d2) = (asked.clone(), d.clone());
    let mut h = start("slate", &d, Sys::new(move |p| { let mut a = a2.lock().unwrap(); a.push(p.clone()); if a.len() == 1 { std::fs::create_dir_all(d2.join("empty")).unwrap(); Some(d2.join("empty")) } else { None } }));
    press(&mut h, "project:Moved"); until(&mut h, |h| has(h, "Choose folder…")); assert!(has(&h, "Moved here"));
    click(&mut h, "Choose folder…"); until(&mut h, |h| h.state().home.as_ref().unwrap().dialog_open() && has(h, &format!("No LaTeX document (\\documentclass) found in {}.", rc_core::paths::tilde(&rc_core::paths::norm(&d.join("empty"))))));
    assert!(matches!(&asked.lock().unwrap()[0], Pick::Folder { start, .. } if *start == d));
    click(&mut h, "Moved here"); until(&mut h, |h| h.state().got.contains(&HomeAction::Open(rc_core::paths::norm(&to)))); assert!(h.state().s.recent.iter().any(|r| r.name == "Moved here") && !h.state().s.recent.iter().any(|r| r.name == "Moved"));
}
#[test]
fn save_pdf() {
    let d = tmp("pdf"); let out = d.join("out.pdf"); let o = out.clone(); let mut h = start("slate", &d, Sys::new(move |p| { assert!(matches!(p, Pick::Save { name, .. } if name == "Thesis.pdf")); Some(o.clone()) }));
    icon(&mut h, "Thesis", "Download PDF"); until(&mut h, |h| toasted(h, "PDF saved: out.pdf")); assert_eq!(std::fs::read(out).unwrap(), b"%PDF");
    h.state_mut().got.clear(); icon(&mut h, "Thesis", "Open Overleaf project"); assert_eq!(h.state().got, [HomeAction::Url("https://www.overleaf.com/project/abc123".into())]);
}
