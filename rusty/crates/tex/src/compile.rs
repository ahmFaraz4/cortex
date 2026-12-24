//! The compile pipeline (`compile()` in index.html): precompiled preamble, one pass, more passes only while the auxiliary
//! files change, Biber/BibTeX when needed, self-healing. Runs on the worker thread of a [`Compiler`]; nothing here blocks the UI.
use crate::{job::{clean, slash, strip_dir}, re, read_lossy, tex_command, Issue, Job, Kind};
use parking_lot::{Condvar, Mutex};
use rc_core::{fsio, jobs::Sender, proc::{Cmd, Killer, Output}, util, Jobs, Waker};
use std::{collections::{BTreeSet, HashMap, HashSet}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering}, Arc}, time::{Duration, Instant}};

/// Colour of the status pill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State { #[default] Idle, Run, Ok, Warn, Err }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status { pub state: State, pub text: String, /// tooltip ("" = none): the full reason when there is no PDF
    pub tip: String }
impl Status { pub fn new(state: State, text: impl Into<String>) -> Self { Status { state, text: text.into(), tip: String::new() } } }

#[derive(Clone, Debug)]
pub struct CompileRequest {
    pub job: Job, /// "pdflatex" | "xelatex" | "lualatex" (project setting, else the default of the app)
    pub engine: String, /// false: `latexmk` mode
    pub fast: bool, /// TeX bin folder from Settings
    pub texbin: String, /// search only the TeX folders the document needed before (`fastFiles`, default on)
    pub fast_files: bool, /// delete all build files first
    pub clean: bool }
impl CompileRequest {
    pub fn new(project: impl Into<PathBuf>, main: &str) -> Self { CompileRequest { job: Job::new(project, main), engine: "pdflatex".into(), fast: true, texbin: String::new(), fast_files: true, clean: false } }
    /// With the user's settings; `engine` is the project's own compiler, if it has one.
    pub fn with(project: impl Into<PathBuf>, main: &str, s: &rc_core::Settings, engine: Option<&str>) -> Self {
        CompileRequest { engine: engine_name(engine.unwrap_or(&s.engine)).into(), fast: !matches!(s.mode.as_str(), "latexmk" | "full"), texbin: s.texbin.clone(), fast_files: s.fast_files != Some(false), ..Self::new(project, main) }
    }
    pub fn clean(mut self) -> Self { self.clean = true; self }
}
/// Only known engines are ever started, whatever a `.cortex.json` says.
pub fn engine_name(e: &str) -> &'static str { match e { "xelatex" => "xelatex", "lualatex" => "lualatex", _ => "pdflatex" } }

/// A finished PDF. `data` is the whole file: show this, not the path, because the next pass overwrites the file.
#[derive(Clone, Debug)]
pub struct PdfReady { pub path: PathBuf, pub data: Arc<Vec<u8>> }
#[derive(Clone, Debug)]
pub struct CompileResult {
    pub job: Job, pub engine: String, pub status: Status, pub issues: Vec<Issue>, /// output of all programs and the TeX log (show the last 300000 characters)
    pub raw: String, pub pdf_ok: bool, /// duration in ms
    pub ms: f64, /// number of TeX passes (without the preamble)
    pub passes: usize, /// numbers for `\cite` keys
    pub cite_numbers: HashMap<String, u32>, /// another compile was requested meanwhile, but [`Compiler::set_typing`] is on: schedule it with the normal delay
    pub rerun: bool }
impl CompileResult {
    pub fn errors(&self) -> usize { self.issues.iter().filter(|i| i.kind == Kind::Error).count() }
    /// Without boxes.
    pub fn warnings(&self) -> usize { self.issues.iter().filter(|i| i.kind == Kind::Warning).count() }
}
#[derive(Clone, Debug)]
pub enum CompileEvent {
    /// progress and final text for the status pill
    Status(Status),
    /// after the first and every further pass
    Pdf(PdfReady),
    /// the raw output grew (only with [`Compiler::set_live_log`]); read it with [`Compiler::live_log`]
    Log,
    Done(Box<CompileResult>),
    /// stopped by [`Compiler::cancel`]
    Cancelled,
}

#[derive(Default)]
struct Queue { next: Option<(CompileRequest, Instant)>, running: bool, killer: Killer, quit: bool, reset: bool }
#[derive(Default)]
struct Shared { q: Mutex<Queue>, cv: Condvar, typing: AtomicBool, live: AtomicBool, raw: Mutex<String> }

