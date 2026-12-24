//! Settings (`settingsDlg`): the look changes at once and goes back on Cancel, everything else counts with Save.
use crate::frame::{self, DlgResult, B};
use egui::*;
use rc_core::{Jobs, Settings};
use rc_ui::{alpha, font, font_w, mix, mono, mono_w, th, theme::{SCHEMES, STYLES}};
use rc_update::{State, Updater};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab { Appearance, Editor, Compiling, Overleaf, Updates, Projects }
const TABS: [(Tab, &str, &str); 6] = [(Tab::Appearance, "◐", "Appearance"), (Tab::Editor, "✎", "Editor"), (Tab::Compiling, "⟳", "Compiling"), (Tab::Overleaf, "⇅", "Overleaf"), (Tab::Updates, "↓", "Updates"), (Tab::Projects, "▤", "Projects")];
const ENGINES: [(&str, &str); 3] = [("pdflatex", "pdfLaTeX (fastest)"), ("xelatex", "XeLaTeX"), ("lualatex", "LuaLaTeX")];

/// Overleaf sign-in as the app knows it.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Account { #[default] Checking, /// e-mail, may be empty
    SignedIn(String), SignedOut, /// not reachable
    Unknown }
pub struct SettingsCx<'a> { pub settings: &'a mut Settings, pub updater: &'a mut Updater, /// number of own words
    pub words: usize, /// a Git token is stored
    pub token: bool, pub account: &'a Account, /// this build can sync with Overleaf
    pub overleaf: bool }
/// Things to do at once, while the dialog stays open.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsEvent { /// theme, style, scheme or font size changed (also back on Cancel): set the theme again
    Look, OpenDictionary, EnterToken, RemoveToken, SignIn, SignOut, /// save all files, then `Updater::install` and quit
    InstallUpdate, /// the TeX tools were checked with a new TeX folder; is there a pdflatex?
    Tex(bool) }
/// `Save` was pressed; the settings are changed already: store them, scan and compile the open project again.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsSaved { /// new compiler of the project ("" = same as default), if it changed: write it to `.cortex.json`
    pub project_engine: Option<String> }

