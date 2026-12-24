//! The PDF pane. One [`PdfView`] per project; it can be shown in the pane, as an editor tab, or in its own window
//! (same object, other [`Mode`]), and with [`PdfView::file`] it shows a PDF file of the project as an editor tab.
//!
//! ```ignore
//! let mut pdf = PdfView::new(ctx);
//! pdf.set_references(&settings.pdf_refs[dir]);                 // tabs, loaded when first shown
//! // rc_tex::CompileEvent::Pdf(p):   never blocks, position and zoom stay, no flicker
//! pdf.show_pdf(rc_pdf::Source::Bytes(p.data));
//! // every frame in which it is visible (hidden: just do not call it; only the newest build is kept):
//! for a in pdf.ui(ui, &PdfCx { mode: Mode::Pane, project: "Thesis", .. }) { match a { … } }
//! // Ctrl+F: pdf.open_search();  F5: pdf.reload_current();  SyncTeX: pdf.show_position(page, y);
//! ```
mod doc;
mod icons;
mod layer;

pub use doc::{DocAction, DocView};
pub use rc_pdf::{Source, WordHint};
use egui::*;
use rc_core::settings::PdfRef;
use rc_pdf::OpenError;
use rc_ui::{alpha, elided, font, font_w, icon_btn, th, Menu, MenuItem};
use std::{collections::BTreeMap, path::PathBuf, sync::atomic::{AtomicU64, Ordering}, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode { /// pane of the main window, or tab inside the editor: toolbar, tabs, search
    #[default] Pane, /// own window: other toolbar, only the compiled PDF
    Window, /// a PDF file opened from the file tree: no toolbar
    File }
/// What the pane says while there is no PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Empty { NoProject, Compiling, #[default] NoPdf }

/// Read-only facts from the app for one frame.
pub struct PdfCx<'a> {
    pub mode: Mode, /// name of the project ("" = none open)
    pub project: &'a str, pub empty: Empty,
    /// numbers for the badge at "Logs"
    pub errors: usize, pub warnings: usize, pub log_open: bool,
    /// the user pressed a key in the editor less than 350 ms ago: a new build is shown after the pause (at most 3 s later)
    pub typing: bool,
    /// PDF files are being dragged over the pane (dashed outline); pass dropped ones to [`PdfView::open_reference`]
    pub file_drop: bool,
    /// `settings.tab_colors[project folder]`: `p:<path>` → `#rrggbb`
    pub colors: Option<&'a BTreeMap<String, String>>,
    /// path of the compiled PDF, only named in the message when the PDF library is missing
    pub pdf_path: &'a str,
}
impl Default for PdfCx<'_> { fn default() -> Self { PdfCx { mode: Mode::Pane, project: "", empty: Empty::NoPdf, errors: 0, warnings: 0, log_open: false, typing: false, file_drop: false, colors: None, pdf_path: "" } } }

