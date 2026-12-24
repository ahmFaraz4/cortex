//! The dialog window (`.dlg` over `#ov`) and the form elements of the old app's dialogs, in the sizes of index.html.
use egui::*;
use rc_ui::{alpha, font, font_w, icons, mix, mono, th, Btn, Kind};

/// What a dialog answers every frame. After `Cancel` and `Ok` drop the dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum DlgResult<T> { Open, Cancel, Ok(T) }

/// Widths of `.dlg`, `.dlg.wide`, `.dlg.xwide` and of the small dialogs of Home.
pub const NARROW: f32 = 560.0; pub const WIDE: f32 = 780.0; pub const XWIDE: f32 = 940.0; pub const SMALL: f32 = 440.0;

/// Waker that repaints this window.
pub fn waker(ctx: &Context) -> rc_core::Waker { let c = ctx.clone(); rc_core::Waker::new(move || c.request_repaint()) }

/// A closing dialog fades out for 0.2 s while the app below is usable at once. Call once per frame, after all dialogs.
pub fn ghosts(ctx: &Context) {
    let id = Id::unique("rc-dlg-ghost");
    let Some(g) = ctx.data(|d| d.get_temp::<std::sync::Arc<Ghost>>(id)) else { return };
    let k = ((ctx.input(|i| i.time) - g.t0) / 0.2) as f32;
    if k >= 1.0 { ctx.data_mut(|d| d.remove::<std::sync::Arc<Ghost>>(id)); return; }
    let p = ctx.layer_painter(LayerId::new(Order::Foreground, id));
    let c = ctx.content_rect().center();
    let tr = emath::TSTransform::from_translation(c.to_vec2() + vec2(0.0, 6.0 * k)) * emath::TSTransform::from_scaling(1.0 - 0.03 * k) * emath::TSTransform::from_translation(-c.to_vec2());
    for (i, s) in g.shapes.iter().enumerate() {
        let mut s = s.clone(); epaint::shape_transform::adjust_colors(&mut s.shape, move |c| *c = c.gamma_multiply(1.0 - k));
        if i > 0 { s.transform(tr); }   // the first shape is the backdrop
        p.with_clip_rect(s.clip_rect).add(s.shape);
    }
    ctx.request_repaint();
}
struct Ghost { t0: f64, shapes: Vec<epaint::ClippedShape> }

/// What happened to the window itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Closing { /// Esc while this dialog is the top one and no list is open
    pub esc: bool, /// click on the dimmed background
    pub outside: bool }
impl Closing { pub fn any(self) -> bool { self.esc || self.outside } }

