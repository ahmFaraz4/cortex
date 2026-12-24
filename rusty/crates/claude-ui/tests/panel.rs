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

/// The error text holds lines of the project. A shell would run them, so it must never get them.
#[test]
fn error_text_never_reaches_a_shell() {
    let bad = |f: &str| FixInfo { message: format!("x\ntouch {f}\n"), file: "main.tex".into(), main: "main.tex".into(), ..Default::default() };
    // no Claude Code
    let mut h = harness("no-cli-fix", None, "slate"); let f = h.state().dir.join("ran"); h.state_mut().p.fix(bad(&f.to_string_lossy())); prompt(&mut h);
    let t = Instant::now(); while t.elapsed() < Duration::from_millis(2500) { h.step(); std::thread::sleep(Duration::from_millis(10)); } assert!(!f.exists()); assert!(!screen(&mut h).contains("touch"));
    // Claude Code has ended and left its shell: a new tab
    let mut h = harness("ended-fix", Some("x".into()), "slate"); has(&mut h, "args:\n>"); std::thread::sleep(Duration::from_millis(400)); h.run_steps(3); let f = h.state().dir.join("ran"); h.state_mut().p.focus(); h.run_steps(2); key(&mut h, Key::D, CTRL); prompt(&mut h); std::thread::sleep(Duration::from_millis(200));
    h.state_mut().p.fix(bad(&f.to_string_lossy())); until(&mut h, "second tab", |s| s.p.tab_names().len() == 2); has(&mut h, "got:"); assert!(!f.exists());
}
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

// ---------- chat view ----------
fn chat_harness(name: &str, style: &'static str) -> H {
    let d = tmp(name); let py = Path::new(env!("CARGO_MANIFEST_DIR")).join("../term/testdata/fake_claude.py"); let p = d.join("claude"); std::fs::write(&p, format!("#!/bin/sh\nFAKE_CLAUDE_LOG='{}' exec python3 '{}' \"$@\"\n", d.join("log.jsonl").display(), py.display())).unwrap();
    use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap(); let mut h = harness_at(d, Some(p), style); h.state_mut().p.set_terminal(false); h.run_steps(5); h
}
/// Earlier chats of the project, as Claude Code stores them.
fn store(h: &H) {
    let dir = &h.state().dir; let base = rc_core::paths::home().join(".claude/projects").join(rc_core::paths::norm(dir).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>()); std::fs::create_dir_all(&base).unwrap();
    for (i, s) in ["Check the units in the results table", "Rewrite the introduction in active voice", "Why is the figure on page 3?", "Translate the abstract", "Add a reference for the pendulum"].iter().enumerate() {
        let f = base.join(format!("chat-{i}.jsonl")); let j = |v: serde_json::Value| v.to_string() + "\n"; let cwd = rc_core::paths::norm(dir);
        std::fs::write(&f, j(serde_json::json!({"type":"user","cwd":cwd,"message":{"role":"user","content":s}})) + &j(serde_json::json!({"type":"assistant","cwd":cwd,"message":{"id":"m","content":[{"type":"text","text":"The units are **fine**."},{"type":"tool_use","id":"t","name":"Edit","input":{"file_path":"main.tex","old_string":"a","new_string":"b"}}]}}))).unwrap();
        let t = std::time::SystemTime::now() - Duration::from_secs([7200, 86400, 3 * 86400, 8 * 86400, 17 * 86400][i]); std::fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
    }
}
fn say(h: &mut H, s: &str) { h.state_mut().p.focus(); h.run_steps(3); text(h, s); key(h, Key::Enter, Modifiers::NONE); }
fn idle(h: &mut H) { h.run_steps(3); until(h, "end of the turn", |s| !s.p.chat.chat.busy); h.run_steps(3); std::thread::sleep(Duration::from_millis(320)); h.run_steps(20); }
fn button(h: &mut H, p: Pos2) { click(h, p, PointerButton::Primary, 1); h.run_steps(3); }
fn card(h: &mut H) { until(h, "card", |s| s.p.chat.chat.open_card().is_some()); h.run_steps(3); std::thread::sleep(Duration::from_millis(320)); h.run_steps(20); } // the slide-up runs in real time
fn last(h: &H) -> String { format!("{:?}", h.state().p.chat.chat.items.last().unwrap().body) }

