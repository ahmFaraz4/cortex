//! One PDF with scrolling, zoom, selection, links and search (`CortexPdf` of viewer.js).
//! Nothing here waits: files are read and drawn on other threads, results are picked up at the start of a frame.
use crate::layer::{Layer, Zoom};
use egui::*;
use parking_lot::Mutex;
use rc_core::Waker;
use rc_pdf::{Client, Event as Ev, Image, OpenError, Source, Target, Tile, WordHint, R};
use rc_ui::{alpha, rgba, th};
use std::{collections::{BTreeMap, VecDeque}, path::PathBuf, sync::{mpsc, Arc}, time::{Duration, SystemTime}};

/// Width of a scroll bar (`::-webkit-scrollbar{width:11px}`).
const BAR: f32 = 11.0;
/// Memory for page pictures of one view. What is on the screen is always kept.
const BUDGET: usize = 160 << 20;
/// Pixels handed to the graphics card per frame, so that a big page never costs a noticeable frame.
const UPLOAD: usize = 4_000_000;
/// The PDF fills a resized pane after this pause.
const REFIT: f64 = 0.12;
const SWAP_MAX: f64 = 1.5; const TYPING_MAX: f64 = 3.0;

#[derive(Clone, Debug)]
pub enum DocAction {
    /// double-click: page (1-based), PDF points from the top left, word under the mouse
    Sync { page: u32, x: f32, y: f32, hint: Option<WordHint> },
    Url(String), /// right click; the spot is given if it is on a page
    Context { pos: Pos2, at: Option<(u32, f32, f32)> },
    Pressed, Loaded, Failed(OpenError),
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Caret { page: usize, i: usize }
#[derive(Clone, Copy)]
enum Goto { /// SyncTeX: page and height, with the accent bar
    Mark(usize, f32), Page(usize) }
#[derive(Default)]
pub struct Find { pub query: String, token: u64, hits: BTreeMap<usize, Vec<Vec<R>>>, cur: Option<(usize, usize)>, done: bool, /// repeated after a reload: do not scroll
    quiet: bool }
impl Find {
    fn total(&self) -> usize { self.hits.values().map(Vec::len).sum() }
    /// `3 / 12`, `No match`, `…` or nothing.
    pub fn label(&self) -> String {
        if self.query.is_empty() { return String::new(); } let n = self.total();
        if n > 0 { let c = self.cur.map_or(0, |(p, i)| self.hits.range(..p).map(|h| h.1.len()).sum::<usize>() + i + 1); format!("{c} / {n}") } else if self.done { "No match".into() } else { "…".into() }
    }
    pub fn no_match(&self) -> bool { !self.query.is_empty() && self.done && self.hits.is_empty() }
}
/// Looks every 2 s whether the file changed; ends when dropped.
struct Watch { _stop: mpsc::Sender<()>, changed: Arc<Mutex<bool>> }
impl Watch {
    fn new(p: PathBuf, mut last: Option<SystemTime>, wake: Waker) -> Watch {
        let (tx, rx) = mpsc::channel::<()>(); let changed = Arc::new(Mutex::new(false)); let c = changed.clone();
        let nap = move |ms| matches!(rx.recv_timeout(Duration::from_millis(ms)), Err(mpsc::RecvTimeoutError::Timeout));
        std::thread::spawn(move || while nap(2000) { let Ok(m) = std::fs::metadata(&p).and_then(|m| m.modified()) else { continue }; if last.is_some_and(|l| l != m) { if !nap(400) { return; } *c.lock() = true; wake.wake(); } last = Some(m); });
        Watch { _stop: tx, changed }
    }
}

pub struct DocView {
    client: Client, waker: Waker, vp: Arc<Mutex<ViewportId>>,
    cur: Option<Layer>, /// the reloaded document until its visible pages are drawn, and since when
    next: Option<(Layer, f64)>,
    want: Option<Source>, loading: Option<u64>, src: Option<Source>, pub error: Option<OpenError>,
    zoom: Zoom, scroll: Vec2, page: usize, view: Rect, /// size of the pane when it was last fitted, and in the last frame
    pane: Vec2, seen: Vec2, resized: Option<f64>, zoomed: f64,
    anim: Option<(Vec2, Vec2, f64)>, sel: Option<(Caret, Caret)>, dragging: bool, mark: Option<(usize, f32, f64)>, after: Option<Goto>,
    pub find: Find, uploads: VecDeque<(Tile, Image)>, sent: (Vec<Tile>, Vec<Tile>), watch: Option<Watch>, watching: bool, /// first scroll position
    pub(crate) start: f32, /// link under the mouse since when; card with the target: its page, card and place of the page
    hover: Option<(R, f64)>, peek: Option<(usize, Rect, Rect)>, mtime: Option<SystemTime>, tick: u64,
}
impl DocView {
    pub fn new(ctx: &Context) -> DocView {
        let vp = Arc::new(Mutex::new(ctx.viewport_id())); let (c, v) = (ctx.clone(), vp.clone());
        let waker = Waker::new(move || { let id = *v.lock(); c.request_repaint_of(id); });
        DocView { client: Client::new(waker.clone()), waker, vp, cur: None, next: None, want: None, loading: None, src: None, error: None, zoom: Zoom::Width, scroll: Vec2::ZERO, page: 0, view: Rect::ZERO, pane: Vec2::ZERO, seen: Vec2::ZERO, resized: None, zoomed: 0.0,
            anim: None, sel: None, dragging: false, mark: None, after: None, find: Find::default(), uploads: VecDeque::new(), sent: Default::default(), watch: None, watching: false, start: 9.0, hover: None, peek: None, mtime: None, tick: 0 }
    }
    /// Shows a PDF, or a newer build of the one shown: position and zoom stay, the old pages stay visible until the new
    /// ones are drawn. While the view is hidden (its `ui` is not called) only the newest order is kept. Never blocks.
    pub fn load(&mut self, src: Source) { self.want = Some(src); self.waker.wake(); }
    pub fn reload(&mut self) { if let Some(s) = self.src.clone() { self.load(s); } }
    pub fn clear(&mut self) { self.cur = None; self.next = None; self.want = None; self.loading = None; self.src = None; self.error = None; self.sel = None; self.mark = None; self.after = None; self.uploads.clear(); self.watch = None; self.page = 0; self.scroll = Vec2::ZERO; self.client.render(vec![], vec![]); self.close_find(); }
    /// Reload by itself when the file changes on disk.
    pub fn set_watching(&mut self, on: bool) { self.watching = on; if !on { self.watch = None; } else { self.start_watch(); } }
    fn start_watch(&mut self) { if self.watching && self.watch.is_none() && let Some(Source::Path(p)) = &self.src && self.mtime.is_some() { self.watch = Some(Watch::new(p.clone(), self.mtime, self.waker.clone())); } }
    pub(crate) fn wake(&self) { self.waker.wake(); }
    pub fn has_doc(&self) -> bool { self.cur.is_some() }
    /// Everything visible is drawn at full sharpness.
    pub fn sharp(&self) -> bool { self.cur.as_ref().is_some_and(|l| l.wanted(self.view, self.scroll).0.iter().all(|t| l.tex.contains_key(t))) }
    /// Number of the document shown; changes when a new build is swapped in.
    pub fn shown(&self) -> u64 { self.cur.as_ref().map_or(0, |l| l.doc.id() as u64) }
    pub fn is_loading(&self) -> bool { self.want.is_some() || self.loading.is_some() }
    pub fn pages(&self) -> usize { self.cur.as_ref().map_or(0, |l| l.doc.len()) }
    /// Page shown (1-based).
    pub fn page(&self) -> usize { self.page + 1 }
    /// 1.0 = 100 %
    pub fn scale(&self) -> f32 { self.cur.as_ref().map_or(1.0, |l| l.scale) }
    pub fn scroll_offset(&self) -> Vec2 { self.scroll }

