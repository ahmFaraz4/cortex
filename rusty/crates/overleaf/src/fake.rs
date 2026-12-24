//! A small stand-in for overleaf.com (port of tests/fake-overleaf.js): project page, /threads, /ranges, comment and accept
//! routes, and the real-time service (socket.io 0.9, xhr-polling) with joinDoc, leaveDoc and applyOtUpdate (also tracked:
//! `meta.tc`). [`Fake::edit`] changes a document like a colleague in the browser would; [`Fake::git_bridge`] adds a local
//! Git repository that follows the documents, like Overleaf's Git bridge. For tests only.
use parking_lot::{Condvar, Mutex};
use serde_json::{json, Map, Value};
use std::{collections::{BTreeMap, HashMap, HashSet}, io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, path::{Path, PathBuf}, process::Command, sync::Arc, time::Duration};

pub const P: &str = "5f0000000000000000000001"; pub const ME: &str = "aa0000000000000000000001"; pub const ANNA: &str = "aa0000000000000000000002";
pub const D1: &str = "dd0000000000000000000001"; pub const D2: &str = "dd0000000000000000000002"; pub const D3: &str = "dd0000000000000000000003";
pub fn t(n: usize) -> String { format!("cc{n:022}") }
pub fn c(n: usize) -> String { format!("ee{n:022}") }
pub fn m(n: usize) -> String { format!("ff{n:022}") }

