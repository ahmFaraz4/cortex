//! One session = one start of one app, driven like a person would: Home → project → typing → compile → scrolling → tabs.
use crate::{find::{self, Row}, gen_project, screen::Screen, report::{Sample, Value}, stats::Rng, win::*};
use std::{path::{Path, PathBuf}, process::{Child, Command, Stdio}};
use windows_sys::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

pub struct Cfg { pub exe: PathBuf, pub app: String, pub session: usize, pub work: PathBuf, pub keys: usize, pub sizes: Vec<(i32, i32)>, pub shots: Option<PathBuf>, pub quick: bool, pub cores: u32, pub gdi: bool }
#[derive(Default)]
pub struct Out { pub samples: Vec<Sample>, pub values: Vec<Value>, pub notes: Vec<String> }
type R<T> = Result<T, String>;

const TEXT: &[&str] = &["the detector shows a clear", "signal after the first hour", "of the measurement and the", "noise remains below the limit", "that was set before the test", "each value is the mean of ten", "results from the same chamber", "with a constant flow of gas", "the error bars contain both", "parts of the total deviation"];
const TEX: &[&str] = &["pdflatex.exe", "pdftex.exe", "biber.exe", "latexmk.exe", "bibtex.exe", "miktex-pdftex.exe"];

struct S<'a> { c: &'a Cfg, child: Child, pid: u32, h: HWND, k: f64, out: Out, rng: Rng, scr: Screen }

pub fn data_dir(app: &str) -> &'static str { if app == "old" { "Cortex" } else { "RustyCortex" } }

