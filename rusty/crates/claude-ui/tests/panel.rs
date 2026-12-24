//! The panel without a window, with a stand-in for Claude Code. Pictures: `target/shots/claude-*.png`.
#![cfg(unix)]
use egui::*;
use egui_kittest::Harness;
use rc_claude_ui::*;
use rc_term::vt::term::TermMode;
use rc_core::{Settings, Waker};
use std::{path::{Path, PathBuf}, time::{Duration, Instant}};

struct S { p: ClaudePanel, s: Settings, dir: PathBuf, acts: Vec<ClaudeAction>, project: bool, drop: Option<Pos2>, slow: f64, files: Vec<String> }
type H = Harness<'static, S>;
const SIZE: Vec2 = vec2(360.0, 854.0);

fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("rc-claude-ui-{}", std::process::id())).join(n); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("Pendulum/sections")).unwrap(); d }
/// A program that shows what Claude Code shows at its start, then repeats what is typed.
fn screen_cli(d: &Path) -> PathBuf {
    let p = d.join("claude"); std::fs::write(&p, "#!/bin/sh\nstty -echo\nprintf '\\033[38;2;217;119;87m╭─── Claude Code ───────────────────────╮\\n│\\033[0m  \\033[1mWelcome back!\\033[0m                      \\033[38;2;217;119;87m│\\n│\\033[0m   \\033[38;2;217;119;87m▐▛███▜▌\\n│\\033[0m  \\033[38;2;217;119;87m▝▜█████▛▘\\n╰───────────────────────────────────────╯\\033[0m\\n'\nprintf '\\033[31mred\\033[0m \\033[1;34mbold\\033[0m \\033[3mitalic\\033[0m \\033[4munder\\033[0m \\033[7minverse\\033[0m \\033[2mdim\\033[0m \\033[42m bg \\033[0m äöü € 漢字 ✻ ⏺ ok\\n'\nprintf 'args:%s\\n> ' \"$*\"\nwhile IFS= read -r l; do printf 'got:%s\\n> ' \"$l\"; done\n").unwrap();
    use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap(); p
}
fn harness(name: &str, cli: Option<PathBuf>, style: &'static str) -> H {
    let d = tmp(name); let cli = cli.map(|_| screen_cli(&d)); harness_at(d, cli, style)
}
fn harness_at(d: PathBuf, cli: Option<PathBuf>, style: &'static str) -> H {
    static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| { let h = tmp("home"); unsafe { std::env::set_var("RUSTYCORTEX_HOME", h) } });
    let mut first = true;
    let mut h = Harness::builder().with_size(SIZE).with_step_dt(1.0 / 60.0).wgpu().build_ui_state(move |ui: &mut Ui, s: &mut S| {
        if first { first = false; ui.ctx().set_missing_glyph_policy(epaint::text::MissingGlyphPolicy::Tofu); rc_ui::install(ui.ctx()); rc_ui::set_theme(ui.ctx(), rc_ui::Theme::by_name(style, "cortex")); return; }
        let t = Instant::now(); let full = ui.ctx().content_rect(); let files = s.files.clone(); let list = move || files.clone();
        let cx = ClaudeCx { settings: &s.s, project: s.project.then_some(ProjectCx { dir: &s.dir, name: "Pendulum", main: "main.tex" }), file: Some("main.tex"), line: Some(12), build_dir: "/b", files: &list, path_env: None, blocked: false, drop_at: s.drop };
        let mut u = ui.new_child(UiBuilder::new().max_rect(full)); u.set_clip_rect(full); let a = s.p.ui(&mut u, &cx); s.slow = s.slow.max(t.elapsed().as_secs_f64() * 1e3);
        for x in &a { if let ClaudeAction::Setting(x) = x { x.apply(&mut s.s); } } s.acts.extend(a);
    }, S { p: ClaudePanel::new(Waker::none()).with_cli(cli, true), s: Settings::default(), dir: d.join("Pendulum"), acts: vec![], project: true, drop: None, slow: 0.0, files: ["main.tex", "refs.bib", "sections/intro.tex", "sections/setup.tex", "figures/plot.pdf"].map(String::from).to_vec() });
    h.run_steps(2); h
}
fn until(h: &mut H, what: &str, mut f: impl FnMut(&mut S) -> bool) { let t = Instant::now(); loop { h.step(); if f(h.state_mut()) { return; } assert!(t.elapsed() < Duration::from_secs(20), "timeout: {what}\n{}", screen(h)); std::thread::sleep(Duration::from_millis(4)); } }
fn screen(h: &mut H) -> String { h.state_mut().p.view().map_or("(no terminal)".into(), |v| v.lines().join("\n")) }
fn has(h: &mut H, what: &str) { let w = what.to_string(); until(h, what, move |s| s.p.view().is_some_and(|v| v.lines().join("\n").contains(&w))); }
/// Waits for the prompt of the shell in the active tab.
fn prompt(h: &mut H) { until(h, "prompt", |s| s.p.view().is_some_and(|v| v.lines().iter().any(|l| l.ends_with(['#', '$'])))); }
/// Waits until the program has switched this on; its next command is running by then.
fn mode(h: &mut H, m: TermMode) { until(h, "mode", |s| s.p.view().is_some_and(|v| v.term.lock().mode().contains(m))); std::thread::sleep(Duration::from_millis(150)); h.run_steps(5); }
fn shot(h: &mut H, n: &str) -> image::RgbaImage { let i = h.render().expect("render"); i.save(rc_ui::testing::shot_dir().join(n)).unwrap(); i }
fn click(h: &mut H, p: Pos2, b: PointerButton, n: usize) { h.hover_at(p); h.step(); for _ in 0..n { for pressed in [true, false] { h.event(Event::PointerButton { pos: p, button: b, pressed, modifiers: Modifiers::NONE }); h.step(); } } }
fn key(h: &mut H, k: Key, m: Modifiers) { h.event(Event::ModifiersChanged(m)); for pressed in [true, false] { h.event(Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: m }); } h.step(); h.event(Event::ModifiersChanged(Modifiers::NONE)); h.step(); }
fn text(h: &mut H, s: &str) { h.event(Event::Text(s.into())); h.step(); }
const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

