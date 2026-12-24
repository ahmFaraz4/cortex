//! Port of tests/overleaf-web.test.js against the local stand-in.
use super::*;
use crate::fake::{c, m, t, Doc as FDoc, Fake, State, ANNA, D1, D2, ME, P};

struct X { f: Fake, web: Web, lines: Arc<Mutex<Vec<String>>> }
fn setup(o: impl FnOnce(&mut State)) -> X { let f = Fake::new(); f.with(o); client(f.url(), f) }
fn client(url: String, f: Fake) -> X { let lines = Arc::new(Mutex::new(vec![])); let l = lines.clone(); X { web: Web::with_site(&url, Arc::new(Jar::memory()), Duration::from_secs(3), move |s| l.lock().push(s.into())), f, lines } }
fn plain() -> X { setup(|_| {}) }
impl X { fn d(&self, id: &str) -> FDoc { self.f.doc(id) } fn sent(&self) -> Vec<Value> { self.f.with(|s| s.rt("applyOtUpdate")).into_iter().map(|a| a[1].clone()).collect() } fn threads(&self) -> usize { self.f.with(|s| s.threads.len()) } }
fn cat(text: &str, p: usize) -> String { String::from_utf16(&text.encode_utf16().skip(p).collect::<Vec<_>>()).unwrap() }
fn code<T>(r: Res<T>) -> String { match r { Ok(_) => "ok".into(), Err(Fail::Failed { code: "", .. }) => "failed".into(), Err(e) => e.code().into() } }

