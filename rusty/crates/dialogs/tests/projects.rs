mod common;
use common::*;
use egui::*;
use egui_kittest::{kittest::Queryable, Harness};
use rc_core::{paths, settings::Recent, util, Settings};
use rc_dialogs::*;
use std::{path::{Path, PathBuf}, sync::Once};

#[derive(Default)]
struct St { s: Settings, new: Option<NewProjectDlg>, imp: Option<ImportDlg>, pro: Option<ProjectsDlg>, fig: Option<FigureDlg>, out: Vec<HomeAction>, made: Option<String>, imported: Option<Imported>, choice: Option<Projects>, figure: Option<FigureDone>, cancelled: bool }
type H = Harness<'static, St>;
fn home() { static HOME: Once = Once::new(); HOME.call_once(|| { let d = tmp("prohome"); unsafe { std::env::set_var("RUSTYCORTEX_HOME", &d); } rc_project::templates::install_templates().unwrap(); }); }
fn open(style: &str, s: Settings, make: impl FnOnce(&Context, &mut St) + 'static) -> H {
    let mut make = Some(make);
    win(style, [1440.0, 900.0], St { s, ..Default::default() }, move |ui, st| {
        let c = ui.ctx().clone(); if let Some(m) = make.take() { m(&c, st); }
        macro_rules! go { ($d:ident, $r:expr, $to:ident) => { if let Some(d) = &mut st.$d { match $r(d, &mut st.s, &mut st.out) { DlgResult::Open => {} DlgResult::Cancel => { st.$d = None; st.cancelled = true; } DlgResult::Ok(x) => { st.$d = None; st.$to = Some(x); } } } } }
        go!(new, |d: &mut NewProjectDlg, s, o| d.ui(&c, s, o), made); go!(imp, |d: &mut ImportDlg, s, o| d.ui(&c, s, o), imported); go!(pro, |d: &mut ProjectsDlg, s, o| d.ui(&c, s, o), choice); go!(fig, |d: &mut FigureDlg, _, _| d.ui(&c), figure);
    })
}
fn settle(h: &mut H) { for _ in 0..40 { h.step(); std::thread::sleep(std::time::Duration::from_millis(10)); } }
fn toasted(h: &H, s: &str) -> bool { h.state().out.iter().any(|a| matches!(a, HomeAction::Toast(t) if t.contains(s))) }
fn at(d: &Path) -> String { paths::norm(d) }
fn sys(l: Vec<Option<PathBuf>>) -> Sys { let l = std::sync::Mutex::new(l.into_iter()); Sys::new(move |_| l.lock().unwrap().next().flatten()) }
fn field(h: &mut H, label: &str, s: &str) { click(h, label); h.key_press_modifiers(Modifiers::COMMAND, Key::A); h.run_steps(2); text(h, s); }

