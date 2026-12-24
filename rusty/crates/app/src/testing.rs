//! Runs a script against the real app: `RUSTYCORTEX_TEST=<script.json>`. Input goes in as real egui events, checks look at
//! the painted texts, the state of the app and the files. Exit code 1 when a step fails. See e2e/README.md for the steps.
use egui::*;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::Arc};

pub fn script() -> Option<PathBuf> { std::env::var_os("RUSTYCORTEX_TEST").filter(|v| !v.is_empty()).map(PathBuf::from) }
/// Texts painted in the last frame.
type Texts = Arc<Mutex<Vec<(String, Rect)>>>;
/// A frame that ordered no second one must not have been out of date: the next one, without events, has to look the same.
#[derive(Default)]
pub struct Stale { last: Vec<epaint::ClippedShape>, pub check: bool, pub checked: u32, pub found: Vec<String> }
pub type StaleRef = Arc<Mutex<Stale>>;
struct Spy(Texts, StaleRef);
impl Plugin for Spy {
    fn debug_name(&self) -> &'static str { "test texts" }
    fn output_hook(&mut self, _: &Context, o: &mut FullOutput) {
        fn walk(s: &Shape, clip: Rect, v: &mut Vec<(String, Rect)>) { match s { Shape::Vec(l) => l.iter().for_each(|s| walk(s, clip, v)), Shape::Text(t) => { let r = t.visual_bounding_rect().intersect(clip); if r.is_positive() { v.push((t.galley.text().to_string(), r)); } } _ => {} } }
        let mut v = vec![]; for c in &o.shapes { walk(&c.shape, c.clip_rect, &mut v); } *self.0.lock() = v;
        let mut s = self.1.lock(); if std::mem::take(&mut s.check) { s.checked += 1; if s.last != o.shapes { let d = s.last.iter().zip(&o.shapes).find(|(a, b)| a != b).map_or(format!("{} instead of {} shapes", s.last.len(), o.shapes.len()), |(a, b)| format!("{:?} -> {:?}", a.shape, b.shape).chars().take(400).collect()); if s.found.len() < 20 { s.found.push(d); } } }
        s.last = o.shapes.clone();
    }
}
pub struct Test { pub stale: StaleRef, /// a frame without events after each batch, so that every one is compared
    gaps: bool, skip: bool, steps: Vec<Value>, i: usize, dir: PathBuf, shots: PathBuf, texts: Texts, queue: std::collections::VecDeque<Vec<Event>>, since: f64, began: bool, mods: Modifiers, mouse: Pos2, calm: u32, aim: Option<(Pos2, u32)>, shot: Arc<Mutex<Option<Result<(), String>>>>, pub failed: Option<String>, done: bool, t0: std::time::Instant }
/// What the test sees of the app.
pub trait Host { fn state(&mut self) -> Value; fn place(&self, name: &str) -> Option<Rect>; /// nothing is being loaded, saved or compiled
    fn idle(&mut self) -> bool; fn command(&mut self, k: &str, v: &Value) -> Result<bool, String>; fn quit(&mut self); }

fn key(s: &str) -> Option<(Modifiers, Key)> {
    let mut m = Modifiers::NONE; let mut k = None;
    for p in s.split('+') { match p { "Ctrl" => { m.ctrl = true; m.command = true; } "Shift" => m.shift = true, "Alt" => m.alt = true, "" => k = Some(Key::Plus), p => k = Some(Key::from_name(p)?) } }
    Some((m, k?))
}
fn has(v: &Value, want: &Value) -> bool { match (v, want) { (Value::String(a), Value::Object(o)) => o.iter().all(|(k, x)| { let x = x.as_str().unwrap_or(""); match k.as_str() { "has" => a.contains(x), "not" => !a.contains(x), "starts" => a.starts_with(x), _ => false } }), (Value::Array(a), Value::Object(o)) if o.contains_key("has") => a.contains(&o["has"]) || a.iter().any(|s| s.as_str().zip(o["has"].as_str()).is_some_and(|(s, w)| s.contains(w))), (Value::Number(a), Value::Object(o)) => { let a = a.as_f64().unwrap_or(0.0); o.iter().all(|(k, x)| { let x = x.as_f64().unwrap_or(0.0); match k.as_str() { "min" => a >= x, "max" => a <= x, _ => false } }) } _ => v == want } }