/// What the app has to do.
#[derive(Clone, Debug)]
pub enum PdfAction {
    /// double-click or "Jump to source here" (then without `hint`): page 1-based, points from the top left, for `rc_tex::inverse`
    Sync { page: u32, x: f32, y: f32, hint: Option<WordHint> },
    /// open http(s)/mailto in the browser (other schemes are filtered out)
    OpenUrl(String),
    /// "Open another PDF": file dialog "Open a PDF to read" (several files, starts in Documents) → [`PdfView::open_reference`]
    PickPdf,
    /// save [`PdfView::references`] in `settings.pdf_refs[project folder]`
    RefsChanged,
    /// colour for a tab, `None` = no colour: `settings.tab_colors[project folder][key]`
    SetColor { key: String, color: Option<&'static str> },
    PopOut, BackToMain, Download, Recompile, CleanBuild, ToggleLogs,
    /// load the compiled PDF again even if its time stamp did not change, toast "PDF reloaded"
    ReloadMain,
    /// default viewer / file manager; `None` = the compiled PDF
    OpenExternal(Option<PathBuf>), Reveal(Option<PathBuf>),
    Toast(String),
    /// the handle "PDF" is being dragged (`drag_started`, `dragged`, `drag_stopped` of the response)
    Grip(Response),
    /// the mouse was pressed on the pages: this pane is now the one in use
    Focused,
}
/// A tab for lists such as Ctrl+Tab. `id` 0 is the compiled PDF.
#[derive(Clone, Debug, PartialEq)]
pub struct TabInfo { pub id: u32, pub label: String, pub path: String, /// key in `tab_colors` ("" for the compiled PDF, which is always green)
    pub color_key: String }

/// Colours offered for tabs (`TABCOL`); green stays reserved for the compiled PDF.
pub const TAB_COLORS: [(&str, &str); 7] = [("Blue", "#4f8cff"), ("Orange", "#f0883e"), ("Purple", "#a371f7"), ("Pink", "#db61a2"), ("Yellow", "#d4a72c"), ("Red", "#e5534b"), ("Gray", "#8b949e")];
const REVEAL: &str = if cfg!(windows) { "Show in Explorer" } else if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in file manager" };

struct Ref { id: u32, path: String, name: String, page: u32, view: Option<DocView>, /// F5: say "Reloaded …" when done
    say: bool }
impl Ref { fn label(&self) -> &str { let n = &self.name; if n.len() > 4 && n.is_char_boundary(n.len() - 4) && n[n.len() - 4..].eq_ignore_ascii_case(".pdf") { &n[..n.len() - 4] } else { n } } fn key(&self) -> String { format!("p:{}", if self.path.is_empty() { &self.name } else { &self.path }) } }
#[derive(Clone, Debug)]
enum M { Act(PdfAction), ZoomIn, ZoomOut, Fit, Find, ReloadRef(u32), Back, Close(u32), Copy(String), None }

pub struct PdfView {
    ctx: Context, uid: u64, main: DocView, refs: Vec<Ref>, cur: u32, last_id: u32, /// a new build came while another PDF is shown
    fresh: bool,
    search: bool, query: String, focus: bool, typed: Option<f64>, menu: Option<Menu<M>>, page_edit: Option<String>, file: Option<PathBuf>, mode: Mode,
    bar_w: f32, pages: Vec<u32>, checked: f64, out: Vec<PdfAction>,
}
impl PdfView {
    pub fn new(ctx: &Context) -> PdfView {
        static N: AtomicU64 = AtomicU64::new(1);
        PdfView { ctx: ctx.clone(), uid: N.fetch_add(1, Ordering::Relaxed), main: DocView::new(ctx), refs: vec![], cur: 0, last_id: 0, fresh: false, search: false, query: String::new(), focus: false, typed: None, menu: None, page_edit: None, file: None, mode: Mode::Pane, bar_w: 0.0, pages: vec![], checked: 0.0, out: vec![] }
    }
    /// A PDF file for an editor tab ([`Mode::File`]); reloads by itself when the file changes.
    pub fn file(ctx: &Context, path: PathBuf) -> PdfView { let mut v = Self::new(ctx); v.main.set_watching(true); v.main.load(Source::Path(path.clone())); v.file = Some(path); v }
    /// The compiled PDF: first or new build. Position, zoom and search stay; the old pages are visible until the new ones are drawn.
    pub fn show_pdf(&mut self, src: Source) { if self.cur != 0 { self.fresh = true; } self.main.load(src); }
    /// Another project or no PDF: shows the empty state again.
    pub fn clear(&mut self) { self.main.clear(); }
    pub fn has_pdf(&self) -> bool { self.main.has_doc() }
    /// The document in front.
    pub fn view(&self) -> &DocView { self.refs.iter().find(|r| r.id == self.front()).and_then(|r| r.view.as_ref()).unwrap_or(&self.main) }
    pub fn view_mut(&mut self) -> &mut DocView { let id = self.front(); match self.refs.iter_mut().find(|r| r.id == id).and_then(|r| r.view.as_mut()) { Some(v) => v, None => &mut self.main } }
    fn wake(&self) { self.view().wake(); }
    fn front(&self) -> u32 { if self.mode == Mode::Window { 0 } else { self.cur } }
    /// Forward search: page 1-based, `y` in points from the top (`rc_tex::PdfPos`). Brings the compiled PDF to the front.
    pub fn show_position(&mut self, page: u32, y: f32) { self.switch(0); self.main.show_position(page as usize, y); }

    // ---- reference PDFs ----
    pub fn set_references(&mut self, l: &[PdfRef]) { self.refs.clear(); self.cur = 0; self.fresh = false; for r in l { self.last_id += 1; self.refs.push(Ref { id: self.last_id, path: r.path.clone(), name: if r.name.is_empty() { rc_core::util::base_name(&r.path).into() } else { r.name.clone() }, page: r.page.max(1), view: None, say: false }); } self.pages = self.ref_pages(); }
    /// To be saved: order and page of every reference PDF.
    pub fn references(&self) -> Vec<PdfRef> { self.refs.iter().map(|r| PdfRef { path: r.path.clone(), name: r.name.clone(), page: r.page_now() }).collect() }
    fn ref_pages(&self) -> Vec<u32> { self.refs.iter().map(Ref::page_now).collect() }
    /// Opens a PDF as a tab and shows it; one that is open already is only brought to the front.
    pub fn open_reference(&mut self, path: &str) {
        let path = path.replace('\\', "/");
        let id = match self.refs.iter().find(|r| rc_core::paths::same(&r.path, &path)) { Some(r) => r.id, None => { self.last_id += 1; self.refs.push(Ref { id: self.last_id, name: rc_core::util::base_name(&path).into(), path, page: 1, view: None, say: false }); self.out.push(PdfAction::RefsChanged); self.last_id } };
        self.switch(id);
    }
    pub fn tabs(&self, project: &str) -> Vec<TabInfo> { std::iter::once(TabInfo { id: 0, label: if project.is_empty() { "Project".into() } else { project.into() }, path: String::new(), color_key: String::new() }).chain(self.refs.iter().map(|r| TabInfo { id: r.id, label: r.label().into(), path: r.path.clone(), color_key: r.key() })).collect() }
    pub fn current(&self) -> u32 { self.cur }
    pub fn switch(&mut self, id: u32) {
        let id = if self.refs.iter().any(|r| r.id == id) { id } else { 0 }; if id == self.cur { return; }
        self.close_search(); for r in &mut self.refs { if let Some(v) = &mut r.view { v.set_watching(r.id == id); } }
        self.cur = id; self.page_edit = None; if id == 0 { self.fresh = false; }
        self.wake();
    }
    pub fn close(&mut self, id: u32) { if self.cur == id { self.switch(0); } let n = self.refs.len(); self.refs.retain(|r| r.id != id); if self.refs.len() != n { self.out.push(PdfAction::RefsChanged); } self.wake(); }
    /// F5 while the PDF is in use. The compiled PDF is read by the app ([`PdfAction::ReloadMain`]).
    pub fn reload_current(&mut self) { if self.cur == 0 && self.file.is_none() { self.out.push(PdfAction::ReloadMain); } else if self.cur == 0 { self.main.reload(); } else { self.reload_ref(self.cur); } self.wake(); }
    fn reload_ref(&mut self, id: u32) { if let Some(r) = self.refs.iter_mut().find(|r| r.id == id) && let Some(v) = &mut r.view { r.say = true; v.reload(); } }

