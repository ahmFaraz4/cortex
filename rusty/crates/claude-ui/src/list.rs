//! The messages of a chat, drawn by hand: only what is visible is laid out, heights are kept, so long chats stay fast.
//! Text can be selected across messages.
use crate::{md::{self, Inline, Md}, panel::gradient};
use egui::{text::LayoutJob, *};
use rc_term::chat::{is_run, tool_label, tool_what, AttKind, Attachment, Body, CardKind, Item, ToolState};
use rc_ui::{alpha, font, font_w, mix, mono, mono_w, th, Theme};
use serde_json::Value;
use std::{collections::HashMap, ops::Range, path::Path, sync::Arc};

const GAP: f32 = 10.0;
/// One piece of text; `reg` = scroll region it lies in (0 = none).
struct Txt { reg: usize, pos: Vec2, job: Arc<LayoutJob>, size: Vec2, codes: Vec<Range<usize>>, links: Vec<(Range<usize>, String)>, sel: bool }
enum Prim { Fill(Rect, f32, Color32), Stroke(Rect, f32, Color32), Grad(Rect), Dot(Pos2, f32, Color32, bool), Img(Rect, usize), Glow(Rect, Color32) }
struct Reg { rect: Rect, content: Vec2 }
#[derive(Default)]
struct Laid { h: f32, prims: Vec<(usize, Prim)>, texts: Vec<Txt>, regs: Vec<Reg>, /// folds or unfolds
    toggle: Option<Rect>, /// where the buttons of a card go
    foot: Option<Rect>, imgs: Vec<(usize, Arc<Vec<u8>>)> }
#[derive(Clone, Copy, PartialEq)]
struct LKey { rev: u32, w: f32, open: bool, theme: u64, foot: f32 }
#[derive(Clone, Copy, PartialEq, Debug, PartialOrd)]
struct Pos { item: usize, blk: usize, ch: usize }

pub enum ListAct { Url(String) }
#[derive(Default)]
pub struct List {
    laid: HashMap<u64, (LKey, Laid)>, heights: Vec<(u64, f32, bool)>, open: HashMap<u64, bool>, regs: HashMap<(u64, usize), Vec2>, pub foots: HashMap<u64, f32>,
    off: f32, /// stay at the bottom, until the user scrolls
    pub follow: bool, narrow: bool, sel: Option<(Pos, Pos)>, selecting: bool, last_max: f32, toggled: bool, pub thumbs: HashMap<usize, Option<TextureHandle>>, /// pictures to load: (key, bytes)
    pub want: Vec<(usize, Arc<Vec<u8>>)>, pub laid_count: u64,
}
fn fmt(f: FontId, c: Color32, lh: f32) -> TextFormat { TextFormat { font_id: f, color: c, line_height: Some(lh), ..Default::default() } }
fn theme_id(t: &Theme) -> u64 { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); (t.side, t.panel, t.ink, t.acc, t.field).hash(&mut h); h.finish() }

