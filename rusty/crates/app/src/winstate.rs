//! Where the main window opens (port of electron/winstate.js). A window snapped to a half, third or quarter of the screen
//! is remembered as maximized, so the app never opens half the screen wide.
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct B { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
pub const fn b(x: f64, y: f64, w: f64, h: f64) -> B { B { x, y, w, h } }
const TOL: f64 = 8.0;                                          // snapped windows sit on the work-area edges (DPI rounding)
const MIN: (f64, f64) = (960.0, 600.0);
fn near(a: f64, b: f64) -> bool { (a - b).abs() <= TOL }

pub fn is_snapped(b: B, wa: B) -> bool {
    let (left, right) = (near(b.x, wa.x), near(b.x + b.w, wa.x + wa.w)); let (top, bottom) = (near(b.y, wa.y), near(b.y + b.h, wa.y + wa.h));
    if !(left || right) || b.w >= wa.w - TOL { return false; }
    (top && bottom) || ((top || bottom) && near(b.h, wa.h / 2.0))
}
fn area(a: B, b: B) -> f64 { ((a.x + a.w).min(b.x + b.w) - a.x.max(b.x)).max(0.0) * ((a.y + a.h).min(b.y + b.h) - a.y.max(b.y)).max(0.0) }
/// Saved state + work areas of the screens → bounds and whether to maximize.
pub fn restore(saved: &Value, was: &[B]) -> (B, bool) {
    let prim = was.first().copied().unwrap_or(b(0.0, 0.0, 1440.0, 900.0));
    let n = |k: &str| saved[k].as_f64().filter(|x| x.is_finite());
    let s = match (n("x"), n("y"), n("width"), n("height")) { (Some(x), Some(y), Some(w), Some(h)) if w >= MIN.0 && h >= MIN.1 => Some(b(x, y, w, h)), _ => None };
    let home = s.and_then(|s| was.iter().copied().find(|wa| area(s, *wa) >= 0.5 * s.w * s.h));
    if let (Some(s), Some(h)) = (s, home) && !is_snapped(s, h) {
        let (w, ht) = (s.w.min(h.w), s.h.min(h.h));
        return (b(s.x.min(h.x + h.w - w).max(h.x), s.y.min(h.y + h.h - ht).max(h.y), w, ht), saved["max"].as_bool().unwrap_or(false));
    }
    let w = (prim.w * 0.9).round().min(1440.0).max(MIN.0.min(prim.w)); let h = (prim.h * 0.9).round().min(900.0).max(MIN.1.min(prim.h));
    let bounds = b(prim.x + ((prim.w - w) / 2.0).round(), prim.y + ((prim.h - h) / 2.0).round(), w, h);
    (bounds, if home.is_some() { true } else { saved["max"].as_bool().unwrap_or(prim.w < 1600.0 || prim.h < 950.0) })
}
/// Remembers the free-floating bounds and whether the window is maximized. A minimized window changes nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tracker { pub normal: Option<B>, pub max: bool }
impl Tracker {
    pub fn update(&mut self, b: B, maximized: bool, minimized: bool, wa: Option<B>) {
        if minimized { return; }
        self.max = maximized || wa.is_some_and(|wa| is_snapped(b, wa));
        if !self.max { self.normal = Some(b); }
    }
    pub fn json(&self) -> Value { let mut v = json!({"max": self.max}); if let Some(b) = self.normal { v["x"] = json!(b.x); v["y"] = json!(b.y); v["width"] = json!(b.w); v["height"] = json!(b.h); } v }
}
pub fn file() -> std::path::PathBuf { rc_core::paths::state().join("window.json") }
pub fn load() -> Value { std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null) }

/// Work areas (without the taskbar) of all screens in physical pixels, primary first, and the scale of the primary one.
#[cfg(windows)]
pub fn work_areas() -> (Vec<B>, f64) {
    use windows_sys::Win32::{Foundation::{LPARAM, RECT}, Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO}, UI::HiDpi::{GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2}};
    unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> i32 {
        unsafe { let mut i: MONITORINFO = std::mem::zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; if GetMonitorInfoW(m, &mut i) != 0 { let r = i.rcWork; let v = &mut *(l as *mut Vec<(bool, B)>); v.push((i.dwFlags & 1 != 0, b(r.left as f64, r.top as f64, (r.right - r.left) as f64, (r.bottom - r.top) as f64))); } }
        1
    }
    let mut v: Vec<(bool, B)> = vec![];
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(cb), &mut v as *mut _ as LPARAM); v.sort_by_key(|x| !x.0); (v.into_iter().map(|x| x.1).collect(), GetDpiForSystem() as f64 / 96.0) }
}
#[cfg(not(windows))]
pub fn work_areas() -> (Vec<B>, f64) { (vec![], 1.0) }

#[cfg(test)]
mod tests {
    use super::*;
    const WA: B = b(0.0, 0.0, 1920.0, 1032.0); const WA2: B = b(1920.0, 0.0, 2560.0, 1392.0);
    fn st(x: f64, y: f64, w: f64, h: f64, max: bool) -> Value { json!({"x": x, "y": y, "width": w, "height": h, "max": max}) }
    #[test]
    fn snapped() {
        for (r, want) in [(b(0., 0., 960., 1032.), true), (b(960., 0., 960., 1032.), true), (b(-7., 0., 974., 1039.), true), (b(1280., 0., 640., 1032.), true), (b(0., 516., 960., 516.), true), (b(240., 66., 1440., 900.), false), (b(0., 0., 1920., 1032.), false), (b(0., 100., 900., 700.), false)] { assert_eq!(is_snapped(r, WA), want, "{r:?}"); }
    }
    #[test]
    fn restoring() {
        assert_eq!(restore(&st(100., 50., 1200., 800., false), &[WA]), (b(100., 50., 1200., 800.), false)); assert!(restore(&st(100., 50., 1200., 800., true), &[WA]).1);
        let (r, m) = restore(&st(0., 0., 960., 1032., false), &[WA]); assert!(m && r.w > 960. && r.x > 0.);
        let (r, _) = restore(&st(2500., 100., 1400., 900., false), &[WA]); assert!(r.x >= 0. && r.x + r.w <= 1920.);
        assert_eq!(restore(&st(2500., 100., 1400., 900., false), &[WA, WA2]).0, b(2500., 100., 1400., 900.));
        let (r, m) = restore(&Value::Null, &[WA]); assert_eq!(r.x + r.w / 2., 960.); assert!(!m); assert!(restore(&Value::Null, &[b(0., 0., 1366., 728.)]).1);
        assert_eq!(restore(&json!({"x": 1, "y": 1}), &[WA]).0.w, 1440.); let (r, _) = restore(&st(0., 0., 3000., 2000., false), &[WA]); assert!(r.w <= 1920. && r.h <= 1032.);
    }
    #[test]
    fn tracking() {
        let mut t = Tracker { normal: Some(b(100., 50., 1200., 800.)), max: false }; let free = b(200., 60., 1300., 850.);
        t.update(free, false, false, Some(WA)); assert_eq!(t, Tracker { normal: Some(free), max: false });
        t.update(b(0., 0., 960., 1032.), false, false, Some(WA)); assert_eq!(t, Tracker { normal: Some(free), max: true });
        t.update(b(0., 0., 1920., 1032.), true, false, Some(WA)); t.update(b(-32000., -32000., 160., 28.), false, true, Some(WA)); assert_eq!(t, Tracker { normal: Some(free), max: true });
        t.update(b(300., 70., 1000., 700.), false, false, Some(WA)); assert_eq!(restore(&t.json(), &[WA]), (b(300., 70., 1000., 700.), false));
    }
}
