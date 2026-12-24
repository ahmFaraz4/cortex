//! Comments and tracked changes (Review) through the web session (port of electron/overleaf-web.js).
//!
//! The Git bridge only transports text. Comments and tracked changes are reachable only through the endpoints the Overleaf
//! editor itself uses. They are unofficial and can change at any time, so everything here answers with a [`Fail`] instead
//! of guessing. Nothing here touches the Git sync or files on disk. Message contents and cookies are never logged.
//! Everything blocks: call it on a worker thread.
use crate::{cookies::Jar, model::*};
use parking_lot::Mutex;
use rc_text::{diff::merge3_chars, review as rt};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{collections::{BTreeMap, HashMap}, sync::{atomic::{AtomicU32, Ordering}, Arc, LazyLock}, time::{Duration, Instant}};
use url::Url;

pub const SITE: &str = "https://www.overleaf.com";
const CSRF_TTL: Duration = Duration::from_secs(240); const MAX_DOCS: usize = 80; const UNSUPPORTED: &str = "This Overleaf project uses a newer document format that rustyCortex cannot read yet.";

/// Why something did not work. `code`: `unreachable`, `noaccess`, `gone`, `unsupported` or empty; `detail` is for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail { NotSignedIn, /// the text for a new comment is not on Overleaf (yet)
    OutOfSync, Failed { code: &'static str, detail: String } }
pub type Res<T> = Result<T, Fail>;
fn fail<T>(detail: impl Into<String>, code: &'static str) -> Res<T> { Err(Fail::Failed { code, detail: detail.into() }) }
impl Fail {
    pub fn code(&self) -> &str { match self { Fail::NotSignedIn => "notsignedin", Fail::OutOfSync => "outofsync", Fail::Failed { code, .. } => code } }
    pub fn detail(&self) -> &str { match self { Fail::NotSignedIn => "Not signed in to Overleaf.", Fail::OutOfSync => "", Fail::Failed { detail, .. } => detail } }
}
/// Connection problem or refusal inside a request; outside it becomes `unreachable`.
struct Io { msg: String, refused: bool }
impl From<String> for Io { fn from(msg: String) -> Self { Io { msg, refused: false } } }
impl From<Io> for Fail { fn from(e: Io) -> Self { Fail::Failed { code: "unreachable", detail: e.msg } } }
type IoRes<T> = Result<T, Io>;

#[derive(Clone, Debug, PartialEq)]
pub enum ThreadAction { Reply { thread: String, content: String }, Edit { thread: String, message: String, content: String }, DeleteMessage { thread: String, message: String }, Resolve { thread: String, doc: String }, Reopen { thread: String, doc: String }, DeleteThread { thread: String, doc: String } }
/// The document right after an edit, with its new ranges.
#[derive(Clone, Debug, PartialEq)]
pub struct Back { pub file: File, pub users: BTreeMap<String, String>, pub user_id: String, pub permission: String }
#[derive(Clone, Debug, PartialEq)]
pub struct Tracked { pub sent: usize, /// overlaps with a colleague (both texts were kept)
    pub conflicts: usize, pub back: Option<Back> }
/// `text`: the document as it is on Overleaf now.
#[derive(Clone, Debug, PartialEq)]
pub struct Rejected { pub n: usize, pub text: String }
#[derive(Clone, Debug, PartialEq)]
pub struct Commented { pub thread: String, pub back: Option<Back> }
/// `user` = Some(e-mail) when signed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page { pub status: u16, pub user: Option<String>, user_id: String, csrf: String, html: String }

#[derive(Clone)]
struct Sess { token: String, user_id: String, ws: Option<String>, ot: bool, at: Instant }
struct Answer { status: u16, text: String, url: Url }
impl Answer { fn ok(&self) -> bool { (200..300).contains(&self.status) } fn at_login(&self) -> bool { let p = self.url.path(); p == "/login" || p.starts_with("/login/") } }
struct Inner { agent: ureq::Agent, site: Url, jar: Arc<Jar>, log: Box<dyn Fn(&str) + Send + Sync>, csrf: Mutex<HashMap<String, Sess>>, ack: Duration }
/// Client for one signed-in user; cheap to clone.
#[derive(Clone)]
pub struct Web(Arc<Inner>);

fn is_id(s: &str) -> bool { s.len() == 24 && s.bytes().all(|b| b.is_ascii_hexdigit()) }
fn str_of(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Number(n) => n.to_string(), _ => String::new() } }
fn ms(v: &Value) -> i64 { v.as_f64().map(|x| x as i64).or_else(|| v.as_str()?.parse::<jiff::Timestamp>().ok().map(|t| t.as_millisecond())).unwrap_or(0) }
fn meta(html: &str, name: &str) -> Option<String> {
    let tag = Regex::new(&format!(r#"(?i)<meta[^>]*\bname=["']{name}["'][^>]*>"#)).unwrap().find(html)?.as_str();
    static C: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\bcontent=(?:"([^"]*)"|'([^']*)')"#).unwrap()); let c = C.captures(tag)?; let s = c.get(1).or(c.get(2))?.as_str();
    Some(s.replace("&quot;", "\"").replace("&#39;", "'").replace("&#x27;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}
fn ascii(s: &str) -> String { let mut o = String::with_capacity(s.len()); for c in s.encode_utf16() { if c < 0x7f { o.push(c as u8 as char); } else { o += &format!("\\u{c:04x}"); } } o }
/// Real-time sends document text as UTF-8 bytes in a string ("encodeForWebsockets").
fn utf8(s: &str) -> String { if s.is_ascii() { return s.into(); } s.chars().map(|c| u8::try_from(c as u32).ok()).collect::<Option<Vec<u8>>>().and_then(|b| String::from_utf8(b).ok()).unwrap_or_else(|| s.into()) }
/// 24 hex characters like RangesTracker.generateId() in Overleaf: time + random + counter.
fn new_id() -> String {
    static N: AtomicU32 = AtomicU32::new(0); use std::hash::{BuildHasher, Hasher}; let mut h = std::hash::RandomState::new().build_hasher(); h.write_u32(N.fetch_add(1, Ordering::Relaxed)); let r = h.finish();
    format!("{:08x}{:06x}{:04x}000001", (rc_core::util::now_ms() / 1000.0) as u64 as u32, r & 0xff_ffff, (r >> 24) % 0x7fff)
}
fn doc_paths(root: &Value) -> BTreeMap<String, String> {
    fn walk(f: &Value, pre: &str, out: &mut BTreeMap<String, String>) {
        for d in f["docs"].as_array().into_iter().flatten() { out.insert(str_of(&d["_id"]), format!("{pre}{}", str_of(&d["name"]))); }
        for s in f["folders"].as_array().into_iter().flatten() { walk(s, &format!("{pre}{}/", str_of(&s["name"])), out); }
    }
    let mut o = BTreeMap::new(); walk(&root[0], "", &mut o); o
}
fn user_name(u: &Value) -> String { let n = [&u["first_name"], &u["last_name"]].iter().map(|x| str_of(x)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ").trim().to_string(); if n.is_empty() { str_of(&u["email"]) } else { n } }
type Users = BTreeMap<String, String>;
fn users_of(p: &Value) -> Users { std::iter::once(&p["owner"]).chain(p["members"].as_array().into_iter().flatten()).filter(|u| u["_id"].is_string()).map(|u| (str_of(&u["_id"]), user_name(u))).collect() }
/// One document with its version and raw ranges.
struct Doc { text: String, version: i64, comments: Vec<Value>, changes: Vec<Value> }
fn file_data(id: &str, text: Option<String>, readonly: bool, comments: &[Value], changes: &[Value], users: &Users, threads: Option<&Threads>) -> File {
    let mut f = File { doc_id: id.into(), text, readonly, ..File::default() }; let p = |c: &Value| c["op"]["p"].as_f64().map(|p| p as usize);
    for c in comments { let t = c["op"]["t"].as_str().unwrap_or(c["id"].as_str().unwrap_or_default()); if let (Some(s), Some(p)) = (c["op"]["c"].as_str(), p(c)) && threads.is_none_or(|m| m.contains_key(t)) { f.comments.push(Comment { thread_id: t.into(), p, text: s.into() }); } }
    for c in changes {
        let (kind, s) = if let Some(s) = c["op"]["i"].as_str() { (Kind::Ins, s) } else if let Some(s) = c["op"]["d"].as_str() { (Kind::Del, s) } else { continue }; let Some(p) = p(c) else { continue }; let uid = str_of(&c["metadata"]["user_id"]);
        f.changes.push(Change { id: str_of(&c["id"]), kind, p, text: s.into(), author: users.get(&uid).filter(|s| !s.is_empty()).cloned().unwrap_or("Unknown".into()), user_id: uid, ts: ms(&c["metadata"]["ts"]) });
    }
    f
}
fn norm_threads(v: &Value, users: &Users) -> Option<Threads> {
    let name = |id: &Value, u: &Value| { let n = user_name(u); if n.is_empty() { users.get(&str_of(id)).filter(|s| !s.is_empty()).cloned().unwrap_or("Unknown".into()) } else { n } };
    Some(v.as_object()?.iter().filter(|(_, t)| t["messages"].as_array().is_some_and(|m| !m.is_empty())).map(|(id, t)| {
        let resolved = t["resolved"].as_bool().unwrap_or(false); let first = |m: &Value, k: [&str; 2]| { let s = str_of(&m[k[0]]); if s.is_empty() { str_of(&m[k[1]]) } else { s } };
        (id.clone(), Thread { resolved, resolved_at: Some(ms(&t["resolved_at"])).filter(|x| *x != 0), resolved_by: if resolved { name(&t["resolved_by_user_id"], &t["resolved_by_user"]) } else { String::new() },
            messages: t["messages"].as_array().unwrap().iter().map(|m| Message { id: first(m, ["id", "_id"]), content: str_of(&m["content"]), ts: ms(&m["timestamp"]), user_id: { let s = str_of(&m["user_id"]); if s.is_empty() { str_of(&m["user"]["id"]) } else { s } }, author: name(&m["user_id"], &m["user"]) }).collect() })
    }).collect())
}

/// Reject = put the document back. All positions refer to the same text; the ops are applied one after the other, so they
/// go from the end of the document to its start. At the same position the deleted text belongs in front of the inserted
/// text: deletions first (each moves what follows), then the insertion. `u: true` tells Overleaf that the insert undoes a
/// tracked deletion, so its marker disappears instead of moving along. None: an insertion does not match the text.
fn reject_ops(text: &str, changes: &[&Value]) -> Option<(Vec<Value>, String)> {
    let mut at: BTreeMap<usize, Vec<&Value>> = BTreeMap::new(); for c in changes { at.entry(c["op"]["p"].as_f64()? as usize).or_default().push(&c["op"]); }
    let (mut ops, mut t) = (vec![], text.encode_utf16().collect::<Vec<u16>>());
    for (p, grp) in at.into_iter().rev() {
        let mut q = p; if q > t.len() { return None; }
        for d in grp.iter().filter_map(|c| c["d"].as_str()) { ops.push(json!({"p": q, "i": d, "u": true})); let d: Vec<u16> = d.encode_utf16().collect(); q += d.len(); let at = q - d.len(); t.splice(at..at, d); }
        for i in grp.iter().filter_map(|c| c["i"].as_str()) { let n = rt::len_u16(i); if !t.get(q..q + n)?.iter().copied().eq(i.encode_utf16()) { return None; } ops.push(json!({"p": q, "d": i})); t.drain(q..q + n); }
    }
    Some((ops, String::from_utf16_lossy(&t)))
}

/// Overleaf's real-time service: socket.io 0.9 over the xhr-polling transport. Packets are type:id:endpoint:data —
/// 5 event, 6 ack, 2 heartbeat, 0 disconnect, 7 error.
struct Socket { web: Arc<Inner>, url: String, q: String, events: Vec<Value>, dead: String, seq: u64, acks: HashMap<u64, Vec<Value>> }
impl Drop for Socket { fn drop(&mut self) { if self.url.is_empty() { return; } let (w, u) = (self.web.clone(), format!("{}?disconnect=1&{}", self.url, self.query())); std::thread::spawn(move || { let _ = w.go("GET", &u, &[], None, Duration::from_secs(5)); }); } }
impl Socket {
    fn open(web: &Arc<Inner>, project: &str, ws: Option<&str>) -> IoRes<Socket> {
        let u = web.site.join(ws.filter(|s| !s.is_empty()).unwrap_or("/socket.io")).map_err(|e| e.to_string())?; let base = format!("{}{}", u.origin().ascii_serialization(), u.path().trim_end_matches('/'));
        let mut s = Socket { web: web.clone(), url: String::new(), q: format!("projectId={project}"), events: vec![], dead: String::new(), seq: 0, acks: HashMap::new() };
        let r = web.go("GET", &format!("{base}/1/?{}", s.query()), &[], None, Duration::from_secs(30))?; if !r.ok() { return Err(format!("real-time handshake HTTP {}", r.status).into()); }
        let f: Vec<&str> = r.text.split(':').collect(); if f[0].is_empty() || !f.get(3).is_some_and(|t| t.split(',').any(|x| x == "xhr-polling")) { return Err(format!("real-time handshake: {}", r.text.chars().take(120).collect::<String>()).into()); }
        s.url = format!("{base}/1/xhr-polling/{}", f[0]); Ok(s)
    }
    fn query(&self) -> String { format!("{}&t={}", self.q, rc_core::util::now_ms() as u64) }
    fn decode(s: &str) -> Vec<String> {
        let Some(mut r) = s.strip_prefix('\u{fffd}') else { return if s.is_empty() { vec![] } else { vec![s.into()] } }; let mut out = vec![];
        while let Some((n, rest)) = r.split_once('\u{fffd}') {
            let n: usize = n.parse().unwrap_or(0); let mut k = 0; let e = rest.char_indices().find(|(_, c)| { let stop = k >= n; k += c.len_utf16(); stop }).map_or(rest.len(), |x| x.0);
            out.push(rest[..e].into()); r = rest[e..].strip_prefix('\u{fffd}').unwrap_or("");
        }
        out
    }
    fn post(&self, body: &str) -> IoRes<()> { let r = self.web.go("POST", &format!("{}?{}", self.url, self.query()), &[("Content-Type", "text/plain;charset=UTF-8")], Some(body), Duration::from_secs(15))?; if r.ok() { Ok(()) } else { Err(format!("real-time send HTTP {}", r.status).into()) } }
    fn poll(&mut self, left: Duration) -> IoRes<()> {
        let r = self.web.go("GET", &format!("{}?{}", self.url, self.query()), &[], None, left.clamp(Duration::from_secs(1), Duration::from_secs(25)))?; if !r.ok() { return Err(format!("real-time poll HTTP {}", r.status).into()); }
        for p in Self::decode(&r.text) {
            let f: Vec<&str> = p.splitn(4, ':').collect(); let data = f.get(3).copied().unwrap_or("");
            match f[0] {
                "0" => if self.dead.is_empty() { self.dead = "real-time: disconnected".into(); }, "7" => self.dead = format!("real-time error: {data}"), "2" => { let _ = self.post("2::"); }
                "5" => if let Ok(v) = serde_json::from_str(data) { self.events.push(v); },
                "6" => { let n = data.bytes().take_while(u8::is_ascii_digit).count(); if let Ok(id) = data[..n].parse() { self.acks.insert(id, serde_json::from_str(data[n..].trim_start_matches('+')).unwrap_or_default()); } }
                _ => {}
            }
        }
        Ok(())
    }
    /// Reads packets until `pick` returns something.
    fn until<T>(&mut self, limit: Duration, mut pick: impl FnMut(&mut Self) -> IoRes<Option<T>>) -> IoRes<T> {
        let end = Instant::now() + limit;
        loop {
            if let Some(v) = pick(self)? { return Ok(v); } if !self.dead.is_empty() { return Err(self.dead.clone().into()); }
            let left = end.saturating_duration_since(Instant::now()); if left.is_zero() { return Err("real-time: no answer in time".to_string().into()); } self.poll(left)?;
        }
    }
    fn take(&mut self, f: impl Fn(&Value) -> bool) -> Option<Value> { self.events.iter().position(f).map(|i| self.events.remove(i)) }
    /// Event with an acknowledgement → its arguments after the error argument.
    fn call(&mut self, name: &str, args: Value) -> IoRes<Vec<Value>> {
        self.seq += 1; let id = self.seq; self.post(&format!("5:{id}+::{}", ascii(&json!({"name": name, "args": args}).to_string())))?;
        let mut a = self.until(self.web.ack, |s| Ok(s.acks.remove(&id)))?; if a.is_empty() { return Ok(a); } let e = a.remove(0); if e.is_null() { return Ok(a); }
        Err(Io { msg: e["message"].as_str().map(String::from).unwrap_or_else(|| str_of(&e)), refused: true })
    }
    /// What the Overleaf editor loads when it opens a file; None = newer document format.
    fn join_doc(&mut self, id: &str) -> IoRes<Option<Doc>> {
        let a = self.call("joinDoc", json!([id, {"encodeRanges": true, "supportsHistoryOT": true}]))?; let g = |i| a.get(i).unwrap_or(&Value::Null);
        let (Some(lines), Some(version)) = (g(0).as_array(), g(1).as_i64()) else { return Ok(None) }; if !g(4).is_null() && g(4) != "sharejs-text-ot" { return Ok(None); }
        let map = |l: &Value| -> Vec<Value> { l.as_array().into_iter().flatten().filter(|x| x["op"].is_object()).map(|x| { let mut x = x.clone(); for k in ["c", "i", "d"] { if let Some(s) = x["op"][k].as_str() { x["op"][k] = json!(utf8(s)); } } x }).collect() };
        Ok(Some(Doc { text: lines.iter().map(|l| utf8(l.as_str().unwrap_or(""))).collect::<Vec<_>>().join("\n"), version, comments: map(&g(3)["comments"]), changes: map(&g(3)["changes"]) }))
    }
    /// Sends one edit and waits until Overleaf has applied it.
    fn submit(&mut self, id: &str, version: i64, op: &[Value], meta: Option<Value>) -> IoRes<()> {
        let mut u = json!({"doc": id, "op": op, "v": version}); if let Some(m) = meta { u["meta"] = m; } self.call("applyOtUpdate", json!([id, u]))?;
        self.until(self.web.ack, |s| {
            if let Some(b) = s.take(|e| e["name"] == "otUpdateError") { let a = &b["args"][0]; return Err(format!("Overleaf did not apply the change: {}", a["message"].as_str().map(String::from).unwrap_or_else(|| str_of(a))).into()); }
            Ok(s.take(|e| e["name"] == "otUpdateApplied" && e["args"][0]["doc"] == id && e["args"][0]["op"].is_null()).map(drop))            // without op = our own
        })
    }
}
struct Joined { io: Socket, proj: Value, permission: String, paths: BTreeMap<String, String>, user_id: String }
impl Joined {
    fn doc_of(&self, file: &str) -> Option<String> { self.paths.iter().find(|x| x.1 == file).map(|x| x.0.clone()) }
    fn read_back(&mut self, id: &str) -> Option<Back> {
        let _ = self.io.call("leaveDoc", json!([id])); let y = self.io.join_doc(id).ok()??; let users = users_of(&self.proj);
        Some(Back { file: file_data(id, Some(y.text), false, &y.comments, &y.changes, &users, None), users, user_id: self.user_id.clone(), permission: self.permission.clone() })
    }
}
/// Decision about an edit after looking at the current document.
enum Plan<T> { Done(Res<T>), Send { op: Vec<Value>, meta: Option<Value>, result: T, back: bool } }

impl Inner {
    /// One request with the session. Redirects are followed by hand, because cookies belong to hosts and the final address counts.
    fn go(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&str>, timeout: Duration) -> IoRes<Answer> {
        let mut u = Url::parse(url).map_err(|e| e.to_string())?; let (mut method, mut body, mut headers) = (method, body, headers.to_vec()); let end = Instant::now() + timeout;
        for _ in 0..12 {
            // plain http only to a site that is itself plain http (the local stand-in)
            if u.scheme() != "https" && u.scheme() != self.site.scheme() { return Err("Overleaf redirected to an insecure address.".to_string().into()); }
            let mut r = ureq::http::Request::builder().method(method).uri(u.as_str()).header("User-Agent", "rustyCortex").header("Cache-Control", "no-cache"); for (k, v) in &headers { r = r.header(*k, *v); }
            let c = self.jar.header(&u); if !c.is_empty() { r = r.header("Cookie", c); }
            let left = end.saturating_duration_since(Instant::now()).max(Duration::from_millis(50)); let e = |e: ureq::Error| Io::from(e.to_string());
            let mut a = match body { Some(b) => self.run(r.body(b.to_string()).map_err(|e| e.to_string())?, left), None => self.run(r.body(()).map_err(|e| e.to_string())?, left) }.map_err(e)?;
            let list = |k: &str| a.headers().get_all(k).iter().filter_map(|v| v.to_str().ok().map(String::from)).collect::<Vec<_>>(); let (set, to) = (list("set-cookie"), list("location")); self.jar.set(&u, &set); let status = a.status().as_u16();
            if let (301 | 302 | 303 | 307 | 308, Some(l)) = (status, to.first()) {
                let n = u.join(l).map_err(|e| e.to_string())?; if status < 307 && method != "GET" { method = "GET"; body = None; } if n.origin() != u.origin() { headers.retain(|h| h.0 == "Accept"); if method != "GET" { return Err("Overleaf redirected to another address.".to_string().into()); } } u = n; continue;
            }
            let text = String::from_utf8_lossy(&a.body_mut().with_config().limit(200 << 20).read_to_vec().map_err(e)?).into_owned(); return Ok(Answer { status, text, url: u });
        }
        Err("Overleaf redirected too often.".to_string().into())
    }
    fn run<B: ureq::AsSendBody>(&self, r: ureq::http::Request<B>, t: Duration) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> { self.agent.run(self.agent.configure_request(r).timeout_global(Some(t)).build()) }
    fn page(&self, path: &str) -> IoRes<Page> {
        let r = self.go("GET", self.site.join(path).map_err(|e| e.to_string())?.as_str(), &[("Accept", "text/html")], None, Duration::from_secs(30))?; let m = |n| meta(&r.text, n).unwrap_or_default(); let user_id = m("ol-user_id");
        Ok(Page { status: r.status, user: (!r.at_login() && is_id(&user_id)).then(|| m("ol-usersEmail")), user_id, csrf: m("ol-csrfToken"), html: r.text })
    }
    /// Sign-in check + CSRF token of a project, cached for a few minutes.
    fn session(&self, project: &str, fresh: bool) -> Res<Sess> {
        if !fresh && let Some(s) = self.csrf.lock().get(project).filter(|s| s.at.elapsed() < CSRF_TTL) { return Ok(s.clone()); }
        let p = self.page(&format!("/project/{project}"))?; if p.user.is_none() { self.csrf.lock().remove(project); return Err(Fail::NotSignedIn); }
        if p.status == 403 || p.status == 404 { return fail(format!("Your Overleaf account has no access to this project (HTTP {}).", p.status), "noaccess"); }
        if p.csrf.is_empty() { return fail("The Overleaf project page did not contain a CSRF token.", ""); }
        let ot = meta(&p.html, "ol-otMigrationStage").and_then(|s| s.trim().parse::<f64>().ok()).is_some_and(|n| n != 0.0); let s = Sess { token: p.csrf, user_id: p.user_id, ws: meta(&p.html, "ol-wsUrl"), ot, at: Instant::now() };
        self.csrf.lock().insert(project.into(), s.clone()); Ok(s)
    }
    /// Request of the Overleaf editor; an expired CSRF token is renewed once.
    fn api(&self, project: &str, method: &str, rel: &str, body: Option<Value>) -> Res<Value> {
        for i in 0.. {
            let s = self.session(project, i > 0)?; let get = method == "GET"; let mut h = vec![("Accept", "application/json")]; if !get { h.extend([("Content-Type", "application/json"), ("X-Csrf-Token", s.token.as_str())]); }
            let b = (!get).then(|| body.clone().unwrap_or(json!({})).to_string()); let r = self.go(method, self.site.join(&format!("/project/{project}{rel}")).map_err(|e| Io::from(e.to_string()))?.as_str(), &h, b.as_deref(), Duration::from_secs(30))?;
            if r.status == 401 || r.at_login() { self.csrf.lock().remove(project); return Err(Fail::NotSignedIn); }
            if r.status == 403 && i == 0 && !get { continue; }
            if !r.ok() { return fail(format!("Overleaf answered HTTP {}.", r.status), match r.status { 403 => "noaccess", 404 => "gone", _ => "" }); }
            return Ok(serde_json::from_str(&r.text).unwrap_or(Value::Null));
        }
        unreachable!()
    }
    fn join(self: &Arc<Self>, project: &str) -> Res<Joined> {
        let s = self.session(project, false)?; let mut io = Socket::open(self, project, s.ws.as_deref())?;
        let j = io.until(Duration::from_secs(30), |s| {
            if let Some(no) = s.take(|e| e["name"] == "connectionRejected") { let a = &no["args"][0]; return Err(format!("Overleaf refused the connection: {}", if a["message"].is_null() { a } else { &a["message"] }).into()); }
            Ok(s.take(|e| e["name"] == "joinProjectResponse").map(|mut e| e["args"][0].take()))
        })?;
        let proj = j["project"].clone(); if !proj["rootFolder"].is_array() { return fail(UNSUPPORTED, "unsupported"); }
        Ok(Joined { io, permission: j["permissionsLevel"].as_str().unwrap_or("readOnly").into(), paths: doc_paths(&proj["rootFolder"]), user_id: s.user_id, proj })
    }
    fn threads(&self, project: &str, users: &Users) -> Res<Threads> { match norm_threads(&self.api(project, "GET", "/threads", None)?, users) { Some(t) => Ok(t), None => fail(UNSUPPORTED, "unsupported") } }
    /// Edits a document over the real-time connection. `plan` looks at the current document. After an error or a lost answer the
    /// document is read again before the one retry, so a change that did arrive is never sent twice.
    fn edit<T>(self: &Arc<Self>, project: &str, doc_of: &dyn Fn(&Joined) -> Option<String>, plan: &mut dyn FnMut(&Doc, &Joined, usize) -> IoRes<Plan<T>>) -> Res<(T, Option<Back>)> {
        let mut last = String::new();
        for i in 0..2 {
            let mut j = self.join(project)?; let Some(id) = doc_of(&j) else { return fail("This file was not found in the Overleaf project.", "gone") };
            let mut go = || -> IoRes<Res<(T, Option<Back>)>> {
                let Some(x) = j.io.join_doc(&id)? else { return Ok(fail(UNSUPPORTED, "unsupported")) };
                match plan(&x, &j, i)? { Plan::Done(r) => Ok(r.map(|r| (r, None))), Plan::Send { op, meta, result, back } => { j.io.submit(&id, x.version, &op, meta)?; let b = if back { j.read_back(&id) } else { None }; Ok(Ok((result, b))) } }
            };
            match go() { Ok(r) => return r, Err(e) => { last = e.msg; (self.log)(&format!("review: edit failed, attempt {}", i + 1)); } }
        }
        // the last attempt may have been applied although its answer got lost
        let mut j = match self.join(project) { Ok(j) => j, Err(Fail::Failed { code: "unreachable", detail }) => return fail(detail, "unreachable"), Err(_) => return fail(last, "") };
        if let Some(id) = doc_of(&j) && let Ok(Some(x)) = j.io.join_doc(&id) && let Ok(Plan::Done(Ok(r))) = plan(&x, &j, 2) { return Ok((r, None)); }
        fail(last, "")
    }
    fn note<T>(&self, what: &str, r: &Res<T>, more: String) { (self.log)(&format!("review: {what} → {}{more}", match r { Ok(_) => "ok", Err(Fail::Failed { code: "", .. }) => "failed", Err(e) => e.code() })); }
}
fn read_only<T>() -> Plan<T> { Plan::Done(fail("Your Overleaf account may only read this project.", "noaccess")) }

impl Web {
    pub fn new(jar: Arc<Jar>, log: impl Fn(&str) + Send + Sync + 'static) -> Web { Web::with_site(SITE, jar, Duration::from_secs(15), log) }
    /// `site` replaces overleaf.com (tests).
    pub fn with_site(site: &str, jar: Arc<Jar>, ack: Duration, log: impl Fn(&str) + Send + Sync + 'static) -> Web {
        let c = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).timeout_connect(Some(Duration::from_secs(20)));
        #[cfg(windows)]
        let c = c.tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build());
        Web(Arc::new(Inner { agent: c.build().into(), site: Url::parse(site).expect("site address"), jar, log: Box::new(log), csrf: Mutex::default(), ack }))
    }
    pub fn jar(&self) -> &Jar { &self.0.jar }
    /// Asks Overleaf who is signed in: Some(e-mail) or None. Err = not reachable, so unknown.
    pub fn who(&self) -> Result<Option<String>, String> { self.0.page("/project").map(|p| p.user).map_err(|e| e.msg) }
    /// Forgets the session on this computer.
    pub fn sign_out(&self) { self.0.jar.clear(); self.forget(); }
    /// Forgets the cached project tokens (after a new sign-in).
    pub fn forget(&self) { self.0.csrf.lock().clear(); }

    /// Every comment thread and tracked change of a project with file, position, author and time (read-only).
    pub fn review(&self, project: &str) -> Res<Review> {
        let w = &self.0; if !is_id(project) { return fail("Unknown Overleaf project id.", ""); }
        if w.session(project, true)?.ot { return fail(UNSUPPORTED, "unsupported"); } let mut j = w.join(project)?; let users = users_of(&j.proj);
        let (th, rg) = std::thread::scope(|s| { let t = s.spawn(|| w.threads(project, &users)); let r = w.api(project, "GET", "/ranges", None); (t.join().expect("thread"), r) });
        let (threads, rg) = (th?, rg?); let Some(rg) = rg.as_array() else { return fail(UNSUPPORTED, "unsupported") };
        let (mut files, mut nc, mut nt, mut n) = (BTreeMap::new(), 0, 0, 0); let none: Vec<Value> = vec![];
        for d in rg {
            let id = str_of(&d["id"]); let Some(path) = j.paths.get(&id).cloned() else { continue }; let (c, t) = (d["ranges"]["comments"].as_array().unwrap_or(&none), d["ranges"]["changes"].as_array().unwrap_or(&none)); if c.is_empty() && t.is_empty() { continue; }
            // text and ranges from one answer, so the positions are exact; without it the plain /ranges answer is used
            n += 1; let x = if n <= MAX_DOCS { j.io.join_doc(&id).map_err(|e| (w.log)(&format!("review: document not readable – {}", if e.refused { "refused" } else { "connection" }))).ok() } else { None };
            let f = match x { Some(Some(x)) => file_data(&id, Some(x.text), false, &x.comments, &x.changes, &users, Some(&threads)), x => file_data(&id, None, x.is_some(), c, t, &users, Some(&threads)) };
            nc += f.comments.len(); nt += f.changes.len(); if !(f.comments.is_empty() && f.changes.is_empty()) { files.insert(path, f); }
        }
        (w.log)(&format!("review: {} threads, {nc} comments, {nt} changes in {} files", threads.len(), files.len()));
        Ok(Review { project_id: project.into(), user_id: j.user_id.clone(), permission: j.permission.clone(), files, threads, users, fetched_at: rc_core::util::now_ms() as i64 })
    }
    /// None of these changes the document text. Returns the fresh threads (None: the action worked, but reading them failed).
    pub fn thread(&self, project: &str, a: &ThreadAction, users: &BTreeMap<String, String>) -> Res<Option<Threads>> {
        use ThreadAction::*; let id = |l: &[&String]| l.iter().all(|x| is_id(x)) && is_id(project);
        let (name, ok, method, rel, body) = match a {
            Reply { thread, content } => ("reply", id(&[thread]), "POST", format!("/thread/{thread}/messages"), Some(content)),
            Edit { thread, message, content } => ("edit", id(&[thread, message]), "POST", format!("/thread/{thread}/messages/{message}/edit"), Some(content)),
            DeleteMessage { thread, message } => ("deleteMessage", id(&[thread, message]), "DELETE", format!("/thread/{thread}/own-messages/{message}"), None),
            Resolve { thread, doc } => ("resolve", id(&[thread, doc]), "POST", format!("/doc/{doc}/thread/{thread}/resolve"), None),
            Reopen { thread, doc } => ("reopen", id(&[thread, doc]), "POST", format!("/doc/{doc}/thread/{thread}/reopen"), None),
            DeleteThread { thread, doc } => ("deleteThread", id(&[thread, doc]), "DELETE", format!("/doc/{doc}/thread/{thread}"), None),
        };
        if !ok { return fail("Invalid id.", ""); } if body.is_some_and(|c| c.trim().is_empty()) { return fail("The comment is empty.", ""); }
        let r = self.0.api(project, method, &rel, body.map(|c| json!({"content": c}))); self.0.note(name, &r, String::new()); r?; Ok(self.0.threads(project, users).ok())
    }
    /// Accepting leaves the document text as it is.
    pub fn accept(&self, project: &str, doc: &str, ids: &[String]) -> Res<()> {
        if !is_id(project) || !is_id(doc) || ids.is_empty() || !ids.iter().all(|i| is_id(i)) { return fail("Invalid id.", ""); }
        let r = self.0.api(project, "POST", &format!("/doc/{doc}/changes/accept"), Some(json!({"change_ids": ids}))); self.0.note(&format!("accept {}", ids.len()), &r, String::new()); r.map(drop)
    }
    pub fn reject(&self, project: &str, doc: &str, ids: &[String]) -> Res<Rejected> {
        if !is_id(project) || !is_id(doc) || ids.is_empty() || !ids.iter().all(|i| is_id(i)) { return fail("Invalid id.", ""); }
        let r = self.0.edit(project, &|_| Some(doc.into()), &mut |x, j, attempt| {
            if !matches!(j.permission.as_str(), "owner" | "readAndWrite") { return Ok(Plan::Done(fail("Your Overleaf account may not reject changes in this project.", "noaccess"))); }
            let l: Vec<&Value> = x.changes.iter().filter(|c| ids.iter().any(|i| c["id"] == *i)).collect();
            if l.is_empty() { return Ok(Plan::Done(if attempt > 0 { Ok(Rejected { n: ids.len(), text: x.text.clone() }) } else { fail("These changes no longer exist on Overleaf.", "gone") })); }
            let (op, text) = reject_ops(&x.text, &l).ok_or_else(|| "The change does not match the text on Overleaf.".to_string())?; Ok(Plan::Send { op, meta: None, result: Rejected { n: l.len(), text }, back: false })
        }).map(|x| x.0); self.0.note(&format!("reject {}", ids.len()), &r, String::new()); r
    }
    /// Review mode: the user's own edits of `file` as tracked changes. `base` = the text before them (common ancestor with
    /// Overleaf), `text` = the text now. Overleaf's text may have moved on: the edits of colleagues are kept and only the
    /// user's are sent, merged in.
    pub fn track(&self, project: &str, file: &str, base: &str, text: &str) -> Res<Tracked> {
        if !is_id(project) || file.is_empty() { return fail("Invalid request.", ""); } if base == text { return Ok(Tracked { sent: 0, conflicts: 0, back: None }); }
        let seed = new_id()[..18].to_string();                                  // Overleaf adds a 6-digit counter per change
        let r = self.0.edit(project, &|j| j.doc_of(file), &mut |x, j, attempt| {
            if j.permission == "readOnly" { return Ok(read_only()); } let none = |conflicts| Ok(Plan::Done(Ok(Tracked { sent: 0, conflicts, back: None })));
            // an earlier attempt whose answer got lost may have arrived after all: then it is not sent again
            if attempt > 0 && rt::contains(base, text, &x.text) { return none(0); } let (t, conflicts) = merge3_chars(base, text, &x.text); if t == x.text { return none(conflicts); }
            let own: Vec<_> = x.changes.iter().filter(|c| str_of(&c["metadata"]["user_id"]) == j.user_id).filter_map(|c| Some(rt::OwnDeletion { p: c["op"]["p"].as_u64()? as usize, d: c["op"]["d"].as_str()? })).collect();
            let op: Vec<Value> = rt::track_ops(&x.text, &t, &own).into_iter().map(op_json).collect(); Ok(Plan::Send { result: Tracked { sent: op.len(), conflicts, back: None }, op, meta: Some(json!({"tc": seed})), back: true })
        }).map(|(r, back)| Tracked { back, ..r });
        let more = r.as_ref().map_or(String::new(), |r| format!("{}{}", if r.sent > 0 { format!(" ({} ops)", r.sent) } else { String::new() }, if r.conflicts > 0 { ", overlapping a colleague" } else { "" })); self.0.note("tracked edit", &r, more); r
    }
    /// New comment on `quote`, which stands at byte `p` of `text` (the local text of `file`). If Overleaf's text differs a
    /// little, the words are looked up there; if they are not there: [`Fail::OutOfSync`].
    pub fn comment(&self, project: &str, file: &str, text: &str, p: usize, quote: &str, content: &str) -> Res<Commented> {
        if !is_id(project) || quote.is_empty() || !text.get(p..).is_some_and(|t| t.starts_with(quote)) { return fail("Select the text for the comment first.", ""); } if content.trim().is_empty() { return fail("The comment is empty.", ""); }
        let thread = new_id(); let mut posted = false; let w = &self.0;
        let r = w.edit(project, &|j| j.doc_of(file), &mut |x, j, _| {
            if j.permission == "readOnly" { return Ok(read_only()); } let done = || Commented { thread: thread.clone(), back: None };
            if x.comments.iter().any(|c| c["op"]["t"] == thread || c["id"] == thread) { return Ok(Plan::Done(Ok(done()))); }
            let at = if x.text == text { Some(p) } else { rt::anchor(Some(text), &x.text, &[rt::Anchor { p: Some(p), text: quote, del: false }])[0].map(|r| r.0) };
            let Some(at) = at.filter(|a| x.text.get(*a..).is_some_and(|t| t.starts_with(quote))) else { return Ok(Plan::Done(Err(Fail::OutOfSync))) };
            if !posted { if let Err(e) = w.api(project, "POST", &format!("/thread/{thread}/messages"), Some(json!({"content": content}))) { return Ok(Plan::Done(Err(e))); } posted = true; }
            Ok(Plan::Send { op: vec![op_json(rt::Op::Comment { p: rt::to_u16(&x.text, at), c: quote.into(), t: thread.clone() })], meta: None, result: done(), back: true })
        }).map(|(r, back)| Commented { back, ..r });
        // the message exists but its place in the text does not: take it back
        if r.is_err() && posted && let Ok(j) = w.join(project) && let Some(d) = j.doc_of(file) { drop(j); let _ = w.api(project, "DELETE", &format!("/doc/{d}/thread/{thread}"), None); }
        w.note("new comment", &r, String::new()); r
    }
}
fn op_json(o: rt::Op) -> Value {
    let mut m = Map::new(); let mut p = |v: usize| { m.insert("p".into(), json!(v)); };
    match o { rt::Op::Insert { p: at, i, undo } => { p(at); m.insert("i".into(), json!(i)); if undo { m.insert("u".into(), json!(true)); } } rt::Op::Delete { p: at, d } => { p(at); m.insert("d".into(), json!(d)); } rt::Op::Comment { p: at, c, t } => { p(at); m.insert("c".into(), json!(c)); m.insert("t".into(), json!(t)); } }
    Value::Object(m)
}
#[cfg(test)]
#[path = "web_tests.rs"]
mod tests;
