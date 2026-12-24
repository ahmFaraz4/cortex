//! Toolbar of a project (46 px).
use crate::{g::*, proj::Proj, strip::Strip};
use egui::*;
use rc_ui::*;

pub const TOP: f32 = 46.0;
/// Background, bottom line, and dragging of the window by its free places. Returns the content area.
pub fn frame(ui: &mut Ui, r: Rect) -> Ui {
    let t = th(ui.ctx()); let p = ui.painter(); p.rect_filled(r, 0.0, t.bg); p.rect_filled(r, 0.0, t.bar); p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, t.line));
    let q = ui.interact(r, Id::unique("topdrag"), Sense::click_and_drag());
    if q.double_clicked() { let max = ui.input(|i| i.viewport().maximized.unwrap_or(false)); ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max)); } else if q.drag_started_by(PointerButton::Primary) { ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag); }
    let m = if r.width() <= 900.0 { 6.0 } else { 10.0 };
    ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(m, 0.0))).layout(Layout::left_to_right(Align::Center)))
}
/// Label text at the current cursor, vertically centred.
fn sep(ui: &mut Ui) { let t = th(ui.ctx()); let (r, _) = ui.allocate_exact_size(vec2(5.0, 20.0), Sense::hover()); ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, t.line2)); }

pub fn ui(ui: &mut Ui, r: Rect, p: &mut Proj, g: &mut G, strip: &mut Strip) {
    let w = r.width(); let lbl = w > 900.0; let mut u = frame(ui, r); let u = &mut u; let gap = if lbl { 8.0 } else { 5.0 }; u.spacing_mut().item_spacing.x = gap; let id = p.id;
    let side = p.side_shown(g); let q = icon_btn_sized(u, icons::SIDEBAR, side, "Show/hide files (Ctrl+B)", 17.0, 5.0); g.name(|| "sideBtn".into(), q.rect); if q.clicked() { g.act(id, Act::ToggleSide); }
    let right = u.available_rect_before_wrap();
    let mut v = u.new_child(UiBuilder::new().max_rect(right).layout(Layout::right_to_left(Align::Center))); let v = &mut v; v.spacing_mut().item_spacing.x = gap;
    let q = icon_btn_sized(v, icons::GEAR, false, "Settings", 17.0, 5.0); g.name(|| "setBtn".into(), q.rect); if q.clicked() { g.act(0, Act::Settings(None)); }
    let q = icon_btn_sized(v, icons::LAYOUT, false, "Reset panel sizes and positions", 17.0, 5.0); g.name(|| "layBtn".into(), q.rect); if q.clicked() { g.act(id, Act::ResetLayout); }
    sep(v);
    {                                                            // Claude
        let t = th(v.ctx()); let on = p.claude.open; let wx = if lbl { text_w(v, "Claude", 13.5) + 18.0 + 7.0 + 26.0 } else { 34.0 }; let (r, q) = v.allocate_exact_size(vec2(wx, 32.0), Sense::click()); g.name(|| "claudeBtn".into(), r);
        if on { v.painter().rect_filled(r, 9.0, t.sel); } else if q.hovered() { v.painter().rect_filled(r, 9.0, t.hov); }
        let l = Rect::from_min_size(pos2(if lbl { r.left() + 13.0 } else { r.center().x - 9.0 }, r.center().y - 9.0), Vec2::splat(18.0)); rc_claude_ui::logo(v.painter(), l, 6.0);
        if lbl { v.painter().text(pos2(l.right() + 7.0, r.center().y), Align2::LEFT_CENTER, "Claude", font_w(13.5, 500), if on { t.acc } else { t.ink }); } if q.on_hover_text("Claude (Ctrl+J)").clicked() { g.act(id, Act::Claude(None)); }
    }
    status(v, p, g, w);
    let shown = p.shown(crate::layout::Pane::Rv); let open = p.lay.review;
    if let Some(o) = p.ol.o.as_mut().filter(|o| o.linked()) { let at = |v: &Ui| v.min_rect().left(); let mut a = at(v); let y = r.center().y; let mut nm = |g: &mut G, v: &Ui, n: &str| { let b = at(v); g.name(|| n.into(), Rect::from_min_max(pos2(b, y - 14.0), pos2(a - gap, y + 14.0))); a = b; }; o.comments(v, open, shown); nm(g, v, "cmBtn"); o.group(v); nm(g, v, "olBtn"); o.mode(v); nm(g, v, "olMode"); }
    v.scope(|v| {                                                // Recompile | Clean
        let (hh, t) = (34.0, th(v.ctx())); let running = p.dot == Dot::Run; let wc = if lbl { 118.0 } else { 36.0 }; let wx = text_w(v, "Clean", 13.5) + if w <= 1100.0 { 20.0 } else { 26.0 };
        let (r, _) = v.allocate_exact_size(vec2(wc + wx + 8.0, hh), Sense::hover()); v.painter().rect(r, 11.0, t.field, Stroke::new(1.0, t.line), StrokeKind::Inside);
        let a = Rect::from_min_size(r.min + vec2(3.0, 3.0), vec2(wc, hh - 6.0)); let b = Rect::from_min_size(pos2(a.right() + 2.0, a.top()), vec2(wx, hh - 6.0));
        let q = v.interact(a, Id::unique(("recompile", id)), Sense::click()).on_hover_text("Recompile (Ctrl+Enter / Ctrl+S)"); g.name(|| "recompile".into(), a); if q.clicked() { g.act(id, Act::Compile); }
        compile_btn(v.painter(), a, running, lbl, q.hovered(), q.is_pointer_button_down_on(), g);
        let q = v.interact(b, Id::unique(("clean", id)), Sense::click()).on_hover_text("Remove the build files and compile from scratch"); g.name(|| "clean".into(), b); if q.clicked() { g.act(id, Act::Clean); }
        if q.hovered() { v.painter().rect_filled(b, 9.0, t.hov); } v.painter().text(b.center(), Align2::CENTER_CENTER, "Clean", font_w(13.5, 500), t.ink);
    });
    let mut on = g.s.auto; let q = switch(v, &mut on, if lbl { "Auto" } else { "" }).on_hover_text("Compile automatically while typing"); g.name(|| "auto".into(), q.rect); if on != g.s.auto { g.act(id, Act::Auto); }
    let left = Rect::from_min_max(right.min, pos2(v.min_rect().left() - gap, right.bottom()));
    if left.width() > 60.0 { let mut u = ui.new_child(UiBuilder::new().max_rect(left).layout(Layout::left_to_right(Align::Center))); strip.ui(&mut u, g); }
}
pub fn text_w(ui: &Ui, s: &str, size: f32) -> f32 { ui.painter().layout_no_wrap(s.into(), font_w(size, 500), Color32::WHITE).size().x }

