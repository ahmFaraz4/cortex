//! Text files of one project on disk: loading, safe saving and looking for changes made by other programs.
//!
//! All saves and checks of a project run one after another on one thread, so a read never overlaps a write (`diskLock`).
//! [`Files`] is the blocking part (for worker threads), [`ProjectFiles`] the handle for the UI thread.
use parking_lot::Mutex;
use rc_core::{fsio, jobs::Sender, Jobs, Waker};
use rc_text::{denormalize, normalize, Eol, Snapshot};
use std::{collections::HashMap, io, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc}, time::{Duration, Instant, SystemTime}};

/// How a file is written back. Files that are not UTF-8 are treated as Latin-1 and stay it (the old app destroyed their umlauts).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Enc { pub eol: Eol, pub latin1: bool }
pub fn decode(raw: &[u8]) -> (String, Enc) {
    let (t, latin1) = match std::str::from_utf8(raw) { Ok(t) => (t.to_string(), false), Err(_) => (raw.iter().map(|b| *b as char).collect(), true) };
    let (t, eol) = normalize(&t); (t, Enc { eol, latin1 })
}
pub fn encode(t: &str, e: Enc) -> Result<Vec<u8>, String> {
    let s = denormalize(t, e.eol); if !e.latin1 { return Ok(s.into_bytes()); }
    s.chars().map(|c| u8::try_from(c as u32).map_err(|_| format!("“{c}” does not exist in the Latin-1 encoding of this file"))).collect()
}

/// What we last read or wrote of a file.
struct Known { text: Arc<str>, mtime: Option<SystemTime>, /// when `mtime` was seen first
    at: Instant, /// the time stamp can tell a later change, see [`Files::unchanged`]; before that the file is read once more
    sure: bool, enc: Enc, /// written by us
    own: bool, /// found empty, already reported
    gone: bool }
#[derive(Clone, Debug)]
pub struct Loaded { /// LF line ends, without BOM
    pub text: Arc<str>, /// the text before another program changed the file while it was not open: its changes are marked
    pub before: Option<Arc<str>> }
#[derive(Clone, Debug)]
pub enum SaveResult { /// on disk now; `emptied`: another program had emptied the file (report once)
    Saved { emptied: bool }, /// nothing was written: the file has other text than `base`. Merge it, then save again
    DiskChanged(Arc<str>), Failed(String) }
enum Check { Same, Changed(Arc<str>), Emptied }

/// For tests: called right before the file is opened for writing (`false`) and between the last compare and the write (`true`).
#[doc(hidden)]
pub type Hook = Box<dyn FnMut(bool) + Send>;
struct Inner { hook: Mutex<Option<Hook>>, dir: PathBuf, known: Mutex<HashMap<String, Known>>, before: Mutex<HashMap<String, Arc<str>>> }
/// Blocking file access of one project. Cheap to clone.
#[derive(Clone)]
pub struct Files(Arc<Inner>);
fn mtime(p: &Path) -> Option<SystemTime> { std::fs::metadata(p).and_then(|m| m.modified()).ok() }

