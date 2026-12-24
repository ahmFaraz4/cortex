//! What is known about one project: sync state, Overleaf's comments and changes placed in the local text, the user's own
//! suggestions. Changed only on the UI thread.
use crate::{date::ago, disk::{Local, Locals, Writer}, engine::Ask, flow::{why, F, R}, Cx, OlAction};
use egui::Color32;
use rc_core::{util::now_ms, Settings};
use rc_editor::{ReviewKind, ReviewMark};
use rc_overleaf::{model::{File, Kind, Message, Threads}, web::Back, Fail, Review, Status};
use rc_text::{diff::delta, review::{self, Anchor, Lines}, Pos, Snapshot};
use std::{collections::{BTreeMap, BTreeSet}, sync::Arc};

/// Where the comments and changes come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Live { None, /// saved copy of last time
    Cache, Ok, NotSignedIn, Unreachable, Failed }
/// A comment, a tracked change or an own edit that is not on Overleaf yet (`local`).
#[derive(Clone, Debug, PartialEq)]
pub struct Item { /// "c:<thread>", "t:<change>", "l:<ins|del>:<place>"
    pub id: String, pub kind: ReviewKind, pub local: bool, pub rel: String, /// thread or change id
    pub key: String, /// place in Overleaf's text (UTF-16)
    pub p: usize, pub text: String, /// place in the local text; None = it was changed or removed here
    pub at: Option<(Pos, Pos)>, pub user: String, pub author: String, pub ts: i64, /// own edits: `d` at byte `bp` of the text before became `i`
    pub bp: usize, pub d: String, pub i: String }
impl Item { pub fn comment(&self) -> bool { self.kind == ReviewKind::Comment } }

/// An open file: what the text was when we last looked, and the items in it.
pub(crate) struct Track { pub seen: Snapshot, pub items: Vec<Item>, pub local: Vec<Item>, calc: Option<u64>, lost: Option<f64>, stale: bool }
#[derive(Default)]
pub(crate) struct Other { pub items: Vec<Item>, pub local: Vec<Item> }
pub(crate) struct Compose { pub rel: String, pub at: Option<(Pos, Pos)>, pub seen: Snapshot, pub text: String, pub busy: bool, pub n: u64 }
pub(crate) struct Edit { pub thread: String, pub message: String, pub text: String }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab { File, All }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FState { Open, Resolved, All }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FKind { All, Comments, Changes }

type Later = Box<dyn FnOnce(&mut State, &mut Cx) + Send>;
pub(crate) struct State {
    pub f: F, pub dir: String, pub name: String, pub writer: Option<Writer>, pub out: Vec<OlAction>, pub later: Vec<Later>, pub dlgs: Vec<Ask>,
    // sync
    pub status: Option<Status>, /// when it was asked for, see `next`
    pub status_n: u64, pub checking: bool, pub opening: bool, pub busy: bool, pub lock: &'static str, pub status_at: f64,
    // Overleaf's comments and changes
    pub data: Option<Arc<Review>>, pub live: Live, pub detail: String, pub loading: bool, pub rev: u64, pub pend: usize, pub rejecting: bool,
    pub open: BTreeMap<String, Track>, pub other: BTreeMap<String, Other>, pub others_stale: bool, others_busy: bool, slot: BTreeMap<String, usize>,
    pub sel: String, pub compose: Option<Compose>, pub edit: Option<Edit>, pub draft: BTreeMap<String, String>, pub show: bool, /// counts every change of what is shown
    pub ver: u64, marks: BTreeMap<String, (u64, u64, bool, Vec<ReviewMark>)>, n: u64, caret: (String, Pos, u64, Option<f64>),
    // own suggestions
    pub review: bool, pub locals: Locals, pub first: Option<f64>, pub send_at: Option<f64>, pub retry: u32, pub retry_at: Option<f64>, pub err: Option<Fail>, pub sending: String,
    // panel
    pub tab: Tab, pub fs: FState, pub fk: FKind, pub fa: String, pub closed: BTreeSet<String>, pub scroll_to: Option<String>, pub focus: Option<String>, pub in_use: bool,
}
fn same(a: &Snapshot, b: &Snapshot) -> bool { Arc::ptr_eq(&a.lines, &b.lines) }

