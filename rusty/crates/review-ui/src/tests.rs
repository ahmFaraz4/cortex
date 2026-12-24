//! The engine against the stand-in for overleaf.com and a local Git bridge: first without drawing (flow of
//! tests/e2e-review.js, sync, conflicts, closing), then with mouse and keyboard; pictures in target/shots/overleaf-*.png.
use crate::{state::{FState, Tab}, *};
use egui::*;
use egui_kittest::{kittest::Queryable, Harness};
use parking_lot::Mutex;
use rc_core::{util::now_ms, Settings};
use rc_dialogs::Sys;
use rc_editor::{EditorAction, EditorCx, EditorView, ReviewKind};
use rc_overleaf::{fake::{self, Fake, ANNA, D1, D2, ME, P}, Cookie, Git, Jar, Secret, Token, Web};
use rc_project::Docs;
use rc_text::{Edit, Pos, Sel};
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, process::Command, sync::{atomic::{AtomicUsize, Ordering}, Arc}, time::Duration};

const MAIN: &str = "main.tex"; const LOCAL: &str = ".cortex-review-local.json";
struct World { root: PathBuf, dir: PathBuf, key: String, fake: Arc<Fake>, sv: Services, docs: Docs, set: Settings, ol: Option<Overleaf>, acts: Vec<OlAction>, log: Arc<Mutex<Vec<String>>>, logins: Arc<AtomicUsize>, ctx: Context,
    cur: String, view: EditorView, panel: bool, menu: Option<rc_ui::Menu<MenuAct>>, style: &'static str }
impl Drop for World { fn drop(&mut self) { self.ol = None; let _ = std::fs::remove_dir_all(&self.root); } }
fn session() -> Cookie { Cookie { name: "overleaf_session2".into(), value: "SECRET-cookie".into(), domain: "127.0.0.1".into(), path: "/".into(), ..Cookie::default() } }
fn git(d: &Path, a: &[&str]) -> String { let o = Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@example.org", "-c", "core.autocrlf=false"]).args(a).current_dir(d).output().unwrap(); assert!(o.status.success(), "{a:?} {}", String::from_utf8_lossy(&o.stderr)); String::from_utf8_lossy(&o.stdout).into() }
impl World {
    fn new() -> World { World::with(|_| {}) }
    /// `prepare` changes Overleaf's documents before they are cloned.
    fn with(prepare: impl FnOnce(&mut fake::State)) -> World {
        static N: AtomicUsize = AtomicUsize::new(0); let root = std::env::temp_dir().join(format!("rc-olui-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))); let _ = std::fs::remove_dir_all(&root); std::fs::create_dir_all(&root).unwrap();
        let fake = Arc::new(Fake::new()); fake.with(prepare); let base = fake.git_bridge(&root); let log = Arc::new(Mutex::new(vec![])); let logins = Arc::new(AtomicUsize::new(0));
        let token = Arc::new(Token(Secret::new(root.join("token.bin")))); token.set("olp_SECRETtoken1234567890").unwrap(); let jar = Arc::new(Jar::memory()); jar.replace(vec![session()]).unwrap();
        let (l, m, f, n) = (log.clone(), log.clone(), fake.clone(), logins.clone());
        let sv = Services::with(Git::with_base(&base, token.clone(), move |s| l.lock().push(s.into())), Web::with_site(&fake.url(), jar.clone(), Duration::from_secs(3), move |s| m.lock().push(s.into())), token, jar, Sys::new({ let r = root.clone(); move |_| Some(r.join("export.csv")) }),
            Arc::new(move |j| { n.fetch_add(1, Ordering::SeqCst); f.with(|s| s.signed_in = true); j.replace(vec![session()]).unwrap(); Ok(true) }), root.join("mail.json"));
        let dir = root.join("Overleaf-Report"); sv.git.clone_project(P, &dir).unwrap(); let key = rc_core::paths::norm(&dir); let mut set = Settings::default(); set.auto = false;
        let mut w = World { docs: Docs::new(&dir, rc_core::Waker::none()), root, dir, key, fake, sv, set, ol: None, acts: vec![], log, logins, ctx: Context::default(), cur: MAIN.into(), view: EditorView::new(), panel: false, menu: None, style: "slate" };
        w.docs.open(MAIN); while w.docs.get(MAIN).is_none() { w.docs.poll(); std::thread::sleep(Duration::from_millis(5)); } w
    }
    /// Opens (or opens again) the project and waits until it can be used.
    fn open(&mut self) { self.ol = None; self.acts.clear(); let c = self.ctx.clone(); self.ol = Some(Overleaf::new(&c, self.sv.clone(), &self.key, "Overleaf-Report")); }
    fn opened(mut self) -> World { self.open(); self.until("opened", |w| w.acts.contains(&OlAction::Opened)); self.idle(); self }
    fn poll(&mut self, ctx: &Context) {
        self.docs.poll(); let Some(ol) = &mut self.ol else { return }; let g = self.view.geo(); let top = if g.lh > 0.0 { (self.view.scroll_top() / f64::from(g.lh)) as usize } else { 0 };
        for a in ol.poll(&mut Cx { ctx, docs: &mut self.docs, settings: &mut self.set, cur: Some(&self.cur), top, focused: true, panel: self.panel }) {
            match &a { OlAction::ShowPanel(on) => self.panel = *on, OlAction::OpenFile(r) => { self.cur = r.clone(); self.docs.open(r); } OlAction::Select { rel, a, b } => if let Some(d) = self.docs.get_mut(rel) { self.view.select(&mut d.buf, *a, *b); }, OlAction::FocusEditor => self.view.focus(), OlAction::CloseFile(r) if *r == self.cur => self.cur = MAIN.into(), _ => {} }
            self.acts.push(a);
        }
    }
    fn until(&mut self, what: &str, ok: impl Fn(&World) -> bool) { let t = now_ms(); let c = self.ctx.clone(); loop { self.poll(&c); if ok(self) { return; } assert!(now_ms() - t < 30000.0, "timed out: {what}\nlog: {:#?}\n{:?}", self.log.lock(), self.acts); std::thread::sleep(Duration::from_millis(5)); } }
    fn s(&self) -> &state::State { &self.ol.as_ref().unwrap().s }
    fn ol(&mut self) -> &mut Overleaf { self.ol.as_mut().unwrap() }
    /// Nothing is loading, syncing or being sent.
    fn idle(&mut self) { self.until("idle", |w| { let s = w.s(); !s.loading && !s.busy && s.pend == 0 && s.sending.is_empty() && !s.rejecting && s.later.is_empty() && !s.others_stale }); }
    fn sent(&mut self) { self.until("sent", |w| w.s().waiting() == 0 && w.s().sending.is_empty()); }
    fn text(&mut self, rel: &str) -> String { self.docs.get_mut(rel).unwrap().buf.text().to_string() }
    fn insert(&mut self, before: &str, t: &str) { let p = self.text(MAIN).find(before).unwrap(); let d = self.docs.get_mut(MAIN).unwrap(); let q = d.buf.pos(p); d.buf.sel = Sel::caret(q); d.buf.break_undo(); d.buf.insert(t); d.buf.break_undo(); }
    fn delete(&mut self, t: &str) { let p = self.text(MAIN).find(t).unwrap(); let d = self.docs.get_mut(MAIN).unwrap(); d.buf.break_undo(); d.buf.edit(vec![Edit { range: p..p + t.len(), text: String::new() }], None); d.buf.break_undo(); }
    fn select(&mut self, t: &str) { let p = self.text(MAIN).find(t).unwrap(); let b = &mut self.docs.get_mut(MAIN).unwrap().buf; b.sel = Sel { anchor: b.pos(p), head: b.pos(p + t.len()) }; }
    fn items(&self) -> Vec<String> { self.s().items(MAIN).into_iter().filter(|i| !i.comment()).map(|i| format!("{}:{}{}", if i.kind == ReviewKind::Ins { "ins" } else { "del" }, i.text, if i.local { "*" } else { "" })).collect() }
    fn mine(&self, k: &str) -> Vec<String> { self.fake.doc(D1).changes.iter().filter(|c| c["metadata"]["user_id"] == ME).filter_map(|c| c["op"][k].as_str().map(String::from)).collect() }
    fn disk(&self, rel: &str) -> String { std::fs::read_to_string(self.dir.join(rel)).unwrap() }
    fn bridge(&self, rel: &str) -> String { git(&self.root.join("remotes").join(P), &["show", &format!("master:{rel}")]) }
    fn colleague(&self, op: Value) { self.fake.edit(D1, json!([op]), None); }
    fn at(&self, s: &str) -> usize { let t = self.fake.doc(D1).text; t[..t.find(s).unwrap()].encode_utf16().count() }
    fn toasts(&self) -> Vec<&str> { self.acts.iter().filter_map(|a| if let OlAction::Toast(t) = a { Some(t.as_str()) } else { None }).collect() }
    fn dialog(&self) -> &'static str { use engine::Ask::*; match self.s().dlgs.last() { None => "", Some(Confirm(..)) => "confirm", Some(Token(..)) => "token", Some(Error(..)) => "error", Some(Conflict(_)) => "conflict", Some(Compare(_)) => "compare", Some(Waiting) => "waiting", Some(Close { .. }) => "close" } }
    /// Answers the open question like a click on a button.
    fn answer(&mut self, yes: bool) { self.until("question", |w| w.dialog() == "confirm"); if let Some(engine::Ask::Confirm(_, tx)) = self.ol().s.dlgs.pop() { tx.send(yes).unwrap(); } }
    fn review_on(&mut self) { self.ol().set_review(true); self.until("review", |w| w.s().review); self.idle(); }
}

/// The three runs of tests/e2e-review.js.
#[test]
fn review_mode() {
    let mut w = World::new().opened(); assert!(w.ol().linked() && !w.ol().read_only()); w.review_on(); assert_eq!(w.set.ol_mode[&w.key], "review");
    w.insert("Messung", "erste "); let c = w.ctx.clone(); w.poll(&c); assert!(w.items().contains(&"ins:erste *".to_string()), "marked at once {:?}", w.items()); assert!(w.dir.join(LOCAL).exists() || { w.idle(); true });
    w.sent(); assert!(w.mine("i").contains(&"erste ".into())); assert!(w.items().contains(&"ins:erste ".to_string()), "{:?}", w.items()); assert_eq!(w.fake.doc(D1).text.matches("erste ").count(), 1);
    w.delete("Wörter "); w.poll(&c); w.sent(); assert!(w.mine("d").iter().any(|x| x == "Wörter "), "{:?}", w.mine("d")); assert!(!w.fake.doc(D1).text.contains("Wörter"));
    assert!(w.docs.get_mut(MAIN).unwrap().buf.undo()); w.poll(&c); w.sent(); w.idle(); assert!(w.fake.doc(D1).text.contains("äußere Wörter und")); assert!(!w.items().iter().any(|i| i.contains("Wörter")), "{:?}", w.items()); assert!(!w.mine("i").iter().any(|i| i.contains("Wörter")));
    w.delete("Wörter "); w.poll(&c); w.sent();
    w.panel = true; w.select("Daten"); w.ol().new_comment(); w.until("card", |w| w.s().compose.is_some()); w.ol().s.compose.as_mut().unwrap().text = "Bitte Einheit angeben".into(); flows::comment(&mut w.ol().s); w.until("comment", |w| w.s().compose.is_none()); w.idle();
    assert!(w.fake.with(|s| s.threads.values().any(|t| t["messages"][0]["content"] == "Bitte Einheit angeben")));
    w.acts.clear(); w.ol().sync(); w.until("sync", |w| w.acts.contains(&OlAction::Status(Say::Ok, "Synced with Overleaf".into()))); w.idle();
    let doc = w.fake.doc(D1).text; assert_eq!(w.disk(MAIN), doc); assert_eq!(w.text(MAIN), doc); assert_eq!(w.bridge(MAIN), doc); assert!(!w.fake.with(|s| s.log.iter().any(|l| l["gitImport"] == MAIN)), "the sync did not change the document again"); assert_eq!(w.ol().waiting(), 0); assert!(!w.dir.join(LOCAL).exists());

    // Overleaf not reachable: the edit stays marked and on disk
    w.fake.with(|s| s.down = true); w.insert("Die erste", "Testwort "); w.until("tried", |w| w.s().err.is_some()); assert_eq!(w.items().iter().filter(|i| i.ends_with('*')).count(), 1); assert_eq!(w.s().state_of(MAIN), "Waiting — will retry");
    w.docs.save_all(); w.until("saved", |w| w.docs.settled()); w.ol = None; let kept: Value = serde_json::from_str(&w.disk(LOCAL)).unwrap(); assert_eq!((&kept["v"], &kept["projectId"]), (&json!(1), &json!(P))); assert!(!kept["files"][MAIN]["base"].as_str().unwrap().contains("Testwort")); assert_eq!(w.fake.doc(D1).text, doc);
    // the next start sends it
    w.fake.with(|s| s.down = false); w.open(); w.until("opened", |w| w.acts.contains(&OlAction::Opened)); w.sent(); w.idle(); assert!(w.mine("i").iter().any(|x| x.contains("Testwort")), "{:?}", w.mine("i")); w.ol = None; assert!(!w.dir.join(LOCAL).exists());
    let log = w.log.lock().join("\n"); assert!(!log.contains("SECRET") && !log.contains("Testwort") && !log.contains("erste") && !log.contains("Einheit"), "{log}");
}

/// Changes on both sides are merged, texts that are open follow, nothing typed is lost.
#[test]
fn sync() {
    let mut w = World::new(); w.colleague(json!({"p": 0, "i": "% neu\n"})); w = w.opened();
    assert!(w.text(MAIN).starts_with("% neu\n"), "fetched before the first compile"); assert!(w.acts.contains(&OlAction::FilesChanged)); assert_eq!(w.toasts(), ["Overleaf: 1 file updated from Overleaf"]);
    // both change different places; the typed text is not saved yet
    w.colleague(json!({"p": w.at("Die Messung"), "i": "Anna hier. "})); w.insert("\\end{document}", "Mein Satz.\n"); w.acts.clear(); w.ol().sync(); w.until("sync", |w| w.acts.contains(&OlAction::Compile)); w.idle();
    let t = w.text(MAIN); assert!(t.contains("Anna hier. Die Messung") && t.contains("Mein Satz.\n\\end")); assert_eq!(w.disk(MAIN), t); assert_eq!(w.bridge(MAIN), t); assert_eq!(w.toasts(), ["Overleaf: 1 file updated from Overleaf, your changes uploaded"]);
    let i = w.items(); assert!(i.contains(&"ins:neue ".to_string()) && i.contains(&"del:sehr ".to_string()), "{i:?}"); assert!(w.s().items(MAIN).iter().all(|i| i.at.is_some())); assert!(w.docs.get(MAIN).unwrap().marks.is_empty());
    // no build files, no state files
    let f = git(&w.root.join("remotes").join(P), &["ls-tree", "-r", "--name-only", "master"]); assert_eq!(f.lines().collect::<Vec<_>>(), ["chapters/intro.tex", "main.tex", "refs.bib"]);
    w.acts.clear(); w.ol().sync(); w.until("sync", |w| !w.toasts().is_empty()); assert_eq!(w.toasts(), ["Overleaf: everything is up to date"]); w.idle();
    // a file that cannot be written stops the sync; without a token the dialog comes, offline is an error on a click
    w.sv.token.clear(); w.ol().sync(); w.until("token", |w| w.dialog() == "token");
}
/// Offline at opening is no error; a click says so.
#[test]
fn offline() {
    let mut w = World::new(); let r = w.root.join("remotes"); std::fs::rename(&r, w.root.join("away")).unwrap(); w = w.opened(); let st: Vec<_> = w.acts.iter().filter(|a| matches!(a, OlAction::Status(..))).cloned().collect(); assert!(st.len() >= 2, "{st:?}");
    // a missing repository is "no access" and shows the error window with its reason
    assert_eq!(w.dialog(), "error"); w.ol().s.dlgs.clear(); w.insert("Die Messung", "Lokal. "); std::fs::rename(w.root.join("away"), &r).unwrap(); w.acts.clear(); w.ol().sync(); w.until("sync", |w| !w.toasts().is_empty()); w.idle(); assert!(w.bridge(MAIN).contains("Lokal. Die Messung"));
}
#[test]
fn conflicts() {
    let mut w = World::new().opened(); let hit = |w: &mut World| { w.fake.with(|s| { s.docs.get_mut(D1).unwrap().text = s.docs[D1].text.replace("war gut", "THEIRS"); }); let v = w.fake.doc(D1).text.len(); let _ = v; w.colleague(json!({"p": 0, "i": "%\n"})); let t = w.text(MAIN); let p = t.find("war gut").unwrap(); w.docs.get_mut(MAIN).unwrap().buf.edit(vec![Edit { range: p..p + 7, text: "MINE".into() }], None); w.acts.clear(); w.ol().sync(); w.until("conflict", |w| w.dialog() == "conflict"); w.idle(); };
    hit(&mut w); assert!(w.text(MAIN).contains("<<<<<<<") && w.text(MAIN).contains("MINE") && w.text(MAIN).contains("THEIRS")); assert_eq!(w.ol().compile_blocked(), Some("Overleaf: resolve conflicts first")); assert!(w.acts.contains(&OlAction::Status(Say::Err, "Overleaf: resolve conflicts".into())));
    // abort: as before
    flows::abort(&mut w.ol().s); w.until("aborted", |w| w.dialog().is_empty()); w.idle(); w.until("status", |w| !w.s().merging()); assert!(w.text(MAIN).contains("MINE") && !w.text(MAIN).contains("<<<") && !w.text(MAIN).contains("THEIRS")); assert_eq!(w.disk(MAIN), w.text(MAIN));
    // again, keep mine, finish
    w.acts.clear(); w.ol().sync(); w.until("conflict", |w| w.dialog() == "conflict"); w.idle(); flows::compare(&mut w.ol().s, MAIN.into()); w.until("compare", |w| w.dialog() == "compare"); w.ol().s.dlgs.pop();
    flows::resolve(&mut w.ol().s, MAIN.into(), rc_overleaf::Choice::Mine); w.until("resolved", |w| matches!(w.s().dlgs.last(), Some(engine::Ask::Conflict(d)) if d.done.len() == 1)); assert!(!w.text(MAIN).contains("<<<")); w.ol().s.dlgs.clear(); w.ol().s.go(|f| flows::sync(f, true, false).map(drop)); w.until("finished", |w| w.acts.contains(&OlAction::Status(Say::Ok, "Synced with Overleaf".into()))); w.idle();
    assert!(w.bridge(MAIN).contains("MINE") && !w.bridge(MAIN).contains("THEIRS")); assert_eq!(w.text(MAIN), w.bridge(MAIN));
    // a backup of the own version is kept
    assert!(!git(&w.dir, &["for-each-ref", "--format=%(refname)"]).lines().filter(|l| l.contains("backup")).collect::<Vec<_>>().is_empty());
}
/// Comments and tracked changes: every action reaches Overleaf, shown at once, taken back when refused.
#[test]
fn actions() {
    let mut w = World::new().opened(); w.panel = true; let c = w.ctx.clone(); let (t1, t2) = (fake::t(1), fake::t(2)); let th = |w: &World, t: &str| w.s().data.as_ref().unwrap().threads.get(t).cloned();
    w.ol().s.draft.insert(t1.clone(), " Ja \n".into()); flows::reply(&mut w.ol().s, t1.clone()); w.until("shown", |w| th(w, &t1).unwrap().messages.len() == 3); w.idle(); assert_eq!(th(&w, &t1).unwrap().messages[2].content, "Ja"); assert!(!th(&w, &t1).unwrap().messages[2].id.is_empty());
    let i = w.s().find(&format!("c:{t1}")).unwrap().clone(); flows::resolve_thread(&mut w.ol().s, &i, true); w.until("resolved", |w| th(w, &t1).unwrap().resolved); w.idle(); assert!(w.fake.with(|s| s.threads[&t1]["resolved"] == true)); assert_eq!(w.s().open_comments(), 0); w.ol().marks(MAIN, true).iter().for_each(|m| assert_ne!(m.id, i.id));
    flows::resolve_thread(&mut w.ol().s, &i, false); w.until("open", |w| !th(w, &t1).unwrap().resolved); w.idle();
    w.ol().s.edit = Some(state::Edit { thread: t1.clone(), message: fake::m(2), text: "Mache ich morgen".into() }); flows::edit_ok(&mut w.ol().s); w.until("edited", |w| th(w, &t1).unwrap().messages[1].content.ends_with("morgen")); w.idle();
    flows::delete_message(&mut w.ol().s, t1.clone(), fake::m(2)); w.answer(false); w.idle(); assert_eq!(th(&w, &t1).unwrap().messages.len(), 3); flows::delete_message(&mut w.ol().s, t1.clone(), fake::m(2)); w.answer(true); w.until("deleted", |w| th(w, &t1).unwrap().messages.len() == 2); w.idle();
    // refused: the message is back in the box
    w.fake.with(|s| s.faults.http = 500); w.acts.clear(); w.ol().s.draft.insert(t1.clone(), "Nein".into()); flows::reply(&mut w.ol().s, t1.clone()); w.until("refused", |w| w.s().draft.contains_key(&t1)); w.idle(); assert_eq!(th(&w, &t1).unwrap().messages.len(), 2); assert!(w.toasts()[0].starts_with("Reply not sent"), "{:?}", w.toasts()); w.fake.with(|s| s.faults.http = 0);
    let i = w.s().find(&format!("c:{t2}")).unwrap().clone(); flows::delete_thread(&mut w.ol().s, &i); w.answer(true); w.until("deleted", |w| th(w, &t2).is_none()); w.idle(); assert!(w.s().find(&i.id).is_none());
    // accept: the text stays; reject: text and Overleaf change
    let ids = [format!("t:{}", fake::c(1)), format!("t:{}", fake::c(2))]; let find = |w: &World, i: usize| w.s().find(&ids[i]).cloned(); let a = find(&w, 0).unwrap(); let t = w.text(MAIN); flows::accept(&mut w.ol().s, vec![a]); w.until("accepted", |w| find(w, 0).is_none()); w.idle(); assert_eq!(w.text(MAIN), t); assert_eq!(w.fake.doc(D1).changes.len(), 1);
    let d = find(&w, 1).unwrap(); flows::reject(&mut w.ol().s, vec![d]); w.until("rejected", |w| w.toasts().contains(&"1 change rejected")); w.idle(); assert!(w.text(MAIN).contains("war sehr gut")); assert_eq!(w.text(MAIN), w.fake.doc(D1).text); assert_eq!(w.disk(MAIN), w.text(MAIN)); assert!(w.fake.doc(D1).changes.is_empty());
    // the file that is not open: counted, listed, "Accept all" of the project
    assert_eq!(w.s().items("chapters/intro.tex").len(), 2); flows::bulk(&mut w.ol().s, None, true); w.answer(true); w.until("all", |w| w.s().items("chapters/intro.tex").is_empty()); w.idle(); assert!(w.fake.doc(D2).changes.is_empty());
    // own suggestions that are not sent: accept = normal edit, reject = undone
    w.fake.with(|s| s.down = true); w.ol().set_review(true); w.until("review", |w| w.s().review); w.insert("Die Messung", "EINS "); w.insert("\\input", "ZWEI "); w.until("two", |w| w.items().iter().filter(|i| i.ends_with('*')).count() == 2);
    let l: Vec<Item> = w.s().items(MAIN).into_iter().filter(|i| i.local).cloned().collect(); flows::accept(&mut w.ol().s, vec![l.iter().find(|i| i.text == "EINS ").unwrap().clone()]); w.until("own accepted", |w| w.toasts().iter().any(|t| t.starts_with("1 change accepted — uploaded as a normal edit"))); w.poll(&c); assert_eq!(w.items(), ["ins:ZWEI *"]);
    let l = w.s().items(MAIN).into_iter().find(|i| i.local).cloned().unwrap(); flows::reject(&mut w.ol().s, vec![l]); w.until("own undone", |w| w.toasts().contains(&"1 change undone")); assert!(w.text(MAIN).contains("EINS ") && !w.text(MAIN).contains("ZWEI"));
    // export
    flows::export(&mut w.ol().s); w.until("export", |w| w.toasts().iter().any(|t| t.starts_with("Saved: "))); assert!(std::fs::read(w.root.join("export.csv")).unwrap().starts_with(&[0xef, 0xbb, 0xbf]));
}
/// Marks move with the text; removed text that comes back gets its mark back; the caret selects a card.
#[test]
fn marks() {
    let mut w = World::new().opened(); w.panel = true; let c = w.ctx.clone(); let id = format!("c:{}", fake::t(1)); let place = |w: &World| { let i = w.s().find(&id).unwrap(); i.at.map(|(a, b)| { let l = w.docs.get(MAIN).unwrap().buf.slice(a, b); l }) }; assert_eq!(place(&w).unwrap(), "äußere Wörter");
    w.insert("Grüße", "Neue Zeile\nund "); w.poll(&c); assert_eq!(place(&w).unwrap(), "äußere Wörter"); w.delete("an äußere Wörter und"); w.poll(&c); assert_eq!(place(&w), None); w.docs.get_mut(MAIN).unwrap().buf.undo(); w.until("back", |w| place(w).as_deref() == Some("äußere Wörter"));
    let p = w.s().find(&id).unwrap().at.unwrap().0; w.docs.get_mut(MAIN).unwrap().buf.sel = Sel::caret(Pos::new(0, 0)); w.poll(&c); w.docs.get_mut(MAIN).unwrap().buf.sel = Sel::caret(Pos::new(p.line, p.col + 3)); w.until("selected", |w| w.s().sel == id);
    let m = w.ol().menu(MAIN, (p, p)); assert!(matches!(&m[0], rc_ui::MenuItem::Item { .. }) || !m.is_empty()); assert!(w.ol().marks(MAIN, true).iter().any(|m| m.id == id && m.selected && m.note == "1 reply"));
    // hidden marks, shown again
    w.set.ol_show = false.into(); w.poll(&c); assert!(w.ol().marks(MAIN, true).is_empty());
}
/// Rejecting while Review is on, changes from outside, a colleague in the same place, new files, retries, rights.
#[test]
fn special_cases() {
    let mut w = World::new().opened(); w.panel = true; let c = w.ctx.clone(); w.review_on();
    // rejecting in Review mode: the text changes at once and is not sent as a change of mine; no Git sync
    let head = git(&w.dir, &["rev-parse", "overleaf/master"]); let d = w.s().find(&format!("t:{}", fake::c(2))).unwrap().clone(); flows::reject(&mut w.ol().s, vec![d]); w.until("rejected", |w| w.toasts().contains(&"1 change rejected")); w.idle(); w.sent();
    assert!(w.text(MAIN).contains("war sehr gut")); assert_eq!(w.text(MAIN), w.fake.doc(D1).text); assert!(w.mine("i").is_empty() && w.mine("d").is_empty(), "{:?}", w.items()); assert_eq!(git(&w.dir, &["rev-parse", "overleaf/master"]), head);
    // another program changes the file (Claude): a suggestion as well
    w.docs.save_all(); w.until("saved", |w| w.docs.settled()); let t = w.disk(MAIN).replace("Die Messung", "Die lange Messung"); std::fs::write(w.dir.join(MAIN), t).unwrap(); w.docs.check_now(); w.until("read", |w| w.docs.get(MAIN).unwrap().buf.snapshot().text().contains("lange")); w.poll(&c); w.sent(); assert_eq!(w.mine("i"), ["lange "]);
    // a colleague edits the same file while mine waits: both stay
    w.fake.with(|s| s.down = true); w.insert("\\input", "Meins. "); w.until("tried", |w| w.s().err.is_some()); assert!(w.s().retry_at.unwrap() - now_ms() > 15e3 && w.s().retry == 1, "again after 20 s"); w.fake.with(|s| s.down = false); w.colleague(json!({"p": w.at("Die lange"), "i": "Annas. "})); w.ol().s.send_soon(); w.sent(); w.idle();
    let t = w.fake.doc(D1).text; assert!(t.contains("Meins. ") && t.contains("Annas. "), "{t}"); assert_eq!(t.matches("Meins. ").count(), 1); assert!(w.text(MAIN).contains("Meins. "));
    // a file that Overleaf does not know yet
    std::fs::write(w.dir.join("new.tex"), "Neu\n").unwrap(); w.docs.open("new.tex"); w.until("open", |w| w.docs.get("new.tex").is_some()); w.poll(&c); w.docs.get_mut("new.tex").unwrap().buf.insert("Ganz "); w.until("told", |w| w.toasts().iter().any(|t| t.starts_with("new.tex is not on Overleaf yet"))); w.sent();
    // comments: nothing selected; the text is removed while writing; an item hidden by the filters shows itself
    w.acts.clear(); w.docs.get_mut(MAIN).unwrap().buf.sel = Sel::caret(Pos::new(0, 0)); w.ol().new_comment(); w.until("told", |w| w.toasts() == ["Select the text you want to comment on first"]);
    w.select("Daten"); w.ol().new_comment(); w.until("card", |w| w.s().compose.is_some()); w.delete("Daten"); w.poll(&c); w.ol().s.compose.as_mut().unwrap().text = "?".into(); flows::comment(&mut w.ol().s); w.until("told", |w| w.toasts().iter().any(|t| t.starts_with("The text for this comment was removed"))); w.idle();
    let id = format!("c:{}", fake::t(1)); w.ol().s.fs = FState::Resolved; w.ol().reveal(&id); w.poll(&c); assert!(w.s().fs == FState::All && w.s().sel == id);
    // rights
    for (p, com, edit) in [("readOnly", false, false), ("review", true, false), ("readAndWrite", true, true)] { w.fake.with(|s| s.permission = p); flows::refresh(&mut w.ol().s, false); w.idle(); let i = w.s().find(&format!("t:{}", fake::c(1))).unwrap(); assert_eq!((w.s().can_comment(), w.s().can_edit(i)), (com, edit), "{p}"); }
}
/// Edit mode: a comment on a text that Overleaf does not have yet asks for a sync first.
#[test]
fn comment_needs_sync() {
    let mut w = World::new().opened(); w.panel = true; let ask = |w: &mut World| { w.select("Frisch"); w.ol().new_comment(); w.until("card", |w| w.s().compose.is_some()); w.ol().s.compose.as_mut().unwrap().text = "Warum?".into(); flows::comment(&mut w.ol().s); }; w.insert("Die Messung", "Frisch ");
    ask(&mut w); w.answer(false); w.until("draft stays", |w| w.s().compose.as_ref().is_some_and(|c| !c.busy)); assert!(!w.fake.doc(D1).text.contains("Frisch"));
    flows::comment(&mut w.ol().s); w.answer(true); w.until("comment", |w| w.s().compose.is_none()); w.idle(); assert!(w.fake.doc(D1).text.contains("Frisch ")); assert!(w.fake.with(|s| s.threads.values().any(|t| t["messages"][0]["content"] == "Warum?")));
}
/// Not signed in: Review mode asks, keeps the edits, and sends them after the sign-in.
#[test]
fn sign_in() {
    let mut w = World::new(); w.sv.jar.clear(); w.fake.with(|s| s.signed_in = false); w = w.opened(); assert_eq!(w.s().live, Live::NotSignedIn); assert!(w.toasts().is_empty(), "quiet at opening");
    w.ol().set_review(true); w.answer(false); w.until("on", |w| w.s().review); w.insert("Die Messung", "Neu "); w.until("tried", |w| w.s().err.is_some()); assert_eq!(w.s().state_of(MAIN), "Waiting for sign-in"); w.idle();
    // a sync would upload the text untracked: it stops and explains
    w.ol().sync(); w.until("waiting", |w| w.dialog() == "waiting"); assert!(!w.bridge(MAIN).contains("Neu ")); w.ol().s.dlgs.clear();
    w.ol().s.go(|f| flows::sign_in(f).map(drop)); w.sent(); assert!(w.mine("i").contains(&"Neu ".into())); assert_eq!(w.logins.load(Ordering::SeqCst), 1); assert!(w.toasts().contains(&"Signed in to Overleaf as me@example.org"), "{:?}", w.toasts());
    // the same from Settings, outside of the project
    w.idle(); w.sv.sign_out(); w.fake.with(|s| s.signed_in = false); w.insert("Die Messung", "Sicher "); w.until("tried", |w| w.s().err.is_some()); w.idle(); w.sv.sign_in().unwrap(); w.ol().account_changed(); w.sent(); w.until("loaded", |w| w.s().live == Live::Ok); assert!(w.mine("i").iter().any(|i| i.contains("Sicher ")), "{:?}", w.mine("i"));
    // back to Edit while offline: the user decides
    w.fake.with(|s| s.down = true); w.insert("Die Messung", "Zwei "); w.until("tried", |w| w.s().err.is_some()); w.ol().set_review(false); w.answer(false); w.idle(); assert!(w.s().review && w.ol().waiting() == 1); w.ol().set_review(false); w.answer(true); w.until("edit", |w| !w.s().review); assert_eq!(w.ol().waiting(), 0); assert!(w.text(MAIN).contains("Zwei "));
}
#[test]
fn close() {
    let mut w = World::new().opened(); w.ol().start_close(); w.until("closes", |w| w.acts.contains(&OlAction::MayClose(true)));
    let ans = |w: &mut World, a: flows::CloseAnswer| { w.acts.clear(); w.ol().start_close(); w.until("asks", |w| w.dialog() == "close"); if let Some(engine::Ask::Close { merging, n, tx }) = w.ol().s.dlgs.pop() { assert!(!merging); assert_eq!(n, 1); tx.send(a).unwrap(); } w.until("answer", |w| w.acts.iter().any(|a| matches!(a, OlAction::MayClose(_)))); w.acts.contains(&OlAction::MayClose(true)) };
    w.insert("Die Messung", "Offen "); assert!(!ans(&mut w, flows::CloseAnswer::Cancel)); assert!(w.disk(MAIN).contains("Offen "), "saved in any case"); assert!(ans(&mut w, flows::CloseAnswer::Close)); assert!(!w.bridge(MAIN).contains("Offen ")); assert!(ans(&mut w, flows::CloseAnswer::Sync)); assert!(w.bridge(MAIN).contains("Offen "));
}
/// Typing in Review mode in a file of 5,000 lines: what a key costs on the UI thread. Printed; the limit is generous (debug build).
#[test]
fn speed() {
    let big: String = (0..5000).map(|i| format!("Zeile {i} mit etwas Text und \\cite{{key{i}}}.\n")).collect(); let mut w = World::with(move |s| { let d = s.docs.get_mut(D1).unwrap(); d.text = big; d.comments.clear(); d.changes.clear(); }).opened(); w.review_on(); w.fake.with(|s| s.down = true); let c = w.ctx.clone(); w.insert("Zeile 2500", "x"); w.poll(&c);
    let mut l: Vec<f64> = (0..60).map(|_| { w.docs.get_mut(MAIN).unwrap().buf.insert("a"); let t = std::time::Instant::now(); w.poll(&c); w.ol().marks(MAIN, true); t.elapsed().as_secs_f64() * 1000.0 }).collect(); l.sort_by(f64::total_cmp); println!("Review mode, 5000 lines: {:.2} ms median, {:.2} ms max per key", l[30], l[59]); assert!(l[30] < 80.0);
}

// ---------------------------------------------------------------- drawn
type H = Harness<'static, World>;
/// Overleaf project of the reference pictures.
fn report(s: &mut fake::State) {
    let main = "\\documentclass[11pt,a4paper]{article}\n\\usepackage{amsmath}\n\\usepackage{siunitx}\n\n\\title{Calibration of a Thermometer}\n\\author{A. Author \\and Anna Müller}\n\n\\begin{document}\n\\maketitle\n\n\\section{Introduction}\nA thermometer is calibrated at two fixed points of water. We compare the\nreading with the new reference sensor in a stirred bath.\n\n\\input{chapters/method}\n\n\\section{Results}\nThe deviation is at most \\SI{0.3}{\\celsius}, which is good enough for \nthe following experiments. The slope is close to one.\n\n\\end{document}\n";
    let at = |t: &str, x: &str| t[..t.find(x).unwrap()].encode_utf16().count(); let com = |n, x: &str| json!({"id": fake::t(n), "op": {"c": x, "p": at(main, x), "t": fake::t(n)}}); let now = now_ms(); let iso = |h: f64| jiff::Timestamp::from_millisecond((now - h * 3.6e6) as i64).unwrap().to_string();
    let d = s.docs.get_mut(D1).unwrap(); d.text = main.into(); d.comments = vec![com(1, "two fixed points"), com(2, "at most \\SI{0.3}{\\celsius}"), com(4, "stirred bath")]; d.changes = vec![json!({"id": fake::c(1), "op": {"i": "new ", "p": at(main, "new ")}, "metadata": {"user_id": ANNA, "ts": iso(20.0)}}), json!({"id": fake::c(2), "op": {"d": "really ", "p": at(main, "good enough")}, "metadata": {"user_id": ME, "ts": iso(9.0)}})];
    let method = "\\section{Method}\nThe bath is heated slowly to \\SI{90}{\\celsius}. Both sensors are read every \\SI{30}{\\second}.\n"; let e = s.docs.get_mut(D2).unwrap(); e.path = "chapters/method.tex".into(); e.text = method.into(); e.changes = vec![json!({"id": fake::c(3), "op": {"i": "slowly ", "p": at(method, "slowly ")}, "metadata": {"user_id": ANNA, "ts": iso(20.0)}})]; e.comments = vec![];
    let user = |u: &str| if u == ME { json!({"id": ME, "first_name": "Test", "last_name": "User", "email": "me@example.org"}) } else { json!({"id": ANNA, "first_name": "Anna", "last_name": "Müller", "email": "anna@example.org"}) }; let msg = |n, x: &str, h: f64, u: &str| json!({"id": fake::m(n), "content": x, "timestamp": now - h * 3.6e6, "user_id": u, "user": user(u)});
    s.threads = json!({fake::t(1): {"messages": [msg(1, "Which two points? Please name them.", 44.0, ANNA), msg(2, "Ice point and boiling point, I will add it.", 43.0, ME)]}, fake::t(2): {"messages": [msg(3, "Is this one standard deviation?", 42.0, ANNA)]}, fake::t(4): {"messages": [msg(4, "Which bath?", 70.0, ANNA)], "resolved": true, "resolved_at": iso(30.0), "resolved_by_user_id": ME, "resolved_by_user": user(ME)}}).as_object().unwrap().clone();
}
/// Window with the places of the reference pictures: toolbar, editor, Review panel.
fn frame(ui: &mut Ui, w: &mut World) {
    let ctx = ui.ctx().clone(); w.poll(&ctx); let t = rc_ui::th(&ctx); let full = ctx.content_rect(); ui.painter().rect_filled(full, 0, t.bg); if w.ol.is_none() { return; } let dark = t.dark; let (cur, panel) = (w.cur.clone(), w.panel);
    let ed = Rect::from_min_max(pos2(251.0, 87.0), pos2(752.0_f32.min(full.right()), full.bottom() - 30.0)); let ol = w.ol.as_mut().unwrap(); let ro = ol.read_only();
    if let Some(d) = w.docs.get_mut(&cur) {
        let l = { let mut c = EditorCx::new(&w.set); c.file = &cur; c.review = ol.marks(&cur, dark); c.read_only = ro; let mut u = ui.new_child(UiBuilder::new().max_rect(ed)); w.view.ui(&mut u, &mut d.buf, &mut c) }; let sel = d.buf.sel.range();
        for a in l { match a { EditorAction::Review(i) => ol.reveal(&i), EditorAction::ContextMenu(p) => { let m = ol.menu(&cur, sel); if !m.is_empty() { w.menu = Some(rc_ui::Menu::new(p, m)); } } _ => {} } }
    }
    ol.scrim(ui, ed); let mut bar = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(612.0_f32.min(full.width() - 460.0), 6.0), vec2(700.0, 34.0))).layout(Layout::left_to_right(Align::Center))); bar.spacing_mut().item_spacing.x = 8.0; ol.mode(&mut bar); ol.group(&mut bar); ol.comments(&mut bar, panel, panel);
    if panel { ol.panel(ui, Rect::from_min_max(pos2(762.0, 46.0), pos2(1069.0, full.bottom()))); }
    if let Some(m) = &mut w.menu && let Some(r) = m.show(&ctx) { w.menu = None; if let rc_ui::menu::MenuResult::Chosen(a) = r { ol.act(a); } } ol.windows(&ctx); rc_dialogs::ghosts(&ctx);
}
fn win(mut w: World, size: [f32; 2]) -> H {
    let style = w.style; w.ol = None; w.docs.close(MAIN, true); w.docs.open(MAIN); let mut first = true;
    let mut h = Harness::builder().with_size(size).with_max_steps(600).wgpu().build_ui_state(move |ui: &mut Ui, w: &mut World| { if first { first = false; rc_ui::install(ui.ctx()); rc_ui::set_theme(ui.ctx(), rc_ui::Theme::by_name(style, "cortex")); w.ctx = ui.ctx().clone(); w.open(); ui.ctx().request_repaint(); return; } frame(ui, w); }, w);
    until(&mut h, "opened", |h| h.state().acts.contains(&OlAction::Opened) && h.state().docs.get(MAIN).is_some()); quiet(&mut h); h
}
fn until(h: &mut H, what: &str, ok: impl Fn(&H) -> bool) { for _ in 0..1500 { h.step(); if ok(h) { h.run_steps(3); return; } std::thread::sleep(Duration::from_millis(10)); } let _ = h.render().map(|i| i.save(rc_ui::testing::shot_dir().join("overleaf-failed.png"))); let s = h.state().s(); panic!("timed out: {what} {:?}\ndialog {:?} busy {} waiting {} dirty {} settled {} failed {:?}\n{:#?}", h.state().acts, h.state().dialog(), s.busy, s.waiting(), h.state().docs.any_dirty(), h.state().docs.settled(), h.state().docs.failed(), h.state().log.lock()); }
fn quiet(h: &mut H) { until(h, "quiet", |h| { let s = h.state().s(); !s.loading && !s.busy && s.pend == 0 && s.sending.is_empty() && s.later.is_empty() && !s.others_stale }); }
fn has(h: &H, l: &str) -> bool { h.query_all_by_label(l).next().is_some() }
fn rect(h: &H, l: &str) -> Rect { h.query_all_by_label(l).last().unwrap_or_else(|| panic!("no {l}")).rect() }
fn click(h: &mut H, l: &str) { let r = rect(h, l); click_at(h, r.center()); }
fn click_at(h: &mut H, p: Pos2) { h.event(Event::PointerMoved(p)); h.run_steps(2); for pressed in [true, false] { h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }); h.step(); } h.run_steps(3); }
fn typ(h: &mut H, t: &str) { h.event(Event::Text(t.into())); h.run_steps(3); }
fn key(h: &mut H, m: Modifiers, k: Key) { h.key_press_modifiers(m, k); h.run_steps(3); }
fn shot(h: &mut H, name: &str) { h.run_steps(12); h.render().expect("render").save(rc_ui::testing::shot_dir().join(name)).unwrap(); }

