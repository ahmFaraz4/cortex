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
#[test]
fn hover_targets() {
    let s = Lang::test(DictLang::De, &[], None); let mut d = Diff::default();
    for h in arr(&G["hover"]) {
        let t = st(&h["t"]); let runs = arr(&h["runs"]);
        for i in (0..=t.len()).filter(|i| t.is_char_boundary(*i)) {
            let old = &runs[runs.partition_point(|r| us(&r[0]) <= i) - 1][1];
            let old = old.as_array().map(|o| match st(&o[0]) { "math" => HoverTarget::Math { formula: Formula { tex: st(&o[1]).into(), display: o[2].as_bool().unwrap() }, range: us(&o[3])..us(&o[4]) }, "ref" => HoverTarget::Label(st(&o[1]).into()), "cite" => HoverTarget::Cite(st(&o[1]).into()), _ => HoverTarget::Image(st(&o[1]).into()) });
            d.eq(format!("{} at {i}", h["f"]), s.hover_target(t, i), old);
        }
    }
    d.done(3000);
}
#[test]
fn hover_cards() {
    let ix = index(); let mut d = Diff::default(); let dir = fixture();
    let inl = |l: &[Inline]| -> Value { l.iter().map(|i| match i { Inline::Text(t, s) => { let k: String = [(s.bold, "b"), (s.code, "c"), (s.italic, "i"), (s.key, "k")].iter().filter(|x| x.0).map(|x| x.1).collect(); serde_json::json!(["t", t, k]) } Inline::Math(f) => serde_json::json!(["m", f.tex]) }).collect() };
    for c in arr(&G["cards"]) {
        let k = st(&c[1]).to_string(); let t = match st(&c[0]) { "ref" => HoverTarget::Label(k), "cite" => HoverTarget::Cite(k), _ => HoverTarget::Image(k) };
        let new: Vec<Value> = crate::hover::test_card(&ix, st(&c[2]), &t).blocks.iter().map(|b| match b {
            Block::Head { kind, key, right } => serde_json::json!(["head", kind, key, right]), Block::Math(f) => serde_json::json!(["math", f.tex]), Block::Image(Picture::File(p)) => serde_json::json!(["img", p.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/")]), Block::Image(Picture::Note(t)) | Block::Muted(t) => serde_json::json!(["mut", t]),
            Block::Caption(l) => serde_json::json!(["cap", inl(l)]), Block::Title(l) => serde_json::json!(["title", inl(l)]), Block::Authors(t) => serde_json::json!(["au", t]), Block::Foot(t) => serde_json::json!(["foot", t]),
            Block::Table(r) => { let r: Vec<Vec<Value>> = r.iter().map(|r| r.iter().map(|c| inl(c)).collect()).collect(); serde_json::json!(["tab", r]) } Block::Code { first, lines } => { let l: Vec<&str> = lines.iter().map(|l| if l.is_empty() { " " } else { l }).collect(); serde_json::json!(["code", first, l]) }
        }).collect();
        d.eq(format!("{} {}", c[0], c[1]), &Value::Array(new), &c[3]);
    }
    d.done(46);
}
/// Formulas with the project's macros, unknown commands and broken source are all drawn; pictures land in target/shots to look at.
#[test]
fn formulas() {
    let ix = index(); let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shots"); std::fs::create_dir_all(&dir).unwrap(); let c = [230, 230, 235, 255];
    for (n, t, disp) in [("own", r"\int_0^\infty x \dd x = \Tr(A) \argmax_x \vec{v} \inv{B} \ket{\psi}", true), ("inline", r"\frac{a}{b}_{\text{w}}", false), ("aligned", "\\begin{aligned}a &= b  \\\\\n  c &= \\sum_{i=1}^n d_i\\end{aligned}", true), ("unknown", r"\foo + \SI{3}{\gray} x", true), ("broken", "\\frac{a}{b + \\begin{x}\n & #", true), ("cases", r"\begin{cases} x & \text{if } y \\ \sqrt{z} & \text{otherwise}\end{cases}", true)] {
        let m = crate::hover::test_draw(&ix, t, disp, c).unwrap_or_else(|| panic!("{n} not drawn")); assert!(m.img.w > 20 && m.img.h > 15 && m.baseline > 5.0 && m.baseline < m.img.h as f32, "{n} {m:?}");
        let p = m.img.rgba.chunks(4); assert!(p.clone().any(|p| p[3] == 0) && p.clone().any(|p| p[3] > 200)); let red = p.clone().any(|p| p[3] > 200 && p[0] > 150 && p[1] < 60); assert_eq!(red, n == "unknown" || n == "broken", "{n}");
        image::save_buffer(dir.join(format!("lang-math-{n}.png")), &m.img.rgba, m.img.w as u32, m.img.h as u32, image::ColorType::Rgba8).unwrap();
    }
}
#[test]
fn preview_worker() {
    let s = Lang::test(DictLang::De, &[], Some(index())); let p = Previews::new(&s, rc_core::Waker::none()); let wait = |f: &dyn Fn() -> bool| { for _ in 0..600 { if f() { return; } std::thread::sleep(std::time::Duration::from_millis(20)); } panic!("timeout") };
    let dir = std::env::temp_dir().join(format!("rc-lang-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
    let c = [255; 4]; let old = p.request(&HoverTarget::Cite("web1".into()), "main.tex", "".into()); let t = p.request(&HoverTarget::Label("eq:dosis".into()), "main.tex", "".into()); wait(&|| p.card(t).is_some()); assert!(p.card(old).is_none());
    let card = p.card(t).unwrap(); wait(&|| p.ready(&card, c, 30.0)); let Block::Math(f) = &card.blocks[1] else { panic!() }; assert!(p.math(f, c, 30.0).unwrap().img.w > 50);
    let png = dir.join("a.png"); image::save_buffer(&png, &[255u8; 2200 * 100 * 4], 2200, 100, image::ColorType::Rgba8).unwrap(); wait(&|| p.image(&png).is_some()); assert_eq!(p.image(&png).unwrap().unwrap().w, 1100);
    let svg = dir.join("b.svg"); std::fs::write(&svg, "<svg xmlns='http://www.w3.org/2000/svg' width='10' height='5'><rect width='10' height='5' fill='#ff0000'/></svg>").unwrap(); wait(&|| p.image(&svg).is_some()); let i = p.image(&svg).unwrap().unwrap(); assert_eq!((i.w, i.h, &i.rgba[..4]), (40, 20, &[255, 0, 0, 255][..]));
    let pdf = dir.join("c.pdf"); wait(&|| p.image(&pdf).is_some()); assert_eq!(p.image(&pdf).unwrap().unwrap_err(), "Could not show c.pdf");
    p.set_pdf_loader(|_, w| Some(RgbaImage { w: w as usize, h: 1, rgba: vec![0; w as usize * 4] })); let pdf = dir.join("d.pdf"); wait(&|| p.image(&pdf).is_some()); assert!(p.image(&pdf).unwrap().is_ok()); let _ = std::fs::remove_dir_all(dir);
}
#[test]
fn grammar_parts_and_anchors() {
    let mut d = Diff::default();
    for c in arr(&G["chunks"]) { let t = st(&c[0]); d.eq(format!("parts of {:.30}", t), crate::grammar::chunks(t).iter().map(|c| (c.0, c.1.len())).collect::<Vec<_>>(), arr(&c[1]).iter().map(|x| (us(&x[0]), us(&x[1]))).collect()); }
    let list = |v: &Value| arr(v).iter().map(|x| (st(&x[0]).to_string(), us(&x[1]))).collect::<Vec<_>>();
    for c in arr(&G["validate"]) {
        let t = st(&c[0]); let mut v: Vec<_> = list(&c[1]).into_iter().map(|(find, a)| crate::grammar::GrItem { a, find, replace: String::new(), why: String::new(), kind: "grammar".into() }).collect();
        crate::grammar::validate(&mut v, t); d.eq(format!("anchors in {:.20}", t), v.into_iter().map(|i| (i.find, i.a)).collect::<Vec<_>>(), list(&c[2]));
    }
    d.done(9);
}
#[test]
fn word_menu_and_footer_hint() {
    let s = Lang::test(DictLang::De, &[], None); let l = "Die STrahlung und Strahlungg bei $xqzw$ % xqzw"; let h = |c: usize| s.word_hint(l, c);
    assert_eq!(h(6), Some(WordHint::Case { word: "STrahlung".into(), range: 4..13, fix: "Strahlung".into() })); assert_eq!(h(28), Some(WordHint::Unknown { word: "Strahlungg".into(), range: 18..28 })); assert_eq!(h(18), h(28));
    assert_eq!((h(0), h(17), h(35), h(44)), (None, None, None, None)); assert_eq!(s.suggestions("Strahlungg")[0], "Strahlung"); assert!(s.suggestions("qqqqqqqq").is_empty()); assert_eq!(s.footer_hint(l, 6), h(6));
    s.test_options(&rc_core::Settings { spell: false, ..Default::default() }); assert_eq!(s.footer_hint(l, 6), None); assert!(s.spell_line(l, false, None).is_empty() && h(6).is_some());
}
#[test]
fn selection_wraps() {
    let s = Lang::test(DictLang::De, &[], Some(index())); let (l, p) = doc("\\ref{¦"); let mut c = s.complete(Doc { lines: &l, caret: p }, false, None).unwrap(); let n = c.items.len(); assert!(n > 1);
    c.prev(); assert_eq!(c.sel, n - 1); c.next(); assert_eq!(c.sel, 0); assert_eq!(c.hint(), "↵ or Tab accept · ↑↓ choose · Esc close");
    let (l, p) = doc("Strah¦"); let c = s.complete(Doc { lines: &l, caret: p }, false, None).unwrap(); assert_eq!(c.hint(), "Tab accept · ↑↓ choose · Esc close"); assert!(!c.enter_accepts());
}
/// Numbers of labels in `\include`d files, and a picture that was changed on disk (both better than the old app).
#[test]
fn included_numbers_and_changed_pictures() {
    let d = std::env::temp_dir().join(format!("rc-lang-inc-{}", std::process::id())); let b = d.join("b"); std::fs::create_dir_all(b.join("k")).unwrap(); let w = |f: &str, t: &str| std::fs::write(d.join(f), t).unwrap();
    w("main.tex", "\\include{k/eins}"); w("eins.tex", "\\section{Titel}\\label{sec:x}"); w("b/main.aux", "\\relax\n\\@input{k/eins.aux}\n"); w("b/k/eins.aux", "\\newlabel{sec:x}{{2.1}{7}{Titel}{section.2.1}{}}\n");
    let ix = ProjectIndex::scan(&ScanInput { project: Project { build: b, dir: d.clone(), main: "main.tex".into(), lang: None }, files: vec!["eins.tex".into(), "main.tex".into()], open: HashMap::new() });
    assert_eq!(crate::hover::test_card(&ix, "main.tex", &HoverTarget::Label("sec:x".into())).blocks[0], Block::Head { kind: "Section 2.1".into(), key: "sec:x".into(), right: "page 7".into() });
    let p = Previews::new(&Lang::test(DictLang::De, &[], Some(ix)), rc_core::Waker::none()); let f = d.join("a.png"); let save = |w: u32| image::save_buffer(&f, &vec![9u8; w as usize * 4], w, 1, image::ColorType::Rgba8).unwrap();
    let size = || { let t = p.request(&HoverTarget::Image("a".into()), "main.tex", "".into()); for _ in 0..500 { if p.card(t).is_some() && let Some(i) = p.image(&f) { return i.unwrap().w; } std::thread::sleep(std::time::Duration::from_millis(20)); } panic!("timeout") };
    save(3); assert_eq!(size(), 3); std::thread::sleep(std::time::Duration::from_millis(1100)); save(5); assert_eq!(size(), 5); let _ = std::fs::remove_dir_all(d);
}