#[test]
fn chat_pictures_and_cards() {
    for (style, x) in [("slate", "dark"), ("stone", "light")] {
        let mut h = chat_harness(if x == "dark" { "chatd" } else { "chatl" }, style); store(&h); h.state_mut().p.set_terminal(true); h.state_mut().p.set_terminal(false); until(&mut h, "chats", |s| s.p.session_count() == 5); h.run_steps(40); shot(&mut h, &format!("claude-chat-welcome-{x}.png"));
        text(&mut h, "/"); h.run_steps(10); shot(&mut h, &format!("claude-chat-commands-{x}.png")); key(&mut h, Key::ArrowDown, Modifiers::NONE); key(&mut h, Key::Tab, Modifiers::NONE); assert_eq!(h.state().p.chat.input, "/compact "); for _ in 0..9 { key(&mut h, Key::Backspace, Modifiers::NONE); }
        text(&mut h, "see @se"); h.run_steps(5); shot(&mut h, &format!("claude-chat-mention-{x}.png")); key(&mut h, Key::Enter, Modifiers::NONE); assert_eq!(h.state().p.chat.input, "see @sections/setup.tex "); h.state_mut().p.chat.input.clear();
        say(&mut h, "Make the abstract shorter, perm"); card(&mut h); shot(&mut h, &format!("claude-chat-messages-{x}.png"));
        // "Allow" has the focus because the user was typing in the chat
        key(&mut h, Key::Enter, Modifiers::NONE); idle(&mut h); assert!(last(&h).contains("Allowed"), "{}", last(&h)); shot(&mut h, &format!("claude-chat-approved-{x}.png"));
        say(&mut h, "Ask me a question"); card(&mut h); shot(&mut h, &format!("claude-chat-question-{x}.png")); let id = h.state().p.chat.chat.open_card().unwrap().rid.clone(); assert!(!id.is_empty());
        let img = h.render().unwrap(); let _ = img; h.state_mut().p.chat.chat.answer_question(&id, None); idle(&mut h);
        say(&mut h, "Make a plan"); card(&mut h); shot(&mut h, &format!("claude-chat-plan-{x}.png")); h.state_mut().p.chat.chat.interrupt(); idle(&mut h);
        // the history opens an earlier chat, edits folded
        button(&mut h, pos2(230.0, 23.0)); until(&mut h, "list", |s| s.p.session_count() == 5); h.run_steps(20); shot(&mut h, &format!("claude-chat-history-{x}.png")); text(&mut h, "active"); key(&mut h, Key::Enter, Modifiers::NONE); until(&mut h, "chat", |s| s.p.chat.chat.title.starts_with("Rewrite")); h.run_steps(20); assert!(last(&h).contains("Chat continued")); shot(&mut h, &format!("claude-chat-earlier-{x}.png"));
    }
}
#[test]
fn chat_input() {
    let mut h = chat_harness("chati", "slate"); h.state_mut().p.focus(); h.run_steps(3); text(&mut h, "one"); key(&mut h, Key::Enter, Modifiers::SHIFT); text(&mut h, "two"); assert_eq!(h.state().p.chat.input, "one\ntwo");
    // while an input method composes, Enter belongs to it
    h.event(Event::Ime(ImeEvent::Preedit { text: "x".into(), active_range_chars: None })); h.step(); key(&mut h, Key::Enter, Modifiers::NONE); assert!(h.state().p.chat.chat.items.is_empty()); h.event(Event::Ime(ImeEvent::Commit("é".into()))); h.step(); assert!(h.state().p.chat.input.ends_with("twoé"));
    h.event(Event::Paste("line\n".repeat(80))); h.step(); let png = { let mut o = std::io::Cursor::new(vec![]); image::RgbaImage::from_pixel(60, 40, image::Rgba([200, 90, 60, 255])).write_to(&mut o, image::ImageFormat::Png).unwrap(); o.into_inner() }; let f = h.state().dir.join("shot.png"); std::fs::write(&f, png).unwrap(); std::fs::write(h.state().dir.join("a.exe"), vec![0u8; 99]).unwrap();
    h.state_mut().p.attach(vec!["shot.png".into(), "a.exe".into()]); until(&mut h, "refused file", |s| s.acts.iter().any(|a| matches!(a, ClaudeAction::Toast(t) if t == "a.exe: this file type cannot be sent to Claude"))); h.run_steps(30); shot(&mut h, "claude-chat-attachments.png");
    h.event(Event::PasteImage(std::sync::Arc::new(ColorImage::filled([30, 20], Color32::RED)))); h.step(); std::thread::sleep(Duration::from_millis(150)); h.run_steps(3); key(&mut h, Key::Enter, Modifiers::NONE); idle(&mut h); shot(&mut h, "claude-chat-sent.png");
    let log = std::fs::read_to_string(h.state().dir.join("../log.jsonl")).unwrap(); assert!(log.contains("Pasted text (81 lines)") && log.matches("\"media_type\": \"image/png\"").count() == 2 && log.contains("caret at line 12"), "{log}");
    assert!(h.state().acts.iter().any(|a| matches!(a, ClaudeAction::Touched { edit: true }))); assert!(h.state().s.cp_models.as_array().is_some_and(|l| l.len() == 2)); assert!(h.state().p.chat.input.is_empty());
    // Esc stops; /clear starts again
    say(&mut h, "slow"); until(&mut h, "answer", |s| matches!(&s.p.chat.chat.items.last().unwrap().body, rc_term::chat::Body::Bot(_))); key(&mut h, Key::Escape, Modifiers::NONE); idle(&mut h); say(&mut h, "/clear"); assert_eq!(h.state().p.chat.input, "/clear "); key(&mut h, Key::Enter, Modifiers::NONE); h.run_steps(3); // the first Enter takes the command from the list
    assert!(h.state().p.chat.chat.items.is_empty());
}
#[test]
fn long_chat_stays_fast_and_text_can_be_copied() {
    let mut h = chat_harness("long", "slate"); for _ in 0..5 { say(&mut h, "big"); idle(&mut h); } let n = h.state().p.chat.chat.items.len(); assert!(n > 2000, "{n}"); let laid = h.state().p.chat.laid_count(); assert!(laid < n as u64, "{laid} layouts for {n} messages");
    h.state_mut().slow = 0.0; h.hover_at(pos2(150.0, 300.0)); let t = Instant::now(); for _ in 0..60 { h.event(Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, 3.0), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE }); h.step(); } eprintln!("{n} messages: 60 frames of scrolling in {:.0} ms, slowest panel frame {:.1} ms", t.elapsed().as_secs_f64() * 1e3, h.state().slow); assert!(h.state().slow < 60.0, "{}", h.state().slow);
    h.run_steps(60); let (a, b) = (pos2(30.0, 200.0), pos2(300.0, 420.0)); h.hover_at(a); h.event(Event::PointerButton { pos: a, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }); h.step(); for i in 1..=5 { h.hover_at(a + (b - a) * (i as f32 / 5.0)); h.step(); } h.event(Event::PointerButton { pos: b, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }); h.run_steps(3); let s = h.state().p.chat.selection().unwrap_or_default(); assert!(s.contains("Paragraph") && s.lines().count() > 4, "{s:?}"); shot(&mut h, "claude-chat-selection.png");
    h.event(Event::Copy); h.step(); assert!(h.output().platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(x) if *x == s)));
    // late results of worker threads may still come in; then it has to be quiet
    h.run_steps(200); let t = Instant::now(); loop { let c = h.state().p.chat.laid_count(); h.run_steps(60); if h.state().p.chat.laid_count() == c { break; } assert!(t.elapsed() < Duration::from_secs(5), "an idle chat is laid out again"); }
}
/// The card buttons, pickers and lists with the mouse. The places are read off the pictures.
#[test]
fn chat_buttons() {
    let mut h = chat_harness("chatb", "slate"); let log = h.state().dir.join("../log.jsonl"); let read = || std::fs::read_to_string(&log).unwrap(); let toast = |h: &H, t: &str| h.state().acts.iter().any(|a| matches!(a, ClaudeAction::Toast(x) if x == t));
    say(&mut h, "Ask me a question"); card(&mut h); button(&mut h, pos2(74.0, 327.0)); h.run_steps(2); assert!(toast(&h, "Pick an answer first")); assert!(h.state().p.chat.chat.open_card().is_some());
    button(&mut h, pos2(150.0, 183.0)); button(&mut h, pos2(150.0, 235.0)); button(&mut h, pos2(150.0, 279.0)); text(&mut h, "thin lines"); h.run_steps(3); shot(&mut h, "claude-chat-answer.png"); button(&mut h, pos2(74.0, 327.0)); idle(&mut h); assert!(read().contains("Grid, thin lines") && !read().contains("booktabs, Grid")); shot(&mut h, "claude-chat-answered.png");
    button(&mut h, pos2(274.0, 23.0)); assert!(h.state().p.chat.chat.items.is_empty()); say(&mut h, "Make a plan"); card(&mut h); click(&mut h, pos2(150.0, 735.0), PointerButton::Primary, 1); text(&mut h, "also the title"); button(&mut h, pos2(243.0, 307.0)); idle(&mut h); assert!(read().contains("also the title")); assert!(h.state().p.chat.input.is_empty());
    button(&mut h, pos2(274.0, 23.0)); say(&mut h, "Make a plan"); card(&mut h); button(&mut h, pos2(110.0, 273.0)); idle(&mut h); assert_eq!(h.state().s.cp_mode, "acceptEdits");
    button(&mut h, pos2(274.0, 23.0)); say(&mut h, "perm"); card(&mut h); click(&mut h, pos2(150.0, 735.0), PointerButton::Primary, 1); text(&mut h, "no, later"); button(&mut h, pos2(50.0, 647.0)); idle(&mut h); assert!(h.state().p.chat.chat.items.iter().any(|i| format!("{:?}", i.body).contains("Denied: no, later")));
    // focus in the editor (here: another widget): Enter does not approve anything
    button(&mut h, pos2(274.0, 23.0)); say(&mut h, "perm");
    let other = Id::unique("editor"); h.ctx.memory_mut(|m| m.request_focus(other)); for _ in 0..400 { h.ctx.memory_mut(|m| m.request_focus(other)); h.step(); if h.state().p.chat.chat.open_card().is_some() { break; } std::thread::sleep(Duration::from_millis(10)); } assert!(h.state().p.chat.chat.open_card().is_some()); h.step(); h.ctx.memory_mut(|m| m.request_focus(other)); h.event(Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }); h.step(); if h.state().p.chat.chat.busy { h.state_mut().p.chat.chat.interrupt(); idle(&mut h); } assert!(!h.state().p.chat.chat.items.iter().any(|i| format!("{:?}", i.body).contains("Allowed")));
    // pickers
    button(&mut h, pos2(180.0, 787.0)); h.run_steps(15); shot(&mut h, "claude-chat-modes.png"); key(&mut h, Key::ArrowDown, Modifiers::NONE); key(&mut h, Key::Enter, Modifiers::NONE); h.run_steps(5); assert_eq!(h.state().s.cp_mode, "default"); assert!(toast(&h, "Claude asks before every edit and command"));
    button(&mut h, pos2(75.0, 821.0)); h.run_steps(15); key(&mut h, Key::ArrowDown, Modifiers::NONE); key(&mut h, Key::ArrowDown, Modifiers::NONE); key(&mut h, Key::Enter, Modifiers::NONE); h.run_steps(5); assert_eq!(h.state().s.cp_effort.as_deref(), Some("low")); assert!(toast(&h, "Effort: Low effort"));
    button(&mut h, pos2(33.0, 787.0)); assert!(h.state().acts.iter().any(|a| matches!(a, ClaudeAction::AttachDialog))); button(&mut h, pos2(85.0, 787.0)); assert!(h.state().acts.iter().any(|a| matches!(a, ClaudeAction::Fix)));
    // a click in the list takes the entry, the send button sends; a suggestion sends its text
    click(&mut h, pos2(150.0, 735.0), PointerButton::Primary, 1); text(&mut h, "see @se"); h.run_steps(5); shot(&mut h, "claude-chat-b.png"); button(&mut h, pos2(100.0, 697.0)); assert_eq!(h.state().p.chat.input, "see @sections/intro.tex "); button(&mut h, pos2(327.0, 821.0)); idle(&mut h); assert!(read().contains("see @sections/intro.tex")); assert!(read().contains("--effort"), "{}", read());
    button(&mut h, pos2(274.0, 23.0)); h.run_steps(40); shot(&mut h, "claude-chat-b.png"); button(&mut h, pos2(150.0, 493.0)); idle(&mut h); assert!(read().contains("(booktabs)"));
}
#[test]
fn unfold_menu_offline() {
    let mut h = chat_harness("chatu", "slate"); say(&mut h, "hello"); idle(&mut h); h.state_mut().p.chat.to_bottom(); shot(&mut h, "claude-chat-u1.png");
    // the "Thought" line and the "Read" card open and close with a click
    let n = h.state().p.chat.laid_count(); button(&mut h, pos2(80.0, 107.0)); h.run_steps(5); shot(&mut h, "claude-chat-u2.png"); assert!(h.state().p.chat.laid_count() > n);
    click(&mut h, pos2(150.0, 300.0), PointerButton::Secondary, 1); h.run_steps(20); shot(&mut h, "claude-chat-context.png"); key(&mut h, Key::Escape, Modifiers::NONE); h.run_steps(5);
    // the switch leads to the terminals and back, the chat stays
    let n = h.state().p.chat.chat.items.len(); button(&mut h, pos2(306.0, 23.0)); assert!(h.state().p.in_terminal()); until(&mut h, "tab", |s| s.p.tab_names().len() == 1); button(&mut h, pos2(306.0, 23.0)); assert!(!h.state().p.in_terminal()); assert_eq!(h.state().p.chat.chat.items.len(), n);
    let d = tmp("off"); let mut h = harness_at(d, None, "slate"); h.state_mut().p = ClaudePanel::new(rc_core::Waker::none()).with_cli(Some("/no/claude".into()), false); h.run_steps(5); std::thread::sleep(Duration::from_millis(200)); h.run_steps(20); shot(&mut h, "claude-offline.png");
}
#[test]
fn while_claude_works() {
    let mut h = chat_harness("chatw", "slate"); store(&h); let toast = |h: &H, t: &str| h.state().acts.iter().any(|a| matches!(a, ClaudeAction::Toast(x) if x == t)); h.run_steps(5);
    say(&mut h, "slow"); until(&mut h, "answer", |s| matches!(&s.p.chat.chat.items.last().unwrap().body, rc_term::chat::Body::Bot(_)));
    h.state_mut().p.fix(FixInfo { message: "x".into(), ..Default::default() }); h.run_steps(3); assert!(toast(&h, "Claude is still working — try again when it is done"));
    // another chat is refused, the history closes with Esc and with a click outside
    button(&mut h, pos2(230.0, 23.0)); until(&mut h, "list", |s| s.p.session_count() == 5); h.run_steps(5); button(&mut h, pos2(150.0, 140.0)); assert!(toast(&h, "Claude is still working — stop it first")); assert_eq!(h.state().p.chat.chat.title, "slow");
    // a second message waits for the first turn, the Stop button ends it
    say(&mut h, "second one"); assert!(h.state().p.chat.chat.items.iter().any(|i| format!("{:?}", i.body).contains("second one"))); assert!(h.state().p.chat.chat.busy); button(&mut h, pos2(327.0, 821.0)); idle(&mut h); assert!(std::fs::read_to_string(h.state().dir.join("../log.jsonl")).unwrap().contains("second one"));
    // no tab: dropped files have nowhere to go
    h.state_mut().p.set_terminal(true); until(&mut h, "tab", |s| s.p.tab_names().len() == 1); click(&mut h, pos2(40.0, 56.0), PointerButton::Middle, 1); h.run_steps(3); assert!(h.state().p.tab_names().is_empty()); h.state_mut().p.attach(vec!["a.pdf".into()]); h.run_steps(3); assert!(toast(&h, "Open a Claude Code tab first, then drop the files again"));
    // "+" in the header opens a Claude tab here
    button(&mut h, pos2(274.0, 23.0)); until(&mut h, "tab", |s| s.p.tab_names().len() == 1);
}
