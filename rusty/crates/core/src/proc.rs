//! Child processes (TeX, Biber, SyncTeX, git, Claude Code): no console window, streamed output, timeout, kill of the whole
//! process tree. Commands are started directly with an argument list, never through a shell string.
use std::{collections::HashMap, ffi::OsString, io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, AtomicU32, Ordering}, Arc}, time::{Duration, Instant}};

/// Stops a running process (tree) from another thread. Clone freely.
#[derive(Clone, Default)]
pub struct Killer { pid: Arc<AtomicU32>, killed: Arc<AtomicBool> }
impl Killer {
    pub fn kill(&self) { self.killed.store(true, Ordering::SeqCst); let p = self.pid.load(Ordering::SeqCst); if p != 0 { kill_tree(p); } }
    pub fn is_killed(&self) -> bool { self.killed.load(Ordering::SeqCst) }
}
pub fn kill_tree(pid: u32) {
    #[cfg(windows)]
    { let _ = quiet(Command::new("taskkill")).args(["/pid", &pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
    #[cfg(not(windows))]
    // The system call, not the program `kill`: some versions read `-9 -<pid>` as an option and hit other processes. Every child
    // started here leads its own group (`quiet`); 0 and 1 would mean our own group and everybody.
    { if let Ok(p) = i32::try_from(pid) && p > 1 { unsafe { libc::killpg(p, libc::SIGKILL); } } }
}
/// Hides the console window on Windows; own process group elsewhere (for `kill_tree`).
pub fn quiet(mut c: Command) -> Command {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; c.process_group(0); }
    c
}

#[derive(Clone, Debug, Default)]
pub struct Cmd { pub program: OsString, pub args: Vec<OsString>, pub cwd: Option<PathBuf>, pub env: HashMap<String, OsString>, pub env_remove: Vec<String>, pub stdin: Option<Vec<u8>>, pub timeout: Option<Duration> }
#[derive(Clone, Debug)]
pub struct Output { /// exit code; -1 could not start, -2 timeout, -3 killed
    pub code: i32, pub out: String, /// stderr alone (also contained in `out`)
    pub err: String, pub ms: f64 }
impl Output { pub fn ok(&self) -> bool { self.code == 0 } }

impl Cmd {
    pub fn new(p: impl Into<OsString>) -> Self { Cmd { program: p.into(), timeout: Some(Duration::from_secs(180)), ..Default::default() } }
    pub fn arg(mut self, a: impl Into<OsString>) -> Self { self.args.push(a.into()); self }
    pub fn args<I: IntoIterator<Item = S>, S: Into<OsString>>(mut self, a: I) -> Self { self.args.extend(a.into_iter().map(Into::into)); self }
    pub fn cwd(mut self, d: &Path) -> Self { self.cwd = Some(d.into()); self }
    pub fn env(mut self, k: &str, v: impl Into<OsString>) -> Self { self.env.insert(k.into(), v.into()); self }
    pub fn stdin(mut self, b: impl Into<Vec<u8>>) -> Self { self.stdin = Some(b.into()); self }
    pub fn timeout(mut self, d: Duration) -> Self { self.timeout = Some(d); self }
    pub fn command(&self) -> Command {
        // resolve the program through OUR environment's PATH (env may carry another one) incl. .cmd/.bat/.exe on Windows
        let path = self.env.get("PATH").cloned().or_else(|| std::env::var_os("PATH"));
        let mut c = quiet(Command::new(which_in(&self.program.to_string_lossy(), path.as_deref()).map_or_else(|| self.program.clone(), Into::into)));
        c.args(&self.args).envs(&self.env);
        for k in &self.env_remove { c.env_remove(k); }
        if let Some(d) = &self.cwd { c.current_dir(d); }
        c
    }
    pub fn run(&self) -> Output { self.run_with(&Killer::default(), |_| {}) }
    /// Blocks until the process ends (call it on a worker thread). `on_data` gets output pieces as they arrive.
    pub fn run_with(&self, k: &Killer, mut on_data: impl FnMut(&str)) -> Output {
        let t0 = Instant::now();
        let fail = |code, m: String| Output { code, out: m.clone(), err: m, ms: t0.elapsed().as_secs_f64() * 1e3 };
        if k.is_killed() { return fail(-3, String::new()); }
        let mut c = self.command();
        c.stdin(if self.stdin.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut ch: Child = match c.spawn() { Ok(c) => c, Err(e) => return fail(-1, format!("{}: {e}", self.program.to_string_lossy())) };
        k.pid.store(ch.id(), Ordering::SeqCst);
        if k.is_killed() { kill_tree(ch.id()); }
        if let (Some(b), Some(mut w)) = (self.stdin.clone(), ch.stdin.take()) { std::thread::spawn(move || { use std::io::Write; let _ = w.write_all(&b); }); }
        let (tx, rx) = std::sync::mpsc::channel::<(bool, Vec<u8>)>();
        for (is_err, r) in [(false, Box::new(ch.stdout.take().unwrap()) as Box<dyn Read + Send>), (true, Box::new(ch.stderr.take().unwrap()))] {
            let tx = tx.clone(); let mut r = r;
            std::thread::spawn(move || { let mut b = [0u8; 16384]; while let Ok(n) = r.read(&mut b) { if n == 0 || tx.send((is_err, b[..n].to_vec())).is_err() { break } } });
        }
        drop(tx);
        let (mut out, mut err, mut timed) = (Vec::new(), Vec::new(), false);
        loop {
            let left = self.timeout.map(|t| t.saturating_sub(t0.elapsed())).unwrap_or(Duration::from_secs(3600));
            match rx.recv_timeout(left.min(Duration::from_millis(250))) {
                Ok((e, d)) => { on_data(&String::from_utf8_lossy(&d)); if e { err.extend_from_slice(&d); } out.extend(d); }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => { if left.is_zero() { timed = true; kill_tree(ch.id()); break } if let Ok(Some(_)) = ch.try_wait() && rx.recv_timeout(Duration::from_millis(300)).is_err() { break } }
                Err(_) => break,
            }
        }
        let st = ch.wait(); k.pid.store(0, Ordering::SeqCst);
        let code = if timed { -2 } else if k.is_killed() { -3 } else { st.ok().and_then(|s| s.code()).unwrap_or(-1) };
        Output { code, out: String::from_utf8_lossy(&out).into_owned(), err: String::from_utf8_lossy(&err).into_owned(), ms: t0.elapsed().as_secs_f64() * 1e3 }
    }
}
/// Finds a program in `path` (default: the PATH variable), with PATHEXT on Windows.
pub fn which(name: &str) -> Option<PathBuf> { which_in(name, std::env::var_os("PATH").as_deref()) }
pub fn which_in(name: &str, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let exts: &[&str] = if cfg!(windows) && Path::new(name).extension().is_none() { &[".exe", ".cmd", ".bat", ".com"] } else { &[""] };
    let hit = |base: &Path| exts.iter().map(|e| PathBuf::from(format!("{}{e}", base.display()))).find(|p| p.is_file());
    if name.contains(['/', '\\']) { return hit(Path::new(name)); }
    std::env::split_paths(path?).filter(|d| !d.as_os_str().is_empty()).find_map(|d| hit(&d.join(name)))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn runs_and_streams() { let mut n = 0; let o = Cmd::new("sh").args(["-c", "echo a; echo b >&2; exit 3"]).run_with(&Killer::default(), |_| n += 1); assert_eq!(o.code, 3); assert!(o.out.contains('a') && o.err == "b\n" && n > 0); }
    #[test]
    fn timeout_and_kill() {
        let t = Instant::now(); assert_eq!(Cmd::new("sleep").arg("5").timeout(Duration::from_millis(200)).run().code, -2); assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        let k = Killer::default(); let k2 = k.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(100)); k2.kill() });
        // the child of the shell has to end too: it keeps the output open, so the run would last its full 5 s
        let t = Instant::now(); assert_eq!(Cmd::new("sh").args(["-c", "sleep 5; true"]).run_with(&k, |_| {}).code, -3); assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    }
    #[test]
    fn missing_program() { assert_eq!(Cmd::new("no-such-program-x").run().code, -1); }
}
