//! Real key and mouse events against the widget; screenshots in target/shots/editor-*.png
use egui::*;
use egui_kittest::Harness;
use rc_core::Settings;
use rc_editor::*;
use rc_text::{Buffer, Pos, Sel};

struct St { buf: Buffer, view: EditorView, set: Settings, issues: Issues, review: Vec<ReviewMark>, ro: bool, log: Vec<EditorAction>, first: bool, style: &'static str }
type H = Harness<'static, St>;
fn app(ui: &mut Ui, s: &mut St) {
    if s.first { s.first = false; rc_ui::install(ui.ctx()); rc_ui::set_theme(ui.ctx(), rc_ui::Theme::by_name(s.style, "cortex")); ui.ctx().request_repaint(); return; }
    let mut cx = EditorCx::new(&s.set); cx.issues = Some(&s.issues); cx.review = &s.review; cx.read_only = s.ro;
    s.log.extend(s.view.ui(ui, &mut s.buf, &mut cx));
}
fn open(t: &str, w: f32, h: f32, style: &'static str) -> H {
    let mut view = EditorView::new(); view.focus();
    let st = St { buf: Buffer::new(t), view, set: Settings::default(), issues: Default::default(), review: vec![], ro: false, log: vec![], first: true, style };
    let mut h = Harness::builder().with_size([w, h]).with_step_dt(1.0 / 60.0).wgpu().build_ui_state(app, st); h.run_steps(3); h
}
fn key(h: &mut H, m: Modifiers, k: Key) { h.key_press_modifiers(m, k); h.run_steps(2); }
fn typ(h: &mut H, t: &str) { for c in t.chars() { h.event(Event::Text(c.to_string())); h.run_steps(1); } }
fn at(h: &mut H, l: usize, c: usize) { h.state_mut().buf.sel = Sel::caret(Pos::new(l, c)); h.run_steps(1); }
fn head(h: &H) -> (usize, usize) { let p = h.state().buf.sel.head; (p.line, p.col) }
fn text(h: &mut H) -> String { h.state_mut().buf.text().to_string() }
/// Screen point of a place in an unwrapped line without folds above.
fn pt(h: &H, l: usize, c: f32) -> Pos2 { let g = h.state().view.geo(); g.area.min + vec2(60.0 + c * g.cw, 12.0 + (l as f32 + 0.5) * g.lh - h.state().view.scroll_top() as f32) }
fn mouse(h: &mut H, p: Pos2, b: PointerButton, down: bool, m: Modifiers) { h.event(Event::PointerMoved(p)); h.event(Event::PointerButton { pos: p, button: b, pressed: down, modifiers: m }); h.run_steps(1); }
fn click(h: &mut H, p: Pos2) { mouse(h, p, PointerButton::Primary, true, Modifiers::NONE); mouse(h, p, PointerButton::Primary, false, Modifiers::NONE); }
fn shot(h: &mut H, n: &str) { h.render().unwrap().save(rc_ui::testing::shot_dir().join(n)).unwrap(); }
const N: Modifiers = Modifiers::NONE; const C: Modifiers = Modifiers::COMMAND; const S: Modifiers = Modifiers::SHIFT;

#[test]
fn typing_and_keys() {
    let mut h = open("", 700.0, 400.0, "slate");
    typ(&mut h, "\\begin{itemize"); assert_eq!(text(&mut h), "\\begin{itemize}"); typ(&mut h, "}"); key(&mut h, N, Key::Enter);
    assert_eq!(text(&mut h), "\\begin{itemize}\n    \\item \n\\end{itemize}"); assert_eq!(head(&h), (1, 10));
    typ(&mut h, "é ($x"); assert!(text(&mut h).contains("\\item é ($x$)"), "{}", text(&mut h));
    assert!(h.state().log.contains(&EditorAction::Changed));
    key(&mut h, C, Key::Z); key(&mut h, C, Key::Y); assert!(text(&mut h).contains("($x$)"));
    key(&mut h, C, Key::A); key(&mut h, N, Key::Backspace); assert_eq!(text(&mut h), "");
    typ(&mut h, "bold"); key(&mut h, C, Key::A); key(&mut h, C | S, Key::B); assert_eq!(text(&mut h), "\\textbf{bold}");
    key(&mut h, C, Key::T); typ(&mut h, "a"); assert_eq!(text(&mut h), "\\textbf{bold}\\text{a}");
    key(&mut h, C, Key::Slash); assert_eq!(text(&mut h), "% \\textbf{bold}\\text{a}"); key(&mut h, C, Key::Slash); assert_eq!(text(&mut h), "\\textbf{bold}\\text{a}");
    h.event(Event::Paste("x\r\ny".into())); h.run_steps(1); assert_eq!(text(&mut h), "x\ny");
    // AltGr arrives as text only; Ctrl+Alt is no shortcut
    key(&mut h, Modifiers { ctrl: true, alt: true, command: true, ..N }, Key::T); assert_eq!(text(&mut h), "x\ny"); typ(&mut h, "{"); assert_eq!(text(&mut h), "x\ny{}");
    h.event(Event::Ime(ImeEvent::Preedit { text: "ni".into(), active_range_chars: None })); h.run_steps(1); assert_eq!(text(&mut h), "x\ny{}"); h.event(Event::Ime(ImeEvent::Commit("ß".into()))); h.run_steps(1); assert_eq!(text(&mut h), "x\ny{ß}");
    h.state_mut().ro = true; typ(&mut h, "q"); key(&mut h, N, Key::Backspace); key(&mut h, C, Key::Z); h.event(Event::Paste("p".into())); h.run_steps(1); assert_eq!(text(&mut h), "x\ny{ß}"); key(&mut h, N, Key::ArrowLeft); assert_eq!(head(&h), (1, 2));
}
#[test]
fn moving() {
    let long = "word ".repeat(40); let mut h = open(&format!("    first line\n{long}\nab\n\nlast"), 500.0, 300.0, "slate"); at(&mut h, 0, 8);
    key(&mut h, N, Key::Home); assert_eq!(head(&h), (0, 4)); key(&mut h, N, Key::Home); assert_eq!(head(&h), (0, 0)); key(&mut h, N, Key::ArrowRight); assert_eq!(head(&h), (0, 4));
    at(&mut h, 0, 12); key(&mut h, N, Key::ArrowDown); assert_eq!(head(&h), (1, 12)); key(&mut h, N, Key::ArrowDown); let (l, c) = head(&h); assert!(l == 1 && c > 40, "{c}");
    key(&mut h, N, Key::End); let e = head(&h).1; assert!(e > c); key(&mut h, N, Key::End); assert_eq!(head(&h), (1, 200));
    at(&mut h, 1, 200); key(&mut h, N, Key::ArrowDown); assert_eq!(head(&h), (2, 2)); key(&mut h, N, Key::ArrowDown); key(&mut h, S, Key::ArrowDown); assert_eq!(head(&h), (4, 4)); assert_eq!(h.state().buf.sel.anchor, Pos::new(3, 0));
    key(&mut h, N, Key::ArrowDown); assert_eq!(head(&h), (4, 4)); key(&mut h, C, Key::Home); assert_eq!(head(&h), (0, 0)); key(&mut h, C, Key::ArrowRight); key(&mut h, C, Key::ArrowRight); assert_eq!(head(&h), (0, 10));
    key(&mut h, C, Key::ArrowDown); assert_eq!(head(&h), (1, 10)); key(&mut h, C, Key::ArrowDown); assert_eq!(head(&h), (2, 2)); key(&mut h, C, Key::End); assert_eq!(head(&h), (4, 4)); key(&mut h, N, Key::ArrowUp); key(&mut h, C | S, Key::Home); assert_eq!(h.state().buf.sel.range(), (Pos::new(0, 0), Pos::new(3, 0)));
}
#[test]
fn mouse_selects() {
    let mut h = open("one \\alpha{two} three\n    indented\nlast line", 600.0, 300.0, "slate");
    let q = pt(&h, 0, 2.2); click(&mut h, q); assert_eq!(head(&h), (0, 2));
    let q = pt(&h, 0, 7.0); h.run_steps(40); click(&mut h, q); click(&mut h, q); assert_eq!(h.state().buf.selected(), "\\alpha");
    click(&mut h, q); assert_eq!(h.state().buf.selected(), "one \\alpha{two} three\n");
    h.run_steps(40); let q = pt(&h, 1, 3.0); click(&mut h, q); assert_eq!(head(&h), (1, 4)); h.run_steps(40);
    let (a, b) = (pt(&h, 0, 4.0), pt(&h, 1, 8.0)); mouse(&mut h, a, PointerButton::Primary, true, N); h.event(Event::PointerMoved(b)); h.run_steps(1); assert_eq!(h.state().buf.selected(), "\\alpha{two} three\n    inde"); mouse(&mut h, b, PointerButton::Primary, false, N);
    h.run_steps(40); let q = pt(&h, 2, -3.5); click(&mut h, q); assert_eq!(h.state().buf.selected(), "last line");
    let q = pt(&h, 0, 1.0); h.run_steps(40); mouse(&mut h, q, PointerButton::Primary, true, S); mouse(&mut h, q, PointerButton::Primary, false, S);
    mouse(&mut h, q, PointerButton::Secondary, true, N); mouse(&mut h, q, PointerButton::Secondary, false, N); assert!(h.state().log.iter().any(|a| matches!(a, EditorAction::ContextMenu(_))));
}
#[test]
fn folds_and_scroll() {
    let mut t = String::from("\\section{A}\ntext\n\\begin{figure}\n    a\n    b\n\\end{figure}\n\\section{B}\n"); for i in 0..500 { t.push_str(&format!("line {i} {}\n", "x y ".repeat(i % 60))); }
    let mut h = open(&t, 600.0, 400.0, "slate"); let q = h.state().view.geo().area.min + vec2(48.0, 12.0 + 2.5 * 21.6); click(&mut h, q); assert_eq!(h.state().view.folds(), vec![2]);
    at(&mut h, 2, 14); key(&mut h, N, Key::ArrowDown); assert_eq!(head(&h).0, 5); at(&mut h, 0, 0); key(&mut h, N, Key::Enter); assert_eq!(h.state().view.folds(), vec![3]);
    let s = h.state_mut(); s.view.goto(&mut s.buf, 5, 1); h.run_steps(2); assert!(h.state().view.folds().is_empty());
    // the caret stays in view and a click on it gives the same place
    for l in [1usize, 400, 250, 499, 5, 508] { let s = h.state_mut(); s.view.goto(&mut s.buf, l, 3); h.run_steps(2); assert_eq!(head(&h), (l, 3.min(h.state().buf.line(l).len()))); }
    key(&mut h, C, Key::Home); assert!(h.state().view.scroll_top() < 8.0); h.state_mut().view.set_scroll_top(0.0); key(&mut h, N, Key::PageDown); let y = h.state().view.scroll_top(); assert!((y - (h.state().view.geo().area.height() as f64 - 43.2)).abs() < 1.0, "{y}");
    h.event(Event::PointerMoved(pos2(300.0, 200.0))); h.event(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, -300.0), phase: TouchPhase::Move, modifiers: N, source: MouseWheelSource::Wheel }); h.run_steps(60); assert!((h.state().view.scroll_top() - y - 300.0).abs() < 2.0, "{}", h.state().view.scroll_top());
}
const DOC: &str = include_str!("data/shot.tex");
#[test]
fn shots() {
    for (style, n) in [("slate", "editor-slate.png"), ("stone", "editor-stone.png")] {
        let mut h = open(DOC, 760.0, 640.0, style); h.state_mut().issues.insert(9, Issue { msgs: vec![("Undefined control sequence.".into(), "l.10 ...".into())], ..Default::default() }); h.state_mut().issues.insert(4, Issue { warn: true, ..Default::default() });
        at(&mut h, 12, 6); shot(&mut h, n); h.state_mut().buf.sel = Sel { anchor: Pos::new(5, 10), head: Pos::new(14, 12) }; h.run_steps(1); shot(&mut h, &n.replace("editor", "editor-sel"));
    }
}
/// Our own CPU time per frame with the language service running: typing and scrolling. Release numbers come from the Windows
/// runner, or here from `CARGO_PROFILE_DEV_OPT_LEVEL=3 cargo test -p rc-editor --test ui timing -- --nocapture`.
#[test]
fn timing() {
    let (lang, prev) = service();
    for n in [5_000usize, 50_000] {
        let mut t = String::from("\\documentclass{article}\n"); for i in 0..n - 1 { t.push_str(match i % 5 { 0 => "\\section{Title}\\label{sec:x}\n", 1 => "Some longer prose with $x^2 + y_{i}$ and \\textbf{bold} words, a \\cite{key} and more text so that this line wraps at the edge.\n", 2 => "\\begin{equation}\n", 3 => "    a = \\frac{1}{2} \\cdot b\n", _ => "\\end{equation}\n" }); }
        for what in ["typing", "scrolling"] {
            let ctx = Context::default(); rc_ui::install(&ctx); let mut b = Buffer::new(&t); let mut v = EditorView::new(); let set = Settings::default(); v.goto(&mut b, n / 2 + 1, 5); let mut ms = vec![]; let mut time = 0.0;
            for k in 0..330usize {
                time += 0.02; let ev = if k <= 20 { vec![] } else if what == "typing" { vec![Event::Text("some words here ".chars().nth(k % 16).unwrap().to_string())] } else { v.set_scroll_top(v.scroll_top() + 90.0); vec![] }; let mut d = 0.0;
                let mut o = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 1100.0))), time: Some(time), events: ev, focused: true, ..Default::default() }, |ui| { if k == 0 { rc_ui::set_theme(ui.ctx(), rc_ui::Theme::by_name("slate", "cortex")); return; } let s = std::time::Instant::now(); let mut cx = EditorCx::new(&set); cx.lang = Some(&lang); cx.previews = Some(&prev); v.ui(ui, &mut b, &mut cx); d = s.elapsed().as_secs_f64() * 1e3; }); o.textures_delta.clear();
                if k > 29 { ms.push(d); }
            }
            ms.sort_by(f64::total_cmp); println!("{what}, {n} lines, {} frames: median {:.2} ms, p95 {:.2} ms, max {:.2} ms ({})", ms.len(), ms[ms.len() / 2], ms[ms.len() * 95 / 100], ms[ms.len() - 1], if cfg!(debug_assertions) { "with debug checks" } else { "release" });
            if !cfg!(debug_assertions) { assert!(ms[ms.len() / 2] < 4.0); }
        }
    }
}

