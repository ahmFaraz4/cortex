//! The Review panel: comments and tracked changes of the current file or of all files, with filters and actions.
use crate::{bar::small, date::{ago, date_time}, flows, state::{cut, plural, Edit, FKind, FState, Item, Live, State, Tab, COMMENT, DEL, INS}, OlAction, Overleaf};
use egui::*;
use rc_core::util::now_ms;
use rc_editor::ReviewKind;
use rc_overleaf::model::Message;
use rc_ui::{alpha, font, font_w, icons, th, Kind, Menu, MenuItem, Theme};
use std::collections::BTreeMap;

const EXPORT: &str = r#"<path d="M12 4v11M8 11l4 4 4-4M5 19h14"/>"#; const ADD: &str = r#"<path d="M20 14a2 2 0 0 1-2 2H9l-5 4V6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2z"/><path d="M12 7.5v5M9.5 10h5"/>"#;
#[derive(Clone, Debug)]
pub(crate) enum MsgAct { Edit { id: String, thread: String, message: String }, DelMessage { thread: String, message: String }, DelThread(String) }
enum Act { Go(String), Accept(String), Reject(String), Resolve(String, bool), Reply(String), Menu(String, String, Pos2), EditOk, EditNo, NewOk, NewNo, Bulk(Option<String>, bool), Fold(String) }
/// One entry of the list.
enum Row<'a> { New, Bulk(Option<&'a str>, usize), Sub, File(&'a str, usize, usize), Card(&'a Item), None(&'static str) }

/// Everything the cards need besides the state.
struct Draw<'a> { t: &'a Theme, s: &'a State, now: f64, draft: &'a mut BTreeMap<String, String>, edit: &'a mut Option<Edit>, new: Option<&'a mut String>, acts: Vec<Act>, focus: Option<String>, used: bool, leave: bool }

