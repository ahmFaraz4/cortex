//! Questions of a project: name of a new file, rename, move to the bin, existing files, and the figure dialog.
use crate::{g::*, proj::{Op, Proj}};
use egui::*;
use rc_core::{paths, util};
use rc_dialogs::{figure, Ask, Confirm, DlgResult, Figure, FigureDlg};
use rc_project::ops::Existing;

pub enum Dlg { New(String, bool, Ask), Rename(String, Ask), Trash(String, Confirm), Exists(Vec<std::path::PathBuf>, String, Confirm), /// goes to the caret of this file
    Figure(String, Box<FigureDlg>) }
/// Answers of `Exists`; the last one is highlighted, so Enter never replaces anything.
const EXISTS: [(&str, Existing); 3] = [("Skip", Existing::Skip), ("Replace", Existing::Replace), ("Keep both", Existing::KeepBoth)];
impl Dlg {
    pub fn new_entry(folder: &str, dir: bool) -> Dlg { Dlg::New(folder.into(), dir, Ask::new_entry(folder, dir)) }
    pub fn rename(rel: &str) -> Dlg { Dlg::Rename(rel.into(), Ask::rename(rel)) }
    pub fn trash(rel: &str, dir: bool) -> Dlg { Dlg::Trash(rel.into(), Confirm::new("Move to Trash?", &format!("“{rel}”{} will be moved to the Trash. You can restore it from there.", if dir { " and everything inside it" } else { "" }), "Move to Trash")) }
    pub fn exists(l: Vec<std::path::PathBuf>, dir: String, names: &[String]) -> Dlg { let c = Confirm::choice("Replace existing files?", &format!("Already in {}: {}. Replaced files go to the Trash.", if dir.is_empty() { "the project folder".into() } else { format!("“{dir}”") }, names.join(", ")), &EXISTS.map(|x| x.0)); Dlg::Exists(l, dir, c) }
}
impl Proj {
    /// An image was dropped into the text; the caret is where the figure goes.
    pub fn figure(&mut self, rel: &str, g: &mut G) {
        let Some(doc) = self.cur.clone().filter(|_| self.editing().is_some()) else { return g.toast("Open a .tex file first") }; let open_texts = self.docs.iter().map(|(_, d)| d.buf.snapshot().text().to_string()).collect::<Vec<_>>().join("\n");
        self.dlg = Some(Dlg::Figure(doc, Box::new(FigureDlg::new(&g.ctx, Figure { dir: paths::expand(&self.dir), rel: rel.into(), main: self.main.clone(), reference: self.lang.gfx_ref(rel), open_texts, width: g.s.fig_w }))));
    }
    pub fn dialog(&mut self, ctx: &Context, g: &mut G) {
        let Some(mut d) = self.dlg.take() else { return }; let id = self.id; let mut ops = vec![];
        // true: still open
        let open = match &mut d {
            Dlg::New(f, dir, a) => match a.ui(ctx) { DlgResult::Open => true, DlgResult::Cancel => false, DlgResult::Ok(n) => { let n = n.trim_start_matches('/'); if !n.is_empty() { g.act(id, Act::Create(util::join_rel(f, n), *dir)); } false } },
            Dlg::Rename(r, a) => match a.ui(ctx) { DlgResult::Open => true, DlgResult::Cancel => false, DlgResult::Ok(n) => { if n != util::base_name(r) { g.act(id, Act::MoveInto(r.clone(), util::join_rel(util::dir_of(r), &n))); } false } },
            Dlg::Trash(r, c) => match c.ui(ctx) { DlgResult::Open => true, DlgResult::Cancel => false, DlgResult::Ok(_) => { ops.push(Op::Trash(r.clone())); false } },
            Dlg::Exists(l, dir, c) => match c.ui(ctx) { DlgResult::Open => true, DlgResult::Cancel => false, DlgResult::Ok(i) => { ops.push(Op::Import(std::mem::take(l), dir.clone(), Some(EXISTS[i].1))); false } },
            Dlg::Figure(doc, f) => match f.ui(ctx) { DlgResult::Open => true, DlgResult::Cancel => false, DlgResult::Ok(x) => { g.s.fig_w = Some(x.width); g.save(); if self.cur.as_ref() == Some(doc) { self.insert_figure(&x.lines, g); } false } },
        };
        for o in ops { self.op(o); }
        if open { self.dlg = Some(d); } else { self.focus(g); ctx.request_repaint(); }
    }
    pub fn insert_figure(&mut self, lines: &[String], g: &mut G) {
        let Some(rel) = self.cur.clone() else { return }; let Some((v, b)) = self.writing(g) else { return };
        let at = b.sel.head; let l = b.line(at.line); let (s, cap) = figure::place(&l[..at.col], &l[at.col..], lines); let o = b.offset(at);
        b.sel = rc_text::Sel::caret(at); b.break_undo(); b.insert(&s); b.break_undo();
        if let Some(c) = cap { b.sel = rc_text::Sel { anchor: b.pos(o + c.start), head: b.pos(o + c.end) }; } v.focus(); self.changed(&rel, g); g.toast("Figure inserted");
    }
}