/// Inside of an open dialog: call `head`, `body`, `foot` in this order.
pub struct Dlg<'u> { pub ui: &'u mut Ui, max_h: f32, w: f32, key: Id, pub fresh: bool }
/// Shows a dialog. `add` returns true when the dialog closes now (starts the fade). `fresh` in [`Dlg`] is true in the first
/// two frames: set the keyboard focus then.
pub fn show(ctx: &Context, id: &str, width: f32, add: impl FnOnce(&mut Dlg) -> bool) -> (bool, Closing) {
    let t = th(ctx); let id = Id::unique(("rc-dlg", id)); let still = ctx.global_style().animation_time == 0.0;
    let (now, frame) = (ctx.input(|i| i.time), ctx.cumulative_frame_nr());
    // (opened at, first and last frame shown): a gap means that it was opened again. The first frame only measures the size and
    // its fields cannot take the focus, so the second one is fresh too.
    let (t0, f0) = match ctx.data(|d| d.get_temp::<(f64, u64, u64)>(id)) { Some((t0, f0, f)) if f + 1 >= frame => (t0, f0), _ => (now, frame) }; let fresh = frame <= f0 + 1;
    ctx.data_mut(|d| d.insert_temp(id, (t0, f0, frame))); if fresh { ctx.request_repaint(); }
    let k = if still { 1.0 } else { ((now - t0) / 0.26).min(1.0) as f32 }; if k < 1.0 { ctx.request_repaint(); }
    let scr = ctx.content_rect(); let w = width.min(scr.width() - 40.0); let radius = if width <= SMALL { 16 } else { 20 };
    let popup = Popup::is_any_open(ctx);
    let m = Modal::new(id).backdrop_color(Color32::from_rgba_unmultiplied(8, 9, 22, (if width <= SMALL { 0.32 } else { 0.45 } * 255.0 * k) as u8)).frame(Frame::NONE).show(ctx, |ui| {
        ui.set_opacity(k.sqrt());
        // spring of the old app: overshoots a little
        let s = 0.94 + 0.06 * (1.0 - (1.0 - k).powi(3)) + 0.012 * (k * std::f32::consts::PI).sin() * k; let c = scr.center().to_vec2();
        let tr = if k < 1.0 { emath::TSTransform::from_translation(c + vec2(0.0, 8.0 * (1.0 - k).powi(2))) * emath::TSTransform::from_scaling(s) * emath::TSTransform::from_translation(-c) } else { Default::default() };
        ui.with_visual_transform(tr, |ui| Frame::new().fill(t.panel).stroke(Stroke::new(1.0, t.line2)).corner_radius(radius).shadow(t.shadow(t.sh3)).show(ui, |ui| {
            ui.set_width(w - 2.0); ui.spacing_mut().item_spacing = Vec2::ZERO;
            // otherwise the content gets last frame's height and a list that has just loaded grows by 30 px per frame
            ui.set_max_height((scr.height() * 0.9).round() - 2.0);
            let mut d = Dlg { ui, max_h: (scr.height() * 0.9).round() - 2.0, w: w - 2.0, key: id, fresh };
            add(&mut d)
        }).inner).inner
    });
    let cl = Closing { outside: m.backdrop_response.clicked() && !fresh, esc: m.is_top_modal && !popup && !fresh && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) };
    (m.inner, cl)
}
/// Starts the closing fade of the dialog `id` with what it has painted in this frame.
pub fn fade_out(ctx: &Context, id: &str) {
    if ctx.global_style().animation_time == 0.0 { return; }
    let layer = LayerId::new(Order::Foreground, Id::unique(("rc-dlg", id)));
    let shapes: Vec<_> = ctx.graphics(|g| g.get(layer).map(|l| l.all_entries().filter(|s| !matches!(s.shape, Shape::Noop)).cloned().collect()).unwrap_or_default());
    if !shapes.is_empty() { let t0 = ctx.input(|i| i.time); ctx.data_mut(|d| d.insert_temp(Id::unique("rc-dlg-ghost"), std::sync::Arc::new(Ghost { t0, shapes }))); ctx.request_repaint(); }
}
/// `show` for the usual case: the dialog decides on a result, closing adds the fade.
pub fn run<T>(ctx: &Context, id: &str, width: f32, add: impl FnOnce(&mut Dlg) -> DlgResult<T>, cancel_on: impl FnOnce(Closing) -> bool) -> DlgResult<T> {
    let mut r = DlgResult::Open;
    let (_, c) = show(ctx, id, width, |d| { r = add(d); false });
    if matches!(r, DlgResult::Open) && cancel_on(c) { r = DlgResult::Cancel; }
    if !matches!(r, DlgResult::Open) { fade_out(ctx, id); }
    r
}

