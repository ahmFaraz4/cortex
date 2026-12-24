//! Draws the panes of a project: layout, dividers, tab strips, dragging of panes, sidebar that peeks in, editor tabs, footer, PDF.
use crate::{files::{dashed, reveal_label, FILE}, g::*, layout::{self, Gutter, Pane, Zone}, proj::{Kind, Proj}, strip::Strip};
use egui::*;
use rc_core::util;
use rc_editor::{Cmd, EditorCx};
use rc_pdfview::{Empty, Mode, PdfAction, PdfCx};
use rc_ui::*;

const SEARCH: &str = r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>"#;
const BIB: &str = r#"<path d="M5 19.5V4.5A1.5 1.5 0 0 1 6.5 3H19v15H6.5A1.5 1.5 0 0 0 5 19.5A1.5 1.5 0 0 0 6.5 21H19v-3"/><path d="M11 7.5H9.5v6H11M13 7.5h1.5v6H13"/>"#;
/// Colours for tabs; green is reserved for the compiled PDF.
const COLORS: [(&str, &str); 7] = [("Blue", "#4f8cff"), ("Orange", "#f0883e"), ("Purple", "#a371f7"), ("Pink", "#db61a2"), ("Yellow", "#d4a72c"), ("Red", "#e5534b"), ("Gray", "#8b949e")];
#[derive(Default)]
pub struct PaneState { /// time of the last change of the shown file
    pub shown_at: f64, /// scroll the tab row to the active tab
    pub to_tab: bool, /// the folded file panel is shown while the mouse is at the left edge
    pub peek: bool, peek_off: Option<f64>, /// panes of the last frame, and what is sliding in since when
    had: Vec<Pane>, new: Option<(Pane, f64)>, tab_x: f32, gut: Option<Gutter>, hint: Option<(String, rc_editor::Hint)> }
/// Where the mouse is, also while files of another program are dragged over the window (then egui is not told).
pub fn os_mouse(ctx: &Context) -> Option<Pos2> {
    #[cfg(windows)]
    { let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 }; if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) } != 0 { let (r, k) = ctx.input(|i| (i.viewport().inner_rect, i.pixels_per_point())); return r.map(|r| pos2(p.x as f32 / k, p.y as f32 / k) - r.min.to_vec2()); } None }
    #[cfg(not(windows))]
    ctx.input(|i| i.pointer.latest_pos())
}
impl Proj {
    pub fn win_id(&self) -> ViewportId { ViewportId::from_hash_of(("pdfwin", self.id)) }
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, g: &mut G, strip: &mut Strip) {
        let top = Rect::from_min_size(r.min, vec2(r.width(), crate::topbar::TOP)); crate::topbar::ui(ui, top, self, g, strip); self.general_at(ui, top, g); let mut r = r; r.min.y = top.bottom();
        if self.comp.no_tex { r.min.y = self.no_tex(ui, r, g); } self.body(ui, r, g);
    }
    /// Shown while no LaTeX is installed.
    pub fn no_tex(&mut self, ui: &mut Ui, r: Rect, g: &mut G) -> f32 {
        let t = th(ui.ctx()); let b = Rect::from_min_size(r.min, vec2(r.width(), 40.0)); ui.painter().rect_filled(b, 0.0, mix(t.warn, t.bg, 0.16)); let mut u = ui.new_child(UiBuilder::new().max_rect(b.shrink2(vec2(14.0, 0.0))).layout(Layout::left_to_right(Align::Center))); u.spacing_mut().item_spacing.x = 8.0;
        u.label(RichText::new(rc_tex::NO_TEX_BOLD).font(font_w(13.0, 700))); u.label(RichText::new(rc_tex::NO_TEX).font(font(13.0))); let q = Btn::new("Check again").height(26.0).font_size(12.5).show(&mut u); g.name(|| "texAgain".into(), q.rect); if q.clicked() { self.check_tex(g); g.act(self.id, Act::Compile); } b.bottom()
    }
    /// Panes in `r`; in the side-by-side view the file panel is drawn elsewhere.
    pub fn body(&mut self, ui: &mut Ui, r: Rect, g: &mut G) {
        let mut u = ui.new_child(UiBuilder::new().id_salt(("proj", self.id)).max_rect(r)); let u = &mut u; u.set_clip_rect(r.intersect(u.clip_rect())); let t = th(u.ctx()); /* the background is the colour the window is cleared with, see `App::clear_color` */ let ctx = u.ctx().clone(); let id = self.id; let half = self.half.is_some();
        // files from another program over the window
        let (hov, dropped) = ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect::<Vec<_>>())); let ext = if hov || !dropped.is_empty() { os_mouse(&ctx).filter(|_| self.dlg.is_none()) } else { None }; g.hover_files = ext; if hov { ctx.request_repaint_after_secs(0.05); } if dropped.is_empty() { g.hover_dir = None; }
        let pdf = !self.pdf_win && !self.docked(); let vis = self.visible(); let s = layout::solve(&self.lay, &vis, r, half); let mut panes = s.panes.clone(); let press = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()).filter(|_| ctx.layer_id_at(ctx.input(|i| i.pointer.interact_pos().unwrap_or_default())).is_none_or(|l| l == u.layer_id()));
        for x in &s.strips { self.strip_ui(u, x, &vis, g); } for x in &s.gutters { self.gutter(u, x, g); }
        // a pane that was opened slides in from the right
        let now: Vec<Pane> = s.panes.iter().map(|x| x.0).collect(); if now != self.ui.had { let had = std::mem::replace(&mut self.ui.had, now); if !had.is_empty() && !g.calm { self.ui.new = self.ui.had.iter().find(|p| !had.contains(p) && matches!(p, Pane::Cl | Pane::Rv | Pane::Pv)).map(|p| (*p, g.now)); } }
        for (p, x) in &s.panes {
            let k = self.ui.new.filter(|n| n.0 == *p).map_or(1.0, |n| ((g.now - n.1) / 0.35) as f32); if k < 1.0 { let tr = emath::TSTransform::from_translation(vec2(14.0 * (1.0 - emath::easing::cubic_out(k.max(0.0))), 0.0)); u.with_visual_transform(tr, |u| self.pane(u, *p, *x, ext, g)); ctx.request_repaint(); } else { self.pane(u, *p, *x, ext, g); } if press.is_some_and(|m| x.contains(m)) && self.last != *p { self.set_last(*p, g); ctx.request_repaint(); } }
        if pdf && let Some(x) = s.rect(Pane::Pv) { self.log_ui(u, x, g); } else if let Some(x) = s.rect(Pane::Ed) { self.log_ui(u, x, g); }
        // panels which have menus only on their rows
        for (_, x) in s.panes.iter().filter(|x| x.0 == Pane::Side) { self.general_at(u, *x, g); } if self.comp.log && let Some(x) = s.rect(if pdf { Pane::Pv } else { Pane::Ed }) { self.general_at(u, Rect::from_min_max(pos2(x.left(), x.bottom() - x.height() * 0.46), x.max), g); }
        // ring around the pane in use
        if panes.len() > 1 && let Some(x) = s.rect(self.last) { let a = ctx.animate_bool_with_time(Id::unique(("ring", id)), g.focus && (!half || g.active == Some(id)), 0.15); if a > 0.0 { let p = u.painter(); p.rect_stroke(x, 0.0, Stroke::new(3.0, alpha(t.acc, 0.12 * a)), StrokeKind::Inside); p.rect_stroke(x, 0.0, Stroke::new(1.5, alpha(t.acc, 0.7 * a)), StrokeKind::Inside); } }
        if !half { self.peek(u, r, ext, g); if self.ui.peek { panes.retain(|x| x.0 != Pane::Side); } }
        self.drag(u, r, &panes, g);
        let mine = match ext { Some(p) => r.contains(p) || half && g.active == Some(id) && p.x < crate::app::split_side(&g.s, ctx.content_rect().width()), None => !half || g.active == Some(id) };
        let to_claude = |m: Pos2| s.rect(Pane::Cl).is_some_and(|x| x.contains(m));
        if !dropped.is_empty() && ext.is_some_and(to_claude) { self.claude.p.attach(dropped.iter().map(|p| rc_core::paths::norm(p)).collect()); }
        else if !dropped.is_empty() && mine { let on_pdf = ext.is_some_and(|m| s.rect(Pane::Pv).is_some_and(|x| x.contains(m)) || self.pdf_tab && s.rect(Pane::Ed).is_some_and(|x| x.contains(m))); let d = g.hover_dir.take(); self.dropped(dropped, on_pdf, d, g); }
    }
    fn pane(&mut self, ui: &mut Ui, p: Pane, r: Rect, ext: Option<Pos2>, g: &mut G) {
        let mut u = ui.new_child(UiBuilder::new().id_salt(p.key()).max_rect(r)); u.set_clip_rect(r.intersect(u.clip_rect()));
        match p { Pane::Side => self.side_ui(&mut u, r, g), Pane::Ed => self.editor_pane(&mut u, r, ext, g), Pane::Pv => self.pdf_pane(&mut u, r, ext, g), Pane::Cl => self.claude_pane(&mut u, r, ext, g), Pane::Rv => self.review_pane(&mut u, r, g) }
    }
    fn pdf_pane(&mut self, ui: &mut Ui, r: Rect, ext: Option<Pos2>, g: &mut G) {
        g.name(|| "pv".into(), r); let path = self.job().pdf(); let path = path.to_string_lossy();
        let cx = PdfCx { mode: Mode::Pane, project: &self.name, empty: if self.dot == Dot::Run { Empty::Compiling } else { Empty::NoPdf }, errors: self.comp.errors, warnings: self.comp.warnings, log_open: self.comp.log, typing: self.typing(g), file_drop: ext.is_some_and(|p| r.contains(p)), colors: g.s.tab_colors.get(&self.dir), pdf_path: &path };
        let l = self.pdf.lock().ui(ui, &cx); if !l.is_empty() { self.pdf_do(l, g); ui.ctx().request_repaint(); }
    }

    // ---- editor ----
    fn editor_pane(&mut self, ui: &mut Ui, r: Rect, ext: Option<Pos2>, g: &mut G) {
        let t = th(ui.ctx()); g.name(|| "ed".into(), r); let row = Rect::from_min_size(r.min, vec2(r.width(), 41.0));
        // the text paints its own background: not twice, it is most of the window
        let a = if g.calm { 1.0 } else { ((g.now - self.ui.shown_at) / 0.18).clamp(0.0, 1.0) as f32 }; let own = if self.pdf_tab && self.docked() { false } else { a >= 1.0 && matches!(self.cur_tab().map(|t| &t.kind), Some(Kind::Text(_))) && self.cur.as_ref().is_some_and(|c| self.docs.get(c).is_some()) };
        if own { for q in [row, Rect::from_min_max(pos2(r.left(), r.bottom() - 28.0), r.max)] { ui.painter().rect_filled(q, 0.0, t.ed_bg()); } } else { ui.painter().rect_filled(r, 0.0, t.ed_bg()); } self.tabs_row(ui, row, g); let id = self.id;
        if self.pdf_tab && self.docked() { let b = Rect::from_min_max(pos2(r.left(), row.bottom()), r.max); let mut u = ui.new_child(UiBuilder::new().id_salt("pdft").max_rect(b)); u.set_clip_rect(b.intersect(u.clip_rect())); return self.pdf_pane(&mut u, b, ext, g); }
        let foot = Rect::from_min_max(pos2(r.left(), r.bottom() - 28.0), r.max); let b = Rect::from_min_max(pos2(r.left(), row.bottom()), pos2(r.right(), foot.top())); g.name(|| "code".into(), b); let mut u = ui.new_child(UiBuilder::new().id_salt(("file", &self.cur)).max_rect(b)); let u = &mut u; u.set_clip_rect(b.intersect(u.clip_rect()));
        if a < 1.0 { u.set_opacity(0.35 + 0.65 * a); u.ctx().request_repaint(); }
        let dark = t.dark; let mut acts = vec![]; let cur = self.cur.clone(); let typing = self.typing(g); let i = self.tabs.iter().position(|t| Some(&t.rel) == cur.as_ref());
        match i.map(|i| &mut self.tabs[i].kind) {
            Some(Kind::Text(v)) => { let rel = cur.as_deref().unwrap(); if let Some(d) = self.docs.get_mut(rel) {
                let was = (d.buf.sel, v.scroll_top()); let ro = self.ol.o.as_ref().is_some_and(|o| o.read_only()); let cx = &mut EditorCx { settings: &g.s, file: rel, lang: Some(&self.lang), previews: Some(&self.previews), issues: self.comp.marks.get(rel), ext: Some(&mut d.marks), review: self.ol.o.as_mut().map_or(&[], |o| o.marks(rel, dark)), grammar: self.gr.get_mut(rel), find: Some(&mut self.find), read_only: ro };
                acts = v.ui(u, &mut d.buf, cx); if (d.buf.sel, v.scroll_top()) != was { self.moved(g); }
            } }
            Some(Kind::Image(x)) => match x { None => { u.put(Rect::from_center_size(b.center(), Vec2::splat(30.0)), |u: &mut Ui| spinner(u, 24.0)); } Some(Err(e)) => { u.painter().text(b.center(), Align2::CENTER_CENTER, format!("This picture can't be shown: {e}"), font(13.5), t.mut_()); }
                Some(Ok(x)) => { let s = x.resolution_vec2() / u.pixels_per_point(); let k = ((b.width() - 48.0) / s.x).min((b.height() - 48.0) / s.y).min(1.0); let q = Rect::from_center_size(b.center(), s * k); u.painter().add(t.shadow(t.sh2).as_shape(q, 10)); u.painter().rect_filled(q, 10.0, Color32::WHITE); Image::new(&*x).corner_radius(10).paint_at(u, q); } },
            Some(Kind::Pdf(v)) => { let cx = PdfCx { mode: Mode::File, project: &self.name, typing, ..Default::default() }; let l = v.ui(u, &cx); if !l.is_empty() { self.pdf_do(l, g); } }
            Some(Kind::Binary) => { let mut x = u.new_child(UiBuilder::new().max_rect(Rect::from_center_size(b.center(), vec2(b.width() - 40.0, 90.0))).layout(Layout::top_down(Align::Center))); let rel = cur.clone().unwrap_or_default(); let mut j = text::LayoutJob::default(); j.append(&rel, 0.0, TextFormat { font_id: font_w(13.5, 700), color: t.mut_(), ..Default::default() }); j.append(" is not a text file and can't be edited here.", 0.0, TextFormat { font_id: font(13.5), color: t.mut_(), ..Default::default() }); x.label(j); x.add_space(18.0); let q = Btn::new("Open in default app").show(&mut x); g.name(|| "openExt".into(), q.rect); if q.clicked() { g.act(id, Act::OpenDefault(rel)); } }
            None => if u.interact(b, u.scope_id().with("none"), Sense::click()).secondary_clicked() { let m = self.general_menu(g); g.popup(id, m); },
        }
        if let Some(o) = &self.ol.o { o.scrim(u, b); }
        if let Some(rel) = &cur { self.edited(acts, rel, g); }
        self.footer(ui, foot, g);
    }
    pub fn edit_menu(&mut self, g: &G) -> Vec<MenuItem<Act>> {
        let Some(rel) = self.cur.clone() else { return vec![] }; let (Some(crate::proj::Tab { kind: Kind::Text(v), .. }), Some(d)) = (self.tabs.iter_mut().find(|t| t.rel == rel), self.docs.get_mut(&rel)) else { return vec![] };
        let mut cx = EditorCx::new(&g.s); cx.lang = Some(&self.lang); cx.grammar = self.gr.get_mut(&rel); let i = v.menu(&mut d.buf, &cx); let ed = |l: &str, c: Cmd| MenuItem::new(l, Act::Ed(c)); let wrap = |l: &str, a: &str, b: &str| ed(l, Cmd::Wrap(a.into(), b.into())); let env = |l: &str, n: &str| ed(l, Cmd::InsertEnv(n.into())); let ins = |l: &str, t: &str, m: bool| ed(l, Cmd::Insert(t.into(), m)); let add = |w: &str| MenuItem::new(format!("Add “{w}” to dictionary"), Act::AddWord(w.into())); let sel = d.buf.sel.range(); let mut m = self.review_menu(&rel, sel);
        if let Some((i, a, b)) = i.grammar { m.extend([MenuItem::new(a, Act::HintClick(rc_editor::Hint::Grammar(i))), MenuItem::new(b, Act::Esc).enabled(false), MenuItem::new("Ignore this suggestion", Act::GrIgnore(i)), MenuItem::Sep]); }
        if let Some((r, w, fix)) = i.case { m.extend([ed(&fix, Cmd::ReplaceWord(r, fix.clone())), add(&w), MenuItem::Sep]); }
        if let Some((r, w, l)) = i.unknown { for x in &l { m.push(ed(x, Cmd::ReplaceWord(r.clone(), x.clone()))); } if l.is_empty() { m.push(MenuItem::new("No spelling suggestions", Act::Esc).enabled(false)); } m.extend([add(&w), MenuItem::Sep]); }
        m.extend([ed("Cut", Cmd::Cut).accel("Ctrl+X").enabled(i.selection), ed("Copy", Cmd::Copy).accel("Ctrl+C").enabled(i.selection), MenuItem::new("Paste", Act::Paste).accel("Ctrl+V"), ed("Select all", Cmd::SelectAll).accel("Ctrl+A"), MenuItem::Sep,
            MenuItem::sub("Format", vec![wrap("Bold  \\textbf", "\\textbf{", "}"), wrap("Italic  \\textit", "\\textit{", "}"), wrap("Emphasis  \\emph", "\\emph{", "}"), wrap("Monospace  \\texttt", "\\texttt{", "}"), wrap("Inline math  $…$", "$", "$"), wrap("Quotes  \\enquote", "\\enquote{", "}"), wrap("Footnote", "\\footnote{", "}")]),
            MenuItem::sub("Insert", vec![env("Figure", "figure"), env("Table", "table"), env("Equation", "equation"), env("Aligned equations", "align"), env("Bullet list", "itemize"), env("Numbered list", "enumerate"), MenuItem::Sep, ins("Section", "\\section{#}", false), ins("Subsection", "\\subsection{#}", false), ins("Citation  \\cite{}", "\\cite{#}", true), ins("Reference  \\ref{}", "\\ref{#}", true), ins("Label  \\label{}", "\\label{#}", false), ins("Value with unit  \\SI{}{}", "\\SI{#}{}", false)]),
            ed("Toggle comment", Cmd::ToggleComment)]);
        if i.foldable { m.extend([ed("Fold all", Cmd::FoldAll), ed("Unfold all", Cmd::UnfoldAll).enabled(i.folded)]); }
        m.extend([MenuItem::Sep, MenuItem::new("Check grammar & style (Claude)", Act::Grammar).accel("Ctrl+Shift+G"), MenuItem::new("Show this line in the PDF", Act::Forward).accel("Ctrl+Shift+Y"), MenuItem::new("Find & replace…", Act::Find), MenuItem::new("Recompile", Act::Compile)]); m
    }
    fn color_menu(&self, g: &G, key: String) -> MenuItem<Act> { let cur = g.s.tab_colors.get(&self.dir).and_then(|m| m.get(&key)).cloned().unwrap_or_default(); let mut l: Vec<_> = COLORS.iter().map(|(n, c)| MenuItem::new(*n, Act::Color(key.clone(), c.to_string())).checked(cur == *c)).collect(); l.push(MenuItem::Sep); l.push(MenuItem::new("No color", Act::Color(key, String::new())).checked(cur.is_empty())); MenuItem::sub("Change color", l) }
    fn tabs_row(&mut self, ui: &mut Ui, r: Rect, g: &mut G) {
        let t = th(ui.ctx()); let id = self.id; let p = ui.painter().clone(); p.rect_filled(r, 0.0, t.side); p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, t.line)); ui.interact(r, ui.scope_id().with("tabrow"), Sense::click());
        let h = 34.0; let y = r.bottom() - 1.0 - h; let docked = self.docked(); let pdf_on = self.pdf_tab && docked; let dirty = |s: &Self, rel: &str| s.docs.get(rel).is_some_and(|d| d.dirty());
        // pinned bibliography
        let bib = self.bib.clone(); let br = Rect::from_min_size(pos2(r.left() + 8.0, y), vec2(35.0, h)); let q = ui.interact(br, Id::unique(("bibtab", id)), Sense::click()); g.name(|| "tab:bib".into(), br); let on = !pdf_on && bib.is_some() && bib == self.cur;
        let c = if on { t.acc } else { t.ink }; if on { tab_bg(&p, br, t.ed_bg()); underline(&p, br, &t); } else if q.hovered() && bib.is_some() { tab_bg(&p, br, t.hov); } icon_at(&p, Rect::from_center_size(pos2(br.left() + 17.5, br.center().y), Vec2::splat(17.0)), BIB, if bib.is_some() { c } else { alpha(c, 0.35) });
        if let Some(b) = &bib { if let Some(c) = self.color(g, &format!("f:{b}")) { p.circle_filled(pos2(br.left() + 7.0, br.top() + 8.0), 3.5, c); } if dirty(self, b) { p.circle_filled(pos2(br.right() - 7.0, br.top() + 8.0), 3.0, t.warn); } if q.clicked() { g.act(id, Act::Open(b.clone())); } else if q.secondary_clicked() { let m = vec![self.color_menu(g, format!("f:{b}")), MenuItem::Sep, MenuItem::new("Copy path", Act::Copy(b.clone()))]; g.popup(id, m); } }
        q.on_hover_text(bib.as_ref().map_or("No .bib file in this project".into(), |b| format!("{b} — bibliography"))); p.vline(br.right() + 3.0, Rangef::new(y + 9.0, r.bottom() - 9.0), Stroke::new(1.0, t.line2));
        // the others scroll sideways
        let fr = Rect::from_center_size(pos2(r.right() - 20.0, y + h / 2.0 - 1.0), Vec2::splat(28.0)); let q = ui.interact(fr, Id::unique(("findbtn", id)), Sense::click()); g.name(|| "findBtn".into(), fr); if q.hovered() { p.rect_filled(fr, 8.0, t.hov); } icon_at(&p, fr.shrink(6.5), SEARCH, if q.hovered() { t.ink } else { t.mut_() }); if q.clicked() { g.act(id, if pdf_on { Act::PdfFind } else { Act::Find }); } q.on_hover_text("Find & replace (Ctrl+F)");
        let area = Rect::from_min_max(pos2(br.right() + 6.0, r.top()), pos2(fr.left() - 4.0, r.bottom())); let p = p.with_clip_rect(area.intersect(p.clip_rect())); let mut x = area.left() - self.ui.tab_x; let x0 = x; let mut act_r = None; let hov = |q: &Response| q.contains_pointer();
        if docked {
            let split = self.half.is_some(); let gl = p.layout_no_wrap("PDF".into(), font_w(12.5, if pdf_on { 600 } else { 400 }), t.acc); let w = 12.0 + 16.0 + 6.0 + 7.0 + 6.0 + gl.size().x + if split { 12.0 } else { 6.0 + 22.0 + 6.0 }; let b = Rect::from_min_size(pos2(x, y), vec2(w, h)); let q = ui.interact(b.intersect(area), Id::unique(("pdftab", id)), Sense::click_and_drag()); g.name(|| "tab:pdf".into(), b); if pdf_on { act_r = Some(b); tab_bg(&p, b, t.ed_bg()); underline(&p, b, &t); } else if hov(&q) { tab_bg(&p, b, t.hov); }
            icon_at(&p, Rect::from_center_size(pos2(b.left() + 20.0, b.center().y), Vec2::splat(16.0)), FILE, t.acc); p.circle_filled(pos2(b.left() + 37.5, b.center().y), 3.5, t.ok); p.galley(pos2(b.left() + 47.0, b.center().y - gl.size().y / 2.0), gl, t.acc);
            let mut un = false; if !split && (pdf_on || hov(&q)) { let xr = Rect::from_center_size(pos2(b.right() - 17.0, b.center().y), Vec2::splat(20.0)); let xq = ui.interact(xr.intersect(area), q.id.with("x"), Sense::click()); g.name(|| "undock".into(), xr); if xq.hovered() { p.rect_filled(xr, 6.0, t.hov); } p.text(xr.center(), Align2::CENTER_CENTER, "⇥", font(12.5), if xq.hovered() { t.ink } else { t.mut_() }); if xq.clicked() { g.act(id, Act::Undock); } un = xq.hovered(); xq.on_hover_text("Show the PDF beside the editor again"); }
            if !un { if q.clicked() { g.act(id, Act::PdfTab(true)); } else if q.secondary_clicked() { g.popup(id, vec![MenuItem::new("Compiled PDF — always green", Act::Refresh).enabled(false)]); } else if q.drag_started() { g.drag = Some(Drag::Pane(id, Pane::Pv)); } q.on_hover_text("PDF — drag it out to place it beside the editor or into its own window"); } x += w + 4.0;
        }
        for k in 0..self.tabs.len() {
            let (rel, born) = (self.tabs[k].rel.clone(), self.tabs[k].born); if Some(&rel) == bib.as_ref() { continue; } let on = !pdf_on && self.cur.as_ref() == Some(&rel); let col = self.color(g, &format!("f:{rel}")); let d = dirty(self, &rel);
            let extra = 12.0 + 6.0 + 22.0 + 4.0 + if col.is_some() { 13.0 } else { 0.0 } + if d { 13.0 } else { 0.0 }; let gl = elided(&p, util::base_name(&rel), font_w(12.5, if on { 600 } else { 400 }), t.ink, 220.0 - extra); let w = gl.size().x + extra; let a = if g.calm { 1.0 } else { ((g.now - born) / 0.25).clamp(0.0, 1.0) as f32 }; if a < 1.0 { ui.ctx().request_repaint(); }
            let b = Rect::from_min_size(pos2(x, y + (1.0 - a) * 8.0), vec2(w, h)); x += w + 4.0; if on { act_r = Some(b); } if !b.intersects(area) { continue; }
            let q = ui.interact(b.intersect(area), Id::unique(("edtab", id, &rel)), Sense::click()); g.name(|| format!("tab:{rel}"), b); let h = hov(&q); if on { tab_bg(&p, b, t.ed_bg()); underline(&p, b, &t); } else if h { tab_bg(&p, b, t.hov); }
            let mut xx = b.left() + 12.0; if let Some(c) = col { p.circle_filled(pos2(xx + 3.5, b.center().y), 3.5, c); xx += 13.0; } let gw = gl.size().x; p.galley_with_override_text_color(pos2(xx, b.center().y - gl.size().y / 2.0), gl, alpha(if on || h { t.ink } else { t.mut_() }, a)); xx += gw + 6.0;
            if d { let c = pos2(xx + 3.5, b.center().y); p.add(Shadow { offset: [0, 0], blur: 6, spread: 0, color: alpha(t.warn, 0.7) }.as_shape(Rect::from_center_size(c, Vec2::splat(7.0)), 4)); p.circle_filled(c, 3.5, t.warn); }
            let mut close = false; if on || h { let xr = Rect::from_center_size(pos2(b.right() - 15.0, b.center().y), Vec2::splat(20.0)); let xq = ui.interact(xr.intersect(area), q.id.with("x"), Sense::click()); g.name(|| format!("close:{rel}"), xr); if xq.hovered() { p.rect_filled(xr, 6.0, t.hov); } icon_at(&p, xr.shrink(4.5), icons::CLOSE, if xq.hovered() { t.ink } else { t.mut_() }); close = xq.hovered(); if xq.clicked() { g.act(id, Act::Close(rel.clone())); } xq.on_hover_text("Close"); }
            if close { continue; } if q.middle_clicked() { g.act(id, Act::Close(rel.clone())); } else if q.clicked() { g.act(id, Act::Open(rel.clone())); }
            else if q.secondary_clicked() { let m = vec![MenuItem::new("Close", Act::Close(rel.clone())), MenuItem::new("Close others", Act::CloseOtherFiles(rel.clone())), MenuItem::new("Close all", Act::CloseAllFiles), MenuItem::Sep, MenuItem::new("Reveal in file tree", Act::Reveal(rel.clone())), MenuItem::new("Copy path", Act::Copy(rel.clone())), MenuItem::new(reveal_label(), Act::Explorer(rel.clone())), MenuItem::Sep, self.color_menu(g, format!("f:{rel}"))]; g.popup(id, m); }
            q.on_hover_text(rel);
        }
        let max = (x - x0 - area.width()).max(0.0); let mut tx = self.ui.tab_x; if ui.rect_contains_pointer(area) { let d = ui.input(|i| i.smooth_scroll_delta()); tx -= d.x + d.y; } if std::mem::take(&mut self.ui.to_tab) && let Some(a) = act_r { if a.right() > area.right() { tx += a.right() - area.right() + 8.0; } else if a.left() < area.left() { tx -= area.left() - a.left() + 8.0; } } tx = tx.clamp(0.0, max); if tx != self.ui.tab_x { self.ui.tab_x = tx; ui.ctx().request_repaint(); }
    }
    fn footer(&mut self, ui: &mut Ui, r: Rect, g: &mut G) {
        let t = th(ui.ctx()); ui.painter().rect_filled(r, 0.0, t.side); ui.painter().hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, t.line)); let id = self.id; let mut u = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(12.0, 0.0))).layout(Layout::right_to_left(Align::Center))); let u = &mut u; u.spacing_mut().item_spacing.x = 14.0;
        let lnk = |u: &mut Ui, s: &str, tip: &str| { let gl = u.painter().layout_no_wrap(s.into(), font(11.5), t.acc); let (r, q) = u.allocate_exact_size(gl.size() + vec2(14.0, 6.0), Sense::click()); if q.hovered() { u.painter().rect_filled(r, 7.0, t.hov); u.ctx().set_cursor_icon(CursorIcon::PointingHand); } u.painter().galley(r.center() - gl.size() / 2.0, gl, t.acc); if tip.is_empty() { q } else { q.on_hover_text(tip) } }; let txt = |u: &mut Ui, s: &str| { u.add(Label::new(RichText::new(s).font(font(11.5)).color(t.mut_())).extend().selectable(false)); };
        let path = self.cur.as_ref().map_or("—".into(), |c| format!("{} / {c}", self.name)); let mut hint = None; let cur = self.cur.clone();
        if let Some(rel) = &cur && let (Some(crate::proj::Tab { kind: Kind::Text(v), .. }), Some(d)) = (self.tabs.iter_mut().find(|t| t.rel == *rel), self.docs.get_mut(rel)) {
            let q = lnk(u, "Show in PDF →", "Jump to this line in the PDF (Ctrl+Shift+Y)"); g.name(|| "fwdBtn".into(), q.rect); if q.clicked() { g.act(id, Act::Forward); } let (l, c) = v.status(&d.buf); txt(u, &format!("Ln {l}, Col {c}")); txt(u, if d.dirty() { "Unsaved…" } else { "Saved" });
            let mut cx = EditorCx::new(&g.s); cx.lang = Some(&self.lang); cx.grammar = self.gr.get_mut(rel); hint = v.hint(&mut d.buf, &cx);
            // a press on the hint takes the focus from the editor; the hint must stay until the click is complete
            if u.input(|i| i.pointer.any_down() || i.pointer.any_released()) { hint = self.ui.hint.clone(); } else { self.ui.hint = hint.clone(); }
        }
        // in a narrow pane the hint for the word at the caret is worth more than the two buttons
        let wide = |u: &Ui, s: &str| u.painter().layout_no_wrap(s.into(), font(11.5), t.acc).size().x + 28.0; let keep = hint.as_ref().map_or(0.0, |h| wide(u, &h.0).min(220.0));
        let (c, tip) = self.lang.chip(); if wide(u, &c) + keep < u.available_width() { let q = lnk(u, &c, tip); g.name(|| "langBtn".into(), q.rect); if q.clicked() { g.act(id, Act::Autocorrect); } }
        if matches!(self.cur_tab().map(|t| &t.kind), Some(Kind::Text(_))) { let s = if self.checker.busy() { "Checking…" } else { "✓ Grammar" }; if wide(u, s) + keep < u.available_width() { let q = lnk(u, s, "Check spelling, grammar and style of this file with Claude (Ctrl+Shift+G)"); g.name(|| "grBtn".into(), q.rect); if q.clicked() { g.act(id, Act::Grammar); } } }
        if !self.info.is_empty() && wide(u, &self.info) + keep < u.available_width() { u.add(Label::new(RichText::new(&self.info).font(font(11.5)).color(t.ok)).extend().selectable(false)); }
        if let Some((s, h)) = hint { let w = u.available_width() - 20.0; if w > 40.0 { let gl = elided(u.painter(), &s, font(11.5), t.acc, w); let (r, q) = u.allocate_exact_size(gl.size() + vec2(14.0, 6.0), Sense::click()); if q.hovered() { u.painter().rect_filled(r, 7.0, t.hov); u.ctx().set_cursor_icon(CursorIcon::PointingHand); } u.painter().galley(r.center() - gl.size() / 2.0, gl, t.acc); g.name(|| "spellHint".into(), r); if q.clicked() { g.act(id, Act::HintClick(h)); } } }
        let w = u.available_width(); let gl = elided(u.painter(), &path, font(11.5), t.mut_(), w); u.painter().galley(pos2(r.left() + 12.0, r.center().y - gl.size().y / 2.0), gl, t.mut_());
    }

    // ---- layout ----
    fn strip_ui(&mut self, ui: &mut Ui, s: &layout::Strip, vis: &dyn Fn(Pane) -> bool, g: &mut G) {
        let t = th(ui.ctx()); let p = ui.painter().with_clip_rect(s.rect); p.rect_filled(s.rect, 0.0, t.side); p.hline(s.rect.x_range(), s.rect.bottom() - 0.5, Stroke::new(1.0, t.line)); let mut x = s.rect.left() + 8.0; let id = self.id;
        for k in s.tabs.iter().filter(|k| vis(**k)) { let gl = p.layout_no_wrap(k.title().into(), font_w(12.0, 600), t.ink); let w = gl.size().x + 22.0 + 20.0; let r = Rect::from_min_size(pos2(x, s.rect.top() + 6.0), vec2(w, 26.0)); x += w + 3.0; let q = ui.interact(r.intersect(s.rect), Id::unique(("pill", id, k.key())), Sense::click_and_drag()); g.name(|| format!("pill:{}", k.key()), r); let on = *k == s.on;
            if on { p.rect(r, 13.0, t.raise, Stroke::new(1.0, t.line), StrokeKind::Inside); } else if q.hovered() { p.rect_filled(r, 13.0, t.field); } let ir = Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), Vec2::splat(14.0)); if *k == Pane::Cl { rc_claude_ui::logo(&p, ir, 4.5); } else { icon_at(&p, ir, if *k == Pane::Side { icons::FOLDER } else { FILE }, if on { t.acc } else { t.mut_() }); } p.galley_with_override_text_color(pos2(r.left() + 31.0, r.center().y - gl.size().y / 2.0), gl, if on || q.hovered() { t.ink } else { t.mut_() });
            if q.clicked() { g.act(id, Act::Front(*k)); } else if q.drag_started() { g.drag = Some(Drag::Pane(id, *k)); } if q.hovered() { ui.ctx().set_cursor_icon(CursorIcon::Grab); } q.on_hover_text("Drag onto the edge of a panel to place it there"); }
    }
    fn gutter(&mut self, ui: &mut Ui, x: &Gutter, g: &mut G) {
        let t = th(ui.ctx()); let q = ui.interact(x.rect, Id::unique(("gut", self.id, &x.path, x.a)), Sense::drag()); g.name(|| format!("gut:{}:{}", x.path.iter().map(|i| i.to_string()).collect::<Vec<_>>().join("."), x.a), x.rect); let hot = q.hovered() || q.dragged(); let a = ui.ctx().animate_bool_with_time(q.id, hot, if g.calm { 0.0 } else { 0.2 }); let p = ui.painter(); p.rect_filled(x.rect, 0.0, t.panel); let c = x.rect.center(); let s = Stroke::new(1.0, if hot { alpha(t.acc, 0.5) } else { t.line });
        if x.row { p.vline(c.x, x.rect.y_range(), s); } else { p.hline(x.rect.x_range(), c.y, s); } if a > 0.0 { let l = 36.0 * (0.4 + 0.6 * a); p.rect_filled(Rect::from_center_size(c, if x.row { vec2(4.0, l) } else { vec2(l, 4.0) }), 2.0, alpha(t.acc, 0.9 * a)); } if hot { ui.ctx().set_cursor_icon(if x.row { CursorIcon::ResizeColumn } else { CursorIcon::ResizeRow }); }
        if q.drag_started() { self.ui.gut = Some(x.clone()); } if q.dragged() && let (Some(m), Some(x)) = (q.interact_pointer_pos(), &self.ui.gut) { self.lay.drag(x, if x.row { m.x } else { m.y }); ui.ctx().request_repaint(); } if q.drag_stopped() { self.ui.gut = None; self.save_lay(g); }
    }
    /// The folded file panel slides in while the mouse touches the left edge, over the editor.
    fn peek(&mut self, ui: &mut Ui, r: Rect, ext: Option<Pos2>, g: &mut G) {
        if !self.lay.side_hidden { self.ui.peek = false; return; } let ctx = ui.ctx().clone(); let w = self.lay.side_px().unwrap_or(260.0); let m = ctx.input(|i| i.pointer.latest_pos()).filter(|_| g.focus || ext.is_some()); let edge = m.is_some_and(|p| p.x < r.left() + 6.0 && r.y_range().contains(p.y)); if edge { self.ui.peek = true; self.ui.peek_off = None; }
        let a = ctx.animate_bool_with_time_and_easing(Id::unique(("peek", self.id)), self.ui.peek, if g.calm { 0.0 } else { 0.22 }, emath::easing::cubic_out); if a <= 0.0 { return; }
        let x = Rect::from_min_size(pos2(r.left() - (1.0 - a) * (w + 4.0), r.top()), vec2(w, r.height())); let t = th(&ctx); let id = self.id; let vis = self.visible(); let s = layout::solve_side(&self.lay, &vis, x);
        Area::new(Id::unique(("peekarea", id))).order(Order::Middle).fixed_pos(x.min).constrain(false).show(&ctx, |u| { u.set_clip_rect(r); u.allocate_rect(x, Sense::click()); u.painter().add(Shadow { offset: [8, 0], blur: 24, spread: 0, color: Color32::from_black_alpha((90.0 * a) as u8) }.as_shape(x, 0)); for k in &s.strips { self.strip_ui(u, k, &vis, g); } for (p, q) in &s.panes { self.pane(u, *p, *q, ext, g); } u.painter().vline(x.right(), x.y_range(), Stroke::new(1.0, t.line)); });
        let inside = m.is_some_and(|p| x.expand2(vec2(1.0, 0.0)).contains(p)); let hold = g.menu.is_some() || self.dlg.is_some() || g.drag.is_some(); if inside || hold { self.ui.peek_off = None; } else if self.ui.peek && self.ui.peek_off.is_none() { self.ui.peek_off = Some(g.now + 0.6); } if due(&mut self.ui.peek_off, g) { self.ui.peek = false; ctx.request_repaint(); }
    }
    /// Something is dragged with the mouse: shows where it may go, and drops it.
    fn drag(&mut self, ui: &mut Ui, r: Rect, panes: &[(Pane, Rect)], g: &mut G) {
        let Some(d) = g.drag.clone() else { return }; let ctx = ui.ctx().clone(); let (m, up, down, esc) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.any_released(), i.pointer.any_down(), i.key_pressed(Key::Escape))); if esc || !up && !down { g.drag = None; ctx.request_repaint(); return; } let t = th(&ctx); let id = self.id; let Some(m) = m else { return };
        let layer = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique(("dragl", id))));
        match d {
            Drag::File { proj, rel, dir } => {
                // side by side: a file may go from the tree of one project into the editor of the other
                let two = self.half.is_some(); if proj != id && !two { return; } if two && !r.contains(m) { if proj == id { ghost(&layer, m, util::base_name(&rel), &t); } return; } ghost(&layer, m, util::base_name(&rel), &t); let ed = panes.iter().find(|x| x.0 == Pane::Ed).map(|x| x.1); let over = !dir && !self.pdf_tab && ed.is_some_and(|x| x.contains(m)) && self.editing().is_some();
                if over { let x = ed.unwrap(); dashed(&layer, Rect::from_min_max(x.min + vec2(4.0, 45.0), x.max - vec2(4.0, 32.0)), 10.0, Stroke::new(2.0, t.acc)); } if up { g.drag = None; ctx.request_repaint(); if over { self.drop_at(&ctx, m); self.act(Act::DropFile(rel), g); } else if panes.iter().any(|x| x.0 == Pane::Cl && x.1.contains(m)) { g.act(id, Act::Attach(vec![rel])); } }
            }
            Drag::Pane(k, p) => {
                if k != id { return; } ghost(&layer, m, p.title(), &t); let own = self.lay.group(p).is_some_and(|x| x.len() > 1); let grp: Vec<Pane> = self.lay.group(p).map(|x| x.to_vec()).unwrap_or_default(); let mut hit = None;
                if let Some((q, x)) = panes.iter().find(|x| x.1.contains(m)) && (*q != p || own) && let Some(z) = Zone::at(*x, m, (*q != Pane::Ed || p == Pane::Pv) && *q != p && !grp.contains(q)) {
                    let mut b = x.shrink(8.0); match z { Zone::Left => b.max.x = x.center().x, Zone::Right => b.min.x = x.center().x, Zone::Top => b.max.y = x.center().y, Zone::Bottom => b.min.y = x.center().y, Zone::Tab => {} } layer.rect_filled(b, 14.0, alpha(t.acc, 0.14)); dashed(&layer, b, 14.0, Stroke::new(2.0, t.acc)); layer.text(b.center(), Align2::CENTER_CENTER, z.label(), font_w(12.5, 600), t.acc); hit = Some((*q, z));
                }
                ctx.set_cursor_icon(CursorIcon::Grabbing); if up { g.drag = None; ctx.request_repaint(); if let Some((q, z)) = hit { g.act(id, Act::Drop(p, q, z)); } else if p == Pane::Pv && !ctx.content_rect().contains(m) { let o = ctx.input(|i| i.viewport().inner_rect).map_or(Vec2::ZERO, |r| r.min.to_vec2()); self.win_pos = Some(m + o - vec2(200.0, 20.0)); g.act(id, Act::PopOut); } else if !ctx.content_rect().contains(m) { g.toast("Only the PDF can be opened in its own window"); } }
            }
        }
    }
    /// Puts the caret where a file is dropped.
    fn drop_at(&mut self, ctx: &Context, m: Pos2) { if let Some((v, b)) = self.editing() && let Some(p) = v.hit(ctx, b, m) { b.sel = rc_text::Sel::caret(p); } }

    /// Own window for the PDF, and dialogs. Runs also for projects in the background.
    pub fn overlays(&mut self, ctx: &Context, g: &mut G) {
        if let Some(o) = &mut self.ol.o { o.windows(ctx); }
        if self.pdf_win {
            let (pdf, acts) = (self.pdf.clone(), self.pdf_acts.clone()); let (name, path, errors, warnings, log, run, id) = (self.name.clone(), self.job().pdf().to_string_lossy().into_owned(), self.comp.errors, self.comp.warnings, self.comp.log, self.dot == Dot::Run, self.id); let typing = self.typing(g); let _ = id;
            let mut b = ViewportBuilder::default().with_title(format!("{name} — PDF")).with_inner_size([820.0, 1000.0]).with_min_inner_size([360.0, 300.0]).with_app_id(crate::APP_ID); if let Some(p) = self.win_pos { b = b.with_position(p); }
            ctx.show_viewport_deferred(self.win_id(), b, move |ui, _| {
                let t = th(ui.ctx()); let r = ui.max_rect(); ui.painter().rect_filled(r, 0.0, t.panel); let cx = PdfCx { mode: Mode::Window, project: &name, empty: if run { Empty::Compiling } else { Empty::NoPdf }, errors, warnings, log_open: log, typing, pdf_path: &path, ..Default::default() };
                let mut l = pdf.lock().ui(ui, &cx); if ui.input(|i| i.viewport().close_requested()) { l.push(PdfAction::BackToMain); }
                ui.input(|i| for (k, m, a) in [(Key::F5, false, PdfAction::ReloadMain), (Key::S, true, PdfAction::Recompile), (Key::Enter, true, PdfAction::Recompile)] { if i.key_pressed(k) && i.modifiers.command == m { l.push(a); } }); if ui.input(|i| i.key_pressed(Key::F) && i.modifiers.command) { pdf.lock().open_search(); ui.ctx().request_repaint(); }
                if !l.is_empty() { acts.lock().extend(l); ui.ctx().request_repaint_of(ViewportId::ROOT); }
            });
        }
        self.claude_poll(ctx, g); self.dialog(ctx, g);
    }
}
fn tab_bg(p: &Painter, r: Rect, c: Color32) { p.rect_filled(r, CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }, c); }
fn underline(p: &Painter, r: Rect, t: &rc_ui::Theme) { let u = Rect::from_min_max(pos2(r.left() + 10.0, r.bottom() - 2.0), pos2(r.right() - 10.0, r.bottom())); p.add(Shadow { offset: [0, 0], blur: 8, spread: 0, color: alpha(t.acc, 0.6) }.as_shape(u, 1)); p.rect_filled(u, 1.0, t.acc); }
fn ghost(p: &Painter, m: Pos2, s: &str, t: &rc_ui::Theme) { let gl = p.layout_no_wrap(s.into(), font_w(12.5, 600), t.ink); let r = Rect::from_min_size(m + vec2(14.0, 10.0), gl.size() + vec2(20.0, 12.0)); p.add(t.shadow(t.sh2).as_shape(r, 9)); p.rect(r, 9.0, t.raise, Stroke::new(1.0, t.line2), StrokeKind::Inside); p.galley(r.min + vec2(10.0, 6.0), gl, t.ink); }
