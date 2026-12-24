//! Drawing helpers: rows of coloured text, underlines, marks.
use egui::{epaint::text::{LayoutJob, TextFormat}, *};
use rc_text::{brackets::Br, highlight::{Span, Tok}};
use rc_ui::{code_w, rgb, rgba, Theme};

fn style(t: Tok, th: &Theme) -> (Color32, bool, bool) {
    let e = &th.ed;
    match t { Tok::Text => (th.ink, false, false), Tok::Cmd => (e.cmd, false, false), Tok::Sec => (e.sec, true, false), Tok::Env => (e.env, true, false), Tok::EnvName => (e.env, false, false), Tok::Com => (e.com, false, true), Tok::Math => (e.math, false, false), Tok::MathD => (e.math, true, false),
        Tok::Brace => (e.br, false, false), Tok::Arg => (e.arg, false, false), Tok::Head => (e.head, true, false), Tok::Opt => (e.opt, false, false), Tok::HeadOpt => (e.opt, true, false), Tok::Sp => (e.sp, true, false) }
}
fn bracket(cls: i8, dark: bool) -> Color32 { match (cls, dark) { (1, true) => rgb(0xe3b341), (2, true) => rgb(0xe48ae4), (3, true) => rgb(0x62b6ff), (1, _) => rgb(0x9a6700), (2, _) => rgb(0xa3369a), (3, _) => rgb(0x0b62c4), (_, true) => rgb(0xff6b6b), _ => rgb(0xcf222e) } }
pub fn red_bg(dark: bool) -> Color32 { if dark { rgba(0xff6b6b, 0.22) } else { rgba(0xcf222e, 0.16) } }

/// The bytes `a..b` of a line as one row. Tabs become gaps of the right width (`tab(byte)`).
pub fn row_job(l: &str, a: usize, b: usize, spans: &[Span], br: &[Br], size: f32, th: &Theme, tab: &dyn Fn(usize) -> f32) -> LayoutJob {
    let mut job = LayoutJob { break_on_newline: false, ..Default::default() }; job.wrap.max_width = f32::INFINITY; let mut gap = 0.0;
    let mut push = |a: usize, b: usize, c: Color32, bold: bool, it: bool| {
        let f = TextFormat { font_id: code_w(size, if bold { 700 } else { 400 }), color: c, italics: it, ..Default::default() };
        let mut i = a;
        while i < b { let e = l[i..b].find('\t').map_or(b, |k| i + k); if e > i { job.append(&l[i..e], std::mem::take(&mut gap), f.clone()); } if e < b { gap += tab(e); } i = e + 1; }
    };
    let mut bi = br.partition_point(|x| (x.col as usize) < a);
    let first = spans.partition_point(|s| s.end <= a);
    for s in &spans[first..] {
        if s.start >= b { break; } let (mut i, e) = (s.start.max(a), s.end.min(b)); let (c, bold, it) = style(s.tok, th);
        while let Some(x) = br.get(bi) && (x.col as usize) < e { bi += 1; let k = x.col as usize; if x.cls == 0 || k < i { continue; } if k > i { push(i, k, c, bold, it); } push(k, k + 1, bracket(x.cls, th.dark), bold, it); i = k + 1; }
        if i < e { push(i, e, c, bold, it); }
    }
    job
}
/// CSS `text-decoration: underline wavy`
pub fn wave(p: &Painter, x0: f32, x1: f32, y: f32, c: Color32) {
    let (h, s) = (1.6f32, 1.0f32); let n = (((x1 - x0) / s).ceil() as usize).max(1);
    p.add(Shape::line((0..=n).map(|i| { let x = (x0 + i as f32 * s).min(x1); pos2(x, y + h * ((x - x0) * std::f32::consts::TAU / 6.85).sin()) }).collect(), Stroke::new(1.0, c)));
}
pub fn dotted(p: &Painter, x0: f32, x1: f32, y: f32, c: Color32) { let mut x = x0 + 1.0; while x < x1 { p.circle_filled(pos2(x, y), 1.0, c); x += 4.0; } }
/// Arrow of a foldable (points down) or folded (points right) line; `x`: left edge of the text, `y`: top of the line.
pub fn chevron(p: &Painter, x: f32, y: f32, size: f32, folded: bool, c: Color32) {
    let s = Stroke::new(1.5, c);
    if folded { let q = pos2(x - 17.0 + 3.25, y + 0.8 * size - 3.0 + 3.25); p.line(vec![q + vec2(0.0, -3.7), q + vec2(3.7, 0.0), q + vec2(0.0, 3.7)], s); }
    else { let q = pos2(x - 15.0 + 3.25, y + 0.8 * size - 5.0 + 3.25); p.line(vec![q + vec2(-3.7, 0.0), q + vec2(0.0, 3.7), q + vec2(3.7, 0.0)], s); }
}
/// Rectangle with 5 px round corners where wanted (nw, ne, se, sw). Straight edges are not blurred, so rows join without seams.
pub fn rounded(m: &mut Mesh, r: Rect, round: [bool; 4], c: Color32, ppp: f32) {
    let k = 5f32.min(r.width() / 2.0).min(r.height() / 2.0); let half = 0.5 / ppp;
    m.add_colored_rect(Rect::from_min_max(pos2(r.left() + k, r.top()), pos2(r.right() - k, r.bottom())), c);
    m.add_colored_rect(Rect::from_min_max(pos2(r.left(), r.top() + k), pos2(r.left() + k, r.bottom() - k)), c); m.add_colored_rect(Rect::from_min_max(pos2(r.right() - k, r.top() + k), pos2(r.right(), r.bottom() - k)), c);
    for (i, on) in round.into_iter().enumerate() {
        let (sx, sy) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i]; let o = pos2(if sx < 0.0 { r.left() + k } else { r.right() - k }, if sy < 0.0 { r.top() + k } else { r.bottom() - k });
        if !on { m.add_colored_rect(Rect::from_two_pos(o, o + vec2(sx * k, sy * k)), c); continue; }
        let b = m.vertices.len() as u32; m.colored_vertex(o, c);
        for j in 0..=6u32 { let (s, z) = (j as f32 / 6.0 * std::f32::consts::FRAC_PI_2).sin_cos(); let d = vec2(z * sx, s * sy); m.colored_vertex(o + d * (k - half), c); m.colored_vertex(o + d * (k + half), Color32::TRANSPARENT);
            if j > 0 { let q = b + 1 + j * 2; m.add_triangle(b, q - 2, q); m.add_triangle(q - 2, q - 1, q); m.add_triangle(q - 1, q + 1, q); } }
    }
}
