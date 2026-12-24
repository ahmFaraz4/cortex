//! One chat with Claude Code, the way its VS Code extension talks to it:
//! `claude -p --input-format stream-json --output-format stream-json --permission-prompt-tool stdio …`, one JSON object per
//! line in both directions. The model of the conversation is [`Chat::items`]; the UI draws it and calls the methods here.
//!
//! Call [`Chat::poll`] once per frame (also while the panel is hidden) and request a repaint after [`Chat::next_deadline`].
use crate::sessions::strip_context;
use base64::Engine;
use rc_core::{Jobs, Waker};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, ffi::OsString, io::{BufRead, BufReader, Read, Write}, path::{Path, PathBuf}, process::Stdio, sync::{atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, mpsc, Arc}, time::{Duration, Instant}};

/// Where and how the CLI is started; given with every message because it can change in between.
#[derive(Clone, Debug, Default)]
pub struct SendCx { pub cli: PathBuf, /// the project folder
    pub cwd: PathBuf, pub mode: String, pub model: Option<String>, pub effort: Option<String>, /// PATH incl. TeX folders
    pub path_env: Option<OsString>, /// see [`context_line`]
    pub context: String }
/// The line that silently tells Claude what the user looks at. It starts with `[Cortex:` as in the old app, so that both
/// apps hide it in the history.
pub fn context_line(file: &str, caret_line: Option<usize>, main: &str, build_dir: &str) -> String {
    let q = |s: &str| s.replace(']', ")");
    format!("[Cortex: the user has {} open in the editor{}. Main document: {}; build output goes to {}.]", q(file), caret_line.map_or(String::new(), |l| format!(", caret at line {l}")), q(main), q(build_dir))
}
#[derive(Clone, Debug, PartialEq)]
pub struct Model { pub value: String, pub name: String, pub description: String }
#[derive(Clone, Debug, PartialEq)]
pub struct Command { pub name: String, pub description: String }

/// Kept in memory, never written to a temporary file.
#[derive(Clone, Debug, PartialEq)]
pub enum AttKind { Image { mime: String, data: Arc<Vec<u8>> }, Pdf(Arc<Vec<u8>>), Text(Arc<String>), /// only the name is known (history)
    Name }
