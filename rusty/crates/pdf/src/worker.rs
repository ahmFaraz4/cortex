//! The PDFium thread: a queue with priorities. Rendering orders are a *wanted list* that each view replaces as a whole
//! while scrolling or zooming, so outdated tiles are never drawn; a page that is just being drawn stops within a few ms.
use crate::{ffi::{self, Api, Pause, Ptr, RectF, SizeF}, text::{self, Ch, Folded, PageText, R}};
use ecolor::Color32;
use parking_lot::{Condvar, Mutex};
use rc_core::Waker;
use std::{collections::{HashMap, VecDeque}, ops::Range, path::PathBuf, sync::{atomic::{AtomicU64, Ordering}, mpsc, Arc, LazyLock}, time::{Instant, SystemTime}};

#[derive(Clone, Debug)]
pub enum Source { Path(PathBuf), /// e.g. `rc_tex::PdfReady::data`
    Bytes(Arc<Vec<u8>>) }
#[derive(Clone, Debug, PartialEq)]
pub enum OpenError { /// the file could not be read
    Io(String), /// not a PDF or damaged
    Broken, /// no end mark yet: TeX is still writing it (only with `strict`)
    Incomplete, Encrypted, /// pdfium.dll is missing or unusable
    Library(String) }
impl std::fmt::Display for OpenError { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { match self {
    OpenError::Io(e) => write!(f, "could not be read: {e}"), OpenError::Broken => f.write_str("is not a PDF or is damaged"), OpenError::Incomplete => f.write_str("is still being written"),
    OpenError::Encrypted => f.write_str("is protected by a password"), OpenError::Library(e) => write!(f, "the PDF library could not be loaded ({e})") } } }

/// An open document. Cheap to clone; the last clone closes it in the worker. The file itself is not kept open.
#[derive(Clone)]
pub struct Doc(Arc<DocInner>);
struct DocInner { id: u64, sizes: Vec<[f32; 2]> }
impl Doc {
    pub fn id(&self) -> u64 { self.0.id }
    /// Width and height of every page in points, rotation applied.
    pub fn sizes(&self) -> &[[f32; 2]] { &self.0.sizes }
    pub fn len(&self) -> usize { self.0.sizes.len() }
    pub fn is_empty(&self) -> bool { self.0.sizes.is_empty() }
}
impl Drop for DocInner { fn drop(&mut self) { push(Prio::Now, 0, Job::Close(self.id)); } }
impl std::fmt::Debug for Doc { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Doc({}, {} pages)", self.0.id, self.len()) } }

/// A piece of a page: the page is `size` pixels large in total, the piece starts at `at` and is `dim` pixels large.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tile { pub doc: u64, pub page: u32, pub size: [u32; 2], pub at: [u32; 2], pub dim: [u32; 2] }
/// Opaque RGBA pixels, ready for `egui::ColorImage::new(size, pixels)`.
pub struct Image { pub size: [usize; 2], pub pixels: Vec<Color32> }
impl std::fmt::Debug for Image { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Image({:?})", self.size) } }
#[derive(Clone, Debug, PartialEq)]
pub enum Target { /// page (0-based) and the height of the target on it in points, if given
    Page { page: usize, y: Option<f32> }, Url(String) }
#[derive(Clone, Debug, PartialEq)]
pub struct Link { pub r: R, pub to: Target }
#[derive(Debug)]
pub struct Opened { pub token: u64, pub result: Result<Doc, OpenError>, /// time stamp of the file when it was read
    pub mtime: Option<SystemTime> }
#[derive(Debug)]
pub enum Event {
    Opened(Opened),
    Tile(Tile, Image),
    /// Text and links of one page.
    Page { doc: u64, page: usize, text: Arc<PageText>, links: Arc<Vec<Link>> },
    /// Hits of one page (one list of rectangles per hit; more than one if it crosses a line end). Pages come in
    /// order from the start page and wrap around; `done` with the last one. Pages without hits are only sent if `done`.
    Hits { doc: u64, token: u64, page: usize, hits: Vec<Vec<R>>, done: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Prio { Now, Page, Search }
enum Job { Open { token: u64, bytes: Arc<Vec<u8>>, mtime: Option<SystemTime>, strict: bool }, Close(u64), Page { doc: u64, page: usize }, Search(Search), Once { page: usize, width: u32, bytes: Arc<Vec<u8>>, tx: mpsc::Sender<Result<Image, OpenError>> } }
struct Search { doc: u64, token: u64, q: Vec<char>, start: usize, done: usize }
#[derive(Default)]
struct Queue { jobs: VecDeque<(Prio, u64, Job)>, wanted: HashMap<u64, Wanted>, out: HashMap<u64, (mpsc::Sender<Event>, Waker)>, /// token of the running search per client
    searching: HashMap<u64, u64> }
#[derive(Default)]
struct Wanted { /// counts the replacements
    gen_: u64, visible: Vec<Tile>, ahead: Vec<Tile> }
struct Shared { q: Mutex<Queue>, cv: Condvar }
static NEXT: AtomicU64 = AtomicU64::new(1);
fn next_id() -> u64 { NEXT.fetch_add(1, Ordering::Relaxed) }
static SHARED: LazyLock<Arc<Shared>> = LazyLock::new(|| {
    let s = Arc::new(Shared { q: Default::default(), cv: Condvar::new() }); let t = s.clone();
    std::thread::Builder::new().name("pdfium".into()).spawn(move || Worker { api: None, docs: HashMap::new(), s: t }.run()).expect("thread");
    s
});
fn push(p: Prio, client: u64, j: Job) { SHARED.q.lock().jobs.push_back((p, client, j)); SHARED.cv.notify_one(); }

/// One view's connection to the worker.
pub struct Client { id: u64, rx: mpsc::Receiver<Event>, tx: mpsc::Sender<Event>, waker: Waker }
impl Drop for Client { fn drop(&mut self) { let mut q = SHARED.q.lock(); q.out.remove(&self.id); q.wanted.remove(&self.id); q.searching.remove(&self.id); q.jobs.retain(|j| j.1 != self.id || matches!(j.2, Job::Close(_))); } }
impl Client {
    pub fn new(waker: Waker) -> Client {
        let (tx, rx) = mpsc::channel(); let id = next_id();
        SHARED.q.lock().out.insert(id, (tx.clone(), waker.clone()));
        Client { id, rx, tx, waker }
    }
    /// Reads the whole file (on its own thread, so a slow disk does not stop the drawing) and opens it from memory, so
    /// the file is never locked. `strict` refuses a file without end mark, which TeX is still writing. Returns the token of the event.
    pub fn open(&self, src: Source, strict: bool) -> u64 {
        let (token, id) = (next_id(), self.id);
        match src {
            Source::Bytes(bytes) => push(Prio::Now, id, Job::Open { token, bytes, mtime: None, strict }),
            Source::Path(p) => { let (tx, waker) = (self.tx.clone(), self.waker.clone()); std::thread::spawn(move || {
                let mtime = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
                match rc_core::fsio::read(&p) { Ok(b) => push(Prio::Now, id, Job::Open { token, bytes: b.into(), mtime, strict }),
                    Err(e) => { let _ = tx.send(Event::Opened(Opened { token, result: Err(OpenError::Io(e.to_string())), mtime })); waker.wake(); } }
            }); }
        }
        token
    }
    /// Replaces the wanted list. `visible` comes first, then text and search, then `ahead` (neighbour pages).
    pub fn render(&self, visible: Vec<Tile>, ahead: Vec<Tile>) { { let mut q = SHARED.q.lock(); let w = q.wanted.entry(self.id).or_default(); *w = Wanted { gen_: w.gen_ + 1, visible, ahead }; } SHARED.cv.notify_one(); }
    /// Orders text and links of a page.
    pub fn page(&self, doc: &Doc, page: usize) { push(Prio::Page, self.id, Job::Page { doc: doc.id(), page }); }
    /// Searches all pages beginning with `start` (ignores case and accents); a running search of this client ends. Returns the token of the events.
    pub fn search(&self, doc: &Doc, query: &str, start: usize) -> u64 {
        let token = next_id(); self.stop_search();
        let q = text::fold(query.trim().chars()).text;
        SHARED.q.lock().searching.insert(self.id, token);
        push(Prio::Search, self.id, Job::Search(Search { doc: doc.id(), token, q, start, done: 0 })); token
    }
    pub fn stop_search(&self) { let id = self.id; let mut q = SHARED.q.lock(); q.searching.remove(&id); q.jobs.retain(|j| j.1 != id || !matches!(j.2, Job::Search(_))); }
    pub fn poll(&self) -> Vec<Event> { self.rx.try_iter().collect() }
}
/// Draws one page (0-based), `width` pixels wide, e.g. for a hover card or the figure dialog. Waits for the worker:
/// NEVER call it on the UI thread, use `rc_core::Jobs`.
pub fn render_page(src: Source, page: usize, width: u32) -> Result<Image, OpenError> {
    let bytes = match src { Source::Bytes(b) => b, Source::Path(p) => rc_core::fsio::read(&p).map_err(|e| OpenError::Io(e.to_string()))?.into() };
    let (tx, rx) = mpsc::channel(); push(Prio::Page, 0, Job::Once { page, width, bytes, tx });
    rx.recv().unwrap_or(Err(OpenError::Broken))
}

enum Work { Job(u64, Job), Render(u64, u64, Tile) }
struct Worker { api: Option<Api>, docs: HashMap<u64, Open>, s: Arc<Shared> }
struct Open { h: Ptr, sizes: Vec<[f32; 2]>, pages: VecDeque<(usize, Ptr)>, texts: HashMap<usize, Arc<PageText>>, folded: HashMap<usize, Arc<Folded>>, _bytes: Arc<Vec<u8>> }
/// Parsed pages kept per document (drawing another tile of the same page is much faster then).
const PAGES: usize = 6;
/// Page texts kept for searching again.
const TEXTS: usize = 400;

impl Worker {
    fn next(&self) -> Work {
        let mut q = self.s.q.lock();
        loop {
            // smallest (priority, position); visible tiles rank between Now and Page
            let best = q.jobs.iter().enumerate().min_by_key(|(i, j)| (j.0, *i)).map(|(i, j)| (j.0, i));
            if let Some((Prio::Now, i)) = best { let j = q.jobs.remove(i).unwrap(); return Work::Job(j.1, j.2); }
            if let Some((c, w)) = q.wanted.iter_mut().find(|w| !w.1.visible.is_empty()) { return Work::Render(*c, w.gen_, w.visible.remove(0)); }
            if let Some((_, i)) = best { let j = q.jobs.remove(i).unwrap(); return Work::Job(j.1, j.2); }
            if let Some((c, w)) = q.wanted.iter_mut().find(|w| !w.1.ahead.is_empty()) { return Work::Render(*c, w.gen_, w.ahead.remove(0)); }
            self.s.cv.wait(&mut q);
        }
    }
    fn send(&self, client: u64, e: Event) {
        let out = self.s.q.lock().out.get(&client).cloned();           // not locked while sending: a dropped `Doc` locks again
        if let Some((tx, w)) = out { let _ = tx.send(e); w.wake(); }
    }
    fn run(mut self) {
        loop {
            let w = self.next();
            // a Rust panic in one order must not end the PDF view for good
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.work(w))).is_err() { eprintln!("rc-pdf: an order failed"); }
        }
    }
    fn work(&mut self, w: Work) { match w {
        Work::Render(c, gen_, t) => {
            let Some(o) = self.docs.get_mut(&t.doc) else { return };
            // stop if a newer list no longer wants this tile, or wants it only later than others
            let im = o.render(self.api.as_ref().unwrap(), &t, || { let q = SHARED.q.lock(); q.wanted.get(&c).is_none_or(|w| w.gen_ != gen_ && !w.visible.contains(&t) && !(w.visible.is_empty() && w.ahead.contains(&t))) });
            if let Some(im) = im {
                if let Some(w) = self.s.q.lock().wanted.get_mut(&c) { w.visible.retain(|v| *v != t); w.ahead.retain(|v| *v != t); }
                self.send(c, Event::Tile(t, im));
            }
        }
        Work::Job(c, Job::Open { token, bytes, mtime, strict }) => { let result = self.open(bytes, strict); self.send(c, Event::Opened(Opened { token, result, mtime })); }
        Work::Job(_, Job::Close(d)) => { if let Some(o) = self.docs.remove(&d) { o.close(self.api.as_ref().unwrap()); } }
        Work::Job(c, Job::Page { doc, page }) => if let Some(o) = self.docs.get_mut(&doc) { let api = self.api.as_ref().unwrap(); let text = o.text(api, page); let links = Arc::new(o.links(api, page)); self.send(c, Event::Page { doc, page, text, links }); }
        Work::Job(c, Job::Search(mut s)) => { let Some(o) = self.docs.get_mut(&s.doc) else { return }; let api = self.api.as_ref().unwrap();
            let n = o.sizes.len().max(1); let page = (s.start + s.done) % n; s.done += 1; let done = s.done >= n;
            let hits: Vec<Vec<R>> = { let f = o.fold(api, page); let r: Vec<Range<usize>> = text::find_all(&f, &s.q); if r.is_empty() { vec![] } else { let t = o.text(api, page); r.into_iter().map(|r| t.rects(r)).collect() } };
            if done || !hits.is_empty() { self.send(c, Event::Hits { doc: s.doc, token: s.token, page, hits, done }); }
            // one page per turn, so that drawing always goes first; dropped if the client has started another search
            if !done { let mut q = self.s.q.lock(); if q.searching.get(&c) == Some(&s.token) { q.jobs.push_back((Prio::Search, c, Job::Search(s))); } } }
        Work::Job(_, Job::Once { page, width, bytes, tx }) => { let r = self.open(bytes, false).and_then(|d| {
                let [w, h] = *d.sizes().get(page).ok_or(OpenError::Broken)?; let size = [width.max(1), (width as f32 * h / w).round().max(1.0) as u32];
                self.docs.get_mut(&d.id()).unwrap().render(self.api.as_ref().unwrap(), &Tile { doc: d.id(), page: page as u32, size, at: [0, 0], dim: size }, || false).ok_or(OpenError::Broken) });
            let _ = tx.send(r); }
    } }
    fn open(&mut self, bytes: Arc<Vec<u8>>, strict: bool) -> Result<Doc, OpenError> {
        if self.api.is_none() { self.api = Some(ffi::load().map_err(OpenError::Library)?); }
        let api = self.api.as_ref().unwrap();
        let has = |hay: &[u8], n: &[u8]| hay.windows(n.len()).any(|w| w == n);
        if !has(&bytes[..bytes.len().min(1024)], b"%PDF-") { return Err(if strict { OpenError::Incomplete } else { OpenError::Broken }); }
        // PDFium repairs a half-written file and would show only its first pages
        if strict && !has(&bytes[bytes.len().saturating_sub(2048)..], b"%%EOF") { return Err(OpenError::Incomplete); }
        unsafe {
            let h = (api.FPDF_LoadMemDocument64)(bytes.as_ptr().cast(), bytes.len(), std::ptr::null());
            if h.is_null() { let e = (api.FPDF_GetLastError)(); return Err(if e == ffi::ERR_PASSWORD || e == ffi::ERR_SECURITY { OpenError::Encrypted } else { OpenError::Broken }); }
            let sizes: Vec<[f32; 2]> = (0..(api.FPDF_GetPageCount)(h)).map(|i| { let mut s = SizeF::default(); let ok = (api.FPDF_GetPageSizeByIndexF)(h, i, &mut s) != 0 && s.width >= 1.0 && s.height >= 1.0; if ok { [s.width, s.height] } else { [595.0, 842.0] } }).collect();
            if sizes.is_empty() { (api.FPDF_CloseDocument)(h); return Err(OpenError::Broken); }
            let id = next_id();
            self.docs.insert(id, Open { h, sizes: sizes.clone(), pages: VecDeque::new(), texts: HashMap::new(), folded: HashMap::new(), _bytes: bytes });
            Ok(Doc(Arc::new(DocInner { id, sizes })))
        }
    }
}
impl Open {
    fn close(self, api: &Api) { unsafe { for (_, p) in &self.pages { (api.FPDF_ClosePage)(*p); } (api.FPDF_CloseDocument)(self.h); } }
    fn page(&mut self, api: &Api, i: usize) -> Option<Ptr> {
        if let Some(k) = self.pages.iter().position(|p| p.0 == i) { let p = self.pages.remove(k).unwrap(); self.pages.push_back(p); return Some(p.1); }
        let p = unsafe { (api.FPDF_LoadPage)(self.h, i as i32) }; if p.is_null() { return None; }
        if self.pages.len() >= PAGES { let (_, old) = self.pages.pop_front().unwrap(); unsafe { (api.FPDF_ClosePage)(old) }; }
        self.pages.push_back((i, p)); Some(p)
    }
    fn render(&mut self, api: &Api, t: &Tile, mut outdated: impl FnMut() -> bool) -> Option<Image> {
        struct Slice { until: Instant }
        unsafe extern "C" fn need(p: *mut Pause) -> i32 { unsafe { (Instant::now() >= (*((*p).user as *const Slice)).until) as i32 } }
        // PDFium places a glyph that is cut by the left edge a little differently: draw some more on the left and cut it off,
        // otherwise letters would break where two tiles meet
        let m = t.at[0].min(96); let at = [t.at[0] - m, t.at[1]];
        let (w, h) = ((t.dim[0] + m) as usize, t.dim[1] as usize); if t.dim[0] == 0 || h == 0 || w * h > 1 << 26 { return None; }
        // a page that PDFium cannot parse stays white, like in other viewers
        let mut pixels = vec![Color32::WHITE; w * h]; let page = self.page(api, t.page as usize);
        if let Some(page) = page { unsafe {
            let bm = (api.FPDFBitmap_CreateEx)(w as i32, h as i32, ffi::FORMAT_BGRA, pixels.as_mut_ptr().cast(), w as i32 * 4); if bm.is_null() { return None; }
            let slice = || Slice { until: Instant::now() + std::time::Duration::from_millis(6) }; let mut s = slice();
            let mut pause = Pause { version: 1, need_to_pause: need, user: (&raw mut s).cast() };
            let mut st = (api.FPDF_RenderPageBitmap_Start)(bm, page, -(at[0] as i32), -(at[1] as i32), t.size[0] as i32, t.size[1] as i32, 0, ffi::FLAG_ANNOT | ffi::FLAG_RGBA, &mut pause);
            let mut stop = false;
            while st == ffi::RENDER_TOBECONTINUED { if outdated() { stop = true; break; } (&raw mut s).write(slice()); st = (api.FPDF_RenderPage_Continue)(page, &mut pause); }
            (api.FPDF_RenderPage_Close)(page); (api.FPDFBitmap_Destroy)(bm);
            if stop { return None; }
        } }
        if m > 0 { let (m, k) = (m as usize, t.dim[0] as usize); for y in 0..h { pixels.copy_within(y * w + m..(y + 1) * w, y * k); } pixels.truncate(k * h); }
        Some(Image { size: [t.dim[0] as usize, h], pixels })
    }
    /// Page space (origin bottom left, not rotated) → our coordinates.
    fn to_view(&mut self, api: &Api, i: usize) -> Option<(Ptr, impl Fn(f64, f64) -> [f32; 2] + use<>)> {
        const N: i32 = 1 << 20;
        let p = self.page(api, i)?; let [w, h] = self.sizes[i];
        let at = |x, y| { let (mut a, mut b) = (0.0, 0.0); unsafe { (api.FPDF_DeviceToPage)(p, 0, 0, N, N, 0, x, y, &mut a, &mut b) }; (a, b) };
        let (o, ex, ey) = (at(0, 0), at(N, 0), at(0, N)); let (a, b, c, d) = (ex.0 - o.0, ey.0 - o.0, ex.1 - o.1, ey.1 - o.1); let det = a * d - b * c;
        let det = if det.abs() < 1e-9 { 1.0 } else { det };
        Some((p, move |x: f64, y: f64| { let (x, y) = (x - o.0, y - o.1); [((d * x - b * y) / det) as f32 * w, ((a * y - c * x) / det) as f32 * h] }))
    }
    fn text(&mut self, api: &Api, i: usize) -> Arc<PageText> {
        if let Some(t) = self.texts.get(&i) { return t.clone(); }
        let mut v: Vec<Ch> = vec![];
        if i < self.sizes.len() && let Some((p, f)) = self.to_view(api, i) { unsafe {
            let tp = (api.FPDFText_LoadPage)(p);
            if !tp.is_null() {
                let n = (api.FPDFText_CountChars)(tp).max(0); v.reserve(n as usize);
                for k in 0..n {
                    let u = (api.FPDFText_GetUnicode)(tp, k); if u == 0 || u == 13 { continue; }
                    // PDFium gives UTF-16 units: put pairs together
                    let c = match u { 0xDC00..=0xDFFF => continue, 0xD800..=0xDBFF => { let lo = (api.FPDFText_GetUnicode)(tp, k + 1); char::from_u32(0x10000 + ((u - 0xD800) << 10) + lo.wrapping_sub(0xDC00).min(0x3FF)).unwrap_or('\u{fffd}') } u => char::from_u32(u).unwrap_or('\u{fffd}') };
                    let mut b = RectF::default(); let mut r = R::default();
                    if c != '\n' && (api.FPDFText_GetLooseCharBox)(tp, k, &mut b) != 0 { let (q, s) = (f(b.left as f64, b.top as f64), f(b.right as f64, b.bottom as f64)); r = R { x0: q[0].min(s[0]), y0: q[1].min(s[1]), x1: q[0].max(s[0]), y1: q[1].max(s[1]) }; }
                    v.push(Ch { c, r });
                }
                (api.FPDFText_ClosePage)(tp);
            }
        } }
        let t = Arc::new(PageText::build(v)); if self.texts.len() >= TEXTS { self.texts.clear(); } self.texts.insert(i, t.clone()); t
    }
    fn fold(&mut self, api: &Api, i: usize) -> Arc<Folded> {
        if let Some(f) = self.folded.get(&i) { return f.clone(); }
        let t = self.text(api, i); let f = Arc::new(text::fold(t.chars.iter().map(|c| c.c))); self.folded.insert(i, f.clone()); f
    }
    fn dest(&mut self, api: &Api, d: Ptr) -> Option<Target> {
        let page = unsafe { (api.FPDFDest_GetDestPageIndex)(self.h, d) }; if page < 0 || page as usize >= self.sizes.len() { return None; }
        let (mut hx, mut hy, mut hz, mut x, mut y, mut z) = (0, 0, 0, 0.0f32, 0.0f32, 0.0f32);
        let ok = unsafe { (api.FPDFDest_GetLocationInPage)(d, &mut hx, &mut hy, &mut hz, &mut x, &mut y, &mut z) } != 0;
        let y = if ok && hy != 0 { self.to_view(api, page as usize).map(|(_, f)| f(if hx != 0 { x as f64 } else { 0.0 }, y as f64)[1]) } else { None };
        Some(Target::Page { page: page as usize, y })
    }
    fn links(&mut self, api: &Api, i: usize) -> Vec<Link> {
        let mut v = vec![]; if i >= self.sizes.len() { return v; }
        let Some((p, f)) = self.to_view(api, i) else { return v };
        let (mut pos, mut l) = (0, std::ptr::null_mut()); let mut raw = vec![];
        unsafe { while (api.FPDFLink_Enumerate)(p, &mut pos, &mut l) != 0 {
            let mut b = RectF::default(); if (api.FPDFLink_GetAnnotRect)(l, &mut b) == 0 { continue; }
            let (q, s) = (f(b.left as f64, b.top as f64), f(b.right as f64, b.bottom as f64)); let r = R { x0: q[0].min(s[0]), y0: q[1].min(s[1]), x1: q[0].max(s[0]), y1: q[1].max(s[1]) };
            let mut d = (api.FPDFLink_GetDest)(self.h, l); let a = (api.FPDFLink_GetAction)(l);
            if d.is_null() && !a.is_null() && (api.FPDFAction_GetType)(a) == 1 { d = (api.FPDFAction_GetDest)(self.h, a); }
            if d.is_null() && !a.is_null() && (api.FPDFAction_GetType)(a) == 3 {
                let n = (api.FPDFAction_GetURIPath)(self.h, a, std::ptr::null_mut(), 0) as usize; let mut buf = vec![0u8; n];
                (api.FPDFAction_GetURIPath)(self.h, a, buf.as_mut_ptr().cast(), n as _); while buf.last() == Some(&0) { buf.pop(); }
                v.push(Link { r, to: Target::Url(String::from_utf8_lossy(&buf).into_owned()) }); continue;
            }
            if !d.is_null() { raw.push((r, d)); }
        } }
        // looking up a target may load its page and drop this one from the cache, so only after the loop
        for (r, d) in raw { if let Some(to) = self.dest(api, d) { v.push(Link { r, to }); } }
        v
    }
}
