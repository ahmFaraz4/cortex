//! The real service with its threads and files, in a home folder of its own.
use rc_lang::{DictLang, Lang, Project, ScanInput};
use std::{collections::HashMap, fs, path::Path, time::Duration};

fn wait(what: &str, f: impl Fn() -> bool) { for _ in 0..1000 { if f() { return; } std::thread::sleep(Duration::from_millis(20)); } panic!("timeout: {what}") }
#[test]
fn dictionary_project_and_languages() {
    let home = std::env::temp_dir().join(format!("rc-lang-home-{}", std::process::id())); let _ = fs::remove_dir_all(&home); fs::create_dir_all(home.join("Cortex")).unwrap();
    // SAFETY: the only test of this process, before any thread is started
    unsafe { std::env::set_var("RUSTYCORTEX_HOME", &home); }
    let (old, own) = (home.join("Cortex/dictionary.txt"), home.join("RustyCortex/dictionary.txt")); fs::write(&old, "altwort\r\nZweitwort\r\n").unwrap();
    let text = || fs::read_to_string(&own).unwrap_or_default();
    // first start: a copy of the old dictionary, and a word added before it was read is not lost
    let l = Lang::new(rc_core::Waker::none()); l.add_user_word("Gleichda"); wait("import", || text() == "altwort\ngleichda\nzweitwort");
    wait("german lists", || l.ready()); assert_eq!((l.dict_lang(), l.known("Altwort"), l.known("qwrtzx")), (Some(DictLang::De), true, false)); assert_eq!(l.chip().0, "Deutsch · Autocorrect on");
    let r = l.rev(); l.add_user_word("qwrtzx, Foo;bar"); assert!(l.known("qwrtzx") && l.rev() > r); l.remove_user_word("Altwort"); wait("save", || text() == "bar\nfoo\ngleichda\nqwrtzx\nzweitwort");
    assert_eq!(fs::read_to_string(&old).unwrap(), "altwort\r\nZweitwort\r\n", "the old app's file is never written");
    // second start reads the own file only
    let l = Lang::new(rc_core::Waker::none()); wait("read", || l.user_words().len() == 5);
    // a project in English switches the language and brings its labels; unsaved text comes from memory
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/project"); let input = |lang: Option<&str>| ScanInput { project: Project { build: dir.join("buildx"), dir: dir.clone(), main: "main.tex".into(), lang: lang.map(Into::into) }, files: vec!["main.tex".into(), "refs.bib".into()], open: HashMap::new() };
    l.scan(input(Some("en"))); wait("english", || l.dict_lang() == Some(DictLang::En)); assert!(l.index().labels.len() > 1);
    l.set_options(&rc_core::Settings { dict_lang: "de".into(), autocorrect: false, ..Default::default() }); assert_eq!(l.dict_lang(), Some(DictLang::De)); assert_eq!(l.chip().0, "Deutsch · Autocorrect off"); assert!(l.autocorrect("fuer", 4).is_none());
    l.close_project(); assert!(l.index().labels.is_empty()); let _ = fs::remove_dir_all(home);
}