// ---------------------------------------------------------------- with the language service
struct Full { s: St, lang: rc_lang::Lang, prev: rc_lang::Previews, find: FindBar, gr: Vec<rc_lang::grammar::GrItem>, marks: rc_text::marks::Marks }
fn app2(ui: &mut Ui, f: &mut Full) {
    let s = &mut f.s; if s.first { return app(ui, s); }
    let mut cx = EditorCx::new(&s.set); cx.issues = Some(&s.issues); cx.review = &s.review; cx.lang = Some(&f.lang); cx.previews = Some(&f.prev); cx.file = "main.tex"; cx.find = Some(&mut f.find); cx.grammar = Some(&mut f.gr); cx.ext = Some(&mut f.marks);
    s.log.extend(s.view.ui(ui, &mut s.buf, &mut cx));
}
fn service() -> (rc_lang::Lang, rc_lang::Previews) {
    static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| { let d = std::env::temp_dir().join(format!("rc-editor-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); unsafe { std::env::set_var("RUSTYCORTEX_HOME", &d) } });
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/sample"); let lang = rc_lang::Lang::new(rc_core::Waker::none()); let prev = rc_lang::Previews::new(&lang, rc_core::Waker::none());
    let mut files = vec![]; let mut st = vec![root.clone()]; while let Some(d) = st.pop() { for e in std::fs::read_dir(d).unwrap().flatten() { if e.path().is_dir() { st.push(e.path()); } else { files.push(e.path().strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")); } } }
    lang.scan(rc_lang::ScanInput { project: rc_lang::Project { dir: root.clone(), main: "main.tex".into(), lang: Some("en".into()), ..Default::default() }, files, open: Default::default() });
    let t0 = std::time::Instant::now(); while !(lang.ready() && lang.project().dir == root && lang.dict_lang() == Some(rc_lang::DictLang::En)) { assert!(t0.elapsed().as_secs() < 30); std::thread::sleep(std::time::Duration::from_millis(20)); }
    (lang, prev)
}
fn full(file: &str, w: f32, h: f32) -> Harness<'static, Full> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/sample"); let (lang, prev) = service();
    let mut view = EditorView::new(); view.focus(); let t = std::fs::read_to_string(root.join(file)).unwrap().replace("\r\n", "\n");
    let s = St { buf: Buffer::new(&t), view, set: Settings::default(), issues: Default::default(), review: vec![], ro: false, log: vec![], first: true, style: "slate" };
    let mut h = Harness::builder().with_size([w, h]).with_step_dt(1.0 / 60.0).wgpu().build_ui_state(app2, Full { s, lang, prev, find: FindBar::default(), gr: vec![], marks: Default::default() }); h.run_steps(3); h
}
type F = Harness<'static, Full>;
fn ty(h: &mut F, t: &str) { for c in t.chars() { h.event(Event::Text(c.to_string())); h.run_steps(1); } }
fn k(h: &mut F, m: Modifiers, k: Key) { h.key_press_modifiers(m, k); h.run_steps(2); }
fn snap(h: &mut F, n: &str) { h.render().unwrap().save(rc_ui::testing::shot_dir().join(n)).unwrap(); }
fn tx(h: &mut F) -> String { h.state_mut().s.buf.text().to_string() }
fn wait(h: &mut F, what: &str, f: impl Fn(&Full) -> bool) { for _ in 0..400 { h.run_steps(1); if f(h.state()) { return; } std::thread::sleep(std::time::Duration::from_millis(5)); } panic!("waiting for {what}"); }
fn spot(h: &F, l: usize, c: f32) -> Pos2 { let v = &h.state().s.view; let g = v.geo(); g.area.min + vec2(60.0 + c * g.cw, 12.0 + (l as f32 + 0.5) * g.lh - v.scroll_top() as f32) }

#[test]
fn suggestions() {
    let mut h = full("main.tex", 1100.0, 760.0); h.state_mut().s.buf = Buffer::new("\\section{A}\n\n"); h.state_mut().s.buf.sel = Sel::caret(Pos::new(1, 0)); h.run_steps(2);
    ty(&mut h, "\\cref{"); assert!(h.state().s.view.popup_open()); h.run_steps(20); std::thread::sleep(std::time::Duration::from_millis(300)); h.run_steps(20); snap(&mut h, "editor-ac.png");
    k(&mut h, N, Key::ArrowDown); k(&mut h, N, Key::Enter); let t = tx(&mut h); assert!(t.starts_with("\\section{A}\n\\cref{") && t.trim_end().ends_with('}') && t.len() > 22, "{t}"); assert!(!h.state().s.view.popup_open());
    ty(&mut h, " \\begin{ite"); assert!(h.state().s.view.popup_open()); k(&mut h, N, Key::Tab); let t = tx(&mut h); assert!(t.contains("\\begin{itemize}\n    \\item \n\\end{itemize}"), "{t}");
    ty(&mut h, "\\se"); assert!(h.state().s.view.popup_open()); k(&mut h, N, Key::Escape); assert!(!h.state().s.view.popup_open()); assert!(h.state().s.view.had_keys(), "keeps the focus");
    k(&mut h, C, Key::Z); assert!(!tx(&mut h).contains("\\se\n"));
    // click on an entry
    ty(&mut h, "\\alp"); h.run_steps(12); assert!(h.state().s.view.popup_open()); let c = h.state_mut().s.buf.sel.head; let p = h.state().s.view.point(&h.state().s.buf, c).unwrap() + vec2(30.0, 20.0 + 22.0);
    h.event(Event::PointerMoved(p)); h.run_steps(1); h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: N }); h.run_steps(1); h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: N }); h.run_steps(2);
    let t = tx(&mut h); assert!(t.contains("$\\alpha$"), "{t}"); ty(&mut h, "x"); assert!(tx(&mut h).contains("alpha$x") || tx(&mut h).contains("alphax$"));
}
#[test]
fn autocorrect_and_hint() {
    let mut h = full("main.tex", 700.0, 400.0); h.state_mut().s.buf = Buffer::new(""); h.run_steps(2); ty(&mut h, "teh "); assert_eq!(tx(&mut h), "the ");
    assert!(h.state().s.log.iter().any(|a| matches!(a, EditorAction::AutoInfo(s) if s.starts_with("teh → the")))); k(&mut h, N, Key::Backspace); assert_eq!(tx(&mut h), "teh "); assert!(h.state().s.log.contains(&EditorAction::AddWord("teh".into()))); assert!(!h.state().s.view.popup_open());
    ty(&mut h, "xqzzt"); let f = h.state_mut(); let mut cx = EditorCx::new(&f.s.set); cx.lang = Some(&f.lang); let i = f.s.view.hint(&mut f.s.buf, &cx).unwrap(); assert_eq!(i.0, "+ Add “xqzzt” to dictionary"); let m = f.s.view.menu(&mut f.s.buf, &cx); assert_eq!(m.unknown.unwrap().1, "xqzzt");
}
#[test]
fn find_bar() {
    let mut h = full("main.tex", 684.0, 700.0); let f = h.state_mut(); f.find.open(&f.s.buf); h.run_steps(20); ty(&mut h, "the"); h.run_steps(2); k(&mut h, N, Key::Enter); k(&mut h, N, Key::Enter); h.run_steps(30); assert_eq!(h.state_mut().s.buf.selected().to_lowercase(), "the"); snap(&mut h, "editor-find.png");
    k(&mut h, S, Key::Enter); ty(&mut h, "zzz"); h.run_steps(2); snap(&mut h, "editor-find-none.png"); assert!(!tx(&mut h).contains("thezzz")); k(&mut h, N, Key::Escape); h.run_steps(2); assert_eq!((h.state().find.is_open(), h.state().s.view.had_keys()), (false, true));
}
#[test]
fn hover_cards() {
    let mut h = full("main.tex", 1000.0, 760.0); let t = tx(&mut h); let at = |s: &str| { let i = t.find(s).unwrap(); let l = t[..i].matches('\n').count(); (l, (i - t[..i].rfind('\n').map_or(0, |k| k + 1)) as f32 + 3.5) };
    let (l, _) = at("\\begin{abstract}"); h.state_mut().s.issues.insert(l, Issue { warn: false, msgs: vec![("Undefined control sequence.".into(), "l.3 ... the period for four lengths. Every \\valuee\n                                                  is the mean".into())] });
    let (a, b) = at("\\cref{"); let p = spot(&h, a, b); h.event(Event::PointerMoved(p)); h.run_steps(5); assert!(!h.state().s.view.card_open()); wait(&mut h, "label card", |f| f.s.view.card_open()); h.run_steps(20); snap(&mut h, "editor-hover-ref.png");
    k(&mut h, N, Key::ArrowDown); assert!(!h.state().s.view.card_open(), "a key closes it");
    let p = spot(&h, l, 5.0); h.event(Event::PointerMoved(p)); h.run_steps(90); assert!(!h.state().s.view.card_open(), "nothing before 2 s"); h.event(Event::PointerMoved(p + vec2(1.0, 0.0))); h.run_steps(45); assert!(h.state().s.view.card_open(), "message after 2 s"); snap(&mut h, "editor-hover-err.png");
    let q = spot(&h, l + 9, 60.0); h.event(Event::PointerMoved(q)); h.run_steps(40); assert!(!h.state().s.view.card_open(), "gone on another line");
}
#[test]
fn marks() {
    let mut h = full("main.tex", 700.0, 700.0); let f = h.state_mut(); let was = f.s.buf.snapshot(); let t = f.s.buf.text().replace("damping", "DAMPING of").replace("\\maketitle\n", ""); rc_text::diff::set_text(&mut f.s.buf, &t); f.marks.changed(&was, &f.s.buf);
    let r = |id: &str, kind, a: (usize, usize), b: (usize, usize), text: &str, selected| ReviewMark { id: id.into(), kind, a: Pos::new(a.0, a.1), b: Pos::new(b.0, b.1), text: text.into(), selected, author: "A. Author".into(), color: Color32::from_rgb(240, 136, 62), when: "22/12/2026".into(), note: "1 reply".into() };
    f.s.review = vec![r("c", ReviewKind::Comment, (3, 7), (3, 18), "Which one?", false), r("i", ReviewKind::Ins, (4, 8), (4, 17), "new", false), r("d", ReviewKind::Del, (5, 6), (5, 6), "yesterday and the day before that one", false)];
    let i = t.find("simple").unwrap(); f.gr = vec![rc_lang::grammar::GrItem { a: i, find: "simple".into(), replace: "plain".into(), why: "Style".into(), kind: "style".into() }]; h.run_steps(3); snap(&mut h, "editor-marks.png");
    let p = spot(&h, 3, 10.0); h.event(Event::PointerMoved(p)); h.run_steps(40); assert!(h.state().s.view.card_open()); snap(&mut h, "editor-hover-review.png");
    let f = h.state_mut(); let mut cx = EditorCx::new(&f.s.set); cx.grammar = Some(&mut f.gr); assert_eq!(f.s.view.apply_grammar(&mut f.s.buf, &mut cx, 0), vec![EditorAction::Changed]); assert!(f.gr.is_empty()); assert!(tx(&mut h).contains("plain pendulum"));
}
/// Whole pane at the size of the reference pictures of the old app (editor pane 684 x 784).
#[test]
fn spelling_and_folded() {
    let mut h = full("main.tex", 684.0, 784.0); let t = tx(&mut h).replace("describes the data in", "describes the mesured valeus in"); h.state_mut().s.buf = Buffer::new(&t); h.run_steps(5); snap(&mut h, "editor-spelling.png");
    let l = t.lines().position(|l| l.contains("mesured")).unwrap(); let c = t.lines().nth(l).unwrap().find("mesured").unwrap();
    let red = |h: &mut F, c: usize| { let p = h.state().s.view.point(&h.state().s.buf, Pos::new(l, c)).unwrap(); let g = h.state().s.view.geo(); let i = h.render().unwrap(); (0..(4.0 * g.cw) as u32).any(|x| (0..8).any(|y| { let q = i.get_pixel(p.x as u32 + x, (p.y + g.lh * 0.7) as u32 + y).0; q[0] as i32 - q[1] as i32 > 60 })) };
    assert!(red(&mut h, c) && red(&mut h, c + 8) && !red(&mut h, 4)); { let f = h.state_mut(); f.lang.set_options(&Settings { spell: false, ..Default::default() }); } h.run_steps(2); assert!(!red(&mut h, c), "setting off"); h.state().lang.set_options(&Settings::default()); wait(&mut h, "dictionary", |f| f.lang.dict_lang() == Some(rc_lang::DictLang::En)); h.run_steps(2);
    // a right click offers the words, the choice is one undo step and opens no list
    h.state_mut().s.buf.sel = Sel::caret(Pos::new(l, c + 2)); h.run_steps(2); assert!(!red(&mut h, c), "not under the caret");
    let ctx = h.ctx.clone(); let f = h.state_mut(); let mut cx = EditorCx::new(&f.s.set); cx.lang = Some(&f.lang); let (w, s, sug) = f.s.view.menu(&mut f.s.buf, &cx).unknown.unwrap(); assert_eq!(s, "mesured"); assert!(sug.iter().any(|x| x.to_lowercase() == "measured"));
    assert!(f.s.view.run(&ctx, &mut f.s.buf, 4, Cmd::ReplaceWord(w, "measured".into()))); h.run_steps(3); assert!(tx(&mut h).contains("the measured valeus")); assert!(!h.state().s.view.popup_open()); k(&mut h, C, Key::Z); assert_eq!(tx(&mut h), t);
    // folded: number, arrow, chip
    let mut h = full("chapters/results.tex", 684.0, 784.0); let p = h.state().s.view.geo().area.min + vec2(20.0, 100.0); h.event(Event::PointerMoved(p)); h.run_steps(30); snap(&mut h, "editor-gutter.png");
    let ctx = h.ctx.clone(); let f = h.state_mut(); f.s.buf.sel = Sel::caret(Pos::new(0, 17)); f.s.view.run(&ctx, &mut f.s.buf, 4, Cmd::FoldAll); h.event(Event::PointerGone); h.run_steps(30); snap(&mut h, "editor-folded.png"); assert!(!h.state().s.view.folds().is_empty());
    let f = h.state_mut(); f.s.view.run(&ctx, &mut f.s.buf, 4, Cmd::UnfoldAll); assert!(f.s.view.folds().is_empty());
}
/// Insert and format commands of the right-click menu.
#[test]
fn menu_commands() {
    let mut h = full("main.tex", 684.0, 400.0); let ctx = h.ctx.clone();
    let mut go = |t: &str, a: (usize, usize), b: (usize, usize), c: Cmd| { let f = h.state_mut(); f.s.buf = Buffer::new(t); f.s.buf.sel = Sel { anchor: Pos::new(a.0, a.1), head: Pos::new(b.0, b.1) }; h.run_steps(1); let f = h.state_mut(); f.s.view.run(&ctx, &mut f.s.buf, 4, c); h.run_steps(3); let f = h.state_mut(); (f.s.buf.text().to_string(), f.s.buf.sel.head, f.s.view.popup_open()) };
    for (n, marks) in [("figure", vec!["\\includegraphics", "\\caption{", "\\label{fig:"]), ("table", vec!["\\begin{tabular}", "\\toprule", "\\caption{", "\\label{tab:"]), ("equation", vec![]), ("align", vec![]), ("itemize", vec!["\\item"]), ("enumerate", vec!["\\item"])] {
        let (t, p, _) = go("text\nend", (0, 4), (0, 4), Cmd::InsertEnv(n.into())); println!("{t}\n{p:?}"); assert!(t.starts_with(&format!("text\n\\begin{{{n}}}")) && t.contains(&format!("\\end{{{n}}}")) && t.ends_with("end"), "{t}"); assert!(p.line > 1); for m in marks { assert!(t.contains(m), "{n}: {m}\n{t}"); }
    }
    let (t, ..) = go("    ", (0, 4), (0, 4), Cmd::InsertEnv("equation".into())); assert!(t.starts_with("    \\begin{equation}\n        ") && t.contains("\n    \\end{equation}"), "{t}");
    let (t, p, _) = go("a word", (0, 2), (0, 6), Cmd::Wrap("\\emph{".into(), "}".into())); assert_eq!((t.as_str(), p), ("a \\emph{word}", p)); let (t, p, _) = go("a ", (0, 2), (0, 2), Cmd::Wrap("\\footnote{".into(), "}".into())); assert_eq!((t.as_str(), p.col), ("a \\footnote{}", 12));
    let (_, _, list) = go("see ", (0, 4), (0, 4), Cmd::Insert("\\cite{#}".into(), true)); assert!(list, "the list opens at once");
}
/// Pane width, font size, scheme, theme and tab size act at once; the middle button scrolls.
#[test]
fn live_settings_and_pan() {
    let t = format!("\\section{{A}}\n{}\n\tx\n{}", "word ".repeat(30), "line\n".repeat(200)); let mut h = open(&t, 700.0, 400.0, "slate"); let y = |h: &H, l: usize| h.state().view.point(&h.state().buf, Pos::new(l, 0)).unwrap(); let a = y(&h, 2).y;
    h.set_size(vec2(360.0, 400.0)); h.run_steps(3); let b = y(&h, 2).y; assert!(b > a + 20.0, "wraps into more rows: {a} {b}"); h.set_size(vec2(700.0, 400.0)); h.run_steps(3); assert_eq!(y(&h, 2).y, a);
    h.state_mut().set.ed_font = 18.0; h.run_steps(3); assert!((h.state().view.geo().lh - 28.8).abs() < 0.01); h.state_mut().set.ed_font = 13.5; h.run_steps(3);
    let tab = |h: &H| h.state().view.point(&h.state().buf, Pos::new(2, 1)).unwrap().x - y(h, 2).x; let w = tab(&h); h.state_mut().set.tab_size = 2; h.run_steps(3); assert!((tab(&h) * 2.0 - w).abs() < 0.1); h.state_mut().set.tab_size = 4;
    let px = |h: &mut H| { let p = y(h, 0); let i = h.render().unwrap(); let mut m = std::collections::BTreeMap::new(); for dy in 0..18 { for dx in 0..60 { *m.entry(i.get_pixel(p.x as u32 + 8 + dx, p.y as u32 + dy).0).or_insert(0) += 1; } } m }; let mut seen = vec![px(&mut h)];
    for (n, s) in [("slate", "dracula"), ("slate", "github"), ("stone", "cortex")] { rc_ui::set_theme(&h.ctx, rc_ui::Theme::by_name(n, s)); h.run_steps(3); let q = px(&mut h); assert!(!seen.contains(&q), "{n} {s} looks different at once"); seen.push(q); }
    let p = pt(&h, 5, 10.0); mouse(&mut h, p, PointerButton::Middle, true, N); mouse(&mut h, p, PointerButton::Middle, false, N); h.event(Event::PointerMoved(p + vec2(0.0, 90.0))); h.run_steps(30); let s = h.state().view.scroll_top(); assert!(s > 20.0, "{s}"); mouse(&mut h, p, PointerButton::Primary, true, N); mouse(&mut h, p, PointerButton::Primary, false, N); h.run_steps(5); let s = h.state().view.scroll_top(); h.run_steps(20); assert_eq!(h.state().view.scroll_top(), s, "a click ends it");
}
/// One card of every kind: citation, formula, figure, table, section, image, unknown key.
#[test]
fn card_kinds() {
    let t = "\\cite{taylor1997} and \\cite{nokey}\n\\cref{eq:period}\n\n\n\\cref{fig:decay}\n\n\\cref{tab:periods}\n\n\\cref{sec:results}\n\\includegraphics{setup.png}\n\\includegraphics{nothing.png}\n$E = \\frac{1}{2} m v^2$\n"; let mut h = full("main.tex", 700.0, 620.0); h.state_mut().s.buf = Buffer::new(t); h.run_steps(3);
    for (n, l, c) in [("cite", 0, 9.0), ("nokey", 0, 30.0), ("eq", 1, 9.0), ("fig", 4, 9.0), ("tab", 6, 9.0), ("sec", 8, 9.0), ("img", 9, 20.0), ("noimg", 10, 20.0), ("math", 11, 4.0)] {
        h.event(Event::PointerMoved(pos2(650.0, 610.0))); h.run_steps(40); assert!(!h.state().s.view.card_open(), "{n}: old card gone"); let p = spot(&h, l, c); h.event(Event::PointerMoved(p)); wait(&mut h, n, |f| f.s.view.card_open()); for _ in 0..10 { h.run_steps(5); std::thread::sleep(std::time::Duration::from_millis(15)); } snap(&mut h, &format!("editor-card-{n}.png"));
    }
}
