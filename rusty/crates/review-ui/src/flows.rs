//! Sync, sending suggestions, comment and change actions. Same steps and texts as olSync, rvlSend, rvReject … of index.html.
use crate::{disk, engine::Ask, flow::{Gone, F, R}, state::{plural, Compose, Item, Live, Say, State, Tab}, services::sign_in_toast, Cx, OlAction};
use rc_core::util::{self, now_ms};
use rc_editor::ReviewKind;
use rc_overleaf::{model::{Thread, Threads}, Choice, Fail, Synced, ThreadAction};
use rc_text::{Edit, Pos};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncRes { /// not started
    None, Ok, Conflict, /// suggestions could not be sent, so nothing was synced
    Review, Offline, NoToken, Error }

// ---------------------------------------------------------------- state of the folder
/// Offline look at the Git state for the button.
pub(crate) fn status(s: &mut State) { s.status_at = now_ms() + 20000.0; if s.checking || s.busy { return; } s.checking = true; s.go(|f| { let r = status_now(f); let _ = f.ui(|s, _| s.checking = false); r.map(drop) }); }
fn status_now(f: &F) -> R<bool> {
    let n = f.ui(|s, _| s.next())?; let st = f.sv.git.status(&f.dir).ok();
    // an answer that was asked for earlier must not replace a newer one
    f.ui(move |s, _| { if n > s.status_n && let Some(x) = st { s.status_n = n; if s.status.as_ref() != Some(&x) { s.status = Some(x); s.ver += 1; } } s.linked() })
}

/// After a project was opened: what is known from last time, then fetch and merge, then the first compile.
pub(crate) fn open(f: &F) -> R {
    let linked = status_now(f)?; let mut res = SyncRes::None;
    if linked {
        let pid = f.ui(|s, _| s.project())?; let (d, l) = (disk::load_data(&f.dir, &pid), disk::load_local(&f.dir, &pid));
        f.ui(move |s, c| {
            if s.data.is_none() && let Some(d) = d { s.data = Some(Arc::new(d)); s.live = Live::Cache; } for (r, base, ts) in l { let n = s.next(); s.locals.entry(r).or_insert(disk::Local { base, ts, n }); }
            s.read_settings(c.settings); s.changed(None); s.look(c, false); s.send_soon();          // edits from last time (offline) go out now
        })?;
        res = sync(f, false, true)?;
    }
    f.ui(move |s, _| { s.opening = false; s.out.push(OlAction::Opened); if s.merging() && res != SyncRes::Conflict { conflicts(s); } })
}

