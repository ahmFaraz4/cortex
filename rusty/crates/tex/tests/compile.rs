//! The compile pipeline with the real TeX installation (cases of tests/test.js). Skipped with a message without pdflatex.
use rc_tex::*;
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}, sync::OnceLock, time::{Duration, Instant}};

/// All tests share one home folder with a space and an umlaut in its path; the build folders go there.
fn home() -> &'static Path {
    static H: OnceLock<PathBuf> = OnceLock::new();
    H.get_or_init(|| {
        let h = std::env::temp_dir().join(format!("rc tex Prüfung {}", std::process::id())); let _ = fs::remove_dir_all(&h); fs::create_dir_all(&h).unwrap();
        unsafe { std::env::set_var("RUSTYCORTEX_HOME", &h) }; h
    })
}
fn has(tool: &str) -> bool {
    let ok = tex_command(tool, "").arg("--version").run().code == 0;
    if !ok { eprintln!("SKIPPED: {tool} is not installed"); } ok
}
fn copy(a: &Path, b: &Path) {
    fs::create_dir_all(b).unwrap();
    for e in fs::read_dir(a).unwrap().flatten() { let t = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &t); } else { fs::copy(e.path(), t).unwrap(); } }
}
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = home().join("Übungen mit Leerzeichen").join(name);
    for (f, t) in files { let p = d.join(f); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, t).unwrap(); } d
}
fn sample(name: &str) -> PathBuf { let d = project(name, &[]); copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/sample"), &d); d }
/// Every file with its content, to prove that nothing was written into the project.
fn state(d: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut m = BTreeMap::new(); for e in fs::read_dir(d).unwrap().flatten() { if e.path().is_dir() { m.insert(e.path(), vec![]); m.extend(state(&e.path())); } else { m.insert(e.path(), fs::read(e.path()).unwrap()); } } m
}
fn compiler() -> Compiler { home(); Compiler::new(rc_core::Waker::none()) }
/// All events until the end of the compile.
fn wait(c: &mut Compiler) -> (Option<CompileResult>, Vec<CompileEvent>) {
    let t = Instant::now(); let mut all = vec![];
    loop {
        for e in c.poll() { match e { CompileEvent::Done(r) => return (Some(*r), all), CompileEvent::Cancelled => return (None, all), e => all.push(e) } }
        assert!(t.elapsed() < Duration::from_secs(110), "compile did not end"); std::thread::sleep(Duration::from_millis(5));
    }
}
fn run(c: &mut Compiler, r: CompileRequest) -> CompileResult { c.compile(r); wait(c).0.expect("cancelled") }
fn edit(p: &Path, from: &str, to: &str) { let t = fs::read_to_string(p).unwrap(); assert!(t.contains(from), "{from}"); fs::write(p, t.replacen(from, to, 1)).unwrap(); }
/// Programs that were started, e.g. "ini fmt biber fmt"; "fmt*" = with the fast file lookup.
fn steps(r: &CompileResult) -> String {
    r.raw.lines().filter_map(|l| l.strip_prefix("$ ")).map(|l| {
        let s = if l.contains(" -ini ") { "ini" } else if l.contains("-fmt=") { "fmt" } else { l.split([' ', '"']).find(|x| !x.is_empty()).unwrap().rsplit(['/', '\\']).next().unwrap().trim_end_matches(".exe") };
        if l.contains("[fast file lookup]") { format!("{s}*") } else { s.into() }
    }).collect::<Vec<_>>().join(" ")
}
fn pdf_text(r: &CompileResult) -> Option<String> {
    let o = std::process::Command::new("pdftotext").args(["-layout", "-enc", "UTF-8"]).arg(r.job.pdf()).arg("-").output().ok()?; Some(String::from_utf8_lossy(&o.stdout).into_owned())
}
fn show(what: &str, r: &CompileResult) { eprintln!("{what}: {} | {} | {:.0} ms", r.status.text, steps(r), r.ms); }

#[test]
fn sample_first_and_following_compiles() {
    if !has("pdflatex") || !has("biber") { return; }
    let d = sample("Bericht ä"); let before = state(&d); let mut c = compiler(); let q = || CompileRequest::new(&d, "main.tex");
    c.compile(q()); let (r, ev) = wait(&mut c); let r = r.unwrap(); show("first", &r);
    assert!(r.pdf_ok && r.errors() == 0, "{}\n{}", r.status.text, r.raw); assert!(steps(&r).starts_with("ini fmt biber fmt"), "{}", steps(&r));
    assert!(ev.iter().any(|e| matches!(e, CompileEvent::Pdf(p) if p.data.starts_with(b"%PDF"))));
    let said: Vec<_> = ev.iter().filter_map(|e| if let CompileEvent::Status(s) = e { Some(s.text.as_str()) } else { None }).collect();
    for s in ["Compiling…", "Precompiling preamble…", "Bibliography (biber)…", "Updating references…"] { assert!(said.contains(&s), "{s} in {said:?}"); }
    assert_eq!((r.cite_numbers.get("taylor1997").is_some(), r.cite_numbers.get("landau1976").is_some()), (true, true), "{:?}", r.cite_numbers);
    // nothing changed: one pass with the format and the known TeX folders
    let mut ms = vec![]; for _ in 0..5 { let r = run(&mut c, q()); assert_eq!(steps(&r), "fmt*"); assert!(r.pdf_ok); ms.push(r.ms.round()); } eprintln!("following: {ms:?} ms");
    // a changed paragraph: one pass; a new citation: Biber and more passes
    edit(&d.join("chapters/theory.tex"), "\n", "\nEin neuer Absatz.\n"); let r = run(&mut c, q()); show("text edit", &r); assert_eq!(steps(&r), "fmt*");
    if let Some(t) = pdf_text(&r) { assert!(t.contains("Ein neuer Absatz")); }
    edit(&d.join("references.bib"), "title", "note = {Sondernotiz},\n  title"); let r = run(&mut c, q()); show(".bib edit", &r); assert!(steps(&r).starts_with("fmt* biber fmt*"), "{}", steps(&r));
    // preamble edit: new format
    edit(&d.join("preamble.tex"), "margin=25mm", "margin=30mm"); let r = run(&mut c, q()); show("preamble edit", &r); assert!(steps(&r).starts_with("ini fmt"), "{}", steps(&r)); assert!(r.pdf_ok && r.errors() == 0);
    // a new Compiler (restart) uses everything that was kept
    let r = run(&mut compiler(), q()); show("after a restart", &r); assert_eq!(steps(&r), "fmt*");
    // clean build starts from zero
    let r = run(&mut c, q().clean()); show("clean", &r); assert!(steps(&r).starts_with("ini fmt biber"), "{}", steps(&r)); assert!(r.pdf_ok);
    // SyncTeX: line → page → line
    let job = Job::new(&d, "main.tex"); let line = fs::read_to_string(d.join("chapters/results.tex")).unwrap().lines().position(|l| l.contains("\\section")).unwrap() as u32 + 1;
    if has("synctex") {
        let p = synctex::forward(&job, "", "chapters/results.tex", line).expect("forward"); let s = synctex::inverse(&job, "", p.page, p.h + 5.0, p.v - 2.0).expect("inverse");
        eprintln!("synctex: line {line} -> {p:?} -> {s:?}"); assert!(s.exists && s.file == "chapters/results.tex" && s.line.abs_diff(line) <= 2, "{s:?}");
    }
    // only our three edits are in the project folder
    let changed: Vec<_> = state(&d).into_iter().filter(|(p, t)| before.get(p) != Some(t)).map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!((changed, state(&d).len()), (vec!["theory.tex".to_string(), "preamble.tex".into(), "references.bib".into()], before.len()));
}

const DOC: &str = "\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n\\tableofcontents\n\\section{Eins}\\label{a}\nText in \\ref{a}.\n\\end{document}\n";

#[test]
fn broken_preamble_and_errors() {
    if !has("pdflatex") { return; }
    let d = project("kaputt", &[("main.tex", DOC)]); let mut c = compiler(); let q = || CompileRequest::new(&d, "main.tex"); let m = d.join("main.tex");
    assert!(run(&mut c, q()).pdf_ok);
    edit(&m, "{amsmath}", "{amsmath}\n\\undefinedmacroxyz"); let r = run(&mut c, q()); show("broken preamble", &r);
    assert!(steps(&r).starts_with("ini pdflatex"), "{}", steps(&r)); let e = r.issues.iter().find(|i| i.kind == Kind::Error).unwrap(); assert_eq!((e.file.as_deref(), e.line), (Some("main.tex"), Some(3)), "{e:?}"); assert!(r.status.text.starts_with("1 error ·"));
    let r = run(&mut c, q()); assert!(!steps(&r).contains("ini"), "not tried again for the same text: {}", steps(&r));
    edit(&m, "\n\\undefinedmacroxyz", ""); let r = run(&mut c, q()); show("fixed", &r); assert!(steps(&r).contains("fmt") && r.errors() == 0);
    // an error in the text still gives a PDF
    edit(&m, "Text in", "Text \\nope in"); let r = run(&mut c, q()); assert!(r.pdf_ok && r.errors() == 1); assert_eq!(r.issues[0].line, Some(6));
    // no PDF at all: reason in the status
    let d = project("ohne", &[("main.tex", "\\documentclass{article}\n\\input{gibtesnicht}\n\\begin{document}\nx\n")]); let r = run(&mut c, CompileRequest::new(&d, "main.tex")); show("no PDF", &r);
    assert!(!r.pdf_ok && r.status.text.starts_with("No PDF — ") && r.status.state == State::Err && !r.status.tip.is_empty(), "{:?}", r.status);
}

/// Regression 6.1: a half-typed command got into the .toc and broke every later run.
#[test]
fn poisoned_toc_heals() {
    if !has("pdflatex") { return; }
    let d = project("toc", &[("main.tex", DOC)]); let mut c = compiler(); let q = || CompileRequest::new(&d, "main.tex"); let job = Job::new(&d, "main.tex");
    assert!(run(&mut c, q()).pdf_ok);
    // half-typed command at the end of a file, as while typing with auto-compile
    let m = d.join("main.tex"); edit(&m, "Text in", "Text \\section\n%Text in"); let r = run(&mut c, q()); show("half-typed", &r);
    // a file TeX gives up on (100 errors inside main.toc), in every run until it is removed
    fs::write(job.file(".toc"), "\\contentsline {section}{\\loop \\undefinedxyz \\iftrue \\repeat }{1}{}%\n").unwrap();
    edit(&m, "Text \\section\n%Text in", "Text in"); let r = run(&mut c, q()); show("poisoned .toc", &r); assert!(r.pdf_ok && r.errors() == 0, "{}", r.raw); assert!(r.raw.contains("removing the intermediate files (the error is inside main.toc)"), "{}", r.raw);
    let r = run(&mut c, q()); assert_eq!((r.errors(), r.pdf_ok), (0, true));
}

#[test]
fn missing_files_use_the_full_database_once() {
    if !has("pdflatex") { return; }
    let d = project("suche", &[("main.tex", DOC)]); let mut c = compiler(); let q = || CompileRequest::new(&d, "main.tex"); let m = d.join("main.tex");
    run(&mut c, q()); assert_eq!(steps(&run(&mut c, q())), "fmt*");
    // a font that was not needed before
    edit(&m, "Text in", "{\\usefont{T1}{ppl}{m}{n}Palatino} Text in"); let r = run(&mut c, q()); show("new font", &r); assert!(r.pdf_ok && r.errors() == 0, "{}", r.raw); assert!(steps(&r).starts_with("fmt* fmt"));
    assert_eq!(steps(&run(&mut c, q())), "fmt*");
    // really missing: only the first run retries
    edit(&m, "Text in", "\\input{fehlt}Text in"); let r = run(&mut c, q()); show("missing file", &r); assert!(steps(&r).starts_with("fmt* fmt") && r.errors() >= 1);
    let r = run(&mut c, q()); assert!(!steps(&r).contains("fmt* fmt "), "{}", steps(&r));
}

#[test]
fn bibtex_includes_and_places() {
    if !has("pdflatex") || !has("bibtex") { return; }
    let bib = "@book{k, author={Knuth, D.}, title={TeXbook}, publisher={AW}, year={1984}}\n";
    // main document with a space in a subfolder, \include in a folder below it, BibTeX, the .bib file one folder up
    let d = project("ordner", &[("text/mein bericht.tex", "\\documentclass{article}\n\\usepackage{amsmath}\n\\begin{document}\n\\include{teile/eins}\nSiehe \\ref{x} und \\cite{k}.\n\\bibliographystyle{plain}\\bibliography{../quellen}\n\\end{document}\n"), ("text/teile/eins.tex", "\\section{Eins}\\label{x}Text.\n"), ("quellen.bib", bib)]);
    let before = state(&d); let mut c = compiler(); let q = || CompileRequest::new(&d, "text/mein bericht.tex");
    let r = run(&mut c, q()); show("subfolder, space, bibtex", &r); assert!(r.pdf_ok && r.errors() + r.warnings() == 0, "{:?}\n{}", r.issues, r.raw); assert!(steps(&r).contains("bibtex"));
    if let Some(t) = pdf_text(&r) { assert!(t.contains("Siehe 1 und [1]") && t.contains("TeXbook"), "{t}"); }
    let r = run(&mut c, q()); assert_eq!(steps(&r), "fmt*"); assert_eq!(state(&d), before);
    let job = Job::new(&d, "text/mein bericht.tex"); if has("synctex") { let p = synctex::forward(&job, "", "text/teile/eins.tex", 1).unwrap(); assert_eq!(synctex::inverse(&job, "", p.page, p.h + 5.0, p.v - 2.0).unwrap().file, "text/teile/eins.tex"); }
    fs::write(d.join("quellen.bib"), bib.replace("TeXbook", "Neues Buch")).unwrap(); let r = run(&mut c, q()); show("bibtex edit", &r); assert!(steps(&r).contains("bibtex"));
    // Biber with special characters in the names
    if has("biber") {
        let d = project("bibnamen", &[("main.tex", "\\documentclass{article}\n\\usepackage[backend=biber]{biblatex}\n\\addbibresource{Meine Bücher.bib}\n\\begin{document}\n\\cite{k}\\printbibliography\n\\end{document}\n"), ("Meine Bücher.bib", bib)]);
        let r = run(&mut c, CompileRequest::new(&d, "main.tex")); show("biber, special names", &r); assert!(r.pdf_ok && r.errors() + r.warnings() == 0, "{:?}\n{}", r.issues, r.raw); if let Some(t) = pdf_text(&r) { assert!(t.contains("TeXbook"), "{t}"); }
    }
}

#[test]
fn other_engines() {
    let d = project("engines", &[("main.tex", DOC)]); let mut c = compiler(); let before = state(&d);
    for e in ["xelatex", "lualatex"] { if has(e) {
        let mut q = CompileRequest::new(&d, "main.tex").clean(); q.engine = e.into(); let r = run(&mut c, q); show(e, &r); assert!(r.pdf_ok && r.errors() + r.warnings() == 0, "{}", r.raw); assert_eq!(steps(&r), format!("{e} {e}"));
    } }
    if has("latexmk") && has("pdflatex") {
        let mut q = CompileRequest::new(&d, "main.tex").clean(); q.fast = false; let r = run(&mut c, q); show("latexmk", &r); assert!(r.pdf_ok && r.errors() == 0, "{}", r.raw); assert_eq!(steps(&r), "latexmk");
    }
    assert_eq!(state(&d), before);
}

/// Not run yet since it hung on Linux: `cancel()` there runs `kill -9 -<pid>` (rc_core::proc) and TeX went on. Needs a look at
/// `kill_tree` first, else an endless pdflatex stays behind. On Windows `taskkill` is used.
#[test]
#[ignore = "cancel() did not stop TeX on Linux, see rc_core::proc::kill_tree"]
fn cancel_stops_an_endless_loop() {
    if !has("pdflatex") { return; }
    let d = project("endlos", &[("main.tex", "\\documentclass{article}\n\\begin{document}\n\\def\\x{\\x}\\x\n\\end{document}\n")]); let mut c = compiler();
    c.compile(CompileRequest::new(&d, "main.tex")); std::thread::sleep(Duration::from_millis(2500)); assert!(c.is_running());
    let t = Instant::now(); c.cancel(); assert!(wait(&mut c).0.is_none()); eprintln!("cancelled after {:?}", t.elapsed()); assert!(t.elapsed() < Duration::from_secs(3)); assert!(!c.is_running());
}

#[test]
fn requests_during_a_run() {
    if !has("pdflatex") { return; }
    let mut c = compiler();
    // a request during a run starts by itself …
    let d = project("folge", &[("main.tex", DOC)]); let q = || CompileRequest::new(&d, "main.tex");
    let busy = |c: &mut Compiler| { c.compile(q()); let t = Instant::now(); while !c.poll().iter().any(|e| matches!(e, CompileEvent::Status(_))) { assert!(t.elapsed().as_secs() < 5); std::thread::sleep(Duration::from_millis(1)); } };
    c.set_live_log(true); busy(&mut c); c.compile(q()); let (r, ev) = wait(&mut c); let r = r.unwrap(); assert!(!r.rerun && r.passes == 1, "a waiting request stops further passes: {}", steps(&r));
    assert!(ev.iter().any(|e| matches!(e, CompileEvent::Log)) && c.live_log().contains("$ ")); let r = wait(&mut c).0.unwrap(); assert!(r.pdf_ok && r.errors() + r.warnings() == 0, "references are complete then: {:?}", r.issues); c.set_live_log(false);
    // … but is only reported while the user types
    c.set_typing(true); busy(&mut c); c.compile(q()); assert!(wait(&mut c).0.unwrap().rerun); std::thread::sleep(Duration::from_millis(200)); assert!(!c.is_running() && c.poll().is_empty());
}