/// A button of the footer.
pub struct B<'a> { text: &'a str, kind: Kind, enabled: bool, left: bool, tip: &'a str, focus: bool, h: f32 }
impl<'a> B<'a> {
    pub fn new(text: &'a str) -> Self { B { text, kind: Kind::Normal, enabled: true, left: false, tip: "", focus: false, h: 31.5 } }
    pub fn pri(text: &'a str) -> Self { B { kind: Kind::Primary, ..B::new(text) } }
    pub fn ghost(text: &'a str) -> Self { B { kind: Kind::Ghost, ..B::new(text) } }
    /// at the left edge
    pub fn left(mut self) -> Self { self.left = true; self }
    pub fn enabled(mut self, e: bool) -> Self { self.enabled = e; self }
    pub fn tip(mut self, t: &'a str) -> Self { self.tip = t; self }
    /// as high as a text field
    pub fn tall(mut self) -> Self { self.h = 36.0; self }
    /// takes the keyboard focus when the dialog opens (Enter presses it)
    pub fn focus(mut self) -> Self { self.focus = true; self }
}
const PAD: f32 = 22.0;
impl Dlg<'_> {
    /// Title and muted text below it.
    pub fn head(&mut self, title: &str, sub: &str) {
        self.ui.add_space(20.0);
        self.pad(|ui| { para(ui, title, font_w(19.0, 700), th(ui.ctx()).ink, 27.5); });
        self.ui.add_space(4.0);
        if !sub.is_empty() { self.pad(|ui| { para(ui, sub, font(12.5), th(ui.ctx()).mut_(), 18.0); }); self.ui.add_space(8.0); }
    }
    fn pad<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R { let w = self.w; Frame::NONE.inner_margin(Margin::symmetric(PAD as i8, 0)).show(self.ui, |ui| { ui.set_width(w - 2.0 * PAD); add(ui) }).inner }
    /// Content; scrolls when the dialog would be higher than 90 % of the window. `below`: height of what follows (footer 59.5).
    pub fn body<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R { self.scroll("bd", self.max_h - self.ui.min_rect().height() - 60.0, Margin { left: PAD as i8, right: PAD as i8, top: 8, bottom: 16 }, add) }
    pub fn scroll<R>(&mut self, salt: &str, max: f32, m: Margin, add: impl FnOnce(&mut Ui) -> R) -> R {
        let w = self.ui.available_width().min(self.w); let key = self.key.with(salt.to_string());
        let fresh = self.fresh;
        self.ui.scope_builder(UiBuilder::new().id_salt(key), |ui| {
            let mut a = ScrollArea::vertical().max_height(max).auto_shrink([false, true]); if fresh { a = a.vertical_scroll_offset(0.0); }
            a.show(ui, |ui| Frame::NONE.inner_margin(m).show(ui, |ui| { ui.set_width(w - m.sum().x); ui.spacing_mut().item_spacing = Vec2::ZERO; add(ui) }).inner).inner
        }).inner
    }
    /// Buttons, left to right. Returns the index of the clicked one.
    pub fn foot(&mut self, btns: &[B]) -> Option<usize> { let (w, fresh) = (self.w, self.fresh); self.ui.add_space(12.0); let r = self.pad(|ui| buttons(ui, btns, w - 2.0 * PAD, fresh)); self.ui.add_space(16.0); r }
}
/// A row of buttons, right-aligned except those marked `left()`.
pub fn buttons(ui: &mut Ui, btns: &[B], w: f32, fresh: bool) -> Option<usize> {
    let mut hit = None;
    let width = |b: &B| ui.painter().layout_no_wrap(b.text.into(), if b.kind == Kind::Primary { font_w(13.5, 600) } else { font(13.5) }, Color32::WHITE).size().x + 26.0;
    let ws: Vec<f32> = btns.iter().map(width).collect(); let sum = |l: bool| btns.iter().zip(&ws).filter(|(b, _)| b.left == l).map(|(_, w)| w + 8.0).sum::<f32>();
    let gap = (w - sum(true) - sum(false) + 8.0).max(0.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO; let mut right = false;
        for (i, b) in btns.iter().enumerate() {
            if !b.left && !right { right = true; ui.add_space(gap); }
            let mut r = Btn::new(b.text).kind(b.kind).enabled(b.enabled).height(b.h).min_width(ws[i]).show(ui);
            r.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled, b.text));
            if !b.tip.is_empty() { r = r.on_hover_text(b.tip); }
            if b.focus && fresh { r.request_focus(); }
            if r.clicked() && b.enabled { hit = Some(i); }
            if i + 1 < btns.len() { ui.add_space(8.0); }
        }
    });
    hit
}