// ---------------------------------------------------------------- sync
pub(crate) fn sync_click(s: &mut State) { s.go(|f| sync(f, false, false).map(drop)); }
/// `cont`: goes on after the conflicts were decided. `quiet`: at opening, no "up to date" toast, no token dialog, offline is
/// no error.
pub(crate) fn sync(f: &F, cont: bool, quiet: bool) -> R<SyncRes> {
    if let Some(r) = f.ui(move |s, _| if !s.linked() || s.busy { Some(SyncRes::None) } else if !cont && s.merging() { conflicts(s); Some(SyncRes::Conflict) } else { None })? { return Ok(r); }
    if !f.sv.token.saved() {
        return f.ui(move |s, _| if quiet { s.say(Say::Idle, "Overleaf: no token saved – click the Overleaf button to set one up"); SyncRes::NoToken } else { token(s, move |s| s.go(move |f| sync(f, cont, false).map(drop))); SyncRes::None });
    }
    let not_sent = move |f: &F| f.ui(move |s, _| { if quiet { let w = s.why().to_lowercase(); s.toast(format!("Overleaf: not synced — your suggestions (Review) could not be sent yet: {w}")); } else { s.dlgs.push(Ask::Waiting); } s.say(Say::Idle, "Overleaf: suggestions not sent yet"); SyncRes::Review });
    if !flush(f)? { return not_sent(f); }
    // from here on nothing can be typed: files may change underneath
    let msg = if quiet { "Fetching latest changes from Overleaf…" } else { "Syncing with Overleaf…" };
    if !f.ui(move |s, c| { if s.busy { return false; } s.busy = true; s.lock = msg; s.say(Say::Run, msg); c.docs.set_active(false); true })? { return Ok(SyncRes::None); }
    let r = sync_locked(f, cont, quiet);
    let r = match r { Ok(r) => r, Err(g) => { let _ = f.ui(|s, _| s.busy = false); return Err(g); } };
    if r == SyncRes::Review { return not_sent(f); }
    Ok(r)
}
fn unlock(s: &mut State, c: &mut Cx) { s.busy = false; s.status_n = s.next(); s.status_at = 0.0; c.docs.set_active(true); }
fn sync_locked(f: &F, cont: bool, quiet: bool) -> R<SyncRes> {
    if !f.saved()? { return f.ui(|s, c| { unlock(s, c); s.say(Say::Err, "Overleaf sync failed"); let l = c.docs.failed().join(", "); s.toast(format!("{l} could not be saved — nothing was synced")); SyncRes::Error }); }
    // typed in the moment before the lock: that is sent too
    if !flush(f)? { return f.ui(|s, c| { unlock(s, c); SyncRes::Review }); }
    match f.sv.git.sync(&f.dir) {
        Ok(Synced::Conflict(l)) => { let new = reread(f)?; f.ui(move |s, c| {
            take_over(s, c, new); unlock(s, c); if let Some(x) = &mut s.status { x.merging = true; x.conflicts = l; } s.ver += 1;     // blocks compiling right away
            s.say(Say::Err, "Overleaf: resolve conflicts"); s.out.push(OlAction::FilesChanged); conflicts(s); SyncRes::Conflict
        }) }
        Ok(Synced::Ok { pushed, changed, .. }) => { let new = reread(f)?; let st = f.sv.git.status(&f.dir).ok(); f.ui(move |s, c| {
            take_over(s, c, new); unlock(s, c); if st.is_some() { s.status = st; s.status_at = now_ms() + 20000.0; } s.ver += 1; let n = changed.len();
            let p: Vec<String> = [(n > 0).then(|| format!("{} updated from Overleaf", plural(n, "file"))), (pushed > 0).then(|| "your changes uploaded".into())].into_iter().flatten().collect();
            if !p.is_empty() { s.toast(format!("Overleaf: {}", p.join(", "))); } else if !quiet { s.toast("Overleaf: everything is up to date"); }
            s.say(Say::Ok, "Synced with Overleaf"); if n > 0 { s.out.push(OlAction::FilesChanged); if !quiet { s.out.push(OlAction::Compile); } }
            refresh(s, true); SyncRes::Ok                                                      // local text = Overleaf's text now
        }) }
        Err(e) => { let new = reread(f)?; f.ui(move |s, c| {
            take_over(s, c, new); unlock(s, c);
            if quiet && (e.code == "offline" || e.code == "timeout") { s.say(Say::Idle, "Overleaf: offline – working locally"); s.toast("Overleaf not reachable – working locally. Sync later with the Overleaf button."); return SyncRes::Offline; }
            s.say(Say::Err, "Overleaf sync failed"); s.dlgs.push(Ask::error(e, Some(Box::new(move |s| s.go(move |f| sync(f, cont, false).map(drop)))))); SyncRes::Error
        }) }
    }
}
/// Texts on disk after Git changed files: of the open ones for the editor; the others are only noted, so that they are not
/// marked later as changed by another program. None = deleted.
type New = Vec<(String, Option<Arc<str>>)>;
fn reread(f: &F) -> R<New> {
    let (files, mut open) = f.ui(|_, c| (c.docs.files(), c.docs.iter().map(|x| x.0.clone()).collect::<Vec<_>>()))?;
    for r in rc_project::project_texts(&rc_project::read_tree(&f.dir, false)) { if !open.contains(&r) { let _ = files.load(&r); } }
    Ok(open.drain(..).filter_map(|r| match files.load(&r) { Ok(l) => Some((r, Some(l.text))), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some((r, None)), Err(_) => None }).collect())
}
fn take_over(s: &mut State, c: &mut Cx, new: New) {
    s.look(c, true);
    for (r, t) in new { match t {
        Some(t) => { let Some(was) = c.docs.get(&r).map(|d| d.saved().text()) else { continue }; if *was != *t { c.docs.apply_own(&r, &was, &t); } }
        None => { c.docs.removed(&r); s.out.push(OlAction::CloseFile(r)); }                    // deleted by a colleague
    } }
    s.look(c, false); s.others_stale = true;
}

