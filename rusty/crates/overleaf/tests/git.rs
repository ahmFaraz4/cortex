//! Port of tests/overleaf.test.js: offline, a local bare repository plays the Overleaf project, a second clone the colleague.
use rc_overleaf::{git::classify, parse_ref, Choice, Conflict, ConflictKind, Error, Git, Status, Synced, TokenStore};
use std::{path::{Path, PathBuf}, process::Command, sync::{atomic::{AtomicU32, Ordering}, Arc, Mutex}};

const ID: &str = "0123456789abcdef01234567"; const TOKEN: &str = "olp_SECRETtoken1234567890";
struct T(Option<&'static str>); impl TokenStore for T { fn get(&self) -> Option<String> { self.0.map(String::from) } }
fn g(d: &Path, a: &[&str]) -> String {
    let mut c = Command::new("git"); c.args(["-c", "core.autocrlf=false"]).args(a).current_dir(d); for w in ["AUTHOR", "COMMITTER"] { c.env(format!("GIT_{w}_NAME"), "Kollege").env(format!("GIT_{w}_EMAIL"), "k@x"); }
    let o = c.output().unwrap(); assert!(o.status.success(), "git {a:?}: {}", String::from_utf8_lossy(&o.stderr)); String::from_utf8(o.stdout).unwrap()
}
fn write(f: PathBuf, s: impl AsRef<[u8]>) { std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, s).unwrap(); }
fn read(f: PathBuf) -> String { std::fs::read_to_string(f).unwrap() }
fn code<X: std::fmt::Debug>(r: Result<X, Error>) -> String { r.unwrap_err().code }