/// Wrapped text with a fixed line height. `*bold*` parts are set in weight 600.
pub fn para(ui: &mut Ui, s: &str, f: FontId, c: Color32, line: f32) -> Response { para_colored(ui, &[(s, c)], f, line) }
pub fn para_colored(ui: &mut Ui, parts: &[(&str, Color32)], f: FontId, line: f32) -> Response {
    let mut j = text::LayoutJob::default(); j.wrap.max_width = ui.available_width();
    for (s, c) in parts { for (i, x) in s.split('*').enumerate() { if !x.is_empty() { j.append(x, 0.0, TextFormat { font_id: if i % 2 == 1 { font_w(f.size, 700) } else { f.clone() }, color: *c, line_height: Some(line), valign: Align::Center, ..Default::default() }); } } }
    ui.label(j)
}
/// `.hint`: small muted explanation.
pub fn hint(ui: &mut Ui, s: &str) -> Response { let c = th(ui.ctx()).mut_(); para(ui, s, font(11.5), c, 16.7) }
/// `<h3>`: section heading in capitals.
pub fn h3(ui: &mut Ui, s: &str, top: f32) {
    ui.add_space(top); let c = th(ui.ctx()).mut_();
    ui.label(RichText::new(s.to_uppercase()).font(font_w(11.0, 700)).color(c).extra_letter_spacing(0.77).line_height(Some(16.0))); ui.add_space(10.0);
}
/// The last label names the list below it for screen readers.
fn name_id() -> Id { Id::unique("rc-dlg-label") }
/// `.fld > label`
pub fn label(ui: &mut Ui, s: &str) { let n = s.to_string(); ui.data_mut(|d| d.insert_temp(name_id(), n)); let c = th(ui.ctx()).mut_(); para(ui, s, font_w(12.0, 600), c, 17.4); ui.add_space(5.0); }
/// `.fld` with a checkbox before its label.
pub fn check_label(ui: &mut Ui, on: &mut bool, s: &str) -> Response { let n = s.to_string(); ui.data_mut(|d| d.insert_temp(name_id(), n)); let c = th(ui.ctx()).mut_(); ui.add_space(8.0); let r = check_f(ui, on, s, "", font_w(12.0, 600), c); ui.add_space(8.0); r }
/// `.fld`: label and element, 12 px below.
pub fn fld<R>(ui: &mut Ui, l: &str, add: impl FnOnce(&mut Ui) -> R) -> R { label(ui, l); let r = add(ui); ui.add_space(12.0); r }
/// `.grid2`: two equal columns, 14 px apart.
pub fn grid2<R>(ui: &mut Ui, gap: f32, add: impl FnOnce(&mut Ui, &mut Ui) -> R) -> R {
    ui.scope(|ui| { ui.spacing_mut().item_spacing.x = gap; ui.columns(2, |c| { let (a, b) = c.split_at_mut(1); for u in [&mut a[0], &mut b[0]] { u.spacing_mut().item_spacing = Vec2::ZERO; } add(&mut a[0], &mut b[0]) }) }).inner
}
/// `.inp` around a `TextEdit`, exactly `w` wide.
fn field(ui: &mut Ui, e: TextEdit, w: f32) -> Response {
    let t = th(ui.ctx()); let bg = ui.painter().add(Shape::Noop);
    let r = ui.scope(|ui| ui.add(e.frame(Frame::NONE.inner_margin(Margin::symmetric(12, 9))).desired_width(w))).inner; let foc = r.has_focus();
    let mut v = vec![Shape::from(epaint::RectShape::new(r.rect, 10, t.field, Stroke::new(1.0, if foc { alpha(t.acc, 0.6) } else { t.line }), StrokeKind::Inside))];
    if foc { v.push(epaint::RectShape::stroke(r.rect.expand(1.5), 11, Stroke::new(3.0, alpha(t.acc, 0.22)), StrokeKind::Middle).into()); }
    ui.painter().set(bg, Shape::Vec(v));
    if let Some(n) = ui.data(|d| d.get_temp::<String>(name_id())) { ui.ctx().accesskit_node_builder(r.id, |b| b.set_label(n)); } r
}
/// Text field, full width.
pub fn inp(ui: &mut Ui, id: &str, text: &mut String, hint: &str) -> Response { let w = ui.available_width(); inp_w(ui, id, text, hint, w, true) }
pub fn inp_w(ui: &mut Ui, id: &str, text: &mut String, hint: &str, w: f32, enabled: bool) -> Response {
    let c = th(ui.ctx()).mut_();
    let e = TextEdit::singleline(text).id(Id::unique(("rc-inp", id))).hint_text(RichText::new(hint).color(alpha(c, 0.58)).font(font(14.0))).font(font(14.0)).interactive(enabled);
    field(ui, e.min_size(vec2(0.0, 36.0)), w)
}
pub fn area(ui: &mut Ui, id: &str, text: &mut String, hint: &str, rows: usize, enabled: bool) -> Response {
    let w = ui.available_width(); let c = th(ui.ctx()).mut_();
    field(ui, TextEdit::multiline(text).id(Id::unique(("rc-inp", id))).hint_text(RichText::new(hint).color(alpha(c, 0.58))).font(font(14.0)).desired_rows(rows).min_size(vec2(0.0, 18.0 + 20.0 * rows as f32)).interactive(enabled), w)
}
/// The id of [`inp`] / [`area`], for focus and selection.
pub fn inp_id(id: &str) -> Id { Id::unique(("rc-inp", id)) }
/// Focuses a field and selects all of its text.
pub fn select_all(ctx: &Context, id: &str, text: &str) {
    let id = inp_id(id); let mut s = text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    s.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(text.chars().count())))); s.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}
