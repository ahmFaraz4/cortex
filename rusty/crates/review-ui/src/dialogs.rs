//! Windows of the Overleaf part: token, error, download, conflicts, compare, "not on Overleaf yet", closing.
use crate::{engine::{Ask, Overleaf}, flows::{self, CloseAnswer}, state::plural, Services};
use egui::*;
use rc_core::{paths, Jobs, Settings};
use rc_dialogs::{frame::{self, para, B, NARROW, WIDE, XWIDE}, DlgResult, Pick};
use rc_overleaf::{parse_ref, Choice, Conflict, ConflictKind, Error, Versions};
use rc_ui::{alpha, font, font_w, mono, th, Btn, Kind};
use std::{collections::{BTreeMap, HashSet}, path::PathBuf};

const SETTINGS_URL: &str = "https://www.overleaf.com/user/settings";
fn text(ui: &mut Ui, s: &str) { let c = th(ui.ctx()).ink; para(ui, s, font(13.5), c, 21.0); ui.add_space(10.0); }

/// Small print; in these windows the old app shows it like the text.
fn hint(ui: &mut Ui, s: &str) { let c = th(ui.ctx()).ink; para(ui, s, font(13.5), c, 19.6); }

/// Asks for the Git token and stores it. `Ok` = stored (show the toast "Overleaf token saved").
#[derive(Default)]
pub struct TokenDlg { tok: String, err: String, jobs: Option<Jobs<rc_overleaf::Result<()>>> }
impl TokenDlg {
    pub fn ui(&mut self, ctx: &Context, sv: &Services) -> DlgResult<()> {
        if let Some(r) = self.jobs.as_ref().and_then(|j| j.poll().pop()) { self.jobs = None; match r { Ok(()) => { self.tok.clear(); frame::fade_out(ctx, "ol-token"); return DlgResult::Ok(()); } Err(e) => self.err = e.message } }
        let busy = self.jobs.is_some(); let mut save = false;
        let r = frame::run(ctx, "ol-token", NARROW, |d| {
            d.head("Overleaf Git token", ""); let fresh = d.fresh;
            d.body(|ui| {
                text(ui, "rustyCortex syncs with Overleaf through Overleaf’s Git integration. Create a token in Overleaf under *Account settings → Git integration → Generate token* and paste it here.");
                let w = ui.available_width(); let ph = RichText::new("olp_…").color(alpha(th(ui.ctx()).mut_(), 0.58)).font(font(14.0));
                let r = rc_ui::field(ui, TextEdit::singleline(&mut self.tok).id(frame::inp_id("ol-token")).password(true).hint_text(ph).font(font(14.0)).min_size(vec2(0.0, 36.0)), w); ui.ctx().accesskit_node_builder(r.id, |b| b.set_label("Token"));
                if fresh { r.request_focus(); } if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { save = true; r.request_focus(); }
                ui.add_space(12.0); hint(ui, "The token is stored encrypted with your Windows account (never in settings or project files) and is only sent to Overleaf when you sync.");
                ui.add_space(8.0); let c = th(ui.ctx()).err; if self.err.is_empty() { ui.add_space(16.7); } else { para(ui, &self.err, font(11.5), c, 16.7); }
            });
            match d.foot(&[B::new("Open Overleaf settings").left(), B::new("Cancel"), B::pri("Save").enabled(!busy)]) { Some(0) => { ctx.open_url(OpenUrl::new_tab(SETTINGS_URL)); DlgResult::Open } Some(1) => DlgResult::Cancel, Some(_) => { save = true; DlgResult::Open } None => DlgResult::Open }
        }, |c| c.any());
        if save && !busy { let j = Jobs::new(rc_dialogs::waker(ctx)); let (t, k) = (sv.token.clone(), self.tok.clone()); j.spawn(move || t.set(&k)); self.jobs = Some(j); self.err.clear(); }
        r
    }
}

