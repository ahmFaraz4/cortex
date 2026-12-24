//! A program in a pseudo-terminal plus the emulated screen.
//!
//! Threads: *starter/control* (opens the pty, writes input, debounced resize), *reader* (blocking reads), *parser* (feeds the
//! emulator in small pieces so that the UI never waits long for the lock), *waiter* (exit code). The UI only locks the screen
//! while it copies the visible cells.
use alacritty_terminal::{event::{Event as VtEvent, EventListener, WindowSize}, grid::Dimensions, term::{Config, Term}, vte::ansi::{Processor, Rgb, StdSyncHandler}};
use parking_lot::{FairMutex, FairMutexGuard, Mutex};
use portable_pty::{CommandBuilder, MasterPty, PtySize};
use rc_core::Waker;
use std::{ffi::OsString, io::{Read, Write}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst}, mpsc, Arc}, time::{Duration, Instant}};

/// Lines kept above the screen, as in the old app.
pub const SCROLLBACK: usize = 5000;
/// The pty is resized only when the size has settled: every resize makes Claude Code redraw its screen, and a burst of
/// them (dragging a divider) leaves its last message printed twice.
pub const RESIZE_DELAY: Duration = Duration::from_millis(150);

/// What to start. `program: None` = the user's shell (`cmd.exe` on Windows).
#[derive(Clone, Debug, Default)]
pub struct SpawnOpts { pub program: Option<OsString>, pub args: Vec<OsString>, pub cwd: PathBuf, pub env: Vec<(String, OsString)>, pub cols: u16, pub rows: u16 }
impl SpawnOpts {
    pub fn shell(cwd: &Path) -> Self { SpawnOpts { cwd: cwd.into(), cols: 100, rows: 30, ..Default::default() } }
    /// Claude Code inside a shell, so that the shell stays when it ends. `resume` continues an earlier chat.
    pub fn claude(cli: &Path, resume: Option<&str>, cwd: &Path) -> Self {
        let id: Option<String> = resume.map(|r| r.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect());
        let mut o = Self::shell(cwd);
        if cfg!(windows) {
            // the quoted path goes through a variable: cmd's own rules for quotes after /k break on paths with ( ) & and spaces
            o.env.push(("RUSTYCORTEX_CLAUDE".into(), format!("\"{}\"", cli.to_string_lossy().replace('/', "\\")).into()));
            o.args = vec!["/k".into(), "%RUSTYCORTEX_CLAUDE%".into()];
            if let Some(i) = id { o.args.extend(["--resume".into(), i.into()]); }
        } else {
            let mut c = format!("'{}'", cli.to_string_lossy().replace('\'', r"'\''"));
            if let Some(i) = id { c += " --resume "; c += &i; }
            o.args = vec!["-lc".into(), (c + "; exec $SHELL").into()];
        }
        o
    }
    pub fn size(mut self, cols: u16, rows: u16) -> Self { self.cols = cols.max(2); self.rows = rows.max(2); self }
    pub fn env(mut self, k: &str, v: impl Into<OsString>) -> Self { self.env.push((k.into(), v.into())); self }
}

/// Colours the program may ask for (OSC 4/10/11/12).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette { pub ansi: [[u8; 3]; 16], pub fg: [u8; 3], pub bg: [u8; 3], pub cursor: [u8; 3] }
impl Default for Palette { fn default() -> Self { Palette { ansi: XTERM16, fg: [0xdc, 0xdd, 0xdf], bg: [0x1a, 0x1b, 0x1e], cursor: [0x7f, 0xa3, 0xc9] } } }
/// The 16 base colours of xterm.js, which the old app used.
pub const XTERM16: [[u8; 3]; 16] = [[0x2e, 0x34, 0x36], [0xcc, 0, 0], [0x4e, 0x9a, 0x06], [0xc4, 0xa0, 0], [0x34, 0x65, 0xa4], [0x75, 0x50, 0x7b], [0x06, 0x98, 0x9a], [0xd3, 0xd7, 0xcf],
    [0x55, 0x57, 0x53], [0xef, 0x29, 0x29], [0x8a, 0xe2, 0x34], [0xfc, 0xe9, 0x4f], [0x72, 0x9f, 0xcf], [0xad, 0x7f, 0xa8], [0x34, 0xe2, 0xe2], [0xee, 0xee, 0xec]];
