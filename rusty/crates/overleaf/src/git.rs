//! Overleaf synchronisation through its Git bridge (port of electron/overleaf.js).
//!
//! Every Overleaf project is a Git repository at `https://git.overleaf.com/<id>`; the project folder is a normal clone of it.
//! Safety rules (never lose or overwrite data):
//! * local changes are committed before anything from Overleaf is merged, so every state is in the Git history
//! * before each sync a backup ref `refs/cortex/backup/<time>` points at the local state
//! * no force push, no hard reset, no rebase; conflicts are never resolved automatically
//! * "Abort" returns exactly to the committed local state
//! * clones go to a temporary folder and are renamed into place only when complete
//! * the token reaches git per command through the environment (`GIT_CONFIG_*`), never argv, disk or a URL, and is removed
//!   from all messages
//!
//! Everything here blocks: call it on a worker thread.
use crate::{store::TokenStore, Error, Result};
use parking_lot::Mutex;
use rc_core::{fsio, proc};
use regex::Regex;
use serde_json::{json, Value};
use std::{collections::{BTreeMap, HashSet}, io::Read, path::{Path, PathBuf}, process::Stdio, sync::{Arc, LazyLock}, time::Duration};

pub const REMOTE: &str = "overleaf";
pub const BASE: &str = "https://git.overleaf.com";
/// Files of both apps that must never reach Overleaf (written to `.git/info/exclude`; `.gitignore` stays untouched).
pub const EXCLUDES: &[&str] = &["build/", ".cortex.json", ".cortex-*", ".galley.json", ".rustycortex*"];
const NET: Duration = Duration::from_secs(180); const LOCAL: Duration = Duration::from_secs(60); const KEEP_BACKUPS: usize = 30;

fn has(re: &str, s: &str) -> bool { static C: LazyLock<Mutex<BTreeMap<String, Regex>>> = LazyLock::new(Default::default); C.lock().entry(re.into()).or_insert_with(|| Regex::new(re).unwrap()).is_match(s) }
/// Conflict marks of git in a text.
pub fn has_markers(t: &str) -> bool { has(r"(?m)^(<{7}( |\r?$)|={7}\r?$|>{7}( |\r?$))", t) }
/// Message of git → error code of [`Error`].
pub fn classify(s: &str) -> &'static str {
    let h = |re| has(re, s);
    if h("(?i)Authentication failed|HTTP 40[13]|returned error: 40[13]|could not read (Username|Password)|terminal prompts disabled|invalid credentials|Access denied") { "auth" }
    else if h("(?i)Repository not found|not found|HTTP 404|returned error: 404|does not appear to be a git repository|does not exist") { "notfound" }
    else if h("(?i)Could not resolve host|Failed to connect|Couldn't connect|Connection (refused|reset|timed out)|Network is unreachable|Operation timed out|unable to access") { "offline" }
    else if h(r"(?i)\[rejected\]|non-fast-forward|fetch first|failed to push some refs") { "rejected" }
    else if h("(?i)too large|exceeds|file size limit|HTTP 413") { "toolarge" } else { "unknown" }
}
/// Accepts the 24-digit id, a project link of overleaf.com or the Git link.
pub fn parse_ref(s: &str) -> Result<String> {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^([0-9a-f]{24})$|overleaf\.com/(?:project|read)/([0-9a-f]{24})|git\.overleaf\.com/([0-9a-f]{24})").unwrap());
    R.captures(s.trim()).and_then(|c| c.iter().skip(1).flatten().next()).map(|m| m.as_str().to_lowercase()).ok_or_else(|| Error::new("badref", ""))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictKind { BothChanged, DeletedOnOverleaf, DeletedByYou }
/// One file that both sides changed. `mine` / `theirs`: that version exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict { pub path: String, pub binary: bool, pub mine: bool, pub theirs: bool, pub kind: ConflictKind }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice { Mine, Theirs, /// binary files: yours stays, Overleaf's is saved as `name.overleaf.ext`
    Both, /// the user merged the file
    Manual }