pub struct SettingsDlg { f: Settings, snap: Settings, tab: Tab, top: bool, project: Option<(String, String)>, engine: String, ol_show: bool, tools: Option<String>, jobs: Jobs<rc_tex::Tools> }
fn tab_id() -> Id { Id::unique("rc-settings-tab") }
impl SettingsDlg {
    /// `project`: name and compiler ("" = default) of the open project.
    pub fn new(ctx: &Context, s: &Settings, project: Option<(String, String)>) -> Self {
        let tab = ctx.data(|d| d.get_temp::<usize>(tab_id())).unwrap_or(0);
        SettingsDlg { f: s.clone(), snap: s.clone(), tab: TABS[tab].0, top: true, engine: project.as_ref().map(|p| p.1.clone()).unwrap_or_default(), project, ol_show: s.ol_show != serde_json::Value::Bool(false), tools: None, jobs: Jobs::new(frame::waker(ctx)) }
    }
    pub fn open_tab(&mut self, t: Tab) { self.tab = t; self.top = true; }
    pub fn ui(&mut self, ctx: &Context, cx: &mut SettingsCx, out: &mut Vec<SettingsEvent>) -> DlgResult<SettingsSaved> {
        for t in self.jobs.poll() { out.push(SettingsEvent::Tex(t.tex_ok())); self.tools = Some(t.text()); }
        let r = frame::run(ctx, "settings", frame::XWIDE, |d| {
            d.head("Settings", ""); let t = th(ctx); let h = (ctx.content_rect().height() * 0.72).min(620.0).round();
            let (r, _) = d.ui.allocate_exact_size(vec2(d.ui.available_width(), h), Sense::hover());
            let nav = Rect::from_min_size(r.min, vec2(180.0, h)); d.ui.painter().rect_filled(nav, 0.0, t.side); d.ui.painter().vline(nav.right() - 0.5, nav.y_range(), Stroke::new(1.0, t.line));
            self.nav(d.ui, nav);
            let pane = Rect::from_min_max(pos2(nav.right() + 22.0, r.top()), r.max); let mut u = d.ui.new_child(UiBuilder::new().id_salt(("pane", self.tab as u8)).max_rect(pane)); u.set_clip_rect(Rect::from_min_max(nav.right_top(), r.max));
            let mut a = ScrollArea::vertical().id_salt(("st", self.tab as u8)).auto_shrink([false, false]); if std::mem::take(&mut self.top) { a = a.vertical_scroll_offset(0.0); }
            a.show(&mut u, |ui| Frame::NONE.inner_margin(Margin { left: 0, right: if self.tab == Tab::Appearance { 33 } else { 22 }, top: 15, bottom: 16 }).show(ui, |ui| {
                let w = pane.width() - if self.tab == Tab::Appearance { 33.0 } else { 22.0 }; ui.set_width(w); ui.spacing_mut().item_spacing = Vec2::ZERO; frame::h3(ui, TABS[self.tab as usize].2, 0.0);
                match self.tab { Tab::Appearance => self.appearance(ui, cx, out), Tab::Editor => self.editor(ui, cx, out), Tab::Compiling => self.compiling(ui), Tab::Overleaf => self.overleaf(ui, cx, out), Tab::Updates => updates(ui, cx, out), Tab::Projects => self.projects(ui, cx) }
            }));
            match d.foot(&[B::new("Cancel"), B::pri("Save")]) { Some(0) => DlgResult::Cancel, Some(_) => DlgResult::Ok(()), None => DlgResult::Open }
        }, |c| c.any());
        match r { DlgResult::Open => DlgResult::Open, DlgResult::Ok(()) => DlgResult::Ok(self.save(cx.settings)),
            DlgResult::Cancel => { if self.cancel(cx.settings) { out.push(SettingsEvent::Look); } DlgResult::Cancel } }
    }
    /// Puts the look back that was there when the dialog opened (it is shown live). True if it had changed. `ui` does it itself.
    pub fn cancel(&self, s: &mut Settings) -> bool {
        let look = |s: &Settings| (s.theme.clone(), s.ui_dark.clone(), s.ui_light.clone(), s.ed_scheme.clone(), s.ed_font); let old = look(&self.snap); if look(s) == old { return false; }
        (s.theme, s.ui_dark, s.ui_light, s.ed_scheme, s.ed_font) = old; true
    }
    /// The look is stored already; everything else of the form is taken over now.
    fn save(&self, s: &mut Settings) -> SettingsSaved {
        let f = &self.f; let root = f.root.trim();
        s.root = if root.is_empty() { Settings::default().root } else { root.into() }; s.texbin = f.texbin.trim().into(); (s.mode, s.engine, s.dict_lang) = (f.mode.clone(), f.engine.clone(), f.dict_lang.clone());
        (s.delay, s.show_build, s.tab_size) = (f.delay, f.show_build, if f.tab_size == 2 { 2 } else { 4 }); (s.ac, s.words, s.autocorrect, s.nouns, s.spell, s.brackets) = (f.ac, f.words, f.autocorrect, f.nouns, f.spell, f.brackets);
        if self.ol_show != (s.ol_show != serde_json::Value::Bool(false)) { s.ol_show = self.ol_show.into(); }
        SettingsSaved { project_engine: self.project.as_ref().filter(|p| p.1 != self.engine).map(|_| self.engine.clone()) }
    }
    fn nav(&mut self, ui: &mut Ui, r: Rect) {
        let t = th(ui.ctx());
        for (i, (tab, icon, name)) in TABS.iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2(8.0, 10.0 + 36.84 * i as f32), vec2(163.0, 34.84)); let on = self.tab == *tab; let resp = ui.interact(q, Id::unique(("st-nav", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            resp.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, *name)); let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15); let p = ui.painter();
            p.rect_filled(q, 9, if on { t.sel } else { alpha(t.hov, h) }); let c = if on { t.ink } else { mix(t.ink, t.mut_(), h) }; let f = if on { font_w(13.0, 600) } else { font(13.0) };
            p.text(pos2(q.left() + 19.0, q.center().y), Align2::CENTER_CENTER, *icon, font(13.0), alpha(c, 0.85)); p.text(pos2(q.left() + 37.0, q.center().y), Align2::LEFT_CENTER, *name, f, c);
            if resp.has_focus() { rc_ui::focus_ring(p, q, 9); } if resp.clicked() { self.tab = *tab; self.top = true; ui.ctx().data_mut(|d| d.insert_temp(tab_id(), i)); }
        }
    }
    fn appearance(&mut self, ui: &mut Ui, cx: &mut SettingsCx, out: &mut Vec<SettingsEvent>) {
        let s = &mut *cx.settings; let mut look = false;
        frame::fld(ui, "Mode", |ui| look |= frame::seg(ui, &mut s.theme, &[("dark", "Dark"), ("light", "Light"), ("system", "Match Windows")].map(|(v, l)| (v.to_string(), l.to_string(), String::new()))));
        for (dark, l) in [(true, "Dark style"), (false, "Light style")] {
            let id = if dark { &mut s.ui_dark } else { &mut s.ui_light };
            if frame::fld(ui, l, |ui| { let c = styles(ui, dark, id); ui.add_space(6.0); c }) { look = true; if (s.theme == "light") == dark && s.theme != "system" { s.theme = if dark { "dark" } else { "light" }.into(); } }
        }
        frame::grid2(ui, 14.0, |a, b| {
            frame::fld(a, "Editor colour scheme", |ui| { let o: Vec<(String, &str)> = SCHEMES.iter().map(|(i, l)| (i.to_string(), *l)).collect(); look |= frame::select(ui, "st-scheme", &mut s.ed_scheme, &o); });
            let mut v = f64::from(s.ed_font); frame::fld(b, &format!("Editor font size:  {v}  px"), |ui| { let w = ui.available_width(); if frame::range(ui, "Editor font size", &mut v, 11.0, 20.0, 0.5, w) { s.ed_font = v as f32; look = true; } });
        });
        ui.add_space(8.0); preview(ui); if look { out.push(SettingsEvent::Look); }
    }
    fn editor(&mut self, ui: &mut Ui, cx: &SettingsCx, out: &mut Vec<SettingsEvent>) {
        let f = &mut self.f; let mut br = f.brackets != Some(false); ui.add_space(3.0);
        for (v, l, h) in [(&mut f.ac, "LaTeX autocomplete", "commands, environments, \\ref, \\cite, files"), (&mut f.words, "Word suggestions while typing", "from the dictionary and your project"), (&mut f.autocorrect, "Autocorrect", "fixes typos on space/punctuation; ⌫ right after undoes it"), (&mut f.nouns, "Capitalise German nouns", "strahlung → Strahlung"), (&mut f.spell, "Underline unknown words", ""), (&mut br, "Color bracket pairs", "Matching { } [ ] ( ) share a color per nesting level; a brace without its partner is red")] { frame::check(ui, v, l, h); ui.add_space(10.0); }
        if br != (f.brackets != Some(false)) { f.brackets = Some(br); }
        frame::grid2(ui, 14.0, |a, b| {
            frame::fld(a, "Dictionary language", |ui| frame::select(ui, "st-dict", &mut f.dict_lang, &[("auto".into(), "Automatic (from document)"), ("de".into(), "Deutsch"), ("en".into(), "English")]));
            frame::fld(a, "Indent width (Tab key)", |ui| { let mut two = f.tab_size == 2; if frame::select(ui, "st-tab", &mut two, &[(false, "4 spaces (like VS Code)"), (true, "2 spaces")]) { f.tab_size = if two { 2 } else { 4 }; } });
            frame::fld(b, "Your own words", |ui| if frame::btn(ui, B::new(&format!("My dictionary… ({})", cx.words))) { out.push(SettingsEvent::OpenDictionary); });
        });
    }
    fn compiling(&mut self, ui: &mut Ui) {
        let f = &mut self.f; let eng = &mut self.engine; let e: Vec<(String, &str)> = ENGINES.iter().map(|(v, l)| (v.to_string(), *l)).collect();
        let delay = |ui: &mut Ui, f: &mut Settings| { let mut v = f.delay as f64; frame::fld(ui, &format!("Auto-compile delay:  {}  ms", f.delay), |ui| { let w = ui.available_width(); if frame::range(ui, "Auto-compile delay", &mut v, 200.0, 3000.0, 100.0, w) { f.delay = v as u64; } }); };
        let bin = |ui: &mut Ui, f: &mut Settings| frame::fld(ui, "TeX bin folder (optional)", |ui| { frame::inp(ui, "st-texbin", &mut f.texbin, if cfg!(windows) { "C:\\texlive\\2026\\bin\\windows" } else { "/Library/TeX/texbin" }); });
        frame::grid2(ui, 14.0, |a, b| {
            frame::fld(a, "Compile mode", |ui| frame::select(ui, "st-mode", &mut f.mode, &[("fast".into(), "Fast — precompiled preamble, smart passes"), ("latexmk".into(), "latexmk — full, classic")]));
            frame::fld(b, "Default compiler", |ui| frame::select(ui, "st-engine", &mut f.engine, &e));
            if let Some((name, _)) = &self.project { let mut o = vec![(String::new(), "Same as default")]; o.extend(e.iter().map(|x| (x.0.clone(), if x.0 == "pdflatex" { "pdfLaTeX" } else { x.1 }))); frame::fld(a, &format!("Compiler for “{}”", name.replace('*', "∗")), |ui| frame::select(ui, "st-pengine", eng, &o)); delay(b, f); bin(a, f); } else { delay(a, f); bin(b, f); }
        });
        frame::check(ui, &mut f.show_build, "Show build folder in file tree", "");
    }
    fn overleaf(&mut self, ui: &mut Ui, cx: &SettingsCx, out: &mut Vec<SettingsEvent>) {
        let t = th(ui.ctx());
        if !cx.overleaf { frame::hint(ui, "Overleaf sync, comments and tracked changes are not part of this test version of rustyCortex yet."); return; }
        frame::fld(ui, "Git token", |ui| {
            let b = [B::new(if cx.token { "Replace token…" } else { "Enter token…" }), B::ghost("Remove")];
            match frame::row(ui, if cx.token { "✓ Token saved (encrypted)" } else { "No token saved" }, if cx.token { t.ok } else { t.mut_() }, &b[..1 + usize::from(cx.token)]) { Some(0) => out.push(SettingsEvent::EnterToken), Some(_) => out.push(SettingsEvent::RemoveToken), None => {} }
            ui.add_space(5.0); frame::hint(ui, "Needed to sync projects with Overleaf (Overleaf → Account settings → Git integration). Stored encrypted with your Windows account, never in project files. rustyCortex only goes online for this when you click the Overleaf button.");
        });
        frame::check(ui, &mut self.ol_show, "Show Overleaf comments and changes in the editor", "comments yellow, added text green, removed text red; needs the Overleaf sign-in below. Your own suggestions are always shown."); ui.add_space(6.0);
        frame::para(ui, "Tracked changes: switch between *Edit* and *Review* in the toolbar of an Overleaf project. In Review mode every change you make is a suggestion in Overleaf.", font(13.5), t.ink, 20.0); ui.add_space(10.0);
        frame::fld(ui, "Overleaf account", |ui| {
            let (s, on, off) = match cx.account { Account::Checking => ("Checking…".to_string(), false, false), Account::SignedIn(m) => (format!("✓ Signed in to Overleaf{}", if m.is_empty() { String::new() } else { format!(" as {m}") }), true, true), Account::SignedOut => ("Not signed in".into(), false, false), Account::Unknown => ("Overleaf not reachable — sign-in state unknown".into(), false, true) };
            let b = [B::new(if on { "Sign in again…" } else { "Sign in…" }), B::ghost("Sign out")];
            match frame::row(ui, &s, if on { t.ok } else { t.mut_() }, &b[..1 + usize::from(off)]) { Some(0) => out.push(SettingsEvent::SignIn), Some(_) => out.push(SettingsEvent::SignOut), None => {} }
            ui.add_space(5.0); frame::hint(ui, "For comments and Review, rustyCortex sends your changes as suggestions directly to the Overleaf project; the “Track changes” switch in Overleaf itself stays as it is. That needs a one-time Overleaf sign-in (in a rustyCortex window; Google, ORCID and institution logins work). rustyCortex never sees your password; the sign-in stays in rustyCortex until you sign out.");
        });
    }
    fn projects(&mut self, ui: &mut Ui, cx: &mut SettingsCx) {
        frame::fld(ui, "Default location for new projects", |ui| { frame::inp(ui, "st-root", &mut self.f.root, ""); ui.add_space(5.0); frame::hint(ui, "You can pick any other folder when creating a project. App data (settings, dictionary) is kept in ~/RustyCortex."); });
        frame::label(ui, "TeX installation"); let busy = self.tools.as_deref() == Some("Checking…");
        if frame::btn(ui, B::new("Check installation").enabled(!busy)) { let b = self.f.texbin.trim().to_string(); cx.settings.texbin = b.clone(); self.tools = Some("Checking…".into()); self.jobs.spawn(move || rc_tex::check_tools(&b)); }
        ui.add_space(10.0); frame::code_box(ui, self.tools.as_deref().unwrap_or("Fast mode needs pdflatex + the mylatexformat package (part of TeX Live / MacTeX; MiKTeX installs it on demand). Bibliographies need biber; SyncTeX needs synctex."), 12.0, true);
    }
}
fn updates(ui: &mut Ui, cx: &mut SettingsCx, out: &mut Vec<SettingsEvent>) {
    let t = th(ui.ctx()); let u = cx.updater.status().clone();
    let (b, s) = match u.state {
        State::Idle => ("Check for updates", String::new()), State::Checking => ("Checking…", "Looking for a new test version on GitHub…".into()), State::Latest => ("Check again", "✓ rustyCortex is up to date.".into()),
        State::Available => ("Download update", format!("Version {} is available{}", u.version, if u.size > 0 { format!(" ({:.1} MB).", (u.size as f64 / 1_048_576.0).max(0.1)) } else { ".".into() })),
        State::Downloading => ("Downloading…", format!("Downloading version {}: {} %", u.version, u.percent)), State::Ready => ("Restart & update", format!("Version {} is ready. Open files are saved before the restart.", u.version)),
        State::Error => ("Try again", if u.error.is_empty() { "The update failed.".into() } else { u.error.clone() }),
    };
    frame::para_colored(ui, &[("rustyCortex  ", t.mut_()), (&u.current, t.ink)], font_w(12.0, 600), 17.4); ui.add_space(5.0);
    let on = u.unsupported.is_none() && !matches!(u.state, State::Checking | State::Downloading); let pri = matches!(u.state, State::Available | State::Ready);
    ui.horizontal(|ui| {
        if frame::btn(ui, if pri { B::pri(b) } else { B::new(b) }.enabled(on)) { match u.state { State::Available => cx.updater.download(), State::Ready => out.push(SettingsEvent::InstallUpdate), _ => cx.updater.check() } }
        ui.add_space(6.0); ui.vertical(|ui| { ui.add_space(7.5); let c = if u.state == State::Error { t.err } else { t.mut_() }; frame::para(ui, &u.unsupported.unwrap_or(s).replace('*', "∗"), font(11.5), c, 16.7); });
    });
    if u.state == State::Downloading { ui.add_space(13.0); let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover()); ui.painter().rect_filled(r, 2, t.field); ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * u.percent as f32 / 100.0, 4.0)), 2, t.acc); ui.add_space(6.0); }
    ui.add_space(5.0); frame::hint(ui, "This is the rustyCortex test edition, a separate app next to Cortex. It only looks for rustyCortex test versions on GitHub and never installs or changes Cortex itself. rustyCortex only restarts when you click “Restart & update”. Projects and settings are kept.");
}
/// The style cards, four in a row. Returns true when another one was chosen.
fn styles(ui: &mut Ui, dark: bool, cur: &mut String) -> bool {
    let t = th(ui.ctx()); let w = ui.available_width(); let n = ((w + 10.0) / 160.0).floor().max(1.0); let cw = (w - 10.0 * (n - 1.0)) / n; let mut ch = false; let l: Vec<_> = STYLES.iter().filter(|s| s.dark == dark).collect();
    for (i, row) in l.chunks(n as usize).enumerate() {
        if i > 0 { ui.add_space(10.0); }
        let gs: Vec<_> = row.iter().map(|s| { let mut j = text::LayoutJob::default(); j.wrap.max_width = cw - 18.0; j.append(s.desc, 0.0, TextFormat { font_id: font(11.0), color: t.mut_(), line_height: Some(14.8), ..Default::default() }); ui.painter().layout_job(j) }).collect();
        let h = 105.0 + gs.iter().map(|g| g.size().y).fold(0.0, f32::max); let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        for (k, (s, g)) in row.iter().zip(gs).enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + k as f32 * (cw + 10.0), r.top()), vec2(cw, h)); let resp = ui.interact(q, Id::unique(("st-card", s.id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand); let on = cur == s.id;
            resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, s.label)); let hv = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.2); let q = q.translate(vec2(0.0, -2.0 * hv)); let p = ui.painter();
            if on { frame::glow(p, q, 14); } if hv > 0.0 { let mut x = t.shadow(t.sh2); x.color = alpha(x.color, hv); p.add(x.as_shape(q, CornerRadius::same(14))); }
            p.rect(q, 14, t.raise, Stroke::new(1.0, if on { t.acc } else { t.line }), StrokeKind::Inside);
            let v = Rect::from_min_size(q.min + vec2(9.0, 9.0), vec2(cw - 18.0, 62.0)); let [bg, pan, acc] = s.swatch; let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(v.min + vec2(x, y), vec2(w, h)); let pw = v.width(); let x = pw * 0.34;
            p.rect_filled(v, 9, bg); p.rect_filled(at(8.0, 8.0, pw * 0.26, 46.0), 5, pan); p.rect_filled(at(x, 8.0, pw - x - 8.0, 10.0), 5, pan); let b = at(x, 24.0, pw * 0.38, 6.0);
            p.add(Shadow { offset: [0, 0], blur: 10, spread: 0, color: alpha(acc, 0.6) }.as_shape(b, CornerRadius::same(3))); p.rect_filled(b, 3, acc); p.rect_filled(at(x, 36.0, pw * 0.52, 5.0), 3, pan); p.circle_filled(at(pw - 26.0, 36.0, 16.0, 16.0).center(), 8.0, acc);
            p.text(pos2(v.left(), q.top() + 86.5), Align2::LEFT_CENTER, s.label, font_w(12.5, 700), t.ink); p.galley(pos2(v.left(), q.top() + 96.0), g, t.mut_());
            if resp.has_focus() { rc_ui::focus_ring(p, q, 14); } if resp.clicked() && !on { *cur = s.id.into(); ch = true; }
        }
    }
    ch
}
/// A few lines of LaTeX in the chosen colours.
fn preview(ui: &mut Ui) {
    let t = th(ui.ctx()); let e = &t.ed; let w = ui.available_width(); let mut j = text::LayoutJob::default(); let mut n = |s: &str, c: Color32, bold: bool, it: bool| j.append(s, 0.0, TextFormat { font_id: if bold { mono_w(12.5, 700) } else { mono(12.5) }, color: c, italics: it, line_height: Some(19.4), ..Default::default() });
    n("\\section", e.sec, true, false); n("{", e.br, false, false); n("Messung der Dosis", t.ink, false, false); n("}", e.br, false, false); n(" % Kapitel 3\n", e.com, false, true);
    n("\\begin", e.cmd, false, false); n("{", e.br, false, false); n("equation", e.env, false, false); n("}\n", e.br, false, false);
    n("  D = \\frac{E}{m}", e.math, false, false); n(" \\label", e.cmd, false, false); n("{eq:dosis}\n", e.arg, false, false); n("\\end", e.cmd, false, false); n("{", e.br, false, false); n("equation", e.env, false, false); n("}\n", e.br, false, false);
    n("Siehe ", t.ink, false, false); n("\\cref", e.cmd, false, false); n("{eq:dosis}", e.arg, false, false); n(" und ", t.ink, false, false); n("\\cite", e.cmd, false, false); n("{knoll2010}", e.arg, false, false); n(".", t.ink, false, false);
    Frame::new().fill(t.ed_bg()).stroke(Stroke::new(1.0, t.line)).corner_radius(12).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| { ui.set_width(w - 30.0); ui.label(j); });
}