    // ---- zoom ----
    fn set_zoom(&mut self, z: Zoom, anchor: Option<Pos2>) {
        self.zoom = z; self.anim = None; let Some(l) = &mut self.cur else { return }; if l.tops.is_empty() { return; }
        let s = l.scale_for(z, self.pane, BAR, self.page); if s == l.scale { return; }
        // the point under the mouse (or the top left corner) stays: as a fraction of its page, because gaps do not scale
        let a = anchor.map_or(Vec2::ZERO, |p| p - self.view.min); let c = self.scroll + a; let w = self.view.width();
        let i = l.page_near(c.y); let (t, sz, x) = (l.tops[i], l.page_size(i), l.left(i, w)); let f = vec2((c.x - x) / sz.x, (c.y - t) / sz.y); let over = vec2((c.x - x) - f.x.clamp(0.0, 1.0) * sz.x, (c.y - t) - f.y.clamp(0.0, 1.0) * sz.y);
        l.layout(s, l.ppp); let sz = l.page_size(i); let f = f.clamp(Vec2::ZERO, Vec2::splat(1.0));
        let n = vec2(l.left(i, w), l.tops[i]) + f * sz + over - a; self.scroll = n.clamp(Vec2::ZERO, l.max_scroll(self.view.size()));
        self.zoomed = -1.0;                                            // set to the time of the next frame
    }
    /// Buttons and menu (factor 1.15); the range is 25 %–500 %.
    pub fn zoom_by(&mut self, f: f32) { let s = ((self.scale() * f).clamp(0.25, 5.0) * 1e3).round() / 1e3; self.set_zoom(Zoom::At(s), None); }
    fn zoom_at(&mut self, f: f32, p: Pos2) { let s = ((self.scale() * f).clamp(0.25, 5.0) * 1e4).round() / 1e4; if s != self.scale() { self.set_zoom(Zoom::At(s), Some(p)); } }
    pub fn fit_width(&mut self) { self.set_zoom(Zoom::Width, None); }
    pub fn fit_page(&mut self) { self.set_zoom(Zoom::Page, None); }

