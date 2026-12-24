//! A project from the bundled template with the real TeX, and the same files as `render_template.py` writes (tests/test.js 1–6, 10).
//! One test only: it sets the home folder.
use rc_project::templates::*;
use rc_tex::{CompileEvent, CompileRequest, CompileResult, Compiler};
use std::{fs, path::Path, time::{Duration, Instant}};

fn run(c: &mut Compiler, d: &Path, main: &str) -> CompileResult {
    c.compile(CompileRequest::new(d, main)); let t = Instant::now();
    loop { for e in c.poll() { if let CompileEvent::Done(r) = e { eprintln!("{main}: {} ({} passes)", r.status.text, r.passes); return *r; } } assert!(t.elapsed().as_secs() < 100, "compile did not end"); std::thread::sleep(Duration::from_millis(5)); }
}
#[test]
fn template_project_compiles() {
    let h = std::env::temp_dir().join(format!("rc Vorlagen Prüfung {}", std::process::id())); let _ = fs::remove_dir_all(&h); fs::create_dir_all(&h).unwrap();
    // SAFETY: the only test of this binary, no other threads yet
    unsafe { std::env::set_var("RUSTYCORTEX_HOME", &h); }
    install_templates().unwrap(); let t = load_templates().remove(0); let mut v = prefill(&t, &rc_core::Settings::default());
    for (k, x) in [("TITLE", "Dosimetrie mit Kammern & Co"), ("AUTHOR", "A. Author"), ("SUPERVISOR", "Prof. Dr. X"), ("HEADER_LARGE", "Beispielhochschule"), ("INFO", "Zeile 1\nZeile_2"), ("DATE", "1.1.2030")] { v.insert(k.into(), x.into()); }
    let checked: Vec<String> = FIELDS.iter().flat_map(|g| g.1).filter(|f| f.check && v.get(f.key).is_some_and(|x| !x.is_empty())).map(|f| f.key.to_string()).collect();
    let n = NewProject { parent: h.join("Uni"), name: folder_name("Versuch 3", ""), template: Some(t.clone()), values: v.clone(), checked }; let d = create_project(&n).unwrap();
    assert_eq!(create_project(&n).unwrap_err(), "A folder with that name already exists there");
    // the reference renderer
    fs::write(h.join("vals.json"), serde_json::to_string(&v).unwrap()).unwrap(); let py = if cfg!(windows) { "python" } else { "python3" };
    match std::process::Command::new(py).env("PYTHONUTF8", "1").arg(rc_core::paths::templates().join("render_template.py")).args([&t.dir]).arg(h.join("ref")).arg(h.join("vals.json")).status() {
        Ok(s) if s.success() => for f in ["main.tex", "preamble.tex", "titlepage.tex", "declaration.tex", "appendix.tex", "references.bib", "chapters/01_einleitung.tex"] {
            let r = |p: &Path| fs::read_to_string(p.join(f)).unwrap().replace('\r', ""); assert_eq!(r(&d), r(&h.join("ref")), "{f}");
        },
        s => eprintln!("SKIPPED: comparison with render_template.py ({s:?})"),
    }
    if rc_tex::tex_command("pdflatex", "").arg("--version").run().code != 0 { eprintln!("SKIPPED: pdflatex is not installed"); return; }
    let mut c = Compiler::new(rc_core::Waker::none()); let r = run(&mut c, &d, "main.tex");
    assert!(r.pdf_ok && r.errors() == 0, "{:?}\n{}", r.issues, &r.raw[r.raw.len().saturating_sub(4000)..]); assert!(!d.join("build").exists());
    // an older project without a .cortex.json: main document found, nothing written
    let o = h.join("Alt/Bericht"); fs::create_dir_all(o.join("kapitel")).unwrap(); fs::write(o.join("bericht.tex"), "\\documentclass{article}\n\\usepackage[ngerman]{babel}\n\\begin{document}\nAlter Bericht.\n\\input{kapitel/a}\n\\end{document}\n").unwrap(); fs::write(o.join("kapitel/a.tex"), "Kapitel A.\n").unwrap();
    let (m, _) = rc_project::find_main(&o).expect("main document"); assert_eq!(m, "bericht.tex"); assert!(run(&mut c, &o, &m).pdf_ok); assert_eq!(fs::read_dir(&o).unwrap().count(), 2);
    let _ = fs::remove_dir_all(&h);
}
