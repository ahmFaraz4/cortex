//! Home: brand and actions on the left, the list of projects on the right (home.html). The bar with the project tabs above it
//! belongs to the app.
use crate::{frame::{self, B}, sys::{Pick, Sys}};
use egui::*;
use rc_core::{paths, util, Jobs, Settings};
use rc_project::home::{self as list, Info};
use rc_ui::{alpha, elided, focus_ring, font, font_w, icon_at, icons, mix, mono, th, Theme};
use rc_update::{State, Status};
use std::{collections::{HashMap, HashSet, VecDeque}, path::{Path, PathBuf}, time::Duration};

#[derive(Clone, Debug, PartialEq)]
pub enum HomeAction { /// a project of the list; its folder existed a moment ago
    Open(String), NewProject, /// the New project dialog too, as in the old app
    Templates, /// choose a folder with the native dialog
    OpenFolder, Overleaf, Settings, /// show this folder in Explorer
    ShowFolder(String), Url(String), Toast(String), /// `Settings` were changed here: store them
    Save }
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TexState { #[default] Checking, Found(String), Missing }
pub struct HomeCx<'a> { pub settings: &'a mut Settings, pub update: &'a Status, /// the app's icon, 38 × 38
    pub icon: Option<TextureId>, /// another dialog lies above Home
    pub covered: bool, /// offer "Get from Overleaf"
    pub overleaf: bool }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Filter { All, Overleaf, Local }
enum Msg { Info(String, Info), Tex(TexState), Saved(Result<Option<String>, String>), CopyName(String), Copied(usize), CopyDone(Result<(String, usize), String>),
    /// folder exists again?, neighbours
    Gone(String, bool, Vec<String>), Picked(Option<String>), Checked(String, bool) }
struct Copy { path: String, name: String, err: String, n: Option<usize>, ready: bool, select: bool }
struct Reloc { old: String, sug: Vec<String>, err: String, busy: bool, open: bool }
struct Entry { path: String, name: String, t: f64, info: Option<Info> }

