//! "Insert figure" (`figureDlg`), after an image or PDF was dropped into the text.
use crate::frame::{self, DlgResult, B};
use egui::*;
use rc_core::{fsio, util, Jobs};
use rc_ui::{alpha, font, spinner, th};
use std::{ops::Range, path::PathBuf};

pub struct Figure { /// project folder
    pub dir: PathBuf, /// the file and the main document, relative to it
    pub rel: String, pub main: String, /// what goes into `\includegraphics` (`Lang::gfx_ref`)
    pub reference: String, /// texts of the open files, to look for the `float` package
    pub open_texts: String, /// `Settings::fig_w`
    pub width: Option<f64> }
#[derive(Clone, Debug, PartialEq)]
pub struct FigureDone { /// without indentation, see [`place`]
    pub lines: Vec<String>, /// store it as `Settings::fig_w`
    pub width: f64 }
enum Msg { Float(bool), Image(Option<ColorImage>) }
enum Prev { Loading, None, Image(TextureHandle) }
pub struct FigureDlg { rel: String, reference: String, w: f64, num: String, label: String, caption: String, with_label: bool, with_caption: bool, pos: String, touched: bool, prev: Prev, jobs: Jobs<Msg> }

/// `fig:` and the file name in lower case, everything unusual as `-`.
pub fn label_for(rel: &str) -> String {
    let b = util::base_name(rel); let b = b.rsplit_once('.').map_or(b, |x| x.0).to_lowercase(); let mut o = String::new();
    for c in b.chars() { if c.is_ascii_lowercase() || c.is_ascii_digit() || "äöüß_-".contains(c) { o.push(c); } else if !o.ends_with('-') { o.push('-'); } } format!("fig:{}", o.trim_matches('-'))
}
fn has_float(t: &str) -> bool { t.lines().map(|l| l.split('%').next().unwrap_or("")).any(|l| l.match_indices("\\usepackage").any(|(i, _)| { let r = l[i + 11..].trim_start(); let r = if r.starts_with('[') { r.split_once(']').map_or("", |x| x.1) } else { r }; r.trim_start().strip_prefix('{').and_then(|r| r.split_once('}')).is_some_and(|(p, _)| p.split(',').any(|p| p.trim() == "float")) })) }
/// Text to insert at the caret, given the text of its line before and after it: the block gets lines of its own and the indentation of
/// this line. Also the place of the caption text in it, to select it.
pub fn place(before: &str, after: &str, lines: &[String]) -> (String, Option<Range<usize>>) {
    let ind = &before[..before.len() - before.trim_start().len()]; let nl = format!("\n{ind}");
    let s = format!("{}{}{}", if before.trim().is_empty() { "" } else { &nl }, lines.join(&nl), if after.trim().is_empty() { "" } else { &nl });
    let c = s.find("\\caption{").map(|i| i + 9).and_then(|a| Some(a..a + s[a..].split('\n').next()?.rfind('}')?)); (s, c)
}
fn load(p: &std::path::Path, rel: &str) -> Option<ColorImage> {
    const MAX: u32 = 1200;
    if util::ext_of(rel) == "pdf" { let i = rc_pdf::render_page(rc_pdf::Source::Path(p.into()), 0, 900).ok()?; return Some(ColorImage::new(i.size, i.pixels)); }
    let mut r = image::ImageReader::new(std::io::Cursor::new(fsio::read(p).ok()?)).with_guessed_format().ok()?; let mut l = image::Limits::default(); l.max_alloc = Some(1 << 30); r.limits(l);
    let i = r.decode().ok()?; let i = if i.width() > MAX || i.height() > MAX { i.thumbnail(MAX, MAX) } else { i }; let i = i.to_rgba8(); Some(ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i))
}
impl FigureDlg {
    pub fn new(ctx: &Context, f: Figure) -> Self {
        let w = f.width.filter(|w| (5.0..=100.0).contains(w)).unwrap_or(80.0); let jobs = Jobs::new(frame::waker(ctx)); let (dir, main, open, rel) = (f.dir.clone(), f.main, f.open_texts, f.rel.clone());
        jobs.spawn(move || { let pre = std::path::Path::new(&main).parent().map_or("preamble.tex".into(), |p| p.join("preamble.tex")); Msg::Float(has_float(&open) || [PathBuf::from(&main), pre].iter().any(|r| fsio::read_text(&dir.join(r)).is_ok_and(|t| has_float(&t)))) });
        let p = f.dir.join(&f.rel); jobs.spawn(move || Msg::Image(load(&p, &rel)));
        FigureDlg { label: label_for(&f.rel), rel: f.rel, reference: f.reference, w, num: format!("{w}"), caption: "Caption belongs here...".into(), with_label: true, with_caption: true, pos: "htbp".into(), touched: false, prev: Prev::Loading, jobs }
    }
    /// The LaTeX block, line by line.
    pub fn lines(&self) -> Vec<String> {
        let w = self.w.clamp(5.0, 100.0); let w = if w >= 100.0 { "\\textwidth".into() } else { format!("{}\\textwidth", format!("{:.2}", w / 100.0).trim_end_matches('0').trim_end_matches('.')) }; let l = self.label.trim();
        let mut o = vec![format!("\\begin{{figure}}[{}]", self.pos), "  \\centering".into(), format!("  \\includegraphics[width={w}]{{{}}}", self.reference)];
        if self.with_caption { o.push(format!("  \\caption{{{}}}", self.caption.trim().split('\n').filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" "))); }
        if self.with_label && !l.is_empty() { o.push(format!("  \\label{{{}{l}}}", if l.starts_with("fig:") { "" } else { "fig:" })); } o.push("\\end{figure}".into()); o
    }
    /// `Ok`: insert the lines with [`place`], select the caption, toast `Figure inserted`. `Cancel`: the caret goes back to where the file was dropped.
    pub fn ui(&mut self, ctx: &Context) -> DlgResult<FigureDone> {
        for m in self.jobs.poll() { match m { Msg::Float(f) => if f && !self.touched { self.pos = "H".into(); }, Msg::Image(None) => self.prev = Prev::None, Msg::Image(Some(i)) => self.prev = Prev::Image(ctx.load_texture("figure", i, TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR })) } }
        frame::run(ctx, "figure", frame::XWIDE, |d| {
            d.head("Insert figure", &self.rel.replace('*', "∗")); if d.fresh { frame::select_all(ctx, "fig-caption", &self.caption); }
            d.body(|ui| { let w = ui.available_width() - 20.0; let (l, r) = (w / 2.1, w - w / 2.1);
                ui.horizontal_top(|ui| { let h = ui.vertical(|ui| { ui.set_width(l); self.form(ui); ui.min_rect().height() }).inner; ui.add_space(20.0); self.preview(ui, vec2(r, h.max(280.0))); }); });
            match d.foot(&[B::new("Cancel"), B::pri("Insert figure")]) { Some(0) => DlgResult::Cancel, Some(_) => DlgResult::Ok(FigureDone { lines: self.lines(), width: self.w }), None => DlgResult::Open }
        }, |c| c.any())
    }
    fn form(&mut self, ui: &mut Ui) {
        let w = ui.available_width(); let t = th(ui.ctx());
        frame::fld(ui, "Size", |ui| {
            ui.horizontal_top(|ui| {
                if frame::range(ui, "Size", &mut self.w, 10.0, 100.0, 5.0, w - 110.0) { self.num = format!("{}", self.w); }
                ui.add_space(10.0); let r = frame::inp_w(ui, "fig-num", &mut self.num, "", 74.0, true);
                let up = if r.has_focus() { ui.input(|i| i.num_presses(Key::ArrowUp) as f64 - i.num_presses(Key::ArrowDown) as f64) } else { 0.0 };
                if r.changed() { self.num.retain(|c| c.is_ascii_digit() || c == '.'); self.w = self.num.parse::<f64>().ok().filter(|v| *v > 0.0).unwrap_or(80.0).clamp(5.0, 100.0); }
                if up != 0.0 { self.w = (self.w + up).clamp(5.0, 100.0); } if up != 0.0 || r.lost_focus() { self.num = format!("{}", self.w); }
                ui.add_space(10.0); ui.vertical(|ui| { ui.add_space(8.0); ui.label(RichText::new("%").font(font(13.5)).color(t.mut_())); });
            }); ui.add_space(5.0); frame::hint(ui, "of the text width");
        });
        frame::check_label(ui, &mut self.with_label, "Label"); frame::inp_w(ui, "fig-label", &mut self.label, "", w, self.with_label); ui.add_space(12.0);
        frame::check_label(ui, &mut self.with_caption, "Caption"); frame::area(ui, "fig-caption", &mut self.caption, "", 2, self.with_caption); ui.add_space(12.0);
        frame::fld(ui, "Position", |ui| if frame::select(ui, "fig-pos", &mut self.pos, &[("H".into(), "Exactly here [H]"), ("htbp".into(), "Best position [htbp]"), ("t".into(), "Top of the page [t]")]) { self.touched = true; });
        frame::code_box(ui, &self.lines().join("\n"), 11.5, false);
    }
    fn preview(&self, ui: &mut Ui, size: Vec2) {
        let t = th(ui.ctx()); let (r, _) = ui.allocate_exact_size(size, Sense::hover()); let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect())); p.rect_filled(r, 14, t.proof);
        match &self.prev {
            Prev::Loading => { ui.put(Rect::from_center_size(r.center(), Vec2::splat(26.0)), |ui: &mut Ui| spinner(ui, 26.0)); }
            Prev::None => { p.text(r.center(), Align2::CENTER_CENTER, "No preview for this file type", font(13.5), t.mut_()); }
            Prev::Image(x) => {
                let s = x.resolution_vec2(); let w = ui.ctx().animate_value_with_time(Id::unique("fig-prev"), (r.width() - 32.0) * self.w as f32 / 100.0, 0.25); let k = (w / s.x).min(340.0 / s.y); let q = Rect::from_center_size(r.center(), s * k);
                p.add(t.shadow(t.sh2).as_shape(q, CornerRadius::same(6))); p.rect_filled(q, 6, Color32::WHITE); p.add(epaint::RectShape::filled(q, 6, Color32::WHITE).with_texture(x.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
                let g = p.layout_no_wrap(format!("{} % of the text width", self.w), font(11.0), t.mut_()); let b = Rect::from_center_size(pos2(r.center().x, r.bottom() - 20.0), g.size() + vec2(18.0, 6.0)); p.rect_filled(b, 8, alpha(t.panel, 1.0)); p.galley(b.center() - g.size() / 2.0, g, t.mut_());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels() { assert_eq!(["figures/My Plot (2).png", "Übersicht.pdf", "a.b.c.jpg"].map(label_for), ["fig:my-plot-2", "fig:übersicht", "fig:a-b-c"]); }
    #[test]
    fn float_package() { assert!(has_float("\\usepackage[x]{graphicx, float}") && has_float("a\n \\usepackage{float}")); assert!(!has_float("% \\usepackage{float}") && !has_float("\\usepackage{floatrow}") && !has_float("\\begin{float}")); }
    #[test]
    fn placing() {
        let l: Vec<String> = ["\\begin{figure}[H]", "  \\caption{A {b} c}", "\\end{figure}"].map(String::from).to_vec();
        let (s, c) = place("  ", "", &l); assert_eq!(s, "\\begin{figure}[H]\n    \\caption{A {b} c}\n  \\end{figure}"); assert_eq!(&s[c.unwrap()], "A {b} c");
        let (s, _) = place("  text", " more", &l[..1]); assert_eq!(s, "\n  \\begin{figure}[H]\n  "); assert_eq!(place("", "", &l[..1]).1, None);
    }
}