    // ---- search ----
    /// Ctrl+F: opens the bar with a one-line selection as the text.
    pub fn open_search(&mut self) {
        if let Some(s) = self.view().selected_text() { let s = s.trim().to_string(); if !s.is_empty() && !s.contains('\n') { self.query = s; } }
        self.search = true; self.focus = true; if !self.query.is_empty() { let q = self.query.clone(); self.view_mut().search(&q, false); } self.wake();
    }
    pub fn close_search(&mut self) { if self.search { self.search = false; self.typed = None; self.view_mut().close_find(); } }
    pub fn search_open(&self) -> bool { self.search }

    // ---- frame ----
    /// Fills the rest of `ui`.
    pub fn ui(&mut self, ui: &mut Ui, cx: &PdfCx) -> Vec<PdfAction> {
        let rect = ui.available_rect_before_wrap(); ui.advance_cursor_after_rect(rect); self.mode = cx.mode;
        let mut ui = ui.new_child(UiBuilder::new().id_salt(("rc-pdf", self.uid)).max_rect(rect).layout(Layout::top_down(Align::Min))); let ui = &mut ui; ui.set_clip_rect(rect.intersect(ui.clip_rect())); ui.spacing_mut().item_spacing = Vec2::ZERO;
        let id = Id::unique(("rc-pdf-doc", self.uid)); let now = ui.input(|i| i.time);
        if cx.mode == Mode::Window && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) { self.open_search(); }
        if cx.mode != Mode::File { self.toolbar(ui, cx); }
        if cx.mode == Mode::Pane && !self.refs.is_empty() { self.tab_bar(ui, cx); }
        if self.search { self.search_bar(ui); }
        if let Some(t) = self.typed { if now - t >= 0.12 { self.typed = None; let q = self.query.clone(); self.view_mut().search(&q, false); } else { ui.ctx().request_repaint_after(Duration::from_secs_f64(0.125 - (now - t))); } }
        let area = ui.available_rect_before_wrap(); let front = self.front(); self.main.start = if cx.mode == Mode::Pane { 9.0 } else { 1.0 };
        // a reference PDF is loaded when it is first shown
        let ctx = self.ctx.clone();
        let (view, sync) = match self.refs.iter_mut().find(|r| r.id == front) {
            Some(r) => { if r.view.is_none() { let mut v = DocView::new(&ctx); v.load(Source::Path(r.path.clone().into())); v.set_watching(true); if r.page > 1 { v.go_page(r.page as usize); } r.view = Some(v); } (r.view.as_mut().unwrap(), false) }
            None => (&mut self.main, cx.mode != Mode::File),
        };
        let acts = view.ui(ui, area, id.with(front), sync, cx.typing);
        let (empty, loading, error) = (!view.has_doc(), view.is_loading(), view.error.clone());
        if empty { self.empty(ui, area, cx, front != 0, loading, error); }
        for a in acts { match a {
            DocAction::Sync { page, x, y, hint } => self.out.push(PdfAction::Sync { page, x, y, hint }),
            DocAction::Url(u) => { let l = u.to_ascii_lowercase(); if ["http:", "https:", "mailto:"].iter().any(|s| l.starts_with(s)) { self.out.push(PdfAction::OpenUrl(u)); } }
            DocAction::Pressed => self.out.push(PdfAction::Focused),
            DocAction::Context { pos, at } => self.menu = Some(Menu::new(pos, self.menu_items(cx, Some(at), None))),
            DocAction::Loaded => if let Some(r) = self.refs.iter_mut().find(|r| r.id == front) && std::mem::take(&mut r.say) { let m = format!("Reloaded {}", r.name); self.out.push(PdfAction::Toast(m)); },
            DocAction::Failed(e) => if let Some(r) = self.refs.iter_mut().find(|r| r.id == front) {
                let (say, first, n) = (std::mem::take(&mut r.say), empty, r.name.clone());
                let m = match &e { OpenError::Io(_) => format!("Could not read {n}"), OpenError::Encrypted => format!("{n} is protected by a password"), OpenError::Library(_) => continue, _ => format!("{n} could not be opened as a PDF") };
                if first || say { self.out.push(PdfAction::Toast(m)); } if first { self.close(front); }
            },
        } }
        if cx.file_drop { let r = area.shrink(8.0); let p = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()]; ui.painter().extend(Shape::dashed_line(&p, Stroke::new(2.0, th(&ctx).acc), 6.0, 4.0)); }
        if let Some(m) = &mut self.menu && let Some(r) = m.show(&ctx) { self.menu = None; if let rc_ui::menu::MenuResult::Chosen(m) = r { self.choose(m); } }
        // remember where the user is reading, at most every 5 s
        if now - self.checked >= 5.0 { self.checked = now; let p = self.ref_pages(); if p != self.pages { self.pages = p; self.out.push(PdfAction::RefsChanged); } } else if front != 0 && self.ref_pages() != self.pages { ctx.request_repaint_after(Duration::from_secs_f64(5.0 - (now - self.checked))); }
        std::mem::take(&mut self.out)
    }
    fn choose(&mut self, m: M) { match m {
        M::Act(a) => self.out.push(a), M::ZoomIn => self.view_mut().zoom_by(1.15), M::ZoomOut => self.view_mut().zoom_by(1.0 / 1.15), M::Fit => self.view_mut().fit_width(), M::Find => self.open_search(),
        M::ReloadRef(i) => { if self.refs.iter().any(|r| r.id == i && r.view.is_none()) { self.switch(i); } else { self.reload_ref(i); } } M::Back => self.switch(0), M::Close(i) => self.close(i),
        M::Copy(s) => { self.ctx.copy_text(s); self.out.push(PdfAction::Toast("Copied".into())); } M::None => {}
    } }
    /// The menu of the old app. `page`: the right click was in the page area (and where); `tab`: it was on this tab.
    fn menu_items(&self, cx: &PdfCx, page: Option<Option<(u32, f32, f32)>>, tab: Option<u32>) -> Vec<MenuItem<M>> {
        use MenuItem as I; let on_page = page.flatten(); let zoom = || vec![I::new("Zoom in", M::ZoomIn), I::new("Zoom out", M::ZoomOut), I::new("Fit width", M::Fit), I::new("Find in PDF…", M::Find)];
        if cx.mode == Mode::File { let mut v = zoom(); let p = self.file.clone(); v.extend([I::Sep, I::new("Open PDF in default viewer", M::Act(PdfAction::OpenExternal(p.clone()))), I::new(REVEAL, M::Act(PdfAction::Reveal(p)))]); return v; }
        let id = tab.unwrap_or(self.front());
        if let Some(r) = self.refs.iter().find(|r| r.id == id) {
            let mut v = vec![]; if on_page.is_some() { v.extend(zoom()); v.push(I::Sep); }
            v.extend([I::new("Reload from disk", M::ReloadRef(id)).accel("F5"), I::new("Open another PDF…", M::Act(PdfAction::PickPdf)), I::new("Back to my PDF", M::Back), I::new("Close this PDF", M::Close(id)), I::Sep,
                I::new("Open PDF in default viewer", M::Act(PdfAction::OpenExternal(Some((&r.path).into())))), I::new(REVEAL, M::Act(PdfAction::Reveal(Some((&r.path).into())))), I::new("Copy path", M::Copy(if cfg!(windows) { r.path.replace('/', "\\") } else { r.path.clone() }))]);
            if tab.is_some() { let key = r.key(); let c = cx.colors.and_then(|c| c.get(&key)).map_or("", String::as_str);
                let mut s: Vec<_> = TAB_COLORS.iter().map(|(n, h)| I::new(*n, M::Act(PdfAction::SetColor { key: key.clone(), color: Some(h) })).checked(c == *h)).collect(); s.extend([I::Sep, I::new("No color", M::Act(PdfAction::SetColor { key, color: None })).checked(c.is_empty())]);
                v.extend([I::Sep, I::sub("Change color", s)]); }
            return v;
        }
        let mut v = vec![]; let has = self.main.has_doc();
        if tab.is_some() { v.extend([I::new("Compiled PDF — always green", M::None).enabled(false), I::Sep]); }
        if let Some((page, x, y)) = on_page { v.extend([I::new("Jump to source here", M::Act(PdfAction::Sync { page, x, y, hint: None })), I::Sep]); }
        v.extend(zoom()); v.extend([I::Sep, I::new("Reload PDF", M::Act(PdfAction::ReloadMain)).accel("F5")]);
        if cx.mode == Mode::Pane { v.push(I::new("Open another PDF…", M::Act(PdfAction::PickPdf))); if self.cur != 0 { v.extend([I::new("Back to my PDF", M::Back), I::new("Close this PDF", M::Close(self.cur))]); } }
        v.extend([I::Sep, I::new("Download PDF…", M::Act(PdfAction::Download)).enabled(has), I::new("Open PDF in default viewer", M::Act(PdfAction::OpenExternal(None))).enabled(has), I::new("Show PDF in folder", M::Act(PdfAction::Reveal(None))).enabled(has),
            I::Sep, I::new("Recompile", M::Act(PdfAction::Recompile)), I::new("Clean build (recompile from scratch)", M::Act(PdfAction::CleanBuild)), I::new(if cx.log_open { "Hide logs" } else { "Show logs" }, M::Act(PdfAction::ToggleLogs))]);
        v
    }
    fn toolbar(&mut self, ui: &mut Ui, cx: &PdfCx) {
        let t = th(ui.ctx()); let win = cx.mode == Mode::Window; let (pad, gap) = if win { (10.0, 4.0) } else { (8.0, 3.0) };
        let w = ui.available_width(); let over = self.bar_w + 2.0 * pad + 8.0 + 2.0 * gap > w + 0.5;
        let h = match (win, over) { (true, _) => 44.0, (_, true) => 43.0, _ => 40.0 };
        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click()); ui.painter().rect_filled(r, 0, if win { rc_ui::mix(Color32::from_rgb(t.bar.r(), t.bar.g(), t.bar.b()), t.bg, 1.0) } else { t.side }); if win { ui.painter().rect_filled(r, 0, t.panel); }
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, t.line));
        if resp.secondary_clicked() && let Some(p) = resp.interact_pointer_pos() && !win { self.menu = Some(Menu::new(p, self.menu_items(cx, None, None))); }
        let inner = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - 1.0 - if over { 4.0 } else { 0.0 }));
        let mut ui = ui.new_child(UiBuilder::new().id_salt("bar").max_rect(inner).layout(Layout::left_to_right(Align::Center)));
        ui.spacing_mut().item_spacing = vec2(gap, 0.0); ui.style_mut().always_scroll_the_only_direction = true; ui.set_clip_rect(inner.intersect(ui.clip_rect()));
        let s = ScrollArea::horizontal().scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink([false, false]).show(&mut ui, |ui| ui.horizontal_centered(|ui| {
            ui.set_height(inner.height()); ui.add_space(pad - if win { 0.0 } else { 4.0 }); let x0 = ui.cursor().left();
            let main = self.front() == 0; let v = self.view(); let (has, scale, page, pages) = (v.has_doc(), v.scale(), v.page(), v.pages());
            if win { let g = elided(ui.painter(), if cx.project.is_empty() { "PDF" } else { cx.project }, font_w(12.5, 700), t.ink, 240.0); let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover()); ui.painter().galley(r.min, g, t.ink); ui.add_space(8.0); }
            else { let r = grip(ui, "PDF", "Drag to move the PDF — onto the editor to make it a tab, outside the window to open it in its own window"); if r.drag_started() || r.dragged() || r.drag_stopped() { self.out.push(PdfAction::Grip(r)); } ui.add_space(4.0); }
            if icon_btn(ui, icons::MINUS, false, "Zoom out").clicked() { self.view_mut().zoom_by(1.0 / 1.15); }
            let (r, _) = ui.allocate_exact_size(vec2(46.0, 18.0), Sense::hover()); ui.painter().text(r.center(), Align2::CENTER_CENTER, if has { format!("{}%", (scale * 100.0).round()) } else if win { "—".into() } else { "Fit".into() }, font(12.0), t.mut_());
            if icon_btn(ui, rc_ui::icons::PLUS, false, "Zoom in").clicked() { self.view_mut().zoom_by(1.15); }
            if ghost(ui, "Fit width", None, "").clicked() { self.view_mut().fit_width(); }
            if win && ghost(ui, "Whole page", None, "").clicked() { self.view_mut().fit_page(); }
            self.page_field(ui, page, pages);
            let left = ui.cursor().left() - x0; let space = ui.cursor().left();
            // the free space goes between the two groups; the width of the right one is known from the last frame
            ui.add_space(0.0f32.max(w - 2.0 * pad - self.bar_w - gap + if win { 0.0 } else { 4.0 }).max(8.0 + 2.0 * gap)); let x1 = ui.cursor().left(); debug_assert!(x1 >= space);
            if !win && icon_btn(ui, icons::ADD, false, "Open another PDF here to read next to yours — switch with the tabs").clicked() { self.out.push(if cx.project.is_empty() { PdfAction::Toast("Open a project first".into()) } else { PdfAction::PickPdf }); }
            if icon_btn(ui, icons::SEARCH, false, if win { "Search (Ctrl+F)" } else { "Search in the PDF (Ctrl+F while the PDF is active)" }).clicked() { if self.search { self.close_search(); } else { self.open_search(); } }
            if win && ghost(ui, "Recompile", None, "Recompile").clicked() { self.out.push(PdfAction::Recompile); }
            let badge = if win { None } else if cx.errors > 0 { Some((cx.errors, t.err)) } else if cx.warnings > 0 { Some((cx.warnings, t.warn)) } else { None };
            if ghost(ui, "Logs", badge, if win { "Logs & issues (in the main window)" } else { "Logs & issues (Ctrl+L)" }).clicked() { self.out.push(PdfAction::ToggleLogs); }
            if !win && main && icon_btn(ui, icons::POPOUT, false, "Open the PDF in its own window (e.g. for a second screen)").clicked() { self.out.push(PdfAction::PopOut); }
            if main && icon_btn(ui, icons::DOWNLOAD, false, "Download PDF (save a copy)").clicked() { self.out.push(PdfAction::Download); }
            if icon_btn(ui, icons::EXTERNAL, false, "Open PDF in default viewer").clicked() { let p = self.refs.iter().find(|r| r.id == self.front()).map(|r| PathBuf::from(&r.path)); self.out.push(PdfAction::OpenExternal(p)); }
            if win && ghost(ui, "Back to main window", None, "Put the PDF back into the main window").clicked() { self.out.push(PdfAction::BackToMain); }
            let used = left + (ui.cursor().left() - gap - x1); if (used - self.bar_w).abs() > 0.5 { self.bar_w = used; ui.ctx().request_repaint(); }
            ui.add_space(pad - gap);
        }));
        if over { ui.set_clip_rect(r); thumb(ui.painter(), Rect::from_min_max(pos2(r.left(), r.bottom() - 5.0), pos2(r.right(), r.bottom() - 1.0)).intersect(r), s.state.unclamped_offset().x, s.content_size.x, s.inner_rect.width(), t.line, r); }
    }
    /// `1 / 12`; a click turns it into a field for a page number.
    fn page_field(&mut self, ui: &mut Ui, page: usize, pages: usize) {
        let t = th(ui.ctx()); if pages == 0 { return; }
        if let Some(s) = &mut self.page_edit {
            let (r, _) = ui.allocate_exact_size(vec2(48.0, 23.4), Sense::hover()); ui.painter().rect(r, 8, t.field, Stroke::new(1.0, alpha(t.acc, 0.6)), StrokeKind::Inside);
            let e = ui.put(r.shrink2(vec2(6.0, 2.0)), TextEdit::singleline(s).font(font(12.0)).frame(Frame::NONE).align(Align2::CENTER_CENTER));
            if !e.has_focus() && !e.lost_focus() { e.request_focus(); }
            if e.lost_focus() { let n = s.trim().parse::<usize>().ok(); let ok = ui.input(|i| i.key_pressed(Key::Enter)); self.page_edit = None; if ok && let Some(n) = n { self.view_mut().go_page(n); } }
            return;
        }
        let g = ui.painter().layout_no_wrap(format!("{page} / {pages}"), font(12.0), t.mut_()); let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 23.4), Sense::click());
        ui.painter().rect_filled(r, 8, t.field); ui.painter().galley(r.center() - g.size() / 2.0, g, t.mut_());
        if resp.on_hover_cursor(CursorIcon::Text).on_hover_text("Go to page").clicked() { self.page_edit = Some(String::new()); }
    }
    fn tab_bar(&mut self, ui: &mut Ui, cx: &PdfCx) {
        let t = th(ui.ctx()); let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.4), Sense::hover()); ui.painter().rect_filled(r, 0, t.side); ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, t.line));
        let mut ui = ui.new_child(UiBuilder::new().id_salt("tabs").max_rect(r.shrink2(vec2(0.0, 0.5))).layout(Layout::left_to_right(Align::Center))); ui.spacing_mut().item_spacing = vec2(3.0, 0.0); ui.style_mut().always_scroll_the_only_direction = true;
        let (mut go, mut close) = (None, None); let tabs = self.tabs(cx.project);
        ScrollArea::horizontal().id_salt("t").scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink([false, false]).show(&mut ui, |ui| ui.horizontal_centered(|ui| { ui.set_height(31.0); ui.add_space(6.0);
            for tab in &tabs {
                let (on, main) = (tab.id == self.cur, tab.id == 0); let g = elided(ui.painter(), &tab.label, if on { font_w(12.0, 600) } else { font(12.0) }, Color32::PLACEHOLDER, 230.0 - 28.0 - if main { 0.0 } else { 25.0 });
                let xw = if main { 0.0 } else { 6.0 + 17.0 }; let (r, resp) = ui.allocate_exact_size(vec2(9.0 + 7.0 + 6.0 + g.size().x + xw + 6.0, 23.4), Sense::click());
                let hov = ui.rect_contains_pointer(r); let c = if on || hov { t.ink } else { t.mut_() }; let p = ui.painter();
                if on { p.rect_filled(r, 8, t.sel); } else if hov { p.rect_filled(r, 8, t.hov); }
                let d = pos2(r.left() + 12.5, r.center().y);
                if main { if self.fresh && !on { p.add(Shadow { offset: [0, 0], blur: 8, spread: 1, color: t.ok }.as_shape(Rect::from_center_size(d, Vec2::splat(7.0)), CornerRadius::same(4))); } else { p.circle_filled(d, 5.5, alpha(t.ok, 0.28)); } p.circle_filled(d, 3.5, t.ok); }
                else { p.rect_filled(Rect::from_center_size(d, Vec2::splat(7.0)), 2, cx.colors.and_then(|m| m.get(&tab.color_key)).and_then(|c| Color32::from_hex(c).ok()).unwrap_or(t.mut_())); }
                p.galley(pos2(r.left() + 22.0, r.center().y - g.size().y / 2.0), g, c);
                let tip = if main { "The PDF of this project (built from your LaTeX)".into() } else { rc_core::paths::tilde(&tab.path) };
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip);
                if !main { let x = Rect::from_center_size(pos2(r.right() - 14.5, r.center().y), vec2(17.0, 16.0)); let q = ui.interact(x, resp.id.with("x"), Sense::click()); if q.hovered() { ui.painter().rect_filled(x, 5, t.hov); }
                    ui.painter().text(x.center(), Align2::CENTER_CENTER, "✕", font(11.0), alpha(c, if q.hovered() { 1.0 } else { 0.55 })); if q.on_hover_text("Close").clicked() || resp.middle_clicked() { close = Some(tab.id); } }
                if resp.clicked() { go = Some(tab.id); }
                if resp.secondary_clicked() && let Some(p) = resp.interact_pointer_pos() { self.menu = Some(Menu::new(p, self.menu_items(cx, None, Some(tab.id)))); }
            } ui.add_space(6.0); }));
        if let Some(i) = close { self.close(i); } else if let Some(i) = go { self.switch(i); }
    }
    fn search_bar(&mut self, ui: &mut Ui) {
        let t = th(ui.ctx()); let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.6), Sense::click()); ui.painter().rect_filled(r, 0, t.side); ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, t.line));
        let mut ui = ui.new_child(UiBuilder::new().id_salt("find").max_rect(r.shrink2(vec2(10.0, 0.0))).layout(Layout::left_to_right(Align::Center))); let ui = &mut ui; ui.spacing_mut().item_spacing.x = 6.0;
        let (label, no) = (self.view().find.label(), self.view().find.no_match());
        let w = ((r.width() - 20.0 - 60.0 - 84.0 - 30.0) / 2.0).clamp(60.0, if self.mode == Mode::Window { 280.0 } else { 260.0 });
        let (f, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover()); let id = Id::unique(("rc-pdf-find", self.uid)); let foc = ui.memory(|m| m.has_focus(id));
        if foc { ui.painter().rect_stroke(f.expand(1.5), 10, Stroke::new(3.0, alpha(t.acc, 0.2)), StrokeKind::Middle); }
        ui.painter().rect(f, 9, t.field, Stroke::new(1.0, if no { t.err } else if foc { alpha(t.acc, 0.6) } else { t.line }), StrokeKind::Inside);
        // keys first: Enter would otherwise take the focus away
        let (mut step, mut esc) = (None, false);
        let had = foc || ui.memory(|m| m.had_focus_last_frame(id));     // egui takes the focus away on Esc before we see the key
        if had { ui.input_mut(|i| { if i.consume_key(Modifiers::SHIFT, Key::Enter) { step = Some(true); } else if i.consume_key(Modifiers::NONE, Key::Enter) { step = Some(false); } esc = i.consume_key(Modifiers::NONE, Key::Escape); }); }
        let mut fu = ui.new_child(UiBuilder::new().max_rect(f.shrink2(vec2(10.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
        let out = TextEdit::singleline(&mut self.query).id(id).font(font(14.0)).frame(Frame::NONE).hint_text("Search in PDF").desired_width(f.width() - 20.0).show(&mut fu);
        if std::mem::take(&mut self.focus) { out.response.request_focus(); let mut s = out.state; s.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(self.query.chars().count())))); s.store(ui.ctx(), id); }
        if out.response.changed() { self.typed = Some(ui.input(|i| i.time)); if self.query.is_empty() { self.typed = None; self.view_mut().search("", false); } }
        let (c, _) = ui.allocate_exact_size(vec2(60.0, 18.0), Sense::hover()); ui.painter().text(c.left_center(), Align2::LEFT_CENTER, label, font(12.0), t.mut_());
        if icon_btn(ui, rc_ui::icons::CHEVRON_UP, false, "Previous (Shift+Enter)").clicked() { step = Some(true); }
        if icon_btn(ui, rc_ui::icons::CHEVRON_DOWN, false, "Next (Enter)").clicked() { step = Some(false); }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| if text_x(ui, "Close (Esc)").clicked() { esc = true; });
        // Enter right after typing: search for the new text first
        if let Some(back) = step { if self.typed.take().is_some() { let q = self.query.clone(); self.view_mut().search(&q, false); } else { self.view_mut().find_next(back); } }
        if esc { self.close_search(); }
    }
    fn empty(&mut self, ui: &mut Ui, area: Rect, cx: &PdfCx, is_ref: bool, loading: bool, error: Option<OpenError>) {
        let t = th(ui.ctx()); let mut ui = ui.new_child(UiBuilder::new().id_salt("empty").max_rect(area.shrink(30.0)).layout(Layout::top_down(Align::Center))); let ui = &mut ui; ui.spacing_mut().item_spacing.y = 12.0;
        let line = |ui: &mut Ui, s: &str, z: f32| { ui.add(Label::new(RichText::new(s).font(font(z)).color(t.mut_())).wrap()); }; let mid = |ui: &mut Ui, h: f32| ui.add_space(((ui.available_height() - h) / 2.0).max(0.0));
        if let Some(OpenError::Library(e)) = &error { mid(ui, 60.0); line(ui, &if cx.pdf_path.is_empty() { "The PDF viewer library could not load.".to_string() } else { format!("The PDF viewer library could not load. Your PDF is at {}.", cx.pdf_path) }, 13.5); line(ui, e, 12.0); return; }
        if let (Some(p), Some(e)) = (&self.file, &error) && !loading {
            let p = p.clone(); mid(ui, 80.0); let n = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
            line(ui, &format!("{n} {}", match e { OpenError::Io(_) => "could not be read.", OpenError::Encrypted => "is protected by a password and cannot be shown here.", _ => "could not be opened as a PDF (it may be damaged or still being written)." }), 13.5);
            ui.allocate_ui_with_layout(vec2(260.0, 32.0), Layout::left_to_right(Align::Center), |ui| { if rc_ui::Btn::new("Try again").show(ui).clicked() { self.main.load(Source::Path(p.clone())); } if rc_ui::Btn::ghost("Open in default app").show(ui).clicked() { self.out.push(PdfAction::OpenExternal(Some(p.clone()))); } });
            return;
        }
        let spin = |ui: &mut Ui, s: &str| { mid(ui, 54.0); rc_ui::spinner(ui, 22.0); line(ui, s, 13.5); };
        if is_ref || cx.mode == Mode::File || loading { spin(ui, "Loading…"); } else { match cx.empty {
            Empty::NoProject => { mid(ui, 20.0); line(ui, "No project open.", 13.5); }
            Empty::Compiling => spin(ui, "Compiling…"),
            Empty::NoPdf => { mid(ui, 116.0); rc_ui::icon(ui, icons::PAGE, 56.0, alpha(t.mut_(), 0.55)); line(ui, "The PDF appears here after the first compile.", 13.5); line(ui, "Double-click the PDF to jump to the source line.", 12.0); }
        } }
    }
}
impl Ref { fn page_now(&self) -> u32 { match &self.view { Some(v) if v.has_doc() => v.page() as u32, _ => self.page } } }

