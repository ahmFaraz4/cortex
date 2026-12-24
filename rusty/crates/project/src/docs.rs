//! The open text files of a project: buffer, dirty state, saving, merging of outside changes, marks.
use crate::files::{FileEvent, Files, ProjectFiles};
use rc_core::{util, Waker};
use rc_text::{diff, marks::Marks, Buffer, Snapshot};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::{Duration, Instant}};

const PAST: Duration = Duration::from_secs(4);

pub struct Doc { pub buf: Buffer, /// changes of other programs, until the user clicks there
    pub marks: Marks, saved: Snapshot, saving: bool, /// asked for while another save was running: comes right after it
    again: bool, failed: Option<u64>, /// the texts before our saves of the last seconds, oldest first
    past: Vec<(Instant, Snapshot)>, checked: std::cell::Cell<(u64, bool)> }
impl Doc {
    fn new(t: &str) -> Self { let buf = Buffer::new(t); let saved = buf.snapshot(); Doc { checked: (buf.rev(), false).into(), buf, marks: Marks::default(), saved, saving: false, again: false, failed: None, past: vec![] } }
    /// Text differs from the file (undoing back to the saved text makes it clean again). Computed once per revision.
    pub fn dirty(&self) -> bool {
        let r = self.buf.rev(); let (cr, d) = self.checked.get(); if cr == r { return d; }
        let (a, b) = (self.buf.lines(), &self.saved.lines[..]);
        let d = a.len() != b.len() || a.iter().zip(b).any(|(x, y)| !Arc::ptr_eq(x, y) && x != y); self.checked.set((r, d)); d
    }
    fn set_saved(&mut self, s: Snapshot) { self.saved = s; self.checked.set((0, false)); }
    /// Another program may have read the file before our last save and written it afterwards: then our text is missing in `disk`
    /// although nobody deleted it. Returns `disk` with it. Only for saves of the last seconds, where both changed different
    /// lines, and not if `disk` is exactly an older text (somebody went back to it on purpose).
    fn with_our_last_saves(&mut self, disk: &Arc<str>) -> Arc<str> {
        self.past.retain(|p| p.0.elapsed() < PAST); let saved = self.saved.text();
        for (_, b) in self.past.iter().rev() {
            let b = b.text(); if *b == **disk { break; }
            let m = diff::merge3(&b, &saved, disk); if m.lost.is_empty() && m.text != **disk { return m.text.into(); }
        }
        disk.clone()
    }
    /// The text last read or written.
    pub fn saved(&self) -> &Snapshot { &self.saved }
    /// The last save of exactly this text failed.
    pub fn save_failed(&self) -> bool { self.failed == Some(self.buf.rev()) }
}

/// What the app has to show or do. `toast` has the texts of the old app.
#[derive(Clone, Debug)]
pub enum DocNote {
    Opened { rel: String }, OpenFailed { rel: String, message: String },
    Saved { rel: String }, SaveFailed { rel: String, message: String },
    /// another program changed the file; `was` is the editor's text before (Review mode), `line` the first changed line (1-based, 0 = file not open)
    Outside { rel: String, line: usize, was: Option<Snapshot> },
    /// both changed the same lines: put `lines` into the clipboard
    Lost { rel: String, lines: String },
    Emptied { rel: String },
}
impl DocNote {
    /// `who`: "Claude" while it is working, else "Another program".
    pub fn toast(&self, who: &str) -> Option<String> {
        let b = util::base_name;
        Some(match self {
            DocNote::Opened { .. } | DocNote::Saved { .. } => return None,
            DocNote::OpenFailed { rel, message } => format!("Cannot open {rel}: {message}"),
            DocNote::SaveFailed { rel, message } => format!("Could not save {rel}: {message}"),
            DocNote::Outside { rel, line, .. } => format!("{who} changed {}{} — marked until you click there", b(rel), if *line > 0 { format!(" (line {line})") } else { String::new() }),
            DocNote::Lost { rel, .. } => format!("{who} changed lines in {} that you were editing — its version was kept, your lines are in the clipboard (Ctrl+V)", b(rel)),
            DocNote::Emptied { rel } => format!("{} was emptied outside rustyCortex — your text is kept in the editor", b(rel)),
        })
    }
}