/// Builds the layout of one item.
struct B<'a> { ctx: &'a Context, t: &'a Theme, w: f32, o: Laid }
impl B<'_> {
    fn text_job(&mut self, reg: usize, x: f32, y: f32, job: LayoutJob, codes: Vec<Range<usize>>, links: Vec<(Range<usize>, String)>) -> Vec2 { let job = Arc::new(job); let g = self.ctx.fonts_mut(|f| f.layout_job((*job).clone())); let s = g.size(); self.o.texts.push(Txt { reg, pos: vec2(x, y), job, size: s, codes, links, sel: true }); s }
    fn text(&mut self, reg: usize, x: f32, y: f32, w: f32, s: &str, f: TextFormat) -> f32 { let mut j = LayoutJob::single_section(s.into(), f); j.wrap.max_width = w; self.hang(&mut j); self.text_job(reg, x, y, j, vec![], vec![]).y }
    /// Browsers let the space at the end of a line hang over the edge, egui breaks before the word: allow it where nothing but the space is too wide.
    fn hang(&self, j: &mut LayoutJob) {
        let w = j.wrap.max_width; if !w.is_finite() { return; } let Some(f) = j.sections.first().map(|s| s.format.font_id.clone()) else { return }; let sp = self.ctx.fonts_mut(|x| x.glyph_width(&f, ' ')); j.wrap.max_width = w + sp;
        let g = self.ctx.fonts_mut(|x| x.layout_job(j.clone())); if g.rows.iter().any(|r| r.glyphs.iter().rev().find(|g| !g.chr.is_whitespace()).is_some_and(|g| g.max_x() > w + 0.1)) { j.wrap.max_width = w; }
    }
    /// One line, cut with "…"; not selectable.
    fn label(&mut self, x: f32, y: f32, w: f32, s: &str, f: TextFormat) -> f32 { let mut j = LayoutJob::single_section(s.split('\n').next().unwrap_or("").into(), f); j.wrap = text::TextWrapping::truncate_at_width(w.max(1.0)); let r = self.text_job(0, x, y, j, vec![], vec![]).x; if let Some(t) = self.o.texts.last_mut() { t.sel = false; } r }
    fn prim(&mut self, reg: usize, p: Prim) { self.o.prims.push((reg, p)); }
    fn inline(&mut self, reg: usize, x: f32, y: f32, w: f32, i: &Inline, size: f32, lh: f32, bold: bool, c: Color32) -> f32 {
        let mut j = LayoutJob::default(); j.wrap.max_width = w; let mut codes = vec![]; let mut cuts: Vec<usize> = vec![0, i.text.len()]; for m in &i.marks { cuts.extend([m.0.start, m.0.end]); } for l in &i.links { cuts.extend([l.0.start, l.0.end]); } cuts.sort_unstable(); cuts.dedup(); let mut after = false;
        for k in cuts.windows(2) { let (a, b) = (k[0], k[1]); let st = i.marks.iter().filter(|m| m.0.start <= a && b <= m.0.end).fold(0, |s, m| s | m.1) | if bold { md::B } else { 0 }; let link = i.links.iter().any(|l| l.0.start <= a && b <= l.0.end); let code = st & md::CODE > 0;
            let f = TextFormat { font_id: if code { mono_w(12.0, if st & md::B > 0 { 700 } else { 400 }) } else { font_w(size, if st & md::B > 0 { 700 } else { 400 }) }, color: if link { self.t.acc } else { c }, italics: st & md::I > 0, line_height: Some(lh), underline: if link { Stroke::new(1.0, self.t.acc) } else { Stroke::NONE }, ..Default::default() };
            j.append(&i.text[a..b], if code { 5.0 } else if after { 5.0 } else { 0.0 }, f); if code { codes.push(a..b); } after = code; }
        self.text_job(reg, x, y, j, codes, i.links.clone()).y
    }
    /// Markdown; returns the height.
    fn md(&mut self, reg: usize, x: f32, y0: f32, w: f32, src: &str, size: f32, regs: bool) -> f32 {
        let ink = self.t.ink; let mut y = y0; let l = md::parse(src); let n = l.len(); let mut gap = 0.0f32;     // CSS margins between blocks collapse to the larger one
        for (i, b) in l.iter().enumerate() {
            let (top, bot) = match b { Md::Para(_) => (0.0, 8.0), Md::Head(_) => (10.0, 6.0), Md::Item(_, f, l, _) => (if *f { 4.0 } else { 0.0 }, if *l { 8.0 } else { 0.0 }), Md::Pre(_) => (6.0, 6.0) }; if i > 0 { y += gap.max(top); } else if !matches!(b, Md::Para(_)) { y += top; } gap = bot;
            y += match b {
                Md::Para(t) => self.inline(reg, x, y, w, t, size, size * 1.6, false, ink), Md::Head(t) => self.inline(reg, x, y, w, t, 14.0, 22.4, true, ink),
                Md::Item(k, _, _, t) => { if *k == 0 { self.prim(reg, Prim::Dot(pos2(x + 8.0, y + size * 0.8 + 0.5), 2.4, ink, false)); } else { let s = format!("{k}."); let gw = self.ctx.fonts_mut(|f| f.layout_no_wrap(s.clone(), font(size), ink).size().x); let mut j = LayoutJob::single_section(s, fmt(font(size), ink, size * 1.6)); j.wrap.max_width = f32::INFINITY; self.text_job(reg, x + 16.0 - gw, y, j, vec![], vec![]); if let Some(t) = self.o.texts.last_mut() { t.sel = false; } } self.inline(reg, x + 20.0, y, w - 20.0, t, size, size * 1.6, false, ink) }
                Md::Pre(s) => self.pre(x, y, w, s, regs && reg == 0),
            };
            if i + 1 == n && !matches!(b, Md::Para(_)) { y += bot; }
        }
        y - y0
    }
    /// Code block; long lines scroll sideways.
    fn pre(&mut self, x: f32, y: f32, w: f32, s: &str, scroll: bool) -> f32 {
        let (field, line, ink) = (self.t.field, self.t.line, self.t.ink); let mut j = LayoutJob::single_section(s.into(), fmt(mono(12.0), ink, 18.0)); j.wrap.max_width = if scroll { f32::INFINITY } else { w - 26.0 }; self.hang(&mut j); let z = self.ctx.fonts_mut(|f| f.layout_job(j.clone())).size(); let over = scroll && z.x > w - 26.0; let h = z.y + 22.0 + if over { 10.0 } else { 0.0 }; let r = Rect::from_min_size(pos2(x, y), vec2(w, h));
        self.prim(0, Prim::Fill(r, 10.0, field)); self.prim(0, Prim::Stroke(r, 10.0, line)); let reg = if over { self.o.regs.push(Reg { rect: r.shrink(1.0), content: vec2(z.x + 24.0, h - 2.0) }); self.o.regs.len() } else { 0 }; self.text_job(reg, x + 13.0, y + 11.0, j, vec![], vec![]); h
    }
    fn cmd(&mut self, reg: usize, x: f32, y: f32, w: f32, s: &str, size: f32) -> f32 { let j = |c| fmt(mono(size), c, size * 1.5); let at = self.o.prims.len(); let h = self.text(reg, x + 10.0, y + 7.0, w - 20.0, s, j(self.t.ink)) + 14.0; let r = Rect::from_min_size(pos2(x, y), vec2(w, h)); let (a, b) = (self.t.field, self.t.line); self.o.prims.insert(at, (reg, Prim::Fill(r, 8.0, a))); self.o.prims.insert(at + 1, (reg, Prim::Stroke(r, 8.0, b))); h }
    fn diff(&mut self, reg: usize, x: f32, y0: f32, w: f32, old: Option<&str>, new: &str, max: usize) -> f32 {
        let t = self.t; let (dl, dli) = (alpha(t.err, 0.16), mix(t.err, t.ink, 0.6)); let (da, dai) = (alpha(t.ok, 0.16), mix(t.ok, t.ink, 0.55)); let line = t.line; let mut y = y0 + 1.0;
        let n = old.map_or(0, |o| o.split('\n').count());
        for (i, l) in old.into_iter().flat_map(|o| o.split('\n')).chain(new.split('\n').take(max)).enumerate() { let (s, bg, c) = if i < n { ("- ", dl, dli) } else { ("+ ", da, dai) }; let at = self.o.prims.len(); let h = self.text(reg, x + 9.0, y, w - 18.0, &format!("{s}{l}"), fmt(mono(11.5), c, 17.25)); self.o.prims.insert(at, (reg, Prim::Fill(Rect::from_min_size(pos2(x + 1.0, y), vec2(w - 2.0, h)), 0.0, bg))); y += h; }
        self.prim(reg, Prim::Stroke(Rect::from_min_max(pos2(x, y0), pos2(x + w, y + 1.0)), 8.0, line)); y + 1.0 - y0
    }
    /// Input of a tool call (`toolBody`). `card`: inside a permission card, where commands are set larger with margins.
    fn tool_body(&mut self, reg: usize, x: f32, y0: f32, w: f32, name: &str, inp: &Value, card: bool) -> f32 {
        let s = |v: &Value| v.as_str().unwrap_or("").to_string(); let mut y = y0; let mu = self.t.mut_(); let m = if card { 12.0 } else { 0.0 }; let ps = if card { 12.5 } else { 11.5 };
        match name {
            "Edit" => y += self.diff(reg, x, y, w, Some(&s(&inp["old_string"])), &s(&inp["new_string"]), usize::MAX),
            "MultiEdit" => for (i, e) in inp["edits"].as_array().into_iter().flatten().enumerate() { if i > 0 { y += 6.0; } y += self.diff(reg, x, y, w, Some(&s(&e["old_string"])), &s(&e["new_string"]), usize::MAX); },
            "Write" => y += self.diff(reg, x, y, w, None, &s(&inp["content"]), 60),
            "TodoWrite" => { let l: Vec<String> = inp["todos"].as_array().into_iter().flatten().map(|x| format!("{} {}", match x["status"].as_str() { Some("completed") => "✓", Some("in_progress") => "›", _ => "○" }, s(&x["content"]))).collect(); y += self.text(reg, x, y, w, &l.join("\n"), fmt(mono(ps), mu, ps * 1.5)); }
            n if is_run(n) => { y += m; y += self.cmd(reg, x, y, w, &s(&inp["command"]), ps) + m; let d = s(&inp["description"]); if !d.is_empty() { y += 4.0; y += self.text(reg, x, y, w, &d, fmt(font(11.5), mu, 17.25)); } }
            "Read" => {}
            _ => { let j: String = serde_json::to_string_pretty(inp).unwrap_or_default().chars().take(3000).collect(); y += m; y += self.text(reg, x, y, w, &j, fmt(mono(ps), mu, ps * 1.5)) + m; }
        }
        y - y0
    }
    /// Puts what `f` draws into a box that scrolls when it is higher than `max`. Returns the height used.
    fn region(&mut self, r: Rect, max: f32, f: impl FnOnce(&mut Self, usize) -> f32) -> f32 {
        self.o.regs.push(Reg { rect: r, content: r.size() }); let i = self.o.regs.len(); let h = f(self, i); let used = h.min(max); let g = &mut self.o.regs[i - 1]; g.rect = Rect::from_min_size(r.min, vec2(r.width(), used)); g.content = vec2(r.width(), h); used
    }
    fn item(mut self, it: &Item, open: bool, foot: f32, cwd: &Path) -> Laid {
        let t = self.t; let w = self.w; let (ink, mu, line) = (t.ink, t.mut_(), t.line);
        self.o.h = match &it.body {
            Body::User { text, atts } => self.user(text, atts),
            Body::Bot(s) => self.md(0, 0.0, 0.0, w, s, 13.0, true),
            Body::Error(s) => self.error(s, ""), Body::ErrorCode(a, b) => self.error(a, b),
            Body::Note(s) => { let mut j = LayoutJob::single_section(s.clone(), fmt(font(11.5), mu, 17.25)); j.wrap.max_width = w; j.halign = Align::Center; let j = Arc::new(j); let z = self.ctx.fonts_mut(|f| f.layout_job((*j).clone())).size(); self.o.texts.push(Txt { reg: 0, pos: vec2(w / 2.0, 0.0), job: j, size: z, codes: vec![], links: vec![], sel: true }); z.y }
            Body::Think { text, secs } => {
                self.prim(0, Prim::Dot(pos2(3.5, 11.0), 3.5, if secs.is_some() { alpha(mu, 0.5) } else { mu }, secs.is_none())); let s = secs.map_or("Thinking…".into(), |n| format!("Thought for {} s", n.max(1))); let lw = self.label(14.0, 2.0, w - 14.0, &s, fmt(font(12.0), mu, 18.0)); self.o.toggle = Some(Rect::from_min_size(Pos2::ZERO, vec2(lw + 24.0, 22.0)));
                if open && !text.trim().is_empty() { let r = Rect::from_min_size(pos2(5.0, 26.0), vec2(w - 5.0, 240.0)); let h = self.region(r, 240.0, |b, g| b.text(g, 15.0, 30.0, w - 26.0, text, TextFormat { italics: true, ..fmt(font(12.0), mu, 18.0) }) + 8.0); self.prim(0, Prim::Fill(Rect::from_min_size(pos2(3.0, 26.0), vec2(2.0, h)), 0.0, line)); 26.0 + h } else { 22.0 }
            }
            Body::Tool(x) => {
                self.prim(0, Prim::Fill(Rect::NOTHING, 12.0, t.panel));
                let c = match x.state { ToolState::Running => t.acc, ToolState::Done => t.ok, ToolState::Failed => t.err }; self.prim(0, Prim::Dot(pos2(15.0, 17.0), 4.0, c, x.state == ToolState::Running));
                let l = self.label(27.0, 8.0, w - 40.0, tool_label(&x.name), fmt(font_w(12.0, 600), ink, 18.0)); self.label(27.0 + l + 8.0, 8.0, w - l - 46.0, &tool_what(&x.input, cwd), fmt(mono(11.5), mu, 18.0)); self.o.toggle = Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 34.0)));
                let mut h = 34.0; if open { h += self.region(Rect::from_min_size(pos2(1.0, 33.0), vec2(w - 2.0, 320.0)), 320.0, |b, g| { let mut y = 33.0; y += b.tool_body(g, 11.0, y, w - 22.0, &x.name, &x.input, false); if !x.out.is_empty() { y += b.text(g, 11.0, y, w - 22.0, &x.out, fmt(mono(11.5), mu, 17.25)); } y - 33.0 + 10.0 }) - 1.0; }
                let r = Rect::from_min_size(Pos2::ZERO, vec2(w, h)); self.o.prims[0].1 = Prim::Fill(r, 12.0, t.panel); self.prim(0, Prim::Stroke(r, 12.0, line)); h
            }
            Body::Card(c) => {
                let done = c.done.is_some(); self.prim(0, Prim::Fill(Rect::NOTHING, 0.0, t.panel)); self.prim(0, Prim::Fill(Rect::NOTHING, 12.0, t.panel));
                let (mark, head, what) = match &c.kind { CardKind::Permission { tool, input, description, display_name, .. } => { let l = tool_label(tool); ("!", format!("Allow {}?", if l == tool && !display_name.is_empty() { display_name } else { l }), if !description.is_empty() && !is_run(tool) { description.clone() } else { tool_what(input, cwd) }) } CardKind::Question { input } => ("?", if input["questions"].as_array().is_some_and(|q| q.len() > 1) { "Claude has questions" } else { "Claude has a question" }.into(), String::new()), CardKind::Plan { .. } => ("✓", "Claude’s plan".into(), String::new()) };
                self.prim(0, Prim::Dot(pos2(21.0, 19.5), 9.0, if done { mu } else { t.acc }, false)); let mut j = LayoutJob::single_section(mark.into(), fmt(font_w(11.0, 700), Color32::WHITE, 18.0)); j.halign = Align::Center; self.text_job(0, 21.0, 10.5, j, vec![], vec![]); self.o.texts.last_mut().unwrap().sel = false;
                let l = self.label(38.0, 10.0, w - 50.0, &head, fmt(font_w(12.5, 700), ink, 19.0)); if !what.is_empty() { self.label(46.0 + l, 10.0, w - l - 58.0, &what, fmt(mono(11.5), mu, 19.0)); }
                let mut h = 39.0;
                match &c.kind { CardKind::Permission { tool, input, .. } => { let b = self.region(Rect::from_min_size(pos2(1.0, h), vec2(w - 2.0, 260.0)), 260.0, |b, g| b.tool_body(g, 12.0, h, w - 24.0, tool, input, true)); h += if b > 0.0 { b + 8.0 } else { 0.0 }; }
                    CardKind::Plan { input } => { let s = input["plan"].as_str().unwrap_or("").to_string(); h += self.region(Rect::from_min_size(pos2(1.0, h), vec2(w - 2.0, 340.0)), 340.0, |b, g| b.md(g, 13.0, h, w - 26.0, &s, 13.0, false)) + 6.0; } CardKind::Question { .. } => {} }
                // everything to click lies in the foot, drawn by the panel; a question keeps its options there when it is answered
                if !done || matches!(c.kind, CardKind::Question { .. }) { self.o.foot = Some(Rect::from_min_size(pos2(1.0, h), vec2(w - 2.0, foot))); h += foot; }
                if let Some((s, ok)) = &c.done { self.prim(0, Prim::Fill(Rect::from_min_size(pos2(1.0, h), vec2(w - 2.0, 1.0)), 0.0, line)); h += 1.0 + 7.0; h += self.text(0, 12.0, h, w - 24.0, s, fmt(font(11.5), if *ok { t.ok } else { t.err }, 17.25)) + 8.0; }
                let r = Rect::from_min_size(Pos2::ZERO, vec2(w, h)); if !done { self.o.prims[0].1 = Prim::Glow(r, alpha(t.acc, 0.1)); } self.o.prims[1].1 = Prim::Fill(r, 12.0, t.panel); self.prim(0, Prim::Stroke(r, 12.0, if done { line } else { mix(t.acc, line, 0.45) })); h
            }
        };
        self.o
    }
    fn error(&mut self, a: &str, code: &str) -> f32 { let c = self.t.err; let w = self.w; self.prim(0, Prim::Fill(Rect::NOTHING, 0.0, c)); let mut h = 8.0 + self.text(0, 12.0, 8.0, w - 24.0, a, fmt(font(12.5), c, 18.75)); if !code.is_empty() { h += self.text(0, 12.0, h, w - 24.0, code, fmt(mono(12.5), c, 18.75)); } h += 8.0; self.o.prims[0].1 = Prim::Fill(Rect::from_min_size(Pos2::ZERO, vec2(w, h)), 10.0, alpha(c, 0.1)); h }
    fn user(&mut self, text: &str, atts: &[Attachment]) -> f32 {
        let max = (self.w * 0.88 - 26.0).max(20.0); self.prim(0, Prim::Fill(Rect::NOTHING, 0.0, Color32::TRANSPARENT)); let white = Color32::WHITE; let (mut cw, mut y) = (0.0f32, 8.0);
        if !text.is_empty() { let mut j = LayoutJob::single_section(text.into(), fmt(font(13.0), white, 19.5)); j.wrap.max_width = max; let z = self.text_job(0, 0.0, y, j, vec![], vec![]); cw = z.x; y += z.y; }
        if !atts.is_empty() { y += 6.0; let (mut x, mut row) = (0.0f32, 0.0f32);
            for a in atts { let img = if let AttKind::Image { data, .. } = &a.kind { Some(data.clone()) } else { None }; let name = if a.name.is_empty() { "file" } else { &a.name };
                let z = if let Some(d) = &img { let r = imgsize(d).map_or(1.0, |(w, h)| w as f32 / h.max(1) as f32); vec2((56.0 * r).min(max), 56.0) } else { let g = self.ctx.fonts_mut(|f| f.layout_no_wrap(name.into(), font(11.5), white)); vec2((g.size().x + 16.0).min(max), 21.0) };
                if x > 0.0 && x + z.x > max { x = 0.0; y += row + 5.0; row = 0.0; } let r = Rect::from_min_size(pos2(x, y), z);
                if let Some(d) = img { let k = Arc::as_ptr(&d) as usize; self.o.imgs.push((k, d)); self.prim(0, Prim::Img(r, k)); self.prim(0, Prim::Stroke(r, 8.0, alpha(white, 0.3))); } else { self.prim(0, Prim::Fill(r, 7.0, alpha(white, 0.18))); self.label(x + 8.0, y + 2.0, z.x - 16.0, name, fmt(font(11.5), white, 17.25)); }
                x += z.x + 5.0; row = row.max(z.y); cw = cw.max(x - 5.0); } y += row; }
        // now that the width is known, everything moves to the right
        let dx = self.w - cw - 13.0; for t in &mut self.o.texts { t.pos.x += dx; } for (_, p) in &mut self.o.prims { if let Prim::Fill(r, ..) | Prim::Stroke(r, ..) | Prim::Img(r, _) = p { *r = r.translate(vec2(dx, 0.0)); } }
        self.o.prims[0].1 = Prim::Grad(Rect::from_min_max(pos2(self.w - cw - 26.0, 0.0), pos2(self.w, y + 8.0))); y + 8.0
    }
}
pub fn imgsize(b: &[u8]) -> Option<(u32, u32)> { image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?.into_dimensions().ok() }