/// Drag handle of a pane (`.grip`): six dots and the name.
fn grip(ui: &mut Ui, s: &str, tip: &str) -> Response {
    let t = th(ui.ctx()); let mut j = text::LayoutJob::default(); j.append(s, 0.0, TextFormat { font_id: font_w(11.0, 700), color: Color32::PLACEHOLDER, extra_letter_spacing: 0.66, ..Default::default() }); let g = ui.painter().layout_job(j);
    let (r, resp) = ui.allocate_exact_size(vec2(3.0 + 8.0 + 6.0 + g.size().x + 7.0, 22.0), Sense::click_and_drag()); let hov = resp.hovered() || resp.dragged(); let c = if hov { t.ink } else { t.mut_() };
    if hov { ui.painter().rect_filled(r, 8, t.hov); }
    for y in 0..3 { for x in 0..2 { ui.painter().circle_filled(pos2(r.left() + 5.0 + 4.0 * x as f32, r.center().y - 4.0 + 4.0 * y as f32), 1.2, alpha(c, 0.55)); } }
    ui.painter().galley(pos2(r.left() + 17.0, r.center().y - g.size().y / 2.0), g, c);
    let cur = if resp.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab }; resp.on_hover_cursor(cur).on_hover_text(tip)
}
/// `.btn.ghost` with `min-height:26px;padding:2px 9px` and an optional count badge.
fn ghost(ui: &mut Ui, s: &str, badge: Option<(usize, Color32)>, tip: &str) -> Response {
    let t = th(ui.ctx()); let g = ui.painter().layout_no_wrap(s.into(), font(13.5), t.ink); let b = badge.map(|(n, c)| (ui.painter().layout_no_wrap(n.to_string(), font_w(10.5, 700), Color32::WHITE), c));
    let bw = b.as_ref().map_or(0.0, |b| b.0.size().x + 12.0 + 9.0); let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0 + bw + if s == "Logs" && bw == 0.0 { 6.0 } else { 0.0 }, 26.0), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, 8, t.hov); }
    let x = r.left() + 10.0 + g.size().x; ui.painter().galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, t.ink);
    if let Some((g, c)) = b { let q = Rect::from_min_size(pos2(x + 9.0, r.center().y - 7.5), vec2(g.size().x + 12.0, 15.0)); ui.painter().rect_filled(q, 8, c); ui.painter().galley(q.center() - g.size() / 2.0, g, Color32::WHITE); }
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand); if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
fn text_x(ui: &mut Ui, tip: &str) -> Response { let t = th(ui.ctx()); let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click()); if resp.hovered() { ui.painter().rect_filled(r, 8, t.hov); } ui.painter().text(r.center(), Align2::CENTER_CENTER, "✕", font(13.0), if resp.hovered() { t.ink } else { t.mut_() }); resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip) }
/// Thin horizontal scroll bar at the bottom of a bar that is too wide.
fn thumb(p: &Painter, track: Rect, off: f32, content: f32, view: f32, c: Color32, clip: Rect) { if content <= view + 0.5 { return; } let w = track.width() * view / content; let x = track.left() + track.width() * off / content; p.with_clip_rect(clip).rect_filled(Rect::from_min_size(pos2(x, track.top()), vec2(w, track.height())), 3, c); }
