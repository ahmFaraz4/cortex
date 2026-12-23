//! Technology spike: 5,000-line editor with syntax colours, PDF with selectable text, pseudo-terminal.
//! `spike --auto <outdir> <pdf>` runs by itself, writes `spike.json` and `spike.png` and quits.
use alacritty_terminal::{event::{Event as TEvent, EventListener}, term::{test::TermSize, Config, Term}, vte::ansi};
use egui::{text::{LayoutJob, TextFormat}, *};
use std::{io::{Read, Write}, sync::{mpsc, Arc, Mutex}, time::Instant};

#[derive(Clone)]
struct Nop(mpsc::Sender<String>); // ConPTY asks for the cursor position at start and waits for the answer
impl EventListener for Nop { fn send_event(&self, e: TEvent) { if let TEvent::PtyWrite(s) = e { let _ = self.0.send(s); } } }

struct Pdf { tex: TextureHandle, size: [f32; 2], chars: Vec<(char, Rect)> }
struct App {
    lines: Vec<String>, cache: Vec<Option<Arc<Galley>>>, caret: (usize, usize), scroll: f32,
    pdf_rx: mpsc::Receiver<(ColorImage, [f32; 2], Vec<(char, Rect)>, f64)>, pdf: Option<Pdf>, pdf_ms: f64, sel: Option<(usize, usize)>,
    term: Arc<Mutex<Term<Nop>>>, tw: Arc<Mutex<Box<dyn Write + Send>>>, _child: Box<dyn portable_pty::Child + Send + Sync>, _m: Box<dyn portable_pty::MasterPty + Send>,
    auto: Option<std::path::PathBuf>, shot_rx: Option<mpsc::Receiver<Arc<ColorImage>>>, frame: usize, t0: Instant, key: Vec<f64>, wall: Vec<f64>, last: Instant, adapter: String, shot: bool, math: Option<TextureHandle>,
}
fn hi(l: &str, dark: bool) -> LayoutJob {
    let mut j = LayoutJob::default(); let f = FontId::monospace(13.5);
    let c = |h: u32| Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8);
    let base = if dark { c(0xdcdddf) } else { c(0x2a2c30) };
    let b = l.as_bytes(); let mut i = 0; let mut from = 0;
    let push = |j: &mut LayoutJob, s: &str, col| if !s.is_empty() { j.append(s, 0.0, TextFormat { font_id: f.clone(), color: col, ..Default::default() }) };
    while i < b.len() {
        match b[i] {
            b'\\' => { push(&mut j, &l[from..i], base); let s = i; i += 1; while i < b.len() && b[i].is_ascii_alphabetic() { i += 1 } push(&mut j, &l[s..i], c(0x7cb2ea)); from = i; }
            b'%' => { push(&mut j, &l[from..i], base); push(&mut j, &l[i..], c(0x6c7178)); from = b.len(); i = b.len(); }
            b'{' | b'}' | b'$' => { push(&mut j, &l[from..i], base); push(&mut j, &l[i..i + 1], c(0x56cfc9)); i += 1; from = i; }
            _ => i += 1,
        }
    }
    push(&mut j, &l[from..], base); j
}
impl App {
    fn new(cc: &eframe::CreationContext, auto: Option<std::path::PathBuf>, pdf: String, t0: Instant) -> Self {
        let lines: Vec<String> = (0..5000).map(|i| match i % 5 { 0 => format!("\\section{{Section {i}}}\\label{{sec:{i}}}"), 1 => "Some prose with $x^2 + y_{1}$ and \\cite{key} in it, long enough to look like a real line.".into(), 2 => "% a comment".into(), 3 => "\\begin{equation} a = \\frac{b}{c} \\end{equation}".into(), _ => String::new() }).collect();
        let (tx, pdf_rx) = mpsc::channel(); let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            use pdfium_render::prelude::*;
            let t = Instant::now(); let dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
            let p = Pdfium::new(Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&dir)).expect("pdfium library"));
            let d = p.load_pdf_from_file(&pdf, None).unwrap(); let pg = d.pages().get(0).unwrap();
            let (w, h) = (pg.width().value, pg.height().value);
            let bm = pg.render_with_config(&PdfRenderConfig::new().set_target_width(900)).unwrap();
            let img = ColorImage::from_rgba_unmultiplied([bm.width() as usize, bm.height() as usize], &bm.as_rgba_bytes());
            let chars = pg.text().unwrap().chars().iter().filter_map(|c| { let r = c.loose_bounds().ok()?; Some((c.unicode_char()?, Rect::from_min_max(pos2(r.left().value / w, 1.0 - r.top().value / h), pos2(r.right().value / w, 1.0 - r.bottom().value / h)))) }).collect();
            tx.send((img, [w, h], chars, t.elapsed().as_secs_f64() * 1e3)).unwrap(); ctx.request_repaint();
        });
        let sys = portable_pty::native_pty_system();
        let pair = sys.openpty(portable_pty::PtySize { rows: 20, cols: 60, pixel_width: 0, pixel_height: 0 }).unwrap();
        let cmd = portable_pty::CommandBuilder::new(if cfg!(windows) { "cmd.exe" } else { "/bin/bash" });
        let child = pair.slave.spawn_command(cmd).unwrap(); let mut r = pair.master.try_clone_reader().unwrap(); let tw = Arc::new(Mutex::new(pair.master.take_writer().unwrap())); let (atx, arx) = mpsc::channel::<String>(); let tw2 = tw.clone(); std::thread::spawn(move || while let Ok(s) = arx.recv() { let mut w = tw2.lock().unwrap(); let _ = w.write_all(s.as_bytes()); let _ = w.flush(); });
        let term = Arc::new(Mutex::new(Term::new(Config::default(), &TermSize::new(60, 20), Nop(atx))));
        let (t2, c2) = (term.clone(), cc.egui_ctx.clone());
        std::thread::spawn(move || { let mut p: ansi::Processor = ansi::Processor::new(); let mut b = [0u8; 8192]; while let Ok(n) = r.read(&mut b) { if n == 0 { break } p.advance(&mut *t2.lock().unwrap(), &b[..n]); c2.request_repaint(); } });
        let math = (|| { let n = ratex_parser::parser::parse(r"\int_0^1 \frac{x^2}{\sqrt{1+x}}\,dx = \sum_{k=1}^n \alpha_k").ok()?; let lb = ratex_layout::layout(&n, &Default::default()); let dl = ratex_layout::to_display_list(&lb); let png = ratex_render::render_to_png(&dl, &ratex_render::RenderOptions { font_size: 24.0, ..Default::default() }).ok()?; let im = image::load_from_memory(&png).ok()?.to_rgba8(); Some(cc.egui_ctx.load_texture("m", ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im), Default::default())) })();
        let adapter = cc.wgpu_render_state.as_ref().map(|r| format!("{:?}", r.adapter.get_info())).unwrap_or_default();
        Self { cache: vec![None; lines.len()], lines, caret: (2501, 5), scroll: 2490.0 * 22.0, pdf_rx, pdf: None, pdf_ms: 0.0, sel: None, term, tw, _child: child, _m: pair.master, auto, shot_rx: None, frame: 0, t0, key: vec![], wall: vec![], last: Instant::now(), adapter, shot: false, math }
    }
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, fr: &mut eframe::Frame) {
        let ctx = ui.ctx().clone(); self.frame += 1;
        if let Ok((img, size, chars, ms)) = self.pdf_rx.try_recv() { self.pdf_ms = ms; let i = chars.iter().position(|c| c.0 == 'H').unwrap_or(0); self.sel = Some((i, i + 22)); self.pdf = Some(Pdf { tex: ctx.load_texture("pdf", img, Default::default()), size, chars }); }
        for e in ui.input(|i| i.events.clone()) { if let Event::Text(t) = e { self.lines[self.caret.0].insert_str(self.caret.1, &t); self.caret.1 += t.len(); self.cache[self.caret.0] = None; } }
        let full = ui.max_rect(); let lh = 22.0; let w = full.width();
        let ed = Rect::from_min_size(full.min, vec2(w * 0.45, full.height())); let pv = Rect::from_min_size(ed.right_top(), vec2(w * 0.3, full.height())); let tr = Rect::from_min_max(pv.right_top(), full.max);
        let p = ui.painter().with_clip_rect(ed); p.rect_filled(ed, 0.0, Color32::from_rgb(0x1d, 0x1e, 0x21));
        self.scroll -= ui.input(|i| if i.pointer.hover_pos().is_some_and(|q| ed.contains(q)) { i.smooth_scroll_delta().y } else { 0.0 });
        let first = (self.scroll / lh).max(0.0) as usize;
        for i in first..(first + (ed.height() / lh) as usize + 2).min(self.lines.len()) {
            let y = ed.top() + i as f32 * lh - self.scroll; let g = self.cache[i].get_or_insert_with(|| ctx.fonts_mut(|f| f.layout_job(hi(&self.lines[i], true)))).clone();
            p.text(pos2(ed.left() + 44.0, y), Align2::RIGHT_TOP, i + 1, FontId::monospace(11.0), Color32::GRAY);
            if i == self.caret.0 { let x = g.pos_from_cursor(text::CCursor::new(self.caret.1)).left(); p.vline(ed.left() + 56.0 + x, Rangef::new(y, y + 18.0), (1.5, Color32::WHITE)); }
            p.galley(pos2(ed.left() + 56.0, y), g, Color32::WHITE);
        }
        if let Some(d) = &self.pdf { let r = Rect::from_min_size(pv.min, vec2(pv.width(), pv.width() * d.size[1] / d.size[0])); let p = ui.painter().with_clip_rect(pv); p.image(d.tex.id(), r, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
            if let Some((a, b)) = self.sel { for c in &d.chars[a..b.min(d.chars.len())] { let q = Rect::from_min_max(r.min + c.1.min.to_vec2() * r.size(), r.min + c.1.max.to_vec2() * r.size()); p.rect_filled(q, 0.0, Color32::from_rgba_unmultiplied(80, 140, 255, 90)); } }
            if let Some(m) = &self.math { p.image(m.id(), Rect::from_min_size(pos2(pv.left() + 10.0, r.bottom() - 90.0), m.size_vec2()), Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE); } }
        let p = ui.painter().with_clip_rect(tr); p.rect_filled(tr, 0.0, Color32::BLACK);
        let mut text = String::new(); { let t = self.term.lock().unwrap(); let mut row = i32::MIN; for c in t.renderable_content().display_iter { if c.point.line.0 != row { if row != i32::MIN { text.push('\n') } row = c.point.line.0; } text.push(c.c); } }
        p.text(tr.min + vec2(8.0, 8.0), Align2::LEFT_TOP, &text, FontId::monospace(12.0), Color32::LIGHT_GREEN);
        let Some(dir) = self.auto.clone() else { return }; ctx.request_repaint();
        self.wall.push(self.last.elapsed().as_secs_f64() * 1e3); self.last = Instant::now();
        if let Some(t) = fr.info().cpu_usage { self.key.push(t as f64 * 1e3) }
        match self.frame { 10 => { let mut w = self.tw.lock().unwrap(); let _ = w.write_all(b"echo spike-pty-ok\r\n"); let _ = w.flush(); } 60..=159 => { let l = self.caret.0; self.lines[l].insert(self.caret.1, 'x'); self.caret.1 += 1; self.cache[l] = None; } 200 => { let (tx, rx) = mpsc::channel(); self.shot_rx = Some(rx); ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |i| { let _ = tx.send(i); }))); } _ => {} }
        let sh = self.shot_rx.as_ref().and_then(|r| r.try_recv().ok());
        if let Some(im) = sh && !self.shot { self.shot = true;
            image::save_buffer(dir.join("spike.png"), im.as_raw(), im.width() as u32, im.height() as u32, image::ColorType::Rgba8).unwrap();
            let sel: String = self.pdf.as_ref().map(|d| { let (a, b) = self.sel.unwrap(); d.chars[a..b].iter().map(|c| c.0).collect() }).unwrap_or_default();
            let mut k = self.key.clone(); k.sort_by(f64::total_cmp); let q = |f: f64| k[((k.len() - 1) as f64 * f) as usize];
            let mut wl = self.wall.clone(); wl.sort_by(f64::total_cmp); let wq = |f: f64| wl[((wl.len() - 1) as f64 * f) as usize];
            let out = format!("wall per frame ms: median {:.2} p95 {:.2}\nadapter: {}\nframes: {} in {:.1}s\ncpu per frame ms: median {:.2} p95 {:.2} max {:.2}\npdf open+render+text ms: {:.1}\npdf selection: {sel:?}\npty ok: {}\nmath ok: {}\n", wq(0.5), wq(0.95), self.adapter, self.frame, self.t0.elapsed().as_secs_f64(), q(0.5), q(0.95), q(1.0), self.pdf_ms, text.matches("spike-pty-ok").count() >= 2, self.math.is_some());
            print!("{out}"); std::fs::write(dir.join("spike.txt"), out).unwrap(); ctx.send_viewport_cmd(ViewportCommand::Close); }
        if self.t0.elapsed().as_secs() > 60 { eprintln!("timeout"); std::process::exit(2) }
    }
}
fn main() -> eframe::Result {
    let t0 = Instant::now(); let a: Vec<String> = std::env::args().collect();
    let auto = a.iter().position(|x| x == "--auto").map(|i| std::path::PathBuf::from(&a[i + 1])); let pdf = a.last().unwrap().clone();
    let o = eframe::NativeOptions { viewport: ViewportBuilder::default().with_inner_size([1440.0, 900.0]), renderer: eframe::Renderer::Wgpu, ..Default::default() };
    let mut o = o; let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok());
    if let Some(l) = num("SPIKE_LATENCY") { o.wgpu_options.surface.desired_maximum_frame_latency = Some(l); }
    if let Some(w) = num("SPIKE_WIDTH") { o.viewport = o.viewport.with_inner_size([w as f32, w as f32 * 0.625]); }
    if num("SPIKE_NODITHER").is_some() { o.dithering = false; }
    if let Ok(m) = std::env::var("SPIKE_PRESENT") { o.wgpu_options.surface.present_mode = match m.as_str() { "immediate" => eframe::wgpu::PresentMode::AutoNoVsync, "mailbox" => eframe::wgpu::PresentMode::Mailbox, _ => eframe::wgpu::PresentMode::AutoVsync }; }
    eframe::run_native("spike", o, Box::new(move |cc| Ok(Box::new(App::new(cc, auto, pdf, t0)))))
}