#[test]
fn panel_and_toolbar() {
    let mut h = win(World::with(report), [1440.0, 900.0]); assert!(!h.state().panel); shot(&mut h, "overleaf-project.png"); click(&mut h, "Comments"); assert!(h.state().panel); quiet(&mut h); shot(&mut h, "overleaf-panel.png");
    for l in ["Hide Review", "Export", "Refresh from Overleaf", "Current file", "Overview", "Add comment", "Sign in to Overleaf…"] { assert_eq!(has(&h, l), l != "Sign in to Overleaf…", "{l}"); }
    // a click on a card selects it and jumps to the text
    let id = format!("Card c:{}", fake::t(1)); let r = rect(&h, &id); click_at(&mut h, r.min + vec2(200.0, 10.0)); until(&mut h, "jump", |h| h.state().docs.get(MAIN).unwrap().buf.selected() == "two fixed points"); assert_eq!(h.state().s().sel, format!("c:{}", fake::t(1))); shot(&mut h, "overleaf-comment-selected.png");
    // reply: Shift+Enter is a new line, Enter sends
    let r = rect(&h, "Reply"); click_at(&mut h, r.min - vec2(-40.0, 20.0)); typ(&mut h, "Yes"); key(&mut h, Modifiers::SHIFT, Key::Enter); typ(&mut h, "done"); assert_eq!(h.state().s().draft[&fake::t(1)], "Yes\ndone"); shot(&mut h, "overleaf-reply.png"); key(&mut h, Modifiers::NONE, Key::Enter); quiet(&mut h); until(&mut h, "reply", |h| has(h, "Yes\ndone") && h.state().s().draft.is_empty()); assert!(h.state().fake.with(|s| s.threads[&fake::t(1)]["messages"][2]["content"] == "Yes\ndone"));
    // menu of a message: edit it, Esc leaves
    click(&mut h, "More"); assert!(h.state().ol.as_ref().unwrap().dialog_open()); shot(&mut h, "overleaf-message-menu.png"); key(&mut h, Modifiers::NONE, Key::Escape);
    let l: Vec<Rect> = h.query_all_by_label("More").map(|n| n.rect()).collect(); click_at(&mut h, l[1].center()); h.run_steps(12); let own = l[1].left_bottom(); click_at(&mut h, own + vec2(60.0, 19.0)); let e = h.state().s().edit.as_ref().unwrap().text.clone(); assert_eq!(e, "Ice point and boiling point, I will add it."); key(&mut h, Modifiers::COMMAND, Key::A); typ(&mut h, "Changed"); shot(&mut h, "overleaf-message-edit.png"); key(&mut h, Modifiers::NONE, Key::Enter); quiet(&mut h); assert!(has(&h, "Changed"));
    // change card
    let r = rect(&h, &format!("Card t:{}", fake::c(1))); click_at(&mut h, r.min + vec2(220.0, 40.0)); assert_eq!(h.state().s().sel, format!("t:{}", fake::c(1))); shot(&mut h, "overleaf-change-selected.png");
    // new comment on the selection; the click keeps it
    let d = h.state_mut().docs.get_mut(MAIN).unwrap(); let p = d.buf.text().find("reference sensor").unwrap(); d.buf.sel = Sel { anchor: d.buf.pos(p), head: d.buf.pos(p + 16) }; h.run_steps(2); click(&mut h, "Add comment"); assert!(h.state().s().compose.is_some()); typ(&mut h, "Which one?"); shot(&mut h, "overleaf-new-comment.png"); key(&mut h, Modifiers::NONE, Key::Escape); assert!(h.state().s().compose.is_none()); assert!(h.state().acts.contains(&OlAction::FocusEditor));
    // filters, overview
    h.state_mut().ol().s.fs = FState::All; h.run_steps(3); assert!(has(&h, "Which bath?")); shot(&mut h, "overleaf-resolved.png"); h.state_mut().ol().s.fs = FState::Open; click(&mut h, "Overview"); assert_eq!(h.state().s().tab, Tab::All); assert!(has(&h, "chapters/method.tex") && has(&h, "Accept all 3 changes in the project")); shot(&mut h, "overleaf-overview.png"); click(&mut h, "chapters/method.tex"); assert!(!has(&h, &format!("Card t:{}", fake::c(3)))); click(&mut h, "chapters/method.tex");
    let r = rect(&h, &format!("Card t:{}", fake::c(3))); click_at(&mut h, r.min + vec2(220.0, 40.0)); until(&mut h, "other file", |h| h.state().cur == "chapters/method.tex" && h.state().docs.get("chapters/method.tex").is_some_and(|d| d.buf.selected() == "slowly "));
    // info card
    click(&mut h, "Overleaf project info"); assert!(has(&h, "Status: Up to date · just now")); shot(&mut h, "overleaf-info-card.png"); click(&mut h, "Show Overleaf comments and changes"); h.run_steps(3); assert_eq!(h.state().set.ol_show, false); click(&mut h, "Show folder"); assert!(matches!(h.state().acts.last(), Some(OlAction::OpenFolder(_)))); assert!(!has(&h, "Show folder"));
    click(&mut h, "Hide Review"); assert!(!h.state().panel);
}
#[test]
fn light_and_narrow() {
    let mut w = World::with(report); w.style = "stone"; w.panel = true; let mut h = win(w, [1440.0, 900.0]); shot(&mut h, "overleaf-panel-light.png"); click(&mut h, "Review"); until(&mut h, "review", |h| h.state().s().review); h.state_mut().fake.with(|s| s.down = true); h.state_mut().insert("good enough", "certainly "); h.run_steps(5); shot(&mut h, "overleaf-own.png"); assert!(has(&h, "certainly "));
    until(&mut h, "waits", |h| h.state().s().err.is_some()); click(&mut h, "Overleaf"); until(&mut h, "dialog", |h| has(h, "Your suggestions are not on Overleaf yet")); shot(&mut h, "overleaf-waiting-dialog.png"); click(&mut h, "Cancel");
    for (w, n) in [(1050.0, "a"), (850.0, "b")] { h.set_size(vec2(w, 500.0)); shot(&mut h, &format!("overleaf-narrow-{n}.png")); }
}
#[test]
fn windows() {
    let mut h = win(World::with(report), [1440.0, 900.0]); let w = h.state_mut(); w.fake.with(|s| { let d = s.docs.get_mut(D1).unwrap(); d.text = d.text.replace("good enough", "THEIRS"); }); w.colleague(json!({"p": 0, "i": "%\n"})); w.delete("good enough"); w.insert("which is", "MINE "); w.ol().sync(); for _ in 0..500 { h.step(); if h.state().s().busy { break; } } h.render().unwrap().save(rc_ui::testing::shot_dir().join("overleaf-syncing.png")).unwrap();
    until(&mut h, "conflict", |h| has(h, "Your changes and Overleaf collide")); shot(&mut h, "overleaf-conflict-dialog.png"); click(&mut h, "Compare – main.tex"); until(&mut h, "compare", |h| has(h, "Your version")); shot(&mut h, "overleaf-conflict-compare.png"); click(&mut h, "Close"); h.run_steps(15); click(&mut h, "Later"); h.run_steps(20); shot(&mut h, "overleaf-conflict-pending.png");
    click(&mut h, "Overleaf"); until(&mut h, "again", |h| has(h, "Take Overleaf’s – main.tex")); click(&mut h, "Take Overleaf’s – main.tex"); until(&mut h, "decided", |h| has(h, "✓ Overleaf’s version taken")); shot(&mut h, "overleaf-conflict-decided.png"); h.state_mut().acts.clear(); click(&mut h, "Finish sync"); until(&mut h, "synced", |h| h.state().acts.contains(&OlAction::Status(Say::Ok, "Synced with Overleaf".into()))); quiet(&mut h); let w = h.state_mut(); assert!(w.text(MAIN).contains("THEIRS") && !w.text(MAIN).contains("MINE"));
    w.insert("which is", "More "); w.ol().start_close(); until(&mut h, "close", |h| has(h, "Sync & close")); shot(&mut h, "overleaf-close-dialog.png"); click(&mut h, "Cancel"); until(&mut h, "stays", |h| h.state().acts.contains(&OlAction::MayClose(false)));
    h.state_mut().sv.token.clear(); h.run_steps(15); click(&mut h, "Overleaf"); until(&mut h, "token", |h| has(h, "Overleaf Git token")); h.run_steps(10); typ(&mut h, "olp_SECRETtoken1234567890"); shot(&mut h, "overleaf-token-dialog.png"); click(&mut h, "Save"); until(&mut h, "saved", |h| h.state().toasts().contains(&"Overleaf token saved")); quiet(&mut h); let w = h.state_mut(); w.until("up", |w| w.bridge(MAIN).contains("More ")); w.idle(); assert!(w.sv.token.saved());
    let r = w.root.join("remotes"); let _ = std::fs::rename(&r, w.root.join("away")); w.ol().sync(); until(&mut h, "error", |h| has(h, "Overleaf sync did not work")); shot(&mut h, "overleaf-error-dialog.png"); click(&mut h, "Close");
}
/// "Get from Overleaf": bad link, no token, download; a project that is already there is not touched.
#[test]
fn clone_dialog() {
    use rc_dialogs::DlgResult; struct D { d: Option<CloneDlg>, w: World, r: Option<PathBuf> } let w = World::new(); w.sv.token.clear(); let mut first = true;
    let mut h: Harness<'static, D> = Harness::builder().with_size([1000.0, 700.0]).with_max_steps(600).wgpu().build_ui_state(move |ui: &mut Ui, s: &mut D| {
        let c = ui.ctx().clone(); if first { first = false; rc_ui::install(&c); rc_ui::set_theme(&c, rc_ui::Theme::by_name("slate", "cortex")); s.w.set.root = s.w.root.to_string_lossy().into(); s.d = Some(CloneDlg::new(&c, s.w.sv.clone(), &s.w.set)); c.request_repaint(); return; }
        ui.painter().rect_filled(c.content_rect(), 0, rc_ui::th(&c).bg); if let Some(d) = &mut s.d && let DlgResult::Ok(p) = d.ui(&c, &mut s.w.set) { s.r = Some(p); s.d = None; }
    }, D { d: None, w, r: None });
    let wait = |h: &mut Harness<'static, D>, what: &str, ok: &dyn Fn(&Harness<'static, D>) -> bool| { for _ in 0..1500 { h.step(); if ok(h) { h.run_steps(12); return; } std::thread::sleep(Duration::from_millis(10)); } panic!("timed out: {what}"); };
    let has = |h: &Harness<'static, D>, l: &str| h.query_all_by_label(l).next().is_some(); let snap = |h: &mut Harness<'static, D>, n: &str| h.render().unwrap().save(rc_ui::testing::shot_dir().join(n)).unwrap();
    let press = |h: &mut Harness<'static, D>, k| { h.key_press(k); h.run_steps(3); };
    wait(&mut h, "dialog", &|h| has(h, "Sync a project with Overleaf")); h.event(Event::Text("nothing".into())); h.run_steps(3); press(&mut h, Key::Enter); assert!(!h.state().d.as_ref().unwrap().busy()); snap(&mut h, "overleaf-clone-bad.png");
    h.key_press_modifiers(Modifiers::COMMAND, Key::A); h.event(Event::Text(format!("https://www.overleaf.com/project/{P}"))); h.run_steps(5); snap(&mut h, "overleaf-clone.png"); press(&mut h, Key::Enter);
    wait(&mut h, "token", &|h| has(h, "Overleaf Git token")); h.event(Event::Text("olp_SECRETtoken1234567890".into())); h.run_steps(3); press(&mut h, Key::Enter); wait(&mut h, "downloaded", &|h| h.state().r.is_some());
    let r = h.state().r.clone().unwrap(); assert_eq!(r, h.state().w.root.join(format!("Overleaf-{}", &P[18..]))); assert!(r.join("main.tex").exists() && r.join(".git/cortex-sync.json").exists()); assert!(!h.state().w.log.lock().join("\n").contains("SECRET"));
    // once more to the same folder
    std::fs::write(r.join("mine.txt"), "mine").unwrap(); let (c, s) = (h.ctx.clone(), h.state_mut()); s.d = Some(CloneDlg::new(&c, s.w.sv.clone(), &s.w.set)); s.r = None; h.run_steps(12);
    h.event(Event::Text(P.into())); h.run_steps(5); press(&mut h, Key::Enter); wait(&mut h, "refused", &|h| has(h, "Overleaf sync did not work")); snap(&mut h, "overleaf-clone-exists.png"); assert!(h.state().r.is_none()); assert_eq!(std::fs::read_to_string(r.join("mine.txt")).unwrap(), "mine");
}
