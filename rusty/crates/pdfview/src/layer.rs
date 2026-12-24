//! Geometry and textures of one loaded document at one zoom level.
use egui::*;
use rc_pdf::{Doc, Link, PageText, Tile, R};
use std::{collections::{HashMap, HashSet}, sync::Arc};

/// `.pdfViewer{padding:14px 0 30px}` and `.page{margin:0 auto 16px}`
pub const TOP: f32 = 14.0; pub const GAP: f32 = 16.0; pub const BOTTOM: f32 = 30.0;
/// Points on the screen per PDF point at 100 % (pdf.js: 96 dpi).
pub const CSS: f32 = 96.0 / 72.0;
/// A page with more pixels is drawn in tiles.
const WHOLE: u64 = 3_600_000; const TW: u32 = 1536; const TH: u32 = 1024;

pub struct Tex { pub h: TextureHandle, pub bytes: usize, pub used: u64 }
/// What the user zoomed to: `'page-width'`, `'page-fit'` or a number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zoom { Width, Page, At(f32) }

pub struct Layer {
    pub doc: Doc, /// 1.0 = 100 %
    pub scale: f32, pub ppp: f32, /// top of each page in the content, in screen points
    pub tops: Vec<f32>, /// size of each page in pixels
    pub px: Vec<[u32; 2]>, pub size: Vec2,
    /// textures, also of an older zoom level or the document before the reload (shown until the sharp ones are there)
    pub tex: HashMap<Tile, Tex>,
    pub info: HashMap<usize, (Arc<PageText>, Arc<Vec<Link>>)>, pub asked: HashSet<usize>,
}
impl Layer {
    pub fn new(doc: Doc) -> Layer { Layer { doc, scale: 0.0, ppp: 0.0, tops: vec![], px: vec![], size: Vec2::ZERO, tex: HashMap::new(), info: HashMap::new(), asked: HashSet::new() } }
    /// Scale for a zoom setting. `view` is the pane with room for the scroll bar; `page` is the current page (pdf.js fits that one).
    pub fn scale_for(&self, z: Zoom, pane: Vec2, bar: f32, page: usize) -> f32 {
        let [w, h] = self.doc.sizes()[page.min(self.doc.len() - 1)];
        let width = |bar: f32| ((pane.x - bar - 40.0) / (w * CSS)).clamp(0.1, 10.0);
        match z {
            Zoom::At(s) => s,
            Zoom::Page => width(bar).min(((pane.y - 5.0) / (h * CSS)).clamp(0.1, 10.0)),
            Zoom::Width => { let s = width(0.0); if self.height_at(s) <= pane.y { s } else { width(bar) } }
        }
    }
    fn height_at(&self, s: f32) -> f32 { TOP + BOTTOM + self.doc.sizes().iter().map(|p| p[1] * CSS * s + GAP).sum::<f32>() }
    /// Returns true if something changed.
    pub fn layout(&mut self, scale: f32, ppp: f32) -> bool {
        if self.scale == scale && self.ppp == ppp { return false; }
        (self.scale, self.ppp) = (scale, ppp); self.tops.clear(); self.px.clear();
        let (mut y, mut w) = (TOP, 0u32);
        for p in self.doc.sizes() { let k = scale * CSS * ppp; let q = [(p[0] * k + 0.01).floor().max(1.0) as u32, (p[1] * k + 0.01).floor().max(1.0) as u32]; self.tops.push(y); self.px.push(q); w = w.max(q[0]); y += q[1] as f32 / ppp + GAP; }
        self.size = vec2(w as f32 / ppp, y + BOTTOM); true
    }
    /// Screen points per PDF point.
    pub fn k(&self) -> f32 { self.scale * CSS }
    pub fn page_size(&self, i: usize) -> Vec2 { vec2(self.px[i][0] as f32, self.px[i][1] as f32) / self.ppp }
    /// Pages touching the content heights `a..b`.
    pub fn pages_in(&self, a: f32, b: f32) -> std::ops::Range<usize> {
        let first = self.tops.partition_point(|t| *t <= a).saturating_sub(1); let first = if self.tops[first] + self.page_size(first).y < a { first + 1 } else { first };
        first..self.tops.partition_point(|t| *t < b).max(first)
    }
    /// Page nearest to a content height.
    pub fn page_near(&self, y: f32) -> usize { let i = self.tops.partition_point(|t| *t <= y).saturating_sub(1); if i + 1 < self.tops.len() && y > self.tops[i] + self.page_size(i).y + GAP / 2.0 { i + 1 } else { i } }
    pub fn left(&self, i: usize, view_w: f32) -> f32 { ((view_w - self.page_size(i).x) / 2.0).max(0.0) }
    /// Page rectangle on the screen, on whole pixels so that the text is sharp.
    pub fn rect(&self, i: usize, view: Rect, scroll: Vec2) -> Rect {
        let p = view.min + vec2(self.left(i, view.width()) - scroll.x, self.tops[i] - scroll.y); let r = |v: f32| (v * self.ppp).round() / self.ppp;
        Rect::from_min_size(pos2(r(p.x), r(p.y)), self.page_size(i))
    }
    pub fn max_scroll(&self, view: Vec2) -> Vec2 { (self.size - view).max(Vec2::ZERO) }
    /// pdf.js: the page of which most is visible; the current one stays while it is completely visible.
    pub fn current(&self, scroll_y: f32, h: f32, cur: usize) -> usize {
        let part = |i: usize| { let (t, ph) = (self.tops[i], self.page_size(i).y); ((t + ph).min(scroll_y + h) - t.max(scroll_y)).max(0.0) / ph };
        let r = self.pages_in(scroll_y, scroll_y + h); if r.contains(&cur) && part(cur) > 0.999 { return cur; }
        let mut best = (0.0, cur.min(self.doc.len() - 1)); for i in r { let p = part(i); if p > best.0 + 0.001 { best = (p, i); } } best.1
    }
    /// Tiles of page `i` for the pixel area `vis` of it.
    pub fn tiles(&self, i: usize, vis: [u32; 4]) -> Vec<Tile> {
        let size = self.px[i]; let mk = |at, dim| Tile { doc: self.doc.id(), page: i as u32, size, at, dim };
        if self.whole(i) { return vec![mk([0, 0], size)]; }
        let (x, y) = (vis[0] / TW..vis[2].min(size[0]).div_ceil(TW), vis[1] / TH..vis[3].min(size[1]).div_ceil(TH));
        y.flat_map(|b| x.clone().map(move |a| (a, b))).map(|(a, b)| { let at = [a * TW, b * TH]; mk(at, [TW.min(size[0] - at[0]), TH.min(size[1] - at[1])]) }).collect()
    }
    pub fn whole(&self, i: usize) -> bool { self.px[i][0] as u64 * self.px[i][1] as u64 <= WHOLE }
    /// (tiles to see now, neighbours worth drawing ahead)
    pub fn wanted(&self, view: Rect, scroll: Vec2) -> (Vec<Tile>, Vec<Tile>) {
        let (mut v, mut a) = (vec![], vec![]); let r = self.pages_in(scroll.y, scroll.y + view.height());
        for i in r.clone() {
            let p = self.rect(i, view, scroll); let q = p.intersect(view); if !q.is_positive() { continue; }
            let f = |d: f32| (d * self.ppp).max(0.0); let vis = [f(q.left() - p.left()) as u32, f(q.top() - p.top()) as u32, f(q.right() - p.left()).ceil() as u32, f(q.bottom() - p.top()).ceil() as u32];
            v.extend(self.tiles(i, vis));
            if !self.whole(i) { a.extend(self.tiles(i, [vis[0], vis[1].saturating_sub(TH / 2), vis[2], vis[3] + TH / 2])); }
        }
        a.retain(|t| !v.contains(t));
        for i in [r.end, r.start.wrapping_sub(1), r.end + 1] { if i < self.doc.len() && self.whole(i) { a.push(Tile { doc: self.doc.id(), page: i as u32, size: self.px[i], at: [0, 0], dim: self.px[i] }); } }
        (v, a)
    }
    /// PDF rectangle → screen.
    pub fn to_screen(&self, page: Rect, r: R) -> Rect { let k = self.k(); Rect::from_min_max(page.min + vec2(r.x0, r.y0) * k, page.min + vec2(r.x1, r.y1) * k) }
    /// Draws a page. Returns true if every visible piece is there and sharp.
    pub fn paint(&mut self, p: &Painter, i: usize, rect: Rect, view: Rect, now: u64) -> bool {
        let sh = |y, blur| Shadow { offset: [0, y], blur, spread: 0, color: Color32::from_black_alpha(46) }.as_shape(rect, CornerRadius::same(3));
        p.add(sh(2, 6)); p.add(sh(12, 32)); p.rect_filled(rect, 3, Color32::WHITE);
        let size = self.px[i]; let id = self.doc.id();
        let q = rect.intersect(view); let f = |d: f32| (d * self.ppp).max(0.0);
        let need = self.tiles(i, [f(q.left() - rect.left()) as u32, f(q.top() - rect.top()) as u32, f(q.right() - rect.left()).ceil() as u32, f(q.bottom() - rect.top()).ceil() as u32]);
        let ok = need.iter().all(|t| self.tex.contains_key(t));
        if !ok { // best older picture of this page, scaled: the largest one that shows the whole page, then finer pieces
            let mut old: Vec<Tile> = self.tex.keys().filter(|t| t.page as usize == i && (t.doc != id || t.size != size)).copied().collect();
            old.sort_by_key(|t| (t.doc == id, t.dim != t.size, t.size[0]));
            if let Some(k) = old.iter().rposition(|t| t.dim == t.size) { old.drain(..k); }
            for t in old { self.tile(p, &t, rect, now); }
        } else if self.whole(i) { self.tex.retain(|t, _| t.page as usize != i || (t.doc == id && t.size == size)); }
        for t in need { if self.tex.contains_key(&t) { self.tile(p, &t, rect, now); } }
        ok
    }
    fn tile(&mut self, p: &Painter, t: &Tile, page: Rect, now: u64) {
        let Some(x) = self.tex.get_mut(t) else { return }; x.used = now;
        // a page in one piece keeps the rounded corners of the paper
        if t.dim == t.size { p.add(epaint::RectShape::filled(page, 3, Color32::WHITE).with_texture(x.h.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))); return; }
        p.add(mesh(x.h.id(), place(t, page), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE));
    }
    /// `mix-blend-mode:multiply`: draws the page once more inside `r`, tinted. Paper takes the colour, black text stays black.
    pub fn tint(&self, p: &Painter, i: usize, page: Rect, r: Rect, c: Color32) {
        let (r, id, size) = (r.intersect(page), self.doc.id(), self.px[i]); if !r.is_positive() { return; }
        let cur = |t: &Tile| t.doc == id && t.size == size; let any = self.tex.keys().any(|t| t.page as usize == i && cur(t));
        let mut done = false;
        for (t, x) in &self.tex { if t.page as usize != i || (any && !cur(t)) { continue; }
            let b = place(t, page); let q = b.intersect(r); if !q.is_positive() { continue; } done = true;
            let uv = |v: Pos2| pos2((v.x - b.left()) / b.width(), (v.y - b.top()) / b.height());
            p.add(mesh(x.h.id(), q, Rect::from_min_max(uv(q.min), uv(q.max)), c)); }
        if !done { p.rect_filled(r, 0, c); }
    }
}
fn place(t: &Tile, page: Rect) -> Rect {
    let s = |v: u32, n: u32, w: f32| v as f32 / n as f32 * w; let at = |x: u32, y: u32| page.min + vec2(s(x, t.size[0], page.width()), s(y, t.size[1], page.height()));
    Rect::from_min_max(at(t.at[0], t.at[1]), at(t.at[0] + t.dim[0], t.at[1] + t.dim[1]))
}
fn mesh(id: TextureId, r: Rect, uv: Rect, c: Color32) -> Mesh { let mut m = Mesh::with_texture(id); m.add_rect_with_uv(r, uv, c); m }
