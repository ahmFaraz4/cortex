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
        let mut h = open(DOC, 760.0, 640.0, style); h.state_mut().issues.insert(9, Issue { text: "x".into(), ..Default::default() }); h.state_mut().issues.insert(4, Issue { warn: true, ..Default::default() });
        at(&mut h, 12, 6); shot(&mut h, n); h.state_mut().buf.sel = Sel { anchor: Pos::new(5, 10), head: Pos::new(14, 12) }; h.run_steps(1); shot(&mut h, &n.replace("editor", "editor-sel"));
    }
}
/// Our own CPU time per frame while typing (the numbers of the release build come from the Windows runner).
#[test]
fn timing() {
    for n in [5_000usize, 50_000] {
        let mut t = String::from("\\documentclass{article}\n"); for i in 0..n { t.push_str(match i % 5 { 0 => "\\section{Title}\\label{sec:x}\n", 1 => "Some longer prose with $x^2 + y_{i}$ and \\textbf{bold} words, a \\cite{key} and more text so that this line wraps at the edge.\n", 2 => "\\begin{equation}\n", 3 => "    a = \\frac{1}{2} \\cdot b\n", _ => "\\end{equation}\n" }); }
        let ctx = Context::default(); rc_ui::install(&ctx); let mut b = Buffer::new(&t); let mut v = EditorView::new(); let set = Settings::default(); v.goto(&mut b, n / 2, 0); let mut ms = vec![]; let mut time = 0.0;
        for k in 0..140 {
            time += 0.02; let ev = if k > 20 { vec![Event::Text(if k % 7 == 0 { "{" } else { "a" }.into())] } else { vec![] }; let mut d = 0.0;
            let mut o = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 1100.0))), time: Some(time), events: ev, focused: true, ..Default::default() }, |ui| { if k == 0 { rc_ui::set_theme(ui.ctx(), rc_ui::Theme::by_name("slate", "cortex")); return; } let s = std::time::Instant::now(); v.ui(ui, &mut b, &mut EditorCx::new(&set)); d = s.elapsed().as_secs_f64() * 1e3; }); o.textures_delta.clear();
            if k > 25 { ms.push(d); }
        }
        ms.sort_by(f64::total_cmp); println!("typing, {n} lines: median {:.2} ms, p95 {:.2} ms, max {:.2} ms ({})", ms[ms.len() / 2], ms[ms.len() * 95 / 100], ms[ms.len() - 1], if cfg!(debug_assertions) { "debug" } else { "release" });
        if !cfg!(debug_assertions) { assert!(ms[ms.len() / 2] < 4.0); }
    }
}