/// What [`ErrorDlg`] was left with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrAnswer { Retry, /// "Enter new token…": then try again
    Token }
pub struct ErrorDlg { e: Error, retry: bool, more: bool }
impl ErrorDlg {
    pub fn new(e: Error, retry: bool) -> Self { ErrorDlg { e, retry, more: false } }
    pub fn ui(&mut self, ctx: &Context) -> DlgResult<ErrAnswer> {
        let token = self.retry && matches!(self.e.code.as_str(), "auth" | "notoken");
        frame::run(ctx, "ol-error", NARROW, |d| {
            d.head("Overleaf sync did not work", "");
            d.body(|ui| {
                text(ui, &self.e.message.replace('*', "∗")); hint(ui, "Your files in rustyCortex are unchanged and nothing was deleted."); ui.add_space(10.0);
                if !self.e.detail.is_empty() {
                    let c = th(ui.ctx()).ink; let g = ui.painter().layout_no_wrap("Technical details".into(), font(13.5), c); let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 19.6), Sense::click());
                    resp.widget_info(|| WidgetInfo::labeled(Role::DisclosureTriangle, true, "Technical details")); if resp.clicked() { self.more = !self.more; }
                    let o = pos2(r.left() + 4.5, r.center().y); let tri = [vec2(-2.7, -3.8), vec2(3.6, 0.0), vec2(-2.7, 3.8)].map(|v| o + if self.more { vec2(-v.y, v.x) } else { v }); ui.painter().add(Shape::convex_polygon(tri.to_vec(), c, Stroke::NONE)); ui.painter().galley(pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0), g, c);
                    if resp.has_focus() { rc_ui::focus_ring(ui.painter(), r, 4); } resp.on_hover_cursor(CursorIcon::PointingHand);
                    if self.more { ui.add_space(6.0); ScrollArea::vertical().max_height(200.0).show(ui, |ui| frame::code_box(ui, &self.e.detail, 11.5, true)); }
                }
            });
            let mut b = vec![]; if token { b.push(B::new("Enter new token…").left()); } b.push(B::new("Close")); if self.retry { b.push(B::pri("Try again").focus()); }
            match d.foot(&b) { None => DlgResult::Open, Some(0) if token => DlgResult::Ok(ErrAnswer::Token), Some(i) if i + usize::from(!token) == 2 && self.retry => DlgResult::Ok(ErrAnswer::Retry), Some(_) => DlgResult::Cancel }
        }, |c| c.any())
    }
}

