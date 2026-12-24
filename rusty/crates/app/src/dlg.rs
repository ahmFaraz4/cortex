//! Small questions of a project: name of a new file, rename, move to the bin, existing files.
use crate::{g::*, proj::{Op, Proj}};
use egui::*;
use rc_core::util;
use rc_project::ops::Existing;
use rc_ui::*;

enum What { New(String, bool), Rename(String), Trash(String), Exists(Vec<std::path::PathBuf>, String) }
pub struct Dlg { title: String, sub: String, ph: &'static str, text: String, what: What, fresh: bool }
impl Dlg {
    pub fn new_entry(folder: &str, dir: bool) -> Dlg { Dlg { title: if dir { "New folder" } else { "New file" }.into(), sub: if folder.is_empty() { "In the project root".into() } else { format!("Inside “{folder}”") }, ph: if dir { "figures" } else { "chapters/new-section.tex" }, text: String::new(), what: What::New(folder.into(), dir), fresh: true } }
    pub fn rename(rel: &str) -> Dlg { Dlg { title: "Rename".into(), sub: rel.into(), ph: "", text: util::base_name(rel).into(), what: What::Rename(rel.into()), fresh: true } }
    pub fn trash(rel: &str, dir: bool) -> Dlg { Dlg { title: "Move to Trash?".into(), sub: format!("“{rel}”{} will be moved to the Trash. You can restore it from there.", if dir { " and everything inside it" } else { "" }), ph: "", text: String::new(), what: What::Trash(rel.into()), fresh: true } }
    pub fn exists(l: Vec<std::path::PathBuf>, dir: String, names: &[String]) -> Dlg { Dlg { title: "Replace existing files?".into(), sub: format!("Already in {}: {}. Replaced files go to the Trash.", if dir.is_empty() { "the project folder".into() } else { format!("“{dir}”") }, names.join(", ")), ph: "", text: String::new(), what: What::Exists(l, dir), fresh: true } }
}
impl Proj {
    pub fn dialog(&mut self, ctx: &Context, g: &mut G) {
        let Some(d) = &mut self.dlg else { return }; let mut res: Option<Option<usize>> = None; let t = th(ctx); let ask = matches!(d.what, What::New(..) | What::Rename(_));
        let r = modal(ctx, "ask", 440.0, |ui| {
            overlay::dlg_title(ui, &d.title); ui.add(Label::new(RichText::new(&d.sub).font(font(13.0)).color(t.mut_())).wrap()); ui.add_space(4.0);
            if ask { let w = ui.available_width(); let q = input(ui, &mut d.text, d.ph, w); g.name(|| "dlgInput".into(), q.rect); if d.fresh { q.request_focus(); let mut s = widgets_state(ui.ctx(), q.id); s.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(d.text.chars().count())))); s.store(ui.ctx(), q.id); } if q.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { res = Some(Some(0)); } }
            else if d.fresh { ui.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f); }); } else if ui.input(|i| i.key_pressed(Key::Enter)) && matches!(d.what, What::Trash(_)) { res = Some(Some(0)); }
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let l: &[&str] = match d.what { What::New(..) => &["Create"], What::Rename(_) => &["OK"], What::Trash(_) => &["Move to Trash"], What::Exists(..) => &["Replace", "Keep both", "Skip"] };
                for (i, x) in l.iter().enumerate() { let q = if i == 0 { Btn::primary(x) } else { Btn::new(x) }.show(ui); g.name(|| format!("dlg:{x}"), q.rect); if q.clicked() { res = Some(Some(i)); } }
                let q = Btn::new("Cancel").show(ui); g.name(|| "dlg:Cancel".into(), q.rect); if q.clicked() { res = Some(None); }
            });
            d.fresh = false;
        });
        if r.dismissed && res.is_none() { res = Some(None); }
        let Some(res) = res else { return }; let d = self.dlg.take().unwrap(); overlay::modal_closed(ctx, "ask"); ctx.request_repaint(); let Some(i) = res else { self.focus(g); return }; let id = self.id; let name = d.text.trim();
        match d.what {
            What::New(f, dir) => { let n = name.trim_start_matches('/'); if !n.is_empty() { g.act(id, Act::Create(util::join_rel(&f, n), dir)); } }
            What::Rename(r) => if !name.is_empty() && name != util::base_name(&r) { g.act(id, Act::MoveInto(r.clone(), util::join_rel(util::dir_of(&r), name))); },
            What::Trash(r) => self.op(Op::Trash(r)), What::Exists(l, dir) => self.op(Op::Import(l, dir, Some([Existing::Replace, Existing::KeepBoth, Existing::Skip][i]))),
        }
    }
}
fn widgets_state(ctx: &Context, id: Id) -> text_edit::TextEditState { text_edit::TextEditState::load(ctx, id).unwrap_or_default() }
