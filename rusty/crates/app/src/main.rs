//! rustyCortex: the application (window, project tabs, panes, saving, compiling). See ARCHITECTURE.md.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod claude;
mod ol;
mod clip;
mod comp;
mod crash;
mod dlg;
mod files;
mod g;
mod home;
mod layout;
mod panes;
mod proj;
mod quiet;
mod settings_ui;
mod single;
mod strip;
mod switcher;
mod testing;
mod titlebar;
mod topbar;
mod update_ui;
mod winstate;

use egui::{ColorImage, Context, TextureHandle, TextureOptions, ViewportBuilder};
pub const APP_ID: &str = "de.faraz.rustycortex";
static ICON: &[u8] = include_bytes!("../../../installer/rustycortex.png");
fn app_icon_image() -> ColorImage { let i = image::load_from_memory(ICON).expect("icon").into_rgba8(); ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i) }
pub fn app_icon(ctx: &Context) -> TextureHandle { let id = egui::Id::unique("appicon"); ctx.data(|d| d.get_temp(id)).unwrap_or_else(|| { let t = ctx.load_texture("appicon", app_icon_image(), TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear))); ctx.data_mut(|d| d.insert_temp(id, t.clone())); t }) }

fn main() {
    if let Some(c) = rc_overleaf::login::main() { std::process::exit(c); }   // the sign-in window is a process of its own
    let arg = std::env::args().skip(1).find(|a| !a.starts_with('-')); let test = testing::script();
    #[cfg(windows)]
    unsafe { let id: Vec<u16> = APP_ID.encode_utf16().chain([0]).collect(); windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(id.as_ptr()); }
    let open = arg.map(|a| std::path::absolute(&a).map_or(a, |p| rc_core::paths::norm(&p)));
    if !single::first() { single::send(open.as_deref().unwrap_or("")); return; }
    crash::install();
    let (areas, scale) = winstate::work_areas(); let was: Vec<winstate::B> = areas.iter().map(|a| winstate::b(a.x / scale, a.y / scale, a.w / scale, a.h / scale)).collect();
    let (b, mut max) = winstate::restore(&winstate::load(), &was);
    let mut vp = ViewportBuilder::default().with_title(rc_core::APP).with_app_id(APP_ID).with_decorations(false).with_min_inner_size([960.0, 600.0]).with_inner_size([b.w as f32, b.h as f32]);
    if !was.is_empty() { vp = vp.with_position([b.x as f32, b.y as f32]); }
    if let Ok(s) = std::env::var("RUSTYCORTEX_SIZE") && let Some((w, h)) = s.split_once('x').and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))) { vp = vp.with_inner_size([w, h]).with_position([0.0, 0.0]).with_min_inner_size([400.0, 300.0]); max = false; }
    let i = image::load_from_memory(ICON).expect("icon").into_rgba8(); vp = vp.with_icon(egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }).with_maximized(max);
    let mut o = eframe::NativeOptions { viewport: vp, persist_window: false, ..Default::default() };
    // one queued frame: a key is on the screen at the next refresh; no tearing, no runaway animations (measured on Windows)
    o.wgpu_options.surface = eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY;
    let failed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)); let f = failed.clone();
    let r = quiet::run(rc_core::APP, o, Box::new(move |cc| Ok(Box::new(app::App::new(cc, open, test, f)?))));
    if let Err(e) = &r { eprintln!("{e}"); no_window(&e.to_string()); }
    if r.is_err() || failed.load(std::sync::atomic::Ordering::Relaxed) { std::process::exit(1); }
}
/// The graphics could not be started: say so instead of ending silently.
fn no_window(e: &str) {
    let d = rc_core::paths::state(); let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(d.join("start-error.log"), e);
    #[cfg(windows)]
    if testing::script().is_none() { let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0]).collect() }; unsafe { windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), w(&format!("rustyCortex could not open its window:\n\n{e}")).as_ptr(), w("rustyCortex").as_ptr(), 0x10); } }
}
