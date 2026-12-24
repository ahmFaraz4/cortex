//! First start with data of the old app: copied once, its folder stays untouched. One test only: it sets the home folder.
use std::fs;
#[test]
fn takes_over_the_old_settings_and_never_writes_there() {
    let h = std::env::temp_dir().join(format!("rc-first-{}", std::process::id())); let _ = fs::remove_dir_all(&h); let o = h.join("Cortex");
    fs::create_dir_all(o.join("Vorlagen/Mine")).unwrap(); fs::create_dir_all(o.join("Vorlagen/Cortex")).unwrap(); fs::create_dir_all(o.join("Projects/P")).unwrap(); fs::write(o.join("Projects/P/main.tex"), "\\documentclass{a}\\begin{document}").unwrap();
    let p = rc_core::paths::norm(&o.join("Projects/P"));
    fs::write(o.join("settings.json"), serde_json::json!({"root":"~/Cortex/Projects","mode":"latexmk","delay":900,"recent":[{"path":p,"name":"P","t":7}],"future":1}).to_string()).unwrap();
    fs::write(o.join("dictionary.txt"), "wort").unwrap(); fs::write(o.join("Vorlagen/Mine/template.json"), r#"{"label":"My template"}"#).unwrap(); fs::write(o.join("Vorlagen/Cortex/template.json"), r#"{"label":"Changed"}"#).unwrap();
    // SAFETY: the only test of this binary, no other threads yet
    unsafe { std::env::set_var("RUSTYCORTEX_HOME", &h); }
    let snap = |d: &std::path::Path| { let mut v = vec![]; fn go(d: &std::path::Path, v: &mut Vec<(std::path::PathBuf, std::time::SystemTime)>) { for e in fs::read_dir(d).unwrap().flatten() { v.push((e.path(), fs::metadata(e.path()).unwrap().modified().unwrap())); /* not e.metadata(): Windows lists folders with an older time */ if e.path().is_dir() { go(&e.path(), v); } } } go(d, &mut v); v.sort(); v }; let before = snap(&o);
    let s = rc_project::home::load_or_import(); assert_eq!((s.root.as_str(), s.mode.as_str(), s.delay, s.recent[0].path.as_str()), ("~/Cortex/Projects", "latexmk", 900, p.as_str())); assert_eq!(s.other["future"], 1);
    assert_eq!(rc_project::home::project_list(&s.recent, &s.root).len(), 1); assert_eq!(rc_project::templates::load_templates().iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["Changed", "My template"]);
    let r = h.join("RustyCortex"); assert_eq!(fs::read_to_string(r.join("dictionary.txt")).unwrap(), "wort"); assert!(r.join("Vorlagen/_basis/main.tex").is_file());
    let mut s2 = s.clone(); s2.delay = 500; s2.save().unwrap(); assert_eq!(rc_project::home::load_or_import().delay, 500); assert_eq!(snap(&o), before);
    fs::write(r.join("settings.json"), "{ broken").unwrap(); assert_eq!(rc_project::home::load_or_import().delay, 900); assert_eq!(fs::read_to_string(r.join("settings.broken.json")).unwrap(), "{ broken");
    let _ = fs::remove_dir_all(&h);
}