pub struct Home {
    q: String, filter: Filter, arch: bool, focus: bool, sys: Sys, jobs: Jobs<Msg>, tex: TexState,
    info: HashMap<String, Info>, asked: HashSet<String>, copy: Option<Copy>, reloc: Option<Reloc>, queue: VecDeque<(String, bool)>, checking: Option<(String, bool)>,
    /// Places of the last frame by name, for tests (`project:<name>`, `new`, `search` …). Filled when `Some`.
    pub names: Option<Vec<(String, Rect)>>,
}
fn key(p: &str) -> String { let n = paths::norm(&paths::expand(p)); if cfg!(windows) { n.to_lowercase() } else { n } }
/// "Today, 14:05", "Yesterday, 14:05", "Mon, 3 Dec", "3 Dec", "3 Dec 2024"
pub fn fmt_date(t: f64, now: f64) -> String {
    if t <= 0.0 { return String::new(); }
    let z = |ms: f64| jiff::Timestamp::from_millisecond(ms as i64).unwrap_or_default().to_zoned_datetime(jiff::tz::TimeZone::system());
    let (d, n) = (z(t), z(now)); let days = d.date().until(n.date()).map_or(0, |s| s.get_days());
    let f = |s: &str| d.strftime(s).to_string();
    if days <= 0 { f("Today, %H:%M") } else if days == 1 { f("Yesterday, %H:%M") } else if days < 7 { f("%a, %-d %b") } else if d.year() == n.year() { f("%-d %b") } else { f("%-d %b %Y") }
}
/// "23 Dec 2026, 04:23"
pub fn fmt_time(t: f64) -> String { if t <= 0.0 { return String::new(); } jiff::Timestamp::from_millisecond(t as i64).unwrap_or_default().to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%-d %b %Y, %H:%M").to_string() }
fn tex_state(texbin: &str) -> TexState {
    let r = rc_tex::tex_command("pdflatex", texbin).arg("--version").timeout(Duration::from_secs(15)).run();
    if !r.ok() { return TexState::Missing; }
    let year = r.out.split("TeX Live ").nth(1).map(|s| s.chars().take_while(char::is_ascii_digit).collect::<String>()).filter(|y| y.len() == 4);
    TexState::Found(if r.out.to_lowercase().contains("miktex") { "MiKTeX found".into() } else { year.map_or("TeX Live found".into(), |y| format!("TeX Live {y}")) })
}

const DL: &str = r#"<path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 21h14"/>"#;
pub(crate) const WEB: &str = r#"<path d="M14 4h6v6"/><path d="M20 4 11 13"/><path d="M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>"#;
const CP: &str = r#"<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>"#;
const AR: &str = r#"<rect x="3" y="4" width="18" height="4" rx="1"/><path d="M5 8v11a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V8"/><path d="M10 12h4"/>"#;
const UN: &str = r#"<path d="M9 14 4 9l5-5"/><path d="M4 9h11a5 5 0 0 1 0 10h-3"/>"#;
const LOC: &str = r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v2"/><path d="M3 7v10a2 2 0 0 0 2 2h6"/><circle cx="17" cy="16" r="3"/><path d="m21.5 20.5-2.4-2.4"/>"#;
const OL: &str = r#"<path d="M4 12a8 8 0 0 1 14-5"/><path d="M20 12a8 8 0 0 1-14 5"/><path d="M18 3v4h-4"/><path d="M6 21v-4h4"/>"#;
const TPL: &str = r#"<path d="M4 4h16v16H4z"/><path d="M8 9h8M8 13h5"/>"#;
const TEX: &str = r#"<path d="M4 20h16"/><path d="M7 16V8l5-4 5 4v8"/>"#;
const UPD: &str = r#"<path d="M21 12a9 9 0 1 1-3-6.7L21 8"/><path d="M21 3v5h-5"/>"#;
const FIND: &str = r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>"#;
#[derive(Clone, Copy, PartialEq)]
enum Act { Pdf, Dir, Web, Copy, Archive, Restore, Locate, Remove }

impl Home {
    pub fn new(ctx: &Context, texbin: &str, sys: Sys) -> Self {
        let mut h = Home { q: String::new(), filter: Filter::All, arch: false, focus: true, sys, jobs: Jobs::new(frame::waker(ctx)), tex: TexState::Checking, info: HashMap::new(), asked: HashSet::new(), copy: None, reloc: None, queue: VecDeque::new(), checking: None, names: None };
        h.check_tex(texbin); h
    }
    /// Looks for TeX again, after the TeX folder in Settings changed.
    pub fn check_tex(&mut self, texbin: &str) { self.tex = TexState::Checking; let b = texbin.to_string(); self.jobs.spawn(move || Msg::Tex(tex_state(&b))); }
    pub fn tex(&self) -> &TexState { &self.tex }
    pub fn set_tex(&mut self, t: TexState) { self.tex = t; }
    /// Home is shown (again) or a dialog above it closed: reads the project folders again, the search field gets the focus.
    pub fn shown(&mut self) { self.asked.clear(); self.focus = true; }
    /// The folder of a project is gone: asks for its new place. `open`: open it afterwards. Several are asked one after another.
    pub fn relocate(&mut self, path: &str, open: bool) { self.queue.push_back((path.into(), open)); }
    pub fn dialog_open(&self) -> bool { self.copy.is_some() || self.reloc.is_some() }
    /// A project is being copied.
    pub fn busy(&self) -> bool { self.copy.as_ref().is_some_and(|c| c.n.is_some()) }
    /// Closes the dialogs of Home (not while copying).
    pub fn cancel(&mut self) { if !self.busy() { self.copy = None; self.reloc = None; } }
    /// Looks for something on a thread.
    pub fn loading(&self) -> bool { self.checking.is_some() || !self.queue.is_empty() || self.reloc.as_ref().is_some_and(|r| r.busy) }

    /// Draws Home into the whole of `ui`.
    pub fn ui(&mut self, ui: &mut Ui, cx: &mut HomeCx) -> Vec<HomeAction> {
        let mut out = vec![]; self.poll(cx, &mut out);
        if let Some(n) = &mut self.names { n.clear(); }
        let t = th(ui.ctx()); let r = ui.max_rect(); ui.painter().rect_filled(r, 0.0, t.bg);
        if !cx.covered && !self.dialog_open() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) { frame::select_all(ui.ctx(), "home-q", &self.q); }
        self.left(ui, Rect::from_min_size(r.min, vec2(260.0, r.height())), cx, &t, &mut out);
        self.main(ui, Rect::from_min_max(r.min + vec2(260.0, 0.0), r.max), cx, &t, &mut out);
        if self.copy.is_some() { self.copy_dlg(ui.ctx()); }
        if self.reloc.is_some() { self.reloc_dlg(ui.ctx(), cx, &mut out); }
        out
    }
    fn name(&mut self, n: impl Into<String>, r: Rect) { if let Some(v) = &mut self.names { v.push((n.into(), r)); } }

    fn left(&mut self, ui: &mut Ui, r: Rect, cx: &HomeCx, t: &Theme, out: &mut Vec<HomeAction>) {
        let p = ui.painter().clone(); p.rect_filled(r, 0.0, t.side); p.vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0, t.line));
        let (x, y) = (r.left() + 18.0, r.top());
        if let Some(i) = cx.icon { p.image(i, Rect::from_min_size(pos2(x, y + 27.5), Vec2::splat(38.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
        p.text(pos2(x + 49.0, y + 38.0), Align2::LEFT_CENTER, rc_core::APP, font_w(17.0, 700), t.ink);
        let g = elided(&p, &format!("LaTeX with live PDF · v{}", rc_core::VERSION), font(11.5), t.mut_(), 174.0); p.galley(pos2(x + 49.0, y + 59.0 - g.size().y / 2.0), g, t.mut_());
        for (i, (id, icon, b, s, a)) in [("new", icons::PLUS, "New project", "From a template", HomeAction::NewProject), ("openFolder", icons::FOLDER, "Open folder", "Any folder with a .tex file", HomeAction::OpenFolder), ("overleaf", DL, "Get from Overleaf", "Paste a project link", HomeAction::Overleaf)].into_iter().take(if cx.overleaf { 3 } else { 2 }).enumerate() {
            let q = Rect::from_min_size(pos2(x, y + 89.3 + 59.5 * i as f32), vec2(223.0, 53.5)); let resp = ui.interact(q, Id::unique(("home-act", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, b)); self.name(id, q);
            let pri = i == 0; let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15); let q = if resp.is_pointer_button_down_on() { q.scale_from_center(0.98) } else { q };
            if pri { p.add(Shadow { offset: [0, 4], blur: 14, spread: 0, color: alpha(t.acc, 0.3) }.as_shape(q, CornerRadius::same(10))); }
            p.rect_filled(q, 10, if pri { mix(Color32::WHITE, t.acc, 0.08 * h) } else { alpha(t.hov, h) });
            let ic = Rect::from_min_size(q.min + vec2(11.0, 11.75), Vec2::splat(30.0));
            if !pri { p.add(t.shadow(t.sh1).as_shape(ic, CornerRadius::same(8))); } p.rect_filled(ic, 8, if pri { Color32::from_white_alpha(46) } else { t.raise });
            icon_at(&p, ic.shrink(7.0), icon, if pri { Color32::WHITE } else { t.acc });
            p.text(pos2(q.left() + 51.0, q.top() + 18.0), Align2::LEFT_CENTER, b, font_w(13.0, 600), if pri { t.accink } else { t.ink });
            p.text(pos2(q.left() + 51.0, q.top() + 36.0), Align2::LEFT_CENTER, s, font(11.5), if pri { Color32::from_white_alpha(204) } else { t.mut_() });
            if resp.has_focus() { focus_ring(&p, q, 10); } if resp.clicked() { out.push(a); }
        }
        // setup, at the bottom
        let (tex, tc, tt, tp) = match &self.tex { TexState::Checking => ("Checking TeX…".to_string(), t.acc, "Click to set the TeX bin folder in Settings", true), TexState::Found(s) => (s.clone(), t.ok, "pdflatex found", false), TexState::Missing => ("TeX not found".into(), t.err, "Install TeX Live or MiKTeX, or set the TeX bin folder in Settings", false) };
        let mut rows = vec![("templates", TPL, "Templates".to_string(), None, "", HomeAction::Templates), ("settings", icons::GEAR, "Settings".into(), None, "", HomeAction::Settings), ("tex", TEX, tex, Some((tc, tp)), tt, HomeAction::Settings)];
        if let Some((s, c, run)) = update_row(cx.update, t) { rows.push(("update", UPD, s, Some((c, run)), if cx.update.state == State::Error { &cx.update.error } else { "Updates are managed in Settings" }, HomeAction::Settings)); }
        let mut y = r.bottom() - 18.0 - rows.len() as f32 * 32.13 + 2.0;
        p.layout_job(text::LayoutJob::single_section("SETUP".into(), TextFormat { font_id: font_w(10.5, 700), color: t.mut_(), extra_letter_spacing: 0.84, ..Default::default() })).pipe(|g| p.galley(pos2(x + 10.0, y - 10.0 - g.size().y / 2.0), g, t.mut_()));
        for (id, icon, s, dot, tip, a) in rows {
            let q = Rect::from_min_size(pos2(x, y), vec2(223.0, 30.13)); y += 32.13; let resp = ui.interact(q, Id::unique(("home-tool", id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, &s)); self.name(id, q);
            let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15); let c = mix(t.ink, t.mut_(), h); p.rect_filled(q, 8, alpha(t.hov, h));
            icon_at(&p, Rect::from_center_size(pos2(q.left() + 18.0, q.center().y), Vec2::splat(16.0)), icon, c);
            let g = elided(&p, &s, font(12.5), c, if dot.is_some() { 162.0 } else { 178.0 }); p.galley(pos2(q.left() + 35.0, q.center().y - g.size().y / 2.0), g, c);
            if let Some((c, run)) = dot { let a = if run { pulse(ui.ctx()) } else { 1.0 }; p.circle_filled(pos2(q.right() - 13.5, q.center().y), 3.5, alpha(c, a)); }
            if resp.has_focus() { focus_ring(&p, q, 8); } if resp.clicked() { out.push(a); } if !tip.is_empty() { resp.on_hover_text(tip); }
        }
    }

    fn main(&mut self, ui: &mut Ui, r: Rect, cx: &mut HomeCx, t: &Theme, out: &mut Vec<HomeAction>) {
        let r = Rect::from_min_max(r.min + vec2(28.0, 0.0), r.max - vec2(28.0, 0.0)); let p = ui.painter().clone(); let ctx = ui.ctx().clone();
        p.text(pos2(r.left(), r.top() + 43.0), Align2::LEFT_CENTER, if self.arch { "Archived projects" } else { "Recent projects" }, font_w(20.0, 700), t.ink);
        // search field
        let s = Rect::from_min_size(pos2(r.right() - 280.0, r.top() + 26.0), vec2(280.0, 34.0)); let foc = ctx.memory(|m| m.has_focus(frame::inp_id("home-q"))); self.name("search", s);
        if foc { p.rect_stroke(s.expand(1.5), 10, Stroke::new(3.0, alpha(t.acc, 0.22)), StrokeKind::Middle); }
        p.rect(s, 9, t.field, Stroke::new(1.0, if foc { alpha(t.acc, 0.6) } else { t.line }), StrokeKind::Inside);
        icon_at(&p, Rect::from_center_size(pos2(s.left() + 19.0, s.center().y), Vec2::splat(16.0)), FIND, t.mut_());
        let e = ui.put(Rect::from_min_max(s.min + vec2(37.0, 1.0), s.max - vec2(9.0, 1.0)), TextEdit::singleline(&mut self.q).id(frame::inp_id("home-q")).frame(Frame::NONE).margin(Margin::ZERO).font(font(13.5)).hint_text(RichText::new("Search projects").font(font(13.5)).color(alpha(t.mut_(), 0.9))).align(Align2::LEFT_CENTER).desired_width(f32::INFINITY));
        if self.focus && !cx.covered && !self.dialog_open() { self.focus = false; e.request_focus(); }
        // filter chips
        let mut x = r.left();
        for (f, l) in [(Filter::All, "All"), (Filter::Overleaf, "Overleaf"), (Filter::Local, "Local")] {
            let on = self.filter == f; let g = p.layout_no_wrap(l.into(), font_w(12.0, if on { 600 } else { 500 }), Color32::PLACEHOLDER); let q = Rect::from_min_size(pos2(x, r.top() + 74.0), vec2(g.size().x + 24.0, 25.4)); x = q.right() + 6.0;
            let resp = ui.interact(q, Id::unique(("home-chip", l)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand); resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, l)); self.name(format!("filter:{l}"), q);
            let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.15);
            if on { p.rect_filled(q, 13, t.sel); } else { p.rect(q, 13, alpha(t.hov, h), Stroke::new(1.0, t.line), StrokeKind::Inside); }
            let c = if on { t.acc } else { mix(t.ink, t.mut_(), h) }; p.galley(q.center() - g.size() / 2.0, g.clone(), c); if ctx.memory(|m| m.has_focus(resp.id)) { focus_ring(&p, q, 13); }
            if resp.clicked() { self.filter = f; }
        }
        // list
        let (l, any) = self.entries(cx.settings); let now = util::now_ms();
        let b = Rect::from_min_max(pos2(r.left(), r.top() + 113.4), pos2(r.right(), r.bottom() - 53.4)); p.rect(b, 12, t.panel, Stroke::new(1.0, t.line), StrokeKind::Inside);
        let mut act = None;
        if l.is_empty() {
            let s = if any { "No projects match." } else if self.arch { "Nothing archived." } else { "No recent projects yet. Create a new project or open a folder." };
            p.text(pos2(b.center().x, b.top() + 33.0), Align2::CENTER_CENTER, s, font(13.5), t.mut_());
        } else {
            let mut u = ui.new_child(UiBuilder::new().id_salt("home-list").max_rect(b.shrink(1.0))); u.spacing_mut().item_spacing = Vec2::ZERO;
            ScrollArea::vertical().auto_shrink([false, false]).show_rows(&mut u, 75.0, l.len(), |u, range| for i in range { if let Some(a) = self.row(u, &l[i], i > 0, now, t) { act = Some((a, l[i].path.clone(), l[i].name.clone())); } });
        }
        if let Some((a, path, name)) = act { self.act(a, &path, &name, cx, out); }
        // archive switch
        let s = if self.arch { "Back to recent projects" } else { "Show archived" }; let g = p.layout_no_wrap(s.into(), font_w(12.0, 500), t.acc);
        let q = Rect::from_min_size(pos2(r.left(), r.bottom() - 39.4), vec2(g.size().x, 21.4)); let resp = ui.interact(q, Id::unique("home-arch"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand); resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, s)); self.name("archived", q);
        let gy = q.center().y + g.size().y / 2.0; p.galley(pos2(q.left(), q.center().y - g.size().y / 2.0), g, t.acc); if resp.hovered() { p.hline(q.x_range(), gy - 1.0, Stroke::new(1.0, t.acc)); }
        if resp.has_focus() { focus_ring(&p, q, 8); } if resp.clicked() { self.arch = !self.arch; }
    }
    /// The entries to show, and whether there would be any without search and filter.
    fn entries(&mut self, s: &mut Settings) -> (Vec<Entry>, bool) {
        let src: Vec<(String, String, f64)> = if self.arch { list::archived(s).into_iter().map(|p| { let t = list::archived_time(s, &p); (util::base_name(&p).to_string(), p, t) }).map(|(n, p, t)| (p, n, t)).collect() } else { s.recent.iter().filter(|r| !r.path.is_empty()).map(|r| (r.path.clone(), if r.name.is_empty() { util::base_name(&r.path).into() } else { r.name.clone() }, r.t)).collect() };
        let q = self.q.trim().to_lowercase(); let any = !src.is_empty(); let mut v = vec![];
        for (path, name, t) in src {
            let k = key(&path); if self.asked.insert(k.clone()) { let (k, p) = (k.clone(), path.clone()); self.jobs.spawn(move || Msg::Info(k, list::info(&p))); }
            let info = self.info.get(&k).cloned(); let ol = info.as_ref().is_some_and(|i| i.overleaf.is_some());
            if match self.filter { Filter::All => true, Filter::Overleaf => ol, Filter::Local => !ol } && (q.is_empty() || name.to_lowercase().contains(&q) || paths::tilde(&path).to_lowercase().contains(&q)) { v.push(Entry { path, name, t, info }); }
        }
        (v, any)
    }
    /// `Some(None)`: the row itself was clicked.
    #[allow(clippy::option_option)]
    fn row(&mut self, ui: &mut Ui, e: &Entry, line: bool, now: f64, t: &Theme) -> Option<Option<Act>> {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 75.0), Sense::click()); let resp = resp.on_hover_cursor(CursorIcon::PointingHand); resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, &e.name)); self.name(format!("project:{}", e.name), r);
        let ctx = ui.ctx().clone(); let gone = e.info.as_ref().is_some_and(|i| !i.ok); let known = e.info.is_some(); let info = e.info.clone().unwrap_or_default(); let o = if gone { 0.6 } else { 1.0 }; let c = |x: Color32| alpha(x, o);
        let pdf = info.pdf.is_some(); let ol = info.overleaf.is_some();
        let acts: Vec<(Act, &str, &str, bool)> = if gone { vec![(Act::Locate, "Locate moved or renamed folder", LOC, false), (Act::Remove, "Remove from list", icons::CLOSE, false)] } else if self.arch { vec![(Act::Restore, "Restore to recent list", UN, false)] } else { vec![(Act::Pdf, if pdf { "Download PDF" } else { "No PDF built yet" }, DL, !pdf), (Act::Dir, "Open local folder", icons::FOLDER, false), (Act::Web, if ol { "Open Overleaf project" } else { "Not linked to Overleaf" }, WEB, !ol), (Act::Copy, "Copy project", CP, false), (Act::Archive, "Archive (remove from list)", AR, false)] };
        let ids: Vec<Id> = (0..acts.len()).map(|i| resp.id.with(i)).collect(); let foc = ctx.memory(|m| m.focused());
        let hot = resp.contains_pointer() || foc.is_some_and(|f| f == resp.id || ids.contains(&f)); let p = ui.painter().clone();
        // one clock per row: the meta text leaves at once, the icons come 35 ms apart
        let total = 0.2 + 0.035 * acts.len() as f32; let k = ctx.animate_bool_with_time(resp.id.with("hot"), hot, if ctx.global_style().animation_time == 0.0 { 0.0 } else { total }) * total;
        p.rect_filled(r, if line { CornerRadius::ZERO } else { CornerRadius { nw: 11, ne: 11, sw: 0, se: 0 } }, alpha(t.hov, (k / 0.14).min(1.0))); if line { p.hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, t.line)); }
        let pic = Rect::from_min_size(r.min + vec2(14.0, 13.5), vec2(40.0, 48.0)); p.add(t.shadow(t.sh1).as_shape(pic, CornerRadius::same(5))); p.rect(pic, 5, c(t.raise), Stroke::new(1.0, c(t.line2)), StrokeKind::Inside);
        for (y, right, col) in [(9.0, 15.0, alpha(t.mut_(), 0.6)), (15.0, 8.0, t.line2), (20.0, 8.0, t.line2), (25.0, 13.0, t.line2), (33.0, 8.0, t.line2), (38.0, 19.0, t.line2)] { p.rect_filled(Rect::from_min_max(pic.min + vec2(8.0, y), pos2(pic.right() - right, pic.top() + y + 2.0)), 1.0, c(col)); }
        let w = r.width() - 68.0 - 14.0 - 172.0 - 12.0; let x = r.left() + 68.0;
        let g = elided(&p, &e.name, font_w(13.5, 600), c(t.ink), w); p.galley(pos2(x, r.top() + 28.0 - g.size().y / 2.0), g, t.ink);
        let g = elided(&p, &paths::tilde(&e.path), mono(11.0), c(t.mut_()), w); p.galley(pos2(x, r.top() + 46.8 - g.size().y / 2.0), g, t.mut_());
        // meta: badge and time
        let m = 1.0 - (k / 0.2).min(1.0); let right = r.right() - 12.0;
        if m > 0.0 && known {
            let olc = mix(t.ok, t.ink, 0.72); let (s, fg, bg, ic) = if gone { ("Folder not found", t.warn, alpha(t.warn, 0.16), false) } else if ol { ("Overleaf", olc, alpha(olc, 0.14), true) } else { ("Local", t.mut_(), t.hov, false) }; let right = right - 10.0 * (1.0 - m); let f = o * m;
            let g = p.layout_no_wrap(s.into(), font_w(11.0, 600), fg); let bw = g.size().x + 16.0 + if ic { 16.0 } else { 0.0 }; let b = Rect::from_min_size(pos2(right - bw, r.top() + 17.0), vec2(bw, 20.0)); p.rect_filled(b, 10, alpha(bg, f));
            if ic { icon_at(&p, Rect::from_center_size(pos2(b.left() + 13.5, b.center().y), Vec2::splat(11.0)), OL, alpha(fg, f)); }
            p.galley_with_override_text_color(pos2(b.right() - 8.0 - g.size().x, b.center().y - g.size().y / 2.0), g, alpha(fg, f));
            let d = fmt_date(e.t, now); let d = if self.arch && !gone { if d.is_empty() { "Archived".into() } else { format!("Archived · {d}") } } else { d }; p.text(pos2(right, r.top() + 49.3), Align2::RIGHT_CENTER, d, font(11.5), alpha(t.mut_(), f));
        }
        // icons
        let mut res = None; let n = acts.len();
        if hot || k > 0.0 {
            for (i, (a, tip, ic, dis)) in acts.iter().enumerate() {
                let a1 = ((k - if hot { i as f32 * 0.035 } else { 0.0 }) / 0.2).clamp(0.0, 1.0); let a1 = 1.0 - (1.0 - a1).powi(2);
                let b = Rect::from_min_size(pos2(right - (n - i) as f32 * 34.0 + 2.0, r.top() + 31.0), Vec2::splat(32.0));
                let q = if hot { let q = ui.interact(b, ids[i], Sense::click()).on_hover_cursor(if *dis { CursorIcon::Default } else { CursorIcon::PointingHand }); q.widget_info(|| WidgetInfo::labeled(Role::Button, !dis, *tip)); Some(q) } else { None };
                let over = q.as_ref().is_some_and(|q| q.hovered() || q.has_focus()); let col = if over && !dis { if matches!(a, Act::Archive | Act::Remove) { t.err } else { t.ink } } else { t.mut_() }; let f = a1 * if *dis { 0.3 } else { 1.0 };
                let b2 = b.translate(vec2(10.0 * (1.0 - a1), 0.0));
                if over && !dis { p.add(t.shadow(t.sh1).as_shape(b2, CornerRadius::same(8))); p.rect_filled(b2, 8, t.raise); }
                icon_at(&p, b2.shrink(8.0), ic, alpha(col, f * o));
                if over { p.text(pos2(right, r.top() + 20.0), Align2::RIGHT_CENTER, *tip, font_w(11.0, 500), c(t.mut_())); }
                if let Some(q) = q { if q.has_focus() { focus_ring(&p, b, 8); } if q.clicked() { res = Some(Some(*a)); } if hot { self.name(format!("{tip}:{}", e.name), b); } }
            }
        }
        if resp.has_focus() { p.rect_stroke(r.shrink(2.0), 8, Stroke::new(2.0, alpha(t.acc, 0.7)), StrokeKind::Middle); }
        if res.is_none() && resp.clicked() { res = Some(None); }
        res
    }
    fn act(&mut self, a: Option<Act>, path: &str, name: &str, cx: &mut HomeCx, out: &mut Vec<HomeAction>) {
        let i = self.info.get(&key(path)).cloned(); let gone = i.as_ref().is_some_and(|i| !i.ok); let i = i.unwrap_or_default(); let mut toast = |s: String| out.push(HomeAction::Toast(s));
        match a {
            None if gone => self.relocate(path, true),
            None if self.arch => toast("Restore the project to open it again.".into()),
            None => out.push(HomeAction::Open(paths::norm(&paths::expand(path)))),
            Some(Act::Pdf) => match i.pdf { None => toast("No PDF built yet".into()), Some(f) => { let s = self.sys.clone(); let n: String = safe_name(name); self.jobs.spawn(move || Msg::Saved(save_pdf(&s, &f, &n))); } },
            Some(Act::Dir) => out.push(HomeAction::ShowFolder(paths::norm(&paths::expand(path)))),
            Some(Act::Web) => match i.overleaf { Some(id) if id.chars().all(|c| c.is_ascii_alphanumeric()) => out.push(HomeAction::Url(format!("https://www.overleaf.com/project/{id}"))), _ => toast("Not linked to Overleaf".into()) },
            Some(Act::Copy) => { self.copy = Some(Copy { path: path.into(), name: format!("{name} copy"), err: String::new(), n: None, ready: false, select: true }); let p = path.to_string(); self.jobs.spawn(move || Msg::CopyName(list::copy_name(&p))); }
            Some(Act::Archive) => { list::archive(cx.settings, path); out.push(HomeAction::Save); out.push(HomeAction::Toast(format!("\"{name}\" archived. Its files stay on disk."))); }
            Some(Act::Restore) => { list::restore(cx.settings, path); out.push(HomeAction::Save); out.push(HomeAction::Toast(format!("\"{name}\" is back in the list."))); }
            Some(Act::Locate) => self.relocate(path, true),
            Some(Act::Remove) => { list::remove(cx.settings, path); out.push(HomeAction::Save); }
        }
    }

    fn poll(&mut self, cx: &mut HomeCx, out: &mut Vec<HomeAction>) {
        for m in self.jobs.poll() { match m {
            Msg::Info(k, i) => { self.info.insert(k, i); }
            Msg::Tex(t) => self.tex = t,
            Msg::Saved(Ok(None)) => {} Msg::Saved(Ok(Some(n))) => out.push(HomeAction::Toast(format!("PDF saved: {n}"))), Msg::Saved(Err(e)) => out.push(HomeAction::Toast(format!("Could not save the PDF: {e}"))),
            Msg::CopyName(n) => if let Some(c) = &mut self.copy && !c.ready { c.ready = true; c.name = n; c.select = true; },
            Msg::Copied(n) => if let Some(c) = &mut self.copy && c.n.is_some() { c.n = Some(n); },
            Msg::CopyDone(Err(e)) => if let Some(c) = &mut self.copy { c.err = e; c.n = None; c.select = true; },
            Msg::CopyDone(Ok((p, n))) => { self.copy = None; let last = cx.settings.last.clone(); list::add_recent(cx.settings, &p); cx.settings.last = last; self.asked.remove(&key(&p)); out.push(HomeAction::Save); out.push(HomeAction::Toast(format!("Copied to {} ({n} files)", paths::tilde(&p)))); }
            Msg::Gone(old, true, _) => { let open = self.checking.take().is_some_and(|c| c.1); self.asked.remove(&key(&old)); if open { out.push(HomeAction::Open(old)); } }
            Msg::Gone(old, false, sug) => if let Some((_, open)) = self.checking.take() { self.reloc = Some(Reloc { old, sug, err: String::new(), busy: false, open }); },
            Msg::Picked(p) => if let Some(r) = &mut self.reloc { r.busy = false; if let Some(p) = p { self.take(p); } },
            Msg::Checked(p, ok) => { let Some(r) = &mut self.reloc else { continue }; r.busy = false;
                if !ok { r.err = format!("No LaTeX document (\\documentclass) found in {}.", paths::tilde(&p)); continue; }
                let r = self.reloc.take().unwrap(); let arch = list::archived(cx.settings).iter().any(|x| paths::same(x, &r.old));
                list::relocate(cx.settings, &r.old, &p); self.asked.clear(); out.push(HomeAction::Save); out.push(HomeAction::Toast(format!("\"{}\" now points to {}", util::base_name(&r.old), paths::tilde(&p)))); if r.open && !arch { out.push(HomeAction::Open(p)); } }
        } }
        if self.reloc.is_none() && self.checking.is_none() && !cx.covered && let Some((p, open)) = self.queue.pop_front() {
            let old = paths::norm(&paths::expand(&p)); self.checking = Some((old.clone(), open)); let mut known = list::archived(cx.settings); known.extend(cx.settings.recent.iter().map(|r| r.path.clone()));
            self.jobs.spawn(move || { let there = Path::new(&old).is_dir(); let s = if there { vec![] } else { list::siblings(&old, &known) }; Msg::Gone(old, there, s) });
        }
    }
    fn take(&mut self, p: String) { if let Some(r) = &mut self.reloc { r.busy = true; r.err.clear(); self.jobs.spawn(move || { let ok = list::is_project(Path::new(&p)); Msg::Checked(p, ok) }); } }

    fn copy_dlg(&mut self, ctx: &Context) {
        let Some(c) = &mut self.copy else { return }; let t = th(ctx); let busy = c.n.is_some(); let (mut close, mut go) = (false, false);
        let parent = paths::tilde(&paths::norm(paths::expand(&c.path).parent().unwrap_or(Path::new("/"))));
        let (_, cl) = frame::show(ctx, "home-copy", frame::SMALL, |d| small(d.ui, |ui| {
            title(ui, "Copy project"); frame::para(ui, "Name of the copy", font(12.0), t.mut_(), 17.4); ui.add_space(5.0);
            if d.fresh || std::mem::take(&mut c.select) { frame::select_all(ctx, "copy-name", &c.name); }
            let w = ui.available_width(); let r = frame::inp_w(ui, "copy-name", &mut c.name, "", w, !busy); if r.changed() { c.ready = true; } go |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.add_space(12.0); let s = format!("Created in {parent}. Overleaf link and build files are not copied."); let g = elided(ui.painter(), &s, font(11.5), t.mut_(), w); ui.label(g).on_hover_text(&parent);
            ui.add_space(12.0); error(ui, &c.err); ui.add_space(12.0);
            let l = match c.n { None => "Copy".to_string(), Some(0) => "Copying…".into(), Some(n) => format!("Copying… {n}") };
            match frame::buttons(ui, &[B::new("Cancel").enabled(!busy), B::pri(&l).enabled(!busy)], w, false) { Some(0) => close = true, Some(1) => go = true, _ => {} }
            false
        }));
        if go && !busy { c.n = Some(0); c.err.clear(); let (p, n) = (c.path.clone(), c.name.clone()); self.jobs.spawn_with(move |tx| { let mut t0 = std::time::Instant::now(); let r = list::copy_project(&p, &n, |k| if t0.elapsed() > Duration::from_millis(60) { t0 = std::time::Instant::now(); tx.send(Msg::Copied(k)); }); tx.send(Msg::CopyDone(r)); }); }
        else if (close || cl.any()) && !busy { self.copy = None; frame::fade_out(ctx, "home-copy"); }
    }
    fn reloc_dlg(&mut self, ctx: &Context, cx: &mut HomeCx, out: &mut Vec<HomeAction>) {
        let Some(r) = &self.reloc else { return }; let t = th(ctx); let (mut hit, mut sug) = (None, None); let name = util::base_name(&r.old).to_string();
        let (_, cl) = frame::show(ctx, "home-reloc", frame::SMALL, |d| small(d.ui, |ui| {
            title(ui, "Project folder not found"); let w = ui.available_width();
            frame::para_colored(ui, &[(&format!("*{}*", name.replace('*', "∗")), t.ink), (" is no longer at ", t.ink), (&paths::tilde(&r.old).replace('*', "∗"), t.mut_()), (". If you moved or renamed the folder, choose its new location. Your settings for this project move with it.", t.ink)], font(13.0), 19.5);
            ui.add_space(12.0);
            if !r.sug.is_empty() {
                frame::para(ui, "Renamed? Folders next to the old one:", font(12.0), t.mut_(), 17.4); ui.add_space(6.0);
                ScrollArea::vertical().max_height(190.0).show(ui, |ui| for s in &r.sug {
                    let (q, resp) = ui.allocate_exact_size(vec2(w, 33.0), Sense::click()); ui.add_space(4.0); let h = resp.hovered(); let p = ui.painter(); p.rect(q, 8, t.field, Stroke::new(1.0, if h { alpha(t.acc, 0.5) } else { t.line }), StrokeKind::Inside); if h { p.rect_filled(q, 8, t.hov); }
                    icon_at(p, Rect::from_center_size(pos2(q.left() + 18.0, q.center().y), Vec2::splat(15.0)), icons::FOLDER, t.mut_()); let n = util::base_name(s); let g = elided(p, n, font(13.0), t.ink, w - 46.0); p.galley(pos2(q.left() + 34.0, q.center().y - g.size().y / 2.0), g, t.ink);
                    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, n)); if resp.has_focus() { focus_ring(p, q, 8); } if resp.clicked() { sug = Some(s.clone()); } resp.on_hover_text(s);
                }); ui.add_space(8.0);
            }
            error(ui, &r.err); ui.add_space(12.0);
            hit = frame::buttons(ui, &[B::new("Remove from list").left(), B::new("Cancel"), B::pri("Choose folder…").focus()], w, d.fresh); false
        }));
        let (busy, old) = (r.busy, r.old.clone());
        if busy { return; }
        if let Some(s) = sug { self.take(s); }
        else if hit == Some(2) { self.reloc.as_mut().unwrap().busy = true; let s = self.sys.clone(); self.jobs.spawn(move || Msg::Picked(s.pick(&Pick::Folder { title: format!("New location of \"{name}\""), start: list::nearest_dir(&old) }).map(|p| paths::norm(&p)))); }
        else if hit == Some(0) { list::remove(cx.settings, &old); out.push(HomeAction::Save); }
        if matches!(hit, Some(0 | 1)) || cl.any() { self.reloc = None; frame::fade_out(ctx, "home-reloc"); }
    }
}
trait Pipe: Sized { fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R { f(self) } }
impl<T> Pipe for T {}
fn small(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> bool) -> bool { Frame::NONE.inner_margin(21).show(ui, |ui| { let w = ui.available_width(); ui.set_width(w); add(ui) }).inner }
fn title(ui: &mut Ui, s: &str) { frame::para(ui, s, font_w(17.0, 700), th(ui.ctx()).ink, 24.6); ui.add_space(12.0); }
fn error(ui: &mut Ui, s: &str) { let c = th(ui.ctx()).err; frame::para(ui, if s.is_empty() { " " } else { s }, font(12.0), c, 17.4); }
fn safe_name(n: &str) -> String { let mut o = String::new(); for c in n.chars() { if "\\/:*?\"<>|".contains(c) { if !o.ends_with('_') { o.push('_'); } } else { o.push(c); } } o }
fn save_pdf(s: &Sys, from: &Path, name: &str) -> Result<Option<String>, String> {
    let Some(mut to): Option<PathBuf> = s.pick(&Pick::Save { title: "Download PDF".into(), start: paths::home().join("Downloads"), name: format!("{name}.pdf"), kind: "PDF".into(), ext: vec!["pdf".into()] }) else { return Ok(None) };
    if to.extension().is_none() { to.set_extension("pdf"); }
    let b = rc_core::fsio::read(from).map_err(|e| e.to_string())?; rc_core::fsio::write(&to, &b).map_err(|e| e.to_string())?;
    Ok(Some(to.file_name().unwrap_or_default().to_string_lossy().into_owned()))
}
fn update_row(u: &Status, t: &Theme) -> Option<(String, Color32, bool)> {
    if u.unsupported.is_some() { return None; }
    Some(match u.state { State::Idle | State::Latest => ("Up to date".into(), t.ok, false), State::Checking => ("Checking for updates…".into(), t.acc, true), State::Available => (format!("Update {} available", u.version), t.warn, false), State::Downloading => (format!("Downloading update {}%", u.percent), t.acc, true), State::Ready => ("Update ready, restart to install".into(), t.warn, false), State::Error => ("Update check failed".into(), t.err, false) })
}
/// `@keyframes pulse`, at most 30 frames a second and only while something runs.
fn pulse(ctx: &Context) -> f32 { ctx.request_repaint_after(Duration::from_millis(33)); let x = ctx.input(|i| i.time).fract() as f32; 1.0 - 0.7 * (0.5 - 0.5 * (x * std::f32::consts::TAU).cos()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates() {
        let at = |s: &str| s.parse::<jiff::civil::DateTime>().unwrap().to_zoned_datetime(jiff::tz::TimeZone::system()).unwrap().timestamp().as_millisecond() as f64;
        let now = at("2026-12-24T10:00"); let f = |s| fmt_date(at(s), now);
        assert_eq!(["2026-12-24T09:05", "2026-12-23T23:59", "2026-12-21T08:00", "2026-12-10T08:00", "2025-12-30T08:00"].map(f), ["Today, 09:05", "Yesterday, 23:59", "Mon, 21 Dec", "10 Dec", "30 Dec 2025"]);
        assert_eq!(fmt_date(0.0, now), ""); assert_eq!(fmt_time(at("2026-12-23T04:23")), "23 Dec 2026, 04:23");
    }
    #[test]
    fn pdf_names() { assert_eq!(safe_name("a/b::c"), "a_b_c"); }
}
