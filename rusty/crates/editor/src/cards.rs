//! Preview cards: formulas, pictures, labels, citations, error messages and review entries.
use egui::{text::LayoutJob, *};
use rc_lang::{Block, Card, Inline, Picture, Previews, RgbaImage};
use rc_ui::{alpha, font, font_w, mono, mono_w, Theme};
use std::{collections::HashMap, sync::Arc};

/// Textures of formulas and pictures, by the address of the picture they hold on to.
#[derive(Default)]
pub struct Tex(HashMap<usize, (Arc<dyn std::any::Any + Send + Sync>, TextureHandle)>);
impl Tex {
    fn get<T: std::any::Any + Send + Sync>(&mut self, ctx: &Context, a: &Arc<T>, img: &RgbaImage) -> TextureId {
        let k = Arc::as_ptr(a) as usize; if self.0.len() > 60 && !self.0.contains_key(&k) { self.0.clear(); }
        self.0.entry(k).or_insert_with(|| (a.clone(), ctx.load_texture("rc-card", ColorImage::from_rgba_unmultiplied([img.w, img.h], &img.rgba), TextureOptions::LINEAR))).1.id()
    }
}
const PX: f32 = 12.5;
fn math_px(ppp: f32) -> f32 { PX * 1.08 * 1.21 * ppp }
fn rgba4(c: Color32) -> [u8; 4] { [c.r(), c.g(), c.b(), 255] }
/// All pictures of the card are drawn (`ready` starts drawing them).
pub fn ready(pr: &Previews, c: &Card, ppp: f32, t: &Theme) -> bool { pr.ready(c, rgba4(t.ink), math_px(ppp)) }

#[derive(Clone, Copy, PartialEq)]
pub enum Place { /// below the pointer, above it if there is no room
    Pointer, /// at the place, moved up to stay in the window
    Beside }
