//! Colours of the UI styles (theme.css) and editor schemes (uitheme.js). Tables generated from the old sources.
use egui::{Color32, Shadow};
use rc_core::Settings;

pub const fn rgb(h: u32) -> Color32 { Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8) }
pub fn rgba(h: u32, a: f32) -> Color32 { Color32::from_rgba_unmultiplied((h >> 16) as u8, (h >> 8) as u8, h as u8, (a * 255.0).round() as u8) }
/// CSS `color-mix(in srgb, c p%, transparent)`.
pub fn alpha(c: Color32, p: f32) -> Color32 { c.gamma_multiply(p) }
/// CSS `color-mix(in srgb, a p%, b)` for opaque colours.
pub fn mix(a: Color32, b: Color32, p: f32) -> Color32 { let f = |x: u8, y: u8| (x as f32 * p + y as f32 * (1.0 - p)).round() as u8; Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b())) }

/// Syntax colours of an editor scheme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdColors { pub cmd: Color32, pub env: Color32, pub com: Color32, pub math: Color32, pub br: Color32, pub sec: Color32, pub arg: Color32, pub head: Color32, pub opt: Color32, pub sp: Color32, pub bg: Option<Color32> }
type Sh = (i8, u8, Color32);
/// All colours in use. Field names are the CSS variables of the old app.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme { pub name: &'static str, pub dark: bool, pub bg: Color32, pub panel: Color32, pub side: Color32, pub bar: Color32, pub raise: Color32, pub field: Color32, pub ink: Color32, pub r#mut: Color32, pub line: Color32, pub line2: Color32, pub hov: Color32, pub sel: Color32, pub acc: Color32, pub accink: Color32, pub acc2: Color32, pub err: Color32, pub warn: Color32, pub ok: Color32, pub proof: Color32, pub sh1: Sh, pub sh2: Sh, pub sh3: Sh, pub ed: EdColors }
/// Corner radii `--r1..3`.
pub const R1: u8 = 8; pub const R2: u8 = 12; pub const R3: u8 = 16;