    // ---- places ----
    /// 1-based; kept until the document is there.
    pub fn go_page(&mut self, n: usize) { self.after = Some(Goto::Page(n.max(1) - 1)); self.waker.wake(); }
    /// SyncTeX forward search: page 1-based, `y` in points from the top. Scrolls smoothly and flashes an accent bar.
    pub fn show_position(&mut self, page: usize, y: f32) { self.after = Some(Goto::Mark(page.max(1) - 1, y)); self.waker.wake(); }
    fn scroll_to(&mut self, to: Vec2, smooth: Option<f64>) { let Some(l) = &self.cur else { return }; let to = to.clamp(Vec2::ZERO, l.max_scroll(self.view.size())); match smooth { Some(t) => self.anim = Some((self.scroll, to, t)), None => { self.anim = None; self.scroll = to; } } }
    fn hit(&self, p: Pos2) -> Option<(usize, f32, f32)> { let l = self.cur.as_ref()?; if l.tops.is_empty() { return None; } let i = l.page_near(p.y - self.view.top() + self.scroll.y); let r = l.rect(i, self.view, self.scroll); Some((i, (p.x - r.left()) / l.k(), (p.y - r.top()) / l.k())) }
    fn on_page(&self, p: Pos2) -> Option<(usize, f32, f32)> { let (i, x, y) = self.hit(p)?; let [w, h] = self.cur.as_ref()?.doc.sizes()[i]; (x >= 0.0 && y >= 0.0 && x < w && y < h).then_some((i, x, y)) }

    // ---- selection ----
    fn caret(&self, p: Pos2) -> Option<Caret> { let (page, x, y) = self.hit(p)?; let i = self.cur.as_ref()?.info.get(&page)?.0.caret_at(x, y)?; Some(Caret { page, i }) }
    fn range(&self, page: usize) -> Option<std::ops::Range<usize>> {
        let (a, b) = self.sel?; let (a, b) = (a.min(b), a.max(b)); if page < a.page || page > b.page { return None; }
        let r = if page == a.page { a.i } else { 0 }..if page == b.page { b.i } else { usize::MAX }; (r.start < r.end).then_some(r)
    }
    /// Selected text, `None` if nothing is selected.
    pub fn selected_text(&self) -> Option<String> {
        let ((a, b), l) = (self.sel?, self.cur.as_ref()?); let mut s = String::new();
        for p in a.page.min(b.page)..=a.page.max(b.page) { if let (Some(r), Some((t, _))) = (self.range(p), l.info.get(&p)) { if !s.is_empty() && !s.ends_with('\n') { s.push('\n'); } s += &t.text(r); } }
        (!s.is_empty()).then_some(s)
    }
    pub fn clear_selection(&mut self) { self.sel = None; }

    // ---- search ----
    /// New search from the current page on; jumps to the first hit.
    pub fn search(&mut self, q: &str, quiet: bool) {
        self.client.stop_search(); self.find = Find { query: q.into(), quiet, ..Default::default() };
        if q.trim().is_empty() { self.find.query.clear(); return; }
        if let Some(l) = &self.cur { self.find.token = self.client.search(&l.doc, q, self.page); }
    }
    pub fn find_next(&mut self, back: bool) {
        let f = &self.find; if f.hits.is_empty() { return; }
        let n = f.total(); let at = f.cur.map_or(0, |(p, i)| f.hits.range(..p).map(|h| h.1.len()).sum::<usize>() + i);
        let mut k = if f.cur.is_none() { 0 } else if back { (at + n - 1) % n } else { (at + 1) % n };
        for (p, h) in &f.hits { if k < h.len() { let c = (*p, k); self.find.cur = Some(c); self.to_hit(c); return; } k -= h.len(); }
    }
    fn to_hit(&mut self, c: (usize, usize)) {
        let (Some(l), Some(r)) = (&self.cur, self.find.hits.get(&c.0).and_then(|h| h.get(c.1)).and_then(|h| h.first())) else { return }; if l.tops.is_empty() { return; }
        let x = l.left(c.0, self.view.width()) + r.x0 * l.k(); let x = if x < self.scroll.x || x > self.scroll.x + self.view.width() - 40.0 { x - 400.0f32.min(self.view.width() / 2.0) } else { self.scroll.x };
        let to = vec2(x, l.tops[c.0] + r.y0 * l.k() - 50.0); self.scroll_to(to, None);
    }
    pub fn close_find(&mut self) { self.client.stop_search(); self.find = Find::default(); }

