//! The cases of tests/e2e-save.js and tests/e2e-extern.js of the old app, without a window.
use rc_core::Waker;
use rc_project::{DocNote, Docs};
use rc_text::Edit;
use std::{fs, path::PathBuf, time::{Duration, Instant}};

fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("rc-save-{}", std::process::id())).join(n); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
fn sleep(ms: u64) { std::thread::sleep(Duration::from_millis(ms)); }
/// Frames of 5 ms until `f` is true.
fn until(d: &mut Docs, notes: &mut Vec<DocNote>, max: u64, mut f: impl FnMut(&mut Docs, &[DocNote]) -> bool) -> bool {
    let t = Instant::now(); loop { notes.extend(d.poll()); if f(d, notes) { return true; } if t.elapsed() > Duration::from_millis(max) { return false; } sleep(5); }
}
fn open(d: &mut Docs, r: &str) { let mut n = vec![]; d.open(r); assert!(until(d, &mut n, 3000, |d, _| d.get(r).is_some()), "{n:?}"); }
fn insert(d: &mut Docs, r: &str, at: usize, t: &str) { d.get_mut(r).unwrap().buf.edit(vec![Edit { range: at..at, text: t.into() }], None); }
fn text(d: &mut Docs, r: &str) -> String { d.get_mut(r).unwrap().buf.text().to_string() }
fn marks(d: &Docs, r: &str, del: bool) -> Vec<String> { let x = d.get(r).unwrap(); x.marks.all().iter().filter(|m| m.del == del).map(|m| x.buf.line(m.line)[m.a..m.e].to_string()).collect() }
fn toasts(n: &[DocNote]) -> String { n.iter().filter_map(|n| n.toast("Another program")).collect::<Vec<_>>().join("|") }
const R: &str = "chapters/big.tex";