/// Comments and changes as Overleaf stores them; positions in UTF-16 units.
#[derive(Clone, Default)]
pub struct Doc { pub path: String, pub text: String, pub v: i64, pub comments: Vec<Value>, pub changes: Vec<Value>, pub kind: Option<&'static str> }
/// How often (or with which HTTP status) something goes wrong.
#[derive(Default)]
pub struct Faults { pub ot_error: usize, /// applied, but the connection breaks before the answer
    pub lost: usize, pub http: u16 }
pub struct State {
    pub signed_in: bool, pub csrf: String, pub permission: &'static str, pub ot_stage: u8, pub reject: bool, pub bad_format: bool, /// every connection is closed
    pub down: bool, pub docs: BTreeMap<String, Doc>, pub threads: Map<String, Value>, pub log: Vec<Value>, pub faults: Faults, /// session cookie that is demanded
    pub cookie: Option<String>, /// the login page signs in at once (sets `cookie`)
    pub login: bool,
    conns: HashMap<String, Conn>, next: usize, bridge: Option<Bridge>,
}
#[derive(Default)]
struct Conn { q: Vec<String>, docs: HashSet<String> }
struct Bridge { work: PathBuf }
struct Shared { s: Mutex<State>, wake: Condvar, port: u16 }
pub struct Fake(Arc<Shared>);

fn at(t: &str, s: &str) -> usize { t[..t.find(s).unwrap()].encode_utf16().count() }
fn u16s(s: &str) -> Vec<u16> { s.encode_utf16().collect() }
fn enc(s: &str) -> String { s.bytes().map(|b| b as char).collect() }
fn now() -> String { jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%S.%3fZ").to_string() }
fn user(id: &str) -> Value { if id == ME { json!({"_id": ME, "id": ME, "first_name": "Test", "last_name": "User", "email": "me@example.org"}) } else { json!({"_id": ANNA, "id": ANNA, "first_name": "Anna", "last_name": "Müller", "email": "anna@example.org"}) } }

impl State {
    fn new() -> State {
        let main = "\\documentclass{article}\n\\begin{document}\nGrüße an äußere Wörter und neue Daten.\nDie Messung war gut.\n\\input{chapters/intro}\n\\end{document}\n"; let intro = "\\section{Intro}\nErster Satz im Kapitel.\n";
        let com = |n, s: &str| json!({"id": t(n), "op": {"c": s, "p": at(main, s), "t": t(n)}}); let ch = |n, op: Value, u: &str, d| json!({"id": c(n), "op": op, "metadata": {"user_id": u, "ts": format!("2026-12-0{d}T10:00:00.000Z")}});
        let docs = [
            (D1, Doc { path: "main.tex".into(), text: main.into(), v: 7, comments: vec![com(1, "äußere Wörter"), com(2, "Messung")], changes: vec![ch(1, json!({"i": "neue ", "p": at(main, "neue ")}), ANNA, 1), ch(2, json!({"d": "sehr ", "p": at(main, "gut.")}), ME, 2)], kind: None }),
            (D2, Doc { path: "chapters/intro.tex".into(), text: intro.into(), v: 3, comments: vec![], changes: vec![ch(3, json!({"i": "Erster", "p": at(intro, "Erster")}), ANNA, 3), ch(4, json!({"d": "Letzter", "p": at(intro, "Erster") + 6}), ANNA, 3)], kind: None }),
            (D3, Doc { path: "refs.bib".into(), v: 1, ..Doc::default() }),
        ];
        let msg = |n, s: &str, ts: i64, u: &str| json!({"id": m(n), "content": s, "timestamp": ts, "user_id": u, "user": user(u)});
        let threads = json!({t(1): {"messages": [msg(1, "Bitte prüfen", 1764590000000, ANNA), msg(2, "Mache ich", 1764593600000, ME)]}, t(2): {"messages": [msg(3, "Erledigt?", 1764500000000, ANNA)], "resolved": true, "resolved_at": "2026-12-04T09:00:00.000Z", "resolved_by_user_id": ME, "resolved_by_user": user(ME)}});
        State { signed_in: true, csrf: "csrf-1".into(), permission: "owner", ot_stage: 0, reject: false, bad_format: false, down: false, docs: docs.map(|(k, v)| (k.to_string(), v)).into(), threads: threads.as_object().unwrap().clone(), log: vec![], faults: Faults::default(), cookie: None, login: false, conns: HashMap::new(), next: 0, bridge: None }
    }
    /// HTTP requests to the project so far.
    pub fn http(&self) -> Vec<Value> { self.log.iter().filter(|x| x.get("http").is_some()).cloned().collect() }
    /// Arguments of the real-time events with this name.
    pub fn rt(&self, name: &str) -> Vec<Value> { self.log.iter().filter(|x| x["rt"] == name).map(|x| x["args"].clone()).collect() }
    fn tree(&self) -> Value {
        fn put(f: &mut Value, parts: &[&str], id: &str) {
            if let [name] = parts { f["docs"].as_array_mut().unwrap().push(json!({"_id": id, "name": name})); return; }
            let l = f["folders"].as_array_mut().unwrap(); let i = l.iter().position(|x| x["name"] == parts[0]).unwrap_or_else(|| { l.push(json!({"name": parts[0], "docs": [], "folders": []})); l.len() - 1 }); put(&mut l[i], &parts[1..], id);
        }
        let mut r = json!({"name": "rootFolder", "docs": [], "folders": [], "fileRefs": []}); for (id, d) in &self.docs { put(&mut r, &d.path.split('/').collect::<Vec<_>>(), id); } json!([r])
    }
    fn send(&mut self, sid: &str, p: String) { if let Some(c) = self.conns.get_mut(sid) { c.q.push(p); } }
    fn emit(&mut self, sid: &str, name: &str, args: Value) { self.send(sid, format!("5:::{}", json!({"name": name, "args": args}))); }
    /// Our own push (Git bridge) → the documents take the new text, untracked.
    fn import(&mut self) {
        let Some(b) = &self.bridge else { return }; let w = &b.work; git(w, &["fetch", "-q", "origin"]); if git(w, &["rev-parse", "HEAD"]) == git(w, &["rev-parse", "origin/master"]) { return; } git(w, &["merge", "-q", "--ff-only", "origin/master"]);
        for d in self.docs.values_mut() {
            let s = std::fs::read_to_string(w.join(&d.path)).unwrap_or_default(); if s == d.text { continue; } self.log.push(json!({"gitImport": d.path})); d.v += 1; let u = u16s(&s); d.text = s;
            d.changes.retain(|c| c["op"]["p"].as_u64().unwrap() as usize <= u.len()); d.comments.retain(|c| { let p = c["op"]["p"].as_u64().unwrap() as usize; u.get(p..).is_some_and(|t| t.starts_with(&u16s(c["op"]["c"].as_str().unwrap()))) });
        }
    }
    fn export(&self, msg: &str) {
        let Some(b) = &self.bridge else { return }; for d in self.docs.values() { let p = b.work.join(&d.path); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, &d.text).unwrap(); }
        git(&b.work, &["add", "-A"]); if !git(&b.work, &["status", "--porcelain"]).trim().is_empty() { git(&b.work, &["commit", "-q", "-m", msg]); git(&b.work, &["push", "-q", "origin", "HEAD:master"]); }
    }
    fn event(&mut self, sid: &str, id: &str, name: &str, args: Value) {
        self.log.push(json!({"rt": name, "args": args})); self.import(); let doc = args[0].as_str().unwrap_or("").to_string();
        let ack = |s: &mut State, a: Value| s.send(sid, format!("6:::{id}+{a}")); let no = || json!([{"message": "not authorized"}]);
        match name {
            "joinDoc" => {
                let Some(d) = self.docs.get(&doc).cloned() else { return ack(self, no()) };
                if d.kind == Some("history-ot") { let a = if args[1]["supportsHistoryOT"] == true { json!([null, {"content": d.text}, d.v, [], {}, "history-ot"]) } else { json!([{"message": "client does not support history-ot"}]) }; return ack(self, a); }
                let op = |l: &[Value]| l.iter().map(|x| { let mut x = x.clone(); if args[1]["encodeRanges"] == true { for k in ["c", "i", "d"] { if let Some(s) = x["op"][k].as_str() { x["op"][k] = json!(enc(s)); } } } x }).collect::<Vec<_>>();
                self.conns.get_mut(sid).unwrap().docs.insert(doc); let lines: Vec<String> = d.text.split('\n').map(enc).collect(); ack(self, json!([null, lines, d.v, [], {"comments": op(&d.comments), "changes": op(&d.changes)}, "sharejs-text-ot", {"canSkipLeaveDoc": true}]))
            }
            "leaveDoc" => { self.conns.get_mut(sid).unwrap().docs.remove(&doc); ack(self, json!([null])) }
            "applyOtUpdate" => {
                if !self.conns[sid].docs.contains(&doc) { return ack(self, no()); } let u = &args[1];
                if let Some(k) = u.as_object().unwrap().keys().find(|k| !["doc", "op", "v", "meta", "lastV", "hash", "dupIfSource"].contains(&k.as_str())) { return ack(self, json!([{"message": format!("Unrecognized key: {k}")}])); }
                let bad = |s: &mut State, e: &str| { ack(s, json!([])); s.emit(sid, "otUpdateError", json!([e, {}])); s.send(sid, "0::".into()) }; let v = u["v"].as_i64().unwrap(); let d = self.docs.get_mut(&doc).unwrap();
                if self.faults.ot_error > 0 { self.faults.ot_error -= 1; return bad(self, "Delete component does not match"); }
                if v > d.v { return bad(self, "Version from the future"); } if v < d.v { return bad(self, "Delete component does not match"); }              // no OT here: an old version is refused
                let t0 = d.text.clone(); if let Err(e) = apply(d, u["op"].as_array().unwrap(), u["meta"]["tc"].as_str(), ME) { return bad(self, &e); } if d.text != t0 { self.export("Overleaf: live edit"); }
                if self.faults.lost > 0 { self.faults.lost -= 1; return self.send(sid, "0::".into()); } ack(self, json!([])); self.emit(sid, "otUpdateApplied", json!([{"v": v, "doc": doc}]))
            }
            _ => ack(self, json!([{"message": format!("unexpected {name}")}])),
        }
    }
}
fn git(d: &Path, a: &[&str]) -> String {
    let o = Command::new("git").args(["-c", "user.name=Overleaf", "-c", "user.email=ol@example.org", "-c", "core.autocrlf=false"]).args(a).current_dir(d).output().expect("git"); assert!(o.status.success(), "git {a:?}: {}", String::from_utf8_lossy(&o.stderr)); String::from_utf8_lossy(&o.stdout).into_owned()
}
/// A tracked range while it is being changed.
struct R { v: Value, p: usize, s: Vec<u16>, k: &'static str, mine: bool }
fn ranges(l: &[Value], user: &str) -> Vec<R> { l.iter().map(|v| { let o = &v["op"]; let k = ["i", "d", "c"].into_iter().find(|k| o[*k].is_string()).unwrap(); R { p: o["p"].as_u64().unwrap() as usize, s: u16s(o[k].as_str().unwrap()), k, mine: v["metadata"]["user_id"] == user, v: v.clone() } }).collect() }
fn back(l: Vec<R>) -> Vec<Value> { l.into_iter().map(|mut r| { r.v["op"]["p"] = json!(r.p); r.v["op"][r.k] = json!(String::from_utf16_lossy(&r.s)); r.v }).collect() }
/// What Overleaf's document-updater does with an update, as far as these tests need it. `tc` = track changes: insertions
/// become insert changes (ids: the 18-character seed + a 6-digit counter), deleted text becomes a delete change, except text
/// that was itself a tracked insertion (it simply goes); `u: true` puts back a tracked deletion.
fn apply(d: &mut Doc, ops: &[Value], tc: Option<&str>, user: &str) -> Result<(), String> {
    let mut t = u16s(&d.text); let (mut ch, mut co) = (ranges(&d.changes, user), ranges(&d.comments, user)); let mut n = 0;
    let mut add = |k: &'static str, p, s: Vec<u16>| { n += 1; R { v: json!({"id": format!("{}{n:06x}", tc.unwrap_or("")), "op": {}, "metadata": {"user_id": user, "ts": now()}}), p, s, k, mine: true } };
    for x in ops {
        let p = x["p"].as_u64().unwrap() as usize;
        if let Some(i) = x["i"].as_str() {
            let i = u16s(i); let l = i.len(); if p > t.len() { return Err("Insert out of range".into()); } t.splice(p..p, i.iter().copied()); let (mut used, mut into) = (false, false);
            for c in &mut ch {
                if c.k == "d" && c.p == p && x["u"] == true && !used && c.s.starts_with(&i) { used = true; c.s.drain(..l); c.p += l; }
                else if c.k == "i" && c.p < p && p <= c.p + c.s.len() { if tc.is_some() && c.mine || p < c.p + c.s.len() { let k = p - c.p; c.s.splice(k..k, i.iter().copied()); into = true; } }
                else if c.p >= p { c.p += l; }
            }
            ch.retain(|c| !c.s.is_empty()); for c in &mut co { if c.p >= p { c.p += l; } else if p < c.p + c.s.len() { let k = p - c.p; c.s.splice(k..k, i.iter().copied()); } }
            if tc.is_some() && !used && !into { ch.push(add("i", p, i)); }
        } else if let Some(del) = x["d"].as_str() {
            let del = u16s(del); let l = del.len(); let e = p + l; if t.get(p..e) != Some(&del[..]) { return Err(format!("Delete component '{}' does not match", x["d"].as_str().unwrap())); } t.drain(p..e);
            // characters that belong to a tracked insertion are not "real" text: they are not recorded as deleted
            let real: Vec<bool> = (p..e).map(|k| !ch.iter().any(|c| c.k == "i" && k >= c.p && k < c.p + c.s.len())).collect(); let mark = |c: &R| tc.is_some() && c.k == "d" && c.mine && c.p >= p && c.p <= e;
            let marks: Vec<(usize, Vec<u16>)> = ch.iter().filter(|c| mark(c)).map(|c| (c.p, c.s.clone())).collect(); ch.retain(|c| !mark(c));
            let cut = |c: &mut R| { let (a, b) = (p.max(c.p), e.min(c.p + c.s.len())); if b > a { c.s.drain(a - c.p..b - c.p); } c.p = if c.p >= e { c.p - l } else { c.p.min(p) }; };
            for c in &mut ch { if c.k == "i" { cut(c); } else { c.p = if c.p >= e { c.p - l } else { c.p.min(p) }; } } ch.retain(|c| !c.s.is_empty()); co.iter_mut().for_each(cut);
            if tc.is_some() { let mut s = vec![]; for k in 0..=l { for m in &marks { if m.0 - p == k { s.extend(&m.1); } } if k < l && real[k] { s.push(del[k]); } } if !s.is_empty() { ch.push(add("d", p, s)); } }           // one deletion at p, in text order
        } else { let c = u16s(x["c"].as_str().unwrap()); if t.get(p..p + c.len()) != Some(&c[..]) { return Err("Comment does not match".into()); } co.push(R { v: json!({"id": x["t"], "op": {"t": x["t"]}}), p, s: c, k: "c", mine: true }); }
    }
    ch.sort_by_key(|c| c.p); d.changes = back(ch); d.comments = back(co); d.text = String::from_utf16_lossy(&t); d.v += 1; Ok(())
}

impl Default for Fake { fn default() -> Self { Self::new() } }
impl Fake {
    pub fn new() -> Fake { Self::on(0) }
    /// Listens on 127.0.0.1 only.
    pub fn on(port: u16) -> Fake {
        let l = TcpListener::bind(("127.0.0.1", port)).expect("port"); let s = Arc::new(Shared { s: Mutex::new(State::new()), wake: Condvar::new(), port: l.local_addr().unwrap().port() }); let w = Arc::downgrade(&s);
        std::thread::spawn(move || for c in l.incoming() { let (Ok(c), Some(s)) = (c, w.upgrade()) else { return }; std::thread::spawn(move || { let _ = s.serve(c); }); }); Fake(s)
    }
    pub fn url(&self) -> String { format!("http://127.0.0.1:{}", self.0.port) }
    /// Look at or change the state.
    pub fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T { f(&mut self.0.s.lock()) }
    pub fn doc(&self, id: &str) -> Doc { self.with(|s| s.docs[id].clone()) }
    /// A colleague edits in the Overleaf editor (untracked without `tc`).
    pub fn edit(&self, doc: &str, op: Value, tc: Option<&str>) { self.with(|s| { s.import(); apply(s.docs.get_mut(doc).unwrap(), op.as_array().unwrap(), tc, ANNA).unwrap(); s.export("Overleaf: live edit") }) }
    /// Bare repository `<dir>/remotes/<P>` that follows the documents. Returns the base address for `Git::with_base`.
    pub fn git_bridge(&self, dir: &Path) -> String {
        let (r, work) = (dir.join("remotes"), dir.join("ol-work")); let bare = r.join(P); for d in [&bare, &work] { std::fs::create_dir_all(d).unwrap(); } git(&bare, &["init", "-q", "--bare", "-b", "master"]); git(&work, &["init", "-q", "-b", "master"]); git(&work, &["remote", "add", "origin", &bare.to_string_lossy()]);
        self.with(|s| { s.bridge = Some(Bridge { work }); s.export("Overleaf: initial") }); format!("file:///{}", r.to_string_lossy().replace('\\', "/").trim_start_matches('/'))
    }
    /// Takes over what was pushed to the bridge.
    pub fn pull(&self) { self.with(|s| s.import()) }
}
impl Shared {
    fn serve(&self, mut c: TcpStream) -> std::io::Result<()> {
        c.set_read_timeout(Some(Duration::from_secs(30)))?; let mut r = BufReader::new(c.try_clone()?); let mut l = String::new(); r.read_line(&mut l)?; let mut f = l.split(' '); let (method, target) = (f.next().unwrap_or("").to_string(), f.next().unwrap_or("/").to_string()); let mut h = HashMap::new();
        loop { l.clear(); r.read_line(&mut l)?; let Some((k, v)) = l.trim_end().split_once(':') else { break }; h.insert(k.to_lowercase(), v.trim().to_string()); }
        let mut b = vec![0; h.get("content-length").and_then(|n| n.parse().ok()).unwrap_or(0)]; r.read_exact(&mut b)?; if self.s.lock().down { return Ok(()); }
        let (code, head, body) = self.route(&method, &target, &h, &String::from_utf8_lossy(&b)); write!(c, "HTTP/1.1 {code} x\r\nContent-Length: {}\r\nConnection: close\r\n{head}\r\n", body.len())?; c.write_all(body.as_bytes())
    }
    fn route(&self, method: &str, target: &str, h: &HashMap<String, String>, body: &str) -> (u16, String, String) {
        let (p, query) = target.split_once('?').unwrap_or((target, "")); let plain = |s: &str| (200, String::new(), s.to_string()); let html = "Content-Type: text/html\r\n"; let mut s = self.s.lock();
        if p == "/socket.io/1/" {
            s.next += 1; let sid = format!("sid{}", s.next); s.conns.insert(sid.clone(), Conn::default()); s.send(&sid, "1::".into()); s.send(&sid, "2::".into());
            if s.reject { s.emit(&sid, "connectionRejected", json!([{"message": "not authorized"}])); } else { let a = json!([{"publicId": format!("P.{sid}"), "permissionsLevel": s.permission, "protocolVersion": 2, "project": {"_id": P, "name": "Fake", "rootFolder": s.tree(), "owner": user(ME), "members": [user(ANNA)]}}]); s.emit(&sid, "joinProjectResponse", a); }
            return plain(&format!("{sid}:60:60:websocket,xhr-polling"));
        }
        if let Some(sid) = p.strip_prefix("/socket.io/1/xhr-polling/") {
            if !s.conns.contains_key(sid) { return plain("7:::1+0"); } if query.contains("disconnect") { s.conns.remove(sid); return plain(""); }
            if method == "POST" {
                match body.strip_prefix("5:").and_then(|b| b.split_once("+::")) { Some((id, j)) => { if !body.is_ascii() { s.log.push(json!({"nonAscii": true})); } let e: Value = serde_json::from_str(j).unwrap(); s.event(sid, id, e["name"].as_str().unwrap(), e["args"].clone()); } None => s.log.push(json!({"rt": "raw", "args": body})) }
                self.wake.notify_all(); return plain("1");
            }
            let end = std::time::Instant::now() + Duration::from_secs(20);
            loop {
                match s.conns.get_mut(sid) { None => return plain(""), Some(c) if !c.q.is_empty() => { let q = std::mem::take(&mut c.q); return plain(&if q.len() == 1 { q[0].clone() } else { q.iter().map(|x| format!("\u{fffd}{}\u{fffd}{x}", x.encode_utf16().count())).collect() }); } _ => {} }
                if self.wake.wait_until(&mut s, end).timed_out() { return plain("8::"); }
            }
        }
        let signed = s.signed_in && s.cookie.as_ref().is_none_or(|c| h.get("cookie").is_some_and(|l| l.split("; ").any(|x| x == c)));
        if p == "/login" && s.login { return (302, format!("Set-Cookie: {}; Path=/; HttpOnly\r\nLocation: /project\r\n", s.cookie.clone().unwrap_or_default()), String::new()); }
        if p == "/login" { return (200, html.into(), "<html><meta name=\"ol-csrfToken\" content=\"x\">login</html>".into()); } if !signed { return (302, "Location: /login\r\n".into(), String::new()); }
        if method == "GET" && (p == "/project" || p.strip_prefix("/project/").is_some_and(|x| x.len() == 24)) {
            if p != "/project" && !p.ends_with(P) { return (404, html.into(), format!("<meta name=\"ol-user_id\" content=\"{ME}\">")); }
            return (200, html.into(), format!("<html><meta name=\"ol-csrfToken\" content=\"{}\"><meta name=\"ol-user_id\" content=\"{ME}\"><meta name=\"ol-usersEmail\" content=\"me@example.org\"><meta name=\"ol-wsUrl\" content=\"/socket.io\"><meta name=\"ol-otMigrationStage\" data-type=\"json\" content=\"{}\"></html>", s.csrf, s.ot_stage));
        }
        let j = |code: u16, v: Value| (code, "Content-Type: application/json\r\n".to_string(), if v.is_null() { String::new() } else { v.to_string() });
        let Some(r) = p.strip_prefix(&format!("/project/{P}")) else { return j(404, Value::Null) }; let b: Value = serde_json::from_str(body).unwrap_or_default(); let csrf = h.get("x-csrf-token").cloned().unwrap_or_default(); s.log.push(json!({"http": format!("{method} {r}"), "body": b, "csrf": csrf}));
        if s.faults.http > 0 { return j(s.faults.http, json!({})); } if method != "GET" && csrf != s.csrf { return j(403, json!({})); }
        let parts: Vec<&str> = r.trim_start_matches('/').split('/').collect();
        match (method, &parts[..]) {
            ("GET", ["threads"]) => return j(200, if s.bad_format { json!([]) } else { Value::Object(s.threads.clone()) }),
            ("GET", ["ranges"]) => return j(200, s.docs.iter().map(|(id, d)| json!({"id": id, "ranges": {"comments": d.comments, "changes": d.changes}})).collect()),
            ("POST", ["thread", id, "messages"]) => { let n = 100 + s.log.len(); let msg = json!({"id": m(n), "content": b["content"], "timestamp": rc_core::util::now_ms() as i64, "user_id": ME, "user": user(ME)}); s.threads.entry(*id).or_insert(json!({"messages": []}))["messages"].as_array_mut().unwrap().push(msg); }
            ("POST", ["thread", id, "messages", mid, "edit"]) => { let l = s.threads[*id]["messages"].as_array_mut().unwrap(); l.iter_mut().find(|x| x["id"] == *mid).unwrap()["content"] = b["content"].clone(); }
            ("DELETE", ["thread", id, "own-messages", mid]) => s.threads[*id]["messages"].as_array_mut().unwrap().retain(|x| x["id"] != *mid),
            ("POST", ["doc", _, "thread", id, "resolve"]) => { let t = &mut s.threads[*id]; t["resolved"] = json!(true); t["resolved_at"] = json!(now()); t["resolved_by_user_id"] = json!(ME); }
            ("POST", ["doc", _, "thread", id, "reopen"]) => { let t = s.threads[*id].as_object_mut().unwrap(); t.remove("resolved"); t.remove("resolved_at"); }
            ("DELETE", ["doc", d, "thread", id]) => { s.threads.remove(*id); s.docs.get_mut(*d).unwrap().comments.retain(|c| c["id"] != *id); }
            ("POST", ["doc", d, "changes", "accept"]) => s.docs.get_mut(*d).unwrap().changes.retain(|c| !b["change_ids"].as_array().unwrap().contains(&c["id"])),
            _ => return j(404, Value::Null),
        }
        j(204, Value::Null)
    }
}
