//! Medians, quartiles and a two-stage bootstrap: values of one app start belong together (same windows, same caches), so
//! whole starts are drawn first and then values inside them. Drawing single keys would make the interval far too narrow.
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    pub fn below(&mut self, n: usize) -> usize { (self.next() % n.max(1) as u64) as usize }
    pub fn f(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 }
}
/// Linear interpolation between the ordered values.
pub fn quantile(v: &[f64], q: f64) -> f64 {
    if v.is_empty() { return f64::NAN; }
    let mut s = v.to_vec(); s.sort_by(f64::total_cmp);
    let x = (s.len() - 1) as f64 * q; let i = x as usize;
    if i + 1 < s.len() { s[i] + (s[i + 1] - s[i]) * (x - i as f64) } else { s[i] }
}
pub fn median(v: &[f64]) -> f64 { quantile(v, 0.5) }
/// 95 % interval of median(b) − median(a); `a` and `b` are lists of runs. None with fewer than 3 runs on a side.
pub fn diff_ci(a: &[Vec<f64>], b: &[Vec<f64>], rounds: usize) -> Option<(f64, f64)> {
    if a.len() < 3 || b.len() < 3 { return None; }
    let mut r = Rng(0x9e3779b97f4a7c15);
    let mut draw = |g: &[Vec<f64>]| { let mut v = vec![]; for _ in 0..g.len() { let c = &g[r.below(g.len())]; for _ in 0..c.len() { v.push(c[r.below(c.len())]); } } median(&v) };
    let mut d: Vec<f64> = (0..rounds).map(|_| { let x = draw(a); draw(b) - x }).collect();
    d.sort_by(f64::total_cmp);
    Some((quantile(&d, 0.025), quantile(&d, 0.975)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quantiles() { assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0); assert_eq!(quantile(&[0.0, 10.0], 0.25), 2.5); assert!(median(&[]).is_nan()); }
    #[test]
    fn interval_covers_and_excludes() {
        let mut r = Rng(7); let mut runs = |m: f64| (0..5).map(|_| (0..40).map(|_| m + r.f() * 4.0).collect()).collect::<Vec<Vec<f64>>>();
        let (a, b, c) = (runs(10.0), runs(10.0), runs(20.0));
        let (l, h) = diff_ci(&a, &b, 500).unwrap(); assert!(l < 0.6 && h > -0.6);
        let (l, h) = diff_ci(&a, &c, 500).unwrap(); assert!(l > 8.0 && h < 12.0);
        assert!(diff_ci(&a[..2], &b, 10).is_none());
    }
    #[test]
    fn clusters_widen_the_interval() { // runs that differ a lot from each other must give a wide interval even with many keys
        let g = |m: &[f64]| m.iter().map(|x| vec![*x; 100]).collect::<Vec<_>>();
        let (l, h) = diff_ci(&g(&[1.0, 5.0, 9.0]), &g(&[1.0, 5.0, 9.0]), 500).unwrap(); assert!(h - l >= 8.0);
    }
}