/// One per open project. Dropping it kills a running compile.
pub struct Compiler { sh: Arc<Shared>, jobs: Jobs<CompileEvent> }
impl Compiler {
    pub fn new(waker: Waker) -> Self {
        let sh = Arc::new(Shared::default()); let jobs = Jobs::new(waker); let (s, tx) = (sh.clone(), jobs.sender());
        std::thread::Builder::new().name("compiler".into()).spawn(move || worker(&s, &tx)).expect("thread");
        Compiler { sh, jobs }
    }
    /// Starts a compile. During a run the request is remembered (the latest wins, never as a clean build), stops further
    /// passes of the running compile and starts 30 ms after it.
    pub fn compile(&mut self, mut r: CompileRequest) {
        let mut q = self.sh.q.lock(); let mut t = Instant::now();
        if q.running { r.clean = false; t += Duration::from_secs(3600); } else if let Some(o) = &q.next { r.clean |= o.0.clean; }
        q.next = Some((r, t)); self.sh.cv.notify_all();
    }
    /// Kills the running program and forgets requests (another project is opened, app closes).
    pub fn cancel(&mut self) { let mut q = self.sh.q.lock(); q.next = None; let k = q.killer.clone(); let run = q.running; drop(q); if run { std::thread::spawn(move || k.kill()); } }
    pub fn is_running(&self) -> bool { let q = self.sh.q.lock(); q.running || q.next.is_some() }
    pub fn poll(&mut self) -> Vec<CompileEvent> { self.jobs.poll() }
    /// Tell it whether auto-compile is on and the user is typing right now. Then a remembered request is not started but
    /// reported as `CompileResult::rerun`.
    pub fn set_typing(&self, on: bool) { self.sh.typing.store(on, Ordering::Relaxed); }
    /// Send `CompileEvent::Log` while the raw log is visible (at most 10 per second).
    pub fn set_live_log(&self, on: bool) { self.sh.live.store(on, Ordering::Relaxed); }
    /// Last 200000 bytes of the output of the running compile.
    pub fn live_log(&self) -> String { let r = self.sh.raw.lock(); let mut a = r.len().saturating_sub(200_000); while !r.is_char_boundary(a) { a += 1; } r[a..].into() }
    /// After the settings were saved: try the precompiled preamble again.
    pub fn settings_changed(&self) { self.sh.q.lock().reset = true; }
}
impl Drop for Compiler { fn drop(&mut self) { let mut q = self.sh.q.lock(); q.quit = true; q.next = None; q.killer.kill(); self.sh.cv.notify_all(); } }

fn worker(sh: &Shared, tx: &Sender<CompileEvent>) {
    let mut mem = Mem::default();
    loop {
        let (req, killer) = {
            let mut q = sh.q.lock();
            loop {
                if q.quit { return; }
                match &q.next { Some((_, t)) if *t <= Instant::now() => break, Some((_, t)) => { let t = *t; sh.cv.wait_until(&mut q, t); } None => sh.cv.wait(&mut q) }
            }
            let (r, _) = q.next.take().unwrap(); q.running = true; q.killer = Killer::default();
            if std::mem::take(&mut q.reset) { mem.fmt_fail = false; mem.fmt_bad.clear(); }
            (r, q.killer.clone())
        };
        if mem.job.as_ref() != Some(&req.job) { mem = Mem { job: Some(req.job.clone()), ..Mem::default() }; }
        sh.raw.lock().clear();
        let mut run = Run { sh, tx, killer: &killer, r: &req, build: req.job.build_dir(), cwd: req.job.cwd(), mem: &mut mem, fmt: false, passes: 0, bibs: vec![], notes: Instant::now(), no_start: false };
        let res = run.run();
        let mut q = sh.q.lock(); q.running = false; let killed = killer.is_killed();
        let mut rerun = false;
        if let Some(n) = &mut q.next { if sh.typing.load(Ordering::Relaxed) && !killed { rerun = true; q.next = None; } else { n.1 = Instant::now() + Duration::from_millis(30); } }
        drop(q);
        tx.send(match res { Ok(mut r) if !killed => { r.rerun = rerun; CompileEvent::Done(Box::new(r)) } _ => CompileEvent::Cancelled });
    }
}

/// What is remembered between two runs of the same document.
#[derive(Default)]
struct Mem { job: Option<Job>, fmt_fail: bool, fmt_bad: String, bcf_done: String, bibtex_done: String, dirs: BTreeSet<String>, state_loaded: bool, missing: HashMap<String, Instant>, last_fatal: bool, made: HashSet<PathBuf> }
struct Stop;
/// A file that the full database does not have either is looked for again after this time: a package may have been installed.
const AGAIN: Duration = Duration::from_secs(30);
type Res<T> = Result<T, Stop>;

struct Run<'a> { sh: &'a Shared, tx: &'a Sender<CompileEvent>, killer: &'a Killer, r: &'a CompileRequest, build: PathBuf, cwd: PathBuf, mem: &'a mut Mem, /// use the precompiled preamble
    fmt: bool, passes: usize, /// .bib files: path relative to the main document's folder, full path
    bibs: Vec<(String, PathBuf)>, notes: Instant, no_start: bool }

