//! The terminal with real programs.
use rc_core::Waker;
use rc_term::{vt::term::TermMode, SpawnOpts, TermEvent, Terminal};
use std::{path::Path, sync::{atomic::{AtomicU32, Ordering::SeqCst}, Arc}, time::{Duration, Instant}};

fn wait(t: &Terminal, what: &str, f: impl Fn(&str) -> bool) -> String { let s = Instant::now(); loop { let x = t.text(); if f(&x) { return x; } assert!(s.elapsed() < Duration::from_secs(25), "waiting for {what}:\n{x}"); std::thread::sleep(Duration::from_millis(20)); } }
const NL: &str = "\r";

#[test]
fn shell_echo_exit() {
    let n = Arc::new(AtomicU32::new(0)); let n2 = n.clone();
    let t = Terminal::spawn(SpawnOpts::shell(&std::env::temp_dir()).size(70, 20).env("RC_X", "pty-works"), Waker::new(move || { n2.fetch_add(1, SeqCst); }));
    t.write(format!("echo {}{NL}", if cfg!(windows) { "%RC_X%-%TERM%" } else { "$RC_X-$TERM-$COLORTERM" }));
    wait(&t, "echo", |s| s.contains(if cfg!(windows) { "pty-works-xterm-256color" } else { "pty-works-xterm-256color-truecolor" }));
    // output does not wake the UI again until it has looked
    t.take_dirty(); t.poll(); let a = n.load(SeqCst);
    t.write(if cfg!(windows) { format!("for /L %i in (1,1,3000) do @echo line %i{NL}") } else { format!("seq -f 'line %.0f' 3000{NL}") });
    wait(&t, "flood", |s| s.contains("line 3000")); assert!(n.load(SeqCst) - a <= 5, "{} wake-ups", n.load(SeqCst) - a);
    assert!(t.lock().grid().history_size() > 2500);
    t.write(format!("exit 7{NL}")); wait(&t, "end", |s| s.contains("[session ended]"));
    assert!(!t.is_running()); assert!(t.poll().contains(&TermEvent::Exit(7)));
}
use rc_term::vt::grid::Dimensions;
#[test]
fn many_titles_wake_once() {
    if cfg!(windows) { return; }                                                                   // there `shell_echo_exit` covers it: cmd sets a title per command
    let n = Arc::new(AtomicU32::new(0)); let n2 = n.clone(); let t = Terminal::spawn(SpawnOpts::shell(Path::new("/tmp")), Waker::new(move || { n2.fetch_add(1, SeqCst); }));
    t.write("echo rea''dy\r"); wait(&t, "prompt", |s| s.contains("\nready")); std::thread::sleep(Duration::from_millis(100)); t.take_dirty(); t.poll(); let a = n.load(SeqCst);
    t.write("for i in $(seq 3000); do printf '\\033]0;t%s\\007' $i; done; echo do''ne\r"); wait(&t, "end", |s| s.contains("\ndone"));
    assert!(n.load(SeqCst) - a <= 5, "{} wake-ups", n.load(SeqCst) - a); let e = t.poll(); assert_eq!(e.iter().filter(|e| matches!(e, TermEvent::Title(_))).count(), 1, "{e:?}");
}
#[test]
fn resize_reaches_the_program_once_settled() {
    if cfg!(windows) { return; }                                                                   // no simple size query in cmd
    let t = Terminal::spawn(SpawnOpts::shell(Path::new("/tmp")).size(80, 24), Waker::none());
    t.write("trap 'echo size $(stty size)' WINCH\r"); wait(&t, "prompt", |s| s.contains("WINCH"));
    for c in 60..75 { t.resize(c, 20); std::thread::sleep(Duration::from_millis(10)); }
    t.write("\r"); let s = wait(&t, "size", |s| s.contains("size 20 74")); assert_eq!(s.matches("size 20 ").count(), 1, "{s}");
}
#[test]
fn claude_command_line() {
    // a path with a blank and brackets: the program must start inside the shell, with its argument
    let d = std::env::temp_dir().join(format!("rc cli (x) {}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
    let p = d.join(if cfg!(windows) { "claude.cmd" } else { "claude" });
    std::fs::write(&p, if cfg!(windows) { "@echo args=%*\r\n" } else { "#!/bin/sh\necho \"args=$*\"\n" }).unwrap();
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap(); }
    let t = Terminal::spawn(SpawnOpts::claude(&p, Some("abc-1; x"), &d).size(100, 20), Waker::none());
    wait(&t, "args", |s| s.contains("args=--resume abc-1x")); assert!(t.is_running());
}
#[test]
fn kill_ends_the_tree() {
    let t = Terminal::spawn(SpawnOpts::shell(&std::env::temp_dir()), Waker::none());
    t.write(if cfg!(windows) { format!("ping -n 60 127.0.0.1{NL}") } else { format!("echo go; sleep 60{NL}") }); wait(&t, "start", |s| s.contains("127.0.0.1") || s.contains("\ngo"));
    t.kill(); let s = Instant::now(); while t.is_running() { assert!(s.elapsed().as_secs() < 20); std::thread::sleep(Duration::from_millis(20)); }
}
#[cfg(unix)]
#[test]
fn full_screen_programs() {
    let f = std::env::temp_dir().join(format!("rc-less-{}", std::process::id())); std::fs::write(&f, (1..500).map(|i| format!("row {i}\n")).collect::<String>()).unwrap();
    let t = Terminal::spawn(SpawnOpts::shell(Path::new("/tmp")).size(80, 24), Waker::none());
    if rc_core::proc::which("less").is_some() {
        t.write(format!("less {}\r", f.display())); wait(&t, "less", |s| s.contains("row 23\n")); assert!(t.lock().mode().contains(TermMode::ALT_SCREEN));
        t.write("G"); wait(&t, "end of file", |s| s.contains("row 499")); t.write("q"); wait(&t, "back", |s| !s.contains("row 499")); assert!(!t.lock().mode().contains(TermMode::ALT_SCREEN));
    }
    if rc_core::proc::which("vim").is_some() {
        t.write(format!("vim -u NONE -N {}\r", f.display())); wait(&t, "vim", |s| s.contains("row 20")); t.write("ggihello \x1b"); wait(&t, "typed", |s| s.contains("hello row 1")); t.write(":q!\r"); wait(&t, "closed", |s| !s.contains("hello row 1"));
    }
}
#[test]
fn queries_are_answered_and_unclosed_updates_shown() {
    if cfg!(windows) { return; }                                                                   // ConPTY answers itself
    let t = Terminal::spawn(SpawnOpts::shell(Path::new("/tmp")).size(80, 24), Waker::none());
    t.write("printf '\\033]11;?\\007'; read -t 3 -n 24 a; printf '%q\\n' \"$a\"\r"); wait(&t, "colour", |s| s.contains("rgb:1a1a/1b1b/1e1e"));
    t.write("\r\rprintf '\\033[?2026hlate'\r"); wait(&t, "update", |s| s.contains("\nlate") || s.contains("late"));
    t.write("printf '\\033]52;c;aGk=\\007'\r"); let s = Instant::now(); while !t.poll().contains(&TermEvent::Clipboard("hi".into())) { assert!(s.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(20)); }
}
