//! Compares with answers recorded from the old app (testdata/golden.json, made by tools/golden.js).
use crate::{complete::Accept, dict::DictLang, *};
use rc_text::Pos;
use serde_json::Value;
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, LazyLock}};

static G: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../testdata/golden.json")).unwrap());
pub(crate) fn fixture() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/project") }
fn arr(v: &Value) -> &Vec<Value> { v.as_array().unwrap() }
fn st(v: &Value) -> &str { v.as_str().unwrap() }
fn us(v: &Value) -> usize { v.as_u64().unwrap() as usize }
fn files() -> Vec<String> { arr(&G["files"]).iter().map(|f| st(f).into()).collect() }
pub(crate) fn index() -> ProjectIndex { let d = fixture(); ProjectIndex::scan(&ScanInput { project: Project { build: d.join("buildx"), dir: d, main: "main.tex".into(), lang: None }, files: files(), open: HashMap::new() }) }
fn lang(l: &str) -> DictLang { if l == "de" { DictLang::De } else { DictLang::En } }
/// Collects differences instead of stopping at the first one.
#[derive(Default)]
struct Diff(usize, Vec<String>);
impl Diff {
    fn eq<T: PartialEq + std::fmt::Debug>(&mut self, what: impl std::fmt::Display, new: T, old: T) { self.0 += 1; if new != old { self.1.push(format!("{what}\n   new {new:?}\n   old {old:?}")); } }
    fn done(self, n: usize) { assert!(self.1.is_empty(), "{} of {} differ:\n{}", self.1.len(), self.0, self.1.iter().take(12).cloned().collect::<Vec<_>>().join("\n")); assert!(self.0 >= n, "only {} cases", self.0); }
}

