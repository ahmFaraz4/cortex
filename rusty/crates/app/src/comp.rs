//! When to compile, the log panel, SyncTeX in both directions, and what the PDF pane asks for.
use crate::{g::*, layout::Pane, proj::{Msg, Proj}};
use egui::*;
use rc_core::{paths, util};
use rc_pdfview::{PdfAction, Source, WordHint};
use rc_tex::{synctex, CompileEvent, CompileRequest, Compiler, Issue, Kind, State};
use rc_ui::*;
use std::collections::HashMap;

pub struct Comp { pub c: Compiler, pub at: Option<f64>, want: Option<bool>, ms: f64, pub issues: Vec<Issue>, pub errors: usize, pub warnings: usize, pub raw: String, /// lines with errors and warnings per file, for the editor
    pub marks: HashMap<String, rc_editor::Issues>, pub log: bool, raw_tab: bool, pub raw_end: bool, pub runs: u32, pub no_tex: bool, checking: bool, raw_id: Option<Id> }
impl Comp {
    pub fn new(w: rc_core::Waker) -> Comp { Comp { c: Compiler::new(w), at: None, want: None, ms: 0.0, issues: vec![], errors: 0, warnings: 0, raw: String::new(), marks: Default::default(), log: false, raw_tab: false, raw_end: false, runs: 0, no_tex: false, checking: false, raw_id: None } }
    pub fn idle(&self) -> bool { self.at.is_none() && self.want.is_none() && !self.c.is_running() }
}
/// Commands that need an argument: a line that ends with one is not finished.
const ARGS: &str = " section subsection subsubsection chapter paragraph begin end label ref eqref autoref cref pageref cite parencite textcite autocite footcite citeauthor citeyear footnote textbf textit emph underline texttt textsc textsuperscript textsubscript enquote includegraphics caption input include url href frac dfrac sqrt mathrm mathbf mathit mathcal mathbb text vec hat bar dot tilde overline si SI qty num unit ang newcommand renewcommand usepackage documentclass title author date addbibresource vspace hspace multicolumn frametitle alert textcolor ";
/// Is this line obviously half typed? Compiling it would only produce errors.
pub fn unfinished(line: &str, own: &dyn Fn(&str) -> bool) -> bool {
    let line = rc_tex::strip_comments(line); let e = line.trim_end();
    if e.ends_with('\\') && !e.ends_with("\\\\") { return true; }
    let w = e.trim_end_matches('*'); let n = w.len() - w.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len(); let name = &w[w.len() - n..];
    if n > 0 && w[..w.len() - n].ends_with('\\') && (ARGS.contains(&format!(" {name} ")) || own(name)) { return true; }
    let mut d = 0; let mut dollars = 0; let mut it = line.chars().peekable();
    while let Some(c) = it.next() { match c { '\\' if matches!(it.peek(), Some('\\' | '{' | '}' | '$' | '%')) => { it.next(); } '{' => d += 1, '}' => d -= 1, '$' => { if it.peek() == Some(&'$') { it.next(); } else { dollars += 1; } } _ => {} } }
    d > 0 || dollars % 2 == 1
}
impl Proj {
    /// Saves everything, then compiles.
    pub fn compile(&mut self, clean: bool, g: &mut G) { self.save_now(); self.comp.at = None; self.comp.want = Some(clean || self.comp.want == Some(true)); g.ctx.request_repaint(); }
    /// Auto-compile after a pause in typing (the 250 ms until saving are part of it).
    pub fn compile_soon(&mut self, g: &mut G) {
        let half = self.editor_focus(&g.ctx) && self.cur.as_ref().and_then(|c| self.docs.get(c)).is_some_and(|d| { let ix = self.lang.index(); unfinished(d.buf.line(d.buf.sel.head.line), &|n| ix.cmds.iter().any(|c| c.args > 0 && c.name.trim_start_matches('\\') == n)) });
        let slow = if self.comp.ms > 2000.0 { (self.comp.ms * 0.3).min(2000.0) } else { 0.0 };
        self.comp.at = Some(g.now + if half { 5.0 } else { ((g.s.delay as f64).max(slow) - 250.0).max(0.0) / 1000.0 });
    }
    pub fn comp_tick(&mut self, g: &mut G) {
        if due(&mut self.comp.at, g) { self.compile(false, g); }
        if self.comp.want.is_some() && let Some(b) = self.ol.o.as_ref().and_then(|o| o.compile_blocked()) { self.comp.want = None; self.status = b.into(); self.dot = Dot::Err; self.status_tip = String::new(); }
        if self.comp.want.is_some() && self.docs.settled() && self.ol.opened && !self.ol.busy() { let clean = self.comp.want.take() == Some(true); let mut r = CompileRequest::with(paths::expand(&self.dir), &self.main, &g.s, self.cfg.engine()); if clean { r = r.clean(); } self.comp.c.compile(r); }
        self.comp.c.set_live_log(self.comp.log && self.comp.raw_tab);
    }
    pub fn comp_poll(&mut self, g: &mut G) {
        for e in self.comp.c.poll() { match e {
            CompileEvent::Status(s) => { self.dot = match s.state { State::Idle => Dot::Idle, State::Run => Dot::Run, State::Ok => Dot::Ok, State::Warn => Dot::Warn, State::Err => Dot::Err }; self.status = s.text; self.status_tip = s.tip; }
            CompileEvent::Pdf(p) => { self.pdf.lock().show_pdf(Source::Bytes(p.data)); if self.pdf_win { g.ctx.request_repaint_of(self.win_id()); } }
            CompileEvent::Log => self.comp.raw = self.comp.c.live_log(),
            CompileEvent::Done(r) => {
                let c = &mut self.comp; c.ms = r.ms; c.runs += 1; c.errors = r.errors(); c.warnings = r.warnings(); c.marks = rc_tex::line_marks(&r.issues, &self.main).into_iter().map(|(f, l)| (f, l.into_iter().map(|(n, m)| (n.max(1) as usize - 1, rc_editor::Issue { warn: m.kind != Kind::Error, msgs: m.msgs.into_iter().map(|t| { let x = r.issues.iter().find(|i| i.msg == t && i.line == Some(n)).map(|i| i.ctx.clone()).unwrap_or_default(); (t, x) }).collect() })).collect())).collect(); c.issues = rc_tex::sorted(&r.issues).into_iter().cloned().collect(); let mut a = r.raw.len().saturating_sub(300_000); while !r.raw.is_char_boundary(a) { a += 1; } c.raw = r.raw[a..].into(); c.raw_end = true;
                if !r.pdf_ok { c.log = true; c.raw_tab = false; self.check_tex(g); } else { c.no_tex = false; } self.lang.build_finished(); if r.rerun { self.compile_soon(g); }
            }
            CompileEvent::Cancelled => {}
        } }
    }
    pub fn check_tex(&mut self, g: &G) { if self.comp.checking { return; } self.comp.checking = !self.comp.no_tex; let t = g.s.texbin.clone(); self.jobs.spawn(move || Msg::Tex(rc_tex::check_tex(&t))); }
    pub fn issue(&mut self, i: usize, g: &mut G) { let Some(x) = self.comp.issues.get(i).cloned() else { return }; let f = x.file.filter(|f| self.path(f).is_file()).unwrap_or(self.main.clone()); match x.line { Some(l) => self.act(Act::Goto(f, l.max(1) as usize - 1, 0), g), None => self.open(&f, g) } }

    // ---- SyncTeX ----
    pub fn inverse(&mut self, page: u32, x: f32, y: f32, hint: Option<WordHint>) { let (j, t) = (self.job(), self.texbin.clone()); self.jobs.spawn(move || Msg::Source(synctex::inverse(&j, &t, page, x, y), hint)); }
    pub fn forward(&mut self, g: &mut G) { let Some(rel) = self.cur.clone() else { return }; let Some((_, b)) = self.editing() else { return }; let l = b.sel.head.line as u32 + 1; let (j, t) = (self.job(), g.s.texbin.clone()); self.jobs.spawn(move || Msg::Place(synctex::forward(&j, &t, &rel, l))); }

    // ---- what the PDF pane asks for ----
    pub fn pdf_do(&mut self, acts: Vec<PdfAction>, g: &mut G) {
        let id = self.id;
        for a in acts { match a {
            PdfAction::Sync { page, x, y, hint } => self.inverse(page, x, y, hint), PdfAction::OpenUrl(u) => g.ctx.open_url(OpenUrl::new_tab(u)),
            PdfAction::PickPdf => self.jobs.spawn(|| Msg::Pick(rfd::FileDialog::new().set_title("Open a PDF to read").add_filter("PDF", &["pdf"]).set_directory(paths::home().join("Documents")).pick_files().unwrap_or_default().iter().map(|p| paths::norm(p)).collect())),
            PdfAction::RefsChanged => { let r = self.pdf.lock().references(); if r.is_empty() { g.s.pdf_refs.remove(&self.dir); } else { g.s.pdf_refs.insert(self.dir.clone(), r); } g.save(); }
            PdfAction::SetColor { key, color } => g.act(id, Act::Color(key, color.unwrap_or("").into())), PdfAction::PopOut => g.act(id, Act::PopOut),
            PdfAction::BackToMain => { self.pdf_win = false; self.lay.dock = false; self.save_lay(g); }
            PdfAction::Download => { let (src, name) = (self.job().pdf(), format!("{}.pdf", self.name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_"))); self.jobs.spawn_with(move |s| {
                if !src.is_file() { s.send(Msg::Toast("No PDF yet — compile first".into())); return; } let Some(to) = rfd::FileDialog::new().set_title("Download PDF").add_filter("PDF", &["pdf"]).set_file_name(name).set_directory(paths::home().join("Downloads")).save_file() else { return };
                s.send(Msg::Toast(match std::fs::copy(&src, &to) { Ok(_) => format!("PDF saved: {}", util::base_name(&paths::norm(&to))), Err(e) => format!("Could not save the PDF: {e}") })); }); }
            PdfAction::Recompile => self.compile(false, g), PdfAction::CleanBuild => self.compile(true, g), PdfAction::ToggleLogs => { g.act(id, Act::Logs); if self.pdf_win { g.ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus); } }
            PdfAction::ReloadMain => { let p = self.job().pdf(); if self.pdf.lock().has_pdf() || self.comp.runs > 0 { self.pdf.lock().show_pdf(Source::Path(p)); g.toast("PDF reloaded"); } else { g.toast("No PDF yet — compile first"); } }
            PdfAction::OpenExternal(p) => { let p = p.unwrap_or_else(|| self.job().pdf()); crate::proj::open_default(p, &self.jobs); } PdfAction::Reveal(p) => crate::app::explorer(p.unwrap_or_else(|| self.job().pdf())),
            PdfAction::Toast(t) => g.toast(t), PdfAction::Grip(r) => { if r.drag_started() { g.drag = Some(Drag::Pane(id, Pane::Pv)); } r.on_hover_text("Drag to move the PDF — onto the editor to make it a tab, outside the window to open it in its own window"); } PdfAction::Focused => self.set_last(Pane::Pv, g),
        } }
    }

    // ---- log panel over the PDF pane ----
    pub fn log_ui(&mut self, ui: &mut Ui, pane: Rect, g: &mut G) {
        let a = ui.ctx().animate_bool_with_time_and_easing(Id::unique(("log", self.id)), self.comp.log, if g.calm { 0.0 } else { 0.3 }, emath::easing::cubic_out); if a <= 0.0 { return; }
        let t = th(ui.ctx()); let h = pane.height() * 0.46; let r = Rect::from_min_max(pos2(pane.left() + 8.0, pane.bottom() - 8.0 - h), pane.max - vec2(8.0, 8.0)).translate(vec2(0.0, (1.0 - a) * (h + 20.0)));
        let mut u = ui.new_child(UiBuilder::new().id_salt("log").max_rect(r).layout(Layout::top_down(Align::Min))); let u = &mut u; u.set_clip_rect(pane.intersect(u.clip_rect())); u.set_opacity(a); u.spacing_mut().item_spacing = Vec2::ZERO; u.interact(r, u.scope_id().with("bg"), Sense::click_and_drag());
        u.painter().add(t.shadow(t.sh3).as_shape(r, 14)); u.painter().rect(r, 14.0, t.panel, Stroke::new(1.0, t.line), StrokeKind::Inside); let id = self.id; g.name(|| "log".into(), r);
        let bar = Rect::from_min_size(r.min, vec2(r.width(), 45.0)); u.painter().hline(bar.x_range(), bar.bottom(), Stroke::new(1.0, t.line));
        let mut b = u.new_child(UiBuilder::new().max_rect(bar.shrink2(vec2(8.0, 7.0))).layout(Layout::left_to_right(Align::Center))); b.spacing_mut().item_spacing.x = 2.0;
        for (raw, l) in [(false, "Issues"), (true, "Raw log")] { let w = crate::topbar::text_w(&b, l, 13.5) + 26.0; let (q, resp) = b.allocate_exact_size(vec2(w, 30.0), Sense::click()); g.name(|| format!("log:{l}"), q); let on = self.comp.raw_tab == raw; if on { b.painter().rect_filled(q, 8.0, t.sel); } else if resp.hovered() { b.painter().rect_filled(q, 8.0, t.hov); } b.painter().text(q.center(), Align2::CENTER_CENTER, l, font_w(13.5, 500), if on { t.acc } else { t.ink }); if resp.clicked() { self.comp.raw_tab = raw; self.comp.raw_end = true; if raw && self.comp.c.is_running() { self.comp.raw = self.comp.c.live_log(); } } }
        b.with_layout(Layout::right_to_left(Align::Center), |b| { let q = icon_btn(b, icons::CLOSE, false, ""); g.name(|| "logX".into(), q.rect); if q.clicked() { g.act(id, Act::LogsOff); } if self.comp.errors > 0 { let mut w = crate::topbar::text_w(b, "Fix with Claude", 13.5) + 18.0 + 7.0 + 26.0; let full = w <= b.available_width(); if !full { w = 36.0; }   // a narrow panel has room for the logo only
            let (r, q) = b.allocate_exact_size(vec2(w, 30.0), Sense::click()); g.name(|| "logFix".into(), r); if q.hovered() { b.painter().rect_filled(r, 8.0, t.hov); } let l = Rect::from_min_size(pos2(r.left() + 13.0, r.center().y - 9.0), Vec2::splat(18.0)); rc_claude_ui::logo(b.painter(), l, 6.0); if full { b.painter().text(pos2(l.right() + 7.0, r.center().y), Align2::LEFT_CENTER, "Fix with Claude", font_w(13.5, 500), t.ink); } let q = if full { q } else { q.on_hover_text("Fix with Claude") }; if q.clicked() { g.act(id, Act::Fix(None)); } } });
        let body = Rect::from_min_max(pos2(r.left(), bar.bottom() + 1.0), r.max - vec2(2.0, 6.0)); let mut b = u.new_child(UiBuilder::new().max_rect(body)); let b = &mut b; b.set_clip_rect(body.intersect(u.clip_rect())); b.spacing_mut().item_spacing = Vec2::ZERO;
        if self.comp.raw_tab {
            let mut s = ScrollArea::vertical().id_salt("raw").auto_shrink(false); if std::mem::take(&mut self.comp.raw_end) { s = s.vertical_scroll_offset(1e9); }
            s.show(b, |b| { let mut txt = self.comp.raw.as_str(); let q = Frame::new().inner_margin(Margin::symmetric(12, 10)).show(b, |b| b.add(TextEdit::multiline(&mut txt).font(mono(11.5)).text_color(t.mut_()).desired_width(f32::INFINITY).frame(Frame::NONE))).inner; self.comp.raw_id = Some(q.id);
                if q.secondary_clicked() { let sel = q.id; let range = text_edit::TextEditState::load(b.ctx(), sel).and_then(|s| s.cursor.char_range()).map(|r| r.as_sorted_char_range()); let s: String = range.map(|r| { let (a, z): (usize, usize) = (r.start.into(), r.end.into()); self.comp.raw.chars().skip(a).take(z - a).collect() }).unwrap_or_default(); g.popup(id, vec![MenuItem::new("Copy", Act::Copy(s.clone())).enabled(!s.is_empty()), MenuItem::new("Select all", Act::RawAll), MenuItem::Sep, MenuItem::new("Copy whole log", Act::Copy(self.comp.raw.clone()))]); } });
            return;
        }
        ScrollArea::vertical().id_salt("issues").auto_shrink(false).show(b, |b| {
            b.add_space(4.0); if self.comp.issues.is_empty() { b.add_space(12.0); b.horizontal(|b| { b.add_space(14.0); muted(b, rc_tex::NO_ISSUES, 12.5); }); return; }
            let clip = b.clip_rect();
            for (i, x) in self.comp.issues.iter().enumerate() {
                let w = b.available_width() - 12.0; let (tag, col) = match x.kind { Kind::Error => ("ERROR", t.err), Kind::Warning => ("WARNING", t.warn), Kind::Box => ("BOX", t.mut_()) }; let p = b.painter().clone();
                let tg = p.layout_no_wrap(tag.into(), font_w(10.0, 700), Color32::WHITE); let tw = tg.size().x + 14.0; let iw = w - 24.0 - tw - 10.0;
                let m = p.layout(x.msg.clone(), font(12.5), t.ink, iw); let l = p.layout(x.location(&self.main), font(11.5), t.mut_(), iw); let c = (!x.ctx.is_empty()).then(|| p.layout(x.ctx.clone(), mono(11.0), t.mut_(), iw));
                let h = 18.0 + m.size().y + 3.0 + l.size().y + c.as_ref().map_or(0.0, |c| c.size().y + 4.0) + 4.0; let fix = (x.kind == Kind::Error).then(|| p.layout_no_wrap("Fix with Claude →".into(), font_w(12.0, 600), t.acc)); let h = h + fix.as_ref().map_or(0.0, |f| f.size().y + 6.0); let (r, q) = b.allocate_exact_size(vec2(b.available_width(), h + 4.0), Sense::click()); let r = Rect::from_min_size(r.min + vec2(6.0, 0.0), vec2(w, h)); g.name(|| format!("issue:{i}"), r); if !clip.intersects(r) { continue; }
                if q.hovered() { p.rect_filled(r, 10.0, t.hov); b.ctx().set_cursor_icon(CursorIcon::PointingHand); } let tr = Rect::from_min_size(r.min + vec2(12.0, 9.0), vec2(tw, tg.size().y + 4.0)); p.rect_filled(tr, 6.0, col); p.galley(tr.center() - tg.size() / 2.0, tg, Color32::WHITE);
                let x0 = tr.right() + 10.0; let mut y = r.top() + 9.0; let my = m.size().y; p.galley(pos2(x0, y), m, t.ink); y += my + 3.0; let ly = l.size().y; p.galley(pos2(x0, y), l, t.mut_()); y += ly + 4.0; if let Some(c) = c { let cy = c.size().y; p.galley(pos2(x0, y), c, t.mut_()); y += cy + 4.0; }
                if let Some(f) = fix { let fr = Rect::from_min_size(pos2(x0, y + 2.0), f.size()); let fq = b.interact(fr.expand(2.0), Id::unique(("fix", id, i)), Sense::click()); g.name(|| format!("fix:{i}"), fr); if fq.hovered() { p.hline(fr.x_range(), fr.bottom(), Stroke::new(1.0, t.acc)); b.ctx().set_cursor_icon(CursorIcon::PointingHand); } p.galley(fr.min, f, t.acc); if fq.clicked() { g.act(id, Act::Fix(Some(i))); continue; } }
                if q.clicked() { g.act(id, Act::Issue(i)); } else if q.secondary_clicked() { let f = x.file.as_deref().unwrap_or(&self.main); g.popup(id, vec![MenuItem::new("Go to line", Act::Issue(i)), MenuItem::new("Copy message", Act::Copy(x.line.map_or(x.msg.clone(), |l| format!("{} ({f}:{l})", x.msg)))), MenuItem::Sep, MenuItem::new("Recompile", Act::Compile)]); }
            }
        });
    }
    pub fn select_raw(&mut self, ctx: &Context) { if let Some(id) = self.comp.raw_id { let mut s = text_edit::TextEditState::load(ctx, id).unwrap_or_default(); s.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(self.comp.raw.chars().count())))); s.store(ctx, id); ctx.memory_mut(|m| m.request_focus(id)); } }
}
#[cfg(test)]
mod tests {
    #[test]
    fn half_typed_lines() {
        let u = |s: &str| super::unfinished(s, &|n| n == "own");
        for s in ["\\section", "abc \\", "\\textbf{x", "a $x", "\\cite  ", "\\own", "\\section*", "\\frac{a}{"] { assert!(u(s), "{s}"); }
        for s in ["\\item", "a \\\\", "\\textbf{x}", "$x$", "text", "$$ a", "\\% {} \\{", "x % \\section", "\\$5"] { assert!(!u(s), "{s}"); }
    }
}