impl Palette {
    /// Colour `i` of the 256 colour table (256 = foreground, 257 = background, 258 = cursor).
    pub fn color(&self, i: usize) -> [u8; 3] {
        match i {
            0..=15 => self.ansi[i],
            16..=231 => { let n = i - 16; let f = |v: usize| if v == 0 { 0 } else { (55 + 40 * v) as u8 }; [f(n / 36), f(n / 6 % 6), f(n % 6)] }
            232..=255 => [(8 + 10 * (i - 232)) as u8; 3],
            257 => self.bg, 258 => self.cursor, _ => self.fg,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TermEvent { Title(String), Bell, /// the program put text into the clipboard (OSC 52)
    Clipboard(String), /// the program ended
    Exit(i32) }

enum Ctl { Write(Vec<u8>), Resize(u16, u16), Kill }
#[derive(Clone, Copy)]
struct Size(u16, u16);
impl Dimensions for Size { fn total_lines(&self) -> usize { self.1 as usize } fn screen_lines(&self) -> usize { self.1 as usize } fn columns(&self) -> usize { self.0 as usize } }

struct Shared { ctl: mpsc::Sender<Ctl>, events: Mutex<Vec<TermEvent>>, palette: Mutex<Palette>, size: Mutex<(u16, u16)>, dirty: AtomicBool, rev: AtomicU64, pid: AtomicU32, running: AtomicBool, killed: AtomicBool, waker: Waker }
impl Shared {
    fn touch(&self) { self.rev.fetch_add(1, SeqCst); if !self.dirty.swap(true, SeqCst) { self.waker.wake(); } }
    /// Wakes the UI only for the first event it has not fetched yet, and keeps only the newest title: `cmd` sets the title for
    /// every single command, so a loop would otherwise cause thousands of wake-ups and an endless list.
    fn event(&self, e: TermEvent) {
        let first = { let mut q = self.events.lock(); let first = q.is_empty(); if matches!(e, TermEvent::Title(_)) { q.retain(|x| !matches!(x, TermEvent::Title(_))); } q.push(e); first };
        if first { self.waker.wake(); }
    }
}
/// Receives the emulator's requests.
#[derive(Clone)]
pub struct Proxy(Arc<Shared>);
impl EventListener for Proxy {
    fn send_event(&self, e: VtEvent) {
        let s = &self.0; let reply = |t: String| { let _ = s.ctl.send(Ctl::Write(t.into_bytes())); };
        match e {
            // answers to queries; ConPTY asks for the cursor position at start and shows nothing until it is answered
            VtEvent::PtyWrite(t) => reply(t),
            VtEvent::ColorRequest(i, f) => { let c = s.palette.lock().color(i); reply(f(Rgb { r: c[0], g: c[1], b: c[2] })) }
            VtEvent::TextAreaSizeRequest(f) => { let (c, r) = *s.size.lock(); reply(f(WindowSize { num_cols: c, num_lines: r, cell_width: 8, cell_height: 19 })) }
            VtEvent::Title(t) => s.event(TermEvent::Title(t)),
            VtEvent::Bell => s.event(TermEvent::Bell),
            VtEvent::ClipboardStore(_, t) => s.event(TermEvent::Clipboard(t)),
            _ => {}
        }
    }
}

/// See the module text. Dropping it ends the program and everything it started.
pub struct Terminal { term: Arc<FairMutex<Term<Proxy>>>, s: Arc<Shared> }
impl Terminal {
    /// Returns at once; the program starts in the background. A failure is shown as text on the screen.
    pub fn spawn(o: SpawnOpts, waker: Waker) -> Self {
        let (cols, rows) = (o.cols.max(2), o.rows.max(2));
        let (ctl, rx) = mpsc::channel();
        let s = Arc::new(Shared { ctl, events: Mutex::default(), palette: Mutex::default(), size: Mutex::new((cols, rows)), dirty: AtomicBool::new(true), rev: AtomicU64::new(1), pid: AtomicU32::new(0), running: AtomicBool::new(true), killed: AtomicBool::new(false), waker });
        // same word separators as xterm.js for double clicks
        let cfg = Config { scrolling_history: SCROLLBACK, semantic_escape_chars: " ()[]{}',\"`\t".into(), ..Default::default() };
        let term = Arc::new(FairMutex::new(Term::new(cfg, &Size(cols, rows), Proxy(s.clone()))));
        let (t2, s2) = (term.clone(), s.clone());
        std::thread::Builder::new().name("term".into()).spawn(move || if let Err(e) = run(o, &t2, &s2, rx) {
            feed_now(&t2, format!("\x1b[31m{e}\x1b[0m").as_bytes()); finish(&t2, &s2, -1);
        }).expect("thread");
        Terminal { term, s }
    }
    /// A screen without a program (tests, previews). Feed it with [`Self::feed`].
    pub fn detached(cols: u16, rows: u16) -> Self {
        let (ctl, _) = mpsc::channel();
        let s = Arc::new(Shared { ctl, events: Mutex::default(), palette: Mutex::default(), size: Mutex::new((cols, rows)), dirty: AtomicBool::new(true), rev: AtomicU64::new(1), pid: AtomicU32::new(0), running: AtomicBool::new(true), killed: AtomicBool::new(false), waker: Waker::none() });
        Terminal { term: Arc::new(FairMutex::new(Term::new(Config { scrolling_history: SCROLLBACK, ..Default::default() }, &Size(cols, rows), Proxy(s.clone())))), s }
    }
    /// Puts output on the screen as if the program had printed it.
    pub fn feed(&self, b: &[u8]) { feed_now(&self.term, b); self.s.touch(); }

    /// Raw input for the program.
    pub fn write(&self, b: impl Into<Vec<u8>>) { let b = b.into(); if !b.is_empty() && self.is_running() { let _ = self.s.ctl.send(Ctl::Write(b)); } }
    /// Pastes text. `force_brackets`: bracketed paste even if the program did not ask for it (Claude Code tabs, as in the
    /// old app: older ConPTY versions do not tell us). Without brackets line ends become Enter, as in every terminal.
    pub fn paste(&self, text: &str, submit: bool, force_brackets: bool) {
        let br = force_brackets || self.lock().mode().contains(alacritty_terminal::term::TermMode::BRACKETED_PASTE);
        let t = text.replace("\r\n", "\n");
        let mut b = if br { format!("\x1b[200~{}\x1b[201~", t.replace("\x1b[201~", "")) } else { t.replace('\n', "\r") }.into_bytes();
        if submit { b.push(b'\r'); }
        self.write(b);
    }
    /// New size in cells: the screen follows at once, the program after [`RESIZE_DELAY`].
    pub fn resize(&self, cols: u16, rows: u16) {
        let (cols, rows) = (cols.max(2), rows.max(2));
        { let mut z = self.s.size.lock(); if *z == (cols, rows) { return; } *z = (cols, rows); }
        self.term.lock().resize(Size(cols, rows)); self.s.rev.fetch_add(1, SeqCst); self.s.dirty.store(true, SeqCst);
        let _ = self.s.ctl.send(Ctl::Resize(cols, rows));
    }
    pub fn size(&self) -> (u16, u16) { *self.s.size.lock() }
    pub fn set_palette(&self, p: Palette) { *self.s.palette.lock() = p; }
    pub fn palette(&self) -> Palette { *self.s.palette.lock() }
    /// The screen. Hold it only briefly.
    pub fn lock(&self) -> FairMutexGuard<'_, Term<Proxy>> { self.term.lock() }
    /// Grows with every output.
    pub fn revision(&self) -> u64 { self.s.rev.load(SeqCst) }
    /// Was there output since the last call? Until this is called, further output does not wake the UI again.
    pub fn take_dirty(&self) -> bool { self.s.dirty.swap(false, SeqCst) }
    pub fn poll(&self) -> Vec<TermEvent> { std::mem::take(&mut *self.s.events.lock()) }
    /// The process id is known, input reaches the program.
    pub fn is_started(&self) -> bool { self.s.pid.load(SeqCst) != 0 }
    /// A program other than a shell runs in this terminal. Text with Enter may only be sent to Claude Code while this is true:
    /// a shell would run its lines as commands.
    pub fn program_runs(&self) -> bool {
        const SHELLS: [&str; 12] = ["cmd", "powershell", "pwsh", "wsl", "conhost", "sh", "bash", "dash", "zsh", "fish", "ksh", "sudo"];
        self.is_running() && rc_core::proc::children(self.s.pid.load(SeqCst)).iter().any(|n| !SHELLS.contains(&n.as_str()))
    }
    pub fn is_running(&self) -> bool { self.s.running.load(SeqCst) }
    pub fn pid(&self) -> Option<u32> { Some(self.s.pid.load(SeqCst)).filter(|p| *p != 0) }
    /// Ends the whole process tree.
    pub fn kill(&self) { if !self.s.killed.swap(true, SeqCst) { let p = self.s.pid.load(SeqCst); if p != 0 && self.is_running() { kill_tree(p); } let _ = self.s.ctl.send(Ctl::Kill); } }
    /// The visible screen as text (tests, logs).
    pub fn text(&self) -> String {
        let t = self.lock(); let g = t.grid(); let off = g.display_offset() as i32; let mut out = String::new();
        for l in 0..g.screen_lines() as i32 { let row = &g[alacritty_terminal::index::Line(l - off)]; let s: String = row[..].iter().filter(|c| !c.flags.intersects(alacritty_terminal::term::cell::Flags::WIDE_CHAR_SPACER)).map(|c| c.c).collect(); out += s.trim_end(); out.push('\n'); }
        out
    }
}
impl Drop for Terminal { fn drop(&mut self) { self.kill(); } }

fn feed_now(term: &FairMutex<Term<Proxy>>, b: &[u8]) { let mut p: Processor<StdSyncHandler> = Processor::new(); p.advance(&mut *term.lock(), b); }
fn finish(term: &FairMutex<Term<Proxy>>, s: &Shared, code: i32) {
    if !s.running.swap(false, SeqCst) { return; }
    feed_now(term, b"\r\n\x1b[90m[session ended]\x1b[0m\r\n"); s.touch(); s.event(TermEvent::Exit(code));
}
/// Ends a process tree without waiting for it (also from a program that is about to quit).
pub(crate) fn kill_tree(pid: u32) {
    let c = if cfg!(windows) { let mut c = std::process::Command::new("taskkill"); c.args(["/pid", &pid.to_string(), "/T", "/F"]); c } else { let mut c = std::process::Command::new("kill"); c.args(["-9", "--", &format!("-{pid}")]); c };
    let mut c = rc_core::proc::quiet(c); c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    if let Ok(mut ch) = c.spawn() { std::thread::spawn(move || { let _ = ch.wait(); }); }
}

fn run(o: SpawnOpts, term: &Arc<FairMutex<Term<Proxy>>>, s: &Arc<Shared>, rx: mpsc::Receiver<Ctl>) -> Result<(), String> {
    let size = |c, r| PtySize { cols: c, rows: r, pixel_width: 0, pixel_height: 0 };
    let e = |x: &dyn std::fmt::Display| format!("The terminal could not be started: {x}");
    let pair = portable_pty::native_pty_system().openpty(size(o.cols.max(2), o.rows.max(2))).map_err(|x| e(&x))?;
    let shell = || std::env::var_os(if cfg!(windows) { "COMSPEC" } else { "SHELL" }).filter(|v| !v.is_empty()).unwrap_or_else(|| if cfg!(windows) { "cmd.exe" } else { "/bin/bash" }.into());
    let mut c = CommandBuilder::new(o.program.clone().unwrap_or_else(shell));
    c.args(&o.args); c.cwd(if o.cwd.is_dir() { o.cwd.clone() } else { rc_core::paths::home() });
    if !cfg!(windows) && std::env::var_os("SHELL").is_none() { c.env("SHELL", "/bin/bash"); }
    c.env("TERM", "xterm-256color"); c.env("COLORTERM", "truecolor");
    for (k, v) in &o.env { c.env(k, v); }
    let mut child = pair.slave.spawn_command(c).map_err(|x| e(&x))?;
    let mut reader = pair.master.try_clone_reader().map_err(|x| e(&x))?;
    let mut writer = pair.master.take_writer().map_err(|x| e(&x))?;
    drop(pair.slave);
    s.pid.store(child.process_id().unwrap_or(0), SeqCst);
    if s.killed.load(SeqCst) { if let Some(p) = child.process_id() { kill_tree(p); } }
    s.waker.wake();
    let master: Arc<Mutex<Option<Box<dyn MasterPty + Send>>>> = Arc::new(Mutex::new(Some(pair.master)));

    let (dtx, drx) = mpsc::sync_channel::<Vec<u8>>(8);
    std::thread::spawn(move || { let mut b = vec![0u8; 65536]; loop { match reader.read(&mut b) { Ok(0) => break, Ok(n) => if dtx.send(b[..n].to_vec()).is_err() { break }, Err(x) if x.kind() == std::io::ErrorKind::Interrupted => {} Err(_) => break } } });
    let (done_tx, done_rx) = mpsc::channel::<()>();
    { let (term, s) = (term.clone(), s.clone()); std::thread::spawn(move || { parse(&drx, &term, &s); let _ = done_tx.send(()); }); }
    { let (term, s, master) = (term.clone(), s.clone(), master.clone()); std::thread::spawn(move || {
        let code = child.wait().map_or(-1, |x| x.exit_code() as i32);
        // Windows: the output only ends when the pseudo-console is closed. Elsewhere a background program may keep it open.
        if cfg!(windows) { drop(master.lock().take()); }
        let _ = done_rx.recv_timeout(Duration::from_millis(1500));
        finish(&term, &s, code); let _ = s.ctl.send(Ctl::Kill);
        drop(master.lock().take());
    }); }

    // control loop
    let mut pending: Option<((u16, u16), Instant)> = None; let mut cur = (o.cols.max(2), o.rows.max(2));
    loop {
        let m = match pending { Some((_, at)) => match rx.recv_timeout(at.saturating_duration_since(Instant::now())) { Ok(m) => Some(m), Err(mpsc::RecvTimeoutError::Timeout) => None, Err(_) => break }, None => match rx.recv() { Ok(m) => Some(m), Err(_) => break } };
        match m {
            Some(Ctl::Write(b)) => { let _ = writer.write_all(&b).and_then(|_| writer.flush()); }
            Some(Ctl::Resize(c, r)) => pending = Some(((c, r), Instant::now() + RESIZE_DELAY)),
            Some(Ctl::Kill) => break,
            None => if let Some((z, _)) = pending.take() && z != cur { cur = z; if let Some(m) = &*master.lock() { let _ = m.resize(size(z.0, z.1)); } },
        }
    }
    Ok(())
}
/// Feeds the emulator. Pieces of 16 kB keep each lock short; a synchronized update (`CSI ? 2026 h`) that is never closed is
/// shown after its timeout.
fn parse(rx: &mpsc::Receiver<Vec<u8>>, term: &FairMutex<Term<Proxy>>, s: &Shared) {
    let mut p: Processor<StdSyncHandler> = Processor::new();
    loop {
        let b = match p.sync_timeout().sync_timeout() {
            Some(at) => match rx.recv_timeout(at.saturating_duration_since(Instant::now())) { Ok(b) => b, Err(mpsc::RecvTimeoutError::Timeout) => { p.stop_sync(&mut *term.lock()); s.touch(); continue } Err(_) => return },
            None => match rx.recv() { Ok(b) => b, Err(_) => return },
        };
        for c in b.chunks(16384) { let mut t = term.lock(); p.advance(&mut *t, c); }
        if p.sync_bytes_count() < b.len() { s.touch(); }
    }
}