#[test]
fn terminal_tabs() {
    let mut h = harness("tabs", Some("x".into()), "slate"); has(&mut h, "args:\n>"); h.run_steps(30);
    assert_eq!(h.state().p.tab_names(), [("New chat".to_string(), Kind::Claude, true)]); assert!(!h.state().p.takes_key(CTRL, Key::J), "opening must not take the focus");
    h.state_mut().p.focus(); h.run_steps(3); assert!(h.state().p.takes_key(CTRL, Key::J)); assert!(!h.state().p.takes_key(CTRL | Modifiers::SHIFT, Key::H));
    shot(&mut h, "claude-terminal.png");
    // the first prompt names the tab
    for c in "Please fix the compile error in main.tex".chars() { text(&mut h, &c.to_string()); } key(&mut h, Key::Enter, Modifiers::NONE); has(&mut h, "got:Please fix the compile error"); assert_eq!(h.state().p.tab_names()[0].0, "Fix the compile error");
    // paste, also with force of the marks around it; files are typed as paths
    h.event(Event::Paste("a\r\nb".into())); h.step(); key(&mut h, Key::Enter, Modifiers::NONE); has(&mut h, "got:a\n> got:b"); h.state_mut().p.attach(vec!["/x/my file.pdf".into(), "main.tex".into()]); h.run_steps(2); key(&mut h, Key::Enter, Modifiers::NONE); has(&mut h, "\"/x/my file.pdf\" main.tex");
    h.state_mut().p.new_tab(Kind::Shell, "", None); h.run_steps(3); h.state_mut().p.new_tab(Kind::Shell, "", None); h.run_steps(3); let n: Vec<_> = h.state().p.tab_names().into_iter().map(|x| x.0).collect(); assert_eq!(n, ["Fix the compile error", "cmd · Pendulum", "cmd · Pendulum 2"]);
    text(&mut h, "echo $((40+2))x"); key(&mut h, Key::Enter, Modifiers::NONE); has(&mut h, "42x"); h.run_steps(30); shot(&mut h, "claude-tabs.png");
    // Ctrl+D ends the shell; the tab stays
    key(&mut h, Key::D, CTRL); has(&mut h, "[session ended]"); assert_eq!(h.state().p.tab_names().len(), 3);
    // middle click closes, double click renames
    click(&mut h, pos2(40.0, 56.0), PointerButton::Primary, 2); h.run_steps(20); shot(&mut h, "claude-rename.png"); text(&mut h, "Mine"); key(&mut h, Key::Enter, Modifiers::NONE); h.run_steps(20);
    assert!(h.state().p.tab_names().iter().any(|x| x.0 == "Mine"), "{:?}", h.state().p.tab_names());
    for _ in 0..3 { click(&mut h, pos2(40.0, 56.0), PointerButton::Middle, 1); h.run_steps(2); } assert!(h.state().p.tab_names().is_empty()); h.run_steps(5); shot(&mut h, "claude-no-terminal.png");
    // the "+" menu
    click(&mut h, pos2(20.0, 57.0), PointerButton::Primary, 1); h.run_steps(5); std::thread::sleep(Duration::from_millis(100)); h.run_steps(20); shot(&mut h, "claude-add-menu.png");
}
#[test]
fn notes_and_fix() {
    let mut h = harness("notes", None, "slate"); prompt(&mut h); h.run_steps(20); shot(&mut h, "claude-not-installed.png"); assert_eq!(h.state().p.tab_names()[0], ("cmd · Pendulum".into(), Kind::Shell, true));
    h.state_mut().project = false; h.run_steps(20); shot(&mut h, "claude-no-project.png"); assert!(h.state().p.tab_names().is_empty());
    let mut h = harness("fix", Some("x".into()), "stone"); h.state_mut().p.fix(FixInfo { message: "Undefined control sequence".into(), file: "main.tex".into(), main: "main.tex".into(), ..Default::default() });
    until(&mut h, "fix", |s| s.p.tab_names().iter().any(|t| t.0 == "Fix compile error")); has(&mut h, "Undefined control sequence"); assert_eq!(h.state().p.tab_names().len(), 1); h.state_mut().drop = Some(pos2(99.0, 99.0)); h.run_steps(20); shot(&mut h, "claude-drop.png");
}
#[test]
fn selection_wheel_links() {
    let mut h = harness("sel", Some("x".into()), "slate"); has(&mut h, "args:"); h.state_mut().p.new_tab(Kind::Shell, "", None); prompt(&mut h); 
    text(&mut h, "clear; seq 200; echo see https://example.org/a_b."); key(&mut h, Key::Enter, Modifiers::NONE); has(&mut h, "see https://example.org/a_b."); h.run_steps(5);
    let l: Vec<String> = h.state_mut().p.view().unwrap().lines(); let row = l.iter().position(|l| l.starts_with("see https")).unwrap(); let at = |r: usize, c: f32| pos2(8.0 + 7.8 * c, 43.0 + 33.4 + 2.0 + 19.0 * (r as f32 + 0.5));
    click(&mut h, at(row, 1.0), PointerButton::Primary, 2); assert_eq!(h.state_mut().p.view().unwrap().selection().as_deref(), Some("see")); h.run_steps(2); shot(&mut h, "claude-selection.png");
    h.event(Event::Copy); h.step(); assert!(h.output().platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(s) if s == "see")), "{:?}", h.output().platform_output.commands);
    // Ctrl+click opens an address
    let p = at(row, 10.0); h.hover_at(p); h.event(Event::ModifiersChanged(CTRL)); h.step(); let mut open = vec![]; for pressed in [true, false] { h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: CTRL }); h.step(); open.extend(h.output().platform_output.commands.clone()); } h.event(Event::ModifiersChanged(Modifiers::NONE)); h.step();
    assert!(open.iter().any(|c| matches!(c, OutputCommand::OpenUrl(u) if u.url == "https://example.org/a_b")), "{open:?}");
    // wheel: 3 lines per notch; typing jumps back
    let top = |h: &mut H| h.state_mut().p.view().unwrap().lines()[0].clone(); let a: i32 = top(&mut h).parse().unwrap(); h.event(Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, 2.0), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE }); h.run_steps(2); assert_eq!(top(&mut h), (a - 6).to_string());
    key(&mut h, Key::PageUp, Modifiers::SHIFT); assert!(top(&mut h).parse::<i32>().unwrap() < a - 20); h.run_steps(15); shot(&mut h, "claude-scrolled.png"); text(&mut h, " "); h.run_steps(2); assert_eq!(top(&mut h), a.to_string());
    // full-screen programs get arrow keys from the wheel, or mouse reports if they ask
    text(&mut h, "printf '\\033[?1049h'; cat -v"); key(&mut h, Key::Enter, Modifiers::NONE); mode(&mut h, TermMode::ALT_SCREEN); h.event(Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, -1.0), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE }); h.step(); key(&mut h, Key::Enter, Modifiers::NONE); has(&mut h, "^[[B^[[B^[[B");
    key(&mut h, Key::C, CTRL); text(&mut h, "printf '\\033[?1000h\\033[?1006h'; cat -v"); key(&mut h, Key::Enter, Modifiers::NONE); mode(&mut h, TermMode::SGR_MOUSE); click(&mut h, at(3, 4.5), PointerButton::Primary, 1); key(&mut h, Key::Enter, Modifiers::NONE); has(&mut h, "^[[<0;5;4M^[[<0;5;4m");
}
#[test]
fn heavy_output_stays_fast_and_idle_is_quiet() {
    let mut h = harness("fast", Some("x".into()), "slate"); has(&mut h, "args:"); h.state_mut().p.new_tab(Kind::Shell, "", None); prompt(&mut h); h.state_mut().slow = 0.0;
    text(&mut h, "seq -f 'line %.0f of the log, with some more text to fill the row' 100000; echo end-$((1+1))"); key(&mut h, Key::Enter, Modifiers::NONE); let t = Instant::now(); let mut n = 0; while !h.state_mut().p.view().unwrap().lines().join(" ").contains("end-2") { h.step(); n += 1; assert!(t.elapsed().as_secs() < 60); }
    eprintln!("100 000 lines in {:.2} s, {n} frames, slowest panel frame {:.1} ms (debug build: {})", t.elapsed().as_secs_f64(), h.state().slow, cfg!(debug_assertions));
    assert!(h.state().slow < 120.0, "{} ms", h.state().slow);
    h.run_steps(20); let c = h.state_mut().p.view().unwrap().copies; h.run_steps(100); assert_eq!(h.state_mut().p.view().unwrap().copies, c); 
    // only the blinking cursor asks for a frame, every 600 ms
    let d: Vec<Duration> = (0..40).map(|_| { h.step(); h.output().viewport_output[&ViewportId::ROOT].repaint_delay }).collect(); assert!(d.iter().filter(|d| d.is_zero()).count() <= 2 && d.iter().max().unwrap() > &Duration::from_millis(400), "{d:?}");
}