const FLAGS: [&str; 3] = ["-interaction=nonstopmode", "-file-line-error", "-synctex=1"];
/// Search paths of kpathsea that are limited to the known folders in the fast file lookup.
const KPSE: [&str; 11] = ["TEXFORMATS", "TEXINPUTS", "TFMFONTS", "T1FONTS", "AFMFONTS", "ENCFONTS", "TEXFONTMAPS", "VFFONTS", "TTFONTS", "OPENTYPEFONTS", "TEXPSHEADERS"];
const SEP: &str = if cfg!(windows) { ";" } else { ":" };

fn shown(c: &Cmd) -> String {
    let one = |s: &std::ffi::OsStr| { let s = s.to_string_lossy(); if s.contains([' ', '&']) { format!("\"{s}\"") } else { s.into_owned() } };
    std::iter::once(one(&c.program)).chain(c.args.iter().map(|a| one(a))).collect::<Vec<_>>().join(" ")
}
fn with_flag(flag: &str, p: &Path) -> std::ffi::OsString { let mut s = std::ffi::OsString::from(flag); s.push(slash(p)); s }
fn exists(p: &Path) -> bool { p.is_file() }
fn read_project(p: &Path) -> Option<String> { fsio::read_text(p).ok() }

impl Run<'_> {
    fn status(&self, text: &str) { if !self.killer.is_killed() { self.tx.send(CompileEvent::Status(Status::new(State::Run, text))); } }
    fn pending(&self) -> bool { self.sh.q.lock().next.is_some() }
    fn note(&mut self, s: &str) { self.sh.raw.lock().push_str(s); self.log_changed(true); }
    fn log_changed(&mut self, now: bool) {
        if self.sh.live.load(Ordering::Relaxed) && (now || self.notes.elapsed() > Duration::from_millis(100)) { self.notes = Instant::now(); self.tx.send(CompileEvent::Log); }
    }
    fn cmd(&self, program: &str) -> Cmd { tex_command(program, &self.r.texbin).cwd(&self.cwd).env("max_print_line", "1000") }
    /// Runs a program, its output goes to the raw log.
    fn exec(&mut self, c: &Cmd, remark: &str) -> Res<Output> {
        self.note(&format!("$ {}{remark}\n", shown(c)));
        let k = self.killer; let o = c.run_with(k, |s| { self.sh.raw.lock().push_str(s); self.log_changed(false); });
        if k.is_killed() { return Err(Stop); }
        if o.code == -1 { self.note(&format!("{}\n[cortex] {} could not be started.\n", o.out.trim(), c.program.to_string_lossy())); }
        if o.code == -2 { self.note("\n[cortex] Stopped: it took too long.\n"); }
        Ok(o)
    }
    fn file(&self, ext: &str) -> PathBuf { self.r.job.file(ext) }
    fn log(&self) -> String { read_lossy(&self.file(".log")) }

    fn run(&mut self) -> Res<CompileResult> {
        let t0 = Instant::now(); let job = self.r.job.clone();
        self.status("Compiling…");
        if self.r.clean { self.clean_build(); }
        if let Err(e) = self.dirs() {
            let msg = format!("The build folder could not be created: {e}"); let status = Status { tip: msg.clone(), ..Status::new(State::Err, "Compile failed") }; self.tx.send(CompileEvent::Status(status.clone()));
            return Ok(CompileResult { status, issues: vec![Issue { kind: Kind::Error, file: None, line: None, msg: msg.clone(), ctx: String::new() }], raw: msg, pdf_ok: false, ms: 0.0, passes: 0, cite_numbers: HashMap::new(), rerun: false, engine: self.r.engine.clone(), job });
        }
        self.load_state();
        if self.r.fast { self.fast()?; } else { self.latexmk()?; }
        let log = self.log(); let raw = self.sh.raw.lock().clone();
        let issues = crate::parse_log(&job, &log, &raw);
        let ms = t0.elapsed().as_secs_f64() * 1e3; let sec = format!("{:.1}", ms / 1e3);
        let pdf_ok = exists(&job.pdf()); self.mem.last_fatal = !pdf_ok || crate::is_fatal(&log);
        let mut res = CompileResult { status: Status::default(), issues, raw: format!("{raw}\n\n===== {}.log =====\n{log}", job.name()), pdf_ok, ms, passes: self.passes, cite_numbers: HashMap::new(), rerun: false, engine: self.r.engine.clone(), job };
        let (ne, nw) = (res.errors(), res.warnings()); let s = |n: usize| if n > 1 { "s" } else { "" };
        res.status = if !pdf_ok {
            let mut why = crate::first_error(&log); if why.is_empty() { why = re!(r"(?m)^! ?(.*)$").captures(&raw).map_or(String::new(), |c| c[1].trim().into()); }
            Status { tip: why.clone(), ..Status::new(State::Err, if why.is_empty() { "No PDF produced".into() } else { format!("No PDF — {why}") }) }
        } else if ne > 0 { Status::new(State::Err, format!("{ne} error{} · {sec} s", s(ne))) }
        else if nw > 0 { Status::new(State::Warn, format!("Compiled · {sec} s · {nw} warning{}", s(nw))) }
        else { Status::new(State::Ok, format!("Compiled in {sec} s")) };
        if self.killer.is_killed() { return Err(Stop); }
        self.tx.send(CompileEvent::Status(res.status.clone()));
        res.cite_numbers = crate::cite_numbers(&res.job, &read_project(&res.job.project.join(&res.job.main)).unwrap_or_default());
        Ok(res)
    }
    fn latexmk(&mut self) -> Res<()> {
        let fl = match self.r.engine.as_str() { "xelatex" => "-xelatex", "lualatex" => "-lualatex", _ => "-pdf" };
        let here = format!("{}{SEP}", slash(&self.cwd));
        let c = self.cmd("latexmk").args([fl, "-f"]).args(FLAGS).arg(with_flag("-outdir=", &self.build)).arg(self.r.job.main_base()).env("BIBINPUTS", &here).env("BSTINPUTS", &here);
        self.passes = 1; self.no_start = self.exec(&c, "")?.code == -1; self.show_pdf(); Ok(())
    }
    fn fast(&mut self) -> Res<()> {
        self.fmt = self.prepare_format()?;
        self.status("Compiling…");
        let mut h0 = self.aux_hash(); let mut log = self.pass()?;
        // TeX refuses a format of another version, sometimes without writing a log at all
        if self.fmt && !self.no_start && (log.is_empty() || re!(r"(?i)can't find the format file|Fatal format file error|I can't find the format|format file.*(made by different|wrong)|memory dump file").is_match(&(log.clone() + &self.sh.raw.lock()))) {
            self.mem.fmt_fail = true; self.fmt = false; self.note("\n[cortex] Format file not usable — falling back.\n"); h0 = self.aux_hash(); log = self.pass()?;
        }
        let mut good = self.good(&log);
        // Self-healing: a poisoned .toc/.aux (written while a command was half-typed) breaks every later run.
        if !good && !self.no_start {
            let bad = re!(r"(?m)^((?:[A-Za-z]:)?[^:\n]+\.(toc|aux|lof|lot|lol|out|nav|snm|bbl)):\d+:").captures(&log).map(|c| (c[1].to_string(), c[2].to_string()));
            if bad.is_some() || !self.mem.last_fatal {
                let place = bad.as_ref().map_or(String::new(), |b| format!(" (the error is inside {})", util::base_name(&b.0)));
                self.note(&format!("\n[cortex] No PDF — removing the intermediate files{place} and trying once more.\n"));
                self.clean_aux(bad.is_some_and(|b| b.1 == "bbl"));
                h0 = self.aux_hash(); log = self.pass()?; good = self.good(&log);
            }
        }
        self.show_pdf();                                                                    // the first proof is visible right away
        // the bibliography sources: editing an entry changes neither .bcf nor .aux, so their contents count too
        let mut bib = Fnv::new(); for (n, p) in &self.bibs { bib.add(n.as_bytes()); bib.add(&fsio::read(p).unwrap_or_default()); } let bib = bib.hex();
        for _ in 0..4 {
            if self.pending() || !good { break; }
            let bcf = read_lossy(&self.file(".bcf")); let bcf_h = if bcf.is_empty() { String::new() } else { fnv(&[bcf.as_bytes(), bib.as_bytes()]) };
            let biber = bcf.trim_end().ends_with("</bcf:controlfile>") && (bcf_h != self.mem.bcf_done || !exists(&self.file(".bbl")) || log.contains("Please (re)run Biber"));
            let mut bibtex_h = String::new();
            if bcf.is_empty() { let aux = self.all_aux(); if aux.contains("\\bibdata{") {
                bibtex_h = fnv(&[re!(r"\\(citation|bibdata|bibstyle)\{[^}]*\}").find_iter(&aux).map(|m| m.as_str()).collect::<Vec<_>>().join(",").as_bytes(), bib.as_bytes()]);
            } }
            let bibtex = !bibtex_h.is_empty() && bibtex_h != self.mem.bibtex_done;
            if !biber && !bibtex && self.aux_hash() == h0 { break; }
            if biber || bibtex { self.copy_bibs(&bcf); }
            if biber {
                // it runs inside the build folder on copies of the .bib files: Biber cannot handle folders with special characters
                self.status("Bibliography (biber)…"); let c = self.cmd("biber").arg(self.r.job.name()).cwd(&self.build);
                self.note("\n"); let ok = self.exec(&c, "")?.ok(); self.mem.bcf_done = bcf_h; self.save_state(ok, true);
            }
            if bibtex {
                self.status("Bibliography (bibtex)…"); let here = format!("{}{SEP}", slash(&self.cwd));
                let c = self.cmd("bibtex").arg(self.r.job.name()).cwd(&self.build).env("BIBINPUTS", &here).env("BSTINPUTS", &here);
                self.note("\n"); let ok = self.exec(&c, "")?.ok(); self.mem.bibtex_done = bibtex_h; self.save_state(true, ok);
            }
            if self.pending() { break; }
            self.status("Updating references…");
            h0 = self.aux_hash(); log = self.pass()?; good = self.good(&log); self.show_pdf();
        }
        Ok(())
    }
    fn good(&self, log: &str) -> bool { exists(&self.r.job.pdf()) && !crate::is_fatal(log) }
    fn show_pdf(&self) {
        let path = self.r.job.pdf(); if self.killer.is_killed() { return; }
        if let Ok(d) = std::fs::read(&path) && d.starts_with(b"%PDF") { self.tx.send(CompileEvent::Pdf(PdfReady { path, data: Arc::new(d) })); }
    }

    /// One TeX run; returns its log.
    fn pass(&mut self) -> Res<String> {
        let kpse = self.r.engine == "pdflatex" && self.r.fast_files;
        // an environment variable holds at most 32767 characters on Windows
        let list = self.mem.dirs.iter().cloned().collect::<Vec<_>>().join(SEP);
        let mut fast = kpse && !list.is_empty() && !(cfg!(windows) && list.len() > 30000);
        loop {
            self.passes += 1;
            let _ = std::fs::remove_file(self.file(".log"));                                  // never read the log of an older run
            let mut c = self.cmd(&self.r.engine);
            if self.fmt { c = c.arg("-progname=pdflatex").arg(with_flag("-fmt=", &self.build.join("cortex-fmt"))); }
            if !fast { c = c.arg("-recorder"); }
            c = c.args(FLAGS).arg(with_flag("-output-directory=", &self.build)).arg(self.r.job.main_base());
            // TeX Live reads its file database (5–6 MB) on every start, about 0.65 s on Windows. We know the folders of the last run.
            if fast { c = c.env("CORTEXDIRS", &list).env("TEXMFDBS", "{}"); for v in KPSE { c = c.env(v, format!(".{SEP}$CORTEXDIRS")); } }
            let o = self.exec(&c, if fast { "   [fast file lookup]" } else { "" })?;
            self.no_start = o.code == -1;
            let log = self.log();
            let names: Vec<String> = re!(r"! LaTeX Error: File `([^']+)' not found|: LaTeX Error: File `([^']+)' not found|I can't find file `([^']+)'|Metric \(TFM\) file[^\n]*?([\w-]+)[^\n]*not found|cannot open (?:Type 1 font|encoding) file[^\n]*?([\w.-]+)|font map file ([\w.-]+) not found|kpathsea: Running (mktex\w+)")
                .captures_iter(&format!("{log}\n{}", o.out)).map(|m| m.iter().skip(1).flatten().next().map_or("?".to_string(), |x| x.as_str().into())).collect();
            if fast {
                if let Some(n) = names.iter().find(|n| self.mem.missing.get(*n).is_none_or(|t| t.elapsed() > AGAIN)) {
                    self.note(&format!("\n[cortex] “{n}” is not in the fast file list — running once with the full TeX database.\n"));
                    fast = false; continue;
                }
            } else if kpse {
                self.learn();
                let now = Instant::now(); self.mem.missing.extend(names.into_iter().map(|n| (n, now)));   // missing in the full database too: a real error
            }
            return Ok(log);
        }
    }
    /// Remembers every TeX folder outside the project from the `-recorder` file list.
    fn learn(&mut self) {
        let fls = read_lossy(&self.file(".fls")); if fls.is_empty() { return; }
        let own = [rc_core::paths::norm(&self.r.job.project), slash(&self.build)];
        let mut dirs = self.mem.dirs.clone();                                                 // union: runs with and without format need different folders
        for l in fls.lines() {
            let Some(f) = l.strip_prefix("INPUT ") else { continue }; let f = f.replace('\\', "/");
            if !(f.starts_with('/') || f.as_bytes().get(1) == Some(&b':')) || own.iter().any(|d| strip_dir(&f, d).is_some()) { continue; }
            if let Some(i) = f.rfind('/').filter(|i| *i > 0) { dirs.insert(f[..i].into()); }
        }
        if dirs.is_empty() || dirs.len() > 400 || dirs == self.mem.dirs { return; }
        self.mem.dirs = dirs;
        let _ = std::fs::write(self.build.join(".cortex-kpse.json"), serde_json::json!({"v": 1, "dirs": self.mem.dirs}).to_string());
    }

    /* ---- build folder ---- */
    /// Creates the build folder and the project's subfolders in it (TeX needs them for `\include`), and finds the .bib files.
    fn dirs(&mut self) -> std::io::Result<()> {
        if !self.build.is_dir() { self.mem.made.clear(); std::fs::create_dir_all(&self.build)?; }
        let mut found = vec![]; walk(&self.cwd, "", 0, &mut |rel, dir| found.push((rel.to_string(), dir)));
        for (rel, dir) in found {
            if dir { let p = self.build.join(&rel); if self.mem.made.insert(p.clone()) { let _ = std::fs::create_dir_all(p); } }
            else if util::ext_of(&rel) == "bib" { self.bibs.push((rel.clone(), self.cwd.join(&rel))); }
        }
        // a main document in a subfolder may use .bib files next to it
        if !self.r.job.main_dir().is_empty() { let root = &self.r.job.project; walk(root, "", 0, &mut |rel, dir| if !dir && util::ext_of(rel) == "bib" { let p = root.join(rel); if !p.starts_with(&self.cwd) { self.bibs.push((format!("../{rel}"), p)); } }); }
        Ok(())
    }
    /// Copies the bibliography files into the build folder, where Biber and BibTeX run. Files with special names or outside
    /// the document's folder get a plain name, which is put into the `.bcf`.
    fn copy_bibs(&self, bcf: &str) {
        let put = |from: &Path, to: &Path| { if let Ok(d) = fsio::read(from) && std::fs::read(to).ok().as_ref() != Some(&d) { if let Some(p) = to.parent() { let _ = std::fs::create_dir_all(p); } let _ = std::fs::write(to, d); } };
        for (rel, p) in &self.bibs { if !rel.starts_with("../") { put(p, &self.build.join(rel)); } }
        if let Ok(r) = std::fs::read_dir(&self.cwd) { for e in r.flatten() { let n = e.file_name().to_string_lossy().into_owned(); if util::ext_of(&n) == "bst" { put(&e.path(), &self.build.join(n)); } } }
        let mut n = 0;
        let new = re!(r#"(<bcf:datasource\b[^>]*>)([^<]+)(</bcf:datasource>)"#).replace_all(bcf, |c: &regex::Captures| {
            let f = c[2].replace("&amp;", "&"); let p = self.cwd.join(&f);
            if c[1].contains("type=\"remote\"") || f.is_ascii() && !f.contains(' ') && Path::new(&f).is_relative() && !clean(&f).starts_with("..") || !p.is_file() { return c[0].to_string(); }
            n += 1; let name = format!("cortex-bib-{n}.bib"); put(&p, &self.build.join(&name)); format!("{}{name}{}", &c[1], &c[3])
        });
        if n > 0 { let _ = std::fs::write(self.file(".bcf"), new.as_bytes()); }
        if !bcf.is_empty() { return; }
        // BibTeX does not search for `../x.bib` and splits names at spaces: the same trick in the .aux (the next pass rewrites it)
        let p = self.file(".aux"); let Ok(aux) = std::fs::read(&p) else { return }; let Ok(aux) = String::from_utf8(aux) else { return };
        let mut n = 0;
        let new = re!(r"\\bibdata\{([^}]*)\}").replace_all(&aux, |c: &regex::Captures| format!("\\bibdata{{{}}}", c[1].split(',').map(|f| {
            let f = f.trim().trim_matches('"'); let from = self.cwd.join(if f.ends_with(".bib") { f.to_string() } else { format!("{f}.bib") });
            if f.is_ascii() && !f.contains(' ') && !clean(f).starts_with("..") || !from.is_file() { return f.to_string(); }
            n += 1; put(&from, &self.build.join(format!("cortex-bib-{n}.bib"))); format!("cortex-bib-{n}")
        }).collect::<Vec<_>>().join(",")));
        if n > 0 { let _ = std::fs::write(p, new.as_bytes()); }
    }
    /// Deletes everything that was built. The folder belongs to rustyCortex alone, so nothing of the user can be in it.
    fn clean_build(&mut self) {
        let job = self.mem.job.take(); *self.mem = Mem { job, ..Mem::default() };
        if !self.build.starts_with(rc_core::paths::data().join("build")) { return; }
        fn rm(d: &Path) { if let Ok(r) = std::fs::read_dir(d) { for e in r.flatten() { if e.file_type().is_ok_and(|t| t.is_dir()) { rm(&e.path()); } else { let _ = std::fs::remove_file(e.path()); } } } let _ = std::fs::remove_dir(d); }
        rm(&self.build);                                                                      // file by file: one that is still open does not stop the rest
    }
    /// Removes LaTeX's intermediate files.
    fn clean_aux(&mut self, bbl: bool) {
        fn rm(d: &Path, bbl: bool) { if let Ok(r) = std::fs::read_dir(d) { for e in r.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if e.file_type().is_ok_and(|t| t.is_dir()) { rm(&e.path(), bbl); }
            else if [".aux", ".toc", ".lof", ".lot", ".lol", ".out", ".nav", ".snm", ".bcf", ".run.xml", ".fls"].iter().any(|x| n.ends_with(x)) || bbl && n.ends_with(".bbl") { let _ = std::fs::remove_file(e.path()); }
        } } }
        rm(&self.build, bbl);
        if bbl { self.mem.bcf_done.clear(); self.mem.bibtex_done.clear(); }
    }
    /// The main `.aux` and those of `\include`d files.
    fn all_aux(&self) -> String {
        let mut s = read_lossy(&self.file(".aux"));
        for f in re!(r"\\@input\{([^}]+\.aux)\}").captures_iter(&s.clone()) { s += &read_lossy(&self.build.join(f[1].trim_matches('"'))); }
        s
    }
    fn aux_hash(&self) -> String {
        let mut h = Fnv::new(); h.add(self.all_aux().as_bytes());
        for e in [".toc", ".lof", ".lot", ".out", ".nav", ".snm", ".bbl"] { h.add(e.as_bytes()); h.add(&std::fs::read(self.file(e)).unwrap_or_default()); }
        h.hex()
    }
    /// TeX folders and the state of the bibliography survive a restart, so the first compile of the day is a fast one too.
    fn load_state(&mut self) {
        if std::mem::replace(&mut self.mem.state_loaded, true) { return; }
        let get = |n: &str| serde_json::from_str::<serde_json::Value>(&read_lossy(&self.build.join(n))).unwrap_or_default();
        let k = get(".cortex-kpse.json"); if k["v"] == 1 && let Some(d) = k["dirs"].as_array() { self.mem.dirs = d.iter().filter_map(|x| x.as_str().map(Into::into)).collect(); }
        let s = get(".cortex-state.json"); let s = &s[self.r.job.name()]; let t = |k: &str| s[k].as_str().unwrap_or("").to_string();
        self.mem.bcf_done = t("bcf"); self.mem.bibtex_done = t("bibtex");
    }
    /// Only successful runs are kept on disk: after a restart a failed one is tried again.
    fn save_state(&self, bcf_ok: bool, bibtex_ok: bool) {
        let p = self.build.join(".cortex-state.json"); let mut v: serde_json::Value = serde_json::from_str(&read_lossy(&p)).unwrap_or_else(|_| serde_json::json!({}));
        if !v.is_object() { v = serde_json::json!({}); }
        v[self.r.job.name()] = serde_json::json!({"bcf": if bcf_ok { &self.mem.bcf_done } else { "" }, "bibtex": if bibtex_ok { &self.mem.bibtex_done } else { "" }});
        let _ = std::fs::write(p, v.to_string());
    }

    /* ---- precompiled preamble (mylatexformat), pdflatex only ---- */
    fn prepare_format(&mut self) -> Res<bool> {
        if self.r.engine != "pdflatex" || self.mem.fmt_fail { return Ok(false); }
        let Some(key) = self.format_key() else { return Ok(false) }; if key == self.mem.fmt_bad { return Ok(false); }
        if exists(&self.build.join("cortex-fmt.fmt")) {
            let k: serde_json::Value = serde_json::from_str(&read_lossy(&self.build.join(".cortex-fmtkey"))).unwrap_or_default();
            // every project file the preamble read, not only those named in the main document
            if k["key"] == key.as_str() && k["files"].as_object().is_some_and(|f| f.iter().all(|(p, h)| *h == file_hash(Path::new(p)).as_str())) { return Ok(true); }
        }
        self.build_format(&key)
    }
    fn format_key(&self) -> Option<String> {
        let job = &self.r.job; let txt = crate::strip_comments(&read_project(&job.project.join(&job.main))?);
        let pre = &txt[..re!(r"\\csname endofdump\\endcsname|\\endofdump|\\begin\{document\}").find(&txt)?.start()];
        let mut h = Fnv::new(); h.add(pre.as_bytes());
        for c in re!(r"\\(?:input|include)\{([^}]+)\}").captures_iter(pre) { let f = if c[1].ends_with(".tex") { c[1].to_string() } else { format!("{}.tex", &c[1]) }; h.add(read_project(&self.cwd.join(f)).unwrap_or_default().as_bytes()); }
        for d in [&self.cwd, &job.project] {                                                  // a new local package may hide one of TeX
            let mut l: Vec<(String, PathBuf)> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).filter(|e| matches!(util::ext_of(&e.0).as_str(), "sty" | "cls")).collect();
            l.sort(); for (n, p) in l { h.add(n.as_bytes()); h.add(file_hash(&p).as_bytes()); }
        }
        h.add(format!("{}\0{}\0{}", self.r.engine, job.main, self.r.texbin).as_bytes()); Some(h.hex())
    }
    fn build_format(&mut self, key: &str) -> Res<bool> {
        self.status("Precompiling preamble…");
        let fmt = self.build.join("cortex-fmt.fmt"); let _ = std::fs::remove_file(&fmt); let _ = std::fs::remove_file(self.build.join("cortex-fmt.log"));
        let main = self.r.job.main_base(); let main = if main.contains(' ') { format!("\"{main}\"") } else { main.into() };
        let c = self.cmd("pdflatex").args(["-ini", "-recorder", "-interaction=nonstopmode"]).arg(with_flag("-output-directory=", &self.build)).args(["-jobname=cortex-fmt", "&pdflatex", "mylatexformat.ltx", &main]).timeout(Duration::from_secs(240));
        let r = self.exec(&c, "")?;
        let log = read_lossy(&self.build.join("cortex-fmt.log"));
        if !r.ok() || re!(r"(?m)^! ").is_match(&log) || !exists(&fmt) {
            let _ = std::fs::remove_file(&fmt);                                               // TeX writes a format with errors too: never use it
            if r.code == -1 { return Ok(false); }
            if re!(r"(?i)mylatexformat\.ltx' not found|can't find file `mylatexformat|I can't find file.*mylatexformat").is_match(&(log + &r.out)) { self.mem.fmt_fail = true; self.note("\n[cortex] \"mylatexformat\" is not installed — compiling without a precompiled preamble.\n"); }
            else { self.mem.fmt_bad = key.into(); self.note("\n[cortex] The preamble could not be precompiled — compiling normally. (Errors in the preamble show up in the log below.)\n"); }
            return Ok(false);
        }
        let own = rc_core::paths::norm(&self.r.job.project); let mut files = serde_json::Map::new();
        for l in read_lossy(&self.build.join("cortex-fmt.fls")).lines() {
            let Some(f) = l.strip_prefix("INPUT ") else { continue }; let f = f.replace('\\', "/");
            let absolute = f.starts_with('/') || f.as_bytes().get(1) == Some(&b':'); if absolute && strip_dir(&f, &own).is_none() { continue; }
            let p = if absolute { PathBuf::from(&f) } else { self.cwd.join(&f) };
            // the text behind \begin{document} may change, `key` covers the preamble
            if p == self.r.job.project.join(&self.r.job.main) || clean(&f) == clean(self.r.job.main_base()) { continue; }
            files.insert(slash(&p), file_hash(&p).into());
        }
        let _ = std::fs::write(self.build.join(".cortex-fmtkey"), serde_json::json!({"key": key, "files": files}).to_string());
        self.note(&format!("\n[cortex] Preamble precompiled in {:.1} s\n", r.ms / 1e3));
        Ok(true)
    }
}
/// Folders (true) and files (false) below `dir`, like the file tree: 7 levels, no dot files, no `build` at the top.
fn walk(dir: &Path, rel: &str, depth: usize, f: &mut dyn FnMut(&str, bool)) {
    let Ok(r) = std::fs::read_dir(dir) else { return };
    for e in r.flatten() {
        let n = e.file_name().to_string_lossy().into_owned(); if n.starts_with('.') || depth == 0 && n == "build" { continue; }
        let p = util::join_rel(rel, &n); let d = e.file_type().is_ok_and(|t| t.is_dir()); f(&p, d);
        if d && depth < 6 { walk(&e.path(), &p, depth + 1, f); }
    }
}
fn file_hash(p: &Path) -> String { fsio::read(p).map(|d| fnv(&[&d])).unwrap_or_default() }
struct Fnv(u64);
impl Fnv {
    fn new() -> Self { Fnv(0xcbf29ce484222325) }
    fn add(&mut self, b: &[u8]) { for x in b { self.0 = (self.0 ^ *x as u64).wrapping_mul(0x100000001b3); } self.0 = (self.0 ^ 0x1ff).wrapping_mul(0x100000001b3); }
    fn hex(&self) -> String { format!("{:x}", self.0) }
}
fn fnv(parts: &[&[u8]]) -> String { let mut h = Fnv::new(); for p in parts { h.add(p); } h.hex() }
