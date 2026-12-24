//! "New project" (`newProjectDlg`).
use crate::{ask::Confirm, frame::{self, DlgResult, B}, home::HomeAction, sys::{Pick, Sys}};
use egui::*;
use rc_core::{paths, Jobs, Settings};
use rc_project::templates::{self as tpl, FieldKind, NewProject, Template, Values, CITE_STYLES, FIELDS, LANGS, NOT_REMEMBERED};
use rc_ui::{font, th};
use std::{collections::BTreeSet, path::PathBuf};

enum Msg { Templates(Vec<Template>), Picked(Option<PathBuf>), /// the parent folder does not exist
    NoParent(PathBuf), Done(Result<PathBuf, String>) }
pub struct NewProjectDlg { tpls: Option<Vec<Template>>, /// folder name of the template, "none"
    sel: String, name: String, loc: String, v: Values, on: BTreeSet<&'static str>, busy: bool, picking: bool, sent: Option<NewProject>, confirm: Option<Confirm>, jobs: Jobs<Msg>, sys: Sys }
impl NewProjectDlg {
    pub fn new(ctx: &Context, s: &Settings, sys: Sys) -> Self {
        let loc = paths::tilde(&paths::norm(&paths::expand(if s.last_loc.is_empty() { &s.root } else { &s.last_loc }))); let jobs = Jobs::new(frame::waker(ctx)); jobs.spawn(|| Msg::Templates(tpl::load_templates()));
        NewProjectDlg { tpls: None, sel: "none".into(), name: String::new(), loc, v: Values::new(), on: BTreeSet::new(), busy: false, picking: false, sent: None, confirm: None, jobs, sys }
    }
    /// `Ok(folder)`: the project exists and is remembered in the settings, open it. `Cancel` is also the Back button.
    pub fn ui(&mut self, ctx: &Context, s: &mut Settings, out: &mut Vec<HomeAction>) -> DlgResult<String> {
        let mut done = None;
        for m in self.jobs.poll() { match m {
            Msg::Templates(l) => { self.sel = match &s.last_tpl { Some(t) if t == "none" || l.iter().any(|x| x.dir == *t) => t.clone(), _ => l.first().map_or("none".into(), |t| t.dir.clone()) }; self.tpls = Some(l); self.fill(s); }
            Msg::Picked(p) => { self.picking = false; if let Some(p) = p { self.loc = paths::tilde(&paths::norm(&p)); } }
            Msg::NoParent(p) => { self.busy = false; self.confirm = Some(Confirm::new("Create location?", &format!("The folder {} doesn't exist yet. Create it?", paths::tilde(&paths::norm(&p))), "Create")); }
            Msg::Done(Err(e)) => { self.busy = false; out.push(HomeAction::Toast(e)); }
            Msg::Done(Ok(d)) => { if let Some(n) = &self.sent { tpl::remember(s, n); } out.push(HomeAction::Save); done = Some(paths::norm(&d)); }
        } }
        let (busy, picking) = (self.busy, self.picking);
        let mut r = frame::run(ctx, "new-project", frame::WIDE, |d| {
            if let Some(p) = done.take() { return DlgResult::Ok(p); }
            d.head("New project", "Creates a project folder at the location you choose. Every field is optional — an empty field simply disappears from the cover page."); if d.fresh { frame::focus(ctx, "new-name"); }
            d.body(|ui| { ui.add_enabled_ui(!busy, |ui| self.form(ui, s)); });
            match d.foot(&[B::new("Back").enabled(!busy), B::pri(if busy { "Creating…" } else { "Create project" }).enabled(!busy)]) { Some(0) => DlgResult::Cancel, Some(_) => { self.create(ctx, false, out); DlgResult::Open } None => DlgResult::Open }
        }, |c| c.any() && !busy && !picking);
        if let Some(c) = &mut self.confirm { match c.ui(ctx) { DlgResult::Open => {} DlgResult::Cancel => self.confirm = None, DlgResult::Ok(_) => { self.confirm = None; self.create(ctx, true, out); } } if r == DlgResult::Cancel { r = DlgResult::Open; } }
        r
    }
    /// The project is being created, or a native dialog is open.
    pub fn busy(&self) -> bool { self.busy || self.picking }
    fn tpl(&self) -> Option<&Template> { self.tpls.iter().flatten().find(|t| t.dir == self.sel) }
    /// Values of the chosen template; what was typed as title, subtitle and date stays.
    fn fill(&mut self, s: &Settings) {
        let Some(t) = self.tpl() else { return }; let mut v = tpl::prefill(t, s); for k in NOT_REMEMBERED { if let Some(x) = self.v.get(k) { v.insert(k.into(), x.clone()); } } self.v = v;
        self.on = FIELDS.iter().flat_map(|g| g.1).filter(|f| f.check && self.v.get(f.key).is_some_and(|x| !x.trim().is_empty())).map(|f| f.key).collect();
    }
    fn create(&mut self, ctx: &Context, make: bool, out: &mut Vec<HomeAction>) {
        let name = tpl::folder_name(&self.name, self.tpl().and(self.v.get("TITLE")).map_or("", |s| s)); if name.is_empty() { frame::focus(ctx, "new-name"); out.push(HomeAction::Toast("Give the project a name".into())); return; }
        let mut values = self.v.clone(); values.entry("LANG".into()).or_insert("ngerman".into());
        let n = NewProject { parent: paths::expand(self.loc.trim()), name, template: self.tpl().cloned(), values, checked: self.on.iter().map(|k| k.to_string()).collect() };
        self.sent = Some(n.clone()); self.busy = true; self.jobs.spawn(move || if !make && !n.parent.is_dir() { Msg::NoParent(n.parent) } else { Msg::Done(tpl::create_project(&n)) });
    }
    fn form(&mut self, ui: &mut Ui, s: &Settings) {
        let t = th(ui.ctx());
        frame::label(ui, "Template"); let mut o = vec![("none".to_string(), "No template".to_string(), String::new())]; o.extend(self.tpls.iter().flatten().map(|t| (t.dir.clone(), t.label.clone(), t.description.clone())));
        if frame::seg(ui, &mut self.sel, &o) { self.fill(s); }
        let tp = self.tpl().cloned(); ui.add_space(5.0);
        let h = match (&tp, &self.tpls) { (Some(t), _) => format!("{} Files: main.tex, preamble.tex, titlepage.tex, references.bib, declaration.tex, appendix.tex, chapters/, figures/, code/.", t.description), (None, Some(l)) if l.is_empty() => format!("No templates found in {}. Each folder there with a template.json appears here.", paths::tilde(&paths::norm(&paths::templates()))), _ => "Just an empty main.tex with \\documentclass — you write everything yourself.".into() };
        frame::hint(ui, &h.replace('*', "∗")); ui.add_space(12.0);
        frame::grid2(ui, 14.0, |a, b| {
            frame::fld(a, "Project name (folder)", |ui| frame::inp(ui, "new-name", &mut self.name, "e.g. Versuch-3-Dosimetrie"));
            frame::fld(b, "Location", |ui| { let w = ui.available_width(); ui.horizontal_top(|ui| { frame::inp_w(ui, "new-loc", &mut self.loc, "", w - 91.0, true); ui.add_space(6.0);
                if frame::btn(ui, B::new("Browse…").enabled(!self.picking).tall()) { self.picking = true; let (sys, l) = (self.sys.clone(), self.loc.trim().to_string()); self.jobs.spawn(move || Msg::Picked(sys.pick(&Pick::folder("Choose location", &l)))); } }); });
        });
        ui.add_space(-6.0); let n = tpl::folder_name(&self.name, ""); let to = paths::tilde(&paths::norm(&paths::expand(self.loc.trim()).join(if n.is_empty() { "…" } else { &n })));
        frame::para(ui, &format!("Will be created at: {to}").replace('*', "∗"), font(13.5), t.ink, 20.0); ui.add_space(4.0);
        if tp.is_some() { for (i, (h, fs)) in FIELDS.iter().enumerate() {
            frame::h3(ui, h, if i == 0 { 0.0 } else { 18.0 }); let mut k = 0;
            while k < fs.len() { if fs[k].kind == FieldKind::Half && k + 1 < fs.len() { frame::grid2(ui, 14.0, |a, b| { self.field(a, &fs[k]); self.field(b, &fs[k + 1]); }); k += 2; } else { self.field(ui, &fs[k]); k += 1; } }
        } ui.add_space(4.0); }
        frame::grid2(ui, 14.0, |a, b| {
            let list = |ui: &mut Ui, v: &mut Values, k: &str, l: &str, o: &[(&str, &str)]| { let c = v.entry(k.into()).or_insert(o[0].0.into()); let o: Vec<(String, &str)> = o.iter().map(|x| (x.0.to_string(), x.1)).collect(); frame::fld(ui, l, |ui| frame::select(ui, k, c, &o)); };
            list(a, &mut self.v, "LANG", "Document language", &LANGS); if tp.is_some() { list(b, &mut self.v, "CITESTYLE", "Citation style", &CITE_STYLES); }
        });
    }
    fn field(&mut self, ui: &mut Ui, f: &tpl::Field) {
        let v = self.v.entry(f.key.into()).or_default(); let id = format!("new-{}", f.key);
        if f.check {
            let mut on = self.on.contains(f.key); frame::check_label(ui, &mut on, f.label).on_hover_text("Show this line on the cover page — ticked with an empty field, a red XXXXXXXXX marks it as still to be filled in");
            // the box follows the text; it can still be ticked by hand while the field is empty
            let off = !on && !v.trim().is_empty(); ui.scope(|ui| { if off { ui.multiply_opacity(0.45); } if frame::inp(ui, &id, v, f.hint).changed() { on = !v.trim().is_empty(); } }); ui.add_space(12.0);
            if on { self.on.insert(f.key); } else { self.on.remove(f.key); }
        } else { frame::fld(ui, f.label, |ui| if f.kind == FieldKind::Area { frame::area(ui, &id, v, f.hint, 4, true) } else { frame::inp(ui, &id, v, f.hint) }); }
    }
}