impl Overleaf {
    /// Draws the whole panel, header included. Returns the response of the grip "Review" while it is dragged.
    pub fn panel(&mut self, ui: &mut Ui, r: Rect) -> Option<Response> {
        let t = th(ui.ctx()); ui.painter().rect_filled(r, 0, t.side); let mut u = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::top_down(Align::Min))); u.set_clip_rect(r.intersect(ui.clip_rect())); let ui = &mut u; ui.spacing_mut().item_spacing = Vec2::ZERO;
        let grip = self.header(ui, r, &t); let body = Rect::from_min_max(pos2(r.left(), r.top() + 43.0), r.max); let mut u = ui.new_child(UiBuilder::new().max_rect(body)); let ui = &mut u; self.bar(ui, &t); self.info_line(ui, &t); self.list(ui, &t);
        self.s.in_use |= ui.rect_contains_pointer(r); grip
    }
    fn header(&mut self, ui: &mut Ui, r: Rect, t: &Theme) -> Option<Response> {
        let cy = r.top() + 9.0 + 14.0; let mut j = text::LayoutJob::default(); j.append("REVIEW", 0.0, TextFormat { font_id: font_w(11.0, 700), color: Color32::PLACEHOLDER, extra_letter_spacing: 0.66, ..Default::default() }); let g = ui.painter().layout_job(j);
        let q = Rect::from_min_size(pos2(r.left() + 9.0, cy - 11.0), vec2(16.0 + g.size().x + 7.0, 22.0)); let grip = ui.interact(q, ui.scope_id().with("rv-grip"), Sense::click_and_drag()); let hov = grip.hovered() || grip.dragged(); let c = if hov { t.ink } else { t.mut_() }; let p = ui.painter();
        if hov { p.rect_filled(q, 8, t.hov); } for y in 0..3 { for x in 0..2 { p.circle_filled(pos2(q.left() + 5.0 + 4.0 * x as f32, cy - 4.0 + 4.0 * y as f32), 1.2, alpha(c, 0.55)); } } p.galley(pos2(q.left() + 16.0, cy - g.size().y / 2.0), g, c);
        let out = (grip.drag_started() || grip.dragged() || grip.drag_stopped()).then(|| grip.clone()); let cur = if grip.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab }; grip.on_hover_cursor(cur).on_hover_text("Drag to move the Review panel");
        let mut b = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(q.right(), cy - 14.0), pos2(r.right() - 8.0, cy + 14.0))).layout(Layout::right_to_left(Align::Center))); b.spacing_mut().item_spacing.x = 2.0;
        let (xr, x) = b.allocate_exact_size(Vec2::splat(28.0), Sense::click()); if x.hovered() { b.painter().rect_filled(xr, 8, t.hov); } b.painter().text(xr.center(), Align2::CENTER_CENTER, "✕", font(11.5), if x.hovered() { t.ink } else { t.mut_() }); x.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Hide Review"));
        if x.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Hide (Ctrl+Shift+R)").clicked() { self.s.out.push(OlAction::ShowPanel(false)); }
        let mut ib = |on: bool, svg: &str, name: &str, tip: &str| b.add_enabled_ui(on, |b| { let r = rc_ui::icon_btn(b, svg, false, tip); r.widget_info(|| WidgetInfo::labeled(Role::Button, on, name)); r.clicked() }).inner;
        if ib(!self.s.loading, icons::RECOMPILE, "Refresh from Overleaf", "Refresh from Overleaf") { flows::refresh(&mut self.s, false); } if ib(self.s.data.is_some(), EXPORT, "Export", "Export all comments and changes as a table (CSV)") { flows::export(&mut self.s); }
        out
    }
    fn bar(&mut self, ui: &mut Ui, t: &Theme) {
        let w = ui.available_width() - 20.0; let s = &mut self.s; let x0 = ui.cursor().left() + 10.0; let y = ui.cursor().top();
        // tabs
        let r = Rect::from_min_size(pos2(x0, y), vec2(w, 31.4)); ui.painter().rect(r, 9, t.field, Stroke::new(1.0, t.line), StrokeKind::Inside); let half = (w - 8.0) / 2.0;
        for (i, (tab, l)) in [(Tab::File, "Current file"), (Tab::All, "Overview")].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + 3.0 + i as f32 * (half + 2.0), y + 3.0), vec2(half, 25.4)); let resp = ui.interact(q, ui.scope_id().with(("rv-tab", i)), Sense::click()); let on = s.tab == tab; resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, l)); let p = ui.painter(); if on { p.add(t.shadow(t.sh1).as_shape(q, 7)); p.rect_filled(q, 7, t.raise); } if resp.has_focus() { rc_ui::focus_ring(p, q, 7); }
            let g = rc_ui::elided(p, l, font_w(12.0, 600), if on { t.ink } else { t.mut_() }, half - 16.0); p.galley(q.center() - g.size() / 2.0, g, t.ink); if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on { s.tab = tab; s.scroll_to = Some(String::new()); s.ver += 1; }
        }
        // filters
        let mut who: BTreeMap<String, String> = BTreeMap::new(); if let Some(d) = &s.data { for m in d.threads.values().flat_map(|t| &t.messages) { who.insert(m.user_id.clone(), m.author.clone()); } for c in d.files.values().flat_map(|f| &f.changes) { who.insert(c.user_id.clone(), c.author.clone()); } } for r in s.locals.keys() { for i in s.items(r).into_iter().filter(|i| i.local) { who.insert(i.user.clone(), i.author.clone()); } }
        if !s.fa.is_empty() && !who.contains_key(&s.fa) { s.fa.clear(); } let mut who: Vec<(String, String)> = who.into_iter().collect(); who.sort_by_key(|x| x.1.to_lowercase()); who.insert(0, (String::new(), "All authors".into()));
        let sw = (w - 12.0) / 3.0; let at = |i: f32| Rect::from_min_size(pos2(x0 + i * (sw + 6.0), y + 37.4), vec2(sw, 26.0)); let mut ch = false;
        ch |= pick(ui, at(0.0), "Comment state", &mut s.fs, &[(FState::Open, "Open".into()), (FState::Resolved, "Resolved".into()), (FState::All, "Open + resolved".into())]);
        ch |= pick(ui, at(1.0), "Type", &mut s.fk, &[(FKind::All, "All types".into()), (FKind::Comments, "Comments".into()), (FKind::Changes, "Changes".into())]); ch |= pick(ui, at(2.0), "Author", &mut s.fa, &who); if ch { s.ver += 1; }
        // new comment; the editor keeps its selection
        let q = Rect::from_min_size(pos2(x0, y + 71.4), vec2(w, 30.1)); let resp = ui.interact(q, ui.scope_id().with("rvAdd"), Sense::click()); resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Add comment")); let hv = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15); let p = ui.painter(); p.add(t.shadow(t.sh1).as_shape(q, 8)); p.rect(q, 8, rc_ui::mix(t.raise, t.ink, 1.0 - 0.12 * hv), Stroke::new(1.0, t.line), StrokeKind::Inside); if resp.has_focus() { rc_ui::focus_ring(p, q, 8); }
        let g = p.layout_no_wrap("Add comment".into(), font(12.5), t.ink); let x = q.center().x - (g.size().x + 22.0) / 2.0; icons::icon_at(p, Rect::from_min_size(pos2(x, q.center().y - 8.0), Vec2::splat(16.0)), ADD, t.ink); p.galley(pos2(x + 22.0, q.center().y - g.size().y / 2.0), g, t.ink);
        if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Select text in the editor, then click here (or right-click the selection, or Ctrl+Shift+M)").clicked() { self.new_comment(); }
        ui.advance_cursor_after_rect(Rect::from_min_max(pos2(x0, y), pos2(x0 + w, q.bottom() + 8.0)));
    }
    fn info_line(&mut self, ui: &mut Ui, t: &Theme) {
        let s = &mut self.s; let now = now_ms(); ui.ctx().request_repaint_after(std::time::Duration::from_secs(60)); let up = s.data.as_ref().map(|d| format!("Updated {}", ago(d.fetched_at, now))); let mut sign = false;
        let (warn, l) = if s.loading { (false, "Loading from Overleaf…".into()) } else { match s.live {
            Live::Ok => (false, up.unwrap_or_default() + if s.data.as_ref().is_some_and(|d| d.permission == "readOnly") { " · read-only access" } else { "" }), Live::NotSignedIn => { sign = true; (true, up.map(|u| u + " · ").unwrap_or_default() + "Not signed in to Overleaf") }
            Live::Cache => (false, up.unwrap_or_default() + " · saved copy"), Live::None => (false, "Not loaded yet — press Refresh".into()),
            ref x => (true, if *x == Live::Unreachable { "Offline".to_string() } else if s.detail.is_empty() { "Overleaf did not answer as expected".into() } else { s.detail.clone() } + &up.map(|u| format!(" · showing the saved copy, {}", u.to_lowercase())).unwrap_or_default()) } };
        let c = if warn { t.warn } else { t.mut_() }; let mut go = false;
        Frame::NONE.inner_margin(Margin { left: 12, right: 12, top: 0, bottom: 4 }).show(ui, |ui| { ui.set_width(ui.available_width()); ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(8.0, 4.0); ui.set_row_height(if sign { 24.0 } else { 16.7 }); ui.label(RichText::new(l).font(font(11.5)).color(c)); if sign { go = small(ui, "Sign in to Overleaf…", Kind::Normal, 24.0, 9.0, true, "").clicked(); } }); });
        if go { s.go(|f| { if flows::sign_in(f)? { f.ui(|s, _| flows::refresh(s, false))?; } Ok(()) }); }
    }
    fn list(&mut self, ui: &mut Ui, t: &Theme) {
        let (mut draft, mut edit, mut comp) = (std::mem::take(&mut self.s.draft), self.s.edit.take(), self.s.compose.take()); let had_new = comp.is_some(); let scroll = self.s.scroll_to.take(); let s = &self.s; let cur = self.cur.clone();
        fn sorted(mut l: Vec<&Item>) -> Vec<&Item> { l.sort_by_key(|i| (i.at.is_none(), i.at.map_or(rc_text::Pos::new(i.p, 0), |a| a.0), i.comment())); l }
        let mut rows: Vec<Row> = vec![]; if had_new { rows.push(Row::New); }
        fn group<'a>(rows: &mut Vec<Row<'a>>, rel: &'a str, l: Vec<&'a Item>, s: &State) { let n = l.iter().filter(|i| !i.comment() && s.can_edit(i)).count(); if n > 1 { rows.push(Row::Bulk(Some(rel), n)); } let mut off = false; for i in l { if i.at.is_none() && !off { off = true; rows.push(Row::Sub); } rows.push(Row::Card(i)); } }
        let files = s.files();
        if s.data.is_none() && files.is_empty() { rows.push(Row::None(if s.loading { "Loading…" } else { "Comments and tracked changes of the Overleaf project appear here." })); }
        else if s.tab == Tab::File { let l = sorted(s.items(&cur).into_iter().filter(|i| s.pass(i)).collect()); if l.is_empty() { rows.push(Row::None(if cur.is_empty() { "No file open." } else { "No matching comments or changes in this file." })); } else { group(&mut rows, &cur, l, s); } }
        else {
            let (mut n, mut ch) = (0, 0); let first = rows.len();
            for rel in &files { let l = sorted(s.items(rel).into_iter().filter(|i| s.pass(i)).collect()); if l.is_empty() { continue; } let c = l.iter().filter(|i| i.comment()).count(); n += 1; ch += l.iter().filter(|i| !i.comment() && s.can_edit(i)).count(); rows.push(Row::File(rel, c, l.len() - c)); if !s.closed.contains(rel) { group(&mut rows, rel, l, s); } }
            if n == 0 { rows.push(Row::None("No matching comments or changes in this project.")); } else if n > 1 && ch > 1 { rows.insert(first, Row::Bulk(None, ch)); }
        }
        let quote = comp.as_ref().map(|c| c.at.map(|(a, b)| slice(&c.seen, a, b))); let busy = comp.as_ref().is_some_and(|c| c.busy);
        let mut d = Draw { t, s, now: now_ms(), draft: &mut draft, edit: &mut edit, new: comp.as_mut().map(|c| &mut c.text), acts: vec![], focus: s.focus.clone(), used: false, leave: false };
        let heights = &mut self.heights; let mut found = false; let w = ui.available_width() - 20.0; let bottom = ui.max_rect().bottom(); let mut a = ScrollArea::vertical().id_salt("rvList").max_height((bottom - ui.cursor().top()).max(40.0)).auto_shrink([false, false]); if scroll.as_deref() == Some("") || scroll.as_deref() == Some("new") { a = a.vertical_scroll_offset(0.0); }
        a.show(ui, |ui| { Frame::NONE.inner_margin(Margin { left: 10, right: 10, top: 2, bottom: 14 }).show(ui, |ui| { ui.set_width(w); ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (n, r) in rows.iter().enumerate() {
                let key = match r { Row::New => "new".into(), Row::Card(i) => format!("{} {}", i.rel, i.id), Row::Bulk(f, _) => format!("bulk {f:?}"), Row::Sub => format!("sub {n}"), Row::File(f, ..) => format!("file {f}"), Row::None(_) => "none".into() }; if n > 0 { ui.add_space(8.0); }
                let top = ui.cursor().min; let clip = ui.clip_rect(); let want = match (r, &scroll) { (Row::Card(i), Some(x)) => i.id == *x, _ => false };
                let keep = matches!(r, Row::New) || matches!(r, Row::Card(i) if d.s.sel == i.id || d.edit.as_ref().is_some_and(|e| e.thread == i.key));       // may have the focus
                if let Some(&(kw, h)) = heights.get(&key) && kw == w && !keep && (top.y > clip.bottom() + 50.0 || top.y + h < clip.top() - 50.0) { ui.allocate_space(vec2(w, h)); }
                else { ui.push_id(&key, |ui| d.row(ui, r, quote.as_ref(), busy)); heights.insert(key, (w, ui.cursor().top() - top.y)); }
                if want { found = true; let up = if d.used { 8.0 } else { 40.0 }; let vis = Rect::from_min_max(top, pos2(top.x + w, ui.cursor().top())); if !clip.contains_rect(vis) || clip.height() < vis.height() { ui.scroll_to_rect(Rect::from_min_max(top - vec2(0.0, up), pos2(top.x + w, ui.cursor().top())), Some(Align::Min)); } }
            }
        }); });
        let (acts, used, leave) = (d.acts, d.used, d.leave); let ctx = ui.ctx().clone();
        // measured heights of cards further up may still have been guesses: aim once more
        let again = found && !self.aim; self.aim = again; if again { ctx.request_repaint(); }
        let s = &mut self.s; s.draft = draft; s.edit = edit; s.compose = comp; s.in_use = used; s.focus = None; if again { s.scroll_to = scroll; } if leave { s.out.push(OlAction::FocusEditor); }
        for a in acts { self.do_it(a); ctx.request_repaint(); }
    }
    fn do_it(&mut self, a: Act) {
        let s = &mut self.s; let item = |s: &State, id: &str| s.find(id).cloned();
        match a {
            Act::Go(id) => flows::go_to(s, id), Act::Accept(id) => if let Some(i) = item(s, &id) { flows::accept(s, vec![i]); }, Act::Reject(id) => if let Some(i) = item(s, &id) { flows::reject(s, vec![i]); }, Act::Resolve(id, on) => if let Some(i) = item(s, &id) { flows::resolve_thread(s, &i, on); },
            Act::Reply(t) => flows::reply(s, t), Act::EditOk => flows::edit_ok(s), Act::EditNo => { s.edit = None; s.ver += 1; } Act::NewOk => flows::comment(s), Act::NewNo => if s.compose.as_ref().is_some_and(|c| !c.busy) { s.compose = None; s.ver += 1; }, Act::Bulk(f, yes) => flows::bulk(s, f, yes), Act::Fold(f) => { if !s.closed.remove(&f) { s.closed.insert(f); } }
            Act::Menu(id, m, at) => { let Some(i) = item(s, &id) else { return }; let Some(d) = &s.data else { return }; let Some(t) = d.threads.get(&i.key) else { return }; let Some(n) = t.messages.iter().position(|x| x.id == m) else { return }; let mut l = vec![];
                if t.messages[n].user_id == d.user_id { l.push(MenuItem::new("Edit", MsgAct::Edit { id: id.clone(), thread: i.key.clone(), message: m.clone() })); } l.push(if n > 0 { MenuItem::new("Delete reply…", MsgAct::DelMessage { thread: i.key.clone(), message: m }) } else { MenuItem::new("Delete comment…", MsgAct::DelThread(id)) }); self.menu = Some(Menu::new(at, l)); }
        }
    }
    pub(crate) fn message_act(&mut self, a: MsgAct) {
        let s = &mut self.s; match a {
            MsgAct::Edit { id, thread, message } => { let Some(text) = s.data.as_ref().and_then(|d| Some(d.threads.get(&thread)?.messages.iter().find(|m| m.id == message)?.content.clone())) else { return }; s.edit = Some(Edit { thread, message, text }); s.select(&id, false); s.focus = Some("edit".into()); }
            MsgAct::DelMessage { thread, message } => flows::delete_message(s, thread, message), MsgAct::DelThread(id) => if let Some(i) = s.find(&id).cloned() { flows::delete_thread(s, &i); },
        }
    }
}
fn slice(s: &rc_text::Snapshot, a: rc_text::Pos, b: rc_text::Pos) -> String {
    if a.line == b.line { return s.lines[a.line].get(a.col..b.col).unwrap_or("").into(); }
    let mut o = s.lines[a.line].get(a.col..).unwrap_or("").to_string(); for l in &s.lines[a.line + 1..b.line] { o.push(' '); o += l; if o.len() > 800 { return o; } } o.push(' '); o + s.lines[b.line].get(..b.col).unwrap_or("")
}
/// `<select>` of the panel, 26 px high.
fn pick<V: PartialEq + Clone>(ui: &mut Ui, r: Rect, name: &str, cur: &mut V, opts: &[(V, String)]) -> bool {
    let t = th(ui.ctx()); let mut ch = false; let label = opts.iter().find(|o| o.0 == *cur).map_or("", |o| &o.1).to_string(); let mut u = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center))); let ui = &mut u;
    { let v = &mut ui.visuals_mut().widgets; for x in [&mut v.inactive, &mut v.hovered, &mut v.active, &mut v.open] { x.weak_bg_fill = t.field; x.bg_stroke.color = t.line; x.corner_radius = CornerRadius::same(8); } } ui.spacing_mut().interact_size.y = 26.0; ui.spacing_mut().button_padding = vec2(8.0, 2.0); ui.spacing_mut().icon_width = 9.0; ui.spacing_mut().icon_spacing = 3.0;
    let q = ComboBox::from_id_salt(("rv-pick", name)).width(r.width()).truncate().selected_text(RichText::new(label.clone()).font(font(11.5))).icon(|ui, r, _, _| icons::icon_at(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(11.0)), r#"<path d="m5 8.5 7 7 7-7" stroke-width="3"/>"#, th(ui.ctx()).ink))
        .show_ui(ui, |ui| { ui.spacing_mut().interact_size.y = 26.0; ui.spacing_mut().item_spacing.y = 1.0; ui.set_min_width(130.0); for (v, l) in opts { if ui.selectable_label(v == cur, RichText::new(l).font(font(12.5))).clicked() && v != cur { *cur = v.clone(); ch = true; } } });
    q.response.widget_info(|| { let mut i = WidgetInfo::labeled(Role::ComboBox, true, name); i.current_text_value = Some(label.clone()); i }); q.response.on_hover_text(name); ch
}

