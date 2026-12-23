//! SVG icons as in the old HTML (`<svg class="ic" viewBox="0 0 24 24">…</svg>`: stroke = text colour, width 1.7, round caps).
//! Pass the inner markup of the old `<svg>`; it is drawn sharp at the current scale and cached.
use egui::*;
use std::collections::HashMap;

type Cache = HashMap<(u64, u32), TextureHandle>;

/// Rasterised once per (svg, pixel size), white, then tinted. `inner` may use `currentColor`.
pub fn texture(ctx: &Context, inner: &str, px: u32) -> Option<TextureHandle> {
    let k = (egui::util::hash(inner), px);
    let id = Id::unique("rc-icons");
    if let Some(t) = ctx.data(|d| d.get_temp::<std::sync::Arc<parking_lot::Mutex<Cache>>>(id)).and_then(|c| c.lock().get(&k).cloned()) { return Some(t); }
    let doc = if inner.trim_start().starts_with("<svg") { inner.to_string() } else {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">{inner}</svg>"#)
    }.replace("currentColor", "#ffffff");
    let img = raster(&doc, px)?;
    let t = ctx.load_texture("icon", img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.get_temp_mut_or_default::<std::sync::Arc<parking_lot::Mutex<Cache>>>(id).clone()).lock().insert(k, t.clone());
    Some(t)
}
/// Any SVG document → image, `px` wide.
pub fn raster(doc: &str, px: u32) -> Option<ColorImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(doc, &usvg::Options::default()).ok()?;
    let s = px as f32 / tree.size().width();
    let mut pm = tiny_skia::Pixmap::new(px, (tree.size().height() * s).ceil().max(1.0) as u32)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
    Some(ColorImage::from_rgba_premultiplied([pm.width() as usize, pm.height() as usize], pm.data()))
}
/// Paints an icon into `rect`.
pub fn icon_at(p: &Painter, rect: Rect, inner: &str, color: Color32) {
    let px = (rect.width() * p.ctx().pixels_per_point()).round().max(1.0) as u32;
    if let Some(t) = texture(p.ctx(), inner, px) { p.image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color); }
}
/// Icon rotated by `angle` (radians) around its centre (spinners).
pub fn icon_rot(p: &Painter, rect: Rect, inner: &str, color: Color32, angle: f32) {
    let px = (rect.width() * p.ctx().pixels_per_point()).round().max(1.0) as u32;
    let Some(t) = texture(p.ctx(), inner, px) else { return };
    let mut m = Mesh::with_texture(t.id());
    m.add_rect_with_uv(rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
    m.rotate(emath::Rot2::from_angle(angle), rect.center());
    p.add(m);
}
/// Allocates `size` × `size` and paints an icon.
pub fn icon(ui: &mut Ui, inner: &str, size: f32, color: Color32) -> Response { let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover()); icon_at(ui.painter(), r, inner, color); resp }

// common ones, copied from index.html
pub const FOLDER: &str = r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#;
pub const SIDEBAR: &str = r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9 4v16"/>"#;
pub const RECOMPILE: &str = r#"<path d="M4 12a8 8 0 0 1 14-5.3M20 12a8 8 0 0 1-14 5.3"/><path d="M18 3v4h-4M6 21v-4h4"/>"#;
pub const SYNC: &str = r#"<path d="M4 12a8 8 0 0 1 14-5.3L20 9M20 12a8 8 0 0 1-14 5.3L4 15"/><path d="M20 4v5h-5M4 20v-5h5"/>"#;
pub const CHEVRON_DOWN: &str = r#"<path d="m6 9 6 6 6-6"/>"#;
pub const CHEVRON_RIGHT: &str = r#"<path d="m9 6 6 6-6 6"/>"#;
pub const CHEVRON_LEFT: &str = r#"<path d="m15 6-6 6 6 6"/>"#;
pub const CHEVRON_UP: &str = r#"<path d="m6 15 6-6 6 6"/>"#;
pub const CLOSE: &str = r#"<path d="M6 6l12 12M18 6 6 18"/>"#;
pub const PLUS: &str = r#"<path d="M12 5v14M5 12h14"/>"#;
pub const CHECK: &str = r#"<path d="m5 12.5 4.5 4.5L19 7.5"/>"#;
pub const EDIT: &str = r#"<path d="M4 20h4L19 9l-4-4L4 16z"/>"#;
pub const REVIEW: &str = r#"<path d="M4 7h9M4 12h6M4 17h9"/><path d="m14 15 2.5 2.5L21 12"/>"#;
pub const COMMENT: &str = r#"<path d="M20 14a2 2 0 0 1-2 2H9l-5 4V6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2z"/><path d="M8 8.5h8M8 12h5"/>"#;
pub const LAYOUT: &str = r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M10 4v16M14 12h4M16 10l2 2-2 2"/>"#;
pub const GEAR: &str = r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>"#;