#[test]
fn saving_never_empties_a_file() {
    let p = dir("save"); let f = p.join(R); fs::create_dir_all(f.parent().unwrap()).unwrap();
    let big: String = (0..1500).map(|i| format!("Zeile {i} mit etwas Text, damit die Datei nicht ganz klein ist.\n")).collect(); fs::write(&f, &big).unwrap();
    let mut d = Docs::new(&p, Waker::none()); open(&mut d, R); let mut notes = vec![];
    // 1. many overlapping saves and checks while typing
    let mut typed = String::new();
    for i in 0..250 { let c = &"abcdefgh "[i % 9..i % 9 + 1]; insert(&mut d, R, typed.len(), c); typed += c; d.save_all(); sleep(i as u64 % 3); d.save_all(); if i % 3 == 0 { d.check_now(); } notes.extend(d.poll()); let t = text(&mut d, R); assert!(t.len() == big.len() + typed.len() && t.starts_with(&typed)); }
    d.save_all(); assert!(until(&mut d, &mut notes, 5000, |d, _| d.settled())); assert_eq!(fs::read_to_string(&f).unwrap(), format!("{typed}{big}"));
    assert_eq!(toasts(&notes), ""); assert!(d.get(R).unwrap().marks.is_empty());
    // 2. another program empties the file for a moment, then writes it
    let full = text(&mut d, R); fs::write(&f, "").unwrap(); d.check_now(); let (g, t2) = (f.clone(), format!("{full}% extern\n"));
    let h = std::thread::spawn(move || { sleep(150); fs::write(g, t2).unwrap(); });
    assert!(until(&mut d, &mut notes, 6000, |d, _| { let t = text(d, R); assert!(t.len() >= full.len()); t.contains("% extern") })); h.join().unwrap();
}
#[test]
fn emptied_for_good_keeps_the_text() {
    let p = dir("empty"); fs::write(p.join("a.tex"), "one\ntwo\n").unwrap(); let mut d = Docs::new(&p, Waker::none()); open(&mut d, "a.tex"); let mut n = vec![];
    sleep(20); fs::write(p.join("a.tex"), "").unwrap(); assert!(until(&mut d, &mut n, 5000, |_, n| !n.is_empty()));
    sleep(1500); n.extend(d.poll()); assert_eq!(toasts(&n), "a.tex was emptied outside rustyCortex — your text is kept in the editor"); assert_eq!(text(&mut d, "a.tex"), "one\ntwo\n");
    insert(&mut d, "a.tex", 0, "x"); d.save_all(); assert!(until(&mut d, &mut n, 5000, |d, _| d.settled())); assert_eq!(fs::read_to_string(p.join("a.tex")).unwrap(), "xone\ntwo\n");
}
#[test]
fn outside_changes_show_and_are_marked() {
    let p = dir("extern"); fs::create_dir_all(p.join("chapters")).unwrap(); let big: String = (0..400).map(|i| format!("Zeile {i} mit etwas Text.\n")).collect();
    fs::write(p.join(R), &big).unwrap(); let z = "chapters/zwei.tex"; fs::write(p.join(z), "Erste Zeile.\nDas ist alt hier.\n").unwrap();
    let mut d = Docs::new(&p, Waker::none()); open(&mut d, R); d.set_project_texts(vec![R.into(), z.into()]); let mut n = vec![]; sleep(1300); n.extend(d.poll()); assert!(n.is_empty());
    let mut l: Vec<String> = big.split('\n').map(Into::into).collect(); l[3] = "Zeile 3 mit neuem Text.".into(); l.insert(6, "Ganz neue Zeile.".into()); l.remove(10); let want = l.join("\n");
    let t = Instant::now(); fs::write(p.join(R), &want).unwrap(); assert!(until(&mut d, &mut n, 6000, |d, _| text(d, R) == want)); let ms = t.elapsed().as_millis(); println!("shown after {ms} ms"); assert!(ms < 1500);
    assert_eq!(marks(&d, R, false), ["neuem", "Ganz neue Zeile."]); assert_eq!(marks(&d, R, true).len(), 1); assert_eq!(toasts(&n), "Another program changed big.tex (line 4) — marked until you click there"); assert!(!d.any_dirty());
    let x = d.get_mut(R).unwrap(); assert!(!x.marks.click(&x.buf, 20));
    insert(&mut d, R, 0, "Neu\n"); { let x = d.get_mut(R).unwrap(); x.marks.sync(&x.buf); } assert_eq!(marks(&d, R, false), ["neuem", "Ganz neue Zeile."]);
    d.save_all(); assert!(until(&mut d, &mut n, 3000, |d, _| d.settled())); assert_eq!(fs::read_to_string(p.join(R)).unwrap(), format!("Neu\n{want}")); sleep(1500); n.extend(d.poll()); assert_eq!(marks(&d, R, false).len(), 2);
    { let x = d.get_mut(R).unwrap(); assert!(x.marks.click(&x.buf, 4)); } assert_eq!(marks(&d, R, false), ["Ganz neue Zeile."]);
    // a chapter that is not open
    n.clear(); fs::write(p.join(z), "Erste Zeile.\nDas ist frisch hier.\n").unwrap(); assert!(until(&mut d, &mut n, 6000, |_, n| !n.is_empty())); assert_eq!(toasts(&n), "Another program changed zwei.tex — marked until you click there");
    open(&mut d, z); assert_eq!(marks(&d, z, false), ["frisch"]);
}
#[test]
fn merging_while_typing() {
    let p = dir("merge"); let f = p.join("a.tex"); fs::write(&f, "a\r\nb\r\nc\r\nd\r\n").unwrap(); let mut d = Docs::new(&p, Waker::none()); open(&mut d, "a.tex"); let mut n = vec![]; d.set_active(false);
    insert(&mut d, "a.tex", 0, "mine "); fs::write(&f, "a\r\nb\r\nc\r\ntheirs\r\n").unwrap(); d.save_all(); assert!(until(&mut d, &mut n, 5000, |d, _| d.settled() && !d.any_dirty()));
    assert_eq!(fs::read_to_string(&f).unwrap(), "mine a\r\nb\r\nc\r\ntheirs\r\n");
    // both changed the same line: the disk wins, the own line is handed out
    n.clear(); insert(&mut d, "a.tex", 0, "very "); fs::write(&f, "other a\r\nb\r\nc\r\ntheirs\r\n").unwrap(); d.save_all(); assert!(until(&mut d, &mut n, 5000, |d, _| d.settled()));
    assert_eq!(text(&mut d, "a.tex"), "other a\nb\nc\ntheirs\n"); assert!(n.iter().any(|x| matches!(x, DocNote::Lost { lines, .. } if lines == "very mine a")), "{n:?}");
    // undo back to the saved text is clean again; a dirty file cannot be closed
    insert(&mut d, "a.tex", 0, "z"); assert!(d.any_dirty() && !d.close("a.tex", false)); d.get_mut("a.tex").unwrap().buf.undo(); assert!(!d.any_dirty() && d.close("a.tex", false));
}
#[test]
fn failed_saves_keep_the_text_and_latin1_survives() {
    let p = dir("fail"); fs::create_dir(p.join("s")).unwrap(); fs::write(p.join("s/a.tex"), "x").unwrap(); fs::write(p.join("l.tex"), b"Gr\xfc\xdfe\r\n").unwrap();
    let mut d = Docs::new(&p, Waker::none()); open(&mut d, "s/a.tex"); open(&mut d, "l.tex"); assert_eq!(text(&mut d, "l.tex"), "Grüße\n");
    insert(&mut d, "l.tex", 0, "ö"); d.save_all(); let mut n = vec![]; assert!(until(&mut d, &mut n, 3000, |d, _| d.settled())); assert_eq!(fs::read(p.join("l.tex")).unwrap(), b"\xf6Gr\xfc\xdfe\r\n");
    insert(&mut d, "l.tex", 0, "€"); fs::remove_dir_all(p.join("s")).unwrap(); insert(&mut d, "s/a.tex", 0, "y"); d.save_all(); assert!(until(&mut d, &mut n, 3000, |d, _| d.settled()));
    assert_eq!(d.failed(), ["l.tex", "s/a.tex"]); assert!(toasts(&n).contains("Could not save s/a.tex: ")); assert_eq!(text(&mut d, "s/a.tex"), "yx"); assert!(!d.close("s/a.tex", false)); assert_eq!(fs::read(p.join("l.tex")).unwrap(), b"\xf6Gr\xfc\xdfe\r\n");
}