struct World { root: PathBuf, bare: PathBuf, col: PathBuf, local: PathBuf, git: Git, logs: Arc<Mutex<Vec<String>>> }
impl Drop for World { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); } }
fn url(p: &Path) -> String { format!("file:///{}", p.to_string_lossy().replace('\\', "/").trim_start_matches('/')) }
impl World {
    fn new() -> World { Self::with(Some(TOKEN)) }
    fn with(token: Option<&'static str>) -> World {
        static N: AtomicU32 = AtomicU32::new(0); let root = std::env::temp_dir().join(format!("rc-ol-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))); let _ = std::fs::remove_dir_all(&root);
        let bare = root.join("remotes").join(ID); std::fs::create_dir_all(&bare).unwrap(); g(&bare, &["init", "-q", "--bare", "-b", "master"]);
        let seed = root.join("seed"); std::fs::create_dir_all(&seed).unwrap(); g(&seed, &["init", "-q", "-b", "master"]);
        write(seed.join("main.tex"), "line 1\nline 2\nline 3\n"); write(seed.join("chapters/intro.tex"), "Intro\n"); write(seed.join("logo.png"), [0x89, 0x50, 0x4e, 0x47, 0, 1, 2, 3]);
        g(&seed, &["add", "-A"]); g(&seed, &["commit", "-q", "-m", "seed"]); g(&seed, &["push", "-q", &bare.to_string_lossy(), "master"]); g(&root, &["clone", "-q", &bare.to_string_lossy(), "colleague"]);
        let logs = Arc::new(Mutex::new(vec![])); let l = logs.clone(); let git = Git::with_base(&url(&root.join("remotes")), Arc::new(T(token)), move |s| l.lock().unwrap().push(s.into()));
        World { col: root.join("colleague"), local: root.join("local/Projekt"), root, bare, git, logs }
    }
    fn cloned() -> World { let w = World::new(); w.git.clone_project(ID, &w.local).unwrap(); w }
    fn conflict() -> World {
        let w = World::cloned(); w.colleague("main.tex", "line 1\nline 2 THEIRS\nline 3\n"); w.mine("main.tex", "line 1\nline 2 MINE\nline 3\n");
        assert_eq!(w.sync(), Synced::Conflict(vec![Conflict { path: "main.tex".into(), binary: false, mine: true, theirs: true, kind: ConflictKind::BothChanged }])); w
    }
    fn colleague(&self, f: &str, s: impl AsRef<[u8]>) { g(&self.col, &["pull", "-q", "--no-rebase"]); write(self.col.join(f), s); g(&self.col, &["add", "-A"]); g(&self.col, &["commit", "-q", "-m", "edit"]); g(&self.col, &["push", "-q"]); }
    fn mine(&self, f: &str, s: impl AsRef<[u8]>) { write(self.local.join(f), s); }
    fn remote(&self, f: &str) -> String { g(&self.bare, &["show", &format!("master:{f}")]) }
    fn has_remote(&self, f: &str) -> bool { !g(&self.bare, &["ls-tree", "-r", "--name-only", "master", "--", f]).trim().is_empty() }
    fn local(&self, f: &str) -> String { read(self.local.join(f)) }
    fn sync(&self) -> Synced { self.git.sync(&self.local).unwrap() }
    fn status(&self) -> Status { self.git.status(&self.local).unwrap() }
}
fn ok(s: Synced) -> (usize, usize, Vec<String>) { match s { Synced::Ok { committed, pushed, changed } => (committed, pushed, changed), c => panic!("{c:?}") } }

#[test]
fn project_links() {
    for s in [ID.to_string(), format!("https://www.overleaf.com/project/{}", ID.to_uppercase()), format!("https://www.overleaf.com/read/{ID}"), format!("https://git.overleaf.com/{ID}"), format!("https://git:{TOKEN}@git.overleaf.com/{ID}"), format!("  https://www.overleaf.com/project/{ID}?foo=1 ")] { assert_eq!(parse_ref(&s).unwrap(), ID, "{s}"); }
    for s in ["", "hello", "https://example.com/project/123", &"0123".repeat(5)] { assert_eq!(code(parse_ref(s)), "badref"); }
}
#[test]
fn messages_of_git() {
    for (s, c) in [("fatal: Authentication failed for 'https://git.overleaf.com/x/'", "auth"), ("fatal: unable to access ...: The requested URL returned error: 403", "auth"), ("fatal: repository not found", "notfound"), ("fatal: unable to access: Could not resolve host: git.overleaf.com", "offline"), (" ! [rejected]        HEAD -> master (fetch first)", "rejected"), ("remote: error: File x.pdf is too large", "toolarge"), ("x", "unknown")] { assert_eq!(classify(s), c); }
}
#[test]
fn clone_sets_everything_up() {
    let w = World::new(); let r = w.git.clone_project(&format!("https://www.overleaf.com/project/{ID}"), &w.local).unwrap(); assert_eq!(r.project_id, ID); assert_eq!(r.files.len(), 3); assert_eq!(w.local("main.tex"), "line 1\nline 2\nline 3\n");
    let ex = w.local(".git/info/exclude"); for x in ["build/", ".cortex.json", ".cortex-*", ".galley.json", ".rustycortex*"] { assert_eq!(ex.lines().filter(|l| *l == x).count(), 1, "{x}"); }
    assert!(!w.local(".git/config").contains(TOKEN)); assert_eq!(std::fs::read_dir(w.local.parent().unwrap()).unwrap().count(), 1); assert_eq!(g(&w.local, &["config", "--local", "core.autocrlf"]).trim(), "false");
    w.sync(); assert_eq!(w.local(".git/info/exclude"), ex); let m = w.local(".git/cortex-sync.json"); assert!(m.contains(&format!("\"projectId\": \"{ID}\"")) && m.contains("\"lastSync\": ") && m.contains("\"lastError\": null"), "{m}");
}
#[test]
fn clone_refuses_a_folder_with_files() { let w = World::new(); w.mine("mine.txt", "keep me"); assert_eq!(code(w.git.clone_project(ID, &w.local)), "exists"); assert_eq!(std::fs::read_dir(&w.local).unwrap().count(), 1); assert_eq!(w.local("mine.txt"), "keep me"); }
#[test]
fn clone_into_an_empty_folder() { let w = World::new(); std::fs::create_dir_all(&w.local).unwrap(); w.git.clone_project(ID, &w.local).unwrap(); assert!(w.local.join("main.tex").exists()); }
#[test]
fn no_token() { let w = World::with(None); let e = w.git.clone_project(ID, &w.local).unwrap_err(); assert_eq!(e.code, "notoken"); assert!(e.message.contains("Git token")); assert!(!w.local.exists()); }
#[test]
fn unknown_project() { let w = World::new(); assert_eq!(code(w.git.clone_project("ffffffffffffffffffffffff", &w.local)), "notfound"); assert!(!w.local.exists()); assert_eq!(std::fs::read_dir(w.local.parent().unwrap()).unwrap().count(), 0); }
#[test]
fn nothing_to_do() { let w = World::cloned(); assert_eq!(ok(w.sync()), (0, 0, vec![])); }
#[test]
fn edits_reach_overleaf_but_build_files_never() {
    let w = World::cloned(); let t = "line 1\nline 2 – meine Änderung\nline 3\n"; w.mine("main.tex", t); w.mine("neu.tex", "neu\n");
    for f in ["build/main.pdf", ".cortex.json", ".cortex-review.json", ".cortex-review-local.json", ".rustycortex-x"] { w.mine(f, "x"); }
    assert_eq!(ok(w.sync()), (2, 1, vec![])); assert_eq!(w.remote("main.tex"), t); assert_eq!(g(&w.bare, &["ls-tree", "-r", "--name-only", "master"]).lines().count(), 4); assert!(w.has_remote("neu.tex") && w.local.join(".cortex.json").exists());
    assert!(g(&w.bare, &["log", "-1", "--format=%s", "master"]).starts_with("Cortex: changes from "));
}
#[test]
fn different_files_and_lines_are_merged() {
    let w = World::cloned(); w.colleague("chapters/intro.tex", "Intro vom Kollegen\n"); w.mine("main.tex", "line 1 mine\nline 2\nline 3\n");
    assert_eq!(ok(w.sync()).2, ["chapters/intro.tex"]); assert_eq!(w.local("chapters/intro.tex"), "Intro vom Kollegen\n"); assert_eq!(w.remote("main.tex"), "line 1 mine\nline 2\nline 3\n");
    w.colleague("main.tex", "line 1 mine\nline 2\nline 3 colleague\n"); w.mine("main.tex", "line 1 again\nline 2\nline 3\n"); ok(w.sync());
    assert_eq!(w.local("main.tex"), "line 1 again\nline 2\nline 3 colleague\n"); assert_eq!(w.remote("main.tex"), w.local("main.tex"));
}
#[test]
fn only_downloading_makes_no_merge_commit() { let w = World::cloned(); w.colleague("Übung ß.tex", "x\n"); assert_eq!(ok(w.sync()), (0, 0, vec!["Übung ß.tex".into()])); assert_eq!(g(&w.local, &["rev-parse", "HEAD"]), g(&w.bare, &["rev-parse", "master"])); }
#[test]
fn abort_gives_my_state_back() {
    let w = World::conflict(); let s = w.status(); assert!(s.merging && s.conflicts.len() == 1 && s.last_error.is_none()); assert!(w.git.abort(&w.local).unwrap()); assert!(!w.git.abort(&w.local).unwrap());
    assert_eq!(w.local("main.tex"), "line 1\nline 2 MINE\nline 3\n"); assert_eq!(w.remote("main.tex"), "line 1\nline 2 THEIRS\nline 3\n"); let s = w.status(); assert_eq!((s.merging, s.unpushed), (false, 1));
}
#[test]
fn backup_refs_hold_my_state_and_are_limited() {
    let w = World::conflict(); let refs = || g(&w.local, &["for-each-ref", "--format=%(refname)", "refs/cortex/backup/"]).lines().map(String::from).collect::<Vec<_>>(); assert_eq!(g(&w.local, &["show", &format!("{}:main.tex", refs().last().unwrap())]), "line 1\nline 2 MINE\nline 3\n");
    w.git.abort(&w.local).unwrap(); for i in 0..40 { g(&w.local, &["update-ref", &format!("refs/cortex/backup/2020-01-01T00-00-{i:02}-000Z"), "HEAD"]); } w.sync(); assert_eq!(refs().len(), 30);
}
#[test]
fn keep_mine() {
    let w = World::conflict(); assert!(matches!(w.sync(), Synced::Conflict(_))); let v = w.git.versions(&w.local, "main.tex").unwrap(); assert!(v.mine.unwrap().contains("MINE") && v.theirs.unwrap().contains("THEIRS") && v.base.unwrap().contains("line 2\n"));
    assert_eq!(w.git.resolve(&w.local, "main.tex", Choice::Mine).unwrap(), 0); ok(w.sync()); assert_eq!(w.remote("main.tex"), "line 1\nline 2 MINE\nline 3\n");
}
#[test]
fn take_theirs() { let w = World::conflict(); w.git.resolve(&w.local, "main.tex", Choice::Theirs).unwrap(); ok(w.sync()); assert_eq!(w.local("main.tex"), "line 1\nline 2 THEIRS\nline 3\n"); assert_eq!(g(&w.local, &["status", "--porcelain"]).trim(), ""); }
#[test]
fn merged_by_hand() {
    let w = World::conflict(); assert!(w.local("main.tex").contains("<<<<<<< ")); assert_eq!(code(w.git.resolve(&w.local, "main.tex", Choice::Manual)), "markers");
    w.mine("main.tex", "line 1\nline 2 MINE and THEIRS\nline 3\n"); w.git.resolve(&w.local, "main.tex", Choice::Manual).unwrap(); w.mine("chapters/intro.tex", "<<<<<<< x\n"); assert_eq!(code(w.git.sync(&w.local)), "markers"); w.mine("chapters/intro.tex", "Intro\n");
    ok(w.sync()); assert_eq!(w.remote("main.tex"), "line 1\nline 2 MINE and THEIRS\nline 3\n");
}
#[test]
fn both_versions_of_a_picture() {
    let w = World::cloned(); w.mine("logo.overleaf.png", "already there"); w.colleague("logo.png", [0x89, 0, 9, 9]); w.mine("logo.png", [0x89, 0, 7, 7]);
    let Synced::Conflict(c) = w.sync() else { panic!() }; assert!(c[0].binary); w.git.resolve(&w.local, "logo.png", Choice::Both).unwrap(); ok(w.sync());
    let b = |f: &str| std::fs::read(w.local.join(f)).unwrap(); assert_eq!((b("logo.png"), b("logo.overleaf-2.png"), b("logo.overleaf.png")), (vec![0x89, 0, 7, 7], vec![0x89, 0, 9, 9], b"already there".to_vec()));
}
#[test]
fn deleted_on_one_side() {
    let w = World::cloned(); g(&w.col, &["rm", "-q", "chapters/intro.tex"]); g(&w.col, &["commit", "-qm", "rm"]); g(&w.col, &["push", "-q"]); w.mine("chapters/intro.tex", "Intro – erweitert\n");
    let Synced::Conflict(c) = w.sync() else { panic!() }; assert_eq!((c[0].kind, c[0].mine, c[0].theirs), (ConflictKind::DeletedOnOverleaf, true, false)); w.git.resolve(&w.local, "chapters/intro.tex", Choice::Mine).unwrap(); ok(w.sync()); assert_eq!(w.remote("chapters/intro.tex"), "Intro – erweitert\n");
    w.colleague("chapters/intro.tex", "Kollege\n"); std::fs::remove_file(w.local.join("chapters/intro.tex")).unwrap(); let Synced::Conflict(c) = w.sync() else { panic!() }; assert_eq!(c[0].kind, ConflictKind::DeletedByYou);
    w.git.resolve(&w.local, "chapters/intro.tex", Choice::Mine).unwrap(); ok(w.sync()); assert!(!w.has_remote("chapters/intro.tex"));
}
#[test]
fn a_colleague_is_faster() {
    let w = World::cloned(); w.mine("main.tex", "line 1 mine\nline 2\nline 3\n"); let mut n = 0; ok(w.git.sync_with(&w.local, &mut || { n += 1; w.colleague("chapters/intro.tex", "race\n") }).unwrap());
    assert_eq!((n, w.local("chapters/intro.tex"), w.remote("main.tex")), (1, "race\n".into(), "line 1 mine\nline 2\nline 3\n".into()));
}
#[test]
fn offline() {
    let w = World::cloned(); w.mine("main.tex", "offline edit\n"); let l = w.logs.clone(); let off = Git::with_base("http://127.0.0.1:9", Arc::new(T(Some(TOKEN))), move |s| l.lock().unwrap().push(s.into())); g(&w.local, &["remote", "set-url", "overleaf", &format!("http://127.0.0.1:9/{ID}")]);
    let e = off.sync(&w.local).unwrap_err(); assert_eq!(e.code, "offline"); assert!(!format!("{e:?}").contains(TOKEN)); assert_eq!(w.local("main.tex"), "offline edit\n"); assert_eq!(g(&w.local, &["show", "HEAD:main.tex"]), "offline edit\n");
    let logs = w.logs.lock().unwrap().join("\n"); assert!(logs.contains("git push") || logs.contains("git fetch")); assert!(!logs.contains(TOKEN)); let s = off.status(&w.local).unwrap(); assert_eq!((s.last_error.unwrap().0.as_str(), s.unpushed), ("offline", 1));
}
#[test]
fn one_sync_at_a_time() { let w = World::cloned(); w.mine("main.tex", "x\n"); let mut r = None; ok(w.git.sync_with(&w.local, &mut || r = Some(w.git.sync(&w.local))).unwrap()); assert_eq!(code(r.unwrap()), "busy"); ok(w.sync()); }
#[test]
fn plain_folder() { let w = World::new(); std::fs::create_dir_all(&w.local).unwrap(); assert_eq!(w.status(), Status { git: true, ..Status::default() }); assert_eq!(code(w.git.sync(&w.local)), "notlinked"); }
#[test]
fn status_counts() { let w = World::cloned(); w.mine("a.tex", "a"); w.mine("build/x.log", "x"); let s = w.status(); assert_eq!((s.linked, s.project_id.as_deref(), s.local_changes, s.unpushed), (true, Some(ID), 1, 0)); assert!(s.last_sync.is_some()); }
/// Another program writes a file between commit and merge: git refuses instead of overwriting it.
#[test]
fn late_changes_are_not_overwritten() {
    let w = World::cloned(); w.mine("neu.tex", "n\n"); w.colleague("other.tex", "o\n");
    let r = w.git.sync_with(&w.local, &mut || { w.mine("main.tex", "typed late\n"); w.colleague("main.tex", "line 1 colleague\nline 2\nline 3\n") }); assert!(r.is_err()); assert_eq!(w.local("main.tex"), "typed late\n");
    let Synced::Conflict(_) = w.sync() else { panic!() }; w.git.abort(&w.local).unwrap(); assert_eq!(w.local("main.tex"), "typed late\n");
}