pub struct Style { pub id: &'static str, pub label: &'static str, pub desc: &'static str, pub dark: bool, pub swatch: [Color32; 3] }
pub const STYLES: &[Style] = &[
    Style { id: "slate", label: "Slate", desc: "Calm grey with a soft blue-grey accent — easy on the eyes", dark: true, swatch: [rgb(0x161719), rgb(0x1d1e21), rgb(0x7fa3c9)] },
    Style { id: "jade", label: "Jade", desc: "Deep charcoal with a fresh jade accent", dark: true, swatch: [rgb(0x0f1312), rgb(0x161b19), rgb(0x3ecf8e)] },
    Style { id: "ember", label: "Ember", desc: "Warm espresso with amber light", dark: true, swatch: [rgb(0x14110e), rgb(0x1b1714), rgb(0xff8a4c)] },
    Style { id: "rose", label: "Rosé", desc: "Dark plum with a soft rose accent", dark: true, swatch: [rgb(0x151014), rgb(0x1d161b), rgb(0xf472b6)] },
    Style { id: "graphite", label: "Graphite", desc: "Neutral Apple-style dark, cyan accent", dark: true, swatch: [rgb(0x121214), rgb(0x1e1e21), rgb(0x5ac8f5)] },
    Style { id: "stone", label: "Stone", desc: "Soft grey-white, no glare, calm blue accent", dark: false, swatch: [rgb(0xe4e5e7), rgb(0xf6f6f5), rgb(0x4a729e)] },
    Style { id: "mist", label: "Mist", desc: "Cool, airy white with jade", dark: false, swatch: [rgb(0xe8ecea), rgb(0xfbfcfb), rgb(0x10a36e)] },
    Style { id: "linen", label: "Linen", desc: "Warm paper with terracotta", dark: false, swatch: [rgb(0xebe6dd), rgb(0xfcfaf6), rgb(0xc2672b)] },
    Style { id: "daylight", label: "Daylight", desc: "Apple-style light with violet", dark: false, swatch: [rgb(0xe9e9ee), rgb(0xffffff), rgb(0x8b5cf6)] },
];
/// (id, label) of the editor schemes in menu order.
pub const SCHEMES: &[(&str, &str)] = &[("cortex", "Cortex"), ("calm", "Calm (soft)"), ("github", "GitHub"), ("dracula", "Dracula"), ("monokai", "Monokai"), ("solarized", "Solarized"), ("nord", "Nord"), ("mono", "Minimal")];
pub fn ed_colors(scheme: &str, dark: bool) -> EdColors {
    match (scheme, dark) {
        ("cortex", true) => EdColors { cmd: rgb(0x7cb2ea), env: rgb(0xc79bf2), com: rgb(0x6c7178), math: rgb(0x56cfc9), br: rgb(0x7f848b), sec: rgb(0xef86c4), arg: rgb(0x8fd49c), head: rgb(0xf3d27e), opt: rgb(0xeba468), sp: rgb(0xf08585), bg: None },
        ("cortex", false) => EdColors { cmd: rgb(0x2a66ad), env: rgb(0x7b3fc0), com: rgb(0x8b8e93), math: rgb(0x0c7d7a), br: rgb(0x7a7d82), sec: rgb(0xb3307f), arg: rgb(0x2c7c42), head: rgb(0x8a5800), opt: rgb(0xb65a0f), sp: rgb(0xc23b32), bg: None },
        ("calm", true) => EdColors { cmd: rgb(0x8fb1d4), env: rgb(0xc4a3c8), com: rgb(0x7a7d83), math: rgb(0xd3b47e), br: rgb(0x979aa0), sec: rgb(0xe0a3c8), arg: rgb(0xa9c3a4), head: rgb(0xece3c4), opt: rgb(0xd6b08f), sp: rgb(0xd79a9a), bg: None },
        ("calm", false) => EdColors { cmd: rgb(0x3d6894), env: rgb(0x8a4f8c), com: rgb(0x8b8e93), math: rgb(0x9a6a1f), br: rgb(0x6f7277), sec: rgb(0x9a3f78), arg: rgb(0x4f7a4a), head: rgb(0x6b5310), opt: rgb(0x9a5f2f), sp: rgb(0xa8443d), bg: None },
        ("github", true) => EdColors { cmd: rgb(0xff7b72), env: rgb(0xd2a8ff), com: rgb(0x8b949e), math: rgb(0x79c0ff), br: rgb(0x8b949e), sec: rgb(0xf0f6fc), arg: rgb(0xa5d6ff), head: rgb(0xf0f6fc), opt: rgb(0x79c0ff), sp: rgb(0xff7b72), bg: None },
        ("github", false) => EdColors { cmd: rgb(0xcf222e), env: rgb(0x8250df), com: rgb(0x6e7781), math: rgb(0x0550ae), br: rgb(0x57606a), sec: rgb(0x1f2328), arg: rgb(0x0a3069), head: rgb(0x1f2328), opt: rgb(0x0550ae), sp: rgb(0xcf222e), bg: None },
        ("dracula", true) => EdColors { cmd: rgb(0xff79c6), env: rgb(0x50fa7b), com: rgb(0x6272a4), math: rgb(0xbd93f9), br: rgb(0xa7abc9), sec: rgb(0xf1fa8c), arg: rgb(0x8be9fd), head: rgb(0xf1fa8c), opt: rgb(0xbd93f9), sp: rgb(0xff79c6), bg: Some(rgb(0x282a36)) },
        ("dracula", false) => EdColors { cmd: rgb(0xc4318f), env: rgb(0x1f8f3a), com: rgb(0x7a83b0), math: rgb(0x7c4dcc), br: rgb(0x6b6f8c), sec: rgb(0x8a6d00), arg: rgb(0x0e7f99), head: rgb(0x8a6d00), opt: rgb(0x7c4dcc), sp: rgb(0xc4318f), bg: None },
        ("monokai", true) => EdColors { cmd: rgb(0xf92672), env: rgb(0xa6e22e), com: rgb(0x88846f), math: rgb(0xae81ff), br: rgb(0xcfcfc2), sec: rgb(0xfd971f), arg: rgb(0xe6db74), head: rgb(0xfd971f), opt: rgb(0xae81ff), sp: rgb(0xf92672), bg: Some(rgb(0x272822)) },
        ("monokai", false) => EdColors { cmd: rgb(0xd0105a), env: rgb(0x5c8a00), com: rgb(0x8f8a74), math: rgb(0x7a4fd6), br: rgb(0x6d6d64), sec: rgb(0xc46a00), arg: rgb(0x8a7a00), head: rgb(0xc46a00), opt: rgb(0x7a4fd6), sp: rgb(0xd0105a), bg: None },
        ("solarized", true) => EdColors { cmd: rgb(0x268bd2), env: rgb(0xd33682), com: rgb(0x657b83), math: rgb(0xcb4b16), br: rgb(0x839496), sec: rgb(0xb58900), arg: rgb(0x2aa198), head: rgb(0xb58900), opt: rgb(0xcb4b16), sp: rgb(0x268bd2), bg: Some(rgb(0x002b36)) },
        ("solarized", false) => EdColors { cmd: rgb(0x268bd2), env: rgb(0xd33682), com: rgb(0x93a1a1), math: rgb(0xcb4b16), br: rgb(0x657b83), sec: rgb(0xb58900), arg: rgb(0x2aa198), head: rgb(0xb58900), opt: rgb(0xcb4b16), sp: rgb(0x268bd2), bg: Some(rgb(0xfdf6e3)) },
        ("nord", true) => EdColors { cmd: rgb(0x81a1c1), env: rgb(0xb48ead), com: rgb(0x6d7a96), math: rgb(0xd08770), br: rgb(0xa3acbf), sec: rgb(0x88c0d0), arg: rgb(0xa3be8c), head: rgb(0x88c0d0), opt: rgb(0xd08770), sp: rgb(0x81a1c1), bg: None },
        ("nord", false) => EdColors { cmd: rgb(0x4c6a9c), env: rgb(0x8c5a87), com: rgb(0x8a93a8), math: rgb(0xb25d3a), br: rgb(0x6b7489), sec: rgb(0x2e6f85), arg: rgb(0x5b7d3f), head: rgb(0x2e6f85), opt: rgb(0xb25d3a), sp: rgb(0x4c6a9c), bg: None },
        ("mono", true) => EdColors { cmd: rgb(0xc9cbe0), env: rgb(0xc9cbe0), com: rgb(0x6f7194), math: rgb(0xe8e9f5), br: rgb(0x7d80a3), sec: rgb(0xffffff), arg: rgb(0xa9acc9), head: rgb(0xffffff), opt: rgb(0xe8e9f5), sp: rgb(0xc9cbe0), bg: None },
        ("mono", false) => EdColors { cmd: rgb(0x3a3b52), env: rgb(0x3a3b52), com: rgb(0x9a9bb3), math: rgb(0x1d1e33), br: rgb(0x8b8ca3), sec: rgb(0x000000), arg: rgb(0x55576f), head: rgb(0x000000), opt: rgb(0x1d1e33), sp: rgb(0x3a3b52), bg: None },
        (_, d) => ed_colors("cortex", d),
    }
}
impl Theme {
    pub fn by_name(ui: &str, scheme: &str) -> Theme {
        let dark = STYLES.iter().find(|s| s.id == ui).is_none_or(|s| s.dark);
        let ed = ed_colors(scheme, dark);
        match ui {
        "slate" => Theme { name: "slate", dark: true, bg: rgb(0x161719), panel: rgb(0x1d1e21), side: rgb(0x1a1b1e), bar: rgba(0x1d1e21, 0.86), raise: rgb(0x26282c), field: rgb(0x151618), ink: rgb(0xdcdddf), r#mut: rgb(0x8e9197), line: rgba(0xffffff, 0.07), line2: rgba(0xffffff, 0.12), hov: rgba(0xffffff, 0.05), sel: rgba(0x7fa3c9, 0.16), acc: rgb(0x7fa3c9), accink: rgb(0x0f1a26), acc2: rgb(0x9a93c4), err: rgb(0xd9797a), warn: rgb(0xd2ad6c), ok: rgb(0x8fbf9a), proof: rgb(0x121315), sh1: (1, 2, rgba(0x000000, 0.3)), sh2: (12, 32, rgba(0x000000, 0.42)), sh3: (30, 80, rgba(0x000000, 0.55)), ed },
        "jade" => Theme { name: "jade", dark: true, bg: rgb(0x0f1312), panel: rgb(0x161b19), side: rgb(0x131816), bar: rgba(0x161b19, 0.84), raise: rgb(0x1f2623), field: rgb(0x0f1311), ink: rgb(0xe8efec), r#mut: rgb(0x8b9993), line: rgba(0xc8ffe6, 0.075), line2: rgba(0xc8ffe6, 0.14), hov: rgba(0xa0ffd2, 0.06), sel: rgba(0x3ecf8e, 0.17), acc: rgb(0x3ecf8e), accink: rgb(0x06281a), acc2: rgb(0x2bb3c0), err: rgb(0xff6b6b), warn: rgb(0xf5b84a), ok: rgb(0x3ecf8e), proof: rgb(0x0b0e0d), sh1: (1, 2, rgba(0x000000, 0.3)), sh2: (12, 32, rgba(0x000000, 0.45)), sh3: (30, 80, rgba(0x000000, 0.6)), ed },
        "ember" => Theme { name: "ember", dark: true, bg: rgb(0x14110e), panel: rgb(0x1b1714), side: rgb(0x181411), bar: rgba(0x1b1714, 0.85), raise: rgb(0x26201b), field: rgb(0x120f0c), ink: rgb(0xf4ece2), r#mut: rgb(0xa69887), line: rgba(0xffdcb4, 0.075), line2: rgba(0xffdcb4, 0.14), hov: rgba(0xffc896, 0.06), sel: rgba(0xff8a4c, 0.17), acc: rgb(0xff8a4c), accink: rgb(0x2a1205), acc2: rgb(0xffc04d), err: rgb(0xff6262), warn: rgb(0xffc04d), ok: rgb(0x7fd98b), proof: rgb(0x0e0c0a), sh1: (1, 2, rgba(0x000000, 0.3)), sh2: (12, 32, rgba(0x000000, 0.45)), sh3: (30, 80, rgba(0x000000, 0.6)), ed },
        "rose" => Theme { name: "rose", dark: true, bg: rgb(0x151014), panel: rgb(0x1d161b), side: rgb(0x191318), bar: rgba(0x1d161b, 0.85), raise: rgb(0x281e25), field: rgb(0x120d11), ink: rgb(0xf6eaf0), r#mut: rgb(0xae98a6), line: rgba(0xffc8e6, 0.075), line2: rgba(0xffc8e6, 0.14), hov: rgba(0xffbee1, 0.06), sel: rgba(0xf472b6, 0.17), acc: rgb(0xf472b6), accink: rgb(0x2c0a1c), acc2: rgb(0xfb923c), err: rgb(0xff6b6b), warn: rgb(0xfbbf24), ok: rgb(0x6ee7b7), proof: rgb(0x0f0b0e), sh1: (1, 2, rgba(0x000000, 0.3)), sh2: (12, 32, rgba(0x000000, 0.45)), sh3: (30, 80, rgba(0x000000, 0.6)), ed },
        "graphite" => Theme { name: "graphite", dark: true, bg: rgb(0x121214), panel: rgb(0x1e1e21), side: rgb(0x1a1a1d), bar: rgba(0x1e1e21, 0.78), raise: rgb(0x2a2a2e), field: rgb(0x141416), ink: rgb(0xf2f2f7), r#mut: rgb(0x98989f), line: rgba(0xffffff, 0.08), line2: rgba(0xffffff, 0.14), hov: rgba(0xffffff, 0.07), sel: rgba(0x0a84ff, 0.24), acc: rgb(0x5ac8f5), accink: rgb(0x03202c), acc2: rgb(0xa78bfa), err: rgb(0xff453a), warn: rgb(0xff9f0a), ok: rgb(0x30d158), proof: rgb(0x0e0e10), sh1: (2, 8, rgba(0x000000, 0.06)), sh2: (10, 30, rgba(0x000000, 0.18)), sh3: (24, 70, rgba(0x000000, 0.35)), ed },
        "stone" => Theme { name: "stone", dark: false, bg: rgb(0xe4e5e7), panel: rgb(0xf6f6f5), side: rgb(0xefefee), bar: rgba(0xf2f2f1, 0.88), raise: rgb(0xfbfbfa), field: rgb(0xebebea), ink: rgb(0x2a2c30), r#mut: rgb(0x6c6f75), line: rgba(0x000000, 0.08), line2: rgba(0x000000, 0.14), hov: rgba(0x000000, 0.045), sel: rgba(0x4a729e, 0.13), acc: rgb(0x4a729e), accink: rgb(0xffffff), acc2: rgb(0x6d64a8), err: rgb(0xc0504d), warn: rgb(0xb07d2a), ok: rgb(0x4c8a5c), proof: rgb(0xd9dadc), sh1: (1, 2, rgba(0x000000, 0.06)), sh2: (12, 30, rgba(0x000000, 0.1)), sh3: (26, 70, rgba(0x000000, 0.16)), ed },
        "mist" => Theme { name: "mist", dark: false, bg: rgb(0xe8ecea), panel: rgb(0xfbfcfb), side: rgb(0xf3f6f4), bar: rgba(0xf6f8f7, 0.86), raise: rgb(0xffffff), field: rgb(0xeef2f0), ink: rgb(0x16201c), r#mut: rgb(0x63706a), line: rgba(0x0a2819, 0.09), line2: rgba(0x0a2819, 0.16), hov: rgba(0x0a3c23, 0.05), sel: rgba(0x10a36e, 0.13), acc: rgb(0x10a36e), accink: rgb(0xffffff), acc2: rgb(0x0e8f9e), err: rgb(0xe5484d), warn: rgb(0xd98a0b), ok: rgb(0x10a36e), proof: rgb(0xdde2df), sh1: (1, 2, rgba(0x0a2819, 0.07)), sh2: (12, 30, rgba(0x0a2819, 0.11)), sh3: (26, 70, rgba(0x0a2819, 0.18)), ed },
        "linen" => Theme { name: "linen", dark: false, bg: rgb(0xebe6dd), panel: rgb(0xfcfaf6), side: rgb(0xf5f1ea), bar: rgba(0xf8f5ef, 0.88), raise: rgb(0xffffff), field: rgb(0xf2eee6), ink: rgb(0x2a2622), r#mut: rgb(0x7a7268), line: rgba(0x3c280f, 0.1), line2: rgba(0x3c280f, 0.17), hov: rgba(0x3c280f, 0.05), sel: rgba(0xc2672b, 0.14), acc: rgb(0xc2672b), accink: rgb(0xffffff), acc2: rgb(0x9a5bd6), err: rgb(0xc93a32), warn: rgb(0xc27b12), ok: rgb(0x3f8f4f), proof: rgb(0xddd7cc), sh1: (1, 2, rgba(0x3c280f, 0.07)), sh2: (12, 30, rgba(0x3c280f, 0.11)), sh3: (26, 70, rgba(0x3c280f, 0.18)), ed },
        "daylight" => Theme { name: "daylight", dark: false, bg: rgb(0xe9e9ee), panel: rgb(0xffffff), side: rgb(0xf5f5f7), bar: rgba(0xf6f6f8, 0.82), raise: rgb(0xffffff), field: rgb(0xf2f2f5), ink: rgb(0x1d1d1f), r#mut: rgb(0x6e6e73), line: rgba(0x000000, 0.09), line2: rgba(0x000000, 0.14), hov: rgba(0x000000, 0.05), sel: rgba(0x8b5cf6, 0.13), acc: rgb(0x8b5cf6), accink: rgb(0xffffff), acc2: rgb(0xec4899), err: rgb(0xff3b30), warn: rgb(0xff9500), ok: rgb(0x34c759), proof: rgb(0xdcdce1), sh1: (2, 8, rgba(0x000000, 0.06)), sh2: (10, 30, rgba(0x000000, 0.1)), sh3: (24, 70, rgba(0x000000, 0.18)), ed },
            _ => Theme::by_name("slate", scheme),
        }
    }
    pub fn from_settings(s: &Settings, system_dark: bool) -> Theme {
        let dark = match s.theme.as_str() { "system" => system_dark, "light" => false, _ => true };
        Theme::by_name(if dark { &s.ui_dark } else { &s.ui_light }, &s.ed_scheme)
    }
    /// `--edbg`
    pub fn ed_bg(&self) -> Color32 { self.ed.bg.unwrap_or(self.panel) }
    pub fn shadow(&self, (y, blur, color): Sh) -> Shadow { Shadow { offset: [0, y], blur, spread: 0, color } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_styles_resolve() { for s in STYLES { let t = Theme::by_name(s.id, "cortex"); assert_eq!((t.name, t.dark), (s.id, s.dark)); assert_eq!(t.acc, s.swatch[2]); } assert_eq!(STYLES.len(), 9); assert_eq!(SCHEMES.len(), 8); }
}