#[test]
fn new_project() {
    home(); let d = tmp("new"); let s = Settings { last_loc: at(&d.join("semester")), ..Default::default() };
    for style in ["slate", "stone"] { let mut h = open(style, Settings { last_tpl: (style == "stone").then(|| "none".into()), root: "~/Projects".into(), ..Default::default() }, |c, s| s.new = Some(NewProjectDlg::new(c, &s.s, sys(vec![])))); settle(&mut h); shot(&mut h, &format!("new-project-{style}.png")); if style == "slate" { hover(&mut h, pos2(700.0, 600.0)); h.event(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -3000.0), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: Modifiers::NONE }); h.run_steps(40); shot(&mut h, "new-project2-slate.png"); } }
    let mut h = open("slate", s, |c, s| s.new = Some(NewProjectDlg::new(c, &s.s, sys(vec![])))); settle(&mut h);
    click(&mut h, "Create project"); assert!(toasted(&h, "Give the project a name"));
    field(&mut h, "Project name (folder)", "My lab: 3"); field(&mut h, "Header (large)", "University"); click(&mut h, "Create project"); until(&mut h, |h| has(h, "Create")); shot(&mut h, "new-project-location-slate.png");
    key(&mut h, Key::Escape); assert!(h.state().new.is_some()); click(&mut h, "Create project"); until(&mut h, |h| has(h, "Create")); click(&mut h, "Create"); until(&mut h, |h| h.state().made.is_some());
    let p = d.join("semester/My-lab-3"); assert_eq!(h.state().made, Some(at(&p))); assert!(p.join("main.tex").is_file()); let t = h.state().s.last_tpl.clone().unwrap(); assert_ne!(t, "none"); assert_eq!(h.state().s.tpl_values[&t]["HEADER_LARGE"], "University");
    let all = std::fs::read_to_string(p.join("titlepage.tex")).unwrap(); assert!(all.contains("University") && !all.contains("XXXXXXXXX"));
}
#[test]
fn new_empty_project_exists_already() {
    home(); let d = tmp("newe"); std::fs::create_dir_all(d.join("A")).unwrap(); let d2 = d.clone(); let mut h = open("slate", Settings::default(), move |c, s| s.new = Some(NewProjectDlg::new(c, &s.s, sys(vec![Some(d2)])))); settle(&mut h);
    click(&mut h, "No template"); text(&mut h, ""); field(&mut h, "Project name (folder)", "A"); click(&mut h, "Browse…"); settle(&mut h); click(&mut h, "Create project"); until(&mut h, |h| toasted(h, "A folder with that name already exists there")); assert!(h.state().new.is_some());
    field(&mut h, "Project name (folder)", "B"); click(&mut h, "Create project"); until(&mut h, |h| h.state().made.is_some()); assert!(std::fs::read_to_string(d.join("B/main.tex")).unwrap().starts_with("\\documentclass"));
}
#[test]
fn import_folder_and_zip() {
    home(); let d = tmp("imp"); let p = d.join("Optics"); put(&p, "main.tex", DOC); put(&p, "other.tex", DOC); put(&p, "main.aux", "x"); put(&p, "main.log", "x"); let (e, p2) = (d.join("empty"), p.clone()); std::fs::create_dir_all(&e).unwrap();
    for style in ["slate", "stone"] { let mut h = open(style, Settings::default(), |c, s| s.imp = Some(ImportDlg::new(c, sys(vec![])))); shot(&mut h, &format!("import-{style}.png")); }
    let mut h = open("slate", Settings::default(), move |c, s| s.imp = Some(ImportDlg::new(c, sys(vec![None, Some(e), Some(p2)]))));
    click(&mut h, "Project folder"); settle(&mut h); click(&mut h, "Project folder"); until(&mut h, |h| toasted(h, "No LaTeX document")); click(&mut h, "Project folder"); until(&mut h, |h| has(h, "Import & open")); shot(&mut h, "import-review-slate.png");
    click(&mut h, "Compiler"); h.run_steps(5); click(&mut h, "XeLaTeX"); click(&mut h, "Import & open"); until(&mut h, |h| h.state().imported.is_some()); assert_eq!(h.state().imported, Some(Imported::Open(at(&p)))); assert!(toasted(&h, "Imported — compiling with xelatex"));
    let c = std::fs::read_to_string(p.join(".cortex.json")).unwrap(); assert!(c.contains("xelatex") && c.contains("main.tex")); assert!(p.join("main.aux").is_file());   // the bin only when ticked
    // a stored (uncompressed) archive with one file, made by hand
    let z = d.join("From Overleaf.zip"); std::fs::write(&z, zip("main.tex", DOC.as_bytes())).unwrap(); let (z2, d2) = (z.clone(), d.clone());
    let mut h = open("slate", Settings::default(), move |c, s| s.imp = Some(ImportDlg::new(c, sys(vec![Some(z2), Some(d2)])))); click(&mut h, "Overleaf .zip"); until(&mut h, |h| has(h, "Import & open")); click(&mut h, "Import & open"); until(&mut h, |h| h.state().imported.is_some());
    assert_eq!(h.state().imported, Some(Imported::Open(at(&d.join("From Overleaf"))))); assert_eq!(h.state().s.last_loc, at(&d)); assert_eq!(std::fs::read_to_string(d.join("From Overleaf/main.tex")).unwrap(), DOC);
    let mut h = open("slate", Settings::default(), |c, s| s.imp = Some(ImportDlg::new(c, sys(vec![])))); click(&mut h, "Overleaf project, kept in sync"); assert_eq!(h.state().imported, Some(Imported::Overleaf));
}
fn zip(name: &str, data: &[u8]) -> Vec<u8> {
    let mut crc = !0u32; for b in data { crc ^= u32::from(*b); for _ in 0..8 { crc = if crc & 1 == 1 { crc >> 1 ^ 0xEDB8_8320 } else { crc >> 1 }; } } let crc = !crc; let n = data.len() as u32; let mut o: Vec<u8> = vec![];
    let head = |o: &mut Vec<u8>| { for x in [20u16, 0, 0, 0, 0x21] { o.extend(x.to_le_bytes()); } for x in [crc, n, n] { o.extend(x.to_le_bytes()); } o.extend((name.len() as u16).to_le_bytes()); o.extend([0, 0]); };
    o.extend(b"PK\x03\x04"); head(&mut o); o.extend(name.as_bytes()); o.extend(data); let dir = o.len() as u32;
    o.extend(b"PK\x01\x02\x14\x00"); head(&mut o); o.extend([0; 2 + 2 + 2 + 4 + 4]); o.extend(name.as_bytes()); let len = o.len() as u32 - dir;
    o.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0"); o.extend(len.to_le_bytes()); o.extend(dir.to_le_bytes()); o.extend([0, 0]); o
}
#[test]
fn projects() {
    home(); let d = tmp("pro"); for n in ["Pendulum", "Optics"] { put(&d.join(n), "main.tex", DOC); } std::fs::create_dir_all(d.join("Unlisted")).unwrap(); let r = |n: &str, h: f64| Recent { path: at(&d.join(n)), name: n.into(), t: util::now_ms() - h * 3.6e6 };
    let s = Settings { root: at(&d), recent: vec![r("Pendulum", 0.1), r("Optics", 5.0), r("Old-Report", 99.0)], ..Default::default() };
    let start = |style: &str, sy: Vec<Option<PathBuf>>, cur: bool| { let mut h = open(style, s.clone(), { let d = d.clone(); move |c, s| s.pro = Some(ProjectsDlg::new(c, &s.s, cur.then(|| ("Pendulum".into(), at(&d.join("Pendulum")))), sys(sy))) }); settle(&mut h); h };
    for style in ["slate", "stone"] { let mut h = start(style, vec![], true); shot(&mut h, &format!("projects-{style}.png")); }
    let mut h = start("slate", vec![Some(d.join("Optics"))], true); assert!(has(&h, "Unlisted")); text(&mut h, "optic"); h.run_steps(3); assert!(!has(&h, "Unlisted")); click(&mut h, "Open existing project…"); until(&mut h, |h| h.state().choice.is_some()); assert_eq!(h.state().choice, Some(Projects::Open(at(&d.join("Optics")))));
    let mut h = start("slate", vec![], false); assert!(!has(&h, "Close project")); click(&mut h, "Old-Report"); assert!(toasted(&h, "That folder no longer exists")); click(&mut h, "Show in folder: Optics"); assert!(h.state().out.contains(&HomeAction::ShowFolder(at(&d.join("Optics")))));
    click(&mut h, "Remove from this list (files stay): Optics"); assert!(!has(&h, "Optics") && h.state().s.recent.len() == 2 && d.join("Optics/main.tex").is_file()); click(&mut h, "Pendulum"); assert_eq!(h.state().choice, Some(Projects::Open(at(&d.join("Pendulum")))));
    for (b, c) in [("Close project", Projects::Close), ("Import…", Projects::Import), ("+ New project", Projects::New)] { let mut h = start("slate", vec![], true); click(&mut h, b); assert_eq!(h.state().choice, Some(c)); }
}
#[test]
fn figure() {
    let d = tmp("fig"); put(&d, "main.tex", "\\usepackage{float}\n"); std::fs::create_dir_all(d.join("figures")).unwrap(); image::RgbImage::from_fn(400, 200, |x, y| image::Rgb([(x / 2) as u8, y as u8, 160])).save(d.join("figures/My plot.png")).unwrap();
    let f = |rel: &str| Figure { dir: d.clone(), rel: rel.into(), main: "main.tex".into(), reference: rel.into(), open_texts: String::new(), width: None };
    for style in ["slate", "stone"] { let f = f("figures/My plot.png"); let mut h = open(style, Settings::default(), move |c, s| s.fig = Some(FigureDlg::new(c, f))); settle(&mut h); shot(&mut h, &format!("figure-{style}.png")); }
    let g = f("figures/My plot.png"); let mut h = open("slate", Settings::default(), move |c, s| s.fig = Some(FigureDlg::new(c, g))); settle(&mut h); text(&mut h, "Two\nlines"); field(&mut h, "Size", "100"); let b = h.query_all_by_label("Label").next().unwrap().rect().center(); click_at(&mut h, b); click(&mut h, "Insert figure");
    assert_eq!(h.state().figure, Some(FigureDone { lines: ["\\begin{figure}[H]", "  \\centering", "  \\includegraphics[width=\\textwidth]{figures/My plot.png}", "  \\caption{Two lines}", "\\end{figure}"].map(String::from).to_vec(), width: 100.0 }));
    let g = f("figures/x.eps"); let mut h = open("slate", Settings::default(), move |c, s| s.fig = Some(FigureDlg::new(c, g))); settle(&mut h); shot(&mut h, "figure-none-slate.png"); key(&mut h, Key::Escape); assert!(h.state().cancelled);
}
/// Everything stays reachable in the smallest window.
#[test]
fn small_window() {
    home(); let s = Settings { root: "~/Projects".into(), ..Default::default() }; let mut first = true;
    let mut h = win("slate", [960.0, 600.0], St { s, ..Default::default() }, move |ui, st| { let c = ui.ctx().clone(); if std::mem::take(&mut first) { st.new = Some(NewProjectDlg::new(&c, &st.s, sys(vec![]))); } if let Some(d) = &mut st.new { d.ui(&c, &mut st.s, &mut st.out); } });
    settle(&mut h); shot(&mut h, "new-project-small.png"); let r = h.query_all_by_label("Create project").next().unwrap().rect(); assert!(r.bottom() < 600.0 && r.right() < 960.0);
}
/// The preview of a PDF figure is drawn by PDFium (skipped where RUSTYCORTEX_PDFIUM names no library).
#[test]
fn figure_pdf() {
    if std::env::var_os("RUSTYCORTEX_PDFIUM").is_none() { eprintln!("skipped: no RUSTYCORTEX_PDFIUM"); return; }
    let d = tmp("figpdf"); put(&d, "main.tex", ""); std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/sample/figures/decay.pdf"), d.join("decay.pdf")).unwrap();
    let g = Figure { dir: d.clone(), rel: "decay.pdf".into(), main: "main.tex".into(), reference: "decay.pdf".into(), open_texts: String::new(), width: None };
    let mut h = open("slate", Settings::default(), move |c, s| s.fig = Some(FigureDlg::new(c, g))); settle(&mut h); shot(&mut h, "figure-pdf-slate.png");
    assert!(h.query_all_by_label_contains("No preview").next().is_none());
}