fn status(ui: &mut Ui, p: &Proj, g: &mut G, w: f32) {
    let t = th(ui.ctx()); let small = w <= 900.0; let max = if small { 34.0 } else if w <= 1100.0 { 160.0 } else { 380.0 };
    let gal = elided(ui.painter(), &p.status, font(12.5), t.mut_(), max - 35.0); let tw = if small { 24.0 } else { (gal.size().x + 35.0).max(if w <= 1100.0 { 0.0 } else { 130.0 }) };
    let (r, q) = ui.allocate_exact_size(vec2(tw, 26.0), Sense::hover()); let err = p.dot == Dot::Err; if err { ui.painter().rect_filled(r, 13.0, alpha(t.err, 0.12)); }
    let x = if small { r.center().x } else { r.right() - 10.0 - gal.size().x - 11.0 }; dot(ui.painter(), pos2(x, r.center().y), 8.0, p.dot, g.now, true);
    if !small { let c = if err { t.ink } else { t.mut_() }; ui.painter().galley_with_override_text_color(pos2(r.right() - 10.0 - gal.size().x, r.center().y - gal.size().y / 2.0), gal, c); }
    g.name(|| "status".into(), r); let tip = if p.status_tip.is_empty() { if small { &p.status } else { "" } } else { &p.status_tip }; if !tip.is_empty() { q.on_hover_text(tip); }
}
/// Primary button; while a build runs a neon ring rotates around it and the icon spins.
fn compile_btn(p: &Painter, r: Rect, running: bool, lbl: bool, hov: bool, down: bool, g: &G) {
    let t = th(p.ctx()); let r = if down { r.shrink(1.0) } else if hov { r.translate(vec2(0.0, -1.0)) } else { r }; let mut ink = t.accink; let mut ang = 0.0;
    if running {
        ink = Color32::WHITE; let still = g.calm; let turn = if still { 0.0 } else { cycle(p.ctx(), g.now, 1.3) }; if !still { ang = cycle(p.ctx(), g.now, 0.9) * std::f32::consts::TAU; }
        let gl = if still { 0.0 } else { (1.0 - (cycle(p.ctx(), g.now, 1.6) * std::f32::consts::TAU).cos()) / 2.0 };
        p.add(Shadow { offset: [0, 0], blur: (14.0 + 12.0 * gl) as u8, spread: 0, color: mix(rgb(0xff2bd6), rgb(0x00e5ff), gl).gamma_multiply(0.45) }.as_shape(r, 9)); p.rect_filled(r, 9.0, mix(t.acc, rgb(0x0b0b1a), 0.82)); ring(p, r, turn);
    } else { p.add(Shadow { offset: [0, 2], blur: 10, spread: 0, color: alpha(t.acc, 0.35) }.as_shape(r, 9)); p.rect_filled(r, 9.0, if hov { mix(t.acc, Color32::WHITE, 0.92) } else { t.acc }); }
    let ic = Rect::from_center_size(if lbl { pos2(r.left() + 21.0, r.center().y) } else { r.center() }, Vec2::splat(16.0)); icons::icon_rot(p, ic, icons::RECOMPILE, ink, ang);
    if lbl { p.text(pos2(r.left() + 35.0, r.center().y), Align2::LEFT_CENTER, "Recompile", font_w(13.5, 600), ink); }
}
/// 2 px border with a conic gradient, turned by `turn` (0..1).
fn ring(p: &Painter, r: Rect, turn: f32) {
    const C: [u32; 6] = [0x00e5ff, 0x7c4dff, 0xff2bd6, 0xffea00, 0x00ff9c, 0x00e5ff];
    let col = |f: f32| { let x = f.rem_euclid(1.0) * 5.0; let i = (x as usize).min(4); mix(rgb(C[i + 1]), rgb(C[i]), x - i as f32) };
    let r = r.shrink(1.0); let rad = 8.0; let mut pts = vec![]; let q = std::f32::consts::FRAC_PI_2;
    for (c, a0) in [(pos2(r.right() - rad, r.top() + rad), -q), (pos2(r.right() - rad, r.bottom() - rad), 0.0), (pos2(r.left() + rad, r.bottom() - rad), q), (pos2(r.left() + rad, r.top() + rad), 2.0 * q)] { for i in 0..=5 { pts.push(c + Vec2::angled(a0 + q * i as f32 / 5.0) * rad); } }
    pts.push(pts[0]); let mut m = Mesh::default(); let c = r.center();
    for w in pts.windows(2) { let n = ((w[1] - w[0]).length() / 6.0).ceil().max(1.0) as usize; for i in 0..n { let (a, b) = (w[0].lerp(w[1], i as f32 / n as f32), w[0].lerp(w[1], (i + 1) as f32 / n as f32)); let k = m.vertices.len() as u32; for v in [a, b] { let d = (v - c).normalized(); let col = col(0.25 + (v - c).angle() / std::f32::consts::TAU - turn); m.colored_vertex(v + d, col); m.colored_vertex(v - d, col); } m.add_triangle(k, k + 1, k + 2); m.add_triangle(k + 1, k + 2, k + 3); } }
    p.add(m);
}