#[test]
fn words() {
    let mut d = Diff::default();
    for (l, list) in G["words"].as_object().unwrap() {
        let s = Lang::test(lang(l), &["eigenwort", "sonderfall"], None); let opt = |v: &Value| v.as_str().map(String::from);
        for w in arr(list) {
            let t = st(&w[0]); d.eq(format!("known {l} {t}"), s.known(t), w[1].as_bool().unwrap());
            d.eq(format!("correction {l} {t}"), s.test_speller(|p| p.correction(t)), opt(&w[2])); d.eq(format!("case {l} {t}"), s.test_speller(|p| p.case_fix(t)), opt(&w[3]));
            if let Some(x) = w[4].as_array() { d.eq(format!("suggestions {l} {t}"), s.suggestions(t), x.iter().map(|x| st(x).to_string()).collect()); }
        }
    }
    d.done(5900);
}
#[test]
fn spelling_of_lines() {
    let s = Lang::test(DictLang::De, &["eigenwort", "sonderfall"], None); let mut d = Diff::default();
    for c in arr(&G["spell"]) {
        let (l, m) = (st(&c["l"]), c["m"].as_bool().unwrap());
        d.eq(format!("{l} (math {m}, caret {})", c["c"]), s.spell_line(l, m, c["c"].as_u64().map(|x| x as usize)).into_iter().map(|x| (x.range.start, x.range.end, x.case)).collect::<Vec<_>>(), arr(&c["sp"]).iter().map(|x| (us(&x[0]), us(&x[1]), x[2].as_bool().unwrap())).collect());
        d.eq(format!("math after {l} {m}"), line_math_after(l, m), c["m2"].as_bool().unwrap());
    }
    d.done(200);
}
#[test]
fn autocorrect() {
    let s = Lang::test(DictLang::De, &["eigenwort", "sonderfall"], None); let mut d = Diff::default();
    for c in arr(&G["auto"]) {
        let l = st(&c["l"]); let n = s.autocorrect(l, l.len()).map(|c| (c.range.start, c.from.clone(), format!("{}{}", &l[..c.range.start], c.to)));
        d.eq(l, n, c["r"].as_object().map(|r| (us(&r["a"]), st(&r["from"]).to_string(), st(&r["text"]).to_string()))); d.eq(format!("skip {l}"), crate::spell::skip_ctx(l), c["skip"].as_bool().unwrap());
    }
    d.done(50);
}
#[test]
fn project_index() {
    let (x, g) = (index(), &G["index"]); let mut d = Diff::default();
    let pairs = |k: &str| arr(&g[k]).iter().map(|v| (st(&v["key"]).to_string(), st(&v["d"]).to_string())).collect::<Vec<_>>(); let list = |k: &str| arr(&g[k]).iter().map(|v| st(v).to_string()).collect::<Vec<_>>();
    d.eq("labels", x.labels.clone(), pairs("LABELS")); d.eq("cites", x.cites.clone(), pairs("CITES")); d.eq("acronyms", x.acronyms.clone(), pairs("ACROS"));
    d.eq("commands", x.cmds.iter().map(|c| (c.name.clone(), c.args, c.math, c.desc.clone(), c.file.clone())).collect::<Vec<_>>(), arr(&g["NEWCMDS"]).iter().map(|c| (st(&c["name"]).into(), us(&c["n"]), c["math"].as_bool().unwrap(), st(&c["d"]).into(), st(&c["file"]).into())).collect());
    d.eq("colors", x.colors.clone(), list("USERCOLORS")); d.eq("counters", x.counters.clone(), list("USERCOUNTERS")); d.eq("bib", x.bib_files.clone(), list("BIBFILES")); d.eq("tex", x.tex_files.clone(), list("TEXFILES")); d.eq("gpaths", x.graphics_paths.clone(), list("GPATHS")); d.eq("images", x.images.clone(), list("IMGRELS"));
    d.eq("image refs", x.images.iter().map(|r| x.gfx_ref(r)).collect::<Vec<_>>(), list("IMGFILES"));
    let mut used: Vec<_> = arr(&g["USED"]).iter().map(|v| (st(&v[0]).to_string(), us(&v[1]) as u32)).collect(); used.sort_by_key(|u| std::cmp::Reverse(u.1)); d.eq("used", x.used.clone(), used);
    let mut pw: Vec<_> = arr(&g["PW"]).iter().map(|v| (st(&v[0]).to_string(), st(&v[1]["w"]).to_string(), us(&v[1]["n"]) as u32)).collect(); pw.sort_by_key(|u| std::cmp::Reverse(u.2)); d.eq("words", x.words.iter().map(|w| (w.lower.clone(), w.w.clone(), w.n)).collect::<Vec<_>>(), pw);
    d.eq("language", x.doc_lang, Some(lang(st(&g["lang"])))); d.eq("macros", x.macros.clone().into_iter().collect::<std::collections::BTreeMap<_, _>>(), g["macros"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), st(v).into())).collect());
    d.eq("numbers", x.cite_numbers().into_iter().collect::<std::collections::BTreeMap<_, _>>(), arr(&g["CITENUM"]).iter().map(|v| (st(&v[0]).into(), us(&v[1]) as u32)).collect());
    d.done(16);
}
/// Improvements over the old scan: `\providecommand` and optional arguments with defaults in `\NewDocumentCommand`.
#[test]
fn more_definitions() {
    let x = ProjectIndex::from_texts(Project::default(), &[], vec![("a.tex".into(), "\\providecommand\\foo{Bar}\n\\NewDocumentCommand{\\baz}{m O{x} m}{#1}\n\\newenvironment{q}{}{}".into())]);
    assert_eq!(x.cmds.iter().map(|c| (c.name.as_str(), c.args)).collect::<Vec<_>>(), [("foo", 0), ("baz", 2)]);
}
fn doc(t: &str) -> (Vec<Arc<str>>, Pos) {
    let i = t.find('¦').unwrap(); let b = &t[..i]; let line = b.matches('\n').count(); (t.replacen('¦', "", 1).split('\n').map(Arc::from).collect(), Pos::new(line, i - b.rfind('\n').map_or(0, |p| p + 1)))
}
fn apply(l: &[Arc<str>], a: &Accept) -> String {
    let j = l.join("\n"); let off = |p: Pos, t: &str| t.split('\n').take(p.line).map(|l| l.len() + 1).sum::<usize>() + p.col;
    let mut t = format!("{}{}{}", &j[..off(a.from, &j)], a.text, &j[off(a.to, &j)..]); let c = off(a.caret, &t); t.insert(c, '¦'); t
}
#[test]
fn suggestions() {
    let s = Lang::test(DictLang::De, &[], Some(index())); let mut d = Diff::default(); let mut last: HashMap<&str, Completion> = HashMap::new();
    for c in arr(&G["complete"]) {
        let t = st(&c["t"]); let (l, p) = doc(t); let set = rc_core::Settings { words: c["tag"] != "nowords", ac: c["tag"] != "noac", ..Default::default() }; s.test_options(&set);
        let r = s.complete(Doc { lines: &l, caret: p }, c["force"].as_bool().unwrap(), None); let old = &c["r"]; if let Some(r) = &r { last.insert(t, r.clone()); }
        d.eq(format!("typed {t}"), r.as_ref().map(|r| (format!("{:?}", r.kind).to_lowercase(), r.typed.clone())), old.as_object().map(|o| (st(&o["kind"]).into(), st(&o["p"]).into())));
        let new: Vec<_> = r.iter().flat_map(|r| &r.items).map(|i| (i.label.clone(), i.ins.clone(), i.desc.clone(), i.num.clone(), i.exact, i.more, i.wrap)).collect();
        let was: Vec<_> = old.get("items").and_then(|i| i.as_array()).into_iter().flatten().map(|i| (st(&i[0]).into(), st(&i[1]).into(), st(&i[2]).into(), i[3].as_str().map(Into::into), i[4].as_bool().unwrap(), i[5].as_bool().unwrap(), i[6].as_bool().unwrap())).collect();
        if new != was { let k = new.iter().zip(&was).position(|(a, b)| a != b).unwrap_or(new.len().min(was.len())); d.eq(format!("items {t}, first difference at {k}"), new.get(k..(k + 3).min(new.len())), was.get(k..(k + 3).min(was.len()))); } else { d.0 += 1; }
    }
    for a in arr(&G["accept"]) {
        let t = st(&a["t"]); let (l, p) = doc(t); let Some(c) = last.get(t) else { continue };
        let r = c.accept(us(&a["k"]), Doc { lines: &l, caret: p }, 4); d.eq(format!("accept {} of {t}", a["k"]), r.map(|r| (apply(&l, &r), r.reopen)), Some((st(&a["text"]).into(), a["reopen"].as_bool().unwrap())));
    }
    d.done(1800);
}
#[test]
fn picked_entry_stays() {
    let s = Lang::test(DictLang::De, &[], Some(index())); let (l, p) = doc("\\cite{¦"); let doc = Doc { lines: &l, caret: p }; let mut a = s.complete(doc, false, None).unwrap(); a.next(); a.next(); a.prev();
    let b = s.complete(doc, false, Some(&a)).unwrap(); assert!(b.sel == 1 && b.kept && b.enter_accepts());
}
#[test]
fn insert_menu() {
    let mut d = Diff::default(); for e in arr(&G["envs"]) { d.eq(format!("{} after {:?}", e[0], st(&e[1])), env_snippet(st(&e[0]), st(&e[1]), 4), (st(&e[2]).into(), us(&e[3]))); } d.done(33);
}
/// The UI thread asks these while typing. Limits are generous (unoptimised test build, busy CI machine).
#[test]
fn fast_enough() {
    let s = Lang::test(DictLang::De, &[], Some(index())); let mut l: Vec<Arc<str>> = vec![]; for _ in 0..100 { l.extend(include_str!("../testdata/project/main.tex").split('\n').map(Arc::from)); }
    l.push("Text mit \\se".into()); let caret = Pos::new(l.len() - 1, l.last().unwrap().len()); let t = std::time::Instant::now();
    for _ in 0..10 { s.complete(Doc { lines: &l, caret }, false, None).unwrap(); } let a = t.elapsed() / 10;
    let t = std::time::Instant::now(); for x in &l[..75] { s.spell_line(x, false, None); } let b = t.elapsed() / 75; eprintln!("complete in {} lines: {a:?}, first spelling of a line: {b:?}", l.len());
    let t = std::time::Instant::now(); for x in &l[..75] { s.spell_line(x, false, None); } eprintln!("spelling again: {:?}", t.elapsed() / 75);
    assert!(a.as_millis() < 100 && b.as_millis() < 100);
}
