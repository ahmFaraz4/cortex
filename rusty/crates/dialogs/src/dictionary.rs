//! "My dictionary" (`dictDlg`): the user's own words. Every change is stored at once by `Lang`.
use crate::frame::{self, DlgResult, B};
use egui::*;
use rc_lang::Lang;
use rc_ui::{font, th};

#[derive(Default)]
pub struct DictDlg { add: String, q: String, words: Vec<String>, rev: Option<u64> }
impl DictDlg {
    /// `Ok(())` and `Cancel` both just close it.
    pub fn ui(&mut self, ctx: &Context, lang: &Lang) -> DlgResult<()> {
        if self.rev != Some(lang.rev()) { self.rev = Some(lang.rev()); self.words = lang.user_words(); }
        let (add, q, words) = (&mut self.add, &mut self.q, &self.words); let mut remove = None;
        let r = frame::run(ctx, "dict", frame::NARROW, |d| {
            d.head("My dictionary", "Words here are never underlined or autocorrected and are offered as suggestions. Stored in ~/RustyCortex/dictionary.txt.");
            if d.fresh { frame::focus(ctx, "dict-add"); }
            d.body(|ui| {
                let w = ui.available_width(); let mut go = false;
                ui.horizontal_top(|ui| {
                    let r = frame::inp_w(ui, "dict-add", add, "Add a word, e.g. Dosimetrie or Bestrahlungsplanung", w - 58.0, true); go = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    ui.add_space(6.0); go |= ui.vertical(|ui| { ui.add_space(2.0); frame::btn(ui, B::pri("Add")) }).inner;
                });
                if go && !add.trim().is_empty() { lang.add_user_word(add); add.clear(); frame::focus(ctx, "dict-add"); }
                ui.add_space(10.0); frame::search(ui, "dict-q", q, "Search", w); ui.add_space(10.0);
                let f = q.to_lowercase(); let l: Vec<&String> = words.iter().filter(|x| x.contains(&f)).collect();
                if l.is_empty() { frame::hint(ui, "No words yet."); }
                ScrollArea::vertical().id_salt("dict").max_height(260.0).auto_shrink([false, true]).show(ui, |ui| rows(ui, &l, w - 8.0, &mut remove));
            });
            if d.foot(&[B::pri("Done")]).is_some() { DlgResult::Ok(()) } else { DlgResult::Open }
        }, |c| c.any());
        if let Some(w) = remove { lang.remove_user_word(&w); } r
    }
}
/// The words as chips. Thousands of words are possible, so only the visible lines are drawn.
fn rows(ui: &mut Ui, l: &[&String], w: f32, remove: &mut Option<String>) {
    let t = th(ui.ctx()); let (h, gap) = (24.0, 6.0); let mut lines: Vec<(f32, Vec<(&String, f32)>)> = vec![];
    for s in l {
        // the width of a very long word is measured, that of the others too: galleys are cached by egui
        let cw = (ui.painter().layout_no_wrap(s.to_string(), font(12.5), t.ink).size().x + 37.0).min(w);
        match lines.last_mut() { Some((x, v)) if *x + gap + cw <= w => { *x += gap + cw; v.push((s, cw)); } _ => lines.push((cw, vec![(s, cw)])) }
    }
    let (r, _) = ui.allocate_exact_size(vec2(w, lines.len() as f32 * (h + gap)), Sense::hover()); let clip = ui.clip_rect();
    for (i, (_, line)) in lines.iter().enumerate() {
        let y = r.top() + i as f32 * (h + gap); if y > clip.bottom() || y + h < clip.top() { continue; } let mut x = r.left();
        for (s, cw) in line {
            let c = Rect::from_min_size(pos2(x, y), vec2(*cw, h)); x += cw + gap; let p = ui.painter().clone(); p.rect(c, 12, t.raise, Stroke::new(1.0, t.line), StrokeKind::Inside);
            let g = rc_ui::elided(&p, s, font(12.5), t.ink, cw - 37.0 + 0.5); p.galley(pos2(c.left() + 11.0, c.center().y - g.size().y / 2.0), g, t.ink);
            let b = Rect::from_center_size(pos2(c.right() - 15.0, c.center().y), Vec2::splat(18.0)); let q = ui.interact(b, Id::unique(("dict-x", s)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            q.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Remove {s}")));
            if q.hovered() { p.rect_filled(b, 9, t.hov); } rc_ui::icon_at(&p, b.shrink(3.0), rc_ui::icons::CLOSE, if q.hovered() { t.err } else { t.mut_() }); if q.has_focus() { rc_ui::focus_ring(&p, b, 9); }
            if q.clicked() { *remove = Some(s.to_string()); } q.on_hover_text("Remove");
        }
    }
}