impl Files {
    pub fn new(dir: impl Into<PathBuf>) -> Self { Files(Arc::new(Inner { hook: Mutex::new(None), dir: dir.into(), known: Default::default(), before: Default::default() })) }
    #[doc(hidden)]
    pub fn test_hook(&self, h: Option<Hook>) { *self.0.hook.lock() = h; }
    fn hook(&self, held: bool) { if let Some(h) = &mut *self.0.hook.lock() { h(held); } }
    pub fn dir(&self) -> &Path { &self.0.dir }
    pub fn path(&self, rel: &str) -> PathBuf { self.0.dir.join(rel) }
    fn know(&self, rel: &str, text: &Arc<str>, enc: Enc, own: bool) { let m = mtime(&self.path(rel)); self.0.known.lock().insert(rel.into(), Known { text: text.clone(), mtime: m, at: Instant::now(), sure: false, enc, own, gone: false }); }
    /// Reads a file for the editor.
    pub fn load(&self, rel: &str) -> io::Result<Loaded> {
        let p = self.path(rel);
        fsio::in_turn(&p, || {
            let (t, enc) = decode(&fsio::read_raw(&p)?); let text: Arc<str> = t.into(); self.know(rel, &text, enc, false);
            Ok(Loaded { before: self.0.before.lock().remove(rel).filter(|b| **b != *text), text })
        })
    }
    /// The text on disk if it is not `same`. Another program may be in the middle of writing: wait until the file stays the
    /// same. A file that suddenly is empty is never taken over (`None`). Only inside `in_turn`.
    fn stable(p: &Path, same: impl Fn(&str) -> bool, base_empty: bool, gone: bool) -> io::Result<Option<(String, Enc)>> {
        let mut t = decode(&fsio::read_raw(p)?); if same(&t.0) { return Ok(Some(t)); }
        for k in 0..8 {
            std::thread::sleep(Duration::from_millis(if k == 0 { 60 } else { 120 }));
            let u = decode(&fsio::read_raw(p)?); let end = u == t && (!u.0.is_empty() || base_empty) || gone && u.0.is_empty() || same(&u.0); t = u; if end { break; }
        }
        Ok((!t.0.is_empty() || base_empty).then_some(t))
    }
    /// Read – compare – write, while nobody else in this app touches the file, and on Windows no other program either (see
    /// [`fsio::update_raw`], also for the small gap elsewhere). `base` is the text the editor's text started from. Text of
    /// another program is never overwritten; an emptied file gets the text back.
    pub fn save(&self, rel: &str, base: &str, text: &str) -> SaveResult {
        let p = self.path(rel);
        fsio::in_turn(&p, || {
            let (enc, own, gone) = self.0.known.lock().get(rel).map_or((Enc::default(), None, false), |k| (k.enc, k.own.then(|| k.text.clone()), k.gone));
            // a save that was queued behind another one still has the older base: then our own last text is what must be there
            let ours = |d: &str| d == text || d == own.as_deref().unwrap_or(base);
            for _ in 0..6 {
                let (mut enc, mut emptied, mut there) = (enc, false, true);
                match Self::stable(&p, ours, base.is_empty(), gone) {
                    Ok(Some((d, e))) => {
                        if !d.is_empty() || base.is_empty() { enc = e; }
                        if !ours(&d) { let d: Arc<str> = d.into(); self.know(rel, &d, e, false); return SaveResult::DiskChanged(d); }
                        if d == text { self.know(rel, &text.into(), enc, true); return SaveResult::Saved { emptied: false }; }
                    }
                    Ok(None) => emptied = !gone,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => there = false,                // deleted outside: the text comes back
                    Err(e) => return SaveResult::Failed(e.to_string()),
                }
                let data = match encode(text, enc) { Ok(d) => d, Err(e) => return SaveResult::Failed(e) };
                self.hook(false);
                // the last look and the write use one handle; if there is other content by now, start again
                let empty_ok = emptied || gone || base.is_empty();
                let w = if there { fsio::update_raw(&p, |raw| { let ok = if raw.is_empty() { empty_ok } else { let (d, e) = decode(raw); ours(&d) && e == enc }; if ok { self.hook(true); } ok.then_some(data) }) }
                    else { fsio::create_raw(&p, &data).map(|_| true) };
                match w {
                    Ok(true) => { self.know(rel, &text.into(), enc, true); return SaveResult::Saved { emptied }; }
                    Ok(false) => {}
                    Err(e) if e.kind() == if there { io::ErrorKind::NotFound } else { io::ErrorKind::AlreadyExists } => {}
                    Err(e) => return SaveResult::Failed(e.to_string()),
                }
            }
            SaveResult::Failed("another program keeps writing this file".into())
        })
    }
    /// Own change of a file that is not (only) edited in a buffer, e.g. updated references: `f` gets the text and returns the
    /// new one, `None` = leave it. Returns (old, new).
    pub fn edit(&self, rel: &str, f: impl FnOnce(&str) -> Option<String>) -> Result<Option<(Arc<str>, Arc<str>)>, String> {
        let p = self.path(rel);
        fsio::in_turn(&p, || {
            let mut f = Some(f); let mut err = None; let mut out = None;
            fsio::update_raw(&p, |raw| {
                let (t, enc) = decode(raw); let n = f.take()?(&t).filter(|n| *n != t)?;
                match encode(&n, enc) { Ok(d) => { out = Some((t, n, enc)); Some(d) } Err(e) => { err = Some(e); None } }
            }).map_err(|e| e.to_string())?;
            if let Some(e) = err { return Err(e); } let Some((t, n, enc)) = out else { return Ok(None) };
            // not `own`: a save that is already queued does not know this text and has to merge it first
            let n: Arc<str> = n.into(); self.know(rel, &n, enc, false); Ok(Some((t.into(), n)))
        })
    }
    /// True if the time stamp says that nobody wrote since we know the text. Two writes in one clock tick have the same stamp, and
    /// somebody can write between our read and our look at the stamp: it counts only once we have read the same text again
    /// at least 200 ms after we saw this stamp first ([`Files::same`]).
    fn unchanged(&self, rel: &str, m: Option<SystemTime>) -> bool { self.0.known.lock().get(rel).is_some_and(|k| k.mtime == m && k.sure) }
    /// The known text was read again; `m` is the stamp from before that.
    fn same(&self, rel: &str, m: Option<SystemTime>, t: Instant) { if let Some(k) = self.0.known.lock().get_mut(rel) { if k.mtime == m { k.sure = t.duration_since(k.at) > Duration::from_millis(200); } else { k.mtime = m; k.at = t; k.sure = false; } k.gone = false; } }
    /// Looks at one open file; reads it only if its time stamp is new or `force` is set.
    fn check(&self, rel: &str, force: bool) -> Check {
        let p = self.path(rel); if mtime(&p).is_none_or(|m| !force && self.unchanged(rel, Some(m))) { return Check::Same; }
        fsio::in_turn(&p, || {
            let Some((text, gone)) = self.0.known.lock().get(rel).map(|k| (k.text.clone(), k.gone)) else { return Check::Same };
            let (m, t) = (mtime(&p), Instant::now()); let first = std::cell::Cell::new(true);
            match Self::stable(&p, |d| { let s = *d == *text; if !s { first.set(false); } s }, text.is_empty(), gone) {
                Ok(Some((d, _))) if *d == *text => { if first.get() { self.same(rel, m, t); } Check::Same }   // changed and changed back while we looked: next time
                Ok(Some((d, e))) => { let d: Arc<str> = d.into(); self.know(rel, &d, e, false); Check::Changed(d) }
                Ok(None) => { if let Some(k) = self.0.known.lock().get_mut(rel) { k.sure = gone && k.mtime == m && t.duration_since(k.at) > Duration::from_millis(200); if k.mtime != m { k.mtime = m; k.at = t; } k.gone = true; } if gone { Check::Same } else { Check::Emptied } }
                Err(_) => Check::Same,
            }
        })
    }
    /// Looks at a file that is not open; remembers its old text for the marks. True if another program changed it.
    fn check_other(&self, rel: &str) -> bool {
        let p = self.path(rel); if mtime(&p).is_none_or(|m| self.unchanged(rel, Some(m))) { return false; }
        fsio::in_turn(&p, || {
            let (m, at) = (mtime(&p), Instant::now()); let Ok(raw) = fsio::read_raw(&p) else { return false }; let (t, enc) = decode(&raw);
            let old = self.0.known.lock().get(rel).map(|k| k.text.clone()); if old.as_deref() == Some(&*t) { self.same(rel, m, at); return false; }
            if t.is_empty() && old.as_ref().is_some_and(|o| !o.is_empty()) { return false; }      // being written right now: next time
            self.know(rel, &t.as_str().into(), enc, false);
            match old { Some(o) => { self.0.before.lock().entry(rel.into()).or_insert(o); true } _ => false }
        })
    }
    /// A file or folder of the project was moved by us.
    pub(crate) fn moved(&self, from: &str, to: &str) {
        fn mv<V>(m: &mut HashMap<String, V>, from: &str, to: &str) { let k: Vec<String> = m.keys().filter(|k| crate::under(k, from)).cloned().collect(); for k in k { let v = m.remove(&k).unwrap(); m.insert(format!("{to}{}", &k[from.len()..]), v); } }
        mv(&mut self.0.known.lock(), from, to); mv(&mut self.0.before.lock(), from, to);
    }
    pub(crate) fn removed(&self, rel: &str) { self.0.known.lock().retain(|k, _| !crate::under(k, rel)); self.0.before.lock().retain(|k, _| !crate::under(k, rel)); }
}