/// State for the toolbar, without network.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status { pub linked: bool, pub git: bool, pub project_id: Option<String>, pub merging: bool, pub conflicts: Vec<Conflict>, pub local_changes: usize, pub unpushed: usize, /// ms since 1970
    pub last_sync: Option<f64>, /// code, ms
    pub last_error: Option<(String, f64)> }
#[derive(Clone, Debug, PartialEq)]
pub enum Synced { Ok { committed: usize, pushed: usize, changed: Vec<String> }, Conflict(Vec<Conflict>) }
#[derive(Clone, Debug, PartialEq)]
pub struct Versions { pub mine: Option<String>, pub theirs: Option<String>, pub base: Option<String> }
#[derive(Clone, Debug)]
pub struct Cloned { pub dir: PathBuf, pub project_id: String, pub files: Vec<String> }

struct Inner { base: String, tokens: Arc<dyn TokenStore>, user: String, log: Box<dyn Fn(&str) + Send + Sync>, bin: Mutex<Option<PathBuf>> }
/// Handle for all Git work; cheap to clone.
#[derive(Clone)]
pub struct Git(Arc<Inner>);
struct Out { code: i32, stdout: Vec<u8>, stderr: String }
impl Out { fn text(&self) -> String { String::from_utf8_lossy(&self.stdout).into_owned() } }
#[derive(Default, Clone, Copy)]
struct Opt<'a> { token: Option<&'a str>, net: bool, ok: &'a [i32] }

static LOCKS: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
/// One sync per folder at a time.
struct Lock(String);
impl Lock { fn new(dir: &Path) -> Result<Lock> { let k = std::path::absolute(dir).unwrap_or(dir.into()).to_string_lossy().replace('\\', "/").to_lowercase(); if LOCKS.lock().insert(k.clone()) { Ok(Lock(k)) } else { Err(Error::new("busy", "")) } } }
impl Drop for Lock { fn drop(&mut self) { LOCKS.lock().remove(&self.0); } }
fn nul(s: &str) -> Vec<String> { s.split('\0').filter(|x| !x.is_empty()).map(String::from).collect() }
fn is_binary(b: &[u8]) -> bool { b[..b.len().min(8000)].contains(&0) }
/// Virus scanners briefly lock freshly written files, so a rename right after a clone can fail: retry for about 12 s.
fn rename_retry(a: &Path, b: &Path) -> std::io::Result<()> {
    for i in 0.. { match std::fs::rename(a, b) { Err(e) if i < 12 && (e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32)) => std::thread::sleep(Duration::from_millis((100u64 << i.min(5)).min(1500))), r => return r } } unreachable!()
}