#[derive(Clone, Debug, PartialEq)]
pub struct Attachment { pub name: String, pub kind: AttKind }
const TXT_EXT: &[&str] = &["tex", "bib", "sty", "cls", "txt", "md", "csv", "tsv", "dat", "json", "py", "m", "lua", "js", "ts", "c", "cpp", "h", "java", "log", "xml", "yml", "yaml", "ini", "cfg", "html", "css"];
impl Attachment {
    /// `None`: this kind of file cannot be sent.
    pub fn from_bytes(name: &str, b: Vec<u8>) -> Option<Self> {
        let ext = rc_core::util::ext_of(name);
        let kind = match ext.as_str() {
            "png" => AttKind::Image { mime: "image/png".into(), data: b.into() }, "jpg" | "jpeg" => AttKind::Image { mime: "image/jpeg".into(), data: b.into() },
            "gif" => AttKind::Image { mime: "image/gif".into(), data: b.into() }, "webp" => AttKind::Image { mime: "image/webp".into(), data: b.into() },
            "pdf" => AttKind::Pdf(b.into()),
            e if TXT_EXT.contains(&e) || b.len() < 400_000 && !b[..b.len().min(4000)].contains(&0) => AttKind::Text(Arc::new(String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))),
            _ => return None,
        };
        Some(Attachment { name: name.into(), kind })
    }
    pub fn text(name: impl Into<String>, t: impl Into<String>) -> Self { Attachment { name: name.into(), kind: AttKind::Text(Arc::new(t.into())) } }
    fn block(&self) -> Value {
        let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        match &self.kind {
            AttKind::Image { mime, data } => json!({"type":"image","source":{"type":"base64","media_type":mime,"data":b64(data)}}),
            AttKind::Pdf(d) => json!({"type":"document","source":{"type":"base64","media_type":"application/pdf","data":b64(d)},"title":self.name}),
            AttKind::Text(t) => json!({"type":"text","text":format!("<attached-file name=\"{}\">\n{t}\n</attached-file>", self.name.replace('"', "'"))}),
            AttKind::Name => json!({"type":"text","text":self.name}),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolState { Running, Done, Failed }
#[derive(Clone, Debug)]
pub struct Tool { pub id: String, pub name: String, pub input: Value, pub state: ToolState, /// output of commands, error texts
    pub out: String }
#[derive(Clone, Debug)]
pub enum CardKind { Permission { tool: String, input: Value, suggestions: Vec<Value>, description: String, display_name: String }, Question { input: Value }, Plan { input: Value } }
/// Something Claude waits for.
#[derive(Clone, Debug)]
pub struct Card { pub rid: String, pub kind: CardKind, /// the answer as text, and whether it was a yes
    pub done: Option<(String, bool)> }
#[derive(Clone, Debug)]
pub enum Body {
    User { text: String, atts: Vec<Attachment> }, /// Markdown
    Bot(String), Think { text: String, /// set when finished
        secs: Option<u64> },
    Tool(Tool), Card(Card), Error(String), /// error with a block of output below
    ErrorCode(String, String), Note(String),
}
/// `rev` grows when the content changes (for layout caches).
#[derive(Clone, Debug)]
pub struct Item { pub id: u64, pub rev: u32, pub body: Body, /// from an earlier session: no animation, edits folded
    pub hist: bool, pub born: Instant }

/// What the app or panel has to react to.
#[derive(Clone, Debug, PartialEq)]
pub enum ChatEvent {
    Toast(String), /// Claude changed files or ran a command: look for outside changes; `edit` = surely an edit (then always refresh and compile)
    Touched { tool: String, file: Option<String>, edit: bool },
    /// the CLI or an answer changed the permission mode: save it
    Mode(String), /// the CLI reported its models: save them
    Models(Vec<Model>), /// a turn has ended
    TurnDone,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PermAnswer { Allow, /// allow and apply the CLI's suggestion
    Always, Deny }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlanAnswer { Auto, Ask, KeepPlanning }

enum Ctl { Init, Interrupt, Model(String), Mode, }
enum Msg { Line(Value), Closed(i32, String), Failed(String) }
struct Proc { tx: Option<mpsc::Sender<String>>, pid: Arc<AtomicU32>, dead: Arc<AtomicBool>, r#gen: u64 }
impl Proc { fn write(&self, v: &Value) { if let Some(t) = &self.tx { let _ = t.send(format!("{v}\n")); } }
    fn kill(&self) { if !self.dead.swap(true, SeqCst) { let p = self.pid.load(SeqCst); if p != 0 { std::thread::spawn(move || rc_core::proc::kill_tree(p)); } } } }
impl Drop for Proc { fn drop(&mut self) { self.kill(); } }

/// See the module text.
pub struct Chat {
    pub items: Vec<Item>,
    /// title of the chat, empty for a new one
    pub title: String,
    /// Claude works on something
    pub busy: bool,
    /// the CLI's own `/` commands, `None` before the first start
    pub commands: Option<Vec<Command>>,
    /// size of the context in tokens (0 = unknown)
    pub ctx_tokens: u64,
    /// use of the 5 h limit, 0..1
    pub limit5h: Option<f64>,
    sid: Option<String>, resume: Option<String>, mode: String,
    proc: Option<Proc>, jobs: Jobs<(u64, Msg)>, r#gen: u64, next_id: u64, next_rid: u64,
    ctl: HashMap<String, (Ctl, Instant)>, held: Vec<Value>, ready: bool, pending: u32, restart_after: bool, free_at: Option<Instant>,
    tools: HashMap<String, usize>, streamed: HashSet<String>, msg_id: String, live: Option<usize>, think: Option<(usize, Instant)>, blk: String,
    events: Vec<ChatEvent>,
}
impl Chat {
    pub fn new(waker: Waker) -> Self {
        Chat { items: vec![], title: String::new(), busy: false, commands: None, ctx_tokens: 0, limit5h: None, sid: None, resume: None, mode: "acceptEdits".into(), proc: None, jobs: Jobs::new(waker), r#gen: 0, next_id: 1, next_rid: 0, ctl: HashMap::new(), held: vec![], ready: false, pending: 0, restart_after: false, free_at: None, tools: HashMap::new(), streamed: HashSet::new(), msg_id: String::new(), live: None, think: None, blk: String::new(), events: vec![] }
    }
    /// The session this chat belongs to (highlighted in the history).
    pub fn session(&self) -> Option<&str> { self.sid.as_deref().or(self.resume.as_deref()) }
    pub fn is_running(&self) -> bool { self.proc.is_some() }

    fn add(&mut self, body: Body) -> usize { self.add_at(body, false) }
    fn add_at(&mut self, body: Body, hist: bool) -> usize { let id = self.next_id; self.next_id += 1; self.items.push(Item { id, rev: 0, body, hist, born: Instant::now() }); self.items.len() - 1 }
    fn edit(&mut self, i: usize) -> &mut Body { let x = &mut self.items[i]; x.rev += 1; &mut x.body }

    // ---- what the user does ----
    /// Sends a message; starts the CLI if it does not run. `/clear` and `/new` are for the caller ([`Self::reset`]).
    pub fn send(&mut self, text: &str, atts: Vec<Attachment>, cx: &SendCx) {
        let text = text.trim(); if text.is_empty() && atts.is_empty() { return; }
        let slash = atts.is_empty() && text.strip_prefix('/').is_some_and(|r| r.starts_with(|c: char| c.is_alphanumeric() || "_:.-".contains(c)));
        let mut content: Vec<Value> = atts.iter().map(Attachment::block).collect();
        let mut t = if text.is_empty() { "See the attachment.".to_string() } else { text.to_string() };
        if !cx.context.is_empty() && !slash { t += "\n\n"; t += &cx.context; }
        content.push(json!({"type":"text","text":t}));
        if self.title.is_empty() { self.title = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect(); if self.title.is_empty() { self.title = atts[0].name.clone(); } }
        self.add(Body::User { text: text.into(), atts });
        self.streamed.clear(); self.pending += 1; self.busy = true; self.free_at = None;
        if self.proc.is_none() { self.start(cx); }
        let m = json!({"type":"user","message":{"role":"user","content":content}});
        if self.ready { if let Some(p) = &self.proc { p.write(&m); } } else { self.held.push(m); }
    }
    /// The command line, without the program.
    fn args(&self, cx: &SendCx) -> Vec<String> {
        let mut a: Vec<String> = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--permission-prompt-tool", "stdio", "--permission-mode"].map(String::from).into();
        a.push(if cx.mode.is_empty() { "acceptEdits".into() } else { cx.mode.clone() });
        if let Some(m) = &cx.model && m != "default" && !m.is_empty() && m.chars().all(|c| c.is_ascii_alphanumeric() || "_.:[]-".contains(c)) { a.extend(["--model".into(), m.clone()]); }
        if let Some(e) = &cx.effort && ["low", "medium", "high", "xhigh", "max"].contains(&e.as_str()) { a.extend(["--effort".into(), e.clone()]); }
        if let Some(r) = self.session() && r.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c)) { a.extend(["--resume".into(), r.into()]); }
        a
    }
    fn start(&mut self, cx: &SendCx) {
        self.r#gen += 1; let g = self.r#gen; self.mode = cx.mode.clone(); self.ready = false;
        let mut c = rc_core::proc::Cmd::new(cx.cli.as_os_str()).args(self.args(cx)).cwd(&cx.cwd);
        if let Some(p) = &cx.path_env { c = c.env("PATH", p.clone()); }
        let (tx, rx) = mpsc::channel::<String>(); let out = self.jobs.sender();
        let (pid, dead) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let (pid2, dead2) = (pid.clone(), dead.clone());
        std::thread::spawn(move || {
            let mut c = c.command(); c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let mut ch = match c.spawn() { Ok(c) => c, Err(e) => { out.send((g, Msg::Failed(e.to_string()))); return } };
            pid2.store(ch.id(), SeqCst); if dead2.load(SeqCst) { rc_core::proc::kill_tree(ch.id()); }
            let (mut si, so, mut se) = (ch.stdin.take().unwrap(), ch.stdout.take().unwrap(), ch.stderr.take().unwrap());
            std::thread::spawn(move || while let Ok(l) = rx.recv() { if si.write_all(l.as_bytes()).and_then(|_| si.flush()).is_err() { break } });
            let err = Arc::new(parking_lot::Mutex::new(Vec::<u8>::new())); let e2 = err.clone();
            let et = std::thread::spawn(move || { let mut b = [0u8; 4096]; while let Ok(n) = se.read(&mut b) { if n == 0 { break } let mut e = e2.lock(); e.extend_from_slice(&b[..n]); let k = e.len().saturating_sub(8000); e.drain(..k); } });
            let mut r = BufReader::with_capacity(1 << 16, so); let mut line = vec![];
            loop { line.clear(); match r.read_until(b'\n', &mut line) { Ok(0) | Err(_) => break, Ok(_) => if let Ok(v) = serde_json::from_slice::<Value>(&line) && !out.send((g, Msg::Line(v))) { break } } }
            let code = ch.wait().ok().and_then(|s| s.code()).unwrap_or(-1); pid2.store(0, SeqCst);
            let t0 = Instant::now(); while !et.is_finished() && t0.elapsed() < Duration::from_millis(300) { std::thread::sleep(Duration::from_millis(5)); }
            let e = String::from_utf8_lossy(&err.lock()).trim().to_string(); out.send((g, Msg::Closed(code, e)));
        });
        self.proc = Some(Proc { tx: Some(tx), pid, dead, r#gen: g });
        // handshake: Claude Code reports its models and commands
        self.request(json!({"subtype":"initialize"}), Ctl::Init, 30.0);
    }
    fn request(&mut self, r: Value, k: Ctl, secs: f64) {
        let Some(p) = &self.proc else { return }; self.next_rid += 1; let id = format!("cx{}", self.next_rid);
        p.write(&json!({"type":"control_request","request_id":id,"request":r}));
        self.ctl.insert(id, (k, Instant::now() + Duration::from_secs_f64(secs)));
    }
    fn reply(&self, rid: &str, r: Value) { if let Some(p) = &self.proc { p.write(&json!({"type":"control_response","response":{"subtype":"success","request_id":rid,"response":r}})); } }
    fn flush(&mut self) { self.ready = true; for m in std::mem::take(&mut self.held) { if let Some(p) = &self.proc { p.write(&m); } } }

    /// Stop button / Escape: asks the CLI to interrupt; if it does not answer within 3 s it is ended.
    pub fn interrupt(&mut self) {
        if self.proc.is_none() { self.busy = false; return; }
        self.cancel_cards();
        if self.ready { self.request(json!({"subtype":"interrupt"}), Ctl::Interrupt, 3.0); } else { self.stop(); }
    }
    /// Ends the CLI; the next message continues the same chat.
    pub fn stop(&mut self) {
        self.proc = None; self.ctl.clear(); self.held.clear(); self.ready = false; self.pending = 0; self.busy = false; self.free_at = None; self.restart_after = false;
        self.think_end(); self.live = None; self.cancel_cards();
    }
    /// New, empty chat.
    pub fn reset(&mut self) { self.stop(); self.items.clear(); self.title.clear(); self.sid = None; self.resume = None; self.ctx_tokens = 0; self.tools.clear(); self.streamed.clear(); }
    /// Shows an earlier chat; the next message continues it. `msgs` from [`crate::sessions::transcript`].
    pub fn open(&mut self, id: &str, title: &str, msgs: &[Value]) {
        self.reset(); self.resume = Some(id.into()); self.title = if title.is_empty() { "Earlier chat".into() } else { title.into() };
        for m in msgs { self.entry(m); }
        // nothing runs any more in a finished chat
        for i in &mut self.items { if let Body::Tool(t) = &mut i.body && t.state == ToolState::Running { t.state = ToolState::Done; } }
        self.add_at(Body::Note("Chat continued — Claude remembers everything above.".into()), true);
    }
    /// Changes the model of the running chat. Returns whether a toast "(from the next message)" is due later: the result
    /// comes as [`ChatEvent::Toast`].
    pub fn set_model(&mut self, value: &str, name: &str) {
        if self.ready && self.proc.is_some() { self.request(json!({"subtype":"set_model","model":value}), Ctl::Model(name.into()), 8.0); }
        else { if self.proc.is_some() { self.restart_soon(); } self.events.push(ChatEvent::Toast(format!("Model: {name}"))); }
    }
    pub fn set_mode(&mut self, mode: &str) { self.mode = mode.into(); if self.ready && self.proc.is_some() { self.request(json!({"subtype":"set_permission_mode","mode":mode}), Ctl::Mode, 8.0); } else if self.proc.is_some() { self.restart_soon(); } }
    /// The effort is a start option: the CLI is restarted before the next message.
    pub fn set_effort(&mut self) { if self.proc.is_some() { self.restart_soon(); } }
    fn restart_soon(&mut self) { if self.busy { self.restart_after = true; } else { self.stop(); } }

    fn finish_card(&mut self, rid: &str, label: String, ok: bool) { if let Some(i) = self.items.iter().rposition(|x| matches!(&x.body, Body::Card(c) if c.rid == rid && c.done.is_none())) && let Body::Card(c) = self.edit(i) { c.done = Some((label, ok)); } }
    fn cancel_cards(&mut self) { for i in &mut self.items { if let Body::Card(c) = &mut i.body && c.done.is_none() { c.done = Some(("Cancelled".into(), false)); i.rev += 1; } } }
    fn card(&self, rid: &str) -> Option<CardKind> { self.items.iter().rev().find_map(|x| match &x.body { Body::Card(c) if c.rid == rid && c.done.is_none() => Some(c.kind.clone()), _ => None }) }
    /// Is there an unanswered card?
    pub fn open_card(&self) -> Option<&Card> { self.items.iter().rev().find_map(|x| match &x.body { Body::Card(c) if c.done.is_none() => Some(c), _ => None }) }
    /// `why`: the text in the input box, sent as the reason of a refusal. Returns true when it was used.
    pub fn answer_permission(&mut self, rid: &str, a: PermAnswer, why: &str) -> bool {
        let Some(CardKind::Permission { input, suggestions, .. }) = self.card(rid) else { return false }; let why = why.trim();
        match a {
            PermAnswer::Deny => {
                self.reply(rid, json!({"behavior":"deny","message": if why.is_empty() { "The user denied this action. Do not retry it; continue without it or ask what to do instead.".to_string() } else { format!("The user denied this and said: {why}") }}));
                self.finish_card(rid, if why.is_empty() { "Denied".into() } else { format!("Denied: {why}") }, false); !why.is_empty()
            }
            PermAnswer::Allow => { self.reply(rid, json!({"behavior":"allow","updatedInput":input})); self.finish_card(rid, "Allowed".into(), true); false }
            PermAnswer::Always => {
                let label = suggestion_text(&suggestions);
                if let Some(m) = suggestions.iter().find(|x| x["type"] == "setMode").and_then(|x| x["mode"].as_str()) { self.mode = m.into(); self.events.push(ChatEvent::Mode(m.into())); }
                self.reply(rid, json!({"behavior":"allow","updatedInput":input,"updatedPermissions":suggestions})); self.finish_card(rid, label, true); false
            }
        }
    }
    /// `answers`: question text → answer. `None` = skipped.
    pub fn answer_question(&mut self, rid: &str, answers: Option<Vec<(String, String)>>) {
        let Some(CardKind::Question { mut input }) = self.card(rid) else { return };
        let Some(a) = answers else { self.reply(rid, json!({"behavior":"deny","message":"The user skipped the question. Continue with your best judgment."})); return self.finish_card(rid, "Skipped".into(), false) };
        let label = a.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(" · ");
        if !input.is_object() { input = json!({}); }
        input["answers"] = Value::Object(a.into_iter().map(|(q, a)| (q, Value::String(a))).collect());
        self.reply(rid, json!({"behavior":"allow","updatedInput":input})); self.finish_card(rid, label, true);
    }
    /// Returns true when `why` was used as feedback.
    pub fn answer_plan(&mut self, rid: &str, a: PlanAnswer, why: &str) -> bool {
        let Some(CardKind::Plan { input }) = self.card(rid) else { return false }; let why = why.trim();
        if a == PlanAnswer::KeepPlanning {
            self.reply(rid, json!({"behavior":"deny","message":format!("The user wants to keep planning.{}", if why.is_empty() { " Ask what to change.".into() } else { format!(" Feedback: {why}") })}));
            self.finish_card(rid, if why.is_empty() { "Keep planning".into() } else { format!("Keep planning: {why}") }, false); return !why.is_empty();
        }
        let mode = if a == PlanAnswer::Auto { "acceptEdits" } else { "default" };
        self.reply(rid, json!({"behavior":"allow","updatedInput":input,"updatedPermissions":[{"type":"setMode","mode":mode,"destination":"session"}]}));
        self.mode = mode.into(); self.events.push(ChatEvent::Mode(mode.into()));
        self.finish_card(rid, if a == PlanAnswer::Auto { "Approved — editing automatically" } else { "Approved — asking before edits" }.into(), true); false
    }

    // ---- what the CLI says ----
    /// Takes over everything that has arrived.
    pub fn poll(&mut self) -> Vec<ChatEvent> {
        for (g, m) in self.jobs.poll() {
            if self.proc.as_ref().is_none_or(|p| p.r#gen != g) { continue; }                              // an old process
            match m {
                Msg::Line(v) => self.line(v),
                Msg::Failed(e) => { self.stop(); self.add(Body::Error(format!("Claude Code could not be started: {e}"))); }
                Msg::Closed(code, err) => {
                    let busy = self.busy; self.stop();
                    if busy { let h = format!("Claude Code stopped{}", if code == 0 { String::new() } else { format!(" (exit {code})") });
                        let k = err.chars().count().saturating_sub(600); let e: String = err.chars().skip(k).collect();
                        self.add(if e.is_empty() { Body::Error(h + ".") } else { Body::ErrorCode(h + ":", e) }); }
                }
            }
        }
        let now = Instant::now();
        let late: Vec<String> = self.ctl.iter().filter(|(_, (_, t))| *t <= now).map(|(k, _)| k.clone()).collect();
        for k in late { if let Some((c, _)) = self.ctl.remove(&k) { self.answered(c, None); } }
        if self.free_at.is_some_and(|t| t <= now) { self.free_at = None; if self.busy { self.pending = 0; self.busy = false; } }
        std::mem::take(&mut self.events)
    }
    /// When [`Self::poll`] has to run again even without new output.
    pub fn next_deadline(&self) -> Option<Duration> { self.ctl.values().map(|c| c.1).chain(self.free_at).min().map(|t| t.saturating_duration_since(Instant::now())) }
    /// Answer of the CLI to one of our requests; `None` = error or timeout.
    fn answered(&mut self, c: Ctl, r: Option<Value>) {
        match (c, r) {
            (Ctl::Init, r) => {
                if let Some(r) = r {
                    if let Some(m) = r["models"].as_array().filter(|m| !m.is_empty()) {
                        self.events.push(ChatEvent::Models(m.iter().filter_map(|x| { let v = x["value"].as_str()?; let n = x["displayName"].as_str().filter(|s| !s.is_empty()).unwrap_or(v); Some(Model { value: v.into(), name: n.replace(" (recommended)", "").replace(" (Recommended)", ""), description: x["description"].as_str().unwrap_or("").into() }) }).collect()));
                    }
                    if let Some(c) = r["commands"].as_array() { self.commands = Some(c.iter().filter_map(|x| Some(Command { name: x["name"].as_str()?.into(), description: x["description"].as_str().unwrap_or("").into() })).collect()); }
                }
                self.flush();
            }
            (Ctl::Interrupt, Some(_)) => self.free_at = Some(Instant::now() + Duration::from_secs(4)),
            (Ctl::Interrupt, None) => self.stop(),
            (Ctl::Model(n), Some(_)) => self.events.push(ChatEvent::Toast(format!("Model: {n}"))),
            (Ctl::Model(n), None) => { self.restart_soon(); self.events.push(ChatEvent::Toast(format!("Model: {n} (from the next message)"))); }
            (Ctl::Mode, Some(_)) => {}
            (Ctl::Mode, None) => self.restart_soon(),
        }
    }
    fn line(&mut self, m: Value) {
        match m["type"].as_str().unwrap_or("") {
            "control_response" => { let r = &m["response"]; if let Some((c, _)) = r["request_id"].as_str().and_then(|i| self.ctl.remove(i)) { let ok = r["subtype"] != "error"; let v = r["response"].clone(); self.answered(c, ok.then_some(v)); } }
            "control_request" => self.asked(&m),
            "control_cancel_request" => { let r = m["request_id"].as_str().unwrap_or("").to_string(); self.finish_card(&r, "Cancelled".into(), false); }
            "rate_limit_event" => self.limit5h = m["rate_limit_info"]["unifiedWindows"]["five_hour"]["utilization"].as_f64(),
            "system" if m["subtype"] == "init" => self.sid = m["session_id"].as_str().map(Into::into),
            "stream_event" => self.stream(&m["event"]),
            "assistant" => {
                let (msg, id) = (&m["message"], m["message"]["id"].as_str().unwrap_or("").to_string()); let u = &msg["usage"];
                if u.is_object() && m["parent_tool_use_id"].is_null() { self.ctx_tokens = ["input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens", "output_tokens"].iter().filter_map(|k| u[*k].as_u64()).sum(); }
                for c in msg["content"].as_array().into_iter().flatten() {
                    if c["type"] == "text" && !self.streamed.contains(&id) { if let Some(t) = c["text"].as_str().filter(|t| !t.trim().is_empty()) { self.add(Body::Bot(t.into())); } }
                    else if c["type"] == "tool_use" { self.tool(c, false); }
                }
            }
            "user" => for c in m["message"]["content"].as_array().into_iter().flatten() { if c["type"] == "tool_result" { self.tool_done(c, false); } },
            "result" => {
                self.think_end(); self.live = None; self.cancel_cards();
                self.pending = self.pending.saturating_sub(1); if self.pending == 0 { self.busy = false; self.free_at = None; }
                if m["is_error"] == true && m["subtype"] != "success" { let t = [&m["result"], &m["subtype"]].iter().find_map(|v| v.as_str().filter(|s| !s.is_empty())).unwrap_or("Claude stopped with an error.").to_string(); self.add(Body::Error(t)); }
                if m["permission_denials"].as_array().is_some_and(|a| !a.is_empty()) && self.mode == "plan" { self.add(Body::Note("Plan mode: Claude did not change anything. Switch the mode below to let it edit.".into())); }
                if self.restart_after && self.pending == 0 { self.stop(); }
                self.events.push(ChatEvent::TurnDone);
            }
            _ => {}
        }
    }
    fn stream(&mut self, ev: &Value) {
        match ev["type"].as_str().unwrap_or("") {
            "message_start" => { self.msg_id = ev["message"]["id"].as_str().unwrap_or("").into(); self.live = None; }
            "content_block_start" => {
                self.blk = ev["content_block"]["type"].as_str().unwrap_or("").into();
                if self.blk == "text" { self.live = Some(self.add(Body::Bot(String::new()))); self.streamed.insert(self.msg_id.clone()); }
                else if self.blk == "thinking" { let i = self.add(Body::Think { text: String::new(), secs: None }); self.think = Some((i, Instant::now())); }
            }
            "content_block_delta" => {
                let d = &ev["delta"];
                if d["type"] == "text_delta" {
                    if self.live.is_none() { self.live = Some(self.add(Body::Bot(String::new()))); self.streamed.insert(self.msg_id.clone()); }
                    if let Some(i) = self.live && let Body::Bot(t) = self.edit(i) { *t += d["text"].as_str().unwrap_or(""); }
                } else if d["type"] == "thinking_delta" && let Some((i, _)) = self.think && let Body::Think { text, .. } = self.edit(i) { *text += d["thinking"].as_str().unwrap_or(""); }
            }
            "content_block_stop" => { if self.blk == "thinking" { self.think_end(); } self.live = None; self.blk.clear(); }
            _ => {}
        }
    }
    fn think_end(&mut self) { if let Some((i, t0)) = self.think.take() && i < self.items.len() && let Body::Think { secs, .. } = self.edit(i) { *secs = Some((t0.elapsed().as_secs_f64().round() as u64).max(1)); } }
    fn tool(&mut self, c: &Value, hist: bool) {
        let id = c["id"].as_str().unwrap_or("").to_string(); if self.tools.contains_key(&id) { return; }
        let i = self.add_at(Body::Tool(Tool { id: id.clone(), name: c["name"].as_str().unwrap_or("").into(), input: c["input"].clone(), state: ToolState::Running, out: String::new() }), hist); self.tools.insert(id, i);
    }
    fn tool_done(&mut self, c: &Value, hist: bool) {
        let Some(&i) = c["tool_use_id"].as_str().and_then(|i| self.tools.get(i)) else { return };
        let err = c["is_error"] == true;
        let txt = match &c["content"] { Value::Array(a) => a.iter().map(|x| x["text"].as_str().unwrap_or("")).collect::<Vec<_>>().join("\n"), Value::String(s) => s.clone(), Value::Null => String::new(), v => v.to_string() };
        let Body::Tool(t) = self.edit(i) else { return };
        t.state = if err { ToolState::Failed } else { ToolState::Done };
        let run = is_run(&t.name); if err || run { t.out = txt.chars().take(4000).collect(); }
        let (name, edit) = (t.name.clone(), matches!(t.name.as_str(), "Edit" | "MultiEdit" | "Write")); let file = t.input["file_path"].as_str().map(Into::into);
        if !hist && !err && (edit || run || name == "NotebookEdit") { self.events.push(ChatEvent::Touched { tool: name, file, edit }); }
    }
    fn asked(&mut self, m: &Value) {
        let (r, rid) = (&m["request"], m["request_id"].as_str().unwrap_or("").to_string());
        if r["subtype"] != "can_use_tool" { if let Some(p) = &self.proc { p.write(&json!({"type":"control_response","response":{"subtype":"error","request_id":rid,"error":"Not supported by rustyCortex"}})); } return; }
        let s = |k: &str| r[k].as_str().unwrap_or("").to_string(); let input = if r["input"].is_object() { r["input"].clone() } else { json!({}) };
        let kind = match r["tool_name"].as_str().unwrap_or("") {
            "AskUserQuestion" => CardKind::Question { input }, "ExitPlanMode" => CardKind::Plan { input },
            t => CardKind::Permission { tool: t.into(), input, suggestions: r["permission_suggestions"].as_array().cloned().unwrap_or_default(), description: s("description"), display_name: s("display_name") },
        };
        self.add(Body::Card(Card { rid, kind, done: None }));
    }
    /// One line of a stored chat.
    fn entry(&mut self, m: &Value) {
        let c = &m["message"]["content"]; let one = [json!({"type":"text","text":c})]; let cs: &[Value] = match c { Value::Array(a) => a, Value::String(_) => &one, _ => &[] };
        if m["type"] == "assistant" {
            for c in cs { if c["type"] == "text" { if let Some(t) = c["text"].as_str().filter(|t| !t.trim().is_empty()) { self.add_at(Body::Bot(t.into()), true); } } else if c["type"] == "tool_use" { self.tool(c, true); } }
            return;
        }
        let (mut atts, mut txt) = (vec![], String::new());
        for c in cs { match c["type"].as_str().unwrap_or("") {
            "tool_result" => self.tool_done(c, true),
            "image" => { let d = c["source"]["data"].as_str().and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok()); atts.push(Attachment { name: "image".into(), kind: d.map_or(AttKind::Name, |d| AttKind::Image { mime: c["source"]["media_type"].as_str().unwrap_or("").into(), data: d.into() }) }); }
            "document" => atts.push(Attachment { name: c["title"].as_str().unwrap_or("PDF").into(), kind: AttKind::Name }),
            "text" => { let t = c["text"].as_str().unwrap_or("");
                if let Some(n) = t.strip_prefix("<attached-file name=\"").and_then(|r| r.split_once("\">")) { atts.push(Attachment { name: n.0.into(), kind: AttKind::Name }); } else { if !txt.is_empty() { txt.push('\n'); } txt += t; } }
            _ => {}
        } }
        let t = strip_context(&txt).trim();
        if t.starts_with('<') || t.is_empty() && atts.is_empty() { return; }                              // echoes of commands, system reminders
        if t.starts_with("[Request interrupted") { self.add_at(Body::Note("Stopped".into()), true); return; }
        let text = t.to_string(); self.add_at(Body::User { text, atts }, true);
    }
}
pub fn is_run(tool: &str) -> bool { matches!(tool, "Bash" | "PowerShell") }
/// Short word for a tool; MCP names without their server prefix.
pub fn tool_label(name: &str) -> &str {
    match name { "Read" => "Read", "Edit" | "MultiEdit" => "Edit", "Write" => "Write", "Bash" | "PowerShell" => "Run", "Grep" => "Search", "Glob" => "Find files", "TodoWrite" => "Plan", "WebFetch" => "Fetch", "WebSearch" => "Web search", "Task" | "Agent" => "Agent", "NotebookEdit" => "Edit notebook",
        n => n.strip_prefix("mcp__").and_then(|r| r.split_once("__")).map_or(n, |x| x.1) }
}
/// Path relative to the project, or command, pattern, address … of a tool call.
pub fn tool_what(input: &Value, cwd: &Path) -> String {
    let s = |k: &str| input[k].as_str().filter(|s| !s.is_empty());
    if let Some(f) = s("file_path") { return rel_of(f, cwd); }
    ["command", "pattern", "url", "query", "description", "prompt"].iter().find_map(|k| s(k)).unwrap_or("").into()
}
pub fn rel_of(p: &str, cwd: &Path) -> String { let a = p.replace('\\', "/"); let d = rc_core::paths::norm(cwd) + "/"; if a.is_char_boundary(d.len().min(a.len())) && a.len() > d.len() && a[..d.len()].to_lowercase() == d.to_lowercase() { a[d.len()..].into() } else { a } }
/// Label of the middle button of a permission card.
pub fn suggestion_text(sug: &[Value]) -> String {
    if let Some(m) = sug.iter().find(|x| x["type"] == "setMode") { return match m["mode"].as_str() { Some("acceptEdits") => "Allow all edits this session", Some("bypassPermissions") => "Allow everything this session", _ => "Allow & switch mode" }.into(); }
    let rules: Vec<String> = sug.iter().flat_map(|x| x["rules"].as_array().into_iter().flatten()).map(|r| {
        let t = r["toolName"].as_str().unwrap_or(""); match r["ruleContent"].as_str().filter(|c| !c.is_empty()) { Some(c) if c.chars().count() > 28 => format!("{t}({}…)", c.chars().take(27).collect::<String>()), Some(c) => format!("{t}({c})"), None => t.into() } }).collect();
    if rules.is_empty() { "Don’t ask again".into() } else { format!("Always allow {}", rules.join(", ")) }
}
/// What "Fix with Claude" knows about a compile error; the app fills it in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FixInfo { /// message of the error, or the first `!` line of the log
    pub message: String, pub file: String, pub line: Option<usize>, /// up to 3 lines before and after, each as "12: text"
    pub source: String, /// around the error, at most 2500 characters are used
    pub log: String, pub main: String, pub engine: String, pub build_dir: String }
impl FixInfo {
    pub fn prompt(&self) -> String {
        let mut s = format!("My LaTeX project does not compile. Please fix the error directly in the files.\n\nError: {}\nFile: {}{}\n", self.message, self.file, self.line.map_or(String::new(), |l| format!(", line {l}")));
        if !self.source.is_empty() { s += &format!("\nSource around the line:\n{}\n", self.source); }
        if !self.log.is_empty() { s += &format!("\nLog excerpt:\n{}\n", self.log.chars().take(2500).collect::<String>()); }
        s + &format!("\nThe main document is {}; the build runs {} with output in {}.", self.main, if self.engine.is_empty() { "pdflatex" } else { &self.engine }, self.build_dir)
    }
    /// Cuts the source lines and the log around the error out of the full texts.
    pub fn excerpts(mut self, file_text: &str, log: &str) -> Self {
        if let Some(l) = self.line { let a = l.saturating_sub(4); self.source = file_text.lines().enumerate().skip(a).take(l + 3 - a).map(|(i, t)| format!("{}: {t}", i + 1)).collect::<Vec<_>>().join("\n"); }
        let head: String = self.message.chars().take(30).collect(); let ls: Vec<&str> = log.lines().collect();
        let k = ls.iter().position(|l| !head.is_empty() && l.contains(&head)).unwrap_or(0);
        self.log = ls.iter().skip(k.saturating_sub(2)).take(if k < 2 { 12 + k } else { 14 }).copied().collect::<Vec<_>>().join("\n"); self
    }
}