pub fn focus(ctx: &Context, id: &str) { ctx.memory_mut(|m| m.request_focus(inp_id(id))); }
/// `.search`: field with round corners. `icon` = magnifier inside (Home).
pub fn search(ui: &mut Ui, id: &str, text: &mut String, hint: &str, w: f32) -> Response { inp_w(ui, id, text, hint, w, true) }
/// `<select>`, 36 px high.
pub fn select<V: PartialEq + Clone>(ui: &mut Ui, id: &str, cur: &mut V, opts: &[(V, &str)]) -> bool {
    let t = th(ui.ctx()); let w = ui.available_width(); let mut ch = false;
    let label = opts.iter().find(|o| o.0 == *cur).map_or("", |o| o.1);
    ui.scope(|ui| {
        { let v = &mut ui.visuals_mut().widgets; for x in [&mut v.inactive, &mut v.hovered, &mut v.active, &mut v.open] { x.weak_bg_fill = t.field; x.bg_stroke.color = t.line; } }
        ui.spacing_mut().interact_size.y = 36.0; ui.spacing_mut().button_padding.x = 15.0; ui.spacing_mut().icon_width = 12.0;
        let name = ui.data(|d| d.get_temp::<String>(name_id())).unwrap_or_default();
        let r = ComboBox::from_id_salt(Id::unique(("rc-sel", id))).width(w).truncate().selected_text(RichText::new(label).font(font(14.0)))
            .icon(|ui, r, _, _| icons::icon_at(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(13.0)), r#"<path d="m5 8.5 7 7 7-7" stroke-width="3"/>"#, th(ui.ctx()).ink))
            .show_ui(ui, |ui| { ui.spacing_mut().interact_size.y = 28.0; ui.spacing_mut().item_spacing.y = 2.0;
                for (v, l) in opts { if ui.selectable_label(v == cur, RichText::new(*l).font(font(13.5))).clicked() && v != cur { *cur = v.clone(); ch = true; } } });
        r.response.widget_info(|| { let mut i = WidgetInfo::labeled(Role::ComboBox, true, &name); i.current_text_value = Some(label.into()); i });
    });
    ch
}
/// Checkbox in the accent colour; `more` follows after a dash. Returns true on a change.
pub fn check(ui: &mut Ui, on: &mut bool, text: &str, more: &str) -> bool { check_f(ui, on, text, more, font(13.5), th(ui.ctx()).ink).changed() }
pub fn check_f(ui: &mut Ui, on: &mut bool, text: &str, more: &str, f: FontId, c: Color32) -> Response {
    let t = th(ui.ctx()); let w = ui.available_width() - 26.0;
    let mut j = text::LayoutJob::default(); j.wrap.max_width = w; let lh = Some((f.size * 1.45).round());
    for (s, col) in [(text.to_string(), c), (if more.is_empty() { String::new() } else { format!(" — {more}") }, c)] { if !s.is_empty() { j.append(&s, 0.0, TextFormat { font_id: f.clone(), color: col, line_height: lh, ..Default::default() }); } }
    let g = ui.painter().layout_job(j);
    let (r, mut resp) = ui.allocate_exact_size(vec2(26.0 + g.size().x, g.size().y.max(19.0)), Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *on, text));
    let b = Rect::from_min_size(pos2(r.left() + 4.0, r.top() + (lh.unwrap_or(19.0).max(19.0) - 15.0) / 2.0), Vec2::splat(15.0));
    let hv = ui.ctx().animate_bool_with_time(resp.id, *on, 0.12);
    ui.painter().rect(b, 3, mix(t.acc, t.field, hv), Stroke::new(1.0, mix(t.acc, t.mut_(), hv)), StrokeKind::Inside);
    if hv > 0.0 { icons::icon_at(ui.painter(), b.shrink(1.0), r#"<path d="m5 12.5 4.5 4.5L19 7.5" stroke-width="3.4"/>"#, alpha(t.accink, hv)); }
    if resp.has_focus() { rc_ui::focus_ring(ui.painter(), b, 3); }
    ui.painter().galley(pos2(r.left() + 26.0, r.top() + (r.height() - g.size().y) / 2.0), g, c);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
/// `<input type=range>` in the accent colour, arrows change by one step. Returns true on a change.
pub fn range(ui: &mut Ui, id: &str, v: &mut f64, min: f64, max: f64, step: f64, w: f32) -> bool {
    let t = th(ui.ctx()); let (r, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
    let resp = ui.interact(r, Id::unique(("rc-range", id)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    let bar = Rect::from_center_size(r.center(), vec2(w - 4.0, 8.0)); let inner = bar.x_range().shrink(6.0); let old = *v;
    let snap = |x: f64| ((x - min) / step).round() * step + min;
    if let Some(p) = resp.interact_pointer_pos() { *v = snap(min + (max - min) * f64::from(((p.x - inner.min) / inner.span()).clamp(0.0, 1.0))); resp.request_focus(); }
    if resp.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
        let d = ui.input(|i| (i.num_presses(Key::ArrowRight) + i.num_presses(Key::ArrowUp)) as f64 - (i.num_presses(Key::ArrowLeft) + i.num_presses(Key::ArrowDown)) as f64);
        if d != 0.0 { *v = snap(*v + d * step); }
        rc_ui::focus_ring(ui.painter(), bar, 4);
    }
    *v = v.clamp(min, max);
    let x = inner.min + inner.span() * ((*v - min) / (max - min)) as f32; let p = ui.painter();
    p.rect(bar, 4, mix(t.mut_(), t.panel, 0.18), Stroke::new(1.0, mix(t.mut_(), t.panel, 0.6)), StrokeKind::Inside);
    p.rect_filled(Rect::from_min_max(bar.min, pos2(x, bar.bottom())), 4, t.acc);
    p.circle_filled(pos2(x, bar.center().y), if resp.is_pointer_button_down_on() { 8.0 } else { 7.5 }, t.acc);
    resp.widget_info(|| WidgetInfo::slider(true, *v, id));
    *v != old
}
/// `box-shadow:var(--glow)` around a chosen card.
pub fn glow(p: &Painter, r: Rect, radius: u8) { let t = th(p.ctx()); p.add(Shadow { offset: [0, 6], blur: 22, spread: 0, color: alpha(t.acc, 0.24) }.as_shape(r, CornerRadius::same(radius))); p.rect_stroke(r, radius, Stroke::new(1.0, alpha(t.acc, 0.38)), StrokeKind::Outside); }
/// `.seg`: radio buttons as cards. Returns true on a change.
pub fn seg<V: PartialEq + Clone>(ui: &mut Ui, cur: &mut V, opts: &[(V, String, String)]) -> bool {
    let t = th(ui.ctx()); let mut ch = false;
    ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (v, l, tip) in opts {
            let on = v == cur; let g = ui.painter().layout_no_wrap(l.clone(), font(13.0), t.ink);
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 28.0, 37.0), Sense::click());
            resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, l));
            let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.2); let q = r.translate(vec2(0.0, -h)); let p = ui.painter();
            if on { glow(p, q, 11); } else if h > 0.0 { p.add(Shadow { offset: [0, 1], blur: 2, spread: 0, color: alpha(t.sh1.2, h) }.as_shape(q, CornerRadius::same(11))); }
            p.rect(q, 11, if on { t.panel } else { t.raise }, Stroke::NONE, StrokeKind::Inside); if on { p.rect_filled(q, 11, t.sel); }
            p.rect_stroke(q, 11, Stroke::new(1.0, if on { t.acc } else { t.line }), StrokeKind::Inside);
            if resp.has_focus() { rc_ui::focus_ring(p, q, 11); }
            p.galley(pos2(q.left() + 14.0, q.center().y - g.size().y / 2.0), g, t.ink);
            if resp.clicked() && !on { *cur = v.clone(); ch = true; }
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand); if !tip.is_empty() { resp.on_hover_text(tip); }
        } });
    ch
}
/// `.tools` / `.codeprev`: text in a box, monospace.
pub fn code_box(ui: &mut Ui, s: &str, size: f32, wrap: bool) {
    let t = th(ui.ctx()); let w = ui.available_width();
    Frame::new().fill(t.field).corner_radius(10).inner_margin(Margin::symmetric(11, 9)).show(ui, |ui| { ui.set_width(w - 22.0);
        let one = |ui: &mut Ui| { let mut j = text::LayoutJob::default(); j.wrap.max_width = if wrap { w - 22.0 } else { f32::INFINITY }; j.append(s.trim_end(), 0.0, TextFormat { font_id: mono(size), color: t.mut_(), line_height: Some((size * 1.5).round()), ..Default::default() }); ui.add(if wrap { Label::new(j) } else { Label::new(j).extend() }); };
        if wrap { one(ui); } else { ScrollArea::horizontal().id_salt("code").show(ui, |ui| one(ui)); } });
}
/// One button inside the content.
pub fn btn(ui: &mut Ui, b: B) -> bool { let w = ui.painter().layout_no_wrap(b.text.into(), if b.kind == Kind::Primary { font_w(13.5, 600) } else { font(13.5) }, Color32::WHITE).size().x + 26.0; buttons(ui, &[B { left: true, ..b }], w, false).is_some() }
/// `.locrow`: text on the left, buttons on the right. Returns the clicked button.
pub fn row(ui: &mut Ui, s: &str, c: Color32, btns: &[B]) -> Option<usize> {
    let w = ui.available_width(); let y = ui.cursor().top(); let r = buttons(ui, btns, w, false);
    let g = rc_ui::elided(ui.painter(), s, font(11.5), c, w * 0.62); ui.painter().galley(pos2(ui.min_rect().left(), y + 16.0 - g.size().y / 2.0), g, c); r
}