#[test]
fn review_with_file_position_author_and_time() {
    let x = plain(); let r = x.web.review(P).unwrap(); assert_eq!((r.user_id.as_str(), r.permission.as_str()), (ME, "owner")); assert_eq!(r.files.keys().collect::<Vec<_>>(), ["chapters/intro.tex", "main.tex"]);
    let f = &r.files["main.tex"]; let text = f.text.as_ref().unwrap(); assert_eq!((f.doc_id.as_str(), text), (D1, &x.d(D1).text)); for c in &f.comments { assert!(cat(text, c.p).starts_with(&c.text)); } assert_eq!(f.comments.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["äußere Wörter", "Messung"]);
    assert_eq!(f.changes.iter().map(|c| (c.kind, c.text.as_str(), c.author.as_str())).collect::<Vec<_>>(), [(Kind::Ins, "neue ", "Anna Müller"), (Kind::Del, "sehr ", "Test User")]); assert_eq!(f.changes[0].ts, 1796119200000);
    let a = &r.threads[&t(1)]; assert_eq!((a.messages.len(), a.messages[0].author.as_str(), a.resolved), (2, "Anna Müller", false)); let b = &r.threads[&t(2)]; assert_eq!((b.resolved, b.resolved_by.as_str(), b.resolved_at.is_some()), (true, "Test User", true));
    let l = x.lines.lock().join("\n"); assert!(l.contains("2 threads") && !["prüfen", "Messung", "me@example"].iter().any(|s| l.contains(s)), "the log holds no contents");
}
#[test]
fn review_refusals() {
    let x = setup(|s| s.signed_in = false); assert_eq!(x.web.review(P), Err(Fail::NotSignedIn)); assert_eq!(x.web.who(), Ok(None)); let x = plain(); assert_eq!(x.web.who(), Ok(Some("me@example.org".into())));
    assert_eq!(code(x.web.review("5f0000000000000000000009")), "noaccess"); assert_eq!(code(x.web.review("../x")), "failed"); let x = setup(|s| s.reject = true); let e = x.web.review(P).unwrap_err(); assert!(e.code() == "unreachable" && e.detail().contains("refused the connection"));
    assert_eq!(code(setup(|s| s.bad_format = true).web.review(P)), "unsupported"); assert_eq!(code(setup(|s| s.ot_stage = 1).web.review(P)), "unsupported"); let x = setup(|s| s.down = true); assert_eq!(code(x.web.review(P)), "unreachable"); assert!(x.web.who().is_err());
}
#[test]
fn newer_format_is_read_only() { let x = setup(|s| s.docs.get_mut(D1).unwrap().kind = Some("history-ot")); let r = x.web.review(P).unwrap(); let f = &r.files["main.tex"]; assert_eq!((f.readonly, &f.text, f.comments.len()), (true, &None, 2)); assert!(!r.files["chapters/intro.tex"].readonly); }
#[test]
fn session_cookie_decides() {
    let x = setup(|s| s.cookie = Some("overleaf_session2=abc".into())); assert_eq!(x.web.review(P), Err(Fail::NotSignedIn));
    x.web.jar().replace(vec![crate::Cookie { name: "overleaf_session2".into(), value: "abc".into(), domain: "127.0.0.1".into(), path: "/".into(), host_only: true, ..Default::default() }]).unwrap(); assert!(x.web.review(P).is_ok()); x.web.sign_out(); assert_eq!(x.web.review(P), Err(Fail::NotSignedIn));
}
#[test]
fn thread_actions() {
    use ThreadAction::*; let x = plain();
    let go = |a: ThreadAction, want: String, body: Option<Value>| { x.f.with(|s| s.log.clear()); let r = x.web.thread(P, &a, &Users::new()).unwrap().unwrap(); let q = x.f.with(|s| s.http())[0].clone(); assert_eq!((&q["http"], &q["csrf"]), (&json!(want), &json!("csrf-1"))); if let Some(b) = body { assert_eq!(q["body"], b); } r };
    let r = go(Reply { thread: t(1), content: "Fertig ✓".into() }, format!("POST /thread/{}/messages", t(1)), Some(json!({"content": "Fertig ✓"}))); assert_eq!(r[&t(1)].messages[2].content, "Fertig ✓");
    let r = go(Edit { thread: t(1), message: m(2), content: "Neu".into() }, format!("POST /thread/{}/messages/{}/edit", t(1), m(2)), Some(json!({"content": "Neu"}))); assert_eq!(r[&t(1)].messages[1].content, "Neu");
    let r = go(DeleteMessage { thread: t(1), message: m(2) }, format!("DELETE /thread/{}/own-messages/{}", t(1), m(2)), None); assert_eq!(r[&t(1)].messages.len(), 2);
    let r = go(Resolve { thread: t(1), doc: D1.into() }, format!("POST /doc/{D1}/thread/{}/resolve", t(1)), None); assert!(r[&t(1)].resolved);
    let r = go(Reopen { thread: t(1), doc: D1.into() }, format!("POST /doc/{D1}/thread/{}/reopen", t(1)), None); assert!(!r[&t(1)].resolved);
    let r = go(DeleteThread { thread: t(1), doc: D1.into() }, format!("DELETE /doc/{D1}/thread/{}", t(1)), None); assert!(!r.contains_key(&t(1)));
}
#[test]
fn thread_errors() {
    use ThreadAction::*; let x = plain(); let go = |a| code(x.web.thread(P, &a, &Users::new())); let re = |s: &str| Reply { thread: t(1), content: s.into() };
    for a in [Reply { thread: "../../x".into(), content: "a".into() }, Resolve { thread: t(1), doc: "".into() }, re("  "), Edit { thread: t(1), message: "1".into(), content: "a".into() }] { assert_eq!(go(a), "failed"); } assert!(x.f.with(|s| s.log.is_empty()));
    assert_eq!(go(re("a")), "ok"); x.f.with(|s| s.csrf = "csrf-2".into()); assert_eq!(go(re("b")), "ok"); assert_eq!(x.f.with(|s| s.threads[&t(1)]["messages"].as_array().unwrap().len()), 4);
    let res = || Resolve { thread: t(1), doc: D1.into() }; x.f.with(|s| s.faults.http = 500); assert!(x.web.thread(P, &res(), &Users::new()).unwrap_err().detail().contains("500")); x.f.with(|s| s.faults.http = 401); assert_eq!(go(res()), "notsignedin");
}
#[test]
fn accept() {
    let x = plain(); let before = x.d(D1).text; x.web.accept(P, D1, &[c(1), c(2)]).unwrap(); let q = x.f.with(|s| s.http())[0].clone(); assert_eq!((&q["http"], &q["body"], &q["csrf"]), (&json!(format!("POST /doc/{D1}/changes/accept")), &json!({"change_ids": [c(1), c(2)]}), &json!("csrf-1")));
    assert_eq!((x.d(D1).text, x.d(D1).changes.len()), (before, 0)); assert_eq!(code(x.web.accept(P, D1, &[])), "failed"); assert_eq!(code(x.web.accept(P, D1, &["x".into()])), "failed");
}
#[test]
fn reject() {
    let x = plain(); let r = x.web.reject(P, D1, &[c(1)]).unwrap(); let d = x.d(D1); assert_eq!((&r.text, d.changes.len()), (&d.text, 1)); assert!(d.text.contains("Wörter und Daten."));
    let r = x.web.reject(P, D1, &[c(2)]).unwrap(); let d = x.d(D1); assert!(d.text.contains("Die Messung war sehr gut.") && d.changes.is_empty() && r.text == d.text);
    let r = x.web.reject(P, D2, &[c(3), c(4)]).unwrap(); let d = x.d(D2); assert!(d.text.contains("\nLetzter Satz im Kapitel.") && d.changes.is_empty() && r.n == 2); let u = &x.sent()[0]; assert_eq!((u.as_object().unwrap().len(), &u["v"]), (3, &json!(7)));
}
#[test]
fn reject_retries_once_and_never_twice() {
    let x = setup(|s| s.faults.ot_error = 1); x.web.reject(P, D1, &[c(1)]).unwrap(); assert_eq!((x.sent().len(), x.f.with(|s| s.rt("joinDoc").len())), (2, 2));
    let x = setup(|s| s.faults.ot_error = 9); let b = x.d(D1).text; assert_eq!(code(x.web.reject(P, D1, &[c(1)])), "failed"); assert_eq!((x.sent().len(), x.d(D1).text), (2, b));
    let x = setup(|s| s.faults.lost = 1); let r = x.web.reject(P, D1, &[c(2)]).unwrap(); assert_eq!(x.sent().len(), 1); let d = x.d(D1); assert_eq!(d.text.matches("sehr ").count(), 1); assert_eq!(r.text, d.text);
}
#[test]
fn reject_refusals() {
    for p in ["readOnly", "review"] { let x = setup(|s| s.permission = p); assert_eq!(code(x.web.reject(P, D1, &[c(1)])), "noaccess"); assert!(x.sent().is_empty()); }
    let x = plain(); assert_eq!(code(x.web.reject(P, D1, &[c(99)])), "gone"); x.f.with(|s| s.docs.get_mut(D1).unwrap().kind = Some("history-ot")); assert_eq!(code(x.web.reject(P, D1, &[c(1)])), "unsupported"); assert!(x.sent().is_empty());
}
#[test]
fn new_comment() {
    let x = plain(); let text = x.d(D1).text; let com = |file: &str, text: &str, p, q: &str, s: &str| x.web.comment(P, file, text, p, q, s); let r = com("main.tex", &text, text.find("Grüße").unwrap(), "Grüße", "Schöner Anfang").unwrap(); let find = |id: &str| x.d(D1).comments.into_iter().find(|c| c["id"] == id).unwrap()["op"].clone();
    assert_eq!(find(&r.thread), json!({"c": "Grüße", "p": rt::to_u16(&text, text.find("Grüße").unwrap()), "t": r.thread})); assert_eq!(x.f.with(|s| s.threads[&r.thread]["messages"][0]["content"].clone()), "Schöner Anfang"); assert_eq!(x.d(D1).text, text); assert!(!x.f.with(|s| s.log.iter().any(|l| l["nonAscii"] == true)), "packets are plain ASCII");
    // the local text has one more line in front (not uploaded yet): the comment lands on the same words on Overleaf
    let q = text.find("Messung").unwrap(); let mv = com("main.tex", &format!("% neu\n{text}"), q + 6, "Messung", "b").unwrap(); let q16 = rt::to_u16(&text, q); assert_eq!(find(&mv.thread)["p"], q16); let f = mv.back.unwrap().file; assert!(f.doc_id == D1 && f.comments.iter().any(|c| c.thread_id == mv.thread && c.p == q16), "the new ranges come back");
    let n = x.threads(); let other = text.replace("Grüße", "Hallo"); assert_eq!(com("main.tex", &other, other.find("Hallo").unwrap(), "Hallo", "a"), Err(Fail::OutOfSync)); let p = text.find("Grüße").unwrap();
    assert_eq!(code(com("nope.tex", &text, p, "Grüße", "a")), "gone"); assert_eq!(code(com("main.tex", &text, p + 1, "Grüße", "a")), "failed"); assert_eq!(code(com("main.tex", &text, p, "Grüße", " \n")), "failed"); assert_eq!(x.threads(), n, "no message without a place in the text");
}
#[test]
fn comment_failures() {
    let go = |x: &X| { let t = x.d(D1).text; x.web.comment(P, "main.tex", &t, t.find("gut").unwrap(), "gut", "?") }; let x = setup(|s| s.faults.ot_error = 9); assert_eq!(code(go(&x)), "failed"); assert_eq!(x.threads(), 2);
    let x = setup(|s| s.faults.lost = 1); let r = go(&x).unwrap(); assert_eq!((x.threads(), x.f.with(|s| s.threads[&r.thread]["messages"].as_array().unwrap().len()), x.d(D1).comments.len()), (3, 1, 3));
}
#[test]
fn helpers() {
    let ops = |t: &str, l: &[Value]| reject_ops(t, &l.iter().collect::<Vec<_>>()).map(|r| r.1); let ch = |k: &str, s: &str, p: usize| json!({"op": {k: s, "p": p}});
    assert_eq!(ops("foo quux baz", &[ch("i", "quux", 4), ch("d", "bar", 8)]).unwrap(), "foo bar baz"); assert_eq!(ops("ab", &[ch("d", "1", 1), ch("d", "2", 1), ch("i", "b", 1)]).unwrap(), "a12"); assert_eq!(ops("abc", &[ch("i", "x", 1)]), None); assert_eq!(ops("abc", &[ch("d", "x", 9)]), None);
    let id = new_id(); assert!(is_id(&id) && id != new_id()); assert_eq!(doc_paths(&json!([{"docs": [{"_id": "1", "name": "a.tex"}], "folders": [{"name": "k", "docs": [{"_id": "2", "name": "b.tex"}], "folders": []}]}])), BTreeMap::from([("1".into(), "a.tex".into()), ("2".into(), "k/b.tex".into())]));
    assert_eq!(meta(r#"<META data-x name='ol-x' content="a &quot;b&quot; &amp;amp;">"#, "ol-x").unwrap(), "a \"b\" &amp;"); assert_eq!(Socket::decode("\u{fffd}3\u{fffd}ä🎉\u{fffd}2\u{fffd}ab"), ["ä🎉", "ab"]); assert_eq!(utf8("GrÃ¼ÃŸe"), "GrÃ¼ÃŸe"); assert_eq!(utf8("Gr\u{c3}\u{bc}n"), "Grün");
}
/// Rejecting every change of randomly edited texts restores the original.
#[test]
fn reject_everything() {
    let mut seed = 7u64; let mut rnd = |n: u64| { seed = (seed * 1103515245 + 12345) % 2147483648; seed % n };
    for _ in 0..3000 {
        let (mut orig, mut cur, mut l) = (String::new(), String::new(), vec![]);
        for _ in 0..1 + rnd(7) { let what = rnd(3); let w: String = (0..1 + rnd(4)).map(|_| ['a', '🎉', 'c', ' ', 'ü'][rnd(5) as usize]).collect(); let p = rt::len_u16(&cur); match what { 0 => { orig += &w; cur += &w; } 1 => { orig += &w; l.push(json!({"op": {"d": w, "p": p}})); } _ => { l.push(json!({"op": {"i": w, "p": p}})); cur += &w; } } }
        assert_eq!(reject_ops(&cur, &l.iter().collect::<Vec<_>>()).unwrap().1, orig, "{cur} {l:?}");
    }
}
#[test]
fn track_an_insertion() {
    let x = plain(); let base = x.d(D1).text; let text = base.replace("Die Messung", "Die zweite Messung"); let r = x.web.track(P, "main.tex", &base, &text).unwrap(); assert_eq!((r.sent, r.conflicts), (1, 0)); assert_eq!(x.d(D1).text, text);
    let u = &x.sent()[0]; let tc = u["meta"]["tc"].as_str().unwrap(); assert!(tc.len() == 18 && tc.bytes().all(|b| b.is_ascii_hexdigit())); assert_eq!(u["op"], json!([{"p": rt::to_u16(&base, base.find("Messung").unwrap()), "i": "zweite "}]));
    let ch = x.d(D1).changes.into_iter().find(|c| c["op"]["i"] == "zweite ").unwrap(); let id = format!("{tc}000001"); assert_eq!((&ch["id"], &ch["metadata"]["user_id"]), (&json!(id), &json!(ME)));
    let b = r.back.unwrap(); assert!(b.file.changes.iter().any(|c| c.id == id && c.kind == Kind::Ins && c.user_id == ME && c.author == "Test User" && cat(b.file.text.as_ref().unwrap(), c.p).starts_with("zweite "))); assert_eq!((b.file.text.unwrap(), b.user_id.as_str()), (text.clone(), ME));
    let l = x.lines.lock().join("\n"); assert!(!l.contains("zweite") && !l.contains("Messung")); assert_eq!(x.web.track(P, "main.tex", &text, &text), Ok(Tracked { sent: 0, conflicts: 0, back: None }));
}
#[test]
fn track_deletions_and_undo() {
    let x = plain(); let t0 = x.d(D1).text; let go = |a: &str, b: &str| x.web.track(P, "main.tex", a, b).unwrap(); let has = |k: &str, s: &str| x.d(D1).changes.iter().any(|c| c["op"][k].as_str().is_some_and(|t| t.contains(s)));
    let t1 = t0.replace("Die Messung", "Die"); go(&t0, &t1); assert!(x.d(D1).changes.iter().any(|c| c["op"]["d"] == " Messung" || c["op"]["d"] == "Messung ")); assert_eq!(x.d(D1).text, t1);
    // undo: the same text comes back at the same place → the deletion disappears, no insertion is recorded
    go(&t1, &t0); assert_eq!(x.d(D1).text, t0); assert!(!has("d", "Messung") && !has("i", "Messung")); assert_eq!(x.sent()[1]["op"][0]["u"], true);
    // type a word and remove it again: the suggestion simply disappears
    let t2 = t0.replace("Daten", "Daten heute"); go(&t0, &t2); let n = x.d(D1).changes.len(); go(&t2, &t0); assert_eq!((x.d(D1).text, x.d(D1).changes.len()), (t0, n - 1)); assert!(!has("i", "heute") && !has("d", "heute"));
}
#[test]
fn track_with_a_colleague() {
    let x = plain(); let base = x.d(D1).text; let mine = base.replace("Die Messung", "Die erste Messung"); x.f.edit(D1, json!([{"p": rt::to_u16(&base, base.find("\\end{document}").unwrap()), "i": "Anhang.\n"}]), None); assert!(x.d(D1).changes.iter().all(|c| c["metadata"]["user_id"] != ANNA || c["op"]["i"] != "Anhang.\n"));
    let r = x.web.track(P, "main.tex", &base, &mine).unwrap(); assert_eq!(r.conflicts, 0); assert_eq!(x.d(D1).text, mine.replace("\\end{document}", "Anhang.\n\\end{document}")); assert_eq!(x.sent()[0]["op"].as_array().unwrap().iter().map(|o| o["i"].clone()).collect::<Vec<_>>(), ["erste "]);
}
#[test]
fn track_lost_answers_and_retries() {
    let x = setup(|s| s.faults.lost = 1); let base = x.d(D1).text; x.web.track(P, "main.tex", &base, &base.replace("gut.", "gut. Sehr gut.")).unwrap(); assert_eq!((x.sent().len(), x.d(D1).text.matches("Sehr gut.").count()), (1, 1));
    let x = setup(|s| s.faults.ot_error = 1); let text = format!("{base}% Ende\n"); x.web.track(P, "main.tex", &base, &text).unwrap(); assert_eq!((x.sent().len(), x.d(D1).text), (2, text));
    let x = setup(|s| s.faults.ot_error = 9); assert_eq!(code(x.web.track(P, "main.tex", &base, &format!("{base}x"))), "failed"); assert_eq!((x.sent().len(), x.d(D1).text), (2, base));
}
#[test]
fn track_refusals() {
    let base = plain().d(D1).text; let more = format!("{base}x"); let x = setup(|s| s.permission = "readOnly"); assert_eq!(code(x.web.track(P, "main.tex", &base, &more)), "noaccess"); assert!(x.sent().is_empty());
    let x = setup(|s| s.permission = "review"); x.web.track(P, "main.tex", &base, &more).unwrap(); assert!(x.d(D1).changes.iter().any(|c| c["op"]["i"] == "x")); assert_eq!(setup(|s| s.signed_in = false).web.track(P, "main.tex", &base, &more), Err(Fail::NotSignedIn));
    let x = plain(); assert_eq!(code(x.web.track(P, "neu.tex", "", "x")), "gone"); assert_eq!(code(x.web.track("nope", "main.tex", &base, &more)), "failed");
}
/// The same client against the stand-in of the old app, so that the port of the stand-in cannot hide a mistake.
#[test]
fn against_the_old_stand_in() {
    let js = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fake-overleaf.js"); if rc_core::proc::which("node").is_none() || !js.exists() { eprintln!("skipped: no node"); return; }
    struct K(std::process::Child); impl Drop for K { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } } let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut k = K(std::process::Command::new("node").arg(js).arg(port.to_string()).stdout(std::process::Stdio::piped()).spawn().unwrap()); let mut l = String::new(); std::io::BufRead::read_line(&mut std::io::BufReader::new(k.0.stdout.take().unwrap()), &mut l).unwrap();
    let x = client(format!("http://127.0.0.1:{port}"), Fake::new()); let r = x.web.review(P).unwrap(); let own = plain().web.review(P).unwrap(); assert_eq!((&r.files, &r.threads, &r.users), (&own.files, &own.threads, &own.users)); let base = r.files["main.tex"].text.clone().unwrap();
    let text = base.replace("Die Messung", "Die 🎉 zweite").replace("Grüße an ", ""); let b = x.web.track(P, "main.tex", &base, &text).unwrap(); assert_eq!(b.back.unwrap().file.text.unwrap(), text); x.web.track(P, "main.tex", &text, &base).unwrap(); x.web.reject(P, D1, &[c(1), c(2)]).unwrap();
    let c = x.web.comment(P, "main.tex", &base, base.find("Daten").unwrap(), "Daten", "Übung").unwrap(); x.web.accept(P, D2, &[super::tests::c(3)]).unwrap(); let r = x.web.review(P).unwrap(); assert_eq!(r.threads[&c.thread].messages[0].content, "Übung"); assert_eq!(r.files["main.tex"].text.as_ref().unwrap(), &base.replace("neue ", "").replace("war gut", "war sehr gut")); assert_eq!(r.files["chapters/intro.tex"].changes.len(), 1);
}