/// "Sync a project with Overleaf": clones a project. `Ok(folder)`: continue with the review step of the import;
/// `Cancel` = Back.
pub struct CloneDlg { sv: Services, link: String, name: String, touched: bool, parent: String, msg: String, bad: bool, busy: bool, jobs: Jobs<Done>, sub: Option<Sub>, no_git: bool }
enum Done { Git(bool), Folder(Option<PathBuf>), Cloned(rc_overleaf::Result<rc_overleaf::Cloned>), NoToken }
enum Sub { Token(TokenDlg), Error(ErrorDlg) }
impl CloneDlg {
    pub fn new(ctx: &Context, sv: Services, s: &Settings) -> Self {
        let jobs = Jobs::new(rc_dialogs::waker(ctx)); let g = sv.git.clone(); jobs.spawn(move || Done::Git(g.find().is_some()));
        let p = if s.last_loc.is_empty() { s.root.clone() } else { s.last_loc.clone() };
        CloneDlg { sv, link: String::new(), name: String::new(), touched: false, parent: paths::norm(&paths::expand(&p)), msg: String::new(), bad: false, busy: false, jobs, sub: None, no_git: false }
    }
    /// A download is running; closing the dialog now would lose its result.
    pub fn busy(&self) -> bool { self.busy }
    fn fail(&mut self, e: Error) { self.busy = false; self.msg.clear(); self.sub = Some(Sub::Error(ErrorDlg::new(e, true))); }
    fn go(&mut self) {
        let id = match parse_ref(&self.link) { Ok(id) => id, Err(e) => { self.msg = e.message; self.bad = true; return; } }; if self.busy { return; }
        let n: String = self.name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect(); let n = if n.trim().is_empty() { format!("Overleaf-{}", &id[id.len() - 6..]) } else { n.trim().to_string() };
        self.busy = true; self.bad = false; self.msg = "Connecting to Overleaf…".into(); let (sv, link, dir) = (self.sv.clone(), self.link.clone(), PathBuf::from(&self.parent).join(n));
        self.jobs.spawn(move || if sv.token.saved() { Done::Cloned(sv.git.clone_project(&link, &dir)) } else { Done::NoToken });
    }
    pub fn ui(&mut self, ctx: &Context, s: &mut Settings) -> DlgResult<PathBuf> {
        let mut out = DlgResult::Open;
        for m in self.jobs.poll() { match m {
            Done::Git(true) => {} Done::Git(false) => { self.no_git = true; self.sub = Some(Sub::Error(ErrorDlg::new(Error::new("nogit", ""), false))); }
            Done::Folder(Some(p)) => self.parent = paths::norm(&p), Done::Folder(None) => {} Done::NoToken => { self.busy = false; self.msg.clear(); self.sub = Some(Sub::Token(TokenDlg::default())); }
            Done::Cloned(Ok(c)) => { s.last_loc = self.parent.clone(); out = DlgResult::Ok(c.dir); } Done::Cloned(Err(e)) => self.fail(e),
        } }
        if matches!(out, DlgResult::Ok(_)) { frame::fade_out(ctx, "ol-clone"); return out; }
        if self.no_git { if let Some(Sub::Error(d)) = &mut self.sub && d.ui(ctx) == DlgResult::Open { return DlgResult::Open; } return DlgResult::Cancel; }
        let (mut go, busy) = (false, self.busy);
        let r = frame::run(ctx, "ol-clone", WIDE, |d| {
            d.head("Sync a project with Overleaf", "rustyCortex keeps a copy of the Overleaf project on this computer. Work offline as usual; the *Overleaf* button in the toolbar exchanges changes with your colleagues. Needs Overleaf’s Git integration (Premium / institutional plan)."); let fresh = d.fresh;
            d.body(|ui| {
                frame::label(ui, "Overleaf project link"); let r = frame::inp(ui, "ol-link", &mut self.link, "https://www.overleaf.com/project/…");
                if fresh { r.request_focus(); } if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { go = true; r.request_focus(); }
                if r.changed() { match parse_ref(&self.link) { Ok(id) => { self.msg.clear(); if !self.touched { self.name = format!("Overleaf-{}", &id[id.len() - 6..]); } } Err(e) => { self.bad = true; self.msg = if self.link.trim().is_empty() { String::new() } else { e.message }; } } }
                ui.add_space(5.0); hint(ui, "Open the project in the browser and copy the address, or use Menu → Git in Overleaf."); ui.add_space(12.0);
                frame::grid2(ui, 14.0, |a, b| {
                    frame::fld(a, "Folder name", |ui| if frame::inp(ui, "ol-name", &mut self.name, "").changed() { self.touched = true; });
                    frame::fld(b, "Location", |ui| { let w = ui.available_width(); ui.horizontal(|ui| { let mut t = paths::tilde(&self.parent); frame::inp_w(ui, "ol-loc", &mut t, "", w - 92.0, false); ui.add_space(8.0);
                        if Btn::new("Choose…").height(36.0).min_width(84.0).show(ui).clicked() { let (p, sys) = (Pick::folder("Where should the project folder be created?", &self.parent), self.sv.sys.clone()); self.jobs.spawn(move || Done::Folder(sys.pick(&p))); } }); });
                });
                let c = if self.bad { th(ui.ctx()).err } else { th(ui.ctx()).mut_() }; ui.allocate_ui(vec2(ui.available_width(), 18.0), |ui| { ui.set_min_height(18.0); para(ui, &self.msg, font(11.5), c, 16.7); });
            });
            match d.foot(&[B::new("Back").left(), B::pri(if busy { "Downloading…" } else { "Download project" }).enabled(!busy)]) { None => DlgResult::Open, Some(0) => DlgResult::Cancel, Some(_) => { go = true; DlgResult::Open } }
        }, |c| !busy && c.esc);
        if go { self.go(); }
        match &mut self.sub {
            Some(Sub::Token(d)) => match d.ui(ctx, &self.sv) { DlgResult::Open => {} DlgResult::Cancel => self.sub = None, DlgResult::Ok(()) => { self.sub = None; self.go(); } },
            Some(Sub::Error(d)) => match d.ui(ctx) { DlgResult::Open => {} DlgResult::Cancel => self.sub = None, DlgResult::Ok(ErrAnswer::Retry) => { self.sub = None; self.go(); } DlgResult::Ok(ErrAnswer::Token) => self.sub = Some(Sub::Token(TokenDlg::default())) }, None => {}
        }
        r
    }
}

