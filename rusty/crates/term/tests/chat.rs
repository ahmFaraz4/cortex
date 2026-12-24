//! The chat against a stand-in CLI (testdata/fake_claude.py). Needs Python, which the runners have.
use rc_core::Waker;
use rc_term::{chat::*, Chat, ChatEvent};
use std::{path::PathBuf, time::{Duration, Instant}};

/// A program that starts the stand-in; on Windows a .cmd file, like the one npm installs.
fn cli(dir: &std::path::Path, log: &std::path::Path) -> PathBuf {
    let py = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata/fake_claude.py");
    if cfg!(windows) { let p = dir.join("claude.cmd"); std::fs::write(&p, format!("@set FAKE_CLAUDE_LOG={}\r\n@python \"{}\" %*\r\n", log.display(), py.display())).unwrap(); p }
    else { let p = dir.join("claude"); std::fs::write(&p, format!("#!/bin/sh\nFAKE_CLAUDE_LOG='{}' exec python3 '{}' \"$@\"\n", log.display(), py.display())).unwrap(); #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap(); } p }
}
struct T { c: Chat, cx: SendCx, ev: Vec<ChatEvent>, log: PathBuf, _d: PathBuf }
fn setup(name: &str) -> T {
    let d = std::env::temp_dir().join(format!("rc-chat-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let w = d.join("My Project"); std::fs::create_dir_all(&w).unwrap();
    let log = d.join("log.jsonl"); let cx = SendCx { cli: cli(&d, &log), cwd: w, mode: "acceptEdits".into(), context: context_line("main.tex", Some(12), "main.tex", "/b"), ..Default::default() };
    T { c: Chat::new(Waker::none()), cx, ev: vec![], log, _d: d }
}
impl T {
    fn until(&mut self, what: &str, f: impl Fn(&Chat) -> bool) { let t = Instant::now(); loop { let e = self.c.poll(); self.ev.extend(e); if f(&self.c) { return; } assert!(t.elapsed() < Duration::from_secs(25), "waiting for {what}: {:#?}", self.c.items); std::thread::sleep(Duration::from_millis(5)); } }
    fn say(&mut self, s: &str) { let cx = self.cx.clone(); self.c.send(s, vec![], &cx); }
    fn log(&self) -> Vec<serde_json::Value> { std::fs::read_to_string(&self.log).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect() }
}
fn rid(c: &Chat) -> String { c.open_card().unwrap().rid.clone() }

#[test]
fn a_whole_turn_with_permission() {
    let mut t = setup("turn"); t.say("Make it shorter, perm"); assert!(t.c.busy); assert_eq!(t.c.title, "Make it shorter, perm");
    t.until("card", |c| c.open_card().is_some());
    let kinds: Vec<&str> = t.c.items.iter().map(|i| match &i.body { Body::User { .. } => "user", Body::Bot(_) => "bot", Body::Think { .. } => "think", Body::Tool(_) => "tool", Body::Card(_) => "card", _ => "?" }).collect();
    assert_eq!(kinds, ["user", "think", "bot", "tool", "tool", "bot", "tool", "card"]);
    assert!(matches!(&t.c.items[1].body, Body::Think { text, secs: Some(_) } if text.contains("main.tex")));
    assert!(matches!(&t.c.items[2].body, Body::Bot(s) if s.ends_with("First I look at the file:")));
    let Body::Tool(e) = &t.c.items[4].body else { panic!() }; assert_eq!((e.state, tool_label(&e.name), tool_what(&e.input, &t.cx.cwd).as_str()), (ToolState::Done, "Edit", "main.tex"));
    assert!(t.ev.contains(&ChatEvent::Touched { tool: "Edit".into(), file: e.input["file_path"].as_str().map(Into::into), edit: true }));
    assert!(t.ev.iter().any(|e| matches!(e, ChatEvent::Models(m) if m[0].name == "Default" && m.len() == 2)));
    let r = rid(&t.c); t.c.answer_permission(&r, PermAnswer::Always, ""); t.until("end", |c| !c.busy);
    assert!(matches!(&t.c.items[7].body, Body::Card(c) if c.done == Some(("Always allow Bash(latexmk:*)".into(), true))));
    assert!(matches!(&t.c.items[6].body, Body::Tool(x) if x.out == "Output written on main.pdf"));
    assert_eq!((t.c.ctx_tokens, t.c.limit5h, t.c.commands.as_ref().unwrap().len()), (11840, Some(0.42), 2));
    let l = t.log(); assert!(l.iter().any(|m| m["type"] == "user" && m["message"]["content"][0]["text"].as_str().unwrap().ends_with("caret at line 12. Main document: main.tex; build output goes to /b.]")));
    assert!(l.iter().any(|m| m["response"]["response"]["updatedPermissions"][0]["type"] == "addRules"));
}
#[test]
fn deny_with_reason_question_and_plan() {
    let mut t = setup("cards"); t.say("perm"); t.until("card", |c| c.open_card().is_some());
    let r = rid(&t.c); assert!(t.c.answer_permission(&r, PermAnswer::Deny, " use lualatex ")); t.until("end", |c| !c.busy);
    assert!(t.c.items.iter().any(|i| matches!(&i.body, Body::Tool(x) if x.state == ToolState::Failed && x.out == "The user denied this and said: use lualatex")));
    t.say("a question"); t.until("question", |c| c.open_card().is_some()); let r = rid(&t.c);
    t.c.answer_question(&r, Some(vec![("Which table style should I use?".into(), "Grid, wide".into())])); t.until("end", |c| !c.busy);
    assert!(t.c.items.iter().any(|i| matches!(&i.body, Body::Bot(s) if s.contains("Grid, wide"))), "{:?}", t.c.items.last());
    t.say("a plan"); t.until("plan", |c| c.open_card().is_some()); let r = rid(&t.c); t.c.answer_plan(&r, PlanAnswer::Ask, ""); t.until("end", |c| !c.busy);
    assert!(t.ev.contains(&ChatEvent::Mode("default".into())));
    t.say("cancel"); t.until("end", |c| !c.busy); assert!(matches!(&t.c.items.last().unwrap().body, Body::Card(c) if c.done == Some(("Cancelled".into(), false))));
    t.say("odd"); t.until("end", |c| !c.busy); assert!(t.log().iter().any(|m| m["response"]["error"] == "Not supported by rustyCortex"));
}
#[test]
fn stop_crash_and_resume() {
    let mut t = setup("stop"); t.say("slow"); t.until("text", |c| matches!(&c.items.last().unwrap().body, Body::Bot(s) if s == "Working"));
    t.c.interrupt(); t.until("stopped", |c| !c.busy); assert!(t.c.is_running());
    t.say("error"); t.until("end", |c| !c.busy); assert!(matches!(&t.c.items.last().unwrap().body, Body::Error(s) if s == "Something broke"));
    t.say("crash"); t.until("crash", |c| !c.busy); assert!(!t.c.is_running());
    assert!(matches!(&t.c.items.last().unwrap().body, Body::ErrorCode(h, e) if h == "Claude Code stopped (exit 3):" && e == "fatal: out of paper"), "{:?}", t.c.items.last());
    t.cx.effort = Some("high".into()); t.cx.model = Some("opus".into()); t.say("again"); t.until("end", |c| !c.busy);
    let l = t.log(); let a: Vec<String> = l.iter().rev().find_map(|m| m["argv"].as_array()).unwrap().iter().map(|x| x.as_str().unwrap().into()).collect();
    assert!(a.join(" ").ends_with("--permission-mode acceptEdits --model opus --effort high --resume 0a0a0a0a-0000-4000-8000-000000000009"), "{a:?}");
    // a live model change needs no restart, an effort change does
    t.c.set_model("default", "Default"); let n = t.ev.len(); t.until("toast", |_| true); let s = Instant::now(); while !t.ev[n..].contains(&ChatEvent::Toast("Model: Default".into())) { assert!(s.elapsed().as_secs() < 10); t.until("toast", |_| true); }
    t.c.set_effort(); assert!(!t.c.is_running());
}
#[test]
fn missing_program() {
    let mut t = setup("missing"); t.cx.cli = "/no/such/claude".into(); t.say("hi"); t.until("error", |c| !c.busy);
    assert!(matches!(&t.c.items.last().unwrap().body, Body::Error(s) if s.starts_with("Claude Code could not be started")));
}
#[test]
fn attachments_and_fix_prompt() {
    let mut t = setup("att"); let img = Attachment::from_bytes("a.png", vec![1, 2, 3]).unwrap(); assert!(Attachment::from_bytes("a.exe", vec![0; 9]).is_none());
    let cx = t.cx.clone(); t.c.send("", vec![img, Attachment::text("n.txt", "hello")], &cx); t.until("end", |c| !c.busy);
    let l = t.log(); let c = &l.iter().find(|m| m["type"] == "user").unwrap()["message"]["content"];
    assert_eq!(c[0]["source"]["data"], "AQID"); assert_eq!(c[1]["text"], "<attached-file name=\"n.txt\">\nhello\n</attached-file>"); assert!(c[2]["text"].as_str().unwrap().starts_with("See the attachment."));
    assert_eq!(t.c.title, "a.png");
    let f = FixInfo { message: "Undefined control sequence".into(), file: "a.tex".into(), line: Some(2), main: "main.tex".into(), build_dir: "/b".into(), ..Default::default() }.excerpts("one\n\\two\nthree\nfour\nfive\nsix", "x\ny\n! Undefined control sequence.\nl.2 \\two");
    let p = f.prompt(); assert!(p.contains("File: a.tex, line 2") && p.contains("1: one\n2: \\two\n3: three\n4: four\n5: five\n\n") && p.contains("l.2 \\two") && p.ends_with("runs pdflatex with output in /b."), "{p}");
}
#[test]
fn stored_chats() {
    // the only test that changes the home folder of this process
    let h = std::env::temp_dir().join(format!("rc-home-{}", std::process::id())); let _ = std::fs::remove_dir_all(&h);
    let proj = h.join("Pro ject"); let base = h.join(".claude/projects"); std::fs::create_dir_all(proj.join("sub")).unwrap();
    unsafe { std::env::set_var("RUSTYCORTEX_HOME", &h) };
    let dir = |p: &std::path::Path| base.join(rc_core::paths::norm(p).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>());
    let put = |p: &std::path::Path, cwd: &std::path::Path, id: &str, lines: &[serde_json::Value]| { let d = dir(p); std::fs::create_dir_all(&d).unwrap(); let mut s = String::new(); for l in lines { let mut l = l.clone(); l["cwd"] = rc_core::paths::norm(cwd).into(); s += &format!("{l}\n"); } std::fs::write(d.join(format!("{id}.jsonl")), s).unwrap(); };
    use serde_json::json; let user = |t: &str| json!({"type":"user","message":{"role":"user","content":t}});
    put(&proj, &proj, "one", &[user("<command-name>x</command-name>"), user("Check   the units\n\n[Cortex: the user has a.tex open.]"),
        json!({"type":"assistant","message":{"id":"m","content":[{"type":"text","text":"Fine."},{"type":"tool_use","id":"t","name":"Edit","input":{"file_path":"x"}}]}}), json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t","content":"ok"}]}}), user("[Request interrupted by user]")]);
    put(&proj, &proj, "two", &[user("first"), json!({"type":"custom-title","customTitle":"My title"})]);
    put(&proj, &proj, "empty", &[json!({"type":"assistant","message":{"content":[]}})]);
    put(&proj.join("sub"), &proj.join("sub"), "sub", &[user("In a subfolder")]); put(&h.join("Pro ject-other"), &h.join("Pro ject-other"), "foreign", &[user("other project")]);
    let l = rc_term::sessions::list(&proj); let mut names: Vec<&str> = l.iter().map(|s| s.title.as_str()).collect(); names.sort(); assert_eq!(names, ["Check the units", "In a subfolder", "My title"]);
    let m = rc_term::sessions::transcript(&proj, "one"); let mut c = Chat::new(Waker::none()); c.open("one", "Check the units", &m);
    let b: Vec<String> = c.items.iter().map(|i| match &i.body { Body::User { text, .. } => text.clone(), Body::Bot(t) | Body::Note(t) => t.clone(), Body::Tool(t) => format!("{:?}", t.state), _ => "?".into() }).collect();
    assert_eq!(b, ["Check   the units", "Fine.", "Done", "Stopped", "Chat continued — Claude remembers everything above."]); assert_eq!(c.session(), Some("one"));
    assert!(rc_term::sessions::transcript(&proj, "../one").is_empty());
}