/// Starts the app in its own home folder and measures one session. The first start of an app (`warm`) only fills the caches.
pub fn session(c: &Cfg, warm: bool) -> Out {
    let home = c.work.join(format!("{}-{}", c.app, c.session)); let _ = std::fs::remove_dir_all(&home);
    if let Err(e) = gen_project::home(&home, data_dir(&c.app), [60, 40, c.sizes[0].0, c.sizes[0].1]) { return Out { notes: vec![format!("no test project: {e}")], ..Default::default() }; }
    let scr = Screen::new(c.gdi); let t0 = now();
    let child = Command::new(&c.exe).env("USERPROFILE", &home).env("HOME", &home).env("RUSTYCORTEX_HOME", &home).env("CORTEX_NO_APP_UPDATE", "1").current_dir(&home).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let child = match child { Ok(c) => c, Err(e) => return Out { notes: vec![format!("{} does not start: {e}", c.app)], ..Default::default() } };
    if c.cores > 0 { affinity(child.id(), (1usize << c.cores) - 1); }
    let mut s = S { c, pid: child.id(), child, h: std::ptr::null_mut(), k: 1.0, out: Out::default(), scr, rng: Rng(0xb5297a4d ^ (c.session as u64 + 1) << 20 ^ c.app.len() as u64) };
    if let Err(e) = s.all(t0, warm) { s.note(format!("stopped: {e}")); s.shot("error"); }
    s.quit(); let _ = std::fs::remove_dir_all(&home);
    s.out
}
/// Counts the pictures an app presents and the processor time each one costs: idle, per mouse movement (one repaint, no
/// change) and per letter, at several window sizes. Any program can be given (`plain`: no project, no typing).
pub fn frames(c: &Cfg, plain: bool, args: &[String]) {
    let home = c.work.join(format!("{}-frames", c.app)); let _ = std::fs::remove_dir_all(&home); gen_project::home(&home, data_dir("new"), [60, 40, 1600, 900]).expect("test project");
    let mut cmd = Command::new(&c.exe); cmd.args(args).env("USERPROFILE", &home).env("HOME", &home).env("RUSTYCORTEX_HOME", &home).current_dir(&home).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let child = match cmd.spawn() { Ok(c) => c, Err(e) => { println!("does not start: {e}"); return; } };
    let mut s = S { c, pid: child.id(), child, h: std::ptr::null_mut(), k: 1.0, out: Out::default(), scr: Screen::new(false), rng: Rng(1) };
    if let Err(e) = s.frames(plain) { println!("  stopped: {e}"); } s.shot("frames"); s.quit(); let _ = std::fs::remove_dir_all(&home);
}
impl S<'_> {
    fn frames(&mut self, plain: bool) -> R<()> {
        let t0 = now(); self.h = loop { if let Some(h) = window(self.pids()) { break h; } self.alive()?; if now() - t0 > 60e3 { return Err("no window".into()); } sleep(50.0); };
        sleep(6000.0); self.k = scale(self.h); println!("  graphics libraries: {}", gfx_modules(self.pid).join(" "));
        println!("  {:<9} {:<11} {:>24} {:>30} {:>30}", "place", "size", "idle: frames/s, CPU %", "mouse: frames, CPU ms/frame", "key: frames, CPU ms/key");
        for place in if plain { &["window"][..] } else { &["Home", "project"][..] } {
            if *place == "project" { let (w, h) = self.c.sizes[0]; resize(self.h, 60, 40, w, h); sleep(1500.0); let a = client(self.h); self.guard()?; point(a.x + self.px(620.0), a.y + self.px(196.0)); sleep(500.0); press(); let t = now(); while !title(self.h).contains(gen_project::PROJECT) { if now() - t > 30e3 { return Err("project did not open".into()); } sleep(200.0); } sleep(8000.0); }
            for (w, h) in self.c.sizes.clone() {
                resize(self.h, 60, 40, w, h); self.guard()?; self.park(); sleep(4000.0); let a = client(self.h); self.scr.count(50.0).ok_or("needs desktop duplication")?;
                let (c0, t) = (self.cpu(), now()); let n = self.scr.count(8000.0).unwrap_or(0) as f64; let el = now() - t; let idle = (n / el * 1e3, (self.cpu() - c0) / el * 100.0);
                let base = (self.cpu() - c0) / el;      // what the blinking caret costs anyway, taken off below
                let one = |s: &mut Self, f: &dyn Fn(i32)| { let (c0, t) = (s.cpu(), now()); let mut n = 0; for i in 0..8 { f(i); n += s.scr.count(1500.0).unwrap_or(0); } let el = now() - t; let extra = (n as f64 - idle.0 * el / 1e3).max(0.0); (extra / 8.0, n as f64, s.cpu() - c0, s.cpu() - c0 - base * el) };
                let (cx, cy) = (a.x + self.px(420.0), a.y + a.h - self.px(120.0)); let m = one(self, &|i| point(cx + 3 * (i % 2 + 1), cy));
                let k = if *place == "project" { self.guard()?; Some(one(self, &|_| tap(vk('4')))) } else { None };
                println!("  {place:<9} {:<11} {:>12.1} {:>9.0} % {:>14.1} {:>12.1} ms {:>14} {:>12} ms", format!("{w}x{h}"), idle.0, idle.1, m.0, m.2 / m.1.max(1.0), k.map_or("–".into(), |k| format!("{:.1}", k.0)), k.map_or("–".into(), |k| format!("{:.0}", k.3 / 8.0)));
                if k.is_some() { for _ in 0..8 { tap(VK_BACK); sleep(100.0); } }
            }
        }
        Ok(())
    }
}
/// Real key presses with the German layout: AltGr characters, dead keys, umlauts, clipboard, saving. Compares the file byte
/// for byte. Returns whether everything was right.
pub fn keyboard(c: &Cfg) -> bool {
    let home = c.work.join(format!("{}-keys", c.app)); let _ = std::fs::remove_dir_all(&home); gen_project::home_keys(&home, data_dir(&c.app)).expect("test project");
    let child = match Command::new(&c.exe).env("USERPROFILE", &home).env("HOME", &home).env("RUSTYCORTEX_HOME", &home).env("CORTEX_NO_APP_UPDATE", "1").current_dir(&home).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() { Ok(c) => c, Err(e) => { println!("FAIL {} does not start: {e}", c.app); return false; } };
    let mut s = S { c, pid: child.id(), child, h: std::ptr::null_mut(), k: 1.0, out: Out::default(), scr: Screen::new(true), rng: Rng(1) };
    let file = home.join("Projects").join(gen_project::PROJECT).join("main.tex"); let r = s.keys(&file); s.shot("keyboard");
    let ok = match r { Ok(v) => v, Err(e) => { println!("FAIL {}: {e}", c.app); false } };
    s.quit(); let _ = std::fs::remove_dir_all(&home); ok
}
impl S<'_> {
    /// Without a graphics card a picture takes more than a second: waits until the window answers, and then a little for the
    /// pictures. The test is about the characters, not about the speed.
    fn catch_up(&mut self, after: &str) { sleep(300.0); let t = now(); let ok = answers(self.h, 30_000); let ms = now() - t; if !ok { println!("  the window did not answer for 30 s after: {after}"); self.shot("no-answer"); } else if ms > 3000.0 { println!("  the window needed {:.1} s to answer after: {after}", ms / 1e3); } sleep((ms * 3.0).clamp(300.0, 6000.0)); }
    fn keys(&mut self, file: &Path) -> R<bool> {
        let Some(l) = german() else { return Err("CANNOT TEST: this Windows does not load the German layout 00000407".into()) };
        let t0 = now(); self.h = loop { if let Some(h) = window(self.pids()) { break h; } self.alive()?; if now() - t0 > 60e3 { return Err("no window".into()); } sleep(50.0); };
        sleep(6000.0); self.k = scale(self.h); resize(self.h, 60, 40, 1600, 900); let a = client(self.h); self.guard()?; point(a.x + self.px(620.0), a.y + self.px(196.0)); sleep(500.0); press();
        let t = now(); while !title(self.h).contains(gen_project::PROJECT) { if now() - t > 30e3 { return Err(format!("project did not open, title {:?}", title(self.h))); } sleep(200.0); }
        sleep(5000.0); self.guard()?; point(a.x + self.px(520.0), a.y + self.px(560.0)); sleep(300.0); press(); sleep(800.0);      // below the text: caret at the end
        if !l.give(self.h) { return Err("CANNOT TEST: the window did not take the German layout".into()); }
        let mut want = gen_project::KEYS_START.to_string(); let mut bad = 0;
        // one line per subject, so that a difference names its cause
        let lines: [(&str, &str); 5] = [("backslash and braces (AltGr)", "\\section{Test} \\\\"), ("square brackets (AltGr)", "[a] {[b]}"), ("@ ~ | € (AltGr)", "a@b ~ | €"), ("umlauts and ß", "äöü ÄÖÜ ß"), ("Shift, digits, signs", "Aa1 !\"§$%&/()=?+*#'-_.:,;<>")];
        let mut names = vec![];
        for (n, t) in lines {
            self.guard()?; let mut typed = String::new();
            for c in t.chars() { if c == '$' || c == '(' { typed.push(c); if !l.key(c) { return Err(format!("no key for {c}")); } if c == '$' { tap(VK_DELETE); } continue; } if !l.key(c) { return Err(format!("CANNOT TEST: the layout has no key for {c}")); } typed.push(c); }
            tap(VK_RETURN); self.catch_up(n); want += &typed; want.push('\n'); names.push(n);
        }
        // dead keys: ´ e, ` e, ^ e, ^ space, ´ space
        self.guard()?; let acute = 0x0d; let caret = 0x29;
        scan_tap(acute); l.key('e'); scan(0x2a, false, false); scan_tap(acute); scan(0x2a, false, true); sleep(30.0); l.key('e'); scan_tap(caret); l.key('e'); scan_tap(caret); l.key(' '); scan_tap(acute); l.key(' ');
        tap(VK_RETURN); self.catch_up("dead keys"); want += "éèê^´\n"; names.push("dead keys é è ê ^ ´");
        // clipboard, out and in
        self.guard()?; clip_set("before"); let own = "Kopie äß €"; for c in own.chars() { l.key(c); } self.catch_up("line to copy"); key(VK_SHIFT, false); tap(VK_HOME); key(VK_SHIFT, true); sleep(200.0); combo(VK_CONTROL, vk('c')); self.catch_up("Ctrl+C");
        let got = clip_get(); let ok = got.as_deref() == Some(own); println!("{} {}: Ctrl+C puts the selection on the Windows clipboard{}", if ok { "ok  " } else { "FAIL" }, self.c.app, if ok { String::new() } else { format!(" (got {got:?})") }); bad += !ok as i32;
        tap(VK_END); tap(VK_RETURN); sleep(150.0); combo(VK_CONTROL, vk('v')); self.catch_up("Ctrl+V"); tap(VK_RETURN); self.catch_up("Enter"); want += &format!("{own}\n{own}\n"); names.push("copied line"); names.push("Ctrl+V of the own copy");
        clip_set("Ωmega „Zitat“ 😀\r\nzweite Zeile"); sleep(200.0); combo(VK_CONTROL, vk('v')); self.catch_up("Ctrl+V"); want += "Ωmega „Zitat“ 😀\nzweite Zeile"; names.push("Ctrl+V from another program"); names.push("  its second line");
        self.guard()?; combo(VK_CONTROL, vk('s')); let mut have = vec![]; let t = now();
        while now() - t < 30e3 { have = std::fs::read(file).unwrap_or_default(); if have == want.as_bytes() { break; } sleep(200.0); }
        let same = have == want.as_bytes(); let text = String::from_utf8_lossy(&have).to_string(); let head = gen_project::KEYS_START.lines().count();
        let mut hl = text.split('\n').skip(head); for (i, w) in want.split('\n').skip(head).enumerate() { let g = hl.next().unwrap_or("(missing)"); let ok = g == w; println!("{} {}: {}{}", if ok { "ok  " } else { "FAIL" }, self.c.app, names.get(i).unwrap_or(&"rest"), if ok { String::new() } else { format!("\n       expected {w:?}\n       got      {g:?}") }); }
        println!("{} {}: saved file is the same byte for byte ({} bytes)", if same { "ok  " } else { "FAIL" }, self.c.app, have.len());
        Ok(same && bad == 0)
    }
}
impl S<'_> {
    fn note(&mut self, t: String) { let t = format!("{} #{}: {t}", self.c.app, self.c.session); println!("  {t}"); self.out.notes.push(t); }
    fn val(&mut self, name: &str, v: f64) { println!("  {:<34}{v:9.1}", name); self.out.values.push(Value { app: self.c.app.clone(), session: self.c.session, name: name.into(), v }); }
    fn px(&self, v: f64) -> i32 { (v * self.k).round() as i32 }
    fn pids(&self) -> Vec<u32> { tree(self.pid).iter().map(|p| p.pid).collect() }
    /// Without the TeX programs, which are the same for both apps.
    fn own(&self) -> Vec<u32> { tree(self.pid).iter().filter(|p| !TEX.contains(&p.name.as_str()) && p.name != "conhost.exe").map(|p| p.pid).collect() }
    fn cpu(&self) -> f64 { self.own().iter().map(|p| cpu(*p)).sum() }
    fn tex(&self) -> bool { tree(self.pid).iter().any(|p| TEX.contains(&p.name.as_str())) }
    fn alive(&mut self) -> R<()> { match self.child.try_wait() { Ok(Some(s)) => Err(format!("the app ended ({s})")), _ => Ok(()) } }
    /// Keys and clicks are only sent while the tested app is in front, so they never reach another program.
    fn guard(&mut self) -> R<()> {
        for i in 0..50 { let f = front_pid(); if f == self.pid || self.pids().contains(&f) { return Ok(()); } if i == 0 || i == 20 { to_front(self.h); } self.alive()?; sleep(200.0); }
        Err("the window lost the keyboard focus to another program".into())
    }
    fn shot(&self, name: &str) {
        let (Some(d), false) = (&self.c.shots, self.h.is_null()) else { return }; let a = client(self.h); if a.w < 10 || a.h < 10 { return; }
        let mut g = Grab::new(a.w, a.h); let p = g.take(a.x, a.y); let mut o = Vec::with_capacity(54 + p.len() * 4); let size = (p.len() * 4) as u32;
        o.extend(b"BM"); o.extend((54 + size).to_le_bytes()); o.extend([0; 4]); o.extend(54u32.to_le_bytes()); o.extend(40u32.to_le_bytes()); o.extend(a.w.to_le_bytes()); o.extend((-a.h).to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(32u16.to_le_bytes()); o.extend(0u32.to_le_bytes()); o.extend(size.to_le_bytes()); o.extend([0; 16]);
        for x in p { o.extend((x | 0xff000000).to_le_bytes()); }
        let _ = std::fs::write(d.join(format!("{}-{}-{name}.bmp", self.c.app, self.c.session)), o);
    }
    /// Watches a region until nothing changed for `quiet` ms. Returns the time from which on it looked like the final
    /// picture (≥ 99 % of the pixels), the first change, and the usual time between two looks.
    fn settle(&mut self, a: Area, t0: f64, base: Option<Vec<u32>>, quiet: f64, max: f64) -> R<(f64, Option<f64>, f64)> {
        let mut seen: Vec<(f64, Vec<u32>)> = vec![]; let mut first = None; let mut gaps = vec![]; let mut last = now(); let mut change = now();
        let acted = base.is_some(); let mut cur = base.unwrap_or_else(|| self.scr.take(a)); seen.push((now(), cur.clone()));
        loop {
            let n = now(); gaps.push(n - last); last = n;
            if let Some((t, p)) = self.scr.next(a) && t >= t0 && p != cur { if first.is_none() && find::changed(&p, &cur) > 2 { first = Some(t - t0); } cur = p; seen.push((t, cur.clone())); change = t; if seen.len() > 1500 { return Err("the picture never comes to rest".into()); } }
            // after an action (there is a picture from before it) a slow app gets the full time to show anything at all
            if n - change > quiet && !(acted && first.is_none()) || n - t0 > max { break; }
            if self.child.try_wait().is_ok_and(|x| x.is_some()) { self.alive()?; }
        }
        let fin = cur; let limit = fin.len() / 100; let mut at = t0;
        for (t, p) in seen.iter().rev() { if find::changed(p, &fin) <= limit { at = *t; } else { break; } }
        Ok((at - t0, first, crate::stats::median(&gaps)))
    }
    fn all(&mut self, t0: f64, warm: bool) -> R<()> {
        // --- start-up until Home is painted
        let vis = loop { if let Some(h) = window(self.pids()) { self.h = h; break now(); } self.alive()?; if now() - t0 > 60e3 { return Err("no window after 60 s".into()); } sleep(3.0); };
        self.k = scale(self.h); let a = client(self.h);
        let home = Area { x: a.x + self.px(288.0), y: a.y + self.px(66.0), w: self.px(560.0), h: self.px(170.0) };
        let (t_home, _, gap) = self.settle(home, t0, None, 2500.0, 60e3)?;
        let tag = if warm { "first start: " } else { "" };
        self.val(&format!("{tag}window visible ms"), vis - t0); self.val(&format!("{tag}Home painted ms"), t_home); self.val("poll gap at start ms", gap);
        self.shot("home"); if warm { return Ok(()); }
        let (w0, h0) = self.c.sizes[0]; resize(self.h, 60, 40, w0, h0); let a = client(self.h); if (a.w, a.h) != (w0, h0) { self.note(format!("window is {} x {} instead of {w0} x {h0}", a.w, a.h)); }
        self.guard()?; sleep(1500.0);
        // --- open the project: first row of the list (one project only), the same place in both apps
        let ed = Area { x: a.x + self.px(300.0), y: a.y + self.px(180.0), w: self.px(300.0), h: a.h - self.px(300.0) };
        let base = self.scr.take(ed);
        point(a.x + self.px(620.0), a.y + self.px(196.0)); sleep(400.0); let t = now(); press();
        let (t_open, _, _) = self.settle(ed, t, Some(base), 3000.0, 60e3)?;
        if !title(self.h).contains(gen_project::PROJECT) { self.shot("not-open"); return Err(format!("the project did not open (window title {:?})", title(self.h))); }
        self.val("project open, editor painted ms", t_open); self.park();
        self.val("memory after open: private MB", self.mem().1);
        // --- a first compile, so that a PDF is shown while typing
        self.guard()?; let t = now(); combo(VK_CONTROL, vk('s')); let d = self.wait_tex(t, 240e3)?; self.val("first compile s (mostly TeX)", d / 1e3);
        sleep(6000.0); self.shot("compiled");
        let (ws, pr) = self.mem(); self.val("memory idle: working set MB", ws); self.val("memory idle: private MB", pr); self.val("processes", self.own().len() as f64);
        let (c0, t) = (self.cpu(), now()); sleep(if self.c.quick { 5e3 } else { 15e3 }); self.val("CPU while idle % of a core", (self.cpu() - c0) / (now() - t) * 100.0);
        // --- typing
        let mut row = self.locate()?;
        for (i, (w, h)) in self.c.sizes.clone().into_iter().enumerate() {
            if i > 0 { resize(self.h, 60, 40, w, h); sleep(1500.0); row = self.locate()?; }
            let phase = format!("typing {w}x{h}"); self.shot(&format!("typing-{w}")); self.lines(&row, &phase, if i == 0 { self.c.keys } else { self.c.keys / 2 }, None)?;
        }
        let (w, h) = self.c.sizes[0]; if self.c.sizes.len() > 1 { resize(self.h, 60, 40, w, h); sleep(1500.0); row = self.locate()?; }
        let size = format!("{w}x{h}");
        self.lines(&row, &format!("typing during compile {size}"), self.c.keys, Some(()))?;
        let t = now(); while self.tex() && now() - t < 120e3 { sleep(200.0); } sleep(4000.0);
        self.scroll(&row, &size)?; self.tabs(&row, &size)?;
        self.park(); sleep(5000.0); let (ws, pr) = self.mem(); self.val("memory after work: working set MB", ws); self.val("memory after work: private MB", pr);
        let mut m: Vec<String> = self.own().iter().flat_map(|p| gfx_modules(*p)).collect(); m.sort(); m.dedup(); self.note(format!("graphics libraries: {}", m.join(" "))); self.shot("end");
        Ok(())
    }
    fn mem(&self) -> (f64, f64) { self.own().iter().map(|p| mem(*p)).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1)) }
    /// Mouse to a quiet place (over the editor text), so that hover effects do not disturb.
    fn park(&self) { let a = client(self.h); point(a.x + self.px(420.0), a.y + a.h - self.px(120.0)); }
    /// Waits for a compile that was started at `t`: until no TeX program ran for 2.5 s.
    fn wait_tex(&mut self, t: f64, max: f64) -> R<f64> {
        let (mut seen, mut last) = (false, t);
        loop { if self.tex() { seen = true; last = now(); } let n = now(); if seen && n - last > 2500.0 { return Ok(last - t); } if !seen && n - t > 25e3 { return Err("Ctrl+S started no compile".into()); } if n - t > max { return Err("the compile did not end".into()); } self.alive()?; sleep(60.0); }
    }
    fn type_plain(&mut self, c: char) -> R<()> { self.guard()?; tap(vk(c)); Ok(()) }
    /// Types digits (no spelling marks, no suggestions) and finds the row they appear in, then removes them.
    fn locate(&mut self) -> R<Row> {
        self.park();
        for attempt in 0..3 {
            self.guard()?; let a = client(self.h);
            if attempt > 0 { point(a.x + self.px(440.0), a.y + a.h / 2); press(); sleep(600.0); self.park(); tap(VK_END); sleep(200.0); tap(VK_RETURN); sleep(800.0); }
            let mut before = self.scr.take(a); let mut steps = vec![]; const N: usize = 9;
            for _ in 0..N { self.type_plain('4')?; sleep([if self.c.quick { 350.0 } else { 700.0 }, 1000.0, 2500.0][attempt]); let p = self.scr.take(a); steps.push(find::boxes(&before, &p, a.w as usize)); before = p; }
            let r = find::row(&steps); for _ in 0..N { tap(VK_BACK); sleep(40.0); } sleep(900.0);
            if let Some(mut r) = r { r.x0 += a.x as f64; r.top += a.y; println!("  text row at x {:.1}, y {}, {:.2} px per letter, height {}", r.x0, r.top, r.adv, r.h); return Ok(r); }
            self.shot(&format!("no-row-{attempt}")); sleep(4000.0);       // a slow app first has to catch up
        }
        Err("typed text was not found on the screen".into())
    }
    /// Types whole lines at a human rhythm and measures every letter: key event → its picture is on the screen.
    fn lines(&mut self, row: &Row, phase: &str, keys: usize, compile: Option<()>) -> R<()> {
        let (rw, off) = ((row.adv * 2.2) as i32, row.adv * 0.35);
        let (mut n, mut li, start) = (0usize, self.c.session % TEXT.len(), now()); let (c0, mut lost) = (self.cpu(), 0); let mut typed = 0;
        let (mut last_tex, mut was, mut ends) = (-1e9f64, false, 0);
        while n < keys && now() - start < 240e3 {
            let line = TEXT[li % TEXT.len()]; li += 1; self.guard()?;
            for (col, ch) in line.chars().enumerate() {
                let mut state = "";
                if compile.is_some() {
                    let run = self.tex(); if run { last_tex = now(); } if was && !run { ends += 1; } was = run;
                    if !run && now() - last_tex > 2500.0 { combo(VK_CONTROL, vk('s')); last_tex = now(); sleep(150.0); }
                    state = if run { "tex" } else { "after" };
                } else if col % 5 == 0 { self.guard()?; }
                let next = now() + (130.0 * (self.gauss() * 0.35).exp()).clamp(60.0, 420.0); typed += 1;
                if ch == ' ' { tap(vk(ch)); } else {
                    let (x, y) = ((row.x0 + row.adv * col as f64 + off) as i32, row.top); let ar = Area { x, y, w: rw, h: row.h }; let base = self.scr.take(ar); let t0 = now(); key(vk(ch), false);
                    let (mut prev, mut hit) = (now(), None);
                    while hit.is_none() && now() - t0 < 3000.0 { if let Some((t, p)) = self.scr.next(ar) && t >= t0 && find::changed(&p, &base) >= 3 { hit = Some((t - t0, now() - prev)); } prev = now(); }
                    key(vk(ch), true);
                    match hit { Some((ms, gap)) => { n += 1; self.out.samples.push(Sample { app: self.c.app.clone(), session: self.c.session, phase: phase.into(), seq: n, ms, gap, state: state.into() }); } None => { lost += 1; if lost > 5 { self.shot("lost-keys"); return Err(format!("{phase}: keys do not show up")); } } }
                }
                sleep(next - now());
            }
            for _ in 0..line.len() { tap(VK_BACK); sleep(if self.c.quick { 8.0 } else { 25.0 }); } sleep(500.0); self.alive()?;
        }
        let ms: Vec<f64> = self.out.samples.iter().filter(|s| s.phase == phase).map(|s| s.ms).collect();
        self.val(&format!("{phase}: median ms (this run)"), crate::stats::median(&ms)); if lost > 0 { self.note(format!("{phase}: {lost} keys not seen within 3 s")); }
        if compile.is_some() { self.val("compiles that ended while typing", ends as f64); let (a, b) = self.out.samples.iter().filter(|s| s.phase == phase).fold((0, 0), |x, s| (x.0 + (s.state == "tex") as i32, x.1 + 1)); self.val("keys typed while TeX ran %", a as f64 / b.max(1) as f64 * 100.0); } else { self.val(&format!("{phase}: CPU ms per key"), (self.cpu() - c0) / (typed + n) as f64); }
        Ok(())
    }
    fn gauss(&mut self) -> f64 { (0..12).map(|_| self.rng.f()).sum::<f64>() - 6.0 }
    /// Part of the editor text without the caret column (its blinking must not count).
    fn strip(&self, row: &Row) -> Area { let a = client(self.h); let y = a.y + self.px(150.0); Area { x: (row.x0 + row.adv * 5.0) as i32, y, w: (row.adv * 30.0) as i32, h: a.h - self.px(150.0) - self.px(140.0) } }
    fn scroll(&mut self, row: &Row, size: &str) -> R<()> {
        self.guard()?; let r = self.strip(row); point(r.x + r.w / 2, r.y + r.h / 2); sleep(800.0);
        for i in 0..if self.c.quick { 12 } else { 40 } {
            let base = self.scr.take(r); let t = now(); wheel(if i / 10 % 2 == 0 { -120 } else { 120 });
            let (end, first, gap) = self.settle(r, t, Some(base), 350.0, 4000.0)?; self.push2("scroll", size, i, first, end, gap); sleep(120.0 * self.rng.f());
        }
        Ok(())
    }
    fn tabs(&mut self, row: &Row, size: &str) -> R<()> {
        // use both file tabs once: Ctrl+Tab goes to the tab used before, and that must be the other file, not a panel
        let a = client(self.h); for x in [336.0, 432.0] { self.guard()?; point(a.x + self.px(x), a.y + self.px(67.0)); sleep(200.0); press(); sleep(1500.0); }
        self.park(); sleep(600.0); let r = self.strip(row);
        for i in 0..if self.c.quick { 6 } else { 24 } {
            self.guard()?; let base = self.scr.take(r); key(VK_CONTROL, false); sleep(15.0); key(VK_TAB, false); sleep(20.0); key(VK_TAB, true); sleep(15.0);
            let t = now(); key(VK_CONTROL, true);       // both apps switch when Ctrl is released
            let (end, first, gap) = self.settle(r, t, Some(base), 600.0, 5000.0)?; self.push2("tab switch", size, i, first, end, gap); if i == 0 { self.shot("other-tab"); } sleep(150.0 * self.rng.f());
        }
        Ok(())
    }
    fn push2(&mut self, name: &str, size: &str, i: usize, first: Option<f64>, end: f64, gap: f64) {
        let Some(f) = first else { return self.note(format!("{name} {i}: no change on the screen within the time limit (not counted)")) };
        for (p, ms) in [("first change", f), ("finished", end.max(f))] { self.out.samples.push(Sample { app: self.c.app.clone(), session: self.c.session, phase: format!("{name} {size}: {p}"), seq: i, ms, gap, state: "".into() }); }
    }
    fn quit(&mut self) {
        let pids = self.pids(); if !self.h.is_null() { close(self.h); }
        let t = now(); while now() - t < 15e3 { if !matches!(self.child.try_wait(), Ok(None)) { break; } sleep(100.0); }
        if matches!(self.child.try_wait(), Ok(None)) { self.note("did not close within 15 s, ended by force".into()); }
        for p in pids.iter().rev() { kill(*p); } let _ = self.child.wait(); sleep(1500.0);
    }
}
pub fn installed(app: &str) -> PathBuf { let l = std::env::var_os("LOCALAPPDATA").unwrap_or_default(); let p = Path::new(&l).join("Programs"); if app == "old" { p.join("Cortex").join("Cortex.exe") } else { p.join("rustyCortex").join("rustycortex.exe") } }