impl Draw<'_> {
    fn row(&mut self, ui: &mut Ui, r: &Row, quote: Option<&Option<String>>, busy: bool) {
        let t = self.t;
        match r {
            Row::None(m) => { ui.add_space(26.0); ui.vertical_centered(|ui| { ui.set_max_width(ui.available_width() - 28.0); ui.label(RichText::new(*m).font(font(12.5)).color(t.mut_()).line_height(Some(18.75))); }); ui.add_space(26.0); }
            Row::Sub => { ui.add_space(6.0); rc_dialogs::frame::hint(ui, "Unlocated — the text was changed or removed here"); }
            Row::File(rel, c, n) => {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 23.4), Sense::click()); let open = !self.s.closed.contains(*rel); resp.widget_info(|| WidgetInfo::selected(Role::DisclosureTriangle, true, open, *rel)); let p = ui.painter(); let y = r.bottom() - 8.7;
                let k = [(*c > 0).then(|| plural(*c, "comment")), (*n > 0).then(|| plural(*n, "change"))].into_iter().flatten().collect::<Vec<_>>().join(", "); let k = p.layout_no_wrap(k, font_w(11.5, 500), t.mut_()); let g = rc_ui::elided(p, rel, font_w(12.0, 600), t.ink, r.width() - 26.0 - k.size().x);
                let a = ui.ctx().animate_bool_with_time(resp.id, open, 0.15); let o = pos2(r.left() + 7.0, y); let tri = [vec2(-3.6, -3.0), vec2(3.6, -3.0), vec2(0.0, 3.4)].map(|v| o + emath::Rot2::from_angle(-std::f32::consts::FRAC_PI_2 * (1.0 - a)) * v); p.add(Shape::convex_polygon(tri.to_vec(), t.mut_(), Stroke::NONE)); let x = r.left() + 18.0; let e = x + g.size().x + 6.0;
                p.galley(pos2(x, y - g.size().y / 2.0), g, t.ink); p.galley(pos2(e, y - k.size().y / 2.0), k, t.ink); if resp.has_focus() { rc_ui::focus_ring(p, r, 4); } if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(*rel).clicked() { self.acts.push(Act::Fold(rel.to_string())); }
            }
            Row::Bulk(rel, n) => { ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(6.0, 6.0); match rel { None => if small(ui, &format!("Accept all {n} changes in the project"), Kind::Normal, 24.0, 9.0, true, "").clicked() { self.acts.push(Act::Bulk(None, true)); },
                Some(f) => for yes in [true, false] { if small(ui, &format!("{} all {n}", if yes { "Accept" } else { "Reject" }), Kind::Normal, 24.0, 9.0, true, "").clicked() { self.acts.push(Act::Bulk(Some(f.to_string()), yes)); } } } }); }
            Row::New => self.frame(ui, COMMENT[t.dark as usize], true, false, "", |me, ui| {
                let q = match quote { Some(Some(q)) => cut(&one_line(q), 160), _ => "(the text was removed)".into() }; me.quote(ui, "New comment on ", &q);
                let mut x = me.new.take(); if let Some(x) = x.as_deref_mut() { match me.area(ui, "new", x, "Comment… (Enter sends, Shift+Enter: new line)") { Key1::Enter => me.acts.push(Act::NewOk), Key1::Esc => { me.acts.push(Act::NewNo); me.leave = true; } Key1::None => {} } } me.new = x;
                ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; if small(ui, "Comment", Kind::Primary, 24.0, 9.0, !busy, "").clicked() { me.acts.push(Act::NewOk); } if small(ui, "Cancel", Kind::Normal, 24.0, 9.0, true, "").clicked() { me.acts.push(Act::NewNo); } });
            }),
            Row::Card(i) if i.comment() => self.comment(ui, i), Row::Card(i) => self.change(ui, i),
        }
    }
    /// The box of a card. A click on it that hits nothing else jumps to the place in the editor.
    fn frame(&mut self, ui: &mut Ui, c: Color32, sel: bool, dim: bool, id: &str, add: impl FnOnce(&mut Self, &mut Ui)) {
        let t = self.t; let w = ui.available_width(); let bg = ui.painter().add(Shape::Noop); let back = ui.interact(Rect::from_min_size(ui.cursor().min, vec2(w, self.last_h(ui))), ui.scope_id().with("card"), Sense::click()); let hid = ui.scope_id().with("h");
        let r = ui.scope(|ui| { if dim { ui.set_opacity(0.75); } Frame::NONE.inner_margin(Margin { left: 13, right: 11, top: 9, bottom: 9 }).show(ui, |ui| { ui.set_width(w - 24.0); ui.spacing_mut().item_spacing = vec2(0.0, 6.0); add(self, ui); }).response.rect }).inner; ui.data_mut(|d| d.insert_temp(hid, r.height()));
        let f = if dim { 0.75 } else { 1.0 }; let mut v: Vec<Shape> = vec![]; let left = Rect::from_min_max(r.min, pos2(r.left() + 3.0, r.bottom()));
        v.push(epaint::RectShape::filled(r, 10, alpha(c, f)).into()); v.push(epaint::RectShape::filled(Rect::from_min_max(pos2(left.right(), r.top()), r.max), CornerRadius { nw: 8, sw: 8, ne: 10, se: 10 }, t.side).into()); v.push(epaint::RectShape::new(Rect::from_min_max(pos2(left.right(), r.top()), r.max), CornerRadius { nw: 8, sw: 8, ne: 10, se: 10 }, alpha(t.raise, f), Stroke::new(1.0, t.line), StrokeKind::Inside).into());
        if sel { v.push(epaint::RectShape::stroke(r, 10, Stroke::new(1.5, t.acc), StrokeKind::Outside).into()); } ui.painter().set(bg, Shape::Vec(v));
        if !id.is_empty() { back.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Card {id}"))); if back.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.acts.push(Act::Go(id.into())); } }
    }
    fn last_h(&self, ui: &Ui) -> f32 { ui.data(|d| d.get_temp::<f32>(ui.scope_id().with("h"))).unwrap_or(0.0) }
    fn quote(&self, ui: &mut Ui, before: &str, q: &str) {
        let t = self.t; let mut j = text::LayoutJob::default(); j.wrap.max_width = ui.available_width(); let f = |c, bg| TextFormat { font_id: font(11.5), color: c, background: bg, line_height: Some(16.7), valign: Align::Center, ..Default::default() };
        if !before.is_empty() { j.append(before, 0.0, f(t.mut_(), Color32::TRANSPARENT)); } let y = if t.dark { rc_ui::rgba(0xe3b341, 0.26) } else { rc_ui::rgba(0xffcc00, 0.32) }; j.append(q, 0.0, f(t.ink, y)); ui.add(Label::new(j).selectable(false).sense(Sense::hover()));
    }
    /// Dot, name, age, more; returns the rect for a button at the right end.
    fn head(&self, ui: &mut Ui, user: &str, name: &str, ts: i64, more: &str, room: f32) -> Rect {
        let t = self.t; let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 18.1), Sense::hover()); let p = ui.painter(); let y = r.center().y; p.circle_filled(pos2(r.left() + 4.0, y), 4.0, self.s.color(user, t.dark));
        let when = p.layout_no_wrap(ago(ts, self.now), font_w(11.5, 700), t.mut_()); let m = p.layout_no_wrap(more.into(), font_w(11.5, 700), t.mut_()); let max = r.width() - 14.0 - when.size().x - 6.0 - if more.is_empty() { 0.0 } else { m.size().x + 6.0 } - room; let g = rc_ui::elided(p, name, font_w(12.5, 700), t.ed.head, max.max(30.0));
        let mut x = r.left() + 14.0; for g in [g, when, m] { let w = g.size().x; if w == 0.0 { continue; } p.galley(pos2(x, y - g.size().y / 2.0), g, t.ink); x += w + 6.0; } resp.on_hover_text(date_time(ts)); r
    }
    /// Selectable text; a click on it counts as a click on the card.
    fn text(&mut self, ui: &mut Ui, s: &str, kind: ReviewKind, id: &str) {
        let k = self.t.dark as usize; let (c, u, d) = match kind { ReviewKind::Comment => (self.t.ink, Stroke::NONE, Stroke::NONE), ReviewKind::Ins => (INS[k], Stroke::new(2.0, INS[k]), Stroke::NONE), ReviewKind::Del => (DEL[k], Stroke::NONE, Stroke::new(1.0, DEL[k])) };
        let mut j = text::LayoutJob::default(); j.wrap.max_width = ui.available_width(); j.append(s, 0.0, TextFormat { font_id: font(12.5), color: c, underline: u, strikethrough: d, line_height: Some(18.1), valign: Align::Center, ..Default::default() }); let r = ui.add(Label::new(j).selectable(true).sense(Sense::click()));
        if r.clicked() && !id.is_empty() { self.acts.push(Act::Go(id.into())); }
    }
    fn change(&mut self, ui: &mut Ui, i: &Item) {
        let (on, no) = (self.s.can_edit(i), self.s.no(i)); let color = self.s.color(&i.user, self.t.dark);
        self.frame(ui, color, i.id == self.s.sel, false, &i.id, |me, ui| {
            let t = me.t; ui.scope(|ui| { ui.spacing_mut().item_spacing.y = 0.0; let st = if i.local { me.s.state_of(&i.rel) } else { "" }; let room = if i.local { ui.painter().layout_no_wrap(st.into(), font_w(10.5, 700), t.mut_()).size().x + 18.0 } else { 0.0 };
                let r = me.head(ui, &i.user, &i.author, i.ts, if i.kind == ReviewKind::Ins { "Inserted" } else { "Deleted" }, room);
                if i.local { let g = ui.painter().layout_no_wrap(st.into(), font_w(10.5, 700), if st.starts_with("Waiting") { t.warn } else { t.mut_() }); let q = Rect::from_min_max(pos2(r.right() - g.size().x - 12.0, r.center().y - 8.0), pos2(r.right(), r.center().y + 8.0)); ui.painter().rect_filled(q, 6, t.field); ui.painter().galley(q.center() - g.size() / 2.0, g, t.ink); let w = me.s.why(); if !w.is_empty() { ui.interact(q, ui.scope_id().with("why"), Sense::hover()).on_hover_text(w); } }
                me.text(ui, &cut(&i.text, 400), i.kind, &i.id); });
            ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; for yes in [true, false] { let tip = match (on, i.local, yes) { (false, ..) => no, (_, true, true) => "Keep it as a normal edit (no suggestion)", (_, true, false) => "Undo this change in the text", _ => "" }; if small(ui, if yes { "Accept" } else { "Reject" }, Kind::Normal, 24.0, 9.0, on, tip).clicked() { me.acts.push(if yes { Act::Accept(i.id.clone()) } else { Act::Reject(i.id.clone()) }); } } });
        });
    }
    fn comment(&mut self, ui: &mut Ui, i: &Item) {
        let Some((d, th)) = self.s.data.clone().and_then(|d| { let t = d.threads.get(&i.key)?.clone(); Some((d, t)) }) else { return }; let (sel, on, no) = (i.id == self.s.sel, self.s.can_comment(), self.s.no(i)); let editing = self.edit.as_ref().is_some_and(|e| e.thread == i.key);
        self.frame(ui, COMMENT[self.t.dark as usize], sel, th.resolved, &i.id, |me, ui| {
            let q = cut(&one_line(&i.text), 160); me.quote(ui, "", if q.is_empty() { "(text deleted)" } else { &q });
            for (n, m) in th.messages.iter().enumerate() { ui.push_id(n, |ui| { ui.spacing_mut().item_spacing.y = 0.0; me.message(ui, i, m, on && !m.id.is_empty() && (n == 0 || m.user_id == d.user_id)); }); }
            if th.resolved { let mut l = String::from("Resolved"); if !th.resolved_by.is_empty() { l += &format!(" by {}", th.resolved_by); } if let Some(a) = th.resolved_at { l += &format!(" · {}", ago(a, me.now)); } rc_dialogs::frame::hint(ui, &l); }
            let reply = sel && !th.resolved && on && !editing;
            if reply { let mut x = me.draft.get(&i.key).cloned().unwrap_or_default(); let k = me.area(ui, &format!("r:{}", i.key), &mut x, "Reply… (Enter sends, Shift+Enter: new line)"); if x.is_empty() { me.draft.remove(&i.key); } else { me.draft.insert(i.key.clone(), x); } if matches!(k, Key1::Enter) { me.acts.push(Act::Reply(i.key.clone())); } }
            ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; if reply && small(ui, "Reply", Kind::Primary, 24.0, 9.0, true, "").clicked() { me.acts.push(Act::Reply(i.key.clone())); } if small(ui, if th.resolved { "Reopen" } else { "Resolve" }, Kind::Normal, 24.0, 9.0, on, if on { "" } else { no }).clicked() { me.acts.push(Act::Resolve(i.id.clone(), !th.resolved)); } });
        });
    }
    fn message(&mut self, ui: &mut Ui, i: &Item, m: &Message, menu: bool) {
        let t = self.t; let r = self.head(ui, &m.user_id, &m.author, m.ts, "", 24.0);
        if menu { let q = Rect::from_min_max(pos2(r.right() - 20.0, r.top()), r.max); let b = ui.interact(q, ui.scope_id().with("mn"), Sense::click()); b.widget_info(|| WidgetInfo::labeled(Role::Button, true, "More")); if b.hovered() { ui.painter().rect_filled(q, 6, t.hov); } ui.painter().text(q.center(), Align2::CENTER_CENTER, "…", font(13.0), if b.hovered() { t.ink } else { t.mut_() }); if b.has_focus() { rc_ui::focus_ring(ui.painter(), q, 6); } if b.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("More").clicked() { self.acts.push(Act::Menu(i.id.clone(), m.id.clone(), q.left_bottom())); } }
        if self.edit.as_ref().is_some_and(|e| e.thread == i.key && e.message == m.id) {
            let mut e = self.edit.take().unwrap(); match self.area(ui, "edit", &mut e.text, "Comment") { Key1::Enter => self.acts.push(Act::EditOk), Key1::Esc => { self.acts.push(Act::EditNo); self.leave = true; } Key1::None => {} } *self.edit = Some(e); ui.add_space(5.0);
            ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 6.0; if small(ui, "Save", Kind::Primary, 24.0, 9.0, true, "").clicked() { self.acts.push(Act::EditOk); } if small(ui, "Cancel", Kind::Normal, 24.0, 9.0, true, "").clicked() { self.acts.push(Act::EditNo); } });
        } else { self.text(ui, &m.content, ReviewKind::Comment, &i.id); }
    }
    /// Text box of a card: grows with its text up to 180 px. Enter sends, Shift+Enter starts a new line, Esc leaves.
    fn area(&mut self, ui: &mut Ui, key: &str, x: &mut String, hint: &str) -> Key1 {
        let t = self.t; let id = Id::unique(("rv-box", key)); let foc = ui.memory(|m| m.has_focus(id)); let mut k = Key1::None;
        if foc { // exactly Enter: consume_key would take Shift+Enter too
            let n = ui.input_mut(|i| { let n = i.events.len(); i.events.retain(|e| !matches!(e, Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.is_none())); n - i.events.len() }); if n > 0 { k = Key1::Enter; } }
        let w = ui.available_width(); let r = Frame::new().fill(t.field).stroke(Stroke::new(1.0, if foc { t.acc } else { t.line })).corner_radius(8).inner_margin(Margin::symmetric(8, 5)).show(ui, |ui| { ui.set_width(w - 18.0);
            ScrollArea::vertical().id_salt(key).max_height(168.0).show(ui, |ui| ui.add(TextEdit::multiline(x).id(id).frame(Frame::NONE).margin(Margin::ZERO).font(font(12.5)).desired_rows(1).desired_width(w - 18.0).return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)).hint_text(RichText::new(hint).font(font(12.5)).color(alpha(t.mut_(), 0.7))))).inner }).inner;
        // egui takes the focus away on Esc before we are asked
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) { k = Key1::Esc; }
        if self.focus.as_deref() == Some(key) { r.request_focus(); } if r.has_focus() { self.used = true; } k
    }
}
enum Key1 { None, Enter, Esc }
fn one_line(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }
