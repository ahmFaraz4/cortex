//! One open project: its files, saving, tabs, compiling. It keeps its whole state while another project is shown.
use crate::{comp::Comp, crash, dlg::Dlg, files::Side, g::*, layout::{Layout, Pane}, switcher::{Entry, Switcher}};
use egui::{Color32, ColorImage, Context, Key, TextureHandle, TextureOptions};
use parking_lot::Mutex;
use rc_core::{paths, util, Jobs};
use rc_editor::EditorView;
use rc_pdfview::PdfView;
use rc_project::{home::Opened, ops, Config, DocNote, Docs, Node};
use rc_text::{Buffer, Pos};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

/// What a tab shows.
pub enum Kind { Text(Box<EditorView>), Image(Option<Result<TextureHandle, String>>), Pdf(Box<PdfView>), Binary }
pub struct Tab { pub rel: String, pub kind: Kind, pub born: f64, /// scroll, start and end of the selection (UTF-16 offsets), applied when the text is there
    restore: Option<[f64; 3]>, /// place to go to when the text is there
    goto: Option<Goto>, /// from the last session: a missing file is skipped silently
    quiet: bool }
#[derive(Clone, Debug)]
pub struct Goto { pub line: usize, pub col: usize, pub hint: Option<rc_pdfview::WordHint> }
/// Work on files that needs everything saved first.
#[derive(Clone, Debug)]
pub enum Op { Move(String, String), Trash(String), Duplicate(String), Import(Vec<PathBuf>, String, Option<ops::Existing>), Main(String) }
pub enum Msg {
    Tree(Vec<Node>, Option<Vec<String>>), Image(String, Result<ColorImage, String>), New(Result<String, String>, bool), Moved(Result<ops::Moved, String>), Trashed(Result<String, String>), Copied(Result<String, String>),
    Conflict(Vec<PathBuf>, String, Vec<String>), Imported(ops::Imported, String), Main(Result<Config, String>, String), Engine(Result<Config, String>),
    Source(Option<rc_tex::synctex::SourcePos>, Option<rc_pdfview::WordHint>), Place(Option<rc_tex::synctex::PdfPos>), Pick(Vec<String>), Upload(Vec<PathBuf>), Toast(String), Tex(bool), Paste(String), Env(String, std::ffi::OsString), Cli(Option<PathBuf>), Attach(Vec<String>), Fix(Box<rc_claude_ui::FixInfo>),
}
/// All files of the tree, relative, without the build folder.
pub fn all_files(l: &[Node], f: &mut Vec<String>) { for n in l { if n.dir { if n.rel != "build" { all_files(&n.kids, f); } } else { f.push(n.rel.clone()); } } }
pub struct Outline { pub level: usize, pub text: String, pub line: usize }

pub struct Proj {
    pub id: u64, pub dir: String, pub name: String, pub cfg: Config, pub main: String, pub dot: Dot, pub status: String, pub status_tip: String,
    pub docs: Docs, pub tabs: Vec<Tab>, pub cur: Option<String>, pub lang: rc_lang::Lang, pub previews: rc_lang::Previews, pub jobs: Jobs<Msg>,
    pub tree: Vec<Node>, pub side: Side, pub outline: Vec<Outline>, outline_at: Option<f64>, pub bib: Option<String>,
    pub typed_at: f64, save_at: Option<f64>, scan_at: Option<f64>, calm_at: Option<f64>, tabs_at: Option<f64>, tabs_ready: bool,
    pub comp: Comp, pub claude: crate::claude::Claude, pub ol: crate::ol::Ol, pub pdf: Arc<Mutex<PdfView>>, pub pdf_acts: Arc<Mutex<Vec<rc_pdfview::PdfAction>>>, pub pdf_tab: bool, pub pdf_win: bool, pub win_pos: Option<egui::Pos2>,
    /// the pane in use, and the tabs used before (keys as in the Ctrl+Tab list)
    pub last: Pane, pub mru: Vec<String>, mru_at: Option<f64>, pub half: Option<bool>, pub lay: Layout, lay_at: Option<f64>, pub ui: crate::panes::PaneState,
    pub gr: std::collections::HashMap<String, Vec<rc_lang::grammar::GrItem>>, pub checker: rc_lang::grammar::Checker, pub find: rc_editor::FindBar, /// what autocorrect did last, for the footer
    pub info: String, pub dlg: Option<Dlg>, ops: Vec<Op>, closing: Vec<String>, bye: bool, /// waits for the answer about Overleaf
    leaving: bool, closed: bool, pub texbin: String,
}
impl Proj {
    pub fn new(id: u64, o: Opened, g: &mut G) -> Proj {
        let w = g.waker.clone(); let lang = rc_lang::Lang::new(w.clone()); lang.set_options(&g.s); let previews = rc_lang::Previews::new(&lang, w.clone());
        previews.set_pdf_loader(|p, width| rc_pdf::render_page(rc_pdf::Source::Path(p.into()), 0, width).ok().map(|i| rc_lang::RgbaImage { w: i.size[0], h: i.size[1], rgba: i.pixels.iter().flat_map(|c| c.to_array()).collect() }));
        let mut pdf = PdfView::new(&g.ctx); if let Some(l) = g.s.pdf_refs.get(&o.path) { pdf.set_references(l); }
        let jobs = Jobs::new(w.clone()); let docs = Docs::new(paths::expand(&o.path), w.clone()); let lay = g.s.layouts.get(&o.path).map(Layout::parse).unwrap_or_default();
        let want: Vec<String> = g.s.ed_tabs.get(&o.path).and_then(|t| t["open"].as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
        let (dir, show) = (paths::expand(&o.path), g.s.show_build); jobs.spawn(move || { let have = want.into_iter().filter(|r| dir.join(r).is_file()).collect(); Msg::Tree(rc_project::read_tree(&dir, show), Some(have)) });
        let ol = crate::ol::Ol::new(g, &o.path, &o.name);
        Proj { id, name: o.name, main: o.main, cfg: o.config, dot: Dot::Idle, status: "Ready".into(), status_tip: String::new(), docs, tabs: vec![], cur: None, previews, lang, jobs, tree: vec![], side: Side::default(), outline: vec![], outline_at: None, bib: None,
            typed_at: -1e9, save_at: None, scan_at: None, calm_at: None, tabs_at: None, tabs_ready: false, comp: Comp::new(w.clone()), claude: crate::claude::Claude::new(w, g.s.claude_open), ol, pdf: Arc::new(Mutex::new(pdf)), pdf_acts: Default::default(), pdf_tab: lay.dock, pdf_win: false, win_pos: None,
            last: Pane::Ed, mru: vec![], mru_at: None, half: None, lay, lay_at: None, ui: Default::default(), gr: Default::default(), checker: rc_lang::grammar::Checker::new(g.waker.clone()), find: Default::default(), info: String::new(), dlg: None, ops: vec![], closing: vec![], bye: false, leaving: false, closed: false, texbin: g.s.texbin.clone(), dir: o.path }
    }
    pub fn path(&self, rel: &str) -> PathBuf { paths::expand(&self.dir).join(rel) }
    pub fn tab(&self, rel: &str) -> Option<&Tab> { self.tabs.iter().find(|t| t.rel == rel) }
    pub fn cur_tab(&self) -> Option<&Tab> { self.tab(self.cur.as_deref()?) }
    fn view(&mut self, rel: &str) -> Option<&mut EditorView> { match &mut self.tabs.iter_mut().find(|t| t.rel == rel)?.kind { Kind::Text(v) => Some(v), _ => None } }
    /// The open text file and its view.
    /// Like `editing`, for commands that change the text: refused while Overleaf changes the files. Every such command goes through here.
    pub fn writing(&mut self, g: &mut G) -> Option<(&mut EditorView, &mut Buffer)> { if self.ol.read_only() { g.toast(ops::SYNC_RUNS); return None; } self.editing() }
    pub fn editing(&mut self) -> Option<(&mut EditorView, &mut Buffer)> { let rel = self.cur.clone()?; let v = match &mut self.tabs.iter_mut().find(|t| t.rel == rel)?.kind { Kind::Text(v) => v, _ => return None }; Some((v, &mut self.docs.get_mut(&rel)?.buf)) }
    /// The keyboard belongs to the text of the current tab.
    pub fn in_editor(&self, ctx: &egui::Context) -> bool { matches!(self.cur_tab().map(|t| &t.kind), Some(Kind::Text(v)) if ctx.memory(|m| m.has_focus(v.id()))) && !(self.pdf_tab && self.docked()) }
    /// Everything outside the editor that typing can change.
    pub fn around(&self) -> String { let l = &self.comp; format!("{:?} {} {} {:?} {:?} {} {} {} {}", self.dot, self.status, self.status_tip, self.cur, self.docs.iter().map(|d| d.1.dirty()).collect::<Vec<_>>(), l.log, l.issues.len(), self.outline.len(), self.pdf_tab) }
    /// Wakes the app for the next due timer.
    pub fn arm(&self, g: &G) { if let Some(t) = [self.save_at, self.scan_at, self.calm_at, self.tabs_at, self.outline_at, self.lay_at, self.mru_at, self.comp.at].into_iter().flatten().reduce(f64::min) { g.ctx.request_repaint_after_secs((t - g.now).max(0.0) as f32 + 0.003); } }
    pub fn typing(&self, g: &G) -> bool { g.now - self.typed_at < 0.35 }
    pub fn docked(&self) -> bool { (self.lay.dock || self.half.is_some()) && !self.pdf_win }
    pub fn side_shown(&self, g: &G) -> bool { if self.half.is_some() { !g.s.split_side["hidden"].as_bool().unwrap_or(false) } else { !self.lay.side_hidden } }

    // ---- tabs ----
    pub fn open(&mut self, rel: &str, g: &mut G) { self.save_now(); self.add_tab(rel, false, g); self.show(rel, g); }
    fn add_tab(&mut self, rel: &str, quiet: bool, g: &mut G) {
        if self.tab(rel).is_some() { return; } let e = util::ext_of(rel);
        let kind = if util::is_text(rel) || e.is_empty() { self.docs.open(rel); Kind::Text(Default::default()) }
            else if util::is_img(rel) { let (p, r) = (self.path(rel), rel.to_string()); self.jobs.spawn(move || Msg::Image(r, picture(&p))); Kind::Image(None) }
            else if e == "pdf" { Kind::Pdf(Box::new(PdfView::file(&g.ctx, self.path(rel)))) } else { Kind::Binary };
        self.tabs.push(Tab { rel: rel.into(), kind, born: g.now, restore: None, goto: None, quiet });
    }
    pub fn show(&mut self, rel: &str, g: &mut G) { if self.cur.as_deref() != Some(rel) { self.cur = Some(rel.into()); self.ui.shown_at = g.now; self.ui.to_tab = true; } self.pdf_tab = false; self.set_last(Pane::Ed, g); if let Some(v) = self.view(rel) { v.focus(); } self.outline_at = Some(g.now); self.tabs_soon(g); }
    pub fn goto(&mut self, rel: &str, to: Goto, g: &mut G) { self.open(rel, g); if let Some(t) = self.tabs.iter_mut().find(|t| t.rel == rel) { t.goto = Some(to); } self.arrive(rel, g); }
    /// The text is there: puts caret and scroll position where they belong.
    fn arrive(&mut self, rel: &str, g: &mut G) {
        let (Some(t), Some(d)) = (self.tabs.iter_mut().find(|t| t.rel == rel), self.docs.get_mut(rel)) else { return }; let Kind::Text(v) = &mut t.kind else { return };
        if let Some([y, a, b]) = t.restore.take() { d.buf.sel = rc_text::Sel { anchor: from_utf16(&d.buf, a as usize), head: from_utf16(&d.buf, b as usize) }; v.set_scroll_top(y); }
        if let Some(to) = t.goto.take() { let mut p = Pos::new(to.line, to.col); if let Some(h) = &to.hint { let h = rc_tex::synctex::WordHint { word: h.word.clone(), before: h.before.clone(), after: h.after.clone() }; if let Some((l, c)) = rc_tex::synctex::locate_hint(&d.buf.text(), to.line as u32 + 1, &h) { p = Pos::new((l as usize).max(1) - 1, c); } } v.goto(&mut d.buf, p.line, p.col); }
        if self.cur.as_deref() == Some(rel) { self.outline_at = Some(g.now); g.ctx.request_repaint(); }
    }
    pub fn select(&mut self, rel: &str, a: Pos, b: Pos, g: &mut G) { self.pdf_tab = false; if let (Some(Tab { kind: Kind::Text(v), .. }), Some(d)) = (self.tabs.iter_mut().find(|t| t.rel == rel), self.docs.get_mut(rel)) { v.select(&mut d.buf, a, b); } g.ctx.request_repaint(); }
    /// The file does not exist any more: its tab goes, nothing is written.
    pub fn gone(&mut self, rel: &str, g: &mut G) { crash::saved(&paths::norm(&self.path(rel))); self.drop_tab(rel, g); }
    /// Pictures and PDF files in tabs may have changed on the disk.
    pub fn reload_shown(&mut self, g: &mut G) { let l: Vec<String> = self.tabs.iter().filter(|t| matches!(t.kind, Kind::Image(_))).map(|t| t.rel.clone()).collect(); for r in l { let (p, x) = (self.path(&r), r.clone()); self.jobs.spawn(move || Msg::Image(x, picture(&p))); } for t in &mut self.tabs { if let Kind::Pdf(v) = &mut t.kind { v.reload_current(); } } g.ctx.request_repaint(); }
    fn tabs_soon(&mut self, g: &G) { if self.tabs_at.is_none_or(|t| t > g.now + 0.15) { self.tabs_at = Some(g.now + 0.15); } }
    /// Caret or scroll position moved: remembered 5 s later.
    pub fn moved(&mut self, g: &G) { if self.tabs_at.is_none() { self.tabs_at = Some(g.now + 5.0); } }
    fn remember_tabs(&mut self, g: &mut G) {
        if !self.tabs_ready { return; } let mut pos = serde_json::Map::new();
        for t in &self.tabs { if let Kind::Text(v) = &t.kind { let p = match (&t.restore, self.docs.get(&t.rel)) { (Some(r), _) => *r, (_, Some(d)) => [v.scroll_top().round(), utf16(&d.buf, d.buf.sel.range().0) as f64, utf16(&d.buf, d.buf.sel.range().1) as f64], _ => continue }; if p.iter().any(|x| *x != 0.0) { pos.insert(t.rel.clone(), json!([p[0] as i64, p[1] as i64, p[2] as i64])); } } }
        let n = json!({"open": self.tabs.iter().map(|t| &t.rel).collect::<Vec<_>>(), "cur": self.cur, "pos": pos});
        if self.tabs.is_empty() { if g.s.ed_tabs.remove(&self.dir).is_some() { g.save(); } } else if g.s.ed_tabs.get(&self.dir) != Some(&n) { g.s.ed_tabs.insert(self.dir.clone(), n); g.save(); }
    }
    fn finish_restore(&mut self, have: Vec<String>, g: &mut G) {
        let m = g.s.ed_tabs.get(&self.dir).cloned().unwrap_or(Value::Null); let early = self.cur.take();
        for r in &have { self.add_tab(r, true, g); if let (Some(t), Some(p)) = (self.tabs.iter_mut().find(|t| t.rel == *r), m["pos"][r].as_array()) { t.restore = Some([0, 1, 2].map(|i| p.get(i).and_then(Value::as_f64).unwrap_or(0.0))); } self.arrive(r, g); }
        let cur = early.or_else(|| m["cur"].as_str().filter(|c| have.iter().any(|r| r == c)).map(String::from)).or_else(|| have.last().cloned()).unwrap_or(self.main.clone());
        let pdf = self.pdf_tab; self.add_tab(&cur, false, g); self.show(&cur, g); self.pdf_tab = pdf; self.tabs_ready = true;
        if !util::dir_of(&self.main).is_empty() { for d in ops::ancestors(&self.main) { self.side.open.insert(d); } } for f in ["sections", "chapters"] { if self.tree.iter().any(|n| n.rel == f) { self.side.open.insert(f.into()); } }
        self.side.rows.clear(); self.compile(false, g); self.check_tex(g);
    }
    fn close_file(&mut self, rel: &str, g: &mut G) { if self.tab(rel).is_none() { return; } self.save_now(); if !self.closing.iter().any(|r| r == rel) { self.closing.push(rel.into()); } g.ctx.request_repaint(); }
    fn drop_tab(&mut self, rel: &str, g: &mut G) { self.tabs.retain(|t| t.rel != rel); if self.cur.as_deref() == Some(rel) { self.cur = None; if let Some(l) = self.tabs.last().map(|t| t.rel.clone()) { let p = self.pdf_tab; self.show(&l, g); self.pdf_tab = p; } self.outline_at = Some(g.now); } self.tabs_soon(g); }

    // ---- saving ----
    /// The user changed the text of `rel`.
    pub fn changed(&mut self, rel: &str, g: &mut G) {
        self.typed_at = g.now; self.save_at = Some(g.now + 0.25); self.calm_at = Some(g.now + 0.36); self.outline_at = Some(g.now + 0.3); self.scan_at = Some(g.now + 1.2); self.comp.at = None; self.docs.set_active(false); self.comp.c.set_typing(true); self.moved(g);
        if let Some(d) = self.docs.get(rel) { crash::unsaved(&self.dir, &paths::norm(&self.path(rel)), d.buf.snapshot()); }
    }
    /// What the editor asks for.
    pub fn edited(&mut self, l: Vec<rc_editor::EditorAction>, rel: &str, g: &mut G) {
        use rc_editor::EditorAction::*;
        for a in l { match a { Changed => self.changed(rel, g), ContextMenu(_) => { let m = self.edit_menu(g); g.popup(self.id, m); } Toast(t) => g.toast(t), AddWord(w) => { self.lang.add_user_word(&w); g.act(0, Act::Words(vec![w])); } AutoInfo(t) => self.info = t, Review(i) => if let Some(o) = &mut self.ol.o { o.reveal(&i); } } }
    }
    pub fn save_now(&mut self) { self.save_at = None; self.docs.save_all(); }
    pub fn flush(&mut self) { self.docs.save_all(); }
    pub fn settled(&self) -> bool { self.docs.settled() }
    pub fn keep_unsaved(&mut self) { for (r, d) in self.docs.iter().filter(|x| x.1.dirty()) { crash::keep(&self.dir, &paths::norm(&self.path(r)), &d.buf.snapshot().text()); } }
    pub fn shutdown(&mut self, g: &mut G) { self.remember_tabs(g); self.comp.c.cancel(); self.claude.p.stop_all(); self.checker.cancel(); }
    pub fn focused(&mut self) { self.docs.check_now(); }
    pub fn start_close(&mut self, g: &mut G) { if self.ol.linked() { if self.ol.working() { g.toast("Finishing the Overleaf sync…"); } self.leaving = true; self.ol.ask(); return g.ctx.request_repaint(); } self.leave(g); }
    fn leave(&mut self, g: &mut G) { self.docs.save_all(); self.bye = true; g.ctx.request_repaint(); }
    pub fn closed(&self) -> bool { self.closed }
    fn notes(&mut self, g: &mut G) {
        for n in self.docs.poll() {
            if let Some(t) = n.toast(if self.claude.p.is_busy() { "Claude" } else { "Another program" }) { let quiet = matches!(&n, DocNote::OpenFailed { rel, .. } if self.tab(rel).is_some_and(|t| t.quiet)); if !quiet { g.toast(t); } }
            match n {
                DocNote::Opened { rel } => { if let Some(t) = self.tabs.iter_mut().find(|t| t.rel == rel) { t.quiet = false; } self.arrive(&rel, g); } DocNote::OpenFailed { rel, .. } => self.drop_tab(&rel, g),
                DocNote::Saved { rel } => if self.docs.get(&rel).is_some_and(|d| !d.dirty()) { crash::saved(&paths::norm(&self.path(&rel))); },
                DocNote::Outside { .. } => { self.scan_at = Some(g.now + 1.2); self.outline_at = Some(g.now); if g.s.auto && !self.claude.p.is_busy() { self.compile_soon(g); } } DocNote::Lost { lines, .. } => crate::clip::set_text(lines), _ => {}
            }
        }
    }

    // ---- every frame, also in the background ----
    pub fn poll(&mut self, g: &mut G) {
        if let Some(r) = self.checker.poll() { g.toast(r.message()); self.gr.insert(r.file, r.items); }
        self.notes(g); for m in self.jobs.poll() { self.message(m, g); } self.comp_poll(g); let acts = std::mem::take(&mut *self.pdf_acts.lock()); if !acts.is_empty() { self.pdf_do(acts, g); }
        self.ol_poll(g); if self.leaving && let Some(ok) = self.ol.may.take() { self.leaving = false; if ok { self.leave(g); } }
        if self.save_at.is_some_and(|t| t <= g.now) && (self.ol.busy() || g.hold_saves) { self.save_at = Some(g.now + 0.25); }   // not while a sync writes the files
        if due(&mut self.save_at, g) { self.docs.save_all(); if g.s.auto { self.compile_soon(g); } }
        if due(&mut self.calm_at, g) { self.docs.set_active(!self.ol.busy()); self.comp.c.set_typing(false); }
        if due(&mut self.scan_at, g) { self.scan(); } if due(&mut self.outline_at, g) { self.make_outline(); } if due(&mut self.tabs_at, g) { self.remember_tabs(g); }
        if due(&mut self.lay_at, g) { g.s.layouts.insert(self.lay_key(), self.lay.json()); g.save(); } if due(&mut self.mru_at, g) { self.note_used(); }
        if self.docs.settled() {
            for r in std::mem::take(&mut self.closing) { if self.docs.close(&r, false) { self.drop_tab(&r, g); } else { g.toast(format!("{r} could not be saved — the tab stays open")); } }
            if self.docs.failed().is_empty() { for o in std::mem::take(&mut self.ops) { self.run_op(o); } } else { self.ops.clear(); }
            if self.bye { if self.docs.failed().is_empty() { self.shutdown(g); self.closed = true; } else { self.bye = false; let f = self.docs.failed().join(", "); g.toast(format!("{f} could not be saved — the project stays open")); } }
        }
        self.comp_tick(g);
    }
    fn message(&mut self, m: Msg, g: &mut G) {
        match m {
            Msg::Tree(t, have) => { self.tree = t; self.side.rows.clear(); self.docs.set_project_texts(rc_project::project_texts(&self.tree)); if let Some(h) = have { self.finish_restore(h, g); self.scan(); } else { self.scan_at = Some(g.now + 1.2); } self.find_bib(); }
            Msg::Image(rel, r) => { let t = r.map(|i| g.ctx.load_texture(&rel, i, TextureOptions::LINEAR)); if let Some(Tab { kind: Kind::Image(x), .. }) = self.tabs.iter_mut().find(|t| t.rel == rel) { *x = Some(t); } }
            Msg::New(Ok(rel), dir) => { for d in ops::ancestors(&rel) { self.side.open.insert(d); } self.refresh(g); if dir { self.side.open.insert(rel); } else { self.open(&rel, g); } }
            Msg::New(Err(e), _) | Msg::Moved(Err(e)) | Msg::Trashed(Err(e)) | Msg::Copied(Err(e)) => if !e.is_empty() { g.toast(e); self.refresh(g); },
            Msg::Moved(Ok(m)) => {
                self.docs.moved(&m.from, &m.to); for (r, a, b) in &m.edits { self.docs.apply_own(r, a, b); } let f = |r: &str| if r == m.from { m.to.clone() } else { match r.strip_prefix(&m.from).filter(|x| x.starts_with('/')) { Some(x) => format!("{}{x}", m.to), None => r.into() } };
                for t in &mut self.tabs { t.rel = f(&t.rel); } if let Some(c) = &mut self.cur { *c = f(c); } self.side.open = self.side.open.iter().map(|x| f(x)).collect(); self.side.sel = f(&self.side.sel); for d in ops::ancestors(&m.to) { self.side.open.insert(d); }
                if let Some(c) = g.s.tab_colors.get_mut(&self.dir) { *c = std::mem::take(c).into_iter().map(|(k, v)| (match k.strip_prefix("f:") { Some(r) => format!("f:{}", f(r)), None => k }, v)).collect(); }
                self.main = m.main.clone(); if let Some(t) = m.toast() { g.toast(t); } self.tabs_soon(g); self.refresh(g); if g.s.auto { self.compile_soon(g); }
            }
            Msg::Trashed(Ok(rel)) => { self.docs.removed(&rel); for r in self.tabs.iter().map(|t| t.rel.clone()).filter(|r| *r == rel || r.starts_with(&format!("{rel}/"))).collect::<Vec<_>>() { crash::saved(&paths::norm(&self.path(&r))); self.drop_tab(&r, g); } self.refresh(g); }
            Msg::Copied(Ok(rel)) => { g.toast(format!("Created {rel}")); self.refresh(g); }
            Msg::Conflict(l, dir, names) => if names.is_empty() { self.op(Op::Import(l, dir, Some(ops::Existing::KeepBoth))); } else { self.dlg = Some(Dlg::exists(l, dir, &names)); },
            Msg::Imported(i, dir) => { for e in &i.errors { g.toast(e.clone()); } if i.errors.is_empty() && !i.added.is_empty() { g.toast(i.toast(&dir)); } if !dir.is_empty() { self.side.open.insert(dir); } self.refresh(g); }
            Msg::Main(r, rel) => match r { Ok(c) => { self.cfg = with_detected(c, &self.cfg); self.main = rel.clone(); self.find_bib(); g.toast(format!("{rel} is now the main document")); self.scan(); self.compile(false, g); } Err(e) => g.toast(e) },
            Msg::Engine(r) => { match r { Ok(c) => self.cfg = c, Err(e) => g.toast(format!("The compiler could not be stored: {e}")) } self.scan(); self.compile(false, g); }
            Msg::Source(p, hint) => match p { None => g.toast(rc_tex::synctex::NO_SOURCE), Some(p) if !p.exists => g.toast(format!("Source: {}", p.file)), Some(p) => { self.goto(&p.file.clone(), Goto { line: p.line.max(1) as usize - 1, col: 0, hint }, g); if self.pdf_win { g.ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus); } } },
            Msg::Place(p) => match p { None => g.toast(rc_tex::synctex::NO_PDF), Some(p) => { if !self.pdf_win { if self.docked() { self.pdf_tab = true; } else { self.front(Pane::Pv, g); } } self.pdf.lock().show_position(p.page, p.y); if self.pdf_win { g.ctx.request_repaint_of(self.win_id()); } } },
            Msg::Pick(l) => { { let mut p = self.pdf.lock(); for x in &l { p.open_reference(x); } } if !l.is_empty() { self.front(Pane::Pv, g); if self.docked() { self.pdf_tab = true; } } }
            Msg::Upload(l) => { let d = self.side.sel.clone(); self.import(l, d); } Msg::Toast(t) => g.toast(t), Msg::Tex(ok) => { self.comp.no_tex = !ok; self.comp.checking = false; } Msg::Cli(p) => self.check_grammar(p, g), Msg::Env(b, p) => self.claude.env = Some((b, p)), Msg::Attach(l) => if !l.is_empty() { self.claude.p.attach(l); }, Msg::Fix(f) => self.send_fix(*f, g), Msg::Paste(t) => self.act(Act::Ed(rc_editor::Cmd::Paste(t)), g),
        }
    }
    pub fn refresh(&mut self, g: &G) { let (d, s) = (paths::expand(&self.dir), g.s.show_build); self.jobs.spawn(move || Msg::Tree(rc_project::read_tree(&d, s), None)); }
    pub fn job(&self) -> rc_tex::Job { rc_tex::Job::new(paths::expand(&self.dir), &self.main) }
    pub fn scan(&self) {
        let mut files = vec![]; all_files(&self.tree, &mut files);
        self.lang.scan(rc_lang::ScanInput { project: rc_lang::Project { dir: paths::expand(&self.dir), main: self.main.clone(), build: self.job().build_dir(), lang: self.cfg.lang().map(Into::into) }, files, open: self.docs.iter().map(|(r, d)| (r.clone(), d.buf.snapshot())).collect() });
    }
    /// The bibliography the main file loads, else the first .bib of the project.
    pub fn find_bib(&mut self) {
        let bibs: Vec<String> = rc_project::project_texts(&self.tree).into_iter().filter(|r| util::ext_of(r) == "bib").collect(); self.bib = bibs.first().cloned(); if bibs.len() < 2 { return; }
        let main = self.docs.get(&self.main).map(|d| d.buf.snapshot().text()).or_else(|| self.lang.index().text(&self.main).map(|t| t.to_string())).unwrap_or_default(); let md = util::dir_of(&self.main);
        static R: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\\(?:addbibresource(?:\[[^\]]*\])?|bibliography)\{([^}]+)\}").unwrap());
        for c in R.captures_iter(&rc_tex::strip_comments(&main)) { for f in c[1].split(',') { let f = f.trim().trim_start_matches("./"); if f.is_empty() { continue; } let f = if f.to_lowercase().ends_with(".bib") { f.to_string() } else { format!("{f}.bib") }; let rel = util::join_rel(md, &f); if let Some(h) = bibs.iter().find(|b| **b == rel || **b == f || b.to_lowercase() == rel.to_lowercase()) { self.bib = Some(h.clone()); return; } } }
    }
    fn make_outline(&mut self) {
        static R: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^\s*\\(part|chapter|section|subsection|subsubsection|frametitle|begin\{frame\}\{)\*?(?:\[[^\]]*\])?\{?([^}\n]*)").unwrap());
        self.outline.clear(); let Some(d) = self.cur.as_ref().and_then(|c| self.docs.get(c)) else { return };
        for (i, l) in d.buf.lines().iter().enumerate() { if !l.trim_start().starts_with('\\') { continue; } if let Some(c) = R.captures(l) { let t = c[2].trim(); if !t.is_empty() { self.outline.push(Outline { level: match &c[1] { "part" | "chapter" => 0, "subsection" => 2, "subsubsection" => 3, _ => 1 }, text: t.into(), line: i }); } } }
    }

    /// Settings were saved. `engine`: new compiler of this project ("" = the default one), written before it compiles.
    pub fn settings_changed(&mut self, engine: Option<String>, compile: bool, g: &mut G) {
        self.lang.set_options(&g.s); self.texbin = g.s.texbin.clone(); self.refresh(g); self.check_tex(g);
        if let Some(e) = engine { let d = paths::expand(&self.dir); return self.jobs.spawn(move || Msg::Engine(Config::update(&d, &[("engine", if e.is_empty() { Value::Null } else { e.into() })]).map_err(|e| e.to_string()))); }
        self.scan(); if compile { self.compile(false, g); }
    }
    pub fn unsaved(&self) -> usize { self.docs.iter().filter(|x| x.1.dirty()).count() }

    // ---- file operations ----
    /// Refused while a sync changes the files.
    fn syncing(&self, g: &mut G) -> bool { let b = self.ol.busy(); if b { g.toast(ops::SYNC_RUNS); } b }
    pub fn op(&mut self, o: Op) { self.save_now(); self.ops.push(o); self.jobs.waker().wake(); }
    fn run_op(&mut self, o: Op) {
        let (f, main) = (self.docs.files(), self.main.clone());
        match o {
            Op::Move(a, b) => self.jobs.spawn(move || Msg::Moved(ops::move_path(&f, &a, &b, &main))), Op::Trash(r) => self.jobs.spawn(move || Msg::Trashed(ops::delete(&f, &r, &main).map(|_| r))),
            Op::Duplicate(r) => self.jobs.spawn(move || Msg::Copied(ops::duplicate(&f, &r))), Op::Import(l, d, None) => self.jobs.spawn(move || { let c = ops::import_conflicts(&f, &l, &d); Msg::Conflict(l, d, c) }),
            Op::Import(l, d, Some(e)) => self.jobs.spawn(move || Msg::Imported(ops::import_files(&f, &l, &d, e), d)), Op::Main(r) => self.jobs.spawn(move || Msg::Main(Config::update(f.dir(), &[("main", r.as_str().into())]).map_err(|e| e.to_string()), r)),
        }
    }
    pub fn import(&mut self, l: Vec<PathBuf>, dir: String) { if !l.is_empty() { self.op(Op::Import(l, dir, None)); } }
    pub fn rel_to_main(&self, rel: &str) -> String { ops::rel_to_main(rel, util::dir_of(&self.main)) }
    pub fn insert_text(&mut self, t: &str, g: &mut G) { let Some(rel) = self.cur.clone() else { return }; let Some((v, b)) = self.writing(g) else { return }; b.insert(t); v.focus(); self.changed(&rel, g); g.ctx.request_repaint(); }

    // ---- panes in use, Ctrl+Tab ----
    pub fn set_last(&mut self, p: Pane, g: &G) { self.last = p; self.mru_at = Some(g.now + 0.25); }
    fn cur_key(&self) -> String { match self.last { Pane::Cl => "cl:cl".into(), Pane::Rv => "rv:rv".into(), Pane::Side if self.lay.group(Pane::Side).is_some() => "side:side".into(), Pane::Pv if !self.docked() && (self.pdf_tabbed() || self.pdf.lock().tabs("").len() > 1) => format!("pv:{}", self.pdf.lock().current()), _ if self.pdf_tab && self.docked() => "ed:__pdf".into(), _ => self.cur.as_ref().map_or(String::new(), |c| format!("ed:{c}")) } }
    fn pdf_tabbed(&self) -> bool { !self.docked() && !self.pdf_win && self.lay.group(Pane::Pv).is_some() }
    fn note_used(&mut self) { let k = self.cur_key(); if k.is_empty() { return; } self.mru.retain(|x| *x != k); self.mru.insert(0, k); self.mru.truncate(80); }
    pub fn color(&self, g: &G, key: &str) -> Option<Color32> { let c = g.s.tab_colors.get(&self.dir)?.get(key)?; Color32::from_hex(c).ok() }
    pub fn overview(&mut self, g: &G, back: bool) -> Option<Switcher> {
        self.note_used(); let t = rc_ui::th(&g.ctx); let mut l = vec![]; let grp = format!("Editor tabs · {}", self.name);
        if self.docked() { let mut e = Entry::new("ed:__pdf", "PDF", "PDF of this project", &grp, "pdf", Act::PdfTab(true)); e.color = Some(t.ok); l.push(e); }
        for x in &self.tabs { let d = util::dir_of(&x.rel); let ext = util::ext_of(&x.rel); let mut e = Entry::new(format!("ed:{}", x.rel), util::base_name(&x.rel), if d.is_empty() { &self.name } else { d }, &grp, if ext.is_empty() { "txt" } else { &ext }, Act::Open(x.rel.clone())); e.dirty = self.docs.get(&x.rel).is_some_and(|d| d.dirty()); e.color = self.color(g, &format!("f:{}", x.rel)); l.push(e); }
        let refs = self.pdf.lock().tabs(&self.name); if refs.len() > 1 || self.pdf_tabbed() { for (i, r) in refs.iter().enumerate() { let mut e = Entry::new(format!("pv:{}", r.id), &*r.label, if i == 0 { "PDF built from your LaTeX".into() } else { paths::tilde(&r.path) }, "PDF tabs", if i == 0 { "pdf" } else { "pdfx" }, Act::PdfRef(r.id)); e.color = Some(if i == 0 { t.ok } else { self.color(g, &r.color_key).unwrap_or(t.mut_()) }); e.square = i > 0; l.push(e); } }
        l.push(Entry::new("cl:cl", "Claude", if self.claude.open { "Claude Code" } else { "Open the Claude panel" }, "Panels", "ai", Act::Claude(Some(true))));
        if self.ol.linked() { l.push(Entry::new("rv:rv", "Review", "Overleaf comments and changes", "Panels", "review", Act::Front(Pane::Rv))); }
        if self.lay.group(Pane::Side).is_some() { l.push(Entry::new("side:side", "Files", "File tree and outline", "Panels", "files", Act::Front(Pane::Side))); }
        for x in g.tabs.iter().filter(|x| x.id != self.id) { l.push(Entry::new(format!("proj:{}", x.id), &*x.name, paths::tilde(&x.dir), "Projects", "proj", Act::Activate(x.id))); } l.push(Entry::new("proj:home", "Home", "Recent projects, new project, Overleaf", "Projects", "home", Act::Home));
        Switcher::tabs(self.id, l, &self.cur_key(), &self.mru, back)
    }

    // ---- layout ----
    fn lay_key(&self) -> String { if self.half.is_some() { format!("{}|split", self.dir) } else { self.dir.clone() } }
    pub fn save_lay(&mut self, g: &G) { self.lay_at = Some(g.now + 0.4); }
    pub fn set_split(&mut self, half: Option<bool>, g: &mut G) {
        if self.half.is_some() == half.is_some() { self.half = half; return; } if self.lay_at.take().is_some() { g.s.layouts.insert(self.lay_key(), self.lay.json()); } self.half = half; self.lay = g.s.layouts.get(&self.lay_key()).map(Layout::parse).unwrap_or_default(); self.pdf_tab = half.is_none() && self.lay.dock; g.save();
        if half.is_none() { self.pdf.lock().view_mut().fit_width(); }
    }
    /// Brings a pane to the front of its area and unfolds the area.
    pub fn front(&mut self, p: Pane, g: &mut G) { if p == Pane::Pv && (self.docked() || self.pdf_win) { return; } let grp = self.lay.group(p).is_some(); if !grp && p != Pane::Side { return; } self.lay.front(p); if self.lay.folded(p) { self.fold(false, g); } self.save_lay(g); }
    fn fold(&mut self, v: bool, g: &mut G) { if self.half.is_some() { if !g.s.split_side.is_object() { g.s.split_side = json!({"hidden": false, "w": 240}); } g.s.split_side["hidden"] = json!(v); g.save(); } else { self.lay.side_hidden = v; self.save_lay(g); } self.ui.peek = false; }

    // ---- actions ----
    pub fn shortcut(&self, k: Key, shift: bool) -> Option<Act> {
        Some(match (k, shift) {
            (Key::G, true) => Act::Grammar, (Key::R, true) => Act::Review, (Key::M, true) => Act::Comment,
            (Key::S | Key::Enter, _) => Act::Compile, (Key::L, _) => Act::Logs, (Key::J, false) => Act::Claude(None), (Key::B, false) => Act::ToggleSide, (Key::Y | Key::J, true) => Act::Forward,
            (Key::F, false) if self.last == Pane::Pv || self.pdf_tab => Act::PdfFind, (Key::F, _) if self.pdf_tab => Act::PdfFind, (Key::F, _) => Act::Find, _ => return None,
        })
    }
    pub fn editor_focus(&self, c: &Context) -> bool { let f = c.memory(|m| m.focused()); f.is_some() && matches!(self.cur_tab().map(|t| &t.kind), Some(Kind::Text(v)) if Some(v.id()) == f) }
    pub fn focus(&mut self, _: &mut G) { if self.dlg.is_none() && !self.pdf_tab && let Some((v, _)) = self.editing() { v.focus(); } }
    pub fn dialog_open(&self) -> bool { self.dlg.is_some() || self.ol.dialog() }
    pub fn cancel_dialogs(&mut self) { self.dlg = None; }
    pub fn act(&mut self, a: Act, g: &mut G) {
        if matches!(a, Act::NewFile(_) | Act::NewFolder(_) | Act::Create(..) | Act::Rename(_) | Act::MoveInto(..) | Act::Trash(_) | Act::Duplicate(_) | Act::SetMain(_) | Act::Import(..) | Act::Upload | Act::DropFile(_)) && self.syncing(g) { return; }
        match a {
            Act::Compile => self.compile(false, g), Act::Clean => self.compile(true, g), Act::Auto => { g.s.auto = !g.s.auto; g.save(); if g.s.auto { self.compile(false, g); } }
            Act::ToggleSide => { let v = self.side_shown(g); self.fold(v, g); } Act::ResetLayout => { g.s.layouts.remove(&self.lay_key()); self.lay = Layout::default(); self.lay_at = None; self.pdf_tab = false; g.save(); g.toast("Panels reset to their normal size and position"); }
            Act::Claude(on) => self.toggle_claude(on, g), Act::Fix(i) => self.fix(i, g), Act::Attach(l) => self.claude.p.attach(l), Act::Front(Pane::Cl) => self.toggle_claude(Some(true), g), a @ (Act::Review | Act::Comment | Act::OlMenu(_)) => self.ol_act(a, g), Act::Front(Pane::Rv) => self.show_review(true, g),
            Act::Front(p) => { self.front(p, g); self.set_last(p, g); if p != Pane::Ed { g.ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f); }); } }
            Act::Drop(p, t, z) => { if t == Pane::Ed && z == crate::layout::Zone::Tab { if p == Pane::Pv { self.lay.dock = true; self.pdf_tab = true; self.save_lay(g); } return; } if p == Pane::Pv && self.docked() { self.lay.dock = false; self.pdf_tab = false; } self.lay.drop_pane(p, t, z); self.save_lay(g); }
            Act::Undock => { self.lay.dock = false; self.pdf_tab = false; self.save_lay(g); self.focus(g); } Act::PdfTab(on) => { self.pdf_tab = on; if !on { self.focus(g); } self.set_last(Pane::Ed, g); }
            Act::PopOut => { if !self.pdf_win { self.pdf_win = true; self.pdf_tab = false; } }
            Act::NewFile(d) => { if let Some(d) = d { self.side.sel = d; } self.dlg = Some(Dlg::new_entry(&self.side.sel, false)); } Act::NewFolder(d) => { if let Some(d) = d { self.side.sel = d; } self.dlg = Some(Dlg::new_entry(&self.side.sel, true)); }
            Act::Create(rel, dir) => { let f = self.docs.files(); self.jobs.spawn(move || Msg::New(if dir { ops::new_folder(&f, &rel) } else { ops::new_file(&f, &rel) }, dir)); }
            Act::Rename(r) => self.dlg = Some(Dlg::rename(&r)), Act::MoveInto(r, to) => if r != to { self.op(Op::Move(r, to)); },
            Act::Trash(r) => match ops::can_delete(&r, &self.main) { Err(e) => g.toast(e), Ok(()) => { let dir = ops::find(&self.tree, &r).is_some_and(|n| n.dir); self.dlg = Some(Dlg::trash(&r, dir)); } },
            Act::Duplicate(r) => self.op(Op::Duplicate(r)), Act::SetMain(r) => self.op(Op::Main(r)), Act::Refresh => self.refresh(g), Act::ToggleBuild => { g.s.show_build = !g.s.show_build; g.save(); self.refresh(g); }
            Act::Upload => self.jobs.spawn(move || Msg::Upload(rfd::FileDialog::new().set_title("Upload files").set_directory(paths::home().join("Documents")).pick_files().unwrap_or_default())),
            Act::Import(l, d) => { let d = d.unwrap_or(self.side.sel.clone()); self.import(l, d); }
            Act::Open(r) => self.open(&r, g), Act::Goto(r, line, col) => self.goto(&r, Goto { line, col, hint: None }, g), Act::Section(i) => if let (Some(r), Some(l)) = (self.cur.clone(), self.outline.get(i).map(|o| o.line)) { self.goto(&r, Goto { line: l, col: 0, hint: None }, g); },
            Act::Toggle(r) => { if !self.side.open.remove(&r) { self.side.open.insert(r.clone()); self.side.fresh = Some((r.clone(), g.now)); } self.side.sel = r; self.side.rows.clear(); }
            Act::Reveal(r) => { for d in ops::ancestors(&r) { self.side.open.insert(d); } self.side.rows.clear(); self.side.show = Some(r); self.front(Pane::Side, g); }
            Act::Close(r) => self.close_file(&r, g), Act::CloseOtherFiles(k) => { for r in self.tabs.iter().map(|t| t.rel.clone()).filter(|r| *r != k).collect::<Vec<_>>() { self.close_file(&r, g); } self.show(&k, g); } Act::CloseAllFiles => for r in self.tabs.iter().map(|t| t.rel.clone()).collect::<Vec<_>>() { self.close_file(&r, g); },
            Act::Color(k, c) => { let m = g.s.tab_colors.entry(self.dir.clone()).or_default(); if c.is_empty() { m.remove(&k); } else { m.insert(k, c); } if m.is_empty() { g.s.tab_colors.remove(&self.dir); } g.save(); }
            Act::Copy(t) => { crate::clip::set_text(t); g.toast("Copied"); }
            Act::InsertPath(r) => { if self.editing().is_none() { return g.toast("Open a .tex file first"); } let t = if util::ext_of(&r) == "tex" { format!("\\input{{{}}}", self.rel_to_main(&r).trim_end_matches(".tex")) } else { format!("\\includegraphics[width=0.8\\linewidth]{{{}}}", self.lang.gfx_ref(&r)) }; self.insert_text(&t, g); }
            Act::DropFile(r) => { let e = util::ext_of(&r); if util::is_img(&r) || e == "pdf" || e == "eps" { return self.figure(&r, g); } let t = if e == "tex" { format!("\\input{{{}}}", self.rel_to_main(&r).trim_end_matches(".tex")) } else { self.rel_to_main(&r) }; self.insert_text(&t, g); }
            Act::OpenDefault(r) => { let p = self.path(&r); open_default(p, &self.jobs); } Act::Explorer(r) => crate::app::explorer(self.path(&r)),
            Act::Logs => { self.comp.log = !self.comp.log; self.comp.raw_end = true; } Act::LogsOff => self.comp.log = false, Act::Issue(i) => self.issue(i, g), Act::Forward => self.forward(g), Act::PdfFind => { if self.docked() { self.pdf_tab = true; } self.pdf.lock().open_search(); }
            Act::PdfRef(i) => { self.front(Pane::Pv, g); self.set_last(Pane::Pv, g); self.pdf.lock().switch(i); if self.docked() { self.pdf_tab = true; } }
            Act::Reload => self.reload(g), Act::Autocorrect => { g.s.autocorrect = !g.s.autocorrect; g.save(); self.lang.set_options(&g.s); g.toast(format!("Autocorrect {}", if g.s.autocorrect { "on" } else { "off" })); }
            Act::Paste => self.jobs.spawn_with(|s| if let Some(t) = crate::clip::get_text() { s.send(Msg::Paste(t)); }),
            Act::Find => if self.editing().is_some() && let Some(d) = self.cur.as_ref().and_then(|c| self.docs.get(c)) { self.find.open(&d.buf); },
            Act::HintClick(h) => { if self.writing(g).is_none() { return; } let Some(rel) = self.cur.clone() else { return }; let (Some(Tab { kind: Kind::Text(v), .. }), Some(d)) = (self.tabs.iter_mut().find(|t| t.rel == rel), self.docs.get_mut(&rel)) else { return }; let mut cx = rc_editor::EditorCx::new(&g.s); cx.lang = Some(&self.lang); cx.grammar = self.gr.get_mut(&rel); let l = v.apply_hint(&g.ctx.clone(), &mut d.buf, &mut cx, h); self.edited(l, &rel, g); }
            Act::Grammar => { if self.editing().is_none() { return g.toast("Open a text file to check it"); } if self.checker.busy() { return g.toast("The grammar check is still running"); }
                self.jobs.spawn(|| Msg::Cli(if crate::testing::script().is_some() { std::env::var_os("RUSTYCORTEX_FAKE_CLAUDE").map(Into::into) } else { rc_term::cli::find() })); }
            Act::GrIgnore(i) => if let Some(l) = self.cur.as_ref().and_then(|c| self.gr.get_mut(c)) && i < l.len() { l.remove(i); },
            Act::RawAll => self.select_raw(&g.ctx), Act::AddWord(w) => { self.lang.add_user_word(&w); g.act(0, Act::Words(vec![w.clone()])); g.toast(format!("“{w}” added to your dictionary")); }
            Act::Ed(c) => { use rc_editor::Cmd::*; let Some(rel) = self.cur.clone() else { return }; let reads = matches!(c, Copy | SelectAll | FoldAll | UnfoldAll); if let Some((v, b)) = if reads { self.editing() } else { self.writing(g) } { v.focus(); let tab = g.s.tab_size as usize; if v.run(&g.ctx.clone(), b, tab, c) { self.changed(&rel, g); } } }
            _ => {}
        }
        g.ctx.request_repaint();
    }
    /// F5: what has the focus.
    fn reload(&mut self, g: &mut G) { if self.last == Pane::Pv || self.pdf_tab { self.pdf.lock().reload_current(); } else if let Some(Tab { kind: Kind::Pdf(v), .. }) = self.cur.clone().and_then(|c| self.tabs.iter_mut().find(|t| t.rel == c)) { v.reload_current(); } else { self.docs.check_now(); self.refresh(g); } }

    fn check_grammar(&mut self, claude: Option<PathBuf>, g: &mut G) {
        let Some(p) = claude else { return g.toast("The grammar check uses Claude Code. Install it first: irm https://claude.ai/install.ps1 | iex") }; let (Some(rel), dir) = (self.cur.clone(), paths::expand(&self.dir)) else { return };
        let Some((_, b)) = self.editing() else { return }; let t = b.text().to_string(); if let Err(e) = self.checker.start(&p, &dir, &rel, &t) { g.toast(e); }
    }

    // ---- tests ----
    pub fn idle(&self) -> bool { self.ol.opened && !self.ol.busy() && self.tabs_ready && self.settled() && !self.docs.any_dirty() && self.save_at.is_none() && self.comp.idle() && self.ops.is_empty() && self.closing.is_empty() && self.tabs.iter().all(|t| !matches!(t.kind, Kind::Image(None)) && t.restore.is_none() && t.goto.is_none()) }
    pub fn state(&self) -> Value {
        let d = self.cur.as_ref().and_then(|c| self.docs.get(c)); let (pdf, l) = (self.pdf.lock(), &self.comp);
        json!({"name": self.name, "main": self.main, "cur": self.cur, "open": self.tabs.iter().map(|t| &t.rel).collect::<Vec<_>>(), "dirty": self.docs.any_dirty(), "text": d.map(|d| d.buf.snapshot().text()), "line": d.map(|d| d.buf.sel.head.line + 1), "col": d.map(|d| d.buf.sel.head.col + 1), "selected": d.map(|d| d.buf.selected()), "marks": d.map(|d| d.marks.all().len()),
            "scroll": self.cur_tab().and_then(|t| if let Kind::Text(v) = &t.kind { Some(v.scroll_top()) } else { None }), "status": self.status, "tip": self.status_tip, "dot": format!("{:?}", self.dot), "issues": l.issues.len(), "log": l.log, "runs": l.runs, "side": !self.lay.side_hidden, "peek": self.ui.peek, "layout": self.lay.json(), "dock": self.docked(), "pdf_tab": self.pdf_tab, "pdf_win": self.pdf_win, "pdf": pdf.has_pdf(), "pdf_tabs": pdf.tabs("").len(),
            "last": self.last.key(), "claude": self.claude.open, "review": self.shown(Pane::Rv), "linked": self.ol.linked(), "syncing": self.ol.busy(), "no_tex": self.comp.no_tex, "ol_dialog": self.ol.dialog(), "claude_shown": self.shown(Pane::Cl), "claude_tabs": self.claude.p.tab_names().into_iter().map(|t| t.0).collect::<Vec<_>>(), "outline": self.outline.iter().map(|o| &o.text).collect::<Vec<_>>(), "rows": self.side.rows.iter().map(|r| &r.rel).collect::<Vec<_>>(), "dialog": self.dlg.is_some(), "bib": self.bib, "grammar": self.cur.as_ref().and_then(|c| self.gr.get(c)).map(|l| l.len()), "sel": self.side.sel})
    }
    pub fn command(&mut self, k: &str, v: &Value, g: &mut G) -> Result<bool, String> {
        let s = v.as_str().unwrap_or("");
        match k {
            "open_file" => self.open(s, g), "goto" => { let r = v["file"].as_str().map(String::from).or(self.cur.clone()).ok_or("no file")?; self.goto(&r, Goto { line: v["line"].as_u64().unwrap_or(1).max(1) as usize - 1, col: v["col"].as_u64().unwrap_or(1).max(1) as usize - 1, hint: None }, g); }
            "act" => match s { "popout" => self.act(Act::PopOut, g), "popin" => self.pdf_do(vec![rc_pdfview::PdfAction::BackToMain], g), "undock" => self.act(Act::Undock, g), "cut" => self.act(Act::Ed(rc_editor::Cmd::Cut), g), "comment" => self.act(Act::Ed(rc_editor::Cmd::ToggleComment), g), "undo" => self.act(Act::Ed(rc_editor::Cmd::Undo), g), "select_all" => self.act(Act::Ed(rc_editor::Cmd::SelectAll), g), "insert" => self.act(Act::InsertPath("figures/setup.png".into()), g), "figure" => self.insert_figure(&["figure".into()], g), "no_tex" => self.message(Msg::Tex(false), g), _ => return Err(format!("unknown act {s}")) },
            "reference" => { let p = paths::norm(&self.path(s)); self.message(Msg::Pick(vec![p]), g); }
            "wait_compiled" => return Ok(self.comp.runs > 0 && self.comp.idle() && self.dot != Dot::Run && self.settled()), "import" => self.act(Act::Import(vec![PathBuf::from(s)], None), g),
            "sync" => { let f = |k: &str| v[k].as_f64().unwrap_or(0.0) as f32; self.inverse(v["page"].as_u64().unwrap_or(1) as u32, f("x"), f("y"), None); }
            _ => return Err(format!("unknown step {k}")),
        }
        Ok(true)
    }
}
/// `.cortex.json` as it was just written; what was only detected and never stored (compiler, language) stays.
fn with_detected(mut new: Config, old: &Config) -> Config { for (k, v) in &old.0 { if !new.0.contains_key(k) { new.0.insert(k.clone(), v.clone()); } } new }
pub fn open_default(p: PathBuf, jobs: &Jobs<Msg>) {
    jobs.spawn_with(move |s| {
        #[cfg(windows)]
        let r = { use std::os::windows::ffi::OsStrExt; let w: Vec<u16> = p.as_os_str().encode_wide().map(|c| if c == b'/' as u16 { b'\\' as u16 } else { c }).chain([0]).collect(); let h = unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), w.as_ptr(), std::ptr::null(), std::ptr::null(), 1) }; if h as isize > 32 { Ok(()) } else { Err(format!("Windows has no program for {}", p.display())) } };
        #[cfg(not(windows))]
        let r = std::process::Command::new("xdg-open").arg(&p).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(|_| ()).map_err(|e| e.to_string());
        if let Err(e) = r { s.send(Msg::Toast(e)); }
    });
}
fn picture(p: &std::path::Path) -> Result<ColorImage, String> {
    let b = rc_core::fsio::read(p).map_err(|e| e.to_string())?;
    if util::ext_of(&p.to_string_lossy()) == "svg" { return rc_ui::icons::raster(&String::from_utf8_lossy(&b), 1200).ok_or("cannot be shown".into()); }
    let mut i = image::load_from_memory(&b).map_err(|e| e.to_string())?; if i.width().max(i.height()) > 4096 { i = i.thumbnail(4096, 4096); } let i = i.into_rgba8(); Ok(ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i))
}
/// Offsets in the settings count UTF-16 units like the Electron app, so both can read them.
fn utf16(b: &Buffer, p: Pos) -> usize { b.lines()[..p.line].iter().map(|l| l.encode_utf16().count() + 1).sum::<usize>() + b.line(p.line)[..p.col].encode_utf16().count() }
fn from_utf16(b: &Buffer, mut n: usize) -> Pos {
    for (i, l) in b.lines().iter().enumerate() { let len = l.encode_utf16().count(); if n <= len { let mut c = 0; for ch in l.chars() { if n == 0 { break; } n = n.saturating_sub(ch.len_utf16()); c += ch.len_utf8(); } return Pos::new(i, c); } n -= len + 1; }
    let l = b.line_count() - 1; Pos::new(l, b.line(l).len())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn another_main_document_keeps_the_detected_compiler() {
        let c = |s: &str| Config(serde_json::from_str(s).unwrap());
        let n = with_detected(c(r#"{"main":"b.tex"}"#), &c(r#"{"main":"a.tex","engine":"xelatex","lang":"de"}"#)); assert_eq!((n.main().as_deref(), n.engine(), n.lang()), (Some("b.tex"), Some("xelatex"), Some("de")));
        assert_eq!(with_detected(c(r#"{"engine":"lualatex"}"#), &c(r#"{"engine":"xelatex"}"#)).engine(), Some("lualatex"));
    }
    #[test]
    fn offsets_like_javascript() { let b = Buffer::new("aä😀b\nx"); for (n, p) in [(0, (0, 0)), (2, (0, 3)), (4, (0, 7)), (5, (0, 8)), (6, (1, 0)), (7, (1, 1)), (99, (1, 1))] { assert_eq!(from_utf16(&b, n), Pos::new(p.0, p.1), "{n}"); if n < 99 { assert_eq!(utf16(&b, Pos::new(p.0, p.1)), n); } } }
}
