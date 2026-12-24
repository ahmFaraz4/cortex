//! Fewer frames for the same picture. egui paints one frame for every window event and a second one after each frame that had
//! events: four frames for one typed letter (press, repeat, release, repeat). Here a letter costs one:
//! - [`run`]: the release of a key that was pressed without Ctrl or Alt is handed on together with the next event.
//! - [`Typing`]: keys typed into the editor do not order the second frame; the app does if something else changed.
use egui::{Context, Event, Key, RawInput};
use eframe::{EframeWinitApplication, UserEvent};
use winit::{application::ApplicationHandler, event::{DeviceEvent, DeviceId, ElementState, StartCause, WindowEvent}, event_loop::{ActiveEventLoop, EventLoop}, keyboard::{Key as WKey, ModifiersState, NamedKey, PhysicalKey}, window::WindowId};

struct Quiet<'a> { app: EframeWinitApplication<'a>, held: Vec<(WindowId, WindowEvent)>, mods: bool, /// pressed with Ctrl or Alt: their release counts (Ctrl+V in the terminal)
    strong: Vec<PhysicalKey> }
impl Quiet<'_> { fn flush(&mut self, l: &ActiveEventLoop) { for (w, e) in std::mem::take(&mut self.held) { self.app.window_event(l, w, e); } } }
impl ApplicationHandler<UserEvent> for Quiet<'_> {
    fn window_event(&mut self, l: &ActiveEventLoop, w: WindowId, e: WindowEvent) {
        match &e {
            WindowEvent::ModifiersChanged(m) => self.mods = !m.state().difference(ModifiersState::SHIFT).is_empty(),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => if event.state == ElementState::Pressed { if self.mods && !self.strong.contains(&event.physical_key) { self.strong.push(event.physical_key); } }
                else if let Some(i) = self.strong.iter().position(|k| *k == event.physical_key) { self.strong.swap_remove(i); }
                else if !self.mods && plain(&event.logical_key) { self.held.push((w, e)); return; },
            WindowEvent::Focused(_) => self.strong.clear(),
            WindowEvent::RedrawRequested | WindowEvent::Occluded(_) | WindowEvent::Moved(_) => return self.app.window_event(l, w, e),   // no input: keep waiting
            _ => {}
        }
        self.flush(l); self.app.window_event(l, w, e);
    }
    fn resumed(&mut self, l: &ActiveEventLoop) { self.app.resumed(l); }
    fn new_events(&mut self, l: &ActiveEventLoop, c: StartCause) { self.app.new_events(l, c); }
    fn user_event(&mut self, l: &ActiveEventLoop, e: UserEvent) { self.app.user_event(l, e); }
    fn device_event(&mut self, l: &ActiveEventLoop, d: DeviceId, e: DeviceEvent) { self.app.device_event(l, d, e); }
    fn about_to_wait(&mut self, l: &ActiveEventLoop) { self.app.about_to_wait(l); }
    fn suspended(&mut self, l: &ActiveEventLoop) { self.app.suspended(l); }
    fn exiting(&mut self, l: &ActiveEventLoop) { self.app.exiting(l); }
    fn memory_warning(&mut self, l: &ActiveEventLoop) { self.app.memory_warning(l); }
}
fn plain(k: &WKey) -> bool { matches!(k, WKey::Character(_) | WKey::Named(NamedKey::Space | NamedKey::Enter | NamedKey::Backspace | NamedKey::Delete | NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::Home | NamedKey::End | NamedKey::PageUp | NamedKey::PageDown)) }

/// eframe does not hand out why the window could not be started, it only logs it.
struct Errors(parking_lot::Mutex<String>);
impl log::Log for Errors {
    fn enabled(&self, m: &log::Metadata) -> bool { m.level() == log::Level::Error }
    fn log(&self, r: &log::Record) { if self.enabled(r.metadata()) { let s = r.args().to_string(); eprintln!("{s}"); *self.0.lock() = s; } }
    fn flush(&self) {}
}
static ERRORS: Errors = Errors(parking_lot::Mutex::new(String::new()));
/// `eframe::run_native` with the filter above. Returns when the window is closed.
pub fn run(name: &str, o: eframe::NativeOptions, make: eframe::AppCreator) -> Result<(), String> {
    let _ = log::set_logger(&ERRORS); log::set_max_level(log::LevelFilter::Error);
    let l = EventLoop::<UserEvent>::with_user_event().build().map_err(|e| e.to_string())?;
    let up = std::rc::Rc::new(std::cell::Cell::new(false)); let u = up.clone();
    let app = eframe::create_native(name, o, Box::new(move |cc| { let a = make(cc); u.set(a.is_ok()); a }), &l);
    l.run_app(&mut Quiet { app, held: vec![], mods: false, strong: vec![] }).map_err(|e| e.to_string())?;
    if up.get() { Ok(()) } else { Err(ERRORS.0.lock().clone()) }
}

/// Keys for the editor on their way past egui's start of a frame.
#[derive(Default)]
pub struct Typing(Vec<Event>);
impl Typing {
    /// Takes the events out of `raw` if all of them are plain typing.
    pub fn take(&mut self, raw: &mut RawInput) {
        let ok = |e: &Event| match e { Event::Text(_) => true, Event::Key { key, modifiers: m, .. } => !m.ctrl && !m.alt && !m.command && !matches!(key, Key::Tab | Key::Escape) && !(Key::F1..=Key::F35).contains(key), _ => false };
        if !raw.events.is_empty() && raw.events.iter().all(ok) { self.0 = std::mem::take(&mut raw.events); }
    }
    /// Gives them back once the frame has begun, with egui's list of held keys kept up. True if there were any.
    pub fn give(&mut self, ctx: &Context) -> bool {
        if self.0.is_empty() { return false; }
        ctx.input_mut(|i| { for e in &mut self.0 { if let Event::Key { key, pressed, repeat, .. } = e { if *pressed { *repeat = !i.keys_down.insert(*key); } else { i.keys_down.remove(key); } } } i.events = std::mem::take(&mut self.0); i.raw.events = i.events.clone(); }); true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn key(key: Key, pressed: bool, ctrl: bool) -> Event { Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers { ctrl, command: ctrl, ..Default::default() } } }
    #[test]
    fn typing_orders_no_second_frame() {
        let run = |quiet: bool, ev: Vec<Event>| {
            let ctx = Context::default(); for _ in 0..4 { ctx.run_ui(RawInput::default(), |_| {}).textures_delta.clear(); }
            let mut raw = RawInput { events: ev, ..Default::default() }; let mut t = Typing::default(); if quiet { t.take(&mut raw); }
            let mut seen = vec![]; ctx.run_ui(raw, |ui| { t.give(ui.ctx()); seen = ui.input(|i| i.events.clone()); }).textures_delta.clear(); (seen, ctx.has_requested_repaint(), ctx.input(|i| i.key_down(Key::A)))
        };
        let a = vec![key(Key::A, true, false), Event::Text("a".into())];
        assert_eq!(run(false, a.clone()), (a.clone(), true, true)); assert_eq!(run(true, a.clone()), (a, false, true));
        assert_eq!(run(true, vec![key(Key::A, true, false), key(Key::A, false, false)]).2, false);
        // shortcuts, Tab and Esc go the normal way
        for k in [key(Key::A, true, true), key(Key::Tab, true, false), key(Key::Escape, true, false), key(Key::F5, true, false)] { let r = run(true, vec![k.clone()]); assert_eq!((r.0, r.1), (vec![k], true)); }
    }
}
