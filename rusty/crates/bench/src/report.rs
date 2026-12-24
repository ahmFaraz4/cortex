//! Raw data as CSV and JSON, and a Markdown table made from them. The text only says what the intervals support.
use crate::stats::{diff_ci, median, quantile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One measured event. `gap` = time between the last two looks at the screen (resolution of this value), `state` = "tex"
/// (a TeX program ran when the key was pressed) or "after" (just before or after one).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sample { pub app: String, pub session: usize, pub phase: String, pub seq: usize, pub ms: f64, pub gap: f64, pub state: String }
/// One value per session.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Value { pub app: String, pub session: usize, pub name: String, pub v: f64 }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Data { pub machine: serde_json::Value, pub versions: serde_json::Value, pub order: Vec<String>, pub samples: Vec<Sample>, pub values: Vec<Value>, pub notes: Vec<String> }

impl Data {
    pub fn csv(&self) -> String {
        let mut o = String::from("app,session,metric,seq,value,poll_gap_ms,state\n");
        for s in &self.samples { o += &format!("{},{},{},{},{:.3},{:.3},{}\n", s.app, s.session, s.phase, s.seq, s.ms, s.gap, s.state); }
        for v in &self.values { o += &format!("{},{},{},,{:.3},,\n", v.app, v.session, v.name, v.v); }
        o
    }
    fn runs(&self, app: &str, m: &str) -> Vec<Vec<f64>> {
        let n: BTreeSet<usize> = self.samples.iter().map(|s| s.session).chain(self.values.iter().map(|v| v.session)).collect();
        n.into_iter().map(|i| self.samples.iter().filter(|s| s.app == app && s.session == i && s.phase == m).map(|s| s.ms).chain(self.values.iter().filter(|v| v.app == app && v.session == i && v.name == m).map(|v| v.v)).collect::<Vec<_>>()).filter(|v: &Vec<f64>| !v.is_empty()).collect()
    }
    fn table(&self, title: &str, names: &[String]) -> String {
        let mut o = format!("### {title}\n\n| Metric | Cortex (Electron): median [quartiles], p95 | n (runs) | rustyCortex: median [quartiles], p95 | n (runs) | Difference of the medians, 95 % interval | Reading |\n|---|---|---|---|---|---|---|\n");
        for m in names {
            let (a, b) = (self.runs("old", m), self.runs("new", m)); if a.is_empty() && b.is_empty() { continue; }
            let cell = |r: &[Vec<f64>]| { let v: Vec<f64> = r.concat(); if v.is_empty() { return ("–".to_string(), "0".to_string()); } (format!("{:.1} [{:.1} – {:.1}]{}", median(&v), quantile(&v, 0.25), quantile(&v, 0.75), if v.len() >= 20 { format!(", {:.1}", quantile(&v, 0.95)) } else { String::new() }), format!("{} ({})", v.len(), r.len())) };
            let ((ca, na), (cb, nb)) = (cell(&a), cell(&b));
            let (d, t) = match diff_ci(&a, &b, 4000) { Some((l, h)) => (format!("{:+.1} [{l:+.1}, {h:+.1}]", median(&b.concat()) - median(&a.concat())), if h < 0.0 { "rustyCortex lower" } else if l > 0.0 { "Cortex lower" } else { "no clear difference" }), None => ("–".into(), "too few runs") };
            o += &format!("| {m} | {ca} | {na} | {cb} | {nb} | {d} | {t} |\n");
        }
        o + "\n"
    }
    pub fn markdown(&self) -> String {
        let phases: BTreeSet<String> = self.samples.iter().map(|s| s.phase.clone()).collect();
        let mut names: Vec<String> = vec![]; for v in &self.values { if !names.contains(&v.name) && !v.name.contains("(this run)") && v.name != "poll gap at start ms" { names.push(v.name.clone()); } }
        let pick = |f: &dyn Fn(&str) -> bool| phases.iter().filter(|p| f(p)).cloned().collect::<Vec<_>>();
        let gaps = |a: &str| { let v: Vec<f64> = self.samples.iter().filter(|s| s.app == a && s.phase.starts_with("typing")).map(|s| s.gap).collect(); format!("{:.1} ms (p95 {:.1})", median(&v), quantile(&v, 0.95)) };
        let m = &self.machine; let mut o = String::from("## Results\n\n");
        o += &format!("Machine: {}, {} logical processors, {} GB, display adapter {}, {} at {} Hz, {} build {}.\n\n", s(&m["cpu"]), m["logical_cpus"], m["ram_gb"], m["display_adapters"], m["screen"], m["refresh_hz"], s(&m["windows"]), s(&m["build"]));
        o += &format!("Versions: {}. Order of the runs: {}. Time between two looks at the screen while typing: Cortex {}, rustyCortex {}; no value is more exact than that.\n\n", self.versions, self.order.join(", "), gaps("old"), gaps("new"));
        o += &self.table("Time until the change is on the screen (ms)", &pick(&|p| !p.contains("during compile")));
        // the compile phase is also split by whether TeX really ran at that moment
        let mut d = self.clone(); let names2 = pick(&|p| p.contains("during compile")); let mut all = names2.clone();
        for p in &names2 { for (st, t) in [("tex", "TeX running"), ("after", "just before / after TeX")] { let n = format!("{p}, {t}"); d.samples.extend(self.samples.iter().filter(|s| &s.phase == p && s.state == st).map(|s| Sample { phase: n.clone(), ..s.clone() })); all.push(n); } }
        o += &d.table("Typing while compiles run (ms)", &all);
        o += &self.table("Start-up, CPU and memory (one value per start)", &names);
        if !self.notes.is_empty() { o += "Notes of the runs:\n\n"; for n in &self.notes { o += &format!("- {n}\n"); } }
        o
    }
}
fn s(v: &serde_json::Value) -> &str { v.as_str().unwrap_or("?") }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn claims_only_what_the_interval_shows() {
        let mut d = Data::default();
        for app in ["old", "new"] { for session in 0..5 { for seq in 0..20 {
            let j = (seq * 7 % 10) as f64; d.samples.push(Sample { app: app.into(), session, phase: "typing A".into(), seq, ms: j + if app == "new" { 10.0 } else { 40.0 }, gap: 1.0, state: "".into() });
            d.samples.push(Sample { app: app.into(), session, phase: "typing B".into(), seq, ms: 20.0 + j, gap: 1.0, state: "".into() });
        } } }
        d.values.push(Value { app: "old".into(), session: 0, name: "x".into(), v: 1.0 });
        let m = d.markdown(); let l = |n: &str| m.lines().find(|l| l.starts_with(&format!("| {n} "))).unwrap().to_string();
        assert!(l("typing A").ends_with("rustyCortex lower |") && l("typing B").ends_with("no clear difference |") && l("x").ends_with("too few runs |"));
        assert_eq!(d.csv().lines().count(), 402);
    }
}
