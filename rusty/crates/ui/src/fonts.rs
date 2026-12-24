//! Inter and JetBrains Mono in the weights the old app ships (SIL Open Font License, see assets/fonts).
use egui::{FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

pub fn install(ctx: &egui::Context) {
    let mut d = FontDefinitions::default();
    let fallback: Vec<String> = d.families[&FontFamily::Proportional].iter().chain(&d.families[&FontFamily::Monospace]).cloned().collect();
    // arrows, maths, dingbats, braille: subsets, so that symbols look the same on every machine; other scripts (CJK …) come
    // from the system fonts (eframe's `system_font_fallback`)
    macro_rules! sym { ($n:literal) => { d.font_data.insert($n.into(), Arc::new(FontData::from_static(include_bytes!(concat!("../assets/fonts/", $n, ".ttf"))))); } }
    sym!("dejavu-symbols"); sym!("dejavu-mono-symbols"); sym!("noto-symbols2");
    macro_rules! f { ($fam:expr, $n:literal) => {{ d.font_data.insert($n.into(), Arc::new(FontData::from_static(include_bytes!(concat!("../assets/fonts/", $n, ".ttf"))))); let mut l = vec![$n.to_string()]; if $n.starts_with("jet") { l.push("dejavu-mono-symbols".into()); } l.extend(["dejavu-symbols".into(), "noto-symbols2".into()]); l.extend(fallback.iter().cloned()); d.families.insert($fam, l); }} }
    let n = |s: &str| FontFamily::Name(s.into());
    f!(FontFamily::Proportional, "inter-400"); f!(n("ui500"), "inter-500"); f!(n("ui600"), "inter-600"); f!(n("ui700"), "inter-700");
    f!(FontFamily::Monospace, "jetbrains-mono-400"); f!(n("mono500"), "jetbrains-mono-500"); f!(n("mono700"), "jetbrains-mono-700");
    // the editor and the terminal show code without ligatures: the same faces with the `calt` feature renamed away
    macro_rules! c { ($fam:literal, $n:literal) => {{ let k = concat!($n, "-code"); d.font_data.insert(k.into(), Arc::new(FontData::from_owned(no_ligatures(include_bytes!(concat!("../assets/fonts/", $n, ".ttf")))))); let mut l = d.families[&FontFamily::Monospace].clone(); l[0] = k.into(); d.families.insert(n($fam), l); }} }
    c!("code400", "jetbrains-mono-400"); c!("code500", "jetbrains-mono-500"); c!("code700", "jetbrains-mono-700");
    ctx.set_fonts(d);
}
/// UI font (Inter), regular.
pub fn ui(size: f32) -> FontId { FontId::proportional(size) }
/// UI font with CSS weight 400 / 500 / 600 / 700.
pub fn ui_w(size: f32, weight: u16) -> FontId { match weight { 0..450 => ui(size), 450..550 => fam(size, "ui500"), 550..650 => fam(size, "ui600"), _ => fam(size, "ui700") } }
pub fn mono(size: f32) -> FontId { FontId::monospace(size) }
/// JetBrains Mono with CSS weight 400 / 500 / 700.
pub fn mono_w(size: f32, weight: u16) -> FontId { match weight { 0..450 => mono(size), 450..600 => fam(size, "mono500"), _ => fam(size, "mono700") } }
/// JetBrains Mono without ligatures (editor text), CSS weight 400 / 500 / 700.
pub fn code_w(size: f32, weight: u16) -> FontId { fam(size, match weight { 0..450 => "code400", 450..600 => "code500", _ => "code700" }) }
fn no_ligatures(b: &[u8]) -> Vec<u8> { let mut v = b.to_vec(); let at: Vec<usize> = v.windows(4).enumerate().filter(|w| w.1 == b"calt").map(|w| w.0).collect(); for i in at { v[i..i + 4].copy_from_slice(b"zzzz"); } v }
fn fam(size: f32, n: &'static str) -> FontId { FontId::new(size, FontFamily::Name(n.into())) }
