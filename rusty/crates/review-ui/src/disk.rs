//! The two state files in the project folder, same format as in the old app; they are never uploaded.
//! One thread writes them in order, so an older state never replaces a newer one.
use rc_core::{fsio, util::now_ms};
use rc_overleaf::Review;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::{mpsc, Arc}, thread::JoinHandle};

/// Text of a file before the user's first edit that is not on Overleaf yet. `n` tells one state from the next.
#[derive(Clone, Debug)]
pub(crate) struct Local { pub base: Arc<str>, pub ts: i64, pub n: u64 }
pub(crate) type Locals = BTreeMap<String, Local>;
#[derive(Serialize, Deserialize)]
struct Entry { base: String, #[serde(default)] ts: f64 }
#[derive(Serialize, Deserialize)]
struct LocalFile { v: u32, #[serde(rename = "projectId")] project_id: String, files: BTreeMap<String, Entry> }

const DATA: &str = ".cortex-review.json"; const LOCAL: &str = ".cortex-review-local.json";
/// The result of last time.
pub(crate) fn load_data(dir: &Path, project: &str) -> Option<Review> {
    let v: serde_json::Value = serde_json::from_slice(&fsio::read(&dir.join(DATA)).ok()?).ok()?;
    if v["v"] != 1 || !v["files"].is_object() || !v["threads"].is_object() { return None; }
    serde_json::from_value::<Review>(v).ok().filter(|r| r.project_id == project)
}
/// Edits that did not reach Overleaf last time.
pub(crate) fn load_local(dir: &Path, project: &str) -> Vec<(String, Arc<str>, i64)> {
    let Some(l) = fsio::read(&dir.join(LOCAL)).ok().and_then(|b| serde_json::from_slice::<LocalFile>(&b).ok()) else { return vec![] };
    if l.v != 1 || l.project_id != project { return vec![]; }
    l.files.into_iter().map(|(r, e)| (r, lf(&e.base).into(), if e.ts > 0.0 { e.ts } else { now_ms() } as i64)).collect()
}
pub(crate) fn lf(t: &str) -> String { t.replace("\r\n", "\n").replace('\r', "\n") }

enum W { Data(Arc<Review>), Local(Locals, String), Flush(mpsc::Sender<()>) }
pub(crate) struct Writer { tx: Option<mpsc::Sender<W>>, th: Option<JoinHandle<()>> }
impl Writer {
    pub fn new(dir: PathBuf) -> Writer {
        let (tx, rx) = mpsc::channel(); let th = std::thread::spawn(move || for w in rx { if let Err(e) = Self::write(&dir, w) { rc_overleaf::log(&format!("review state not saved: {e}")); } });
        Writer { tx: Some(tx), th: Some(th) }
    }
    fn write(dir: &Path, w: W) -> std::io::Result<()> { match w {
        W::Data(d) => { #[derive(Serialize)] struct V<'a> { v: u32, #[serde(flatten)] r: &'a Review } fsio::write(&dir.join(DATA), &serde_json::to_vec(&V { v: 1, r: &d })?) }
        W::Local(l, _) if l.is_empty() => match std::fs::remove_file(dir.join(LOCAL)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) },
        W::Local(l, project_id) => fsio::write(&dir.join(LOCAL), &serde_json::to_vec(&LocalFile { v: 1, project_id, files: l.into_iter().map(|(r, e)| (r, Entry { base: e.base.to_string(), ts: e.ts as f64 })).collect() })?),
        W::Flush(t) => { let _ = t.send(()); Ok(()) }
    } }
    fn send(&self, w: W) { if let Some(t) = &self.tx { let _ = t.send(w); } }
    pub fn data(&self, d: Arc<Review>) { self.send(W::Data(d)); }
    pub fn local(&self, l: &Locals, project: &str) { self.send(W::Local(l.clone(), project.into())); }
    /// The receiver answers when everything up to here is on disk.
    pub fn flush(&self) -> mpsc::Receiver<()> { let (t, r) = mpsc::channel(); self.send(W::Flush(t)); r }
}
/// Waits for the last file: an edit that is not on Overleaf yet must survive closing the app.
impl Drop for Writer { fn drop(&mut self) { self.tx = None; if let Some(t) = self.th.take() { let _ = t.join(); } } }