/// All open text files of one project. Lives on the UI thread, never blocks.
///
/// Save: [`Docs::save_all`] 250 ms after the last key. Before compiling, closing, moving … call it and wait (over frames)
/// until [`Docs::settled`]. Merged text is saved again by itself.
pub struct Docs { io: ProjectFiles, open: BTreeMap<String, Doc>, loading: Vec<String>, notes: Vec<DocNote> }
impl Docs {
    pub fn new(project: impl Into<PathBuf>, waker: Waker) -> Self { Docs { io: ProjectFiles::new(project, waker), open: BTreeMap::new(), loading: vec![], notes: vec![] } }
    /// For file operations on worker threads.
    pub fn files(&self) -> Files { self.io.files().clone() }
    /// Loads a text file; `DocNote::Opened` follows. Does nothing if it is open already.
    pub fn open(&mut self, rel: &str) { if !self.open.contains_key(rel) && !self.loading.iter().any(|r| r == rel) { self.loading.push(rel.into()); self.io.load(rel); } }
    pub fn get(&self, rel: &str) -> Option<&Doc> { self.open.get(rel) }
    pub fn get_mut(&mut self, rel: &str) -> Option<&mut Doc> { self.open.get_mut(rel) }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Doc)> { self.open.iter() }
    /// Closes a file. Refuses (false) while it has unsaved text: save first; `force` throws the text away.
    pub fn close(&mut self, rel: &str, force: bool) -> bool {
        if !force && self.open.get(rel).is_some_and(|d| d.dirty() || d.saving) { return false; }
        self.loading.retain(|r| r != rel); if self.open.remove(rel).is_some() { self.watch(); } true
    }
    /// Text files of the project (from the tree) that are watched although they are not open.
    pub fn set_project_texts(&self, rels: Vec<String>) { self.io.set_others(rels); }
    /// Off while the window is hidden, the editor is read-only, Overleaf syncs, or the user is typing (last key < 350 ms).
    pub fn set_active(&self, on: bool) { self.io.set_active(on); }
    /// Window got the focus.
    pub fn check_now(&self) { self.io.check_now(); }
    fn watch(&self) { self.io.set_open(self.open.keys().cloned().collect()); }
    /// One save per file at a time: many queued ones with an old base would only get in each other's way.
    fn save_doc(io: &ProjectFiles, rel: &str, d: &mut Doc) { d.again = d.saving; if !d.saving && d.dirty() { d.saving = true; d.failed = None; io.save(rel, d.saved.clone(), d.buf.snapshot()); } }
    /// Queues every file with unsaved text.
    pub fn save_all(&mut self) { for (r, d) in &mut self.open { Self::save_doc(&self.io, r, d); } }
    pub fn any_dirty(&self) -> bool { self.open.values().any(Doc::dirty) }
    /// Nothing is being saved, and all text is on disk except where saving failed (see [`Docs::failed`]).
    pub fn settled(&self) -> bool { self.open.values().all(|d| !d.saving && (!d.dirty() || d.save_failed())) }
    /// Files whose text could not be saved: ask before closing the project or the app.
    pub fn failed(&self) -> Vec<&str> { self.open.iter().filter(|(_, d)| d.save_failed() && d.dirty()).map(|(r, _)| r.as_str()).collect() }
    /// Call once per frame.
    pub fn poll(&mut self) -> Vec<DocNote> {
        let mut out = std::mem::take(&mut self.notes);
        for e in self.io.poll() { match e {
            FileEvent::Loaded { rel, result } => {
                let Some(i) = self.loading.iter().position(|r| *r == rel) else { continue }; self.loading.remove(i);   // closed meanwhile
                match result {
                    Ok(l) => { let mut d = Doc::new(&l.text); if let Some(b) = l.before { d.marks.changed_from(&b, &d.buf); } self.open.insert(rel.clone(), d); self.watch(); out.push(DocNote::Opened { rel }); }
                    Err(message) => out.push(DocNote::OpenFailed { rel, message }),
                }
            }
            FileEvent::Saved { rel, text } => if let Some(d) = self.open.get_mut(&rel) { d.saving = false; if text.lines != d.saved.lines { if d.past.len() >= 8 { d.past.remove(0); } d.past.push((Instant::now(), d.saved.clone())); } d.set_saved(text); if d.again { Self::save_doc(&self.io, &rel, d); } out.push(DocNote::Saved { rel }); },
            FileEvent::Failed { rel, message } => if let Some(d) = self.open.get_mut(&rel) { d.saving = false; if d.again { Self::save_doc(&self.io, &rel, d); } else { d.failed = Some(d.buf.rev()); } out.push(DocNote::SaveFailed { rel, message }); },
            FileEvent::Emptied { rel } => if self.open.contains_key(&rel) { out.push(DocNote::Emptied { rel }); },
            FileEvent::OtherChanged { rel } => out.push(DocNote::Outside { rel, line: 0, was: None }),
            FileEvent::Changed { rel, disk, saving } => if let Some(d) = self.open.get_mut(&rel) {
                if saving { d.saving = false; }
                if disk.split('\n').eq(d.saved.lines.iter().map(|l| &**l)) { Self::save_doc(&self.io, &rel, d); continue; }
                let base = d.saved.text(); let was = d.buf.snapshot(); let theirs = d.with_our_last_saves(&disk); let m = diff::merge3(&base, &d.buf.text(), &theirs);
                diff::set_text(&mut d.buf, &m.text); let line = d.marks.changed(&was, &d.buf);
                d.set_saved(Buffer::new(&disk).snapshot());
                if line > 0 { out.push(DocNote::Outside { rel: rel.clone(), line, was: Some(was) }); }
                if !m.lost.is_empty() { out.push(DocNote::Lost { rel: rel.clone(), lines: m.lost }); }
                Self::save_doc(&self.io, &rel, d);
            },
        } }
        out
    }
    /// Takes over a change we made on disk ourselves (`ops::Moved::edits`): no marks, own typing is kept.
    /// Where both touched the same line, the next [`Docs::poll`] hands out the typed one (`DocNote::Lost`).
    pub fn apply_own(&mut self, rel: &str, was: &str, now: &str) {
        let Some(d) = self.open.get_mut(rel) else { return };
        let m = diff::merge3(was, &d.buf.text(), now); diff::set_text(&mut d.buf, &m.text); d.set_saved(Buffer::new(now).snapshot());
        if !m.lost.is_empty() { self.notes.push(DocNote::Lost { rel: rel.into(), lines: m.lost }); }
    }
    /// A file or folder was moved: open files follow.
    pub fn moved(&mut self, from: &str, to: &str) {
        for k in self.open.keys().filter(|k| crate::under(k, from)).cloned().collect::<Vec<_>>() { let d = self.open.remove(&k).unwrap(); self.open.insert(format!("{to}{}", &k[from.len()..]), d); }
        self.watch();
    }
    /// A file or folder was put into the bin: its files are closed.
    pub fn removed(&mut self, rel: &str) { self.open.retain(|k, _| !crate::under(k, rel)); self.watch(); }
}