pub(crate) struct ConflictDlg { list: Vec<Conflict>, /// path → what was decided
    pub done: BTreeMap<String, &'static str> }
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CfAct { Choose(usize, Choice), Compare(usize), Edit(usize), Abort, Finish }
impl ConflictDlg {
    pub fn new(list: Vec<Conflict>) -> Self { ConflictDlg { list, done: BTreeMap::new() } }
    fn ui(&mut self, ctx: &Context) -> DlgResult<CfAct> {
        let left = self.list.iter().filter(|c| !self.done.contains_key(&c.path)).count(); let mut hit = None;
        let r = frame::run(ctx, "ol-conflict", XWIDE, |d| {
            d.head("Your changes and Overleaf collide", "You and a colleague changed the same place. *Nothing has been overwritten* — choose for each file which version to keep. A backup of your version is kept in any case.");
            d.body(|ui| {
                for (i, c) in self.list.iter().enumerate() {
                    let t = th(ui.ctx()); let done = self.done.get(&c.path);
                    let mut b: Vec<(&str, &str, Kind, CfAct)> = vec![];
                    if done.is_none() {
                        b.push((if c.mine { "Keep mine" } else { "Keep deleted" }, "", Kind::Normal, CfAct::Choose(i, Choice::Mine))); b.push((if c.theirs { "Take Overleaf’s" } else { "Accept deletion" }, "", Kind::Normal, CfAct::Choose(i, Choice::Theirs)));
                        if c.mine && c.theirs { if c.binary { b.push(("Keep both", "Keep yours and save Overleaf’s as name.overleaf.ext", Kind::Normal, CfAct::Choose(i, Choice::Both))); } else { b.push(("Compare", "", Kind::Ghost, CfAct::Compare(i))); b.push(("Edit myself", "Open the file: the colliding places are marked with <<<<<<< ======= >>>>>>>", Kind::Ghost, CfAct::Edit(i))); b.push(("Mark as resolved", "", Kind::Ghost, CfAct::Choose(i, Choice::Manual))); } }
                    }
                    let bw: f32 = b.iter().map(|x| ui.painter().layout_no_wrap(x.0.into(), font(12.0), t.ink).size().x + 24.0 + 6.0).sum::<f32>();
                    ui.scope(|ui| { if done.is_some() { ui.set_opacity(0.7); }
                        Frame::new().stroke(Stroke::new(1.0, t.line)).corner_radius(12).inner_margin(Margin::symmetric(10, 9)).show(ui, |ui| {
                            let w = ui.available_width(); ui.set_width(w); let beside = w - bw > 190.0; let tw = if beside { w - bw - 10.0 } else { w };
                            let kind = match c.kind { ConflictKind::BothChanged => "changed by you and on Overleaf", ConflictKind::DeletedOnOverleaf => "deleted on Overleaf, changed by you", ConflictKind::DeletedByYou => "deleted by you, changed on Overleaf" };
                            let sub = match done { Some(d) => format!("✓ {d}"), None => format!("{kind}{}", if c.binary { " · binary file" } else { "" }) };
                            let label = |ui: &mut Ui| { ui.set_width(tw); ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 2.0; let k = th(ui.ctx()).ink; para(ui, &c.path.replace('*', "∗"), font_w(13.5, 700), k, 19.6); hint(ui, &sub); }); };
                            let mut row = |ui: &mut Ui| { ui.spacing_mut().item_spacing.x = 6.0; for (l, tip, k, a) in &b { let r = Btn::new(l).kind(*k).height(28.0).font_size(12.0).show(ui); r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{l} – {}", c.path))); let r = if tip.is_empty() { r } else { r.on_hover_text(*tip) }; if r.clicked() { hit = Some(*a); } } };
                            if beside { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 0.0; ui.allocate_ui(vec2(tw, 30.0), label); ui.add_space(w - tw - bw + 6.0); row(ui); }); } else { label(ui); ui.add_space(8.0); ui.horizontal_wrapped(row); }
                        });
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(8.0); hint(ui, &if left > 0 { format!("{} left to decide.", plural(left, "file")) } else { "All decided — click “Finish sync” to upload the result.".into() });
            });
            match d.foot(&[B::new("Abort sync").left().tip("Undo this sync: your files return to how they were before. Colleagues' changes stay on Overleaf."), B::new("Later"), B::pri("Finish sync").enabled(left == 0)]) { None => DlgResult::Open, Some(0) => { hit = Some(CfAct::Abort); DlgResult::Open } Some(1) => DlgResult::Cancel, Some(_) => DlgResult::Ok(CfAct::Finish) }
        }, |c| c.esc);
        match hit { Some(a @ CfAct::Edit(_)) => { frame::fade_out(ctx, "ol-conflict"); DlgResult::Ok(a) } Some(a) => DlgResult::Ok(a), None => r }
    }
}

pub(crate) struct CompareDlg { file: String, a: Side, b: Side }
/// Lines (only here?), and their layout for a width and a scale: (top, text).
#[derive(Default)]
struct Side { l: Vec<(String, bool)>, lay: Vec<(f32, std::sync::Arc<Galley>)>, h: f32, key: (f32, f32) }
impl CompareDlg {
    /// Lines that the other version does not have are coloured.
    pub fn new(file: String, v: Versions) -> Self {
        let (m, t) = (v.mine.unwrap_or_default(), v.theirs.unwrap_or_default()); let (sm, st): (HashSet<&str>, HashSet<&str>) = (m.split('\n').collect(), t.split('\n').collect());
        let f = |x: &str, o: &HashSet<&str>| x.split('\n').map(|l| (l.trim_end_matches('\r').replace('\t', "    "), !o.contains(l))).collect::<Vec<_>>(); let f = |x: &str, o: &HashSet<&str>| Side { l: f(x, o), ..Default::default() }; CompareDlg { file, a: f(&m, &st), b: f(&t, &sm) }
    }
    fn ui(&mut self, ctx: &Context) -> DlgResult<()> {
        frame::run(ctx, "ol-compare", WIDE, |d| {
            d.head(&self.file.replace('*', "∗"), "");
            d.body(|ui| { let h = (ctx.content_rect().height() * 0.6).min(ui.available_height().max(200.0)); frame::grid2(ui, 10.0, |l, r| { self.a.ui(l, "Your version", true, h); self.b.ui(r, "Overleaf’s version", false, h); }); });
            match d.foot(&[B::pri("Close").focus()]) { Some(_) => DlgResult::Cancel, None => DlgResult::Open }
        }, |c| c.any())
    }
}
impl Side {
    /// `.diff`: wrapped lines, laid out once; only those in view are painted.
    fn ui(&mut self, ui: &mut Ui, head: &str, mine: bool, h: f32) {
        let t = th(ui.ctx()); para(ui, head, font_w(13.5, 700), t.ink, 19.6); ui.add_space(6.0); let w = ui.available_width();
        let k = if mine { t.err } else { t.ok }; let (fg, bg) = (rc_ui::mix(k, t.ink, 0.6), alpha(k, 0.16)); let key = (w, ui.ctx().pixels_per_point());
        if self.key != key {
            self.key = key; self.h = 0.0; self.lay.clear();
            for (s, only) in &self.l { let mut j = text::LayoutJob::default(); j.wrap.max_width = w - 18.0; j.append(if s.is_empty() { " " } else { s }, 0.0, TextFormat { font_id: mono(11.5), color: if *only { fg } else { t.ink }, line_height: Some(17.25), ..Default::default() }); let g = ui.painter().layout_job(j); let y = self.h; self.h += g.size().y; self.lay.push((y, g)); }
        }
        Frame::new().stroke(Stroke::new(1.0, t.line)).corner_radius(8).show(ui, |ui| { ui.set_width(w - 2.0);
            ScrollArea::vertical().id_salt(head).max_height(h).auto_shrink([false, true]).show_viewport(ui, |ui, v| {
                let (r, resp) = ui.allocate_exact_size(vec2(w - 2.0, self.h), Sense::hover()); resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, head)); let i = self.lay.partition_point(|x| x.0 < v.top()).saturating_sub(1);
                for ((y, g), (_, only)) in self.lay.iter().zip(&self.l).skip(i) { if *y > v.bottom() { break; } let q = Rect::from_min_size(pos2(r.left(), r.top() + y), vec2(w - 2.0, g.size().y)); if *only { ui.painter().rect_filled(q, 0, bg); } ui.painter().galley(pos2(q.left() + 8.0, q.top()), g.clone(), t.ink); }
            });
        });
    }
}