    // ---- frame ----
    fn poll(&mut self, now: f64, out: &mut Vec<DocAction>) {
        if let Some(w) = &self.watch && std::mem::take(&mut *w.changed.lock()) { self.reload(); }
        for e in self.client.poll() { match e {
            Ev::Opened(o) if Some(o.token) == self.loading => { self.loading = None; match o.result {
                Ok(d) => { self.error = None; self.mtime = o.mtime.or(self.mtime); self.start_watch(); let l = Layer::new(d);
                    if self.cur.is_none() { self.cur = Some(l); self.scroll = vec2(0.0, self.start); self.page = 0; out.push(DocAction::Loaded); if !self.find.query.is_empty() { let q = self.find.query.clone(); self.search(&q, true); } } else { self.next = Some((l, now)); } }
                Err(e) => { self.error = Some(e.clone()); if o.mtime.is_some() && self.watch.is_none() { self.mtime = o.mtime; self.start_watch(); } out.push(DocAction::Failed(e)); }
            } }
            Ev::Opened(_) => {}
            Ev::Tile(t, im) => self.uploads.push_back((t, im)),
            Ev::Page { doc, page, text, links } => for l in self.cur.iter_mut().chain(self.next.as_mut().map(|n| &mut n.0)) { if l.doc.id() == doc { l.info.insert(page, (text.clone(), links.clone())); } },
            Ev::Hits { token, page, hits, done, .. } => if token == self.find.token {
                self.find.done |= done; if !hits.is_empty() { self.find.hits.insert(page, hits); if self.find.cur.is_none() { self.find.cur = Some((page, 0)); if !self.find.quiet { self.to_hit((page, 0)); } } } }
        } }
        if self.loading.is_none() && let Some(s) = self.want.take() { self.loading = Some(self.client.open(s.clone(), true)); if !matches!((&s, &self.src), (Source::Path(a), Some(Source::Path(b))) if a == b) { self.watch = None; } self.src = Some(s); }
    }
    fn upload(&mut self, ctx: &Context, hold: bool) {
        let mut n = 0;
        while let Some((t, im)) = self.uploads.front() {
            let ok = |l: &Layer| l.doc.id() == t.doc && l.px.get(t.page as usize) == Some(&t.size);
            let next = self.next.as_ref().is_some_and(|l| ok(&l.0));
            if next && hold { return; }                                // pictures of the new build wait for a typing pause
            let px = im.size[0] * im.size[1]; if n > 0 && n + px > UPLOAD { ctx.request_repaint(); return; }
            let (t, im) = self.uploads.pop_front().unwrap();
            let Some(l) = (if next { self.next.as_mut().map(|l| &mut l.0) } else { self.cur.as_mut().filter(|l| l.doc.id() == t.doc && l.px.get(t.page as usize) == Some(&t.size)) }) else { continue };
            n += px; l.tex.insert(t, crate::layer::Tex { h: ctx.load_texture("pdf", ColorImage::new(im.size, im.pixels), TextureOptions::LINEAR), bytes: px * 4, used: self.tick });
        }
    }
    /// Position of the reloaded document: the same offset if the length is the same, else the same fraction.
    fn next_scroll(&self) -> Vec2 { let (Some(a), Some((b, _))) = (&self.cur, &self.next) else { return self.scroll }; let y = if (a.size.y - b.size.y).abs() < 4.0 { self.scroll.y } else { self.scroll.y / a.size.y * b.size.y }; vec2(self.scroll.x, y).clamp(Vec2::ZERO, b.max_scroll(self.view.size())) }
    /// Draws into `rect`. `sync`: a double-click asks for the source position instead of selecting a word. `typing`: the user is
    /// typing in the editor; a new build is then shown after the typing pause (at most 3 s later).
    pub fn ui(&mut self, ui: &mut Ui, rect: Rect, id: Id, sync: bool, typing: bool) -> Vec<DocAction> {
        let ctx = ui.ctx().clone(); let t = th(&ctx); let now = ctx.input(|i| i.time); let ppp = ctx.pixels_per_point(); let mut out = vec![];
        self.tick += 1; *self.vp.lock() = ctx.viewport_id();
        self.poll(now, &mut out);
        ui.painter().rect_filled(rect, 0, t.proof);
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        if self.cur.is_none() { return out; }
        // ---- size and zoom
        if self.seen != rect.size() { self.seen = rect.size(); self.resized = Some(now); }
        {
            let l = self.cur.as_mut().unwrap(); let first = l.tops.is_empty();
            if first || l.ppp != ppp { let s = l.scale_for(self.zoom, rect.size(), BAR, self.page); l.layout(s, ppp); self.pane = rect.size(); self.resized = None; }
        }
        let bars = { let s = self.cur.as_ref().unwrap().size; let v = s.y > rect.height(); let h = s.x > rect.width() - if v { BAR } else { 0.0 } + 0.5; [v || h && s.y > rect.height() - BAR, h] };
        self.view = Rect::from_min_max(rect.min, rect.max - vec2(if bars[0] { BAR } else { 0.0 }, if bars[1] { BAR } else { 0.0 }));
        if let Some(r) = self.resized { if now - r >= REFIT { self.resized = None; self.pane = rect.size(); if !matches!(self.zoom, Zoom::At(_)) { self.set_zoom(self.zoom, None); } } else { ctx.request_repaint_after(Duration::from_secs_f64(REFIT + 0.005 - (now - r))); } }
        // ---- reload: prepare the new document at the same place, swap when its visible pages are drawn
        let hold = typing && self.next.as_ref().is_some_and(|n| now - n.1 < TYPING_MAX);
        if let Some((l, _)) = &mut self.next { let s = l.scale_for(self.zoom, self.pane, BAR, self.page); l.layout(s, ppp); }
        self.upload(&ctx, hold);
        if hold { ctx.request_repaint_after(Duration::from_millis(100)); }
        else if let Some((l, since)) = &self.next {
            let to = self.next_scroll(); let ready = l.wanted(self.view, to).0.iter().all(|t| l.tex.contains_key(t));
            if ready || now - since > SWAP_MAX + if typing { TYPING_MAX } else { 0.0 } {
                let (mut l, _) = self.next.take().unwrap(); let old = self.cur.take().unwrap();
                for (k, x) in old.tex { l.tex.entry(k).or_insert(x); }          // pages not drawn yet show the old picture, not white
                self.cur = Some(l); self.scroll = to; self.sel = None; self.dragging = false; if let Some(a) = &mut self.anim { a.1 = to; }
                if !self.find.query.is_empty() { let q = self.find.query.clone(); self.search(&q, true); }
                out.push(DocAction::Loaded);
            } else { ctx.request_repaint_after(Duration::from_millis(200)); }
        }
        if let Some(g) = self.after.take() { let l = self.cur.as_ref().unwrap(); let last = l.doc.len() - 1; match g {
            Goto::Page(p) => { let p = p.min(last); let y = l.tops[p]; self.page = p; self.scroll_to(vec2(self.scroll.x, y), None); }
            Goto::Mark(p, y) => { let p = p.min(last); let to = vec2(self.scroll.x, l.tops[p] + y * l.k() - self.view.height() / 3.0); self.mark = Some((p, y, now)); self.scroll_to(to, Some(now)); }
        } }
        self.input(ui, &resp, sync, now, &mut out);
        if let Some((a, b, t0)) = self.anim { let k = ((now - t0) / 0.35).clamp(0.0, 1.0) as f32; self.scroll = a + (b - a) * (1.0 - (1.0 - k).powi(3)); if k >= 1.0 { self.anim = None; } else { ctx.request_repaint(); } }
        let l = self.cur.as_ref().unwrap(); self.scroll = self.scroll.clamp(Vec2::ZERO, l.max_scroll(self.view.size()));
        self.page = l.current(self.scroll.y, self.view.height(), self.page);
        self.order(&ctx, now);
        self.paint(ui, now, &resp);
        self.scrollbars(ui, rect, bars, id);
        out
    }
    /// Orders missing pictures and texts; the list replaces the previous one.
    fn order(&mut self, ctx: &Context, now: f64) {
        if self.zoomed < 0.0 { self.zoomed = now; }
        // while the wheel is turning the old picture is scaled; the sharp one is ordered when it rests
        if self.zoomed > 0.0 && now - self.zoomed < 0.06 { ctx.request_repaint_after(Duration::from_millis(61)); return; }
        let (mut v, mut a) = (vec![], vec![]);
        let up: Vec<Tile> = self.uploads.iter().map(|u| u.0).collect();
        if let Some((n, _)) = &self.next { v.extend(n.wanted(self.view, self.next_scroll()).0.into_iter().filter(|t| !n.tex.contains_key(t))); }
        let l = self.cur.as_mut().unwrap(); let (x, y) = l.wanted(self.view, self.scroll);
        let mut hi = y.clone(); let lo = x.clone();
        if let Some((i, c, r)) = self.peek { let f = |d: f32| (d * l.ppp).max(0.0) as u32; let t = l.tiles(i, [f(c.left() - r.left()), f(c.top() - r.top()), f(c.right() - r.left()), f(c.bottom() - r.top())]); v.extend(t.iter().filter(|t| !l.tex.contains_key(*t) && !x.contains(*t))); hi.extend(t); }
        v.extend(x.into_iter().filter(|t| !l.tex.contains_key(t))); if self.next.is_none() { a.extend(y.into_iter().filter(|t| !l.tex.contains_key(t))); }
        v.retain(|t| !up.contains(t)); a.retain(|t| !up.contains(t));
        if (&v, &a) != (&self.sent.0, &self.sent.1) { self.client.render(v.clone(), a.clone()); self.sent = (v, a); }
        let mut pages: Vec<usize> = l.pages_in(self.scroll.y, self.scroll.y + self.view.height()).collect();
        if let Some((a, b)) = self.sel { pages.extend(a.page.min(b.page)..=a.page.max(b.page)); }
        for p in pages { if l.asked.insert(p) { self.client.page(&l.doc, p); } }
        // memory: oldest pictures go first
        let mut sum: usize = l.tex.values().map(|t| t.bytes).sum();
        if sum > BUDGET { let mut k: Vec<_> = l.tex.iter().filter(|(k, _)| !lo.contains(k) && !hi.contains(k)).map(|(k, x)| (x.used, *k, x.bytes)).collect(); k.sort_by_key(|k| k.0); for (_, k, b) in k { if sum <= BUDGET { break; } l.tex.remove(&k); sum -= b; } }
    }
    fn input(&mut self, ui: &Ui, resp: &Response, sync: bool, now: f64, out: &mut Vec<DocAction>) {
        let ctx = ui.ctx(); let ptr = ctx.input(|i| i.pointer.latest_pos()); let over = resp.contains_pointer() && ptr.is_some_and(|p| self.view.contains(p));
        if over {
            // Ctrl + wheel: 1.1 per notch; pinch (small steps): smooth
            let (f, d) = ctx.input_mut(|i| { let mut f = 1.0f32;
                for e in &i.raw.events { match e {
                    Event::MouseWheel { unit, delta, modifiers, .. } if modifiers.ctrl || modifiers.command => { let d = match unit { MouseWheelUnit::Point => delta.y, _ => delta.y * 100.0 }; if d != 0.0 { f *= if d.abs() >= 50.0 { if d > 0.0 { 1.1 } else { 1.0 / 1.1 } } else { (d * 0.01).exp() }; } }
                    Event::Zoom(z) => f *= z, _ => {} } }
                let d = if i.modifiers.ctrl || i.modifiers.command { Vec2::ZERO } else { i.smooth_scroll_delta() }; (f, d) });
            if f != 1.0 { self.zoom_at(f, ptr.unwrap()); }
            if d != Vec2::ZERO { self.anim = None; self.scroll -= d; }
        }
        let (down, shift, mid) = ctx.input(|i| (i.pointer.primary_pressed(), i.modifiers.shift, i.pointer.middle_down()));
        if over && ctx.input(|i| i.pointer.any_pressed()) { out.push(DocAction::Pressed); resp.request_focus(); }
        let link = ptr.filter(|_| over && (!self.dragging || resp.clicked())).and_then(|p| self.link_at(p));
        if over && down { let c = self.caret(ptr.unwrap()); self.sel = match (c, self.sel) { (Some(c), Some((a, _))) if shift => Some((a, c)), (Some(c), _) => Some((c, c)), _ => None }; self.dragging = c.is_some(); self.anim = None; }
        if self.dragging {
            if !ctx.input(|i| i.pointer.primary_down()) { self.dragging = false; }
            else if let Some(p) = ptr {
                // beyond the edge: scroll along
                let d = (p.y - self.view.bottom()).max(0.0) - (self.view.top() - p.y).max(0.0); if d != 0.0 { self.scroll.y += d.clamp(-120.0, 120.0) * 8.0 * ctx.input(|i| i.stable_dt).min(0.05); ctx.request_repaint(); }
                if let (Some(c), Some((a, _))) = (self.caret(p), self.sel) && resp.dragged() { self.sel = Some((a, c)); }
            }
        }
        if mid && resp.dragged_by(PointerButton::Middle) { self.scroll -= resp.drag_delta(); }
        if resp.clicked() && let Some(k) = &link { self.sel = None; match &k.1 {
            Target::Url(u) => out.push(DocAction::Url(u.clone())),
            Target::Page { page, y } => { let l = self.cur.as_ref().unwrap(); let to = vec2(self.scroll.x, l.tops[*page] + y.unwrap_or(0.0) * l.k()); self.scroll_to(to, None); }
        } }
        if let Some(p) = ptr.filter(|_| over) {
            if resp.triple_clicked() && !sync { if let Some(c) = self.caret(p) { let r = self.cur.as_ref().unwrap().info[&c.page].0.line_at(c.i); self.sel = Some((Caret { i: r.start, ..c }, Caret { i: r.end, ..c })); } }
            else if resp.double_clicked() && link.is_none() {
                self.sel = None; self.dragging = false;
                if sync { if let Some((i, x, y)) = self.on_page(p) { let hint = self.cur.as_ref().unwrap().info.get(&i).and_then(|t| t.0.hint_at(x, y)); out.push(DocAction::Sync { page: i as u32 + 1, x, y, hint }); } }
                else if let Some(c) = self.caret(p) { let r = self.cur.as_ref().unwrap().info[&c.page].0.word_at(c.i); if !r.is_empty() { self.sel = Some((Caret { i: r.start, ..c }, Caret { i: r.end, ..c })); } }
            }
            if resp.secondary_clicked() { out.push(DocAction::Context { pos: p, at: self.on_page(p).map(|(i, x, y)| (i as u32 + 1, x, y)) }); }
            if link.is_some() { ctx.set_cursor_icon(CursorIcon::PointingHand); } else if self.on_page(p).is_some() { ctx.set_cursor_icon(CursorIcon::Text); }
        }
        if resp.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
            let h = self.view.height(); let mut to = None; let y = self.anim.map_or(self.scroll, |a| a.1);
            ctx.input(|i| for e in &i.events { match e {
                Event::Copy => to = to.or(Some((Vec2::ZERO, true))),
                Event::Key { key, pressed: true, modifiers, .. } if !modifiers.ctrl && !modifiers.alt && !modifiers.command => { let d = match key {
                    Key::ArrowDown => vec2(0.0, 40.0), Key::ArrowUp => vec2(0.0, -40.0), Key::ArrowRight => vec2(40.0, 0.0), Key::ArrowLeft => vec2(-40.0, 0.0),
                    Key::PageDown => vec2(0.0, h * 0.875), Key::PageUp => vec2(0.0, -h * 0.875), Key::Space => vec2(0.0, if modifiers.shift { -h } else { h } * 0.875),
                    Key::Home => vec2(0.0, -1e9), Key::End => vec2(0.0, 1e9), _ => continue }; to = Some((y + d, false)); }
                Event::Key { key: Key::Home, pressed: true, .. } => to = Some((Vec2::ZERO, false)), Event::Key { key: Key::End, pressed: true, .. } => to = Some((vec2(y.x, 1e9), false)),
                _ => {} } });
            match to { Some((_, true)) => if let Some(s) = self.selected_text() { ctx.copy_text(s); }, Some((v, _)) => self.scroll_to(v, Some(now - 0.15)), None => {} }
        }
    }
    fn link_at(&self, p: Pos2) -> Option<(R, Target)> { let (i, x, y) = self.on_page(p)?; let l = self.cur.as_ref()?; l.info.get(&i)?.1.iter().rev().find(|k| k.r.contains(x, y)).map(|k| (k.r, k.to.clone())) }
    fn paint(&mut self, ui: &Ui, now: f64, resp: &Response) {
        let ctx = ui.ctx(); let t = th(ctx); let p = ui.painter().with_clip_rect(self.view.intersect(ui.clip_rect())); let (view, scroll, tick) = (self.view, self.scroll, self.tick);
        let ranges: Vec<_> = { let l = self.cur.as_ref().unwrap(); l.pages_in(scroll.y - 45.0, scroll.y + view.height() + 45.0).map(|i| (i, self.range(i))).collect() };
        let link = ctx.input(|i| i.pointer.latest_pos()).filter(|p| resp.contains_pointer() && view.contains(*p) && !self.dragging).and_then(|p| self.link_at(p).map(|k| (self.hit(p).unwrap().0, k)));
        let l = self.cur.as_mut().unwrap();
        // `mix(white, colour)`: the colour that paper gets when the mark is multiplied
        let paper = |c: Color32, a: f32| rc_ui::mix(c, Color32::WHITE, a);
        for (i, sel) in ranges {
            let r = l.rect(i, view, scroll); l.paint(&p, i, r, view, tick);
            let pc = p.with_clip_rect(r.intersect(p.clip_rect()));
            if let Some(h) = self.find.hits.get(&i) { for (n, h) in h.iter().enumerate() { let on = self.find.cur == Some((i, n)); for q in h { let q = l.to_screen(r, *q).expand2(vec2(1.0, 0.0));
                if on { pc.add(Shadow { offset: [0, 0], blur: 8, spread: 0, color: rgba(0xff9500, 0.7) }.as_shape(q, CornerRadius::same(2))); }
                l.tint(&pc, i, r, q, if on { paper(Color32::from_rgb(255, 149, 0), 0.6) } else { paper(Color32::from_rgb(255, 214, 10), 0.5) }); } } }
            if let Some(s) = sel && let Some((t, _)) = l.info.get(&i) { for q in t.rects(s.start..s.end.min(t.chars.len())) { l.tint(&pc, i, r, l.to_screen(r, q), paper(Color32::from_rgb(40, 140, 255), 0.42)); } }
            if let Some((n, k)) = &link && *n == i { pc.rect(l.to_screen(r, k.0), 2, rgba(0x0a84ff, 0.18), Stroke::new(1.0, rgba(0x0a84ff, 0.45)), StrokeKind::Outside); }
            if let Some((n, y, t0)) = self.mark && n == i {
                let a = (now - t0) / 1.9; if a >= 1.0 { self.mark = None; } else {
                    let o = if a < 0.6 { 1.0 } else { 1.0 - (a as f32 - 0.6) / 0.4 }; let m = Rect::from_min_size(pos2(r.left(), r.top() + y * l.k() - 14.0), vec2(r.width(), 26.0));
                    pc.rect_filled(m, 0, alpha(t.acc, 0.22 * o)); pc.rect_filled(Rect::from_min_size(m.min, vec2(4.0, 26.0)), 0, alpha(t.acc, o));
                    if a < 0.6 { ctx.request_repaint_after(Duration::from_secs_f64((0.6 - a) * 1.9)); } else { ctx.request_repaint(); } } }
        }
        self.peek = None;
        match link {
            Some((_, (_, Target::Url(u)))) => { resp.clone().on_hover_text(u); }
            // an internal link shows its target after a moment, if it is not on the screen anyway
            Some((i, (k, Target::Page { page, y }))) if !ctx.input(|i| i.pointer.any_down()) => {
                let since = match self.hover { Some((r, t)) if r == k => t, _ => { self.hover = Some((k, now)); now } };
                let (at, src) = (l.rect(page, view, scroll), l.to_screen(l.rect(i, view, scroll), k)); let y = y.unwrap_or(0.0) * l.k(); let seen = (at.top() + y + 20.0 > view.top()) && (at.top() + y + 60.0 < view.bottom());
                if !seen && now - since < 0.45 { ctx.request_repaint_after(Duration::from_secs_f64(0.46 - (now - since))); }
                else if !seen {
                    let size = vec2(at.width().min(view.width() - 24.0), 150.0f32.min(view.height() / 3.0)); let below = src.bottom() + 8.0 + size.y < view.bottom();
                    let card = Rect::from_min_size(pos2(view.center().x - size.x / 2.0, if below { src.bottom() + 8.0 } else { src.top() - 8.0 - size.y }), size);
                    let place = Rect::from_min_size(pos2(card.center().x - at.width() / 2.0, card.top() + 12.0 - y), at.size());
                    let p = ctx.layer_painter(LayerId::new(Order::Tooltip, resp.id.with("peek"))); p.add(t.shadow((6, 24, Color32::from_black_alpha(90))).as_shape(card, CornerRadius::same(8))); p.rect_filled(card, 8, Color32::WHITE);
                    l.paint(&p.with_clip_rect(card.shrink(2.0)), page, place, card, tick); p.rect_stroke(card, 8, Stroke::new(1.0, t.line), StrokeKind::Outside);
                    self.peek = Some((page, card, place)); ctx.request_repaint_after(Duration::from_millis(250));
                }
            }
            _ => self.hover = None,
        }
    }
    fn scrollbars(&mut self, ui: &Ui, rect: Rect, bars: [bool; 2], id: Id) {
        let l = self.cur.as_ref().unwrap(); let (size, max) = (l.size, l.max_scroll(self.view.size())); let t = th(ui.ctx());
        for a in 0..2 { if bars[1 - a] && max[a] > 0.0 {                 // a = 0: horizontal
            let track = if a == 1 { Rect::from_min_max(pos2(self.view.right(), rect.top()), pos2(rect.right(), self.view.bottom())) } else { Rect::from_min_max(pos2(rect.left(), self.view.bottom()), pos2(self.view.right(), rect.bottom())) };
            let len = track.size()[a]; let th_ = (len * self.view.size()[a] / size[a]).max(24.0); let at = (len - th_) * self.scroll[a] / max[a];
            let r = ui.interact(track, id.with(("bar", a)), Sense::click_and_drag());
            let mut thumb = track; thumb.min[a] = track.min[a] + at; thumb.max[a] = thumb.min[a] + th_;
            if r.dragged() { self.scroll[a] = (self.scroll[a] + r.drag_delta()[a] * max[a] / (len - th_).max(1.0)).clamp(0.0, max[a]); self.anim = None; }
            else if r.clicked() && let Some(p) = r.interact_pointer_pos() && !thumb.contains(p) { let d = self.view.size()[a] * 0.875; self.scroll[a] = (self.scroll[a] + if p[a] < thumb.min[a] { -d } else { d }).clamp(0.0, max[a]); self.anim = None; }
            let hot = r.dragged() || r.hovered(); let mut v = thumb.shrink2(if a == 1 { vec2(3.0, 0.0) } else { vec2(0.0, 3.0) }); v.min[a] += 3.0; v.max[a] -= 3.0;
            ui.painter().rect_filled(v, 3, alpha(t.mut_(), if hot { 0.6 } else { 0.35 }));
        } }
    }
}
