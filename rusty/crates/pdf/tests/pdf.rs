//! PDFium against small PDFs made with pdflatex (`testdata/*.tex`). Coordinates are compared with `synctex view`.
use rc_core::Waker;
use rc_pdf::*;
use std::{path::PathBuf, sync::Arc, time::{Duration, Instant}};

fn data(n: &str) -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata").join(n) }
/// Newer versions of cargo put the test program elsewhere, so the library is not next to it.
fn client() -> Client {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| if std::env::var_os("RUSTYCORTEX_PDFIUM").is_none() { unsafe { std::env::set_var("RUSTYCORTEX_PDFIUM", PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug").join(LIB_NAME)); } });
    Client::new(Waker::none())
}
/// Waits for the first event that `f` accepts.
fn wait<T>(c: &Client, mut f: impl FnMut(Event) -> Option<T>) -> T {
    let t = Instant::now();
    loop { for e in c.poll() { if let Some(r) = f(e) { return r; } } assert!(t.elapsed() < Duration::from_secs(20), "timeout"); std::thread::sleep(Duration::from_millis(1)); }
}
fn open_src(c: &Client, s: Source, strict: bool) -> Result<Doc, OpenError> { let tok = c.open(s, strict); wait(c, |e| match e { Event::Opened(o) if o.token == tok => Some(o.result), _ => None }) }
fn open(c: &Client, n: &str) -> Doc { open_src(c, Source::Path(data(n)), true).unwrap() }
fn page(c: &Client, d: &Doc, p: usize) -> (Arc<PageText>, Arc<Vec<Link>>) { c.page(d, p); wait(c, |e| match e { Event::Page { page, text, links, .. } if page == p => Some((text, links)), _ => None }) }
type Hits = Vec<(usize, Vec<Vec<R>>)>;
fn search(c: &Client, d: &Doc, q: &str, start: usize) -> Hits { let tok = c.search(d, q, start); let mut v = vec![]; wait(c, |e| match e { Event::Hits { token, page, hits, done, .. } if token == tok => { if !hits.is_empty() { v.push((page, hits)); } done.then_some(()) } _ => None }); v }
fn lines_of(t: &PageText, s: &str) -> Vec<R> { t.lines.iter().filter(|l| t.text(l.range.clone()).contains(s)).map(|l| l.r).collect() }

#[test]
fn text_order_umlauts_ligatures() {
    let c = client(); let d = open(&c, "doc.pdf"); assert_eq!(d.len(), 3); assert!((d.sizes()[0][0] - 595.28).abs() < 0.1);
    let (t, _) = page(&c, &d, 0); let all = t.text(0..t.chars.len());
    assert!(all.contains("The office found an efficient flow of difficult figures. Größe, Übermaß and naïve café."), "{all}");
    assert!(all.find("Contents").unwrap() < all.find("The office").unwrap() && all.find("The office").unwrap() < all.find("representation").unwrap());
    let (t, _) = page(&c, &d, 1); assert!(t.text(0..t.chars.len()).contains("Alpha 1.0 2.0"), "{}", t.text(0..t.chars.len()));
}
#[test]
fn coordinates_match_synctex() {
    // synctex view -i 12:1:doc.tex -o doc.pdf → Page:1 h:85.04 v:230.22 (baseline, big points from the top left)
    let c = client(); let d = open(&c, "doc.pdf"); let (t, _) = page(&c, &d, 0);
    let l = lines_of(&t, "The office")[0]; assert!((l.x0 - 85.04).abs() < 1.5, "{l:?}"); assert!(l.y0 < 230.2 - 5.0 && l.y1 > 230.2 && l.y1 < 230.2 + 5.0, "{l:?}");
    // …:11:… v:203.74 (section title; the first match is the table of contents)
    let l = lines_of(&t, "First section")[1]; assert!(l.y0 < 203.7 && l.y1 > 203.7, "{l:?}");
}
#[test]
fn rotated_page_with_crop_box() {
    let c = client(); let d = open(&c, "rotated.pdf");
    // crop box 495 × 642, turned by 90°: 642 wide, 495 high
    assert_eq!(d.sizes()[0].map(|v| v.round()), [642.0, 495.0]);
    let (t, _) = page(&c, &d, 0);
    let r = t.chars.iter().find(|c| c.c == 'R').unwrap().r; let e = t.chars.iter().find(|c| c.c == 'S').unwrap().r;
    for r in [r, e] { assert!(r.x0 > 0.0 && r.x1 < 642.0 && r.y0 > 0.0 && r.y1 < 495.0, "{r:?}"); }
    // turned clockwise: the second line is 3 cm + 1 line further left, both start at the same height
    assert!((r.x0 - e.x0 - 97.0).abs() < 1.0 && (e.y0 - r.y0).abs() < 0.1, "{r:?} {e:?}");
    // the drawing agrees with the boxes: ink inside the box of "R", none next to the text
    let im = render_page(Source::Path(data("rotated.pdf")), 0, 1284).unwrap(); assert_eq!(im.size, [1284, 990]);
    let dark = |r: R| { let mut n = 0; for y in (r.y0 * 2.0) as usize..(r.y1 * 2.0) as usize { for x in (r.x0 * 2.0) as usize..(r.x1 * 2.0) as usize { n += (im.pixels[y * im.size[0] + x].r() < 128) as usize; } } n };
    assert!(dark(r) > 10); assert_eq!(dark(R { x0: r.x0 + 40.0, x1: r.x1 + 40.0, ..r }), 0);
}
#[test]
fn links() {
    let c = client(); let d = open(&c, "doc.pdf"); let (t, l) = page(&c, &d, 0);
    let web: Vec<_> = l.iter().filter(|l| l.to == Target::Url("https://example.org/a?b=1".into())).collect(); assert_eq!(web.len(), 1);
    let r = web[0].r; let y = (r.y0 + r.y1) / 2.0; assert_eq!(t.text(t.caret_at(r.x0 + 1.5, y).unwrap()..t.caret_at(r.x1 - 1.5, y).unwrap()), "the web page");
    // reference to the last section: page 3, near its top
    assert!(l.iter().any(|l| matches!(l.to, Target::Page { page: 2, y: Some(y) } if y > 40.0 && y < 100.0)), "{l:?}");
    let (_, l) = page(&c, &d, 2); assert!(l.iter().any(|l| l.to == Target::Url("mailto:nobody@example.org".into())));
}
#[test]
fn search_ignores_case_accents_hyphens() {
    let c = client(); let d = open(&c, "doc.pdf"); let n = |q: &str| search(&c, &d, q, 0).iter().map(|h| h.1.len()).sum::<usize>();
    assert_eq!((n("efficient flow"), n("GRÖßE"), n("große"), n("ubermaß"), n("cafe"), n("representation")), (1, 1, 1, 1, 1, 1));
    assert!(search(&c, &d, "extraordinarily complicated representation of misunderstandings", 0)[0].1[0].len() >= 3);
    // starts at the given page and wraps around
    assert_eq!(search(&c, &d, "section", 2).iter().map(|h| h.0).collect::<Vec<_>>(), [2, 0]);
    assert!(search(&c, &d, "not in this file", 1).is_empty()); assert!(search(&c, &d, "", 0).is_empty());
}
#[test]
fn word_hint() {
    let c = client(); let d = open(&c, "doc.pdf"); let (t, _) = page(&c, &d, 0);
    let i = t.chars.windows(3).enumerate().filter(|(_, w)| w[0].c == 'd' && w[1].c == 'i' && matches!(w[2].c, 'f' | '\u{fb03}')).map(|x| x.0).next().unwrap();
    let r = t.chars[i + 1].r; let h = t.hint_at((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0).unwrap();
    assert_eq!((h.word.as_str(), h.before.join(" "), h.after.join(" ")), ("difficult", "an efficient flow of".into(), "figures Größe Übermaß and".into()));
    assert!(t.hint_at(20.0, 20.0).is_none());
}
#[test]
fn bad_files() {
    let c = client(); let b = std::fs::read(data("doc.pdf")).unwrap();
    assert!(matches!(open_src(&c, Source::Path(data("none.pdf")), true), Err(OpenError::Io(_))));
    assert_eq!(open_src(&c, Source::Bytes(Arc::new(b"hello".to_vec())), false).unwrap_err(), OpenError::Broken);
    assert_eq!(open_src(&c, Source::Bytes(Arc::new(vec![])), true).unwrap_err(), OpenError::Incomplete);
    assert_eq!(open_src(&c, Source::Bytes(Arc::new(b[..b.len() / 2].to_vec())), true).unwrap_err(), OpenError::Incomplete);
    assert_eq!(open_src(&c, Source::Path(data("encrypted.pdf")), true).unwrap_err(), OpenError::Encrypted);
    // damaged in the middle: opening may fail or work, nothing crashes
    let mut x = b.clone(); for i in (2000..x.len() - 100).step_by(97) { x[i] ^= 0x5a; }
    if let Ok(d) = open_src(&c, Source::Bytes(Arc::new(x)), true) { for p in 0..d.len() { page(&c, &d, p); c.render(vec![Tile { doc: d.id(), page: p as u32, size: [300, 400], at: [0, 0], dim: [300, 400] }], vec![]); wait(&c, |e| matches!(e, Event::Tile(..)).then_some(())); } }
}
#[test]
fn tiles_join_without_seams_and_old_orders_are_skipped() {
    let c = client(); let d = open(&c, "doc.pdf"); let id = d.id();
    let get = |t: Tile| { c.render(vec![t], vec![]); wait(&c, |e| match e { Event::Tile(k, im) if k == t => Some(im), _ => None }) };
    let size = [1190, 1684]; let full = get(Tile { doc: id, page: 0, size, at: [0, 0], dim: size });
    let part = get(Tile { doc: id, page: 0, size, at: [200, 300], dim: [500, 400] });
    for y in 0..400 { for x in 0..500 { let (a, b) = (part.pixels[y * 500 + x], full.pixels[(y + 300) * 1190 + 200 + x]); assert!(a.r().abs_diff(b.r()) <= 8, "{x},{y}: {a:?} {b:?}"); } }
    assert!(full.pixels.iter().any(|p| p.r() < 60) && full.pixels.iter().all(|p| p.a() == 255));
    // 200 orders, only the last list counts
    for w in 0..200u32 { let s = [600 + w, 800 + w]; c.render(vec![Tile { doc: id, page: 0, size: s, at: [0, 0], dim: s }], vec![]); }
    let mut n = 0; wait(&c, |e| match e { Event::Tile(t, _) => { n += 1; (t.size[0] == 799).then_some(()) } _ => None }); assert!(n < 100, "{n} drawn");
}
#[test]
fn many_clients_and_dropped_documents() {
    let v: Vec<_> = (0..4).map(|_| std::thread::spawn(|| for _ in 0..5 { let c = client(); let d = open(&c, "doc.pdf"); c.search(&d, "section", 0); page(&c, &d, 1); c.open(Source::Path(data("doc.pdf")), true); })).collect();
    for t in v { t.join().unwrap(); }
}