impl State {
    pub fn new(f: F, dir: &str, name: &str) -> State {
        State { writer: Some(Writer::new(f.dir.clone())), f, dir: dir.into(), name: name.into(), out: vec![], later: vec![], dlgs: vec![], status: None, status_n: 0, checking: false, opening: true, busy: false, lock: "", status_at: now_ms() + 20000.0, data: None, live: Live::None, detail: String::new(), loading: false, rev: 0, pend: 0, rejecting: false, open: Default::default(), other: Default::default(), others_stale: false, others_busy: false, slot: Default::default(), sel: String::new(), compose: None, edit: None, draft: Default::default(), show: true, ver: 1, marks: Default::default(), n: 0, caret: Default::default(), review: false, locals: Default::default(), first: None, send_at: None, retry: 0, retry_at: None, err: None, sending: String::new(), tab: Tab::File, fs: FState::Open, fk: FKind::All, fa: String::new(), closed: Default::default(), scroll_to: None, focus: None, in_use: false }
    }

    /// Starts a flow.
    pub fn go(&self, run: impl FnOnce(&F) -> R + Send + 'static) { let f = self.f.clone(); std::thread::spawn(move || { let _ = run(&f); }); }
    /// From the drawing code: runs at the next poll, where the files are at hand.
    pub fn later(&mut self, f: impl FnOnce(&mut State, &mut Cx) + Send + 'static) { self.later.push(Box::new(f)); }
    pub fn toast(&mut self, t: impl Into<String>) { self.out.push(OlAction::Toast(t.into())); }
    pub fn say(&mut self, kind: Say, t: &str) { self.out.push(OlAction::Status(kind, t.into())); }
    pub fn linked(&self) -> bool { self.status.as_ref().is_some_and(|s| s.linked) }
    pub fn merging(&self) -> bool { self.status.as_ref().is_some_and(|s| s.merging) }
    pub fn project(&self) -> String { self.status.as_ref().and_then(|s| s.project_id.clone()).unwrap_or_default() }
    pub fn next(&mut self) -> u64 { self.n += 1; self.n }

    // ---------------- settings ----------------
    pub fn read_settings(&mut self, s: &Settings) {
        let show = s.ol_show != serde_json::Value::Bool(false); let review = self.linked() && s.ol_mode[&self.dir] == "review";
        if show != self.show || review != self.review { self.show = show; self.review = review; self.ver += 1; if review { self.send_soon(); } }
    }

    // ---------------- items in the text ----------------
    /// Overleaf's items of a file in the text `cur`; None = the file does not exist here.
    pub fn place(rel: &str, f: Option<&File>, cur: Option<&str>) -> Vec<Item> {
        let Some(f) = f else { return vec![] }; let z = Item { id: String::new(), kind: ReviewKind::Comment, local: false, rel: rel.into(), key: String::new(), p: 0, text: String::new(), at: None, user: String::new(), author: String::new(), ts: 0, bp: 0, d: String::new(), i: String::new() };
        let mut l: Vec<Item> = f.comments.iter().map(|c| Item { id: format!("c:{}", c.thread_id), key: c.thread_id.clone(), p: c.p, text: c.text.clone(), ..z.clone() }).collect();
        l.extend(f.changes.iter().map(|c| Item { id: format!("t:{}", c.id), kind: if c.kind == Kind::Ins { ReviewKind::Ins } else { ReviewKind::Del }, key: c.id.clone(), p: c.p, text: c.text.clone(), user: c.user_id.clone(), author: c.author.clone(), ts: c.ts, ..z.clone() }));
        if let Some(cur) = cur && !l.is_empty() {
            let p = review::from_u16(f.text.as_deref().unwrap_or(cur), &l.iter().map(|x| x.p).collect::<Vec<_>>());
            let a: Vec<Anchor> = l.iter().zip(p).map(|(x, p)| Anchor { p, text: &x.text, del: x.kind == ReviewKind::Del }).collect(); let at = review::anchor(f.text.as_deref(), cur, &a); let n = Lines::new(cur);
            for (i, x) in at.into_iter().enumerate() { l[i].at = x.map(|(a, b)| (n.pos(a), n.pos(b))); }
        }
        l
    }
    /// Own edits between `base` and `cur`.
    pub fn own(rel: &str, l: &Local, cur: &str, user: &str, author: &str) -> Vec<Item> {
        if *l.base == *cur { return vec![]; } let n = Lines::new(cur);
        review::pending(&l.base, cur).into_iter().map(|x| Item { id: format!("l:{}:{}", if x.del { "del" } else { "ins" }, x.bp), kind: if x.del { ReviewKind::Del } else { ReviewKind::Ins }, local: true, rel: rel.into(), key: String::new(), p: x.a, text: x.text().into(), at: Some((n.pos(x.a), n.pos(x.b))), user: user.into(), author: author.into(), ts: l.ts, bp: x.bp, d: x.d, i: x.i }).collect()
    }
    fn me(&self) -> (String, String) { let u = self.data.as_ref().map(|d| d.user_id.clone()).unwrap_or_default(); let n = self.data.as_ref().and_then(|d| d.users.get(&u).cloned()); (if u.is_empty() { "me".into() } else { u }, n.filter(|n| !n.is_empty()).unwrap_or("You".into())) }
    /// Looks at every open file: marks move along, edits in Review mode become suggestions. `mine` = false after we changed a
    /// text ourselves (sync, reject): that is no suggestion.
    pub fn look(&mut self, cx: &mut Cx, mine: bool) {
        if !self.linked() { return; }
        // closed files keep the places found last
        let gone: Vec<String> = self.open.keys().filter(|r| cx.docs.get(r).is_none()).cloned().collect();
        for r in gone { let t = self.open.remove(&r).unwrap(); self.other.insert(r, Other { items: t.items, local: t.local }); self.others_stale = true; self.ver += 1; }
        let rels: Vec<String> = cx.docs.iter().map(|x| x.0.clone()).collect(); let now = now_ms();
        for rel in rels {
            let d = cx.docs.get_mut(&rel).unwrap(); let snap = d.buf.snapshot(); let file = self.data.as_ref().and_then(|r| r.files.get(&rel));
            if !self.open.contains_key(&rel) { self.other.remove(&rel); self.open.insert(rel.clone(), Track { seen: snap.clone(), items: vec![], local: vec![], calc: None, lost: None, stale: true }); }
            let t = self.open.get_mut(&rel).unwrap();
            if !same(&t.seen, &snap) {
                if mine && self.review {
                    if !self.locals.contains_key(&rel) { self.n += 1; self.locals.insert(rel.clone(), Local { base: t.seen.text().into(), ts: now as i64, n: self.n }); if let Some(w) = &self.writer { w.local(&self.locals, &self.status.as_ref().and_then(|s| s.project_id.clone()).unwrap_or_default()); } }
                    if self.first.is_none() { self.first = Some(now); } self.send_at = Some(if now - self.first.unwrap() > 6000.0 { now } else { now + 1200.0 });
                }
                match delta(&t.seen, &snap, Some(d.buf.sel.head)) {
                    // several places at once (another program, a sync): look everything up again
                    Some(h) if h.old_end.line > h.start.line && h.new_end.line > h.start.line => t.stale = true,
                    Some(h) => { for i in &mut t.items { let had = i.at.is_some(); review::shift(&mut i.at, &h); if had && i.at.is_none() { t.lost = Some(now + 700.0); } } if t.lost.is_some() { t.lost = Some(now + 700.0); } }
                    None => if t.seen.rev == snap.rev { t.stale = true },
                }
                if let Some(c) = self.compose.as_mut().filter(|c| c.rel == rel) {
                    match delta(&c.seen, &snap, Some(d.buf.sel.head)) {
                        Some(h) if !(h.old_end.line > h.start.line && h.new_end.line > h.start.line) => review::shift(&mut c.at, &h),
                        _ => if let Some((a, b)) = c.at { let old = c.seen.text(); let n = Lines::new(&old); let (a, b) = (n.off(a), n.off(b)); let cur = d.buf.text(); let m = Lines::new(&cur); c.at = review::anchor(Some(&old), &cur, &[Anchor { p: Some(a), text: &old[a..b], del: false }])[0].map(|(x, y)| (m.pos(x), m.pos(y))); },
                    }
                    c.seen = snap.clone();
                }
                t.seen = snap; self.ver += 1;
            }
            if t.stale { t.items = Self::place(&rel, file, Some(&d.buf.text())); t.stale = false; t.lost = None; self.ver += 1; }
            // text that came back (undo, paste): its marker comes back too
            else if t.lost.is_some_and(|x| now >= x) { t.lost = None; for p in Self::place(&rel, file, Some(&d.buf.text())) { if let Some(i) = t.items.iter_mut().find(|i| i.at.is_none() && i.id == p.id && p.at.is_some()) { i.at = p.at; self.ver += 1; } } }
            match self.locals.get(&rel) {
                Some(l) => { let k = l.n << 32 ^ d.buf.rev(); if t.calc != Some(k) { let u = self.data.as_ref().map(|d| d.user_id.clone()).filter(|u| !u.is_empty()); let n = u.as_ref().and_then(|u| self.data.as_ref()?.users.get(u).cloned()); t.local = Self::own(&rel, l, &d.buf.text(), u.as_deref().unwrap_or("me"), n.as_deref().unwrap_or("You")); t.calc = Some(k); self.ver += 1; } }
                None => { t.calc = None; if !t.local.is_empty() { t.local.clear(); self.ver += 1; } }
            }
        }
        if self.others_stale && !self.others_busy { self.others(cx); }
    }
    /// Files that are not open: read and searched on a worker thread.
    fn others(&mut self, cx: &Cx) {
        self.others_stale = false; let rels: Vec<String> = self.files().into_iter().filter(|r| cx.docs.get(r).is_none()).collect(); self.other.retain(|r, _| rels.contains(r)); if rels.is_empty() { return; }
        self.others_busy = true; let (data, locals, me) = (self.data.clone(), self.locals.clone(), self.me());
        self.go(move |f| {
            let l: Vec<(String, Other)> = rels.into_iter().map(|r| { let t = f.disk(&r); let o = Other { items: State::place(&r, data.as_ref().and_then(|d| d.files.get(&r)), t.as_deref()), local: match (locals.get(&r), &t) { (Some(l), Some(t)) => State::own(&r, l, t, &me.0, &me.1), _ => vec![] } }; (r, o) }).collect();
            f.ui(move |s, c| { s.others_busy = false; for (r, o) in l { if c.docs.get(&r).is_none() { s.other.insert(r, o); } } s.ver += 1; })
        });
    }
    /// New data from Overleaf: places everything again. `only`: just this file changed.
    pub fn changed(&mut self, only: Option<&str>) {
        if let Some(d) = &self.data {
            let u = d.files.values().flat_map(|f| f.changes.iter().map(|c| c.user_id.as_str())).chain(d.threads.values().flat_map(|t| t.messages.iter().map(|m| m.user_id.as_str())));
            self.slot = review::slots(u, 6);
        } else { self.slot.clear(); }
        for (r, t) in &mut self.open { if only.is_none_or(|o| o == r) { t.stale = true; } t.calc = None; } if only.is_none_or(|o| !self.open.contains_key(o)) { self.others_stale = true; } self.ver += 1;
    }
    /// Files with comments, changes or own edits.
    pub fn files(&self) -> Vec<String> { let mut l: BTreeSet<&String> = self.locals.keys().collect(); if let Some(d) = &self.data { l.extend(d.files.keys()); } l.into_iter().cloned().collect() }
    fn alive(&self, i: &Item) -> bool { !i.comment() || self.data.as_ref().is_some_and(|d| d.threads.contains_key(&i.key)) }
    pub fn items(&self, rel: &str) -> Vec<&Item> {
        let (a, b) = match (self.open.get(rel), self.other.get(rel)) { (Some(t), _) => (&t.items, &t.local), (_, Some(o)) => (&o.items, &o.local), _ => return vec![] };
        a.iter().filter(|i| self.alive(i)).chain(b).collect()
    }
    pub fn find(&self, id: &str) -> Option<&Item> { self.open.values().map(|t| (&t.items, &t.local)).chain(self.other.values().map(|t| (&t.items, &t.local))).find_map(|(a, b)| a.iter().chain(b).find(|i| i.id == id)).filter(|i| self.alive(i)) }
    pub fn resolved(&self, i: &Item) -> bool { i.comment() && self.data.as_ref().and_then(|d| d.threads.get(&i.key)).is_some_and(|t| t.resolved) }
    fn marked(&self, i: &Item) -> bool { i.at.is_some() && !self.resolved(i) && (i.local || self.show) }
    /// Marked items at a place of an open file.
    pub fn at(&self, rel: &str, p: Pos) -> Vec<&Item> { self.items(rel).into_iter().filter(|i| self.marked(i) && i.at.is_some_and(|(a, b)| p >= a && p <= b)).collect() }
    pub fn open_comments(&self) -> usize { self.data.as_ref().map_or(0, |d| d.files.values().flat_map(|f| &f.comments).filter(|c| d.threads.get(&c.thread_id).is_some_and(|t| !t.resolved)).count()) }
    pub fn color(&self, user: &str, dark: bool) -> Color32 { AUTHORS[self.slot.get(user).copied().unwrap_or(0)][dark as usize] }
    /// Marks of an open file for the editor, in the order of the text; kept until something changes.
    pub fn marks(&mut self, rel: &str, dark: bool) -> &[ReviewMark] {
        let (v, min) = (self.ver, (now_ms() / 30000.0) as u64);
        if self.marks.get(rel).is_none_or(|m| (m.0, m.1, m.2) != (v, min, dark)) {
            let now = now_ms(); let mut l: Vec<ReviewMark> = self.items(rel).into_iter().filter(|i| self.marked(i)).map(|i| {
                let (a, b) = i.at.unwrap(); let z = ReviewMark { id: i.id.clone(), kind: i.kind, a, b, text: i.text.clone(), selected: i.id == self.sel, author: i.author.clone(), color: self.color(&i.user, dark), when: format!("{} · {}", ago(i.ts, now), if i.kind == ReviewKind::Ins { "inserted" } else { "deleted" }), note: String::new() };
                if i.comment() { let m = &self.data.as_ref().unwrap().threads[&i.key].messages; let n = m.len().saturating_sub(1); let e = Message::default(); let m = m.first().unwrap_or(&e); ReviewMark { text: cut(&m.content, 500), author: m.author.clone(), color: self.color(&m.user_id, dark), when: ago(m.ts, now), note: if n > 0 { format!("{n} repl{}", if n == 1 { "y" } else { "ies" }) } else { String::new() }, ..z } }
                else if i.local { ReviewMark { note: format!("Your suggestion · {}", self.state_of(rel).to_lowercase()), ..z } } else { z }
            }).collect();
            if let Some((a, b)) = self.compose.as_ref().filter(|c| c.rel == rel).and_then(|c| c.at).filter(|(a, b)| a < b) { let (u, n) = self.me(); l.push(ReviewMark { id: "new".into(), kind: ReviewKind::Comment, a, b, text: "New comment".into(), selected: true, author: n, color: self.color(&u, dark), when: String::new(), note: String::new() }); }
            l.sort_by_key(|m| (m.a, m.b)); self.marks.insert(rel.into(), (v, min, dark, l));
        }
        &self.marks[rel].3
    }

    // ---------------- rights ----------------
    pub fn is_live(&self) -> bool { self.live == Live::Ok }
    pub fn can_comment(&self) -> bool { self.is_live() && self.data.as_ref().is_some_and(|d| d.permission != "readOnly") }
    pub fn can_edit(&self, i: &Item) -> bool { i.local || self.is_live() && self.data.as_ref().is_some_and(|d| d.can_accept() && !d.files.get(&i.rel).is_some_and(|f| f.readonly)) }
    /// Why a button is off.
    pub fn no(&self, i: &Item) -> &'static str { if !self.is_live() { "Needs a connection to Overleaf — press Refresh" } else if self.data.as_ref().and_then(|d| d.files.get(&i.rel)).is_some_and(|f| f.readonly) { "This file uses a newer Overleaf format that rustyCortex can only show" } else { "Your Overleaf account may not do this in this project" } }

    // ---------------- panel state ----------------
    pub fn pass(&self, i: &Item) -> bool {
        let t = self.data.as_ref().and_then(|d| d.threads.get(&i.key)).filter(|_| i.comment());
        if self.fk == FKind::Comments && t.is_none() || self.fk == FKind::Changes && t.is_some() { return false; }
        if match t { Some(t) => self.fs == FState::Open && t.resolved || self.fs == FState::Resolved && !t.resolved, None => self.fs == FState::Resolved && !i.local } { return false; }
        self.fa.is_empty() || match t { Some(t) => t.messages.iter().any(|m| m.user_id == self.fa), None => i.user == self.fa }
    }
    /// Selects an item; one that a filter hides takes the filters back.
    pub fn select(&mut self, id: &str, scroll: bool) {
        self.sel = id.into(); self.ver += 1;
        if let Some(i) = self.find(id) && !self.pass(i) { let (c, r) = (i.comment(), self.resolved(i)); self.fk = FKind::All; self.fa.clear(); if !c { self.fs = FState::Open; } else if self.fs != FState::All && (self.fs == FState::Resolved) != r { self.fs = FState::All; } }
        if scroll { self.scroll_to = Some(id.into()); }
    }
    /// 120 ms after the caret came to rest in a marked text (not while typing), its card is selected.
    pub fn caret(&mut self, cx: &Cx) {
        let Some((rel, d)) = cx.cur.and_then(|r| Some((r, cx.docs.get(r)?))) else { return }; let (p, rev, now) = (d.buf.sel.head, d.buf.rev(), now_ms());
        if self.caret.0 != rel || self.caret.2 != rev { self.caret = (rel.into(), p, rev, None); } else if self.caret.1 != p { self.caret.1 = p; self.caret.3 = Some(now + 120.0); }
        if self.caret.3.is_some_and(|t| now >= t) { self.caret.3 = None; if cx.panel && self.tab == Tab::File && d.buf.sel.is_empty() { let l = self.at(rel, p); if let Some(f) = l.first().filter(|_| !l.iter().any(|i| i.id == self.sel)) { let id = f.id.clone(); self.select(&id, true); } } }
    }
    /// When [`crate::Overleaf::poll`] has something to do by itself (ms from now).
    pub fn due(&self, focused: bool) -> Option<f64> {
        let now = now_ms(); let lost = self.open.values().filter_map(|t| t.lost).fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.min(b))));
        [self.caret.3, lost, self.send_at, self.retry_at, focused.then_some(self.status_at)].into_iter().flatten().fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.min(b)))).map(|t| (t - now).max(0.0))
    }

    // ---------------- own suggestions ----------------
    pub fn waiting(&self) -> usize { self.locals.len() }
    pub fn why(&self) -> String { self.err.as_ref().map(why).unwrap_or_default() }
    pub fn state_of(&self, rel: &str) -> &'static str { if self.sending == rel { "Sending…" } else if let Some(e) = &self.err { if *e == Fail::NotSignedIn { "Waiting for sign-in" } else { "Waiting — will retry" } } else if self.review { "Not sent yet" } else { "Not sent (Edit mode)" } }
    pub fn save_local(&self) { if let Some(w) = &self.writer { w.local(&self.locals, &self.project()); } }
    pub fn save_data(&self) { if let (Some(w), Some(d)) = (&self.writer, &self.data) { w.data(d.clone()); } }
    /// 1.2 s after the last key, at the latest 6 s after the first one.
    pub fn send_soon(&mut self) {
        self.send_at = None; if !self.review || self.locals.is_empty() || self.err == Some(Fail::NotSignedIn) { return; }
        let now = now_ms(); let first = *self.first.get_or_insert(now); self.send_at = Some(if now - first > 6000.0 { now } else { now + 1200.0 });
    }
    /// Everything waiting becomes a normal edit (goes up with the Git sync).
    pub fn fold(&mut self) { self.locals.clear(); self.err = None; self.retry_at = None; self.send_at = None; self.save_local(); self.others_stale = true; self.ver += 1; }
    /// Overleaf's answer to an edit holds the document's new comments and changes.
    pub fn got(&mut self, rel: &str, b: Option<Back>) {
        let Some((d, b)) = self.data.as_mut().zip(b) else { return crate::flows::refresh(self, true) }; let d = Arc::make_mut(d); d.users.extend(b.users); if d.user_id.is_empty() { d.user_id = b.user_id; }
        if b.file.comments.is_empty() && b.file.changes.is_empty() { d.files.remove(rel); } else { d.files.insert(rel.into(), b.file); } self.rev += 1; self.save_data(); self.changed(Some(rel));
    }
    pub fn threads(&mut self) -> Option<&mut Threads> { Some(&mut Arc::make_mut(self.data.as_mut()?).threads) }
    /// Changes that are done with on Overleaf.
    pub fn drop_changes(&mut self, rel: &str, ids: &[String]) {
        if let Some(f) = self.data.as_mut().and_then(|d| Arc::make_mut(d).files.get_mut(rel)) { f.changes.retain(|c| !ids.contains(&c.id)); }
        let keep = |i: &Item| i.comment() || !ids.contains(&i.key); if let Some(t) = self.open.get_mut(rel) { t.items.retain(keep); } if let Some(t) = self.other.get_mut(rel) { t.items.retain(keep); } self.rev += 1; self.ver += 1;
    }
    /// A message by the user, shown until Overleaf has answered.
    pub fn my_message(&self, content: &str) -> Message { let (u, n) = self.me(); Message { id: String::new(), content: content.into(), ts: now_ms() as i64, user_id: u, author: n } }
    pub fn fail(&mut self, e: &Fail, what: &str) {
        if *e == Fail::NotSignedIn { self.live = Live::NotSignedIn; self.ver += 1; return self.toast(format!("{what} — your Overleaf sign-in has expired")); }
        self.toast(if e.code() == "unreachable" { format!("{what} — Overleaf is not reachable") } else if e.detail().is_empty() { what.into() } else { format!("{what}: {}", e.detail()) });
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Say { Idle, Run, Ok, Err }

/// `--rv0` … `--rv5`, light and dark.
const fn c(x: u32) -> Color32 { Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8) }
pub(crate) const AUTHORS: [[Color32; 2]; 6] = [[c(0x1a7f37), c(0x4ac26b)], [c(0x0969da), c(0x58a6ff)], [c(0x8250df), c(0xbc8cff)], [c(0x0f7b8a), c(0x39c5cf)], [c(0xbc4c00), c(0xf0883e)], [c(0xbf3989), c(0xf778ba)]];
pub(crate) const COMMENT: [Color32; 2] = [c(0xd4a300), c(0xe3b341)]; pub(crate) const INS: [Color32; 2] = [c(0x1a7f37), c(0x4ac26b)]; pub(crate) const DEL: [Color32; 2] = [c(0xcf222e), c(0xff6b6b)];

pub(crate) fn cut(t: &str, n: usize) -> String { match t.char_indices().nth(n) { Some((i, _)) => format!("{}…", t[..i].trim_end()), None => t.into() } }
pub(crate) fn plural(n: usize, one: &str) -> String { format!("{n} {one}{}", if n == 1 { "" } else { "s" }) }
