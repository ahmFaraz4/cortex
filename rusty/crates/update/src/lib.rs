//! rustyCortex's own updater. The repository also holds the releases of the Electron app Cortex (tags `vX.Y.Z`): those are
//! never offered or installed here. Only releases tagged `rusty-vX.Y.Z` that carry `rustyCortex-Setup-*.exe` together with
//! its `.sha256` count. Network and download run on worker threads; the UI calls [`Updater::poll`] once per frame.
use rc_core::{paths, Jobs, Waker};
use sha2::{Digest, Sha256};
use std::{cmp::Ordering, io::Read, path::{Path, PathBuf}, sync::Arc, time::Duration};

pub const RELEASES: &str = "https://api.github.com/repos/ahmFaraz4/cortex/releases?per_page=100";
const DOWNLOAD: &str = "https://github.com/ahmFaraz4/cortex/releases/download/rusty-v";
const TAG: &str = "rusty-v";
/// Largest installer that is accepted.
const MAX: u64 = 600 << 20;

/// The network, replaceable in tests.
pub trait Http: Send + Sync {
    /// Whole answer (at most `max` bytes). `progress(done, total)` is called now and then, total is 0 if unknown.
    fn get(&self, url: &str, max: u64, progress: &mut dyn FnMut(u64, u64)) -> Result<Vec<u8>, String>;
}
/// Real network (TLS of Windows).
pub struct Net;
impl Http for Net {
    fn get(&self, url: &str, max: u64, progress: &mut dyn FnMut(u64, u64)) -> Result<Vec<u8>, String> {
        let conf = ureq::Agent::config_builder();
        #[cfg(windows)]
        let conf = conf.tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build());
        let agent: ureq::Agent = conf.https_only(true).timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(30))).timeout_global(Some(Duration::from_secs(1800))).build().into();
        let r = agent.get(url).header("User-Agent", "rustyCortex").header("Accept", if url.starts_with("https://api.") { "application/vnd.github+json" } else { "application/octet-stream" }).call().map_err(|e| e.to_string())?;
        let total = r.body().content_length().unwrap_or(0);
        if total > max { return Err("the file is too large".into()); }
        let mut rd = r.into_body().into_reader();
        let (mut out, mut buf) = (Vec::with_capacity(total as usize), vec![0u8; 65536]);
        loop {
            let n = rd.read(&mut buf).map_err(|e| format!("connection lost: {e}"))?;
            if n == 0 { break; }
            out.extend_from_slice(&buf[..n]);
            if out.len() as u64 > max { return Err("the file is too large".into()); }
            progress(out.len() as u64, total);
        }
        if total > 0 && (out.len() as u64) < total { return Err("connection lost".into()); }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State { #[default] Idle, Checking, /// nothing newer
    Latest, Available, Downloading, /// downloaded and checked, waits for "Restart & update"
    Ready, Error }
/// What the Settings tab and Home show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status { pub state: State, /// own version
    pub current: String, /// offered version
    pub version: String, /// bytes, 0 = unknown
    pub size: u64, pub percent: u32, pub error: String, /// why updates do not work in this build
    pub unsupported: Option<String> }
/// Worth a toast (only if Settings are not open). Once per state change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note { Available(String), Ready(String) }
impl Note { pub fn text(&self) -> String { match self { Note::Available(v) => format!("rustyCortex {v} is available — Settings → Updates"), Note::Ready(v) => format!("rustyCortex {v} is ready — restart in Settings → Updates") } } }

/// A release this app may install.
#[derive(Clone, Debug, PartialEq)]
pub struct Release { pub version: String, pub name: String, pub url: String, pub sum_url: String, pub size: u64 }