#[derive(Debug)]
pub enum FileEvent {
    Loaded { rel: String, result: Result<Loaded, String> },
    Saved { rel: String, text: Snapshot },
    /// other text on disk than expected: merge it (nothing was written)
    Changed { rel: String, disk: Arc<str>, /// answer to a save
        saving: bool },
    Failed { rel: String, message: String },
    /// emptied by another program; the text in the editor stays
    Emptied { rel: String },
    /// another program changed a file that is not open
    OtherChanged { rel: String },
}
enum Msg { Save { rel: String, base: Snapshot, text: Snapshot }, Open(Vec<String>), Others(Vec<String>), Check }
/// Handle for the UI thread; nothing blocks. [`crate::Docs`] uses it, the app normally does not need it directly.
pub struct ProjectFiles { files: Files, tx: mpsc::Sender<Msg>, jobs: Jobs<FileEvent>, active: Arc<AtomicBool> }
impl ProjectFiles {
    pub fn new(dir: impl Into<PathBuf>, waker: Waker) -> Self {
        let files = Files::new(dir); let jobs = Jobs::new(waker); let (tx, rx) = mpsc::channel(); let active = Arc::new(AtomicBool::new(true));
        let (f, s, a) = (files.clone(), jobs.sender(), active.clone());
        std::thread::Builder::new().name("project files".into()).spawn(move || run(&f, &rx, &s, &a)).expect("thread");
        ProjectFiles { files, tx, jobs, active }
    }
    pub fn files(&self) -> &Files { &self.files }
    pub fn load(&self, rel: &str) { let (f, rel) = (self.files.clone(), rel.to_string()); self.jobs.spawn(move || FileEvent::Loaded { result: f.load(&rel).map_err(|e| e.to_string()), rel }); }
    pub fn save(&self, rel: &str, base: Snapshot, text: Snapshot) { let _ = self.tx.send(Msg::Save { rel: rel.into(), base, text }); }
    /// Files looked at every second / every three seconds.
    pub fn set_open(&self, rels: Vec<String>) { let _ = self.tx.send(Msg::Open(rels)); }
    pub fn set_others(&self, rels: Vec<String>) { let _ = self.tx.send(Msg::Others(rels)); }
    /// Off while the window is hidden, the editor is locked, Overleaf syncs or the user is typing.
    pub fn set_active(&self, on: bool) { self.active.store(on, Ordering::Relaxed); }
    /// Looks at all open files now (window got the focus).
    pub fn check_now(&self) { let _ = self.tx.send(Msg::Check); }
    pub fn poll(&self) -> Vec<FileEvent> { self.jobs.poll() }
}
/// Ends (after the queued saves) when the handle is dropped.
fn run(f: &Files, rx: &mpsc::Receiver<Msg>, tx: &Sender<FileEvent>, active: &AtomicBool) {
    let (mut open, mut others): (Vec<String>, Vec<String>) = (vec![], vec![]); let mut next = Instant::now() + TICK; let mut n = 0u32;
    let look = |rel: &str, force| match f.check(rel, force) { Check::Same => {} Check::Changed(disk) => { tx.send(FileEvent::Changed { rel: rel.into(), disk, saving: false }); } Check::Emptied => { tx.send(FileEvent::Emptied { rel: rel.into() }); } };
    loop {
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(Msg::Save { rel, base, text }) => match f.save(&rel, &base.text(), &text.text()) {
                SaveResult::Saved { emptied } => { if emptied { tx.send(FileEvent::Emptied { rel: rel.clone() }); } tx.send(FileEvent::Saved { rel, text }); }
                SaveResult::DiskChanged(disk) => { tx.send(FileEvent::Changed { rel, disk, saving: true }); }
                SaveResult::Failed(message) => { tx.send(FileEvent::Failed { rel, message }); }
            },
            Ok(Msg::Open(l)) => open = l,
            Ok(Msg::Others(l)) => others = l,
            Ok(Msg::Check) => for r in &open { look(r, true); },
            Err(mpsc::RecvTimeoutError::Timeout) => {
                next = Instant::now() + TICK; if !active.load(Ordering::Relaxed) { continue; }
                for r in &open { look(r, false); }
                if n % 3 == 0 { for r in others.iter().filter(|r| !open.contains(r)) { if f.check_other(r) { tx.send(FileEvent::OtherChanged { rel: r.clone() }); } } }
                n += 1;
            }
            Err(_) => return,
        }
    }
}
const TICK: Duration = Duration::from_millis(1000);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sees_a_change_with_the_time_stamp_of_our_own_write() {
        let d = std::env::temp_dir().join(format!("rc-files-tick-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = Files::new(&d); let p = d.join("a.tex");
        std::fs::write(&p, "one\n").unwrap(); f.load("a.tex").unwrap(); assert!(matches!(f.save("a.tex", "one\n", "one two\n"), SaveResult::Saved { .. })); let m = mtime(&p).unwrap();
        std::fs::write(&p, "other\n").unwrap(); std::fs::File::options().write(true).open(&p).unwrap().set_modified(m).unwrap();
        assert!(matches!(f.check("a.tex", false), Check::Changed(t) if &*t == "other\n"));
        // once the same stamp and text were seen again later, the file is not read any more
        std::thread::sleep(Duration::from_millis(250)); assert!(matches!(f.check("a.tex", false), Check::Same)); assert!(f.0.known.lock()["a.tex"].sure); let _ = std::fs::remove_dir_all(&d);
    }
}
