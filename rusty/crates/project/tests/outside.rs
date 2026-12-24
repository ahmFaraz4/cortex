//! Another program writes at the worst moment. Neither its change nor the user's text may get lost, with LF and CRLF files.
use rc_core::{fsio, Waker};
use rc_project::{DocNote, Docs};
use rc_text::Edit;
use std::{fs, io::{Read, Seek, Write}, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Arc}, time::{Duration, Instant}};

const R: &str = "a.tex";
const N: usize = 60;
fn text0(eol: &str) -> String { (0..N).map(|i| format!("Zeile {i} mit Text.{eol}")).collect() }
fn start(n: &str, eol: &str) -> (Docs, PathBuf) {
    let d = std::env::temp_dir().join(format!("rc-outside-{}", std::process::id())).join(n); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); let f = d.join(R); fs::write(&f, text0(eol)).unwrap();
    let mut d = Docs::new(&d, Waker::none()); d.open(R); assert!(until(&mut d, |d| d.get(R).is_some())); (d, f)
}
fn frame(d: &mut Docs) { for n in d.poll() { assert!(!matches!(n, DocNote::Lost { .. } | DocNote::SaveFailed { .. }), "{n:?}"); } }
fn until(d: &mut Docs, mut f: impl FnMut(&mut Docs) -> bool) -> bool { let t = Instant::now(); loop { frame(d); if f(d) { return true; } if t.elapsed() > Duration::from_secs(8) { return false; } std::thread::sleep(Duration::from_millis(2)); } }
fn text(d: &Docs) -> String { d.get(R).unwrap().buf.lines().iter().map(|l| &**l).collect::<Vec<_>>().join("\n") }
/// The user types at the end of a line.
fn typed(d: &mut Docs, line: usize, t: &str) { let b = &mut d.get_mut(R).unwrap().buf; let at = b.text().split('\n').take(line + 1).map(|l| l.len() + 1).sum::<usize>() - 1; b.edit(vec![Edit { range: at..at, text: t.into() }], None); }
/// Another program that looks before it writes: one handle for both; it waits while somebody else has the file.
fn outside(f: &Path, from: &str, to: &str) {
    let go = || { let t = Instant::now(); loop {
        let mut o = fs::OpenOptions::new(); o.read(true).write(true);
        #[cfg(windows)]
        { use std::os::windows::fs::OpenOptionsExt; o.share_mode(1); }
        match o.open(f) {
            Ok(mut h) => { let mut s = String::new(); h.read_to_string(&mut s).unwrap(); let n = s.replacen(from, to, 1); assert_ne!(n, s, "{from}"); h.rewind().unwrap(); h.write_all(n.as_bytes()).unwrap(); return h.set_len(n.len() as u64).unwrap(); }
            Err(e) => { assert!(t.elapsed() < Duration::from_secs(5), "{e}"); std::thread::sleep(Duration::from_millis(1)); }
        }
    } };
    // no file locks outside Windows: there the test leaves out the gap that `fsio::update_raw` names
    if cfg!(windows) { go() } else { fsio::in_turn(f, go) }
}
fn both(d: &mut Docs, f: &Path, eol: &str, want: &[&str]) {
    let ok = until(d, |d| { let t = text(d); d.settled() && !d.any_dirty() && want.iter().all(|w| t.contains(w)) && fs::read_to_string(f).is_ok_and(|x| x == t.replace('\n', eol)) });
    assert!(ok, "{want:?} dirty {} \neditor:\n{}\ndisk:\n{}", d.any_dirty(), text(d), fs::read_to_string(f).unwrap());
}
fn each(f: impl Fn(&str, &str)) { f("lf", "\n"); f("crlf", "\r\n"); }