/// `1.2.3` or `1.2.3-beta.1`; anything else is no version.
fn parse(v: &str) -> Option<([u64; 3], &str)> {
    let (n, pre) = v.split_once('-').unwrap_or((v, ""));
    let mut it = n.split('.').map(|x| x.parse().ok());
    let r = [it.next()??, it.next()??, it.next()??];
    if it.next().is_some() { None } else { Some((r, pre)) }
}
/// Order of two versions; a pre-release comes before its release.
pub fn cmp_ver(a: &str, b: &str) -> Ordering {
    match (parse(a), parse(b)) {
        (Some((x, p)), Some((y, q))) => x.cmp(&y).then_with(|| match (p.is_empty(), q.is_empty()) {
            (true, true) => Ordering::Equal, (true, false) => Ordering::Greater, (false, true) => Ordering::Less,
            _ => { let (mut i, mut j) = (p.split('.'), q.split('.')); loop { match (i.next(), j.next()) { (None, None) => return Ordering::Equal, (None, _) => return Ordering::Less, (_, None) => return Ordering::Greater,
                (Some(a), Some(b)) => { let o = match (a.parse::<u64>(), b.parse::<u64>()) { (Ok(a), Ok(b)) => a.cmp(&b), _ => a.cmp(b) }; if o.is_ne() { return o; } } } } }
        }),
        (a, b) => a.is_some().cmp(&b.is_some()),
    }
}
/// The newest rustyCortex release in the answer of the GitHub API that is newer than `own`. Electron releases never match.
pub fn pick(json: &str, own: &str) -> Result<Option<Release>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| "GitHub sent an unreadable answer".to_string())?;
    let list = v.as_array().ok_or("GitHub sent an unreadable answer")?;
    Ok(list.iter().filter(|r| r["draft"] != true).filter_map(|r| {
        let ver = r["tag_name"].as_str()?.strip_prefix(TAG)?;
        parse(ver)?;
        if cmp_ver(ver, own).is_le() { return None; }
        let assets = r["assets"].as_array()?;
        let url = |name: &str| assets.iter().find(|a| a["name"] == name).and_then(|a| a["browser_download_url"].as_str()).filter(|u| u.starts_with(DOWNLOAD)).map(String::from);
        let exe = assets.iter().find(|a| a["name"].as_str().is_some_and(|n| n.starts_with("rustyCortex-Setup-") && n.ends_with(".exe") && !n.contains(['/', '\\', ':'])))?;
        let name = exe["name"].as_str()?.to_string();
        Some(Release { version: ver.into(), url: url(&name)?, sum_url: url(&format!("{name}.sha256"))?, size: exe["size"].as_u64().unwrap_or(0), name })
    }).max_by(|a, b| cmp_ver(&a.version, &b.version)))
}
/// Network errors in words, like `updFriendly` in the old app.
fn friendly(e: &str) -> String {
    let l = e.to_lowercase(); let has = |w: &[&str]| w.iter().any(|w| l.contains(w));
    if has(&["damaged"]) { "The downloaded update was damaged. Please try again.".into() }
    else if has(&["status: 401", "status: 403", "status: 404", "status: 429", "status code 40", "not found (404)"]) { "GitHub refused access to the releases (possibly a temporary limit). Please try again later.".into() }
    else if has(&["dns", "resolve", "host not found", "connect", "timeout", "timed out", "io:", "network", "unreachable"]) { "No connection to GitHub. Check your internet connection and try again.".into() }
    else { e.lines().next().unwrap_or("").chars().take(300).collect() }
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
/// Downloads the installer, compares it with the published SHA-256 and only then stores it under its real name.
fn fetch(http: &dyn Http, r: &Release, dir: &Path, on: &mut dyn FnMut(u32)) -> Result<PathBuf, String> {
    let sum = String::from_utf8_lossy(&http.get(&r.sum_url, 4096, &mut |_, _| {})?).split_whitespace().next().unwrap_or("").to_lowercase();
    if sum.len() != 64 || !sum.bytes().all(|c| c.is_ascii_hexdigit()) { return Err("the checksum is damaged".into()); }
    let to = dir.join(&r.name);
    if std::fs::read(&to).is_ok_and(|b| hex(&Sha256::digest(&b)) == sum) { return Ok(to); }   // downloaded before, not restarted yet
    let mut last = u32::MAX;
    let b = http.get(&r.url, MAX, &mut |n, total| { let t = if total > 0 { total } else { r.size.max(1) }; let p = (100 * n / t).min(99) as u32; if p != last { last = p; on(p); } })?;
    if hex(&Sha256::digest(&b)) != sum { return Err("the installer is damaged (checksum mismatch)".into()); }
    let _ = std::fs::remove_dir_all(dir);   // older downloads
    std::fs::create_dir_all(dir).and_then(|_| std::fs::write(dir.join("download.part"), &b)).and_then(|_| std::fs::rename(dir.join("download.part"), &to)).map_err(|e| format!("Could not save the update: {e}"))?;
    Ok(to)
}
/// Why this copy cannot update itself (`None` = it can). The installer puts its uninstaller next to the program.
pub fn unsupported() -> Option<String> {
    if cfg!(debug_assertions) { return Some("Updates only work in the installed app (not when running from the source code).".into()); }
    if !cfg!(windows) { return Some("Automatic updates are only available on Windows.".into()); }
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let installed = dir.and_then(|d| std::fs::read_dir(d).ok()).is_some_and(|d| d.flatten().any(|e| { let n = e.file_name().to_string_lossy().to_lowercase(); n.starts_with("unins") && n.ends_with(".exe") }));
    if installed { None } else { Some("The portable version cannot update itself. Install rustyCortex with rustyCortex-Setup-x.y.z.exe to get updates.".into()) }
}

enum Msg { Quiet, Checked(Result<Option<Release>, String>), Percent(u32), Got(Result<PathBuf, String>) }
/// Keep one per app. `poll()` at the start of every frame.
pub struct Updater { st: Status, http: Arc<dyn Http>, jobs: Jobs<Msg>, rel: Option<Release>, file: Option<PathBuf>, dir: PathBuf }
impl Updater {
    /// With the real network; does nothing by itself until [`Self::check`] or [`Self::quiet_check`].
    pub fn new(waker: Waker) -> Self { Self::with(waker, Arc::new(Net), rc_core::VERSION, unsupported(), paths::state().join("updates")) }
    /// For tests: own network, version and folder.
    pub fn with(waker: Waker, http: Arc<dyn Http>, own: &str, unsupported: Option<String>, dir: PathBuf) -> Self {
        Updater { st: Status { current: own.into(), unsupported, ..Default::default() }, http, jobs: Jobs::new(waker), rel: None, file: None, dir }
    }
    pub fn status(&self) -> &Status { &self.st }
    /// Shows a made-up state (screenshots, tests).
    pub fn set_status(&mut self, s: Status) { self.st = s; }
    /// One quiet check, 10 s after the start as in the old app. Call once.
    pub fn quiet_check(&self) { self.quiet_check_after(Duration::from_secs(10)) }
    pub fn quiet_check_after(&self, d: Duration) { if self.st.unsupported.is_none() { self.jobs.spawn(move || { std::thread::sleep(d); Msg::Quiet }); } }
    pub fn check(&mut self) {
        if self.st.unsupported.is_some() || matches!(self.st.state, State::Checking | State::Downloading | State::Ready) { return; }
        self.st.state = State::Checking; self.st.error.clear();
        let (h, own) = (self.http.clone(), self.st.current.clone());
        self.jobs.spawn(move || Msg::Checked(h.get(RELEASES, 20 << 20, &mut |_, _| {}).and_then(|b| pick(&String::from_utf8_lossy(&b), &own))));
    }
    /// Only after a click on "Download update".
    pub fn download(&mut self) {
        let (State::Available, Some(r)) = (self.st.state, self.rel.clone()) else { return };
        self.st.state = State::Downloading; self.st.percent = 0;
        let (h, dir) = (self.http.clone(), self.dir.clone());
        self.jobs.spawn_with(move |tx| { let t = tx.clone(); let r = fetch(&*h, &r, &dir, &mut |p| { t.send(Msg::Percent(p)); }); tx.send(Msg::Got(r)); });
    }
    /// Takes over finished work. Returns what deserves a toast.
    pub fn poll(&mut self) -> Vec<Note> {
        let mut notes = vec![];
        for m in self.jobs.poll() { match m {
            Msg::Quiet => if self.st.state == State::Idle { self.check() },
            Msg::Checked(Ok(None)) => self.st.state = State::Latest,
            Msg::Checked(Ok(Some(r))) => { self.st.state = State::Available; self.st.version = r.version.clone(); self.st.size = r.size; notes.push(Note::Available(r.version.clone())); self.rel = Some(r); }
            Msg::Percent(p) => self.st.percent = p,
            Msg::Got(Ok(f)) => { self.st.state = State::Ready; self.st.percent = 100; self.file = Some(f); notes.push(Note::Ready(self.st.version.clone())); }
            Msg::Checked(Err(e)) | Msg::Got(Err(e)) => { self.st.state = State::Error; self.st.error = friendly(&e); }
        } }
        notes
    }
    /// "Restart & update": save all files FIRST, call this, then quit at once. Runs the installer silently after this
    /// process has ended and starts the new version.
    pub fn install(&self) -> Result<(), String> {
        let (State::Ready, Some(f)) = (self.st.state, &self.file) else { return Err("No update has been downloaded yet.".into()) };
        run_installer(f)
    }
}
/// The paths travel as environment variables, so blanks and umlauts are safe. The switches fit NSIS (`/S`) and Inno Setup.
#[cfg(windows)]
fn run_installer(f: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let app = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new("cmd.exe").raw_arg(r#"/D /V:OFF /C "ping -n 3 127.0.0.1 >nul & start "" /wait "%RC_SETUP%" /S /VERYSILENT /SUPPRESSMSGBOXES /NORESTART & start "" "%RC_APP%"""#)
        .env("RC_SETUP", f).env("RC_APP", app).current_dir(std::env::temp_dir()).creation_flags(0x0800_0000 | 0x0000_0200).spawn().map(|_| ()).map_err(|e| format!("Could not start the installer: {e}"))
}
#[cfg(not(windows))]
fn run_installer(_: &Path) -> Result<(), String> { Err("Automatic updates are only available on Windows.".into()) }

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, sync::Mutex, time::Instant};
    #[derive(Default)]
    struct Fake { files: HashMap<String, Vec<u8>>, seen: Mutex<Vec<String>> }
    impl Http for Fake { fn get(&self, u: &str, _: u64, p: &mut dyn FnMut(u64, u64)) -> Result<Vec<u8>, String> { self.seen.lock().unwrap().push(u.into()); let b = self.files.get(u).cloned().ok_or("http status: 404")?; p(b.len() as u64 / 2, b.len() as u64); Ok(b) } }
    fn rel(tag: &str, exe: &str, sum: bool) -> serde_json::Value {
        let a = |n: String| serde_json::json!({"name": n, "size": 9, "browser_download_url": format!("https://github.com/ahmFaraz4/cortex/releases/download/{tag}/{n}")});
        let mut v = vec![a(exe.into())]; if sum { v.push(a(format!("{exe}.sha256"))); }
        serde_json::json!({"tag_name": tag, "draft": false, "assets": v})
    }
    fn wait(u: &mut Updater, s: State) -> Vec<Note> { let t = Instant::now(); let mut n = vec![]; while u.status().state != s { n.extend(u.poll()); assert!(t.elapsed() < Duration::from_secs(5), "{:?}", u.status()); std::thread::sleep(Duration::from_millis(5)); } n }
    fn updater(f: Fake, own: &str) -> (Updater, Arc<Fake>) { static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); let f = Arc::new(f); let d = std::env::temp_dir().join(format!("rc-upd-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))); (Updater::with(Waker::none(), f.clone(), own, None, d), f) }

    #[test]
    fn versions() {
        for (a, b, o) in [("1.0.0", "1.0.0", Ordering::Equal), ("0.10.0", "0.9.9", Ordering::Greater), ("1.0.0-beta.2", "1.0.0-beta.10", Ordering::Less), ("1.0.0-beta", "1.0.0", Ordering::Less), ("x", "0.0.1", Ordering::Less)] { assert_eq!(cmp_ver(a, b), o, "{a} {b}"); }
    }
    #[test]
    fn never_offers_cortex_releases() {
        // the Electron app's releases, also with misleading or incomplete contents
        let l = serde_json::json!([rel("v2.0.4", "Cortex-Setup-2.0.4.exe", true), rel("v9.9.9", "rustyCortex-Setup-9.9.9.exe", true), rel("rusty-v0.9.0", "Cortex-Setup-0.9.0.exe", true), rel("rusty-v0.8.0", "rustyCortex-Setup-0.8.0.exe", false), rel("rusty-vX", "rustyCortex-Setup-X.exe", true)]).to_string();
        assert_eq!(pick(&l, "0.1.0").unwrap(), None);
    }
    #[test]
    fn picks_the_newest_own_release() {
        let mut foreign = rel("rusty-v0.9.0", "rustyCortex-Setup-0.9.0.exe", true); foreign["assets"][0]["browser_download_url"] = "https://example.com/x.exe".into();
        let mut draft = rel("rusty-v0.8.0", "rustyCortex-Setup-0.8.0.exe", true); draft["draft"] = true.into();
        let l = serde_json::json!([rel("rusty-v0.2.0", "rustyCortex-Setup-0.2.0.exe", true), rel("rusty-v0.10.0", "rustyCortex-Setup-0.10.0.exe", true), rel("v2.0.3", "Cortex-Setup-2.0.3.exe", true), foreign, draft]).to_string();
        assert_eq!(pick(&l, "0.2.0").unwrap().unwrap().version, "0.10.0");
        assert_eq!(pick(&l, "0.10.0").unwrap(), None);
        assert!(pick("{\"message\":\"rate limit\"}", "0.1.0").is_err());
    }
    fn with_release(sum_ok: bool) -> Fake {
        let r = rel("rusty-v0.2.0", "rustyCortex-Setup-0.2.0.exe", true); let mut f = Fake::default(); let base = "https://github.com/ahmFaraz4/cortex/releases/download/rusty-v0.2.0/rustyCortex-Setup-0.2.0.exe";
        f.files.insert(RELEASES.into(), serde_json::json!([r]).to_string().into_bytes()); f.files.insert(base.into(), b"installer".to_vec());
        f.files.insert(format!("{base}.sha256"), format!("{}  rustyCortex-Setup-0.2.0.exe\n", if sum_ok { hex(&Sha256::digest(b"installer")) } else { "0".repeat(64) }).into_bytes()); f
    }
    #[test]
    fn check_download_ready() {
        let (mut u, f) = updater(with_release(true), "0.1.0");
        assert!(u.install().is_err());
        u.check(); assert_eq!(wait(&mut u, State::Available), [Note::Available("0.2.0".into())]);
        assert_eq!(f.seen.lock().unwrap().len(), 1);   // nothing is downloaded without a click
        u.download(); assert_eq!(wait(&mut u, State::Ready), [Note::Ready("0.2.0".into())]);
        assert_eq!(std::fs::read(u.file.as_ref().unwrap()).unwrap(), b"installer");
        u.check(); assert_eq!(u.status().state, State::Ready);
        let _ = std::fs::remove_dir_all(&u.dir);
    }
    #[test]
    fn wrong_checksum_is_refused() {
        let (mut u, _) = updater(with_release(false), "0.1.0");
        u.check(); wait(&mut u, State::Available); u.download(); wait(&mut u, State::Error);
        assert_eq!(u.status().error, "The downloaded update was damaged. Please try again."); assert!(u.file.is_none() && !u.dir.exists());
    }
    #[test]
    fn no_release_and_no_network() {
        let mut f = Fake::default(); f.files.insert(RELEASES.into(), b"[]".to_vec());
        let (mut u, _) = updater(f, "0.1.0"); u.quiet_check_after(Duration::ZERO); assert!(wait(&mut u, State::Latest).is_empty());
        let (mut u, _) = updater(Fake::default(), "0.1.0"); u.check(); wait(&mut u, State::Error); assert!(u.status().error.starts_with("GitHub refused"));
        assert!(friendly("io: failed to lookup address").starts_with("No connection"));
    }
    #[test]
    fn unsupported_never_goes_online() {
        let f = Arc::new(Fake::default()); let mut u = Updater::with(Waker::none(), f.clone(), "0.1.0", Some("portable".into()), "x".into());
        u.quiet_check_after(Duration::ZERO); u.check(); std::thread::sleep(Duration::from_millis(30)); u.poll();
        assert!(f.seen.lock().unwrap().is_empty()); assert_eq!(u.status().state, State::Idle);
    }
}
