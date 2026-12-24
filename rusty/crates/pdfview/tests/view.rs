//! Behaviour and pictures of the PDF pane without a window (`target/shots/pdf-*.png`).
//! `RC_PDF_DEMO=<main.pdf>` draws the pictures with that file instead of the small test document.
use egui::*;
use egui_kittest::Harness;
use rc_core::settings::PdfRef;
use rc_pdfview::*;
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};

/// The view, made in the first frame because it needs the context.
#[derive(Default)] struct V(Option<PdfView>);
impl std::ops::Deref for V { type Target = PdfView; fn deref(&self) -> &PdfView { self.0.as_ref().unwrap() } }
impl std::ops::DerefMut for V { fn deref_mut(&mut self) -> &mut PdfView { self.0.as_mut().unwrap() } }
struct S { v: V, acts: Vec<PdfAction>, mode: Mode, typing: bool, colors: BTreeMap<String, String>, empty: Empty, shown: bool, errors: usize, /// longest frame of the pane in ms
    slow: f64 }
type H = Harness<'static, S>;
fn doc() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf/testdata/doc.pdf") }
fn demo() -> PathBuf { std::env::var_os("RC_PDF_DEMO").map_or(doc(), Into::into) }
fn bytes(p: &Path) -> Source { Source::Bytes(Arc::new(std::fs::read(p).unwrap())) }
fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("rc-pdfview-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d.join(n) }
fn harness(size: Vec2, style: &str, make: impl FnOnce(&Context) -> PdfView + 'static) -> H {
    if std::env::var_os("RUSTYCORTEX_PDFIUM").is_none() { unsafe { std::env::set_var("RUSTYCORTEX_PDFIUM", Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug").join(rc_pdf::LIB_NAME)); } }
    let style = style.to_string(); let mut make = Some(make);
    let mut h = Harness::builder().with_size(size).with_step_dt(1.0 / 60.0).wgpu().build_ui_state(move |ui: &mut Ui, s: &mut S| {
        if let Some(m) = make.take() { s.v.0 = Some(m(ui.ctx())); rc_ui::install(ui.ctx()); rc_ui::set_theme(ui.ctx(), rc_ui::Theme::by_name(&style, "cortex")); return; }
        if !s.shown { return; }
        let t = Instant::now(); let cx = PdfCx { mode: s.mode, project: "Pendulum", typing: s.typing, colors: Some(&s.colors), empty: s.empty, errors: s.errors, ..Default::default() }; let full = ui.ctx().content_rect(); let mut ui = ui.new_child(UiBuilder::new().max_rect(full)); ui.set_clip_rect(full); let a = s.v.ui(&mut ui, &cx); s.slow = s.slow.max(t.elapsed().as_secs_f64() * 1e3); s.acts.extend(a);
    }, S { v: V::default(), acts: vec![], mode: Mode::Pane, typing: false, colors: BTreeMap::new(), empty: Empty::NoPdf, shown: true, errors: 0, slow: 0.0 });
    h.run_steps(3); h
}
/// Frames until `f`, at most 15 s.
fn until(h: &mut H, what: &str, mut f: impl FnMut(&mut S) -> bool) { let t = Instant::now(); loop { h.step(); if f(h.state_mut()) { return; } assert!(t.elapsed() < Duration::from_secs(15), "timeout: {what}"); std::thread::sleep(Duration::from_millis(4)); } }
fn settle(h: &mut H) { let t = Instant::now(); while t.elapsed() < Duration::from_millis(500) { h.step(); std::thread::sleep(Duration::from_millis(8)); } }
fn open(size: Vec2) -> H { let mut h = harness(size, "slate", |c| { let mut v = PdfView::new(c); v.show_pdf(bytes(&doc())); v }); until(&mut h, "open", |s| s.v.has_pdf()); settle(&mut h); h }
fn shot(h: &mut H, n: &str) -> image::RgbaImage { let i = h.render().expect("render"); i.save(rc_ui::testing::shot_dir().join(n)).unwrap(); i }
fn click(h: &mut H, p: Pos2, b: PointerButton, n: usize) { h.hover_at(p); h.step(); for _ in 0..n { for pressed in [true, false] { h.event(Event::PointerButton { pos: p, button: b, pressed, modifiers: Modifiers::NONE }); h.step(); } } }
fn wheel(h: &mut H, d: Vec2, m: Modifiers) { h.event(Event::ModifiersChanged(m)); h.event(Event::MouseWheel { unit: MouseWheelUnit::Line, delta: d, phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: m }); h.step(); h.event(Event::ModifiersChanged(Modifiers::NONE)); h.run_steps(20); }
const PANE: Vec2 = vec2(496.0, 854.0);

#[test]
fn pictures() {
    for (style, x) in [("slate", "dark"), ("stone", "light")] {
        let mut h = harness(PANE, style, |c| { let mut v = PdfView::new(c); v.show_pdf(bytes(&demo())); v }); until(&mut h, "open", |s| s.v.has_pdf()); settle(&mut h); shot(&mut h, &format!("pdf-pane-{x}.png"));
        h.state_mut().v.open_search(); h.run_steps(2); h.event(Event::Text("se".into())); settle(&mut h); shot(&mut h, &format!("pdf-search-{x}.png")); h.state_mut().v.close_search();
        h.state_mut().v.set_references(&[PdfRef { path: doc().to_string_lossy().into(), name: "reference.pdf".into(), page: 1 }]); let k = h.state().v.tabs("")[1].color_key.clone(); h.state_mut().colors.insert(k, "#f0883e".into()); h.state_mut().errors = 2;
        h.state_mut().v.show_position(1, 300.0); h.run_steps(30); settle(&mut h); shot(&mut h, &format!("pdf-forward-{x}.png"));
    }
    let mut h = harness(vec2(820.0, 1000.0), "slate", |c| { let mut v = PdfView::new(c); v.show_pdf(bytes(&demo())); v }); h.state_mut().mode = Mode::Window; until(&mut h, "open", |s| s.v.has_pdf()); settle(&mut h); shot(&mut h, "pdf-window.png");
    let mut h = harness(PANE, "slate", PdfView::new); shot(&mut h, "pdf-empty.png"); h.state_mut().empty = Empty::Compiling; h.run_steps(5); shot(&mut h, "pdf-compiling.png");
}

#[test]
fn scroll_zoom_page() {
    let mut h = open(PANE); h.run_steps(5); let wait = h.output().viewport_output[&ViewportId::ROOT].repaint_delay; assert!(wait > Duration::from_secs(60), "an idle pane repaints after {wait:?}"); let s0 = h.state().v.view().scale(); let c = pos2(250.0, 500.0);
    assert!((s0 - (496.0 - 51.0) / (595.276 * 96.0 / 72.0)).abs() < 0.002, "fit width {s0}"); assert_eq!((h.state().v.view().page(), h.state().v.view().pages()), (1, 3));
    h.hover_at(c); h.step(); wheel(&mut h, vec2(0.0, -10.0), Modifiers::NONE); let y = h.state().v.view().scroll_offset().y; assert!(y > 200.0, "{y}");
    // zoom keeps the point under the mouse
    let at = |h: &mut H| { h.state_mut().acts.clear(); click(h, c, PointerButton::Primary, 2); h.state().acts.iter().find_map(|a| if let PdfAction::Sync { page, x, y, .. } = a { Some((*page, *x, *y)) } else { None }).expect("sync") };
    let a = at(&mut h); wheel(&mut h, vec2(0.0, 1.0), Modifiers::CTRL); let s1 = h.state().v.view().scale(); assert!((s1 / s0 - 1.1).abs() < 0.001, "{s1}"); let b = at(&mut h);
    assert!(a.0 == b.0 && (a.1 - b.1).abs() < 1.0 && (a.2 - b.2).abs() < 1.0, "{a:?} {b:?}");
    h.state_mut().v.view_mut().go_page(3); h.run_steps(3); assert_eq!(h.state().v.view().page(), 3);
    h.key_press(Key::Home); h.run_steps(40); assert_eq!(h.state().v.view().page(), 1); assert_eq!(h.state().v.view().scroll_offset().y, 0.0);
    h.key_press(Key::ArrowDown); h.run_steps(40); assert_eq!(h.state().v.view().scroll_offset().y, 40.0);
    h.key_press(Key::End); h.run_steps(40); assert_eq!(h.state().v.view().page(), 3);
    h.state_mut().v.view_mut().fit_width(); h.run_steps(3); assert!((h.state().v.view().scale() - s0).abs() < 0.001);
    // a resized pane is filled again after a pause
    h.set_size(vec2(700.0, 854.0)); h.run_steps(3); assert!((h.state().v.view().scale() - s0).abs() < 0.001); h.run_steps(12); assert!((h.state().v.view().scale() - (700.0 - 51.0) / 793.7).abs() < 0.002);
}

#[test]
fn select_and_copy() {
    let mut h = open(vec2(900.0, 854.0)); let v = h.state().v.view(); let (k, sc) = (v.scale() * 96.0 / 72.0, v.scroll_offset()); let left = (889.0 - 595.276 * k) / 2.0;
    let page = |x: f32, y: f32| pos2(left - sc.x + x * k, 40.0 + 14.0 - sc.y + y * k);
    h.drag_at(page(20.0, 60.0)); h.step(); for i in 1..=10 { h.hover_at(page(20.0 + 50.0 * i as f32, 60.0 + 25.0 * i as f32)); h.step(); } shot(&mut h, "pdf-selection.png"); h.drop_at(page(520.0, 310.0)); h.step();
    let t = h.state().v.view().selected_text().expect("selection"); assert!(t.contains("Contents") && t.contains("The office found an efficient flow") && t.contains("Größe, Übermaß"), "{t}");
    h.event(Event::Copy); h.step(); assert!(h.output().platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(s) if s == &t)));
    click(&mut h, page(300.0, 520.0), PointerButton::Primary, 1); assert!(h.state().v.view().selected_text().is_none());
    // a PDF file of the project: double-click selects a word
    let mut h = harness(PANE, "slate", |c| PdfView::file(c, doc())); h.state_mut().mode = Mode::File; until(&mut h, "file", |s| s.v.has_pdf()); settle(&mut h); shot(&mut h, "pdf-file.png");
}

#[test]
fn reload_keeps_the_place() {
    let mut h = open(PANE); h.state_mut().v.view_mut().go_page(2); h.run_steps(3); settle(&mut h); let y = h.state().v.view().scroll_offset(); let a = shot(&mut h, "pdf-before-reload.png");
    h.state_mut().v.show_pdf(bytes(&doc())); h.state_mut().acts.clear(); let id = h.state().v.view().shown(); let t = Instant::now(); let mut n = 0; let mut after = 0;
    // every picture during the reload is the same: no white or grey frame
    while after < 5 { h.step(); let b = h.render().unwrap(); n += 1; assert!(a == b, "flicker in frame {n}"); after += (h.state().v.view().shown() != id) as usize; assert!(t.elapsed() < Duration::from_secs(30)); }
    assert_eq!(h.state().v.view().scroll_offset(), y); assert!(!h.state().v.view().is_loading()); println!("{n} frames compared");
    // half-written and broken files: the old pages stay
    let d = std::fs::read(doc()).unwrap(); for b in [d[..d.len() / 2].to_vec(), b"no pdf".to_vec(), vec![]] { h.state_mut().v.show_pdf(Source::Bytes(Arc::new(b))); settle(&mut h); assert!(h.state().v.view().error.is_some()); assert!(a == h.render().unwrap()); }
    // hidden: nothing is loaded; shown again: the newest build
    h.state_mut().shown = false; h.state_mut().v.show_pdf(bytes(&doc())); settle(&mut h); assert!(h.state().v.view().is_loading()); h.state_mut().shown = true; until(&mut h, "after hiding", |s| !s.v.view().is_loading() && s.v.view().error.is_none());
}

#[test]
fn waits_while_typing() {
    let mut h = open(PANE); let other = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf/testdata/rotated.pdf"); let n = h.state().v.view().pages();
    h.state_mut().typing = true; h.state_mut().v.show_pdf(bytes(&other)); let t = Instant::now(); while t.elapsed() < Duration::from_millis(700) { h.step(); std::thread::sleep(Duration::from_millis(20)); }
    assert_eq!(h.state().v.view().pages(), n, "shown while typing"); h.state_mut().typing = false; until(&mut h, "swap", |s| s.v.view().pages() != n);
}

#[test]
fn search_counts_and_wraps() {
    let mut h = open(PANE); h.state_mut().v.open_search(); h.run_steps(2); h.event(Event::Text("pendulum".into())); until(&mut h, "found", |s| s.v.view().find.label() == "1 / 1"); h.run_steps(3); assert_eq!(h.state().v.view().page(), 3);
    h.state_mut().v.view_mut().search("section", false); until(&mut h, "all", |s| s.v.view().find.label().ends_with(" / 7") || { s.v.view().find.label().len() > 4 }); settle(&mut h); let l = h.state().v.view().find.label(); let n: usize = l.split(" / ").nth(1).unwrap().parse().unwrap(); println!("section: {l}");
    let at = |h: &H| h.state().v.view().find.label().split(" / ").next().unwrap().parse::<usize>().unwrap(); let a = at(&h);
    for _ in 0..n { h.key_press(Key::Enter); h.step(); } assert_eq!(at(&h), a); h.key_press_modifiers(Modifiers::SHIFT, Key::Enter); h.step(); assert_eq!(at(&h), if a == 1 { n } else { a - 1 });
    h.state_mut().v.view_mut().search("grosse", false); settle(&mut h); println!("grosse: {}", h.state().v.view().find.label());
    h.state_mut().v.view_mut().search("zzz", false); until(&mut h, "none", |s| s.v.view().find.label() == "No match");
    h.key_press(Key::Escape); h.step(); assert!(!h.state().v.search_open());
}

#[test]
fn links() {
    let mut h = open(vec2(900.0, 854.0)); let v = h.state().v.view(); let (k, sc) = (v.scale() * 96.0 / 72.0, v.scroll_offset()); let left = (889.0 - 595.276 * k) / 2.0;
    // found with the mouse, where the cursor becomes a hand: the table of contents is above the first heading, the web link below
    let mut hands = vec![]; for y in (80..330).step_by(4) { for x in (90..500).step_by(12) { let p = pos2(left - sc.x + x as f32 * k, 54.0 - sc.y + y as f32 * k); if p.y > 850.0 { continue; } h.hover_at(p); h.step(); if h.output().platform_output.cursor_icon == CursorIcon::PointingHand { hands.push(p); } } }
    assert!(hands.len() > 5); let inner = *hands.iter().find(|p| p.y > hands[0].y + 60.0).unwrap(); /* 3 Last section */ let mut web = false;
    for p in hands { if web { break; } h.state_mut().v.view_mut().go_page(1); h.run_steps(2); h.key_press(Key::Home); h.run_steps(30); let p = p + vec2(0.0, sc.y); click(&mut h, p, PointerButton::Primary, 1); h.run_steps(30); web = h.state().acts.iter().any(|a| matches!(a, PdfAction::OpenUrl(u) if u == "https://example.org/a?b=1")); }
    assert!(web); h.key_press(Key::Home); h.run_steps(30); let inner = inner + vec2(0.0, sc.y);
    let y = h.state().v.view().scroll_offset().y; h.hover_at(inner); h.step(); let a = shot(&mut h, "pdf-link.png"); settle(&mut h); let b = shot(&mut h, "pdf-link.png"); assert!(a != b, "no card with the target"); click(&mut h, inner, PointerButton::Primary, 1); h.run_steps(3); assert_ne!(h.state().v.view().scroll_offset().y, y);
}

#[test]
fn reference_tabs() {
    let mut h = open(PANE); let p = tmp("Paper one.PDF"); std::fs::copy(doc(), &p).unwrap(); let p = p.to_string_lossy().into_owned();
    h.state_mut().v.open_reference(&p); assert!(h.state().v.current() != 0); h.step(); assert!(h.state().acts.iter().any(|a| matches!(a, PdfAction::RefsChanged))); until(&mut h, "reference", |s| s.v.view().has_doc());
    assert_eq!(h.state().v.tabs("Pendulum").iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["Pendulum", "Paper one"]);
    let c = h.state().v.current(); h.state_mut().v.view_mut().go_page(3); h.run_steps(3); h.state_mut().v.switch(0); h.run_steps(3); assert_eq!(h.state().v.view().page(), 1); h.state_mut().v.switch(c); h.run_steps(3); assert_eq!((h.state().v.view().page(), h.state().v.references()[0].page), (3, 3));
    // no second tab for the same file; forward search brings the compiled PDF to the front
    h.state_mut().v.open_reference(&p); assert_eq!(h.state().v.references().len(), 1); h.state_mut().v.show_position(2, 100.0); assert_eq!(h.state().v.current(), 0);
    // changed on disk: reloaded by itself; deleted: nothing happens
    h.state_mut().v.switch(c); settle(&mut h); std::thread::sleep(Duration::from_millis(1100)); let n = h.state().v.view().pages(); std::fs::write(&p, std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf/testdata/rotated.pdf")).unwrap()).unwrap(); until(&mut h, "watch", |s| s.v.view().pages() != n);
    std::fs::remove_file(&p).unwrap(); h.state_mut().v.reload_current(); settle(&mut h); assert!(h.state().v.view().has_doc()); assert!(h.state().acts.iter().any(|a| matches!(a, PdfAction::Toast(t) if t == "Could not read Paper one.PDF")));
    // a file that is no PDF: message, tab closed again
    let q = tmp("bad.pdf"); std::fs::write(&q, "text").unwrap(); h.state_mut().v.open_reference(&q.to_string_lossy()); settle(&mut h); assert_eq!(h.state().v.references().len(), 1); assert_eq!(h.state().v.current(), 0); assert!(h.state().acts.iter().any(|a| matches!(a, PdfAction::Toast(t) if t == "bad.pdf could not be opened as a PDF")));
}

#[test]
fn menus_and_window() {
    let mut h = open(PANE); let p = doc().to_string_lossy().into_owned(); let has = |h: &H, f: &dyn Fn(&PdfAction) -> bool| h.state().acts.iter().any(f);
    // context menu on a page: first entry is "Jump to source here"
    click(&mut h, pos2(250.0, 300.0), PointerButton::Secondary, 1); h.run_steps(3); shot(&mut h, "pdf-menu.png"); click(&mut h, pos2(290.0, 318.0), PointerButton::Primary, 1); h.run_steps(2);
    assert!(has(&h, &|a| matches!(a, PdfAction::Sync { page: 1, hint: None, .. })), "{:?}", h.state().acts.last());
    // the bar is too narrow: the wheel moves it sideways, the last button becomes reachable
    h.hover_at(pos2(300.0, 20.0)); h.step(); wheel(&mut h, vec2(0.0, -5.0), Modifiers::NONE); shot(&mut h, "pdf-bar-scrolled.png"); click(&mut h, pos2(475.0, 19.0), PointerButton::Primary, 1); assert!(has(&h, &|a| matches!(a, PdfAction::OpenExternal(None))));
    // tabs: click switches, middle click closes
    h.state_mut().v.open_reference(&p); h.run_steps(2); h.state_mut().v.switch(0); h.run_steps(2); click(&mut h, pos2(130.0, 58.0), PointerButton::Primary, 1); assert_ne!(h.state().v.current(), 0); h.run_steps(3); shot(&mut h, "pdf-reference.png");
    click(&mut h, pos2(130.0, 55.0), PointerButton::Secondary, 1); h.run_steps(3); shot(&mut h, "pdf-tab-menu.png"); h.key_press(Key::Escape); h.run_steps(3); click(&mut h, pos2(130.0, 55.0), PointerButton::Middle, 1); assert!(h.state().v.references().is_empty() && h.state().v.current() == 0);
    // pinch: exp(-delta * 0.01)
    let z = h.state().v.view().scale(); h.hover_at(pos2(250.0, 500.0)); h.step(); h.event(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, 10.0), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::CTRL }); h.run_steps(2); let r = h.state().v.view().scale() / z; assert!((r - 0.1f32.exp()).abs() < 0.002, "{r}");
    // page field
    let l = pos2(268.0, 20.0); click(&mut h, l, PointerButton::Primary, 1); h.run_steps(2); h.event(Event::Text("3".into())); h.step(); h.key_press(Key::Enter); h.run_steps(3); assert_eq!(h.state().v.view().page(), 3);
    // own window: Ctrl+F, whole page
    h.state_mut().mode = Mode::Window; h.run_steps(2); h.key_press_modifiers(Modifiers::COMMAND, Key::F); h.run_steps(2); assert!(h.state().v.search_open()); h.set_size(vec2(900.0, 854.0)); h.run_steps(20); h.state_mut().v.view_mut().fit_page(); h.run_steps(3); let s = h.state().v.view().scale(); assert!(s * 841.89 * 96.0 / 72.0 < 766.0 && s > z, "{s}");
}

#[test]
fn smaller_rules() {
    let mut h = open(PANE); let rot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf/testdata/rotated.pdf"); let y = |h: &H| h.state().v.view().scroll_offset().y;
    // zoom buttons
    let z = h.state().v.view().scale(); click(&mut h, pos2(152.0, 19.0), PointerButton::Primary, 1); let z2 = h.state().v.view().scale(); assert!((z2 / z - 1.15).abs() < 0.002, "{}", z2 / z); click(&mut h, pos2(72.0, 19.0), PointerButton::Primary, 1); assert!((h.state().v.view().scale() - z).abs() < 0.002); h.state_mut().v.view_mut().fit_width(); h.run_steps(40);
    // a word selected by double-click in a reference PDF: no jump, becomes the search text; the selection stays when another widget has the focus
    h.state_mut().v.open_reference(&doc().to_string_lossy()); until(&mut h, "ref", |s| s.v.view().has_doc()); settle(&mut h); h.state_mut().acts.clear();
    let (k, sc) = (h.state().v.view().scale() * 96.0 / 72.0, y(&h)); let word = pos2(20.0 + 95.0 * k, 72.4 + 14.0 - sc + 92.0 * k); click(&mut h, word, PointerButton::Primary, 2); shot(&mut h, "pdf-word.png");
    let w = h.state().v.view().selected_text(); assert_eq!(w.as_deref(), Some("Contents")); assert!(!h.state().acts.iter().any(|a| matches!(a, PdfAction::Sync { .. })));
    h.state_mut().v.open_search(); h.run_steps(5); assert_eq!(h.state().v.view().find.query, "Contents"); assert!(h.state().v.view().selected_text().is_some());
    // changing the tab closes the search; a new build makes the dot glow until the compiled PDF is shown
    h.state_mut().v.show_pdf(bytes(&doc())); h.run_steps(3); shot(&mut h, "pdf-fresh.png"); h.state_mut().v.switch(0); h.run_steps(3); assert!(!h.state().v.search_open()); settle(&mut h);
    // double-click with a jump leaves no selection
    click(&mut h, word, PointerButton::Primary, 2); assert!(h.state().acts.iter().any(|a| matches!(a, PdfAction::Sync { .. })) && h.state().v.view().selected_text().is_none());
    // x closes a tab
    click(&mut h, pos2(155.0, 58.0), PointerButton::Primary, 1); assert!(h.state().v.references().is_empty());
    // a search is repeated after a reload, without scrolling; another length: same fraction of the document
    h.state_mut().v.view_mut().search("section", true); settle(&mut h); h.state_mut().v.view_mut().go_page(2); h.run_steps(3); settle(&mut h); let (l, a) = (h.state().v.view().find.label(), y(&h)); let id = h.state().v.view().shown();
    h.state_mut().v.show_pdf(bytes(&doc())); until(&mut h, "reload", |s| s.v.view().shown() != id); settle(&mut h); assert_eq!((h.state().v.view().find.label().split(" / ").nth(1), y(&h)), (l.split(" / ").nth(1), a));
    let id = h.state().v.view().shown(); h.state_mut().v.show_pdf(bytes(&rot)); until(&mut h, "other", |s| s.v.view().shown() != id); h.run_steps(5); println!("{a} of 3 pages -> {} of {}", y(&h), h.state().v.view().pages()); assert!(y(&h) < a);
    // encrypted file
    let q = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf/testdata/encrypted.pdf"); h.state_mut().v.open_reference(&q.to_string_lossy()); settle(&mut h); assert!(h.state().acts.iter().any(|a| matches!(a, PdfAction::Toast(t) if t == "encrypted.pdf is protected by a password")));
}

/// Times with a long document: `RC_PDF_BIG=<100 pages.pdf> cargo test -p rc-pdfview timing -- --ignored --nocapture`
#[test] #[ignore = "needs a long PDF in RC_PDF_BIG"]
fn timing() {
    let p = PathBuf::from(std::env::var_os("RC_PDF_BIG").expect("RC_PDF_BIG")); let mut open = vec![]; let mut re = vec![]; let mut slow = [vec![], vec![], vec![]];
    for round in 0..7 {
        let q = p.clone(); let mut h = harness(PANE, "slate", |c| PdfView::new(c)); h.state_mut().v.show_pdf(Source::Path(q.clone())); h.state_mut().slow = 0.0;
        let step = |h: &mut H| { h.step(); std::thread::sleep(Duration::from_millis(1)); };
        let t = Instant::now(); while !h.state().v.view().sharp() { step(&mut h); assert!(t.elapsed().as_secs() < 20); } open.push(t.elapsed().as_secs_f64() * 1e3); slow[0].push(h.state().slow);
        h.state_mut().slow = 0.0; h.hover_at(pos2(250.0, 500.0)); let mut late = 0; let mut n = 0; let t = Instant::now(); let end = h.state().v.view().pages();
        // 60 frames per second, about 11 pages per second; the first 3 rounds only
        while round < 3 && h.state().v.view().page() < end - 1 && t.elapsed().as_secs() < 60 { h.event(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -120.0), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE }); h.step(); n += 1; late += !h.state().v.view().sharp() as usize; std::thread::sleep(Duration::from_micros(16_667 * n).saturating_sub(t.elapsed())); }
        if round < 3 { println!("scroll: {n} frames, {} ms, {late} with a page not drawn yet", t.elapsed().as_millis()); slow[1].push(h.state().slow); }
        settle(&mut h); h.state_mut().slow = 0.0; h.state_mut().acts.clear(); let id = h.state().v.view().shown(); h.state_mut().v.show_pdf(Source::Path(q)); let t = Instant::now(); while h.state().v.view().shown() == id { step(&mut h); } re.push(t.elapsed().as_secs_f64() * 1e3); slow[2].push(h.state().slow);
    }
    let f = |v: &mut Vec<f64>| { v.sort_by(f64::total_cmp); format!("median {:.1} ms (min {:.1}, max {:.1}, n {})", v[v.len() / 2], v[0], v[v.len() - 1], v.len()) };
    println!("open and first page: {}\nreload until swapped: {}", f(&mut open), f(&mut re)); for (n, v) in ["open", "scroll", "reload"].iter().zip(&mut slow) { println!("longest ui() while {n}: {}", f(v)); }
}