impl Git {
    pub fn new(tokens: Arc<dyn TokenStore>, log: impl Fn(&str) + Send + Sync + 'static) -> Git { Git::with_base(BASE, tokens, log) }
    /// `base` replaces git.overleaf.com (tests).
    pub fn with_base(base: &str, tokens: Arc<dyn TokenStore>, log: impl Fn(&str) + Send + Sync + 'static) -> Git {
        let user = ["USERNAME", "USER"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default();
        Git(Arc::new(Inner { base: base.trim_end_matches('/').into(), tokens, user, log: Box::new(log), bin: Mutex::new(None) }))
    }
    /// Git in PATH, else in the usual folders of Git for Windows.
    pub fn find(&self) -> Option<PathBuf> {
        let mut b = self.0.bin.lock(); if b.is_none() {
            *b = proc::which("git").or_else(|| [("ProgramFiles", "Git/cmd/git.exe"), ("LOCALAPPDATA", "Programs/Git/cmd/git.exe")].iter().filter_map(|(v, p)| Some(PathBuf::from(std::env::var_os(v)?).join(p))).find(|p| p.is_file()));
        }
        b.clone()
    }
    fn run(&self, dir: Option<&Path>, args: &[&str], o: Opt) -> Result<Out> {
        let bin = self.find().ok_or_else(|| Error::new("nogit", ""))?;
        let mut c = proc::Cmd::new(bin).args(["-c", "credential.helper=", "-c", "core.quotepath=false", "-c", "core.longpaths=true"]).args(args).command();
        if let Some(d) = dir { c.current_dir(d); }
        for (k, v) in [("GIT_TERMINAL_PROMPT", "0"), ("GCM_INTERACTIVE", "never"), ("GIT_ASKPASS", ""), ("SSH_ASKPASS", ""), ("LC_ALL", "C"), ("LANG", "C"), ("GIT_MERGE_AUTOEDIT", "no"), ("GIT_EDITOR", "true")] { c.env(k, v); }
        for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] { c.env_remove(k); }
        if args.first() == Some(&"status") { c.env("GIT_OPTIONAL_LOCKS", "0"); }          // looking must not get in the way of a sync
        if let Some(t) = o.token {
            use base64::Engine; let n: usize = std::env::var("GIT_CONFIG_COUNT").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
            c.env("GIT_CONFIG_COUNT", (n + 1).to_string()).env(format!("GIT_CONFIG_KEY_{n}"), format!("http.{}/.extraHeader", self.0.base))
                .env(format!("GIT_CONFIG_VALUE_{n}"), format!("Authorization: Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("git:{t}"))));
        }
        let mut ch = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| Error::new("unknown", e.to_string()))?;
        fn all(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> { std::thread::spawn(move || { let mut v = vec![]; let _ = r.read_to_end(&mut v); v }) }
        let (so, se) = (all(ch.stdout.take().unwrap()), all(ch.stderr.take().unwrap()));
        // kills the whole process tree when it takes too long
        let (tx, rx) = std::sync::mpsc::channel::<()>(); let pid = ch.id(); let limit = if o.net { NET } else { LOCAL };
        let guard = std::thread::spawn(move || { let late = rx.recv_timeout(limit) == Err(std::sync::mpsc::RecvTimeoutError::Timeout); if late { proc::kill_tree(pid); } late });
        let (stdout, se) = (so.join().unwrap_or_default(), se.join().unwrap_or_default()); let st = ch.wait(); drop(tx);
        if guard.join().unwrap_or(false) { (self.0.log)(&format!("git {} → timeout", args.join(" "))); return Err(Error::new("timeout", "")); }
        let mut stderr = String::from_utf8_lossy(&se).into_owned(); if let Some(t) = o.token { stderr = stderr.replace(t, "•••"); }
        let code = st.ok().and_then(|s| s.code()).unwrap_or(-1); let e = stderr.trim();
        let last: Vec<&str> = { let mut l: Vec<_> = e.lines().rev().take(3).collect(); l.reverse(); l };
        (self.0.log)(&format!("git {} → {code}{}{}", args.join(" "), if last.is_empty() { "" } else { " | " }, last.join(" / ")));
        if code != 0 && !o.ok.contains(&code) { let d: String = { let n = e.chars().count(); e.chars().skip(n.saturating_sub(1500)).collect() }; return Err(Error::new(classify(&stderr), d)); }
        Ok(Out { code, stdout, stderr })
    }
    fn git(&self, dir: &Path, args: &[&str], ok: &[i32]) -> Result<String> { self.run(Some(dir), args, Opt { ok, ..Opt::default() }).map(|o| o.text()) }
    fn token(&self) -> Result<String> { self.0.tokens.get().ok_or_else(|| Error::new("notoken", "")) }

    fn remote_url(&self, dir: &Path) -> String { if !dir.join(".git").exists() { return String::new(); } self.git(dir, &["remote", "get-url", REMOTE], &[2, 128]).unwrap_or_default().trim().into() }
    /// Id of the Overleaf project this folder belongs to.
    pub fn project_id(&self, dir: &Path) -> Option<String> { let u = self.remote_url(dir); let t = u.trim_end_matches('/'); let id = t.get(t.len().checked_sub(24)?..)?; id.chars().all(|c| c.is_ascii_hexdigit()).then(|| id.into()) }
    fn rev(&self, dir: &Path, r: &str) -> Result<Option<String>> { Ok(Some(self.git(dir, &["rev-parse", "-q", "--verify", &format!("{r}^{{commit}}")], &[1, 128])?.trim().to_string()).filter(|s| !s.is_empty())) }
    fn count(&self, dir: &Path, range: &str) -> Result<usize> { Ok(self.git(dir, &["rev-list", "--count", range], &[128])?.trim().parse().unwrap_or(0)) }
    fn branch(&self, dir: &Path) -> Result<String> {
        let pre = format!("refs/remotes/{REMOTE}/"); let h = self.git(dir, &["symbolic-ref", "-q", &format!("{pre}HEAD")], &[1, 128])?;
        if let Some(b) = h.trim().strip_prefix(&pre) { return Ok(b.into()); }
        for b in ["master", "main"] { if self.rev(dir, &format!("{pre}{b}"))?.is_some() { return Ok(b.into()); } }
        Ok("master".into())
    }
    fn merging(dir: &Path) -> bool { dir.join(".git/MERGE_HEAD").exists() }
    fn setup(&self, dir: &Path) -> Result<()> {
        let ex = dir.join(".git/info/exclude"); std::fs::create_dir_all(ex.parent().unwrap())?; let cur = fsio::read_text(&ex).unwrap_or_default();
        let add: Vec<&str> = EXCLUDES.iter().filter(|x| !cur.lines().any(|l| l == **x)).copied().collect();
        if !add.is_empty() { fsio::write(&ex, format!("{}\n# Cortex (local only)\n{}\n", cur.trim_end(), add.join("\n")).trim_start().as_bytes())?; }
        for k in ["core.autocrlf", "core.safecrlf"] { if self.git(dir, &["config", "--local", k], &[1])?.trim() != "false" { self.git(dir, &["config", k, "false"], &[])?; } }     // files stay byte-identical with Overleaf
        let name = if self.0.user.is_empty() { "Cortex" } else { &self.0.user };
        if self.git(dir, &["config", "user.name"], &[1])?.trim().is_empty() { self.git(dir, &["config", "user.name", name], &[])?; }
        if self.git(dir, &["config", "user.email"], &[1])?.trim().is_empty() { self.git(dir, &["config", "user.email", &format!("{}@cortex.local", name.split_whitespace().collect::<Vec<_>>().join("."))], &[])?; }
        Ok(())
    }
    fn meta(dir: &Path) -> Value { fsio::read_text(&dir.join(".git/cortex-sync.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or(json!({})) }
    /// Shared with the old app: same keys, unknown ones are kept.
    fn set_meta(dir: &Path, v: &[(&str, Value)]) { let mut m = Self::meta(dir); for (k, x) in v { m[*k] = x.clone(); } let _ = fsio::write(&dir.join(".git/cortex-sync.json"), serde_json::to_string_pretty(&m).unwrap_or_default().as_bytes()); }
    fn backup(&self, dir: &Path) -> Result<()> {
        let Some(h) = self.rev(dir, "HEAD")? else { return Ok(()) };
        self.git(dir, &["update-ref", &format!("refs/cortex/backup/{}", jiff::Timestamp::now().strftime("%Y-%m-%dT%H-%M-%S-%3fZ")), &h], &[])?;
        for r in self.git(dir, &["for-each-ref", "--format=%(refname)", "--sort=-refname", "refs/cortex/backup/"], &[])?.lines().skip(KEEP_BACKUPS) { let _ = self.git(dir, &["update-ref", "-d", r], &[]); }
        Ok(())
    }
    fn commit_local(&self, dir: &Path) -> Result<usize> {
        self.git(dir, &["add", "-A"], &[])?; let n = nul(&self.git(dir, &["diff", "--cached", "--name-only", "-z"], &[])?).len();
        if n > 0 { self.git(dir, &["commit", "-q", "--no-verify", "-m", &format!("Cortex: changes from {}", if self.0.user.is_empty() { "local" } else { &self.0.user })], &[])?; }
        Ok(n)
    }
    /// Files with conflicts.
    pub fn unmerged(&self, dir: &Path) -> Result<Vec<Conflict>> {
        let mut m: Vec<(String, [Option<String>; 4])> = vec![];
        for e in nul(&self.git(dir, &["ls-files", "-u", "-z"], &[])?) {
            let Some((h, path)) = e.split_once('\t') else { continue }; let f: Vec<&str> = h.split(' ').collect(); let (Some(sha), Some(st)) = (f.get(1), f.get(2).and_then(|s| s.parse::<usize>().ok()).filter(|s| *s < 4)) else { continue };
            let i = m.iter().position(|x| x.0 == path).unwrap_or_else(|| { m.push((path.into(), Default::default())); m.len() - 1 }); m[i].1[st] = Some(sha.to_string());
        }
        m.into_iter().map(|(path, s)| {
            let mut binary = false; for h in s[2..].iter().flatten() { binary |= is_binary(&self.run(Some(dir), &["cat-file", "blob", h], Opt::default())?.stdout); }
            let (mine, theirs) = (s[2].is_some(), s[3].is_some());
            Ok(Conflict { path, binary, mine, theirs, kind: if !mine { ConflictKind::DeletedByYou } else if !theirs { ConflictKind::DeletedOnOverleaf } else { ConflictKind::BothChanged } })
        }).collect()
    }
    fn changed(&self, dir: &Path, a: Option<&str>, b: Option<&str>) -> Result<Vec<String>> { match (a, b) { (Some(a), Some(b)) if a != b => Ok(nul(&self.git(dir, &["diff", "--name-only", "-z", a, b], &[])?)), _ => Ok(vec![]) } }

    /// Downloads a project into a new or empty folder.
    pub fn clone_project(&self, reference: &str, dir: &Path) -> Result<Cloned> {
        let id = parse_ref(reference)?; let token = self.token()?; let dir = std::path::absolute(dir)?;
        if dir.exists() && std::fs::read_dir(&dir).map_or(true, |mut d| d.next().is_some()) { return Err(Error::new("exists", "")); }
        let mut tmp = dir.clone().into_os_string(); tmp.push(format!(".cortex-clone-{}", std::process::id())); let tmp = PathBuf::from(tmp);
        let _ = std::fs::remove_dir_all(&tmp); std::fs::create_dir_all(dir.parent().unwrap_or(&dir))?;
        let go = || -> Result<()> {
            self.run(None, &["clone", "-q", "--origin", REMOTE, "-c", "core.autocrlf=false", &format!("{}/{id}", self.0.base), &tmp.to_string_lossy()], Opt { token: Some(&token), net: true, ok: &[] })?;
            self.setup(&tmp)?; if dir.exists() { std::fs::remove_dir(&dir)?; } rename_retry(&tmp, &dir)?; Ok(())
        };
        if let Err(e) = go() { remove_tree(&tmp); return Err(e); }
        Self::set_meta(&dir, &[("projectId", json!(id)), ("lastSync", json!(rc_core::util::now_ms()))]);
        Ok(Cloned { files: nul(&self.git(&dir, &["ls-files", "-z"], &[])?), project_id: id, dir })
    }
    /// State without network.
    pub fn status(&self, dir: &Path) -> Result<Status> {
        if self.find().is_none() { return Ok(Status::default()); }
        if self.remote_url(dir).is_empty() { return Ok(Status { git: true, ..Status::default() }); }
        let r = format!("refs/remotes/{REMOTE}/{}", self.branch(dir)?); let m = Self::meta(dir); let merging = Self::merging(dir);
        Ok(Status {
            linked: true, git: true, project_id: self.project_id(dir), merging, conflicts: if merging { self.unmerged(dir)? } else { vec![] },
            // a renamed file has two entries, the second one without status letters
            local_changes: { let l = nul(&self.git(dir, &["status", "--porcelain", "-z", "--untracked-files=all", "--no-renames"], &[])?); l.len() },
            unpushed: if self.rev(dir, &r)?.is_some() { self.count(dir, &format!("{r}..HEAD"))? } else { 0 },
            last_sync: m["lastSync"].as_f64(), last_error: m["lastError"]["code"].as_str().map(|c| (c.into(), m["lastError"]["at"].as_f64().unwrap_or(0.0))),
        })
    }
    /// Commit local changes → fetch → merge → push. With a finished merge it is committed first.
    pub fn sync(&self, dir: &Path) -> Result<Synced> { self.sync_with(dir, &mut || {}) }
    /// `before_push` runs once before the first push (tests: a colleague pushes right now).
    pub fn sync_with(&self, dir: &Path, before_push: &mut dyn FnMut()) -> Result<Synced> {
        let _l = Lock::new(dir)?; if self.remote_url(dir).is_empty() { return Err(Error::new("notlinked", "")); }
        let token = self.token()?;
        let r = self.setup(dir).and_then(|_| self.sync_inner(dir, &token, before_push));
        match &r { Ok(Synced::Ok { .. }) => Self::set_meta(dir, &[("lastSync", json!(rc_core::util::now_ms())), ("lastError", Value::Null)]), Ok(_) => Self::set_meta(dir, &[("lastError", Value::Null)]), Err(e) => Self::set_meta(dir, &[("lastError", json!({"code": e.code, "at": rc_core::util::now_ms()}))]) }
        r
    }
    fn sync_inner(&self, dir: &Path, token: &str, before_push: &mut dyn FnMut()) -> Result<Synced> {
        if Self::merging(dir) {
            // continuing after the user resolved the conflicts
            let c = self.unmerged(dir)?; if !c.is_empty() { return Ok(Synced::Conflict(c)); }
            let left = self.marker_files(dir)?; if !left.is_empty() { return Err(Error::new("markers", left.join("\n"))); }
            self.git(dir, &["add", "-A"], &[])?; self.git(dir, &["commit", "-q", "--no-verify", "--no-edit"], &[])?;
        }
        let committed = self.commit_local(dir)?; self.backup(dir)?;
        let br = self.branch(dir)?; let rref = format!("refs/remotes/{REMOTE}/{br}"); let net = Opt { token: Some(token), net: true, ok: &[] };
        let mut changed: Vec<String> = vec![]; let mut pushed = 0; let mut add = |l: Vec<String>| for f in l { if !changed.contains(&f) { changed.push(f); } };
        for attempt in 0.. {
            self.run(Some(dir), &["fetch", "-q", "--prune", REMOTE], net)?;
            let (remote, before) = (self.rev(dir, &rref)?, self.rev(dir, "HEAD")?);
            match (&remote, &before) {
                (Some(r), Some(b)) if r != b => {
                    let behind = self.count(dir, &format!("HEAD..{r}"))?;
                    if behind > 0 && self.count(dir, &format!("{r}..HEAD"))? == 0 {
                        self.git(dir, &["merge", "-q", "--ff-only", r], &[])?; add(self.changed(dir, Some(b), Some(r))?);        // nothing to upload: no merge commit
                    } else if behind > 0 {
                        let m = self.run(Some(dir), &["merge", "--no-edit", "--no-ff", "-m", "Cortex: merge changes from Overleaf", r], Opt { ok: &[1], ..Opt::default() })?;
                        if m.code != 0 { let c = self.unmerged(dir)?; if c.is_empty() { return Err(Error::new("unknown", format!("{}\n{}", m.stderr.trim(), m.text().trim()))); } return Ok(Synced::Conflict(c)); }
                        add(self.changed(dir, Some(b), self.rev(dir, "HEAD")?.as_deref())?);
                    }
                }
                (Some(r), None) => { self.git(dir, &["merge", "--ff-only", r], &[])?; add(nul(&self.git(dir, &["ls-files", "-z"], &[])?)); }           // empty local repository
                _ => {}
            }
            let ahead = match (self.rev(dir, "HEAD")?, self.rev(dir, &rref)?) { (None, _) => 0, (_, Some(r)) => self.count(dir, &format!("{r}..HEAD"))?, _ => self.count(dir, "HEAD")? };
            if ahead == 0 { break; }
            if attempt == 0 { before_push(); }
            match self.run(Some(dir), &["push", "-q", REMOTE, &format!("HEAD:refs/heads/{br}")], net) { Ok(_) => { pushed = ahead; break; } Err(e) if e.code == "rejected" && attempt < 2 => {} Err(e) => return Err(e) }
        }
        Ok(Synced::Ok { committed, pushed, changed })
    }
    fn marker_files(&self, dir: &Path) -> Result<Vec<String>> {
        Ok(nul(&self.git(dir, &["diff", "--name-only", "-z", "HEAD"], &[128])?).into_iter().filter(|f| fsio::read(&dir.join(f)).is_ok_and(|b| !is_binary(&b) && has_markers(&String::from_utf8_lossy(&b)))).collect())
    }
    /// Decides one file with a conflict. Returns the number of files left.
    pub fn resolve(&self, dir: &Path, file: &str, choice: Choice) -> Result<usize> {
        let _l = Lock::new(dir)?; if !Self::merging(dir) { return Err(Error::new("unknown", "No sync with conflicts is in progress.")); }
        let Some(f) = self.unmerged(dir)?.into_iter().find(|c| c.path == file) else { return Err(Error::new("unknown", format!("{file} has no conflict."))) };
        let abs = dir.join(file); let git = |a: &[&str]| self.git(dir, a, &[]);
        let take = |side: &str| git(&["checkout", side, "--", file]).and_then(|_| git(&["add", "--", file])); let gone = || self.git(dir, &["rm", "-q", "--", file], &[128]);
        match choice {
            Choice::Manual => { if abs.exists() { if has_markers(&String::from_utf8_lossy(&fsio::read(&abs)?)) { return Err(Error::new("markers", file)); } git(&["add", "--", file])?; } else { git(&["rm", "-q", "--cached", "--", file])?; } }
            Choice::Mine => { if f.mine { take("--ours")?; } else { gone()?; } }
            Choice::Theirs => { if f.theirs { take("--theirs")?; } else { gone()?; } }
            Choice::Both => {
                if f.theirs {
                    let b = self.run(Some(dir), &["show", &format!(":3:{file}")], Opt::default())?.stdout; let dot = file.rfind('.').filter(|i| *i > file.rfind('/').map_or(0, |s| s + 1)).unwrap_or(file.len());
                    let name = |k: usize| format!("{}.overleaf{}{}", &file[..dot], if k > 1 { format!("-{k}") } else { String::new() }, &file[dot..]);
                    let other = (1..).map(name).find(|n| !dir.join(n).exists()).unwrap();                       // never over an existing file
                    fsio::write(&dir.join(&other), &b)?; git(&["add", "--", &other])?;
                }
                if f.mine { take("--ours")?; } else { gone()?; }
            }
        }
        Ok(self.unmerged(dir)?.len())
    }
    /// Back to exactly the committed local state. False if no merge was open.
    pub fn abort(&self, dir: &Path) -> Result<bool> { let _l = Lock::new(dir)?; if !Self::merging(dir) { return Ok(false); } self.git(dir, &["merge", "--abort"], &[])?; Ok(true) }
    /// The versions of a file with a conflict, for the compare view.
    pub fn versions(&self, dir: &Path, file: &str) -> Result<Versions> {
        let show = |s| self.run(Some(dir), &["show", &format!(":{s}:{file}")], Opt { ok: &[128], ..Opt::default() }).map(|r| (r.code == 0).then(|| r.text()));
        Ok(Versions { mine: show(2)?, theirs: show(3)?, base: show(1)? })
    }
}
/// Git makes its object files read-only, and Windows refuses to delete those.
fn remove_tree(d: &Path) {
    fn soft(d: &Path) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if e.file_type().is_ok_and(|t| t.is_dir()) { soft(&p); } else if let Ok(m) = e.metadata() && m.permissions().readonly() { let mut q = m.permissions(); #[allow(clippy::permissions_set_readonly_false)] q.set_readonly(false); let _ = std::fs::set_permissions(&p, q); } } }
    if cfg!(windows) { soft(d); } let _ = std::fs::remove_dir_all(d);
}