/// The case of e2e/extern.json: the write falls exactly between our compare and our write.
#[test]
fn write_between_compare_and_save() { each(|n, eol| {
    let (mut d, f) = start(&format!("gap-{n}"), eol); d.set_active(false); let hits = Arc::new(AtomicUsize::new(0));
    let (g, h) = (f.clone(), hits.clone()); d.files().test_hook(Some(Box::new(move |held| if !held && h.fetch_add(1, SeqCst) == 0 { fs::write(&g, fs::read_to_string(&g).unwrap().replace("Zeile 9 mit", "Row 9 with")).unwrap(); })));
    typed(&mut d, 1, " XYZ"); d.save_all(); both(&mut d, &f, eol, &["Zeile 1 mit Text. XYZ", "Row 9 with"]); assert!(hits.load(SeqCst) >= 2); d.files().test_hook(None);
}); }
/// The other possible cause of that case: the write right after our save leaves the same time stamp.
#[test]
fn same_time_stamp_as_our_save() { each(|n, eol| {
    let (mut d, f) = start(&format!("stamp-{n}"), eol); typed(&mut d, 1, " XYZ"); d.save_all(); both(&mut d, &f, eol, &["XYZ"]);
    let m = fs::metadata(&f).unwrap().modified().unwrap(); outside(&f, "Zeile 9 mit", "Row 9 with"); fs::OpenOptions::new().write(true).open(&f).unwrap().set_modified(m).unwrap(); both(&mut d, &f, eol, &["XYZ", "Row 9 with"]);
}); }
/// While we compare and write nobody else can write, replace or delete the file (Windows only: other systems have no such lock).
#[cfg(windows)]
#[test]
fn locked_while_saving() {
    let (mut d, f) = start("held", "\r\n"); let g = f.clone(); let n = Arc::new(AtomicUsize::new(0)); let m = n.clone();
    d.files().test_hook(Some(Box::new(move |held| if held { assert!(fs::write(&g, "x").is_err() && fs::remove_file(&g).is_err()); m.fetch_add(1, SeqCst); }))); typed(&mut d, 1, " XYZ"); d.save_all(); both(&mut d, &f, "\r\n", &["Text. XYZ"]); assert_eq!(n.load(SeqCst), 1); d.files().test_hook(None);
    // somebody keeps it open for writing: the save fails, the text stays unsaved in the editor, the next save works
    let h = fs::OpenOptions::new().write(true).open(&f).unwrap(); typed(&mut d, 2, " ABC"); d.save_all(); let t = Instant::now(); let mut failed = false;
    while !failed && t.elapsed() < Duration::from_secs(8) { failed = d.poll().iter().any(|n| matches!(n, DocNote::SaveFailed { .. })); std::thread::sleep(Duration::from_millis(5)); }
    assert!(failed && d.any_dirty() && text(&d).contains(" ABC") && !fs::read_to_string(&f).unwrap().contains(" ABC")); drop(h); d.save_all(); both(&mut d, &f, "\r\n", &[" XYZ", " ABC"]);
}
/// Another program put the text back that we had replaced: also a change, not "still our base".
#[test]
fn back_to_the_older_text() {
    let (mut d, f) = start("back", "\n"); typed(&mut d, 1, " XYZ"); d.save_all(); both(&mut d, &f, "\n", &["XYZ"]); d.set_active(false);
    fs::write(&f, text0("\n")).unwrap(); typed(&mut d, 5, " ABC"); d.save_all(); both(&mut d, &f, "\n", &[" ABC"]); assert!(!text(&d).contains("XYZ"));
}
/// The other program read the file before our save and writes after it. Our text comes back, its change stays.
#[test]
fn outside_program_with_an_old_copy() { each(|n, eol| {
    let (mut d, f) = start(&format!("stale-{n}"), eol); let old = fs::read_to_string(&f).unwrap(); typed(&mut d, 1, " XY"); d.save_all(); both(&mut d, &f, eol, &["XY"]); typed(&mut d, 1, "Z"); d.save_all(); both(&mut d, &f, eol, &["XYZ"]);
    fs::write(&f, old.replace("Zeile 9 mit", "Row 9 with")).unwrap(); both(&mut d, &f, eol, &["Zeile 1 mit Text. XYZ", "Row 9 with"]);
    // it deletes our fresh line on purpose: that stays
    typed(&mut d, 20, " neu"); d.save_all(); both(&mut d, &f, eol, &[" neu"]); outside(&f, &format!("Zeile 20 mit Text. neu{eol}"), ""); assert!(until(&mut d, |d| !text(d).contains(" neu"))); both(&mut d, &f, eol, &["XYZ"]); assert!(!text(&d).contains(" neu"));
}); }
/// Own change on disk (updated references) while a save is queued.
#[test]
fn own_edit_while_saving() {
    let (mut d, f) = start("edit", "\n"); let fl = d.files(); typed(&mut d, 1, " XYZ"); let (was, now) = fl.edit(R, |t| Some(t.replace("Zeile 9 mit", "Row 9 with"))).unwrap().unwrap(); d.save_all(); d.apply_own(R, &was, &now); both(&mut d, &f, "\n", &["XYZ", "Row 9 with"]);
}
/// The own change and the typing are on the same line: the typed line is handed out, never dropped silently.
#[test]
fn own_edit_of_the_line_being_typed() {
    let (mut d, _) = start("edit-same", "\n"); let fl = d.files(); typed(&mut d, 9, " XYZ"); let (was, now) = fl.edit(R, |t| Some(t.replace("Zeile 9 mit", "Row 9 with"))).unwrap().unwrap(); d.apply_own(R, &was, &now);
    assert!(text(&d).contains("Row 9 with")); assert!(d.poll().iter().any(|n| matches!(n, rc_project::DocNote::Lost { lines, .. } if lines.contains("XYZ"))));
}
/// Many rounds: the outside write moves over the whole time of a save (0 … 3 ms after it was started).
#[test]
fn rounds_of_outside_writes_during_saves() { each(|n, eol| {
    let (mut d, f) = start(&format!("rounds-{n}"), eol); let mut want: Vec<String> = vec![];
    for i in 0..100 {
        let (own, l) = (i % 25 * 2, 1 + i % 25 * 2); let (a, b) = (format!(" m{i}."), format!(" z{i}. ")); let (from, to) = (format!("Zeile {l} "), format!("Zeile {l} {b}"));
        typed(&mut d, own, &a); let g = f.clone(); let t = std::thread::spawn(move || { let s = Instant::now(); while s.elapsed() < Duration::from_micros(i as u64 * 30) { std::hint::spin_loop(); } outside(&g, &from, &to); });
        d.save_all(); frame(&mut d); t.join().unwrap(); d.check_now(); want.push(a); want.push(b);
        let w: Vec<&str> = want.iter().map(|s| &**s).collect(); both(&mut d, &f, eol, &w);
    }
}); }
/// Both write as fast as they can.
#[test]
fn burst() { each(|n, eol| {
    let (mut d, f) = start(&format!("burst-{n}"), eol); let g = f.clone();
    let t = std::thread::spawn(move || for i in 0..200 { let l = 1 + i % 25 * 2; outside(&g, &format!("Zeile {l} "), &format!("Zeile {l} z{i}. ")); std::thread::sleep(Duration::from_millis(i as u64 % 13)); });
    let mut i = 0; while !t.is_finished() { typed(&mut d, i % 25 * 2, &format!(" m{i}.")); i += 1; d.save_all(); for _ in 0..3 { frame(&mut d); std::thread::sleep(Duration::from_millis(2)); } } t.join().unwrap(); d.save_all(); d.check_now();
    let want: Vec<String> = (0..200).map(|k| format!(" z{k}.")).chain((0..i).map(|k| format!(" m{k}."))).collect(); let w: Vec<&str> = want.iter().map(|s| &**s).collect(); both(&mut d, &f, eol, &w);
}); }
/// Not a check but a measurement for the log (written past the capture of the test runner): how often do two writes in a row
/// have the same time stamp on this computer? That was one of the two ways to miss an outside change.
#[test]
fn how_often_two_writes_have_one_stamp() {
    let (_d, f) = start("ticks", "\n"); let mut out = String::new(); let m = || fs::metadata(&f).unwrap().modified().unwrap();
    for ms in [0u64, 1, 2, 5, 10, 20] { let mut same = 0; for i in 0..50 { fs::write(&f, format!("a{i}")).unwrap(); let a = m(); let t = Instant::now(); while t.elapsed() < Duration::from_millis(ms) { std::hint::spin_loop(); } fs::write(&f, format!("b{i}")).unwrap(); same += usize::from(m() == a); } out += &format!(" {ms} ms apart: {same} of 50;"); }
    let _ = std::io::stderr().write_all(format!("STAMPS equal for two writes{out}\n").as_bytes());
}