// ---------------------------------------------------------------- conflicts, token
pub(crate) fn conflicts(s: &mut State) { s.go(|f| { let l = f.sv.git.status(&f.dir).ok(); f.ui(move |s, _| { if let Some(x) = l { let (m, c) = (x.merging, x.conflicts.clone()); s.status_n = s.next(); s.status = Some(x); if (m || !c.is_empty()) && !s.dlgs.iter().any(|d| matches!(d, Ask::Conflict(_))) { s.dlgs.push(Ask::conflict(c)); } } }) }); }
pub(crate) fn token(s: &mut State, then: impl FnOnce(&mut State) + Send + 'static) { s.dlgs.push(Ask::token(Some(Box::new(then)))); }
/// Git must not change files whose text in the editor is not on disk.
fn unsaved(f: &F) -> R { f.ui(|s, c| { let l = c.docs.failed().join(", "); s.toast(format!("{l} could not be saved — nothing was changed")); }) }
/// One file decided in the conflict dialog.
pub(crate) fn resolve(s: &mut State, file: String, ch: Choice) { s.go(move |f| {
    if !f.saved()? { return unsaved(f); } let r = f.sv.git.resolve(&f.dir, &file, ch); let new = reread(f)?;
    f.ui(move |s, c| { take_over(s, c, new); s.out.push(OlAction::FilesChanged); match r {
        Ok(_) => if let Some(d) = s.dlgs.iter_mut().find_map(|d| if let Ask::Conflict(d) = d { Some(d) } else { None }) { d.done.insert(file, match ch { Choice::Mine => "your version kept", Choice::Theirs => "Overleaf’s version taken", Choice::Both => "both kept (Overleaf’s as *.overleaf)", Choice::Manual => "merged by you" }); },
        Err(e) => s.toast(e.message),
    } })
}); }
pub(crate) fn abort(s: &mut State) { s.go(|f| {
    if !f.saved()? { return unsaved(f); } let r = f.sv.git.abort(&f.dir); let new = reread(f)?;
    f.ui(move |s, c| { take_over(s, c, new); s.out.push(OlAction::FilesChanged); match r {
        Ok(_) => { s.dlgs.retain(|d| !matches!(d, Ask::Conflict(_))); s.toast("Sync aborted — your files are as before. Colleagues’ changes stay on Overleaf."); s.say(Say::Idle, "Ready"); if let Some(x) = &mut s.status { x.merging = false; } s.out.push(OlAction::Compile); }
        Err(e) => s.dlgs.push(Ask::error(e, None)),
    } status(s); })
}); }
pub(crate) fn compare(s: &mut State, file: String) { s.go(move |f| match f.sv.git.versions(&f.dir, &file) { Ok(v) => f.ui(move |s, _| s.dlgs.push(Ask::compare(file, v))), Err(e) => f.toast(e.message) }); }

// ---------------------------------------------------------------- sign-in
pub(crate) fn sign_in(f: &F) -> R<bool> {
    f.ui(|s, _| s.say(Say::Idle, "Sign in to Overleaf in the window that opened…"))?; let r = f.sv.sign_in(); let ok = matches!(r, Ok(Some(_)));
    f.ui(move |s, _| { s.toast(sign_in_toast(&r)); if ok { s.say(Say::Ok, "Signed in to Overleaf"); if s.err == Some(Fail::NotSignedIn) { s.err = None; s.send_soon(); } } else { s.say(Say::Idle, "Ready"); } })?; Ok(ok)
}

// ---------------------------------------------------------------- comments and changes from Overleaf
/// `quiet`: no toast when it does not work, and nothing at all while neither marks nor panel are shown.
pub(crate) fn refresh(s: &mut State, quiet: bool) {
    if !s.linked() { return; } if s.loading { s.rev += 1; return; }                              // the running request is repeated
    s.loading = true; s.go(move |f| refresh_now(f, quiet));
}
fn refresh_now(f: &F, quiet: bool) -> R {
    if quiet && !f.ui(|s, c| { let on = s.show || c.panel; if !on { s.loading = false; } on })? { return Ok(()); }
    let pid = f.ui(|s, _| s.project())?; let mut r = Err(Fail::OutOfSync);
    for _ in 0..3 { let rev = f.ui(|s, _| s.rev)?; r = f.sv.web.review(&pid); if f.ui(|s, _| s.rev)? == rev { break; } }   // something was changed from here meanwhile: ask again
    f.ui(move |s, _| {
        s.loading = false;
        match r {
            Ok(d) => { s.data = Some(Arc::new(d)); s.live = Live::Ok; s.detail.clear(); s.save_data(); }
            Err(e) => {
                s.live = match e.code() { "notsignedin" => Live::NotSignedIn, "unreachable" => Live::Unreachable, _ => Live::Failed }; s.detail = e.detail().into();
                if !quiet { s.toast(match s.live { Live::NotSignedIn => "Sign in to Overleaf to see comments and changes (Settings → Overleaf)".into(), Live::Unreachable => "Overleaf is not reachable right now".into(), _ if s.detail.is_empty() => "Overleaf did not answer as expected".to_string(), _ => s.detail.clone() }); }
            }
        }
        s.changed(None);
    })
}

// ---------------------------------------------------------------- Review mode
/// Sends what is waiting, file by file. true = nothing is waiting any more.
pub(crate) fn flush(f: &F) -> R<bool> {
    let _one = f.sends.lock();
    let (pid, rels) = f.ui(|s, _| { s.send_at = None; s.first = None; (s.project(), if s.linked() { s.locals.keys().cloned().collect::<Vec<_>>() } else { vec![] }) })?;
    let mut fail = None;
    for rel in rels {
        let k = rel.clone(); let Some(e) = f.ui(move |s, _| s.locals.get(&k).cloned())? else { continue };
        let text = f.text(&rel)?; let Some(text) = text.filter(|t| **t != *e.base) else {           // file gone, or nothing left
            f.ui(move |s, _| { if s.locals.get(&rel).is_some_and(|l| l.n == e.n) { s.locals.remove(&rel); s.save_local(); s.others_stale = true; s.ver += 1; } })?; continue
        };
        let k = rel.clone(); f.ui(move |s, _| { s.sending = k; s.ver += 1; })?;
        let r = f.sv.web.track(&pid, &rel, &e.base, &text); let disk = f.disk(&rel);
        let ok = f.ui(move |s, c| {
            s.sending.clear(); s.ver += 1; let mine = s.locals.get(&rel).is_some_and(|l| l.n == e.n);
            match r {
                Err(x) if x.code() == "gone" => {                                                // a new file: uploaded by the next sync as it is
                    if mine { s.locals.remove(&rel); s.save_local(); s.others_stale = true; } s.toast(format!("{rel} is not on Overleaf yet — it will be uploaded with the next sync")); None
                }
                Err(x) => Some(x),
                Ok(r) => {
                    if mine {
                        s.look(c, true); let now = c.docs.get(&rel).map(|d| d.buf.snapshot().text()).or(disk); let n = s.next();
                        if now.as_deref() == Some(&*text) { s.locals.remove(&rel); } else if let Some(l) = s.locals.get_mut(&rel) { l.base = text.into(); l.n = n; }
                        s.save_local(); if c.docs.get(&rel).is_none() { s.others_stale = true; }
                    }
                    if r.conflicts > 0 { s.toast(format!("Some of your changes in {} overlap a colleague's — they are in Overleaf as suggestions, please check", util::base_name(&rel))); }
                    if r.back.is_some() || r.sent > 0 { s.got(&rel, r.back); } s.look(c, true); None
                }
            }
        })?;
        if ok.is_some() { fail = ok; break; }
    }
    f.ui(move |s, _| {
        s.retry_at = None;
        match &fail {
            Some(Fail::NotSignedIn) => if s.data.is_some() { s.live = Live::NotSignedIn; }
            Some(_) => { s.retry += 1; s.retry_at = Some(now_ms() + 1000.0 * f64::from((10 << s.retry.min(4)).min(120))); }
            None => { s.retry = 0; if !s.locals.is_empty() { s.send_soon(); } }
        }
        s.err = fail; s.ver += 1; s.err.is_none() && s.locals.is_empty()
    })
}
fn set_ol_mode(s: &mut State, c: &mut Cx, on: bool) {
    if !c.settings.ol_mode.is_object() { c.settings.ol_mode = serde_json::json!({}); } let m = c.settings.ol_mode.as_object_mut().unwrap();
    if on { m.insert(s.dir.clone(), "review".into()); } else { m.remove(&s.dir); } s.out.push(OlAction::SaveSettings); s.read_settings(c.settings); s.ver += 1;
}
pub(crate) fn set_mode(s: &mut State, review: bool) { if !s.linked() || s.busy || review == s.review { return; } s.go(move |f| set_mode_now(f, review)); }
fn set_mode_now(f: &F, review: bool) -> R {
    if review {
        f.ui(|s, c| { set_ol_mode(s, c, true); s.toast("Review: your changes are now suggestions (tracked changes) in Overleaf"); })?;
        if f.sv.account() == rc_dialogs::Account::SignedOut && f.confirm("Sign in to Overleaf", "In Review mode rustyCortex sends your changes to Overleaf as tracked changes. For that it needs your Overleaf sign-in (once, in a window of overleaf.com). Until then your changes are kept and marked in the editor.", "Sign in…")? { sign_in(f)?; }
        return f.ui(|s, _| if !s.is_live() { refresh(s, true); });
    }
    // what is waiting is sent first; if that is not possible the user decides
    if !flush(f)? {
        let (n, why) = f.ui(|s, _| (s.waiting(), s.why().to_lowercase()))?;
        if n > 0 && !f.confirm("Your suggestions are not on Overleaf yet", format!("Your changes in {} could not be sent as tracked changes ({}). If you switch to Edit now they become normal edits and are uploaded with the next sync — not as suggestions. Otherwise stay in Review: they are sent as soon as Overleaf is reachable.", plural(n, "file"), if why.is_empty() { "not sent yet" } else { &why }), "Make them normal edits")? { return Ok(()); }
        f.ui(|s, _| s.fold())?;
    }
    f.ui(|s, c| { set_ol_mode(s, c, false); s.toast("Edit: your changes are normal edits again (uploaded with the next sync)"); })
}
/// A change of a text by ourselves that is no suggestion: places in the text now.
fn put(f: &F, rel: &str, e: Vec<(Pos, Pos, String)>) -> R {
    if e.is_empty() { return Ok(()); } let (r, l) = (rel.to_string(), e.clone());
    let open = f.ui(move |s, c| { s.look(c, true); let Some(d) = c.docs.get_mut(&r) else { return false }; let l = l.into_iter().map(|(a, b, t)| { let (a, b) = (d.buf.offset(a), d.buf.offset(b)); Edit { range: a..b, text: t } }).collect(); d.buf.break_undo(); d.buf.edit(l, None); d.buf.break_undo(); s.look(c, false); s.out.push(OlAction::Changed(r)); true })?;
    if open { return Ok(()); }
    let files = f.ui(|_, c| c.docs.files())?; let _ = files.edit(rel, |t| { let n = rc_text::review::Lines::new(t); let mut e: Vec<_> = e.into_iter().map(|(a, b, x)| (n.off(a), n.off(b), x)).collect(); e.sort_by_key(|x| std::cmp::Reverse(x.0)); let mut t = t.to_string(); for (a, b, x) in e { t.replace_range(a..b, &x); } Some(t) }); f.ui(|s, _| s.others_stale = true)
}
/// Undoes these changes in the text: added text goes, removed text comes back.
fn undo(l: &[Item]) -> Vec<(Pos, Pos, String)> { let mut l: Vec<&Item> = l.iter().collect(); l.sort_by_key(|i| (i.at, i.p)); l.into_iter().filter_map(|i| { let (a, b) = i.at?; Some(if i.kind == ReviewKind::Ins { (a, b, String::new()) } else { (a, a, i.text.clone()) }) }).collect() }
fn by_file(l: Vec<Item>) -> BTreeMap<String, Vec<Item>> { let mut m: BTreeMap<String, Vec<Item>> = BTreeMap::new(); for i in l { m.entry(i.rel.clone()).or_default().push(i); } m }
/// Rejects own edits that are not on Overleaf yet.
fn revert_own(f: &F, l: Vec<Item>) -> R {
    let n = l.len(); for (rel, l) in by_file(l) { put(f, &rel, undo(&l))?; }
    f.ui(move |s, _| { s.send_soon(); s.toast(format!("{} undone", plural(n, "change"))); })
}
/// Accepts own edits: they become part of the text before, i.e. normal edits that go up with the next Git sync.
fn accept_own(f: &F, l: Vec<Item>) -> R {
    let n = l.len();
    for (rel, l) in by_file(l) {
        let text = f.text(&rel)?;
        f.ui(move |s, c| {
            let Some(e) = s.locals.get(&rel) else { return }; let mut at: BTreeMap<usize, (&Item, bool, bool)> = BTreeMap::new(); for i in &l { let x = at.entry(i.bp).or_insert((i, false, false)); if i.kind == ReviewKind::Ins { x.1 = true; } else { x.2 = true; } }
            let mut b = e.base.to_string(); for (p, (i, ins, del)) in at.into_iter().rev() { if !b.get(p..).is_some_and(|t| t.starts_with(&i.d)) { continue; } b.replace_range(p..p + i.d.len(), &format!("{}{}", if ins { &i.i } else { "" }, if del { "" } else { &i.d })); }
            if text.as_deref() == Some(&*b) { s.locals.remove(&rel); } else { let n = s.next(); let l = s.locals.get_mut(&rel).unwrap(); l.base = b.into(); l.n = n; } s.save_local(); s.others_stale = true; s.look(c, true); s.ver += 1;
        })?;
    }
    f.toast(format!("{} accepted — uploaded as a normal edit with the next sync", plural(n, "change")))
}

// ---------------------------------------------------------------- accept, reject
fn own_and_other(l: Vec<Item>) -> (Vec<Item>, Vec<Item>) { l.into_iter().filter(|i| !i.comment()).partition(|i| i.local) }
/// Accepting leaves the text as it is, so no sync is needed.
pub(crate) fn accept(s: &mut State, l: Vec<Item>) { let l: Vec<Item> = l.into_iter().filter(|i| s.can_edit(i)).collect(); if !l.is_empty() { s.go(move |f| accept_now(f, l)); } }
fn accept_now(f: &F, l: Vec<Item>) -> R {
    let (own, l) = own_and_other(l); if !own.is_empty() { accept_own(f, own)?; } if l.is_empty() { return Ok(()); }
    let pid = f.ui(|s, _| s.project())?; let mut n = 0;
    for (rel, l) in by_file(l) {
        let ids: Vec<String> = l.into_iter().map(|i| i.key).collect(); let Some(doc) = doc_id(f, &rel)? else { continue };
        if let Err(e) = f.sv.web.accept(&pid, &doc, &ids) { f.ui(move |s, _| s.fail(&e, "Not accepted"))?; break; }
        n += ids.len(); f.ui(move |s, _| s.drop_changes(&rel, &ids))?;
    }
    f.ui(move |s, _| { if n > 0 { s.save_data(); s.toast(format!("{} accepted", plural(n, "change"))); } refresh(s, true); })
}
fn doc_id(f: &F, rel: &str) -> R<Option<String>> { let r = rel.to_string(); f.ui(move |s, _| s.data.as_ref().and_then(|d| d.files.get(&r)).map(|x| x.doc_id.clone())) }
pub(crate) fn reject(s: &mut State, l: Vec<Item>) {
    let l: Vec<Item> = l.into_iter().filter(|i| s.can_edit(i)).collect(); if l.is_empty() || s.rejecting { return; } s.rejecting = true;
    s.go(move |f| { let r = reject_now(f, l); f.ui(|s, _| s.rejecting = false)?; r });
}
fn reject_now(f: &F, l: Vec<Item>) -> R {
    let (own, l) = own_and_other(l); if !own.is_empty() { revert_own(f, own)?; } let Some(rel) = l.first().map(|i| i.rel.clone()) else { return Ok(()) };
    let l: Vec<Item> = l.into_iter().filter(|i| i.rel == rel).collect(); let ids: Vec<String> = l.iter().map(|i| i.key.clone()).collect(); let n = ids.len();
    let Some(doc) = doc_id(f, &rel)? else { return Ok(()) }; let (pid, live) = f.ui(|s, _| (s.project(), s.review))?;
    if live {
        let r = rel.clone(); if !flush(f)? && let Some(w) = f.ui(move |s, _| s.locals.contains_key(&r).then(|| s.why().to_lowercase()))? { return f.toast(format!("Not rejected — your own changes in this file could not be sent to Overleaf yet ({w})")); }
    } else if !synced(f, "They have to be uploaded before a change can be rejected, because rejecting changes the text.")? { return Ok(()); }
    f.ui(|s, _| s.say(Say::Run, "Rejecting in Overleaf…"))?;
    let r = match f.sv.web.reject(&pid, &doc, &ids) { Ok(r) => r, Err(e) => return f.ui(move |s, _| { s.say(Say::Err, "Not rejected"); s.fail(&e, "Not rejected"); if e.code() == "gone" { refresh(s, true); } }) };
    if live {                                                                                     // the editor does the same at once; no Git sync
        let k = ids.clone(); let now: Vec<Item> = f.ui(move |s, _| k.iter().filter_map(|i| s.find(&format!("t:{i}")).cloned()).collect())?; put(f, &rel, undo(&now))?;
        return f.ui(move |s, _| { s.drop_changes(&rel, &ids); s.toast(format!("{} rejected", plural(n, "change"))); s.say(Say::Ok, "Rejected in Overleaf"); refresh(s, true); s.out.push(OlAction::CompileSoon); });
    }
    let k = rel.clone(); f.ui(move |s, _| s.drop_changes(&k, &ids))?;
    // fetch the new text through the normal sync; Overleaf's Git side can be a moment behind
    let mut done = false; for i in 0..3 { if i > 0 { f.sleep(2500); } let x = sync(f, false, true)?; done = f.disk(&rel).as_deref() == Some(&r.text); if done || x != SyncRes::Ok { break; } }
    f.ui(move |s, _| { s.toast(if done { format!("{} rejected", plural(n, "change")) } else { "Rejected in Overleaf — sync once more in a moment to get the new text".into() }); s.say(Say::Ok, "Rejected in Overleaf"); if done { s.out.push(OlAction::Compile); } })
}
/// Folder and Overleaf must hold the same text before something changes the text there.
fn synced(f: &F, why: &'static str) -> R<bool> {
    f.saved()?; if !status_now(f)? { return Ok(false); }
    let Some((merging, n)) = f.ui(|s, _| (!s.busy).then(|| s.status.as_ref().map(|x| (x.merging, x.local_changes + x.unpushed))).flatten())? else { return Ok(false) };
    if merging { f.ui(|s, _| conflicts(s))?; return Ok(false); } if n == 0 { return Ok(true); }
    Ok(f.confirm("Sync with Overleaf first?", format!("You have changes that are not on Overleaf yet. {why}"), "Sync and continue")? && sync(f, false, false)? == SyncRes::Ok)
}
/// "Accept all" / "Reject all" of a file or (`None`) of the project, with the filters of the panel.
pub(crate) fn bulk(s: &mut State, rel: Option<String>, yes: bool) {
    let l: Vec<Item> = rel.iter().cloned().chain(if rel.is_none() { s.files() } else { vec![] }).flat_map(|r| s.items(&r).into_iter().filter(|i| !i.comment() && s.pass(i) && s.can_edit(i)).cloned().collect::<Vec<_>>()).collect(); if l.is_empty() { return; }
    let w = plural(l.len(), "change"); let only = if s.fa.is_empty() { "" } else { ", only the selected author" }; let place = rel.as_ref().map_or("In all files".into(), |r| format!("In {r}"));
    s.go(move |f| if yes {
        if f.confirm(format!("Accept {w}?"), format!("{place}{only}. The text stays as it is; the change marks disappear in Overleaf for everyone. This cannot be undone."), "Accept all")? { accept_now(f, l) } else { Ok(()) }
    } else if f.confirm(format!("Reject {w}?"), format!("{place}{only}: inserted text is removed and deleted text comes back, in Overleaf for everyone."), "Reject all")? { f.ui(move |s, _| reject(s, l)) } else { Ok(()) });
}

// ---------------------------------------------------------------- comments
/// Shown at once, taken back with a message if Overleaf refuses. true = accepted.
fn thread(f: &F, a: ThreadAction, change: impl FnOnce(&mut Threads) + Send + 'static, what: &'static str) -> R<bool> {
    use ThreadAction::*; let id = match &a { Reply { thread, .. } | Edit { thread, .. } | DeleteMessage { thread, .. } | Resolve { thread, .. } | Reopen { thread, .. } | DeleteThread { thread, .. } => thread.clone() }; let k = id.clone();
    let Some((old, users, pid)) = f.ui(move |s, _| { if !s.can_comment() { return None; } let old = s.data.as_ref()?.threads.get(&k)?.clone(); change(s.threads()?); s.rev += 1; s.pend += 1; s.ver += 1; Some((old, s.data.as_ref()?.users.clone(), s.project())) })? else { return Ok(false) };
    let r = f.sv.web.thread(&pid, &a, &users);
    f.ui(move |s, _| {
        s.pend -= 1; s.rev += 1; s.ver += 1;
        match r {
            Ok(t) => { if let Some(t) = t && s.pend == 0 && let Some(x) = s.threads() { *x = t; } s.save_data(); true }
            Err(e) => { if let Some(x) = s.threads() { x.insert(id, old); } s.fail(&e, what); false }
        }
    })
}
pub(crate) fn reply(s: &mut State, id: String) {
    let text = s.draft.get(&id).map(|t| t.trim().to_string()).unwrap_or_default(); if text.is_empty() || !s.can_comment() { return; } s.draft.remove(&id); let m = s.my_message(&text);
    s.go(move |f| { let k = id.clone(); let ok = thread(f, ThreadAction::Reply { thread: id.clone(), content: text.clone() }, move |t| if let Some(t) = t.get_mut(&k) { t.messages.push(m); }, "Reply not sent")?; if ok { return Ok(()); } f.ui(move |s, _| { s.draft.entry(id).or_insert(text); s.ver += 1; }) });
}
pub(crate) fn edit_ok(s: &mut State) {
    let Some(e) = s.edit.take_if(|e| !e.text.trim().is_empty()) else { return }; s.ver += 1; let (thr, msg, text) = (e.thread.clone(), e.message.clone(), e.text.trim().to_string());
    s.go(move |f| { let (k, m, t) = (thr.clone(), msg.clone(), text.clone()); let ok = thread(f, ThreadAction::Edit { thread: thr, message: msg, content: text }, move |x| if let Some(x) = x.get_mut(&k).and_then(|x| x.messages.iter_mut().find(|x| x.id == m)) { x.content = t; }, "Comment not changed")?; if ok { return Ok(()); } f.ui(move |s, _| if s.edit.is_none() { s.edit = Some(e); s.ver += 1; }) });
}
pub(crate) fn resolve_thread(s: &mut State, i: &Item, on: bool) {
    let (id, rel, me) = (i.key.clone(), i.rel.clone(), s.my_message("").author);
    s.go(move |f| { let Some(doc) = doc_id(f, &rel)? else { return Ok(()) }; let k = id.clone(); let a = if on { ThreadAction::Resolve { thread: id, doc } } else { ThreadAction::Reopen { thread: id, doc } };
        thread(f, a, move |t| if let Some(t) = t.get_mut(&k) { t.resolved = on; t.resolved_at = on.then(|| now_ms() as i64); t.resolved_by = if on { me } else { String::new() }; }, if on { "Not resolved" } else { "Not reopened" }).map(drop) });
}
pub(crate) fn delete_thread(s: &mut State, i: &Item) {
    let n = s.data.as_ref().and_then(|d| d.threads.get(&i.key)).map_or(0, |t| t.messages.len()); let (id, rel) = (i.key.clone(), i.rel.clone());
    s.go(move |f| { let more = match n { 0 | 1 => String::new(), n => format!(" and its {} repl{}", n - 1, if n == 2 { "y" } else { "ies" }) };
        if !f.confirm("Delete this comment?", format!("The comment{more} will be deleted in Overleaf for everyone. This cannot be undone."), "Delete")? { return Ok(()); }
        let Some(doc) = doc_id(f, &rel)? else { return Ok(()) }; let k = id.clone(); thread(f, ThreadAction::DeleteThread { thread: id, doc }, move |t| { t.remove(&k); }, "Comment not deleted").map(drop) });
}
pub(crate) fn delete_message(s: &mut State, thr: String, msg: String) {
    s.go(move |f| { if !f.confirm("Delete this reply?", "It will be deleted in Overleaf for everyone. This cannot be undone.", "Delete")? { return Ok(()); }
        let (k, m) = (thr.clone(), msg.clone()); thread(f, ThreadAction::DeleteMessage { thread: thr, message: msg }, move |t| if let Some(t) = t.get_mut(&k) { t.messages.retain(|x| x.id != m); }, "Reply not deleted").map(drop) });
}
/// New comment on the selected text: opens the card in the panel.
pub(crate) fn new_comment(s: &mut State, c: &mut Cx) {
    if !s.linked() { return s.toast("Comments need a project that is connected to Overleaf"); }
    let Some((rel, d)) = c.cur.and_then(|r| Some((r, c.docs.get(r).filter(|d| !d.buf.sel.is_empty())?))) else { return s.toast("Select the text you want to comment on first") };
    if s.is_live() && !s.can_comment() { return s.toast("Your Overleaf account may only read this project"); }
    let (at, seen) = (Some(d.buf.sel.range()), d.buf.snapshot()); let n = s.next(); s.compose = Some(Compose { rel: rel.into(), at, seen, text: String::new(), busy: false, n }); s.tab = Tab::File; s.ver += 1; s.focus = Some("new".into()); s.scroll_to = Some("new".into());
    if !c.panel { s.out.push(OlAction::ShowPanel(true)); }
}
pub(crate) fn comment(s: &mut State) {
    let Some(c) = s.compose.as_mut().filter(|c| !c.busy && !c.text.trim().is_empty()) else { return }; c.busy = true; s.ver += 1; let (n, rel, content) = (c.n, c.rel.clone(), c.text.trim().to_string());
    s.go(move |f| { let r = comment_now(f, n, &rel, content); f.ui(move |s, _| { if let Some(c) = s.compose.as_mut().filter(|c| c.n == n) { c.busy = false; } s.ver += 1; })?; if let Some(m) = r? { f.toast(m)?; } Ok(()) });
}
/// Err(Gone) also ends it when the card was closed meanwhile.
fn comment_now(f: &F, n: u64, rel: &str, content: String) -> R<Option<String>> {
    let pid = f.ui(|s, _| s.project())?;
    for again in [false, true] {
        let r = rel.to_string(); if f.ui(move |s, _| s.locals.contains_key(&r))? { flush(f)?; }                    // the text may contain your own new words
        let Some((text, at)) = f.ui(move |s, c| { s.look(c, true); s.compose.as_ref().filter(|c| c.n == n).map(|c| (c.seen.text(), c.at)) })? else { return Ok(None) };
        let l = rc_text::review::Lines::new(&text); let Some((a, b)) = at.map(|(a, b)| (l.off(a), l.off(b))).filter(|(a, b)| a < b) else { return Ok(Some("The text for this comment was removed".into())) };
        match f.sv.web.comment(&pid, rel, &text, a, &text[a..b], &content) {
            Ok(r) => { let rel = rel.to_string(); return f.ui(move |s, _| {
                if s.compose.as_ref().is_some_and(|c| c.n == n) { s.compose = None; } s.rev += 1; s.sel = format!("c:{}", r.thread); s.toast("Comment added in Overleaf");
                // shown at once like every other comment; the refresh afterwards brings Overleaf's own copy
                if r.back.is_some() && s.data.is_some() { let m = s.my_message(&content); if let Some(t) = s.threads() { t.insert(r.thread, Thread { messages: vec![m], ..Default::default() }); } s.got(&rel, r.back); }
                refresh(s, true); None
            }); }
            Err(Fail::OutOfSync) if again => return Ok(Some("Your text still differs from Overleaf — sync and try again".into())),
            Err(Fail::OutOfSync) => if !f.confirm("Sync with Overleaf first?", "This file differs from Overleaf. It has to be the same there, so the comment ends up at the right place.", "Sync and comment")? || sync(f, false, false)? != SyncRes::Ok { return Ok(None); },
            Err(e) => return f.ui(move |s, _| { s.fail(&e, "Comment not added"); None }),
        }
    }
    Err(Gone)
}
/// Panel → editor.
pub(crate) fn go_to(s: &mut State, id: String) {
    s.select(&id, false); let Some(rel) = s.find(&id).map(|i| i.rel.clone()) else { return };
    s.go(move |f| {
        if !f.dir.join(&rel).exists() { return f.toast(format!("{rel} does not exist in this folder — sync with Overleaf first")); }
        let (r, t0) = (rel.clone(), now_ms()); f.out(OlAction::OpenFile(rel.clone()))?;
        if !f.wait(move |_, c| if c.docs.get(&r).is_some() && c.cur == Some(&r) { Some(true) } else if now_ms() - t0 > 10000.0 { Some(false) } else { c.ctx.request_repaint_after(std::time::Duration::from_millis(100)); None })? { return Ok(()); }
        f.ui(move |s, c| { s.look(c, true); match s.find(&id).map(|i| i.at) { None => {} Some(None) => s.toast("This text was changed or removed in your version"), Some(Some((a, b))) => { s.out.push(OlAction::Select { rel, a, b }); s.select(&id, false); } } })
    });
}

// ---------------------------------------------------------------- export, close
pub(crate) fn export(s: &mut State) {
    let Some(d) = s.data.clone() else { return }; let name = format!("{} review.csv", s.name);
    s.go(move |f| {
        let p = rc_dialogs::Pick::Save { title: "Export comments and changes".into(), start: f.dir.parent().unwrap_or(&f.dir).into(), name, kind: "CSV table".into(), ext: vec!["csv".into()] };
        let Some(p) = f.sv.sys.pick(&p) else { return Ok(()) };
        match rc_core::fsio::write(&p, rc_overleaf::model::csv(&d).as_bytes()) { Ok(()) => f.toast(format!("Saved: {}", rc_core::paths::tilde(&rc_core::paths::norm(&p)))), Err(e) => f.toast(format!("Export failed: {e}")) }
    });
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CloseAnswer { Cancel, Close, Sync, Resolve }
/// Before the project closes: everything is saved and waiting suggestions go out; what is left asks.
pub(crate) fn close(f: &F) -> R { let r = close_now(f)?; if r { let w = f.ui(|s, _| s.writer.as_ref().map(|w| w.flush()))?; if let Some(w) = w { let _ = w.recv(); } } f.out(OlAction::MayClose(r)) }
fn close_now(f: &F) -> R<bool> {
    f.wait(|s, _| (!s.busy).then_some(()))?;                                                      // a sync that runs comes to its end first
    f.saved()?; if f.ui(|s, _| s.waiting() > 0)? { flush(f)?; } if !status_now(f)? { return Ok(true); }
    let left = |f: &F| f.ui(|s, _| s.status.as_ref().map_or((false, 0), |x| (x.merging, if x.local_changes > 0 { x.local_changes } else { x.unpushed })));
    let (merging, n) = left(f)?; if !merging && n == 0 { return Ok(true); }
    let (tx, rx) = std::sync::mpsc::channel(); f.ui(move |s, _| s.dlgs.push(Ask::Close { merging, n, tx }))?;
    Ok(match rx.recv().map_err(|_| Gone)? {
        CloseAnswer::Cancel => false, CloseAnswer::Close => true, CloseAnswer::Resolve => { f.ui(|s, _| conflicts(s))?; false }
        CloseAnswer::Sync => { sync(f, false, false)?; status_now(f)?; f.ui(|s, _| s.status.as_ref().is_some_and(|x| !x.merging && x.last_error.is_none() && x.local_changes + x.unpushed == 0))? }
    })
}