impl List {
    pub fn new() -> Self { List { follow: true, ..Default::default() } }
    pub fn clear(&mut self) { let l = std::mem::take(&mut self.laid_count); *self = Self::new(); self.laid_count = l; }
    fn is_open(&self, it: &Item) -> bool { self.open.get(&it.id).copied().unwrap_or(matches!(&it.body, Body::Tool(t) if matches!(t.name.as_str(), "Edit" | "MultiEdit") && !it.hist)) }
    fn lay(&mut self, ctx: &Context, t: &Theme, tid: u64, w: f32, it: &Item, cwd: &Path) -> f32 {
        let foot = self.foots.get(&it.id).copied().unwrap_or(48.0); let k = LKey { rev: it.rev, w, open: self.is_open(it), theme: tid, foot };
        if let Some((o, l)) = self.laid.get(&it.id) && *o == k { return l.h; }
        self.laid_count += 1; let l = B { ctx, t, w, o: Laid::default() }.item(it, k.open, foot, cwd); let h = l.h; self.laid.insert(it.id, (k, l)); h
    }
    pub fn has_selection(&self) -> bool { self.sel.is_some_and(|(a, b)| a != b) }
    pub fn selection(&mut self, ctx: &Context, items: &[Item], cwd: &Path) -> Option<String> {
        let (a, b) = self.sel?; let (a, b) = if a <= b { (a, b) } else { (b, a) }; if a == b { return None; } let t = th(ctx); let tid = theme_id(&t); let w = self.laid.values().next().map_or(300.0, |x| x.0.w); let mut out: Vec<String> = vec![];
        for i in a.item..=b.item.min(items.len().saturating_sub(1)) { self.lay(ctx, &t, tid, w, &items[i], cwd); let l = &self.laid[&items[i].id].1;
            for (k, x) in l.texts.iter().enumerate().filter(|x| x.1.sel) { let p = Pos { item: i, blk: k, ch: 0 }; let from = if (a.item, a.blk) == (i, k) { a.ch } else if p < a { continue } else { 0 }; let to = if (b.item, b.blk) == (i, k) { b.ch } else if p > b { continue } else { usize::MAX }; if to > from { out.push(x.job.text.chars().skip(from).take(to - from).collect()); } } }
        Some(out.join("\n")).filter(|s| !s.is_empty())
    }
    /// Draws the messages into `rect`. `foot` draws the buttons of a card at the given place and returns their height.
    #[expect(clippy::too_many_arguments)]
    pub fn ui(&mut self, ui: &mut Ui, id: Id, rect: Rect, items: &[Item], busy: bool, cwd: &Path, blocked: bool, mut foot: impl FnMut(&mut Ui, &Item, Rect) -> f32) -> Vec<ListAct> {
        let ctx = ui.ctx().clone(); let t = th(&ctx); let tid = theme_id(&t); let mut acts = vec![]; let resp = ui.interact(rect, id, Sense::click_and_drag()); let over = resp.contains_pointer() && !blocked;
        // same order and ids as the items; new ones get a guess until they are seen
        if self.heights.len() > items.len() || self.heights.iter().zip(items).any(|(h, i)| h.0 != i.id) { let old: HashMap<u64, (f32, bool)> = self.heights.iter().map(|h| (h.0, (h.1, h.2))).collect(); self.heights = items.iter().map(|i| { let o = old.get(&i.id).copied().unwrap_or((60.0, false)); (i.id, o.0, o.1) }).collect(); } else { for i in &items[self.heights.len()..] { self.heights.push((i.id, 60.0, false)); } }
        let w = rect.width() - 24.0 - if self.narrow { 11.0 } else { 0.0 }; let tail = if busy { GAP + 19.0 } else { 0.0 }; let view = rect.height(); let total = |h: &[(u64, f32, bool)]| 6.0 + h.iter().map(|x| x.1 + GAP).sum::<f32>() - GAP + tail + 12.0;
        if over { let d = ctx.input(|i| i.smooth_scroll_delta()); if d != Vec2::ZERO && !self.scroll_region(&ctx, rect, d) && d.y != 0.0 { self.off -= d.y; self.follow = false; } }
        let (mut first, mut last); let mut n = 0;
        loop {
            let max = (total(&self.heights) - view).max(0.0); if n == 0 && !self.follow && !self.toggled && max > self.last_max + 0.5 && self.last_max - self.off < 160.0 { self.follow = true; } if self.follow { self.off = max; } self.off = self.off.clamp(0.0, max); let mut y = 6.0; (first, last) = (items.len(), 0); let mut change = false; let mut shift = 0.0;
            for (i, it) in items.iter().enumerate() { let h = self.heights[i].1; if y + h >= self.off && y <= self.off + view { first = first.min(i); last = i + 1; let known = self.heights[i].2; let nh = self.lay(&ctx, &t, tid, w, it, cwd); if (nh - h).abs() > 0.01 { change = true; if !known && y < self.off { shift += nh - h; } } self.heights[i].1 = nh; self.heights[i].2 = true; } y += h + GAP; }
            if !self.follow { self.off += shift; } n += 1; if !change || n > 30 { break; }
        }
        let tot = total(&self.heights); let max = (tot - view).max(0.0); self.off = self.off.clamp(0.0, max); let narrow = max > 0.0; if narrow != self.narrow { self.narrow = narrow; ctx.request_repaint(); }
        self.last_max = max; self.toggled = false;
        if self.laid.len() > last.saturating_sub(first) + 200 { let keep: Vec<u64> = items[first.min(last)..last].iter().map(|i| i.id).collect(); self.laid.retain(|k, _| keep.contains(k)); }
        // paint
        let p = ui.painter_at(rect); let left = rect.left() + 12.0; let mut y = rect.top() + 6.0 - self.off; let now = ctx.input(|i| i.time) as f32; let mut tops = vec![]; let mut moving = false; let sel = self.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) }).filter(|(a, b)| a != b);
        let mp = ctx.input(|i| i.pointer.latest_pos()).filter(|p| over && rect.contains(*p)); let mut toggle = None; let mut link = None;
        for (i, it) in items.iter().enumerate() {
            let h = self.heights[i].1; if i >= first && i < last && let Some((_, l)) = self.laid.get(&it.id) {
                let age = it.born.elapsed().as_secs_f32() / 0.3; let e = if it.hist || age >= 1.0 { 1.0 } else { moving = true; emath::easing::cubic_out(age) }; let o = pos2(left, y + (1.0 - e) * 10.0); let mut p = p.clone(); p.set_opacity(e); tops.push((i, o));
                self.paint(&p, l, it.id, i, o, sel, now, &t, &mut moving);
                if let Some(m) = mp { if let Some(r) = l.toggle && r.translate(o.to_vec2()).contains(m) { ctx.set_cursor_icon(CursorIcon::PointingHand); toggle = Some(it); } else if let Some((k, c, true)) = self.hit(&ctx, l, it.id, o, m) { let x = &l.texts[k]; let b = x.job.text.char_indices().nth(c).map_or(x.job.text.len(), |z| z.0); if let Some(u) = x.links.iter().find(|u| u.0.contains(&b)) { ctx.set_cursor_icon(CursorIcon::PointingHand); link = Some(u.1.clone()); } else { ctx.set_cursor_icon(CursorIcon::Text); } } }
            } y += h + GAP;
        }
        if busy { let o = pos2(left + 2.0, y + 6.0); if rect.expand(20.0).contains(o) { moving = true; for i in 0..3 { let f = ((now - 0.15 * i as f32) / 1.2).rem_euclid(1.0); let k = if f < 0.3 { f / 0.3 } else if f < 0.6 { 1.0 - (f - 0.3) / 0.3 } else { 0.0 }; let k = k * k * (3.0 - 2.0 * k); p.circle_filled(o + vec2(3.5 + 11.0 * i as f32, 3.5 - 5.0 * k), 3.5, alpha(t.mut_(), 0.4 + 0.6 * k)); } } }
        // selection
        if resp.is_pointer_button_down_on() || self.selecting || resp.double_clicked() || resp.drag_stopped() || resp.clicked() { self.select(&ctx, rect, &tops, items, over); }
        if resp.clicked() && let Some(it) = toggle { let v = !self.is_open(it); self.open.insert(it.id, v); self.follow = false; self.toggled = true; ctx.request_repaint(); } else if resp.clicked() && let Some(u) = link { acts.push(ListAct::Url(u)); }
        // buttons of cards
        for (i, o) in &tops { let it = &items[*i]; if let Some(f) = self.laid.get(&it.id).and_then(|l| l.1.foot) { let r = f.translate(o.to_vec2()); let mut c = ui.new_child(UiBuilder::new().id_salt(("card", it.id)).max_rect(r)); c.set_clip_rect(rect.intersect(ui.clip_rect())); let h = foot(&mut c, it, r).ceil(); if (self.foots.get(&it.id).copied().unwrap_or(48.0) - h).abs() > 0.5 { self.foots.insert(it.id, h); ctx.request_repaint(); } } }
        // scroll bar
        if max > 0.0 { let track = Rect::from_min_max(pos2(rect.right() - 9.0, rect.top() + 2.0), rect.max - vec2(2.0, 2.0)); let b = ui.interact(track.expand2(vec2(2.0, 0.0)), id.with("bar"), Sense::click_and_drag()); let h = (track.height() * view / tot).max(24.0); let room = track.height() - h;
            if b.is_pointer_button_down_on() && let Some(m) = b.interact_pointer_pos() { self.off = ((m.y - h / 2.0 - track.top()) / room.max(1.0)).clamp(0.0, 1.0) * max; self.follow = self.off >= max; ctx.request_repaint(); } let ty = track.top() + room * self.off / max; p.rect_filled(Rect::from_min_size(pos2(track.left() + 1.5, ty), vec2(5.0, h)), 3, if b.hovered() || b.dragged() { alpha(t.mut_(), 0.8) } else { t.line2 }); }
        if moving { ctx.request_repaint_after_secs(1.0 / 60.0); }
        acts
    }
    /// Text and character under a point; the flag says whether it is really over the text.
    fn hit(&self, ctx: &Context, l: &Laid, id: u64, o: Pos2, m: Pos2) -> Option<(usize, usize, bool)> {
        let mut best: Option<(f32, usize, Pos2)> = None;
        for (k, x) in l.texts.iter().enumerate().filter(|x| x.1.sel) { let mut q = o + x.pos; if x.reg > 0 { let g = &l.regs[x.reg - 1]; let r = g.rect.translate(o.to_vec2()); if !r.expand(1.0).contains(m) { continue; } q -= self.regs.get(&(id, x.reg)).copied().unwrap_or_default(); } let r = Rect::from_min_size(q - vec2(if x.job.halign == Align::Center { x.size.x / 2.0 } else { 0.0 }, 0.0), x.size); let d = r.distance_sq_to_pos(m); if best.is_none_or(|b| d < b.0) { best = Some((d, k, q)); } }
        let (d, k, q) = best?; let g = ctx.fonts_mut(|f| f.layout_job((*l.texts[k].job).clone())); Some((k, g.cursor_from_pos(m - q).index.0, d < 1.0))
    }
    fn select(&mut self, ctx: &Context, rect: Rect, tops: &[(usize, Pos2)], items: &[Item], over: bool) {
        let (m, pressed, down, dbl, shift) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.button_double_clicked(PointerButton::Primary), i.modifiers.shift)); let Some(m) = m else { return };
        if !down && !dbl { if self.selecting && !self.has_selection() { self.sel = None; } self.selecting = false; return; }
        let near = tops.iter().rev().find(|x| x.1.y <= m.y).or(tops.first()).copied(); let pos = near.and_then(|(i, o)| { let l = &self.laid.get(&items[i].id)?.1; let (k, c, _) = self.hit(ctx, l, items[i].id, o, m)?; Some(Pos { item: i, blk: k, ch: c }) });
        if dbl && over { if let Some(p) = pos { let l = &self.laid[&items[p.item].id].1; let s: Vec<char> = l.texts[p.blk].job.text.chars().collect(); let w = |c: char| c.is_alphanumeric() || c == '_'; let mut a = p.ch.min(s.len()); let mut b = a; while a > 0 && w(s[a - 1]) { a -= 1; } while b < s.len() && w(s[b]) { b += 1; } self.sel = Some((Pos { ch: a, ..p }, Pos { ch: b, ..p })); self.selecting = false; } return; }
        if pressed && over { self.selecting = true; if let Some(p) = pos { let a = if shift { self.sel.map_or(p, |s| s.0) } else { p }; self.sel = Some((a, p)); } else { self.sel = None; } }
        else if self.selecting && let (Some(p), Some(s)) = (pos, &mut self.sel) { s.1 = p; if m.y < rect.top() { self.off -= 12.0; self.follow = false; ctx.request_repaint(); } else if m.y > rect.bottom() { self.off += 12.0; ctx.request_repaint(); } }
    }
    /// Wheel over a scrolling box inside a message; false: the list scrolls.
    fn scroll_region(&mut self, ctx: &Context, rect: Rect, d: Vec2) -> bool {
        let Some(m) = ctx.input(|i| i.pointer.latest_pos()) else { return false }; let mut y = rect.top() + 6.0 - self.off; let shift = ctx.input(|i| i.modifiers.shift);
        for (id, h, _) in &self.heights { if m.y >= y && m.y < y + h && let Some((_, l)) = self.laid.get(id) { for (k, g) in l.regs.iter().enumerate() { let r = g.rect.translate(vec2(rect.left() + 12.0, y)); if !r.contains(m) { continue; } let max = (g.content - g.rect.size()).max(Vec2::ZERO); let o = self.regs.entry((*id, k + 1)).or_default(); let d = if shift && d.x == 0.0 { vec2(d.y, 0.0) } else { d }; let n = (*o - d).clamp(Vec2::ZERO, max); if n != *o { *o = n; return true; } } return false; } y += h + GAP; if y > rect.bottom() { break; } }
        false
    }
    #[expect(clippy::too_many_arguments)]
    fn paint(&self, p: &Painter, l: &Laid, id: u64, idx: usize, o: Pos2, sel: Option<(Pos, Pos)>, now: f32, t: &Theme, moving: &mut bool) {
        let clip = p.clip_rect(); let reg = |k: usize| -> (Painter, Vec2) { if k == 0 { (p.clone(), Vec2::ZERO) } else { let g = &l.regs[k - 1]; (p.with_clip_rect(clip.intersect(g.rect.translate(o.to_vec2()))), -self.regs.get(&(id, k)).copied().unwrap_or_default()) } }; let mut cur = (usize::MAX, p.clone(), Vec2::ZERO);
        let all = |c: &mut (usize, Painter, Vec2), k: usize| if c.0 != k { let r = reg(k); *c = (k, r.0, r.1); };
        for (k, x) in &l.prims { all(&mut cur, *k); let q = &cur.1; let d = o.to_vec2() + cur.2; let see = |r: &Rect| r.is_finite() && q.clip_rect().intersects(r.translate(d));
            match x {
                Prim::Fill(r, rad, c) => if see(r) { q.rect_filled(r.translate(d), *rad, *c); } Prim::Stroke(r, rad, c) => if see(r) { q.rect_stroke(r.translate(d), *rad, Stroke::new(1.0, *c), StrokeKind::Inside); } Prim::Glow(r, c) => { q.rect_stroke(r.translate(d), 12.0, Stroke::new(3.0, *c), StrokeKind::Outside); }
                Prim::Grad(r) => { let r = r.translate(d); q.add(epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: alpha(t.acc, 0.3) }.as_shape(r, CornerRadius { nw: 16, ne: 16, sw: 16, se: 5 })); gradient(q, r, [16.0, 16.0, 5.0, 16.0], t.acc, t.acc2); }
                Prim::Dot(c, r, col, pulse) => { let a = if *pulse { *moving = true; 0.65 + 0.35 * (now * std::f32::consts::TAU).cos() } else { 1.0 }; q.circle_filled(*c + d, *r, alpha(*col, a)); }
                Prim::Img(r, k) => { let r = r.translate(d); match self.thumbs.get(k) { Some(Some(x)) => { epaint::RectShape::filled(r, 8.0, Color32::WHITE).with_texture(x.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))).pipe(|s| q.add(s)); } _ => { q.rect_filled(r, 8.0, alpha(Color32::WHITE, 0.18)); } } }
            } }
        for (k, x) in l.texts.iter().enumerate() { all(&mut cur, x.reg); let q = &cur.1; let at = o + x.pos + cur.2; let r = Rect::from_min_size(at - vec2(if x.job.halign == Align::Center { x.size.x / 2.0 } else { 0.0 }, 0.0), x.size); if !q.clip_rect().intersects(r) { continue; }
            let g = q.ctx().fonts_mut(|f| f.layout_job((*x.job).clone()));
            for c in &x.codes { let a = x.job.text[..c.start].chars().count(); let n = x.job.text[c.clone()].chars().count(); for r in spans(&g, a, a + n) { let y = r.center().y; q.rect_filled(Rect::from_min_max(pos2(r.left() - 5.0, y - 8.5), pos2(r.right() + 5.0, y + 8.5)).translate(at.to_vec2()), 5, t.field); } }
            if x.sel && let Some((a, b)) = sel { let from = if (a.item, a.blk) == (idx, k) { a.ch } else if (idx, k) > (a.item, a.blk) { 0 } else { usize::MAX }; let to = if (b.item, b.blk) == (idx, k) { b.ch } else if (idx, k) < (b.item, b.blk) { usize::MAX } else { 0 }; if from < to { for r in spans(&g, from, to) { q.rect_filled(r.translate(at.to_vec2()), 0, alpha(t.acc, 0.35)); } } }
            q.galley(at, g, t.ink); }
        for (k, g) in l.regs.iter().enumerate() { let r = g.rect.translate(o.to_vec2()); let of = self.regs.get(&(id, k + 1)).copied().unwrap_or_default(); let z = g.rect.size(); let c = t.line2;
            if g.content.x > z.x + 1.0 { let w = (z.x - 8.0) * z.x / g.content.x; p.rect_filled(Rect::from_min_size(pos2(r.left() + 4.0 + (z.x - 8.0) * of.x / g.content.x, r.bottom() - 8.0), vec2(w, 5.0)), 3, c); }
            if g.content.y > z.y + 1.0 { let h = (z.y - 4.0) * z.y / g.content.y; p.rect_filled(Rect::from_min_size(pos2(r.right() - 7.0, r.top() + 2.0 + (z.y - 4.0) * of.y / g.content.y), vec2(5.0, h)), 3, c); } }
    }
}
trait Pipe: Sized { fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R { f(self) } } impl Pipe for epaint::RectShape {}
/// Rectangles of the characters `a..b`, one per row.
fn spans(g: &Galley, a: usize, b: usize) -> Vec<Rect> {
    let mut out = vec![]; let mut n = 0; for r in &g.rows { let len = r.char_count_excluding_newline().0; let (s, e) = (a.max(n), b.min(n + len)); if s < e || (s <= n + len && b > n + len && s >= n) { let x = |c: usize| r.pos.x + r.x_offset(text::CharIndex(c - n)); let left = if s < n + len { r.pos.x + r.row.glyphs[s - n].pos.x } else { x(s) }; let right = if e > n && e <= n + len && e > s { let gl = &r.row.glyphs[e - n - 1]; r.pos.x + gl.max_x() } else { left + 4.0 }; out.push(Rect::from_min_max(pos2(left, r.min_y()), pos2(right, r.max_y()))); } n += r.char_count_including_newline().0; if n >= b { break; } } out
}
