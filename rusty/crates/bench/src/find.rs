//! Finds the typed text on the screen without knowing the app: the same letter is typed several times and the only thing
//! that then moves by a constant step is the text at the caret.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }
/// Position of character 0 (left edge), width of a character, top and height of the text row, in pixels of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row { pub x0: f64, pub adv: f64, pub top: i32, pub h: i32 }

pub fn differs(a: u32, b: u32) -> bool { a != b && (0..3).map(|i| ((a >> (8 * i) & 255) as i32 - (b >> (8 * i) & 255) as i32).abs()).sum::<i32>() > 30 }
pub fn changed(a: &[u32], b: &[u32]) -> usize { a.iter().zip(b).filter(|(x, y)| differs(**x, **y)).count() }

/// Bounding boxes of the changed areas (areas closer than about 4 px count as one).
pub fn boxes(a: &[u32], b: &[u32], w: usize) -> Vec<Rect> {
    const T: usize = 4; let h = a.len() / w; let (tw, th) = (w.div_ceil(T), h.div_ceil(T));
    let mut tile: Vec<Option<Rect>> = vec![None; tw * th];
    for (i, (p, q)) in a.iter().zip(b).enumerate() { if p != q && differs(*p, *q) {
        let (x, y) = (i % w, i / w); let c = Rect { l: x as i32, t: y as i32, r: x as i32 + 1, b: y as i32 + 1 };
        let t = &mut tile[y / T * tw + x / T]; *t = Some(t.map_or(c, |o| join(o, c)));
    } }
    let mut out = vec![];
    for s in 0..tile.len() {
        let Some(mut r) = tile[s].take() else { continue }; let mut todo = vec![s];
        while let Some(i) = todo.pop() { let (x, y) = ((i % tw) as i32, (i / tw) as i32); for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let (nx, ny) = (x + dx, y + dy); if nx < 0 || ny < 0 || nx >= tw as i32 || ny >= th as i32 { continue; }
            let n = ny as usize * tw + nx as usize; if let Some(o) = tile[n].take() { r = join(r, o); todo.push(n); }
        } }
        out.push(r);
    }
    out
}
fn join(a: Rect, b: Rect) -> Rect { Rect { l: a.l.min(b.l), t: a.t.min(b.t), r: a.r.max(b.r), b: a.b.max(b.b) } }

/// `steps[i]` = changed areas after letter number i was typed.
pub fn row(steps: &[Vec<Rect>]) -> Option<Row> {
    let n = steps.len(); if n < 5 { return None; }
    let mut best: Option<(usize, i32, Row)> = None;
    for (i, a) in steps[1].iter().enumerate() { let _ = i; for b in &steps[2] {
        let d = b.l - a.l; if !(4..=60).contains(&d) || (a.t - b.t).abs() > 6 || a.b - a.t > 90 || a.r - a.l > 3 * d + 8 { continue; }
        let mut hits = vec![(1usize, *a), (2, *b)];
        for (k, s) in steps.iter().enumerate().skip(3) {
            let (k0, l0) = (hits[0].0, hits[0].1); let (k1, l1) = hits[hits.len() - 1]; let step = (l1.l - l0.l) as f64 / (k1 - k0) as f64; let want = l0.l as f64 + step * (k - k0) as f64;
            if let Some(c) = s.iter().filter(|c| (c.t - a.t).abs() <= 6 && (c.l as f64 - want).abs() <= 4.0).min_by_key(|c| (c.l as f64 - want).abs() as i32) { hits.push((k, *c)); }
        }
        if hits.len() < n - 2 { continue; }
        // least squares of the right edges: the caret is drawn there right after typing, so they are steadier than the left ones
        let m = hits.len() as f64; let (sx, sy) = hits.iter().fold((0.0, 0.0), |(p, q), (k, c)| (p + *k as f64, q + c.l as f64)); let (mx, my) = (sx / m, sy / m);
        let adv = hits.iter().map(|(k, c)| (*k as f64 - mx) * (c.l as f64 - my)).sum::<f64>() / hits.iter().map(|(k, _)| (*k as f64 - mx).powi(2)).sum::<f64>();
        let top = hits.iter().map(|h| h.1.t).min().unwrap(); let bot = hits.iter().map(|h| h.1.b).max().unwrap();
        let r = Row { x0: my - adv * mx, adv, top, h: bot - top }; let err: i32 = hits.iter().map(|(k, c)| (c.l as f64 - (r.x0 + adv * *k as f64)).abs() as i32).sum();
        if best.is_none_or(|(l, e, _)| hits.len() > l || hits.len() == l && err < e) { best = Some((hits.len(), err, r)); }
    } }
    best.map(|b| b.2)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn paint(p: &mut [u32], w: usize, r: Rect, c: u32) { for y in r.t..r.b { for x in r.l..r.r { p[y as usize * w + x as usize] = c; } } }
    #[test]
    fn finds_the_moving_text() {
        let (w, h) = (400, 200); let mut p = vec![0u32; w * h]; let mut steps = vec![];
        for i in 0..8 { let q = p.clone(); let x = 50 + (i as f64 * 8.1) as i32;
            paint(&mut p, w, Rect { l: x, t: 80, r: x + 2, b: 98 }, 0); paint(&mut p, w, Rect { l: x + 1, t: 84, r: x + 7, b: 94 }, 0xffffff); paint(&mut p, w, Rect { l: x + 8, t: 80, r: x + 10, b: 98 }, 0xffffff); // glyph and caret
            paint(&mut p, w, Rect { l: 300, t: 20, r: 320, b: 30 }, if i % 2 == 0 { 0x808080 } else { 0 }); // a counter somewhere else
            steps.push(boxes(&q, &p, w)); }
        let r = row(&steps).unwrap(); assert!((r.adv - 8.1).abs() < 0.3 && (r.x0 - 50.0).abs() < 3.0, "{r:?}"); assert!(r.top == 80 && r.h == 18);
    }
    #[test]
    fn nothing_moves() { let s = vec![vec![Rect { l: 5, t: 5, r: 9, b: 9 }]; 8]; assert!(row(&s).is_none()); }
}
