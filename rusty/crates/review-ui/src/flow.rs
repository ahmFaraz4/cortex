//! Longer actions (sync, sending, dialogs in between) are plain blocking functions on a worker thread. Whatever touches
//! the state or the open files runs as a small closure on the UI thread, at the next [`crate::Overleaf::poll`].
use crate::{engine::Ask, state::State, Cx, OlAction, Services};
use parking_lot::Mutex;
use rc_core::{fsio, jobs::Sender};
use rc_overleaf::Fail;
use std::{path::PathBuf, sync::{mpsc, Arc}, time::Duration};

pub(crate) enum Msg { Step(Box<dyn FnOnce(&mut State, &mut Cx) + Send>), /// asked once per frame until it returns true
    Wait(Box<dyn FnMut(&mut State, &mut Cx) -> bool + Send>) }
/// The project was closed: the flow ends (`?`).
#[derive(Debug)]
pub(crate) struct Gone;
pub(crate) type R<T = ()> = Result<T, Gone>;
#[derive(Clone)]
pub(crate) struct F { pub tx: Sender<Msg>, pub sv: Services, pub dir: PathBuf, /// one send of suggestions at a time
    pub sends: Arc<Mutex<()>> }
impl F {
    pub fn ui<T: Send + 'static>(&self, f: impl FnOnce(&mut State, &mut Cx) -> T + Send + 'static) -> R<T> {
        let (tx, rx) = mpsc::channel(); self.tx.send(Msg::Step(Box::new(move |s, c| { let _ = tx.send(f(s, c)); }))); rx.recv().map_err(|_| Gone)
    }
    pub fn wait<T: Send + 'static>(&self, mut f: impl FnMut(&mut State, &mut Cx) -> Option<T> + Send + 'static) -> R<T> {
        let (tx, rx) = mpsc::channel(); self.tx.send(Msg::Wait(Box::new(move |s, c| f(s, c).map(|v| { let _ = tx.send(v); }).is_some()))); rx.recv().map_err(|_| Gone)
    }
    pub fn confirm(&self, title: impl Into<String>, msg: impl Into<String>, ok: &'static str) -> R<bool> {
        let (tx, rx) = mpsc::channel(); let (t, m) = (title.into(), msg.into()); self.ui(move |s, _| s.dlgs.push(Ask::confirm(&t, &m, ok, tx)))?; rx.recv().map_err(|_| Gone)
    }
    pub fn toast(&self, t: impl Into<String>) -> R { let t = t.into(); self.ui(move |s, _| s.toast(t)) }
    pub fn out(&self, a: OlAction) -> R { self.ui(move |s, _| s.out.push(a)) }
    pub fn sleep(&self, ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
    pub fn disk(&self, rel: &str) -> Option<String> { fsio::read(&self.dir.join(rel)).ok().map(|b| rc_project::decode(&b).0) }
    /// The text of a file as the user has it: the editor's, else the one on disk.
    pub fn text(&self, rel: &str) -> R<Option<String>> { let r = rel.to_string(); let t = self.ui(move |_, c| c.docs.get(&r).map(|d| d.buf.snapshot()))?; Ok(t.map(|s| s.text()).or_else(|| self.disk(rel))) }
    /// Everything typed is on disk. false: a file could not be saved.
    pub fn saved(&self) -> R<bool> { self.ui(|_, c| c.docs.save_all())?; self.wait(|_, c| c.docs.settled().then(|| c.docs.failed().is_empty())) }
}
/// Text of a refusal behind "Not accepted" etc.
pub(crate) fn why(f: &Fail) -> String { match f {
    Fail::NotSignedIn => "Not signed in to Overleaf".into(), x if x.code() == "unreachable" => "Overleaf is not reachable".into(), x if x.detail().is_empty() => "Overleaf did not answer as expected".into(), x => x.detail().into(),
} }