/// Frame of a card. Returns its place and what `add` returned. The size is known from the second frame on; until then it is invisible.
pub fn area<R>(ctx: &Context, id: Id, at: Pos2, place: Place, width: Option<f32>, k: f32, tex: &mut Tex, ppp: f32, t: &Theme, add: impl FnOnce(&mut Ui, &mut Tex) -> R) -> (Option<Rect>, Option<R>) {
    let win = ctx.content_rect(); let size: Option<Vec2> = ctx.data(|d| d.get_temp(id.with("size"))); let s = size.unwrap_or_default();
    let p = match place {
        Place::Pointer => { let y = at.y + 20.0; pos2((at.x - 24.0).max(8.0).min(win.right() - s.x - 8.0), if y + s.y > win.bottom() - 8.0 { (at.y - s.y - 14.0).max(8.0) } else { y }) }
        Place::Beside => pos2(at.x, at.y.min(win.bottom() - s.y - 8.0)),
    };
    let p = pos2((p.x * ppp).round() / ppp, (p.y * ppp).round() / ppp); let mw = width.unwrap_or(560f32.min(win.width() - 16.0)); let mh = 460f32.min(win.height() * 0.7);
    let r = Area::new(id).order(Order::Tooltip).fixed_pos(p).constrain(false).interactable(true).show(ctx, |ui| {
        if size.is_none() { ui.set_invisible(); ctx.request_repaint(); } ui.multiply_opacity(k);
        Frame::new().fill(t.raise).stroke(Stroke::new(1.0, t.line2)).corner_radius(12).shadow(t.shadow(t.sh2)).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0); ui.style_mut().interaction.selectable_labels = true;
            if let Some(w) = width { ui.set_width(w - 26.0); } ui.set_max_width(mw - 26.0);
            ScrollArea::vertical().max_height(mh - 22.0).min_scrolled_height(mh - 22.0).auto_shrink([width.is_none(), true]).show(ui, |ui| add(ui, tex)).inner
        }).inner
    });
    let s = r.response.rect.size(); if size != Some(s) { ctx.data_mut(|d| d.insert_temp(id.with("size"), s)); ctx.request_repaint(); }
    (size.map(|_| r.response.rect), Some(r.inner))
}
fn text(ui: &mut Ui, s: &str, f: FontId, c: Color32) { ui.add(Label::new(RichText::new(s).font(f).color(c).line_height(Some(PX * 1.45))).wrap()); }
fn picture(ui: &mut Ui, id: TextureId, w: f32, h: f32) { ui.image((id, vec2(w, h))); }
/// Runs of spaces and line breaks count as one space, as in HTML.
fn squeeze(l: &[Inline]) -> Vec<Inline> {
    let mut sp = true; let mut o: Vec<Inline> = l.iter().map(|i| match i { Inline::Text(s, st) => { let mut t = String::with_capacity(s.len()); for c in s.chars() { if matches!(c, ' ' | '\n' | '\t' | '\r') { if !sp { t.push(' '); } sp = true; } else { t.push(c); sp = false; } } Inline::Text(t, *st) } m => { sp = false; m.clone() } }).collect();
    if let Some(Inline::Text(t, _)) = o.last_mut() { t.truncate(t.trim_end_matches(' ').len()); } o
}
fn inline_font(s: &rc_lang::Style, bold: bool, px: f32) -> FontId { if s.key { mono(px * 0.92) } else if s.code { mono(px) } else { font_w(px, if s.bold { 700 } else if bold { 600 } else { 400 }) } }
fn inline(ui: &mut Ui, l: &[Inline], pr: &Previews, tex: &mut Tex, bold: bool, px: f32, t: &Theme, ppp: f32) {
    let l = squeeze(l); let f = |s: &rc_lang::Style| inline_font(s, bold, px);
    // only text: one paragraph that wraps well
    if l.iter().all(|i| matches!(i, Inline::Text(..))) { let mut j = LayoutJob::default(); for i in &l { if let Inline::Text(s, st) = i { j.append(s, 0.0, TextFormat { font_id: f(st), color: if st.key { t.acc } else { t.ink }, italics: st.italic, line_height: Some(px * 1.45), ..Default::default() }); } } ui.add(Label::new(j).wrap()); return; }
    ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = Vec2::ZERO; for i in &l { match i {
        Inline::Text(s, st) => { let mut r = RichText::new(s).font(f(st)).color(if st.key { t.acc } else { t.ink }); if st.italic { r = r.italics(); } ui.label(r); }
        Inline::Math(m) => if let Some(i) = pr.math(m, rgba4(t.ink), math_px(ppp)) { let id = tex.get(ui.ctx(), &i, &i.img); picture(ui, id, i.img.w as f32 / ppp, i.img.h as f32 / ppp); } else { ui.label(RichText::new(&m.tex).font(mono(px))); }
    } } });
}
/// Table with shared border lines; columns as wide as their text, all narrower by the same factor if there is no room.
fn table(ui: &mut Ui, rows: &[Vec<Vec<Inline>>], pr: &Previews, tex: &mut Tex, t: &Theme, ppp: f32) {
    const SZ: f32 = 11.5; let n = rows.iter().map(Vec::len).max().unwrap_or(0); let mut w = vec![15.0f32; n];
    for r in rows { for (k, c) in r.iter().enumerate() { let x: f32 = squeeze(c).iter().map(|i| match i { Inline::Text(s, st) => ui.painter().layout_no_wrap(s.clone(), inline_font(st, false, SZ), t.ink).size().x, Inline::Math(m) => pr.math(m, rgba4(t.ink), math_px(ppp)).map_or(0.0, |i| i.img.w as f32 / ppp) }).sum(); w[k] = w[k].max((x + 16.0).ceil()); } }
    let sum: f32 = w.iter().sum(); let k = (ui.available_width() / sum).min(1.0); for x in &mut w { *x = (*x * k).floor(); }
    ui.add_space(4.0); let x0 = ui.cursor().left(); let y0 = ui.cursor().top(); let st = Stroke::new(1.0, t.line); let mut y = y0; let x1 = x0 + w.iter().sum::<f32>(); ui.painter().hline(x0..=x1, y0, st);
    for r in rows {
        let (mut x, mut h) = (x0, 20.0f32);
        for (k, w) in w.iter().enumerate() { if let Some(c) = r.get(k) { let q = Rect::from_min_size(pos2(x + 8.0, y + 2.5), vec2(w - 15.0, 400.0)); let mut u = ui.new_child(UiBuilder::new().max_rect(q).layout(Layout::top_down(Align::Min))); inline(&mut u, c, pr, tex, false, SZ, t, ppp); h = h.max(u.min_rect().height() + 5.0); } x += w; }
        h = h.ceil(); let mut x = x0; ui.painter().vline(x, y..=y + h, st); for w in &w { x += w; ui.painter().vline(x, y..=y + h, st); } y += h; ui.painter().hline(x0..=x1, y, st);
    }
    ui.allocate_rect(Rect::from_min_max(pos2(x0, y0), pos2(x1, y)), Sense::hover());
}
pub fn card(ui: &mut Ui, c: &Card, pr: &Previews, tex: &mut Tex, t: &Theme, ppp: f32) {
    let small = |ui: &mut Ui, s: &str| { ui.add_space(2.0); text(ui, s, font(11.0), t.mut_()); };
    for b in &c.blocks { match b {
        Block::Head { kind, key, right } => {
            let g = ui.painter().layout_no_wrap(kind.to_uppercase(), font_w(10.5, 700), t.acc); let kg = ui.painter().layout_no_wrap(key.clone(), mono_w(12.0, 700), t.ink); let rg = ui.painter().layout_no_wrap(right.clone(), font(11.0), t.mut_());
            let (cw, rw) = (g.size().x + 14.0, if right.is_empty() { 0.0 } else { rg.size().x + 8.0 }); let need = cw + 8.0 + kg.size().x + rw; let w = if ui.available_width() < 500.0 && c.blocks.len() > 1 { ui.available_width() } else { need.max(ui.min_rect().width()) }.min(ui.available_width());
            let (r, _) = ui.allocate_exact_size(vec2(w, 19.0), Sense::hover()); let p = ui.painter(); let chip = Rect::from_min_size(r.min, vec2(cw, 19.0)); p.rect_filled(chip, 6.0, t.sel); p.galley(chip.center() - g.size() / 2.0, g, t.acc);
            let kg = rc_ui::elided(p, key, mono_w(12.0, 700), t.ink, w - cw - 8.0 - rw); p.galley(pos2(chip.right() + 8.0, r.center().y - kg.size().y / 2.0), kg, t.ink); p.galley(pos2(r.right() - rg.size().x, r.center().y - rg.size().y / 2.0), rg, t.mut_()); ui.add_space(2.0);
        }
        Block::Math(f) => if let Some(i) = pr.math(f, rgba4(t.ink), math_px(ppp)) { let id = tex.get(ui.ctx(), &i, &i.img); ScrollArea::horizontal().id_salt("m").show(ui, |ui| picture(ui, id, i.img.w as f32 / ppp, i.img.h as f32 / ppp)); }
        Block::Image(Picture::File(p)) => match pr.image(p) {
            Some(Ok(i)) => { let id = tex.get(ui.ctx(), &i, &i); let (w, h) = (i.w as f32, i.h as f32); let k = (ui.available_width() / w).min(280.0 / h).min(1.0); let s = vec2(w * k, h * k); ui.vertical_centered(|ui| { let (r, _) = ui.allocate_exact_size(s, Sense::hover()); ui.painter().rect_filled(r, 6.0, Color32::WHITE); ui.painter().add(epaint::RectShape::filled(r, 6.0, Color32::WHITE).with_texture(id, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)))); }); }
            Some(Err(e)) => text(ui, &e, font(PX), t.mut_()), None => {} },
        Block::Image(Picture::Note(s)) | Block::Muted(s) => text(ui, s, font(PX), t.mut_()),
        Block::Caption(l) => inline(ui, l, pr, tex, false, PX, t, ppp), Block::Title(l) => inline(ui, l, pr, tex, true, PX, t, ppp),
        Block::Authors(s) => text(ui, s, font(PX), alpha(t.ink, 0.85)), Block::Foot(s) => small(ui, s),
        Block::Table(rows) => table(ui, rows, pr, tex, t, ppp),
        Block::Code { first, lines } => { Frame::new().fill(t.field).corner_radius(8).inner_margin(Margin::symmetric(9, 7)).show(ui, |ui| { ScrollArea::both().id_salt("code").max_height(226.0).show(ui, |ui| { let mut j = LayoutJob::default(); for (i, l) in lines.iter().enumerate() { let f = |c| TextFormat { font_id: mono(11.5), color: c, line_height: Some(17.25), ..Default::default() }; j.append(&format!("{}{:<4}", if i > 0 { "\n" } else { "" }, first + i), 0.0, f(alpha(t.mut_(), 0.7))); j.append(l, 0.0, f(t.ink)); } ui.add(Label::new(j).extend()); }); }); }
    } }
}
/// Message(s) of the last compile: red bar at the left.
pub fn errors(ui: &mut Ui, l: &[(String, String)], t: &Theme) {
    for (m, log) in l.iter().take(4) {
        let r = Frame::new().inner_margin(Margin { left: 13, top: 2, bottom: 2, right: 0 }).show(ui, |ui| {
            let mut j = LayoutJob::default(); let f = |f, c| TextFormat { font_id: f, color: c, line_height: Some(PX * 1.45), ..Default::default() }; j.append("Error", 0.0, f(font_w(PX, 700), t.err)); j.append(&format!(" {m}"), 0.0, f(font(PX), t.ink)); ui.add(Label::new(j).wrap());
            let log = log.trim_end(); if !log.trim().is_empty() { text(ui, log, mono(12.0), t.mut_()); }
        }).response.rect;
        ui.painter().rect_filled(Rect::from_min_max(r.min, pos2(r.left() + 3.0, r.bottom())), 0.0, t.err);
    }
}