impl Test {
    pub fn load(ctx: &Context, f: &Path) -> Result<Test, String> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?).map_err(|e| e.to_string())?;
        let run = std::env::var("RUSTYCORTEX_TEST_RUN").unwrap_or_default(); let steps = v[format!("steps{run}")].as_array().or(v["steps"].as_array()).or(v.as_array()).cloned().ok_or("no steps")?; let (texts, stale) = (Texts::default(), StaleRef::default()); ctx.add_plugin(Spy(texts.clone(), stale.clone()));
        let env = |k: &str, d: PathBuf| std::env::var_os(k).map_or(d, PathBuf::from); let dir = f.parent().unwrap_or(Path::new(".")).to_path_buf();
        Ok(Test { stale, gaps: false, skip: false, steps, i: 0, dir: env("RUSTYCORTEX_TEST_DIR", dir.clone()), shots: env("RUSTYCORTEX_SHOTS", dir), texts, queue: Default::default(), since: 0.0, began: false, mods: Modifiers::NONE, mouse: pos2(5.0, 400.0), calm: 0, aim: None, shot: Default::default(), failed: None, done: false, t0: std::time::Instant::now() })
    }
    fn path(&self, p: &str) -> PathBuf { let p = Path::new(p); if p.is_absolute() { p.into() } else { self.dir.join(p) } }
    /// One batch of events per frame.
    pub fn input(&mut self, raw: &mut RawInput) {
        raw.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerGone | Event::WindowFocused(_)));   // the real mouse stays out of it
        raw.focused = true;
        self.skip = self.gaps && !self.skip; if self.skip { return; }
        if let Some(e) = self.queue.pop_front() { for e in e { if let Event::ModifiersChanged(m) = &e { self.mods = *m; } raw.events.push(e); } }
    }
    fn press(&mut self, m: Modifiers, k: Key) {
        let m = Modifiers { ctrl: m.ctrl || self.mods.ctrl, command: m.command || self.mods.command, shift: m.shift || self.mods.shift, alt: m.alt || self.mods.alt, mac_cmd: false }; let old = self.mods;
        let ev = |pressed| Event::Key { key: k, physical_key: Some(k), pressed, repeat: false, modifiers: m };
        let mut a = vec![]; if m != old { a.push(Event::ModifiersChanged(m)); } a.push(ev(true)); if k == Key::Space && !m.command { a.push(Event::Text(" ".into())); }
        if m.command && !m.shift && !m.alt { match k { Key::C => a.push(Event::Copy), Key::X => a.push(Event::Cut), Key::V => a.push(Event::Paste(crate::clip::get_text().unwrap_or_default())), _ => {} } }
        self.queue.push_back(a); let mut b = vec![ev(false)]; if m != old { b.push(Event::ModifiersChanged(old)); } self.queue.push_back(b);
    }
    fn typed(&mut self, t: &str) { for c in t.chars() { if c == '\n' { self.press(Modifiers::NONE, Key::Enter); continue; } let k = Key::from_name(&c.to_uppercase().to_string()); let mut a = vec![]; if let Some(k) = k { a.push(Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: Modifiers::NONE }); } a.push(Event::Text(c.into())); self.queue.push_back(a); if let Some(k) = k { self.queue.push_back(vec![Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: Modifiers::NONE }]); } } }
    fn at(&self, v: &Value, h: &dyn Host) -> Option<Pos2> {
        if let Some(a) = v.as_array() { return Some(pos2(a[0].as_f64()? as f32, a[1].as_f64()? as f32)); }
        if let Some(o) = v.as_object() { let r = self.at(o.get("of")?, h)?; let d = |k: &str| o.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32; if let Some(n) = o["of"].as_str() && let Some(b) = h.place(n) && (o.contains_key("fx") || o.contains_key("fy")) { let f = |k: &str| o.get(k).and_then(|x| x.as_f64()).unwrap_or(0.5) as f32; return Some(b.min + b.size() * vec2(f("fx"), f("fy"))); } return Some(r + vec2(d("dx"), d("dy"))); }
        let s = v.as_str()?; if let Some(t) = s.strip_prefix("text:") { let l = self.texts.lock(); return l.iter().rev().find(|x| x.0 == t).or(l.iter().rev().find(|x| x.0.contains(t))).map(|x| x.1.center()); }
        h.place(s).filter(|r| r.is_positive()).map(|r| r.center())
    }
    fn moved(&mut self, p: Pos2) { self.mouse = p; self.queue.push_back(vec![Event::PointerMoved(p)]); }
    fn button(&mut self, b: PointerButton, on: bool) { let e = Event::PointerButton { pos: self.mouse, button: b, pressed: on, modifiers: self.mods }; self.queue.push_back(vec![e]); }
    /// Once per frame, before the interface is built.
    pub fn step(&mut self, ctx: &Context, h: &mut dyn Host) {
        if self.done { return; } ctx.request_repaint_after(std::time::Duration::from_millis(8));
        if !self.queue.is_empty() { return; }
        let now = self.t0.elapsed().as_secs_f64();
        while self.i < self.steps.len() {
            let st = self.steps[self.i].clone(); if !self.began { self.began = true; self.since = now; self.calm = 0; }
            let limit = st["timeout"].as_f64().unwrap_or(20.0) * std::env::var("RUSTYCORTEX_TEST_SLOW").ok().and_then(|s| s.parse::<f64>().ok()).unwrap_or(1.0);
            match self.run(&st, now - self.since, ctx, h) {
                Ok(true) => { println!("ok   {:6.2}s {}", now, brief(&st)); self.i += 1; self.began = false; if !self.queue.is_empty() { return; } }
                Ok(false) if now - self.since < limit => return,
                Ok(false) => return self.fail(ctx, h, &st, format!("not reached within {limit} s")),
                Err(e) => return self.fail(ctx, h, &st, e),
            }
        }
        self.done = true; println!("passed: {} steps in {now:.1} s", self.steps.len()); h.quit();
    }
    fn fail(&mut self, ctx: &Context, h: &mut dyn Host, st: &Value, e: String) {
        println!("FAIL step {} {}\n     {e}", self.i + 1, brief(st)); let s = h.state(); println!("state: {}", s); println!("texts: {:?}", self.texts.lock().iter().map(|x| x.0.as_str()).take(200).collect::<Vec<_>>());
        self.failed = Some(e); self.done = true; self.shoot(ctx, self.shots.join("failure.png")); std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(4)); std::process::exit(1); });
    }
    fn shoot(&mut self, ctx: &Context, to: PathBuf) {
        *self.shot.lock() = None; let s = self.shot.clone(); if let Some(d) = to.parent() { let _ = std::fs::create_dir_all(d); }
        ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |i: Arc<ColorImage>| { std::thread::spawn(move || { let px: Vec<u8> = i.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect(); let r = image::save_buffer(&to, &px, i.resolution()[0] as u32, i.resolution()[1] as u32, image::ColorType::Rgb8).map_err(|e| e.to_string()); *s.lock() = Some(r); }); }))); ctx.request_repaint();
    }
    /// Ok(true) = finished, Ok(false) = try again next frame.
    fn run(&mut self, st: &Value, t: f64, ctx: &Context, h: &mut dyn Host) -> Result<bool, String> {
        let Some((k, v)) = st.as_object().and_then(|o| o.iter().find(|(k, _)| !["timeout", "button", "count", "mods", "note", "steps"].contains(&k.as_str()))) else { return Ok(true) };
        let s = v.as_str().unwrap_or("");
        match k.as_str() {
            "type" => { self.typed(s); Ok(true) }
            "key" => { let (m, k) = key(s).ok_or(format!("unknown key {s}"))?; for _ in 0..st["count"].as_u64().unwrap_or(1) { self.press(m, k); } Ok(true) }
            "hold" | "release" => { let mut m = self.mods; for p in s.split('+') { let on = k == "hold"; match p { "Ctrl" => { m.ctrl = on; m.command = on; } "Shift" => m.shift = on, "Alt" => m.alt = on, _ => {} } } self.queue.push_back(vec![Event::ModifiersChanged(m)]); Ok(true) }
            "move" => { let Some(p) = self.at(v, h) else { return Ok(false) }; self.moved(p); Ok(true) }
            "click" => {
                // a menu or dialog may still be opening: the place has to stay the same for three frames
                let Some(p) = self.at(v, h) else { self.aim = None; return Ok(false) }; let n = self.aim.filter(|a| a.0 == p).map_or(1, |a| a.1 + 1); self.aim = Some((p, n)); if n < 3 { return Ok(false); } self.aim = None; self.moved(p); self.queue.push_back(vec![]); let b = match st["button"].as_str() { Some("right") => PointerButton::Secondary, Some("middle") => PointerButton::Middle, _ => PointerButton::Primary };
                let old = self.mods; if let Some((m, _)) = st["mods"].as_str().and_then(|m| key(&format!("{m}+A"))) { self.queue.push_back(vec![Event::ModifiersChanged(m)]); self.mods = m; }
                for _ in 0..st["count"].as_u64().unwrap_or(1) { self.button(b, true); self.button(b, false); } if self.mods != old { self.queue.push_back(vec![Event::ModifiersChanged(old)]); self.mods = old; } Ok(true)
            }
            "drag" => {
                let (Some(a), Some(b)) = (self.at(&v["from"], h), self.at(&v["to"], h)) else { return Ok(false) }; self.moved(a); self.queue.push_back(vec![]); self.button(PointerButton::Primary, true);
                for i in 1..=12 { self.moved(a + (b - a) * i as f32 / 12.0); } if let Some(p) = v["hold_shot"].as_str() { self.shoot(ctx, self.shots.join(p)); } for _ in 0..4 { self.queue.push_back(vec![]); } if v["drop"] != false { self.button(PointerButton::Primary, false); } Ok(true)
            }
            "wheel" => { let d = v.as_f64().unwrap_or(-3.0) as f32; self.queue.push_back(vec![Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, d), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: self.mods }]); Ok(true) }
            "gaps" => { self.gaps = v == true; Ok(true) }
            "wait" => Ok(t * 1000.0 >= v.as_f64().unwrap_or(0.0)),
            "wait_idle" => { self.calm = if h.idle() { self.calm + 1 } else { 0 }; Ok(self.calm > 5) }
            "assert" | "wait_for" => { let s = h.state(); let bad = v.as_object().and_then(|o| o.iter().find(|(p, w)| !has(s.pointer(p).unwrap_or(&Value::Null), w))); match bad { None => Ok(true), Some(_) if k == "wait_for" => Ok(false), Some((p, w)) => Err(format!("{p} is {} instead of {w}", s.pointer(p).unwrap_or(&Value::Null))) } }
            "text" => Ok(self.texts.lock().iter().any(|x| x.0.contains(s))),
            "no_text" => Ok(!self.texts.lock().iter().any(|x| x.0.contains(s))),
            "file" => { let t = std::fs::read_to_string(self.path(v["path"].as_str().unwrap_or(""))).unwrap_or_default(); Ok(v["equals"].as_str().is_none_or(|x| x == t) && v["has"].as_str().is_none_or(|x| t.contains(x)) && v["not"].as_str().is_none_or(|x| !t.contains(x))) }
            "exists" => Ok(self.path(s).exists()), "missing" => Ok(!self.path(s).exists()),
            "write" => { std::fs::write(self.path(v["path"].as_str().unwrap_or("")), v["text"].as_str().unwrap_or("")).map_err(|e| e.to_string())?; Ok(true) }
            "replace" => { let p = self.path(v["path"].as_str().unwrap_or("")); let t = std::fs::read_to_string(&p).map_err(|e| e.to_string())?; let n = t.replace(v["from"].as_str().unwrap_or(""), v["to"].as_str().unwrap_or("")); if n == t { return Err("nothing to replace".into()); } std::fs::write(p, n).map_err(|e| e.to_string())?; Ok(true) }
            "clipboard" => { let c = crate::clip::get_text().unwrap_or_default(); if c.contains(s) { Ok(true) } else { Ok(false) } }
            "shot" => { if self.calm == 0 { self.calm = 1; self.shoot(ctx, self.shots.join(if s.ends_with(".png") { s.to_string() } else { format!("{s}.png") })); return Ok(false); } match self.shot.lock().clone() { Some(r) => r.map(|_| true), None => { ctx.request_repaint(); Ok(false) } } }
            "open" => h.command("open", &json!(self.path(s).to_string_lossy())),
            "drop_file" => { let p = self.at(&v["at"], h).unwrap_or(self.mouse); self.moved(p); h.command("drop_file", &json!({"path": self.path(v["path"].as_str().unwrap_or("")).to_string_lossy()})) }
            "wait_closed" => Ok(false),   // the window has to go away by itself
            "quit" => { self.i = self.steps.len() - 1; Ok(true) }
            k => h.command(k, v),
        }
    }
}
fn brief(v: &Value) -> String { let s = v.to_string(); if s.len() > 150 { s.chars().take(150).chain("…".chars()).collect() } else { s } }
