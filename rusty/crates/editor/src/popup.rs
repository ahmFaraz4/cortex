//! The list of suggestions under the caret.
use crate::{cards, view::EditorView, EditorCx};
use egui::{text::LayoutJob, *};
use rc_lang::{Completion, Doc, HoverTarget, Kind};
use rc_text::{Buffer, Sel};
use rc_ui::{code_w, elided, font, th};

const ROW: f32 = 28.25;
/// Open list with its scroll position and the preview card of the selected \ref or \cite entry.
pub(crate) struct Ac { pub c: Completion, scroll: f32, shown: usize, card: Option<u64>, opened: f64, unfocused: Option<f64>, lang_rev: u64, rev: u64 }

impl EditorView {
    /// The suggestion list is open.
    pub fn popup_open(&self) -> bool { self.ac.is_some() }
    pub fn close_popup(&mut self) { self.ac = None; }
    /// Asks for suggestions for the text before the caret.
    pub(crate) fn ac_update(&mut self, buf: &mut Buffer, cx: &EditorCx, now: f64) {
        let force = std::mem::take(&mut self.ac_force); self.ac_pend = false;
        let Some(lang) = cx.lang.filter(|_| buf.sel.is_empty() && !cx.read_only) else { self.ac = None; return };
        let old = self.ac.take(); let Some(c) = lang.complete(Doc { lines: buf.lines(), caret: buf.sel.head }, force, old.as_ref().map(|o| &o.c)) else { return };
        let (scroll, shown, card, opened) = old.map_or((0.0, usize::MAX, None, now), |o| if c.kept { (o.scroll, o.shown, o.card, o.opened) } else { (o.scroll, usize::MAX, None, o.opened) });
        self.ac = Some(Ac { c, scroll, shown, card, opened, unfocused: None, lang_rev: lang.rev(), rev: buf.rev() });
    }
    pub(crate) fn ac_accept(&mut self, buf: &mut Buffer, tab: usize, i: Option<usize>) {
        let Some(a) = self.ac.take() else { return }; let Some(r) = a.c.accept(i.unwrap_or(a.c.sel), Doc { lines: buf.lines(), caret: buf.sel.head }, tab) else { return };
        buf.break_undo(); crate::edit::replace(buf, r.from, r.to, &r.text, Some(Sel::caret(r.caret))); buf.break_undo(); self.ac_pend = r.reopen; self.quiet = !r.reopen; self.goal = None; self.reveal = true;
    }
    /// Keys while the list is open; `true`: handled.
    pub(crate) fn ac_key(&mut self, k: Key, m: Modifiers, buf: &mut Buffer, tab: usize) -> bool {
        let Some(a) = &mut self.ac else { return false };
        match k {
            Key::ArrowDown => a.c.next(), Key::ArrowUp => a.c.prev(),
            Key::Tab if !m.shift && !m.command => self.ac_accept(buf, tab, None),
            Key::Enter if !m.shift && !m.command && a.c.enter_accepts() => self.ac_accept(buf, tab, None),
            Key::Escape => self.ac = None,
            Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Enter => { self.ac = None; return false; }
            _ => return false,
        }
        true
    }
    /// Draws the list; returns true if an entry was clicked (the text has changed).
    pub(crate) fn ac_ui(&mut self, ui: &Ui, buf: &mut Buffer, cx: &EditorCx, tab: usize, adv: &dyn Fn(char) -> f32) -> bool {
        let ctx = ui.ctx().clone(); let now = ui.input(|i| i.time); let focus = self.had_focus;
        let Some(a) = &mut self.ac else { return false };
        if focus { a.unfocused = None; } else { let s = *a.unfocused.get_or_insert(now); if now - s > 0.12 { self.ac = None; return false; } ctx.request_repaint_after_secs(0.05); }
        if a.rev != buf.rev() { self.ac = None; return false; }
        if let Some(l) = cx.lang && l.rev() != a.lang_rev { self.ac_update(buf, cx, now); if self.ac.is_none() { return false; } }
        let caret = self.caret_rect(buf, buf.sel.head, adv); let ppp = self.g.ppp; let t = th(&ctx); let a = self.ac.as_mut().unwrap(); let c = &a.c; let p = ui.painter();
        // ---- texts and size
        let mono = code_w(12.5, 400); let bold = code_w(12.5, 700); let any = c.items.iter().any(|i| i.num.is_some()); let numw = if any { c.items.iter().filter_map(|i| i.num.as_ref()).map(|n| p.layout_no_wrap(n.clone(), bold.clone(), t.acc).size().x).fold(3.2 * 7.5, f32::max) + 8.0 } else { 0.0 };
        let label = |s: &str| { let mut j = LayoutJob::default(); let f = |f: &FontId, c| TextFormat::simple(f.clone(), c); let low = s.to_lowercase();
            match low.find(&c.typed.to_lowercase()).filter(|i| !c.typed.is_empty() && low.len() == s.len() && s.is_char_boundary(*i) && s.is_char_boundary(i + c.typed.len())) { Some(i) => { let e = i + c.typed.len(); j.append(&s[..i], 0.0, f(&mono, t.ink)); j.append(&s[i..e], 0.0, f(&bold, t.acc)); j.append(&s[e..], 0.0, f(&mono, t.ink)); } None => j.append(s, 0.0, f(&mono, t.ink)) }
            j.wrap.max_rows = 1; j.wrap.break_anywhere = true; j };
        let rows: Vec<(LayoutJob, f32, f32)> = c.items.iter().map(|i| { let j = label(&i.label); let w = p.layout_job(j.clone()).size().x; let d = if i.desc.is_empty() { 0.0 } else { p.layout_no_wrap(i.desc.clone(), font(11.0), t.mut_()).size().x.clamp(70.0, 260.0) + 12.0 }; (j, w, d) }).collect();
        let hint = p.layout_no_wrap(c.hint().into(), font(10.5), t.mut_()); let win = ctx.content_rect();
        let inner = rows.iter().map(|r| r.1 + r.2 + numw + 18.0).fold(hint.size().x + 16.0, f32::max); let body = rows.len() as f32 * ROW + 3.0 + 1.0 + 5.0 + 13.0 + 2.0;
        let h = (body + 12.0).min(290.0); let scrolls = body + 12.0 > 290.0; let w = (inner + 12.0 + if scrolls { 11.0 } else { 0.0 }).clamp(230.0, 460.0); let view = h - 2.0; let max = (body + 10.0 - view).max(0.0);
        if a.shown != c.sel {   // only when the selection moved
            a.shown = c.sel; let y = 5.0 + c.sel as f32 * ROW; if y < a.scroll { a.scroll = y; } else if y + ROW > a.scroll + view { a.scroll = y + ROW - view; }
            if c.sel == 0 { a.scroll = 0.0; }
            a.card = cx.previews.and_then(|pr| { let i = &c.items[c.sel]; let k = match c.kind { Kind::Ref => HoverTarget::Label(i.ins.clone()), Kind::Cite => HoverTarget::Cite(i.ins.clone()), _ => return None }; Some(pr.request(&k, cx.file, buf.text())) });
        }
        let mut y = caret.bottom() + 4.0; if y + h > win.bottom() - 8.0 { y = caret.top() - h - 4.0; } let x = (caret.left() - 6.0).min(win.right() - w - 8.0).max(win.left() + 8.0);
        let rect = Rect::from_min_size(pos2((x * ppp).round() / ppp, (y * ppp).round() / ppp), vec2(w, h)); let mut hit = None; let (sel, card) = (c.sel, a.card); let k = ((now - a.opened) / 0.16).clamp(0.0, 1.0) as f32; if k < 1.0 { ctx.request_repaint(); }
        let nums: Vec<Option<String>> = c.items.iter().map(|i| i.num.clone()).collect(); let descs: Vec<String> = c.items.iter().map(|i| i.desc.clone()).collect(); let scroll = &mut a.scroll;
        Area::new(self.id.with("ac")).order(Order::Foreground).fixed_pos(rect.min).constrain(false).show(&ctx, |ui| {
            ui.multiply_opacity(k); let r = ui.allocate_rect(rect, Sense::click()); let p = ui.painter(); p.add(t.shadow(t.sh2).as_shape(rect, 12.0)); p.rect(rect, 12.0, t.raise, Stroke::new(1.0, t.line2), StrokeKind::Inside);
            if r.contains_pointer() { *scroll -= ui.input(|i| i.smooth_scroll_delta().y); } *scroll = scroll.clamp(0.0, max);
            let q = p.with_clip_rect(rect.shrink(1.0)); let right = rect.right() - 6.0 - if scrolls { 11.0 } else { 0.0 }; let mut y = rect.top() + 6.0 - *scroll; let ptr = r.hover_pos();
            for (i, (j, lw, d)) in rows.into_iter().enumerate() {
                let rr = Rect::from_min_max(pos2(rect.left() + 6.0, y), pos2(right, y + ROW)); y += ROW; if rr.bottom() < rect.top() || rr.top() > rect.bottom() { continue; }
                if i == sel { q.rect_filled(rr, 8.0, t.sel); } if ptr.is_some_and(|p| rr.contains(p)) { ctx_hand(ui); if r.is_pointer_button_down_on() || r.clicked() { hit = Some(i); } }
                let mut x = rr.left() + 9.0; let cy = rr.center().y; if any { if let Some(n) = &nums[i] { let g = q.layout_no_wrap(n.clone(), bold.clone(), t.acc); q.galley(pos2(x + numw - 8.0 - g.size().x, cy - g.size().y / 2.0), g, t.acc); } x += numw; }
                let room = rr.right() - 9.0 - x; let dw = d.min((room - lw).max(82.0f32.min(d))); let mut j = j; j.wrap.max_width = room - dw; let g = q.layout_job(j); q.galley(pos2(x, cy - g.size().y / 2.0), g, t.ink);
                if d > 0.0 { let g = elided(&q, &descs[i], font(11.0), t.mut_(), dw - 12.0); q.galley(pos2(rr.right() - 9.0 - g.size().x, cy - g.size().y / 2.0 + 0.5), g, t.mut_()); }
            }
            y += 3.0; q.hline(rect.left() + 6.0..=right, y + 0.5, Stroke::new(1.0, t.line)); q.galley(pos2(rect.left() + 14.0, y + 6.0), hint, t.mut_());
            if scrolls { let th_ = (view / (view + max) * view).max(24.0); let ty = rect.top() + 1.0 + (view - th_) * *scroll / max.max(1.0); q.rect_filled(Rect::from_min_size(pos2(rect.right() - 9.0, ty + 3.0), vec2(5.0, th_ - 6.0)), 3.0, rc_ui::alpha(t.mut_(), 0.35)); }
        });
        if let (Some(pr), Some(tk)) = (cx.previews, card) && let Some(cd) = pr.card(tk) {
            let w = 380.0; let mut x = rect.right() + 6.0; if x + w > win.right() - 8.0 { x = (rect.left() - w - 6.0).max(8.0); }
            if cards::ready(pr, &cd, ppp, &t) { self.acprev = cards::area(&ctx, self.id.with("acprev"), pos2(x, rect.top()), cards::Place::Beside, Some(w), 1.0, &mut self.tex, ppp, &t, |ui, tex| cards::card(ui, &cd, pr, tex, &t, ppp)).0; }
        }
        if let Some(i) = hit { self.ac_accept(buf, tab, Some(i)); self.want_focus = true; ctx.request_repaint(); return true; }
        false
    }
}
fn ctx_hand(ui: &Ui) { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