impl Overleaf {
    /// All windows that are open now. Call after everything else was drawn.
    pub fn windows(&mut self, ctx: &Context) {
        let s = &mut self.s; let mut l = std::mem::take(&mut s.dlgs); let mut keep = vec![];
        for mut a in l.drain(..) {
            let open = match &mut a {
                Ask::Confirm(d, tx) => match d.ui(ctx) { DlgResult::Open => true, r => { let _ = tx.send(matches!(r, DlgResult::Ok(_))); false } },
                Ask::Token(d, then) => match d.ui(ctx, &s.f.sv) { DlgResult::Open => true, DlgResult::Cancel => false, DlgResult::Ok(()) => { s.toast("Overleaf token saved"); if let Some(t) = then.take() { t(s); } false } },
                Ask::Error(d, then) => match d.ui(ctx) { DlgResult::Open => true, DlgResult::Cancel => false, DlgResult::Ok(ErrAnswer::Retry) => { if let Some(t) = then.take() { t(s); } false } DlgResult::Ok(ErrAnswer::Token) => { keep.push(Ask::token(then.take())); false } },
                Ask::Compare(d) => d.ui(ctx) == DlgResult::Open,
                Ask::Conflict(d) => match d.ui(ctx) { DlgResult::Open => true, DlgResult::Cancel => { flows::status(s); false }
                    DlgResult::Ok(CfAct::Finish) => { s.go(|f| flows::sync(f, true, false).map(drop)); false } DlgResult::Ok(CfAct::Abort) => { flows::abort(s); true }
                    DlgResult::Ok(CfAct::Choose(i, c)) => { flows::resolve(s, d.list[i].path.clone(), c); true } DlgResult::Ok(CfAct::Compare(i)) => { flows::compare(s, d.list[i].path.clone()); true }
                    DlgResult::Ok(CfAct::Edit(i)) => { s.out.push(crate::OlAction::OpenFile(d.list[i].path.clone())); s.toast("Edit the marked places, save, then click the Overleaf button → Mark as resolved"); false } },
                Ask::Waiting => waiting(ctx, s),
                Ask::Close { merging, n, tx } => match close(ctx, &s.name, *merging, *n) { None => true, Some(a) => { let _ = tx.send(a); false } },
            };
            if open { keep.push(a); }
        }
        // what was opened meanwhile comes on top
        keep.append(&mut s.dlgs); s.dlgs = keep; if let Some(m) = &mut self.menu && let Some(r) = m.show(ctx) { self.menu = None; if let rc_ui::menu::MenuResult::Chosen(a) = r { self.message_act(a); } }
    }
}
fn waiting(ctx: &Context, s: &mut crate::state::State) -> bool {
    let signin = s.err == Some(rc_overleaf::Fail::NotSignedIn); let n = s.waiting(); let why = s.why(); let why = if why.is_empty() { "unknown reason" } else { why.trim_end_matches('.') };
    let r = frame::run(ctx, "ol-waiting", NARROW, |d| {
        d.head("Your suggestions are not on Overleaf yet", "");
        d.body(|ui| { text(ui, &format!("In Review mode your changes go to Overleaf as tracked changes before rustyCortex syncs. {n} file{} changes that could not be sent: {why}.", if n == 1 { " has" } else { "s have" })); hint(ui, "Nothing was synced or uploaded. Your changes are saved in rustyCortex and stay marked; they are sent as soon as it works."); });
        let mut b = vec![B::new("Cancel").left(), B::new("Upload as normal edits").tip("Upload them now as normal edits (not as suggestions)")]; if !signin { b.push(B::new("Try again")); } b.push(B::pri(if signin { "Sign in…" } else { "Sign in again…" }));
        match d.foot(&b) { None => DlgResult::Open, Some(0) => DlgResult::Cancel, Some(1) => DlgResult::Ok(1), Some(2) if !signin => DlgResult::Ok(2), Some(_) => DlgResult::Ok(3) }
    }, |c| c.any());
    match r { DlgResult::Open => return true, DlgResult::Cancel => {} DlgResult::Ok(1) => { s.fold(); flows::sync_click(s); } DlgResult::Ok(2) => { s.err = None; flows::sync_click(s); }
        DlgResult::Ok(_) => s.go(|f| { if flows::sign_in(f)? { f.ui(|s, _| s.err = None)?; flows::sync(f, false, false)?; } Ok(()) }) }
    false
}
fn close(ctx: &Context, name: &str, merging: bool, n: usize) -> Option<CloseAnswer> {
    let r = frame::run(ctx, "ol-close", NARROW, |d| {
        d.head(&format!("Close “{name}”?").replace('*', "∗"), "");
        d.body(|ui| { text(ui, &if merging { "The last sync with Overleaf is not finished — some files still collide with your colleagues’ changes.".to_string() } else { let (a, b) = if n == 1 { ("is", "it") } else { ("are", "them") }; format!("You have *{}* that {a} not on Overleaf yet. Your colleagues won’t see {b} until you sync.", plural(n, "change")) }); hint(ui, "Nothing is lost if you close now: everything stays on this computer and is uploaded the next time you sync."); });
        match d.foot(&[B::new("Cancel").left(), B::new("Close without syncing"), B::pri(if merging { "Resolve now" } else { "Sync & close" }).focus()]) { None => DlgResult::Open, Some(0) => DlgResult::Cancel, Some(1) => DlgResult::Ok(CloseAnswer::Close), Some(_) => DlgResult::Ok(if merging { CloseAnswer::Resolve } else { CloseAnswer::Sync }) }
    }, |c| c.any());
    match r { DlgResult::Open => None, DlgResult::Cancel => Some(CloseAnswer::Cancel), DlgResult::Ok(a) => Some(a) }
}
