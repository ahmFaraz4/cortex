//! `rusty-bench` – compares Cortex (Electron) and rustyCortex from the outside: it starts the real apps, sends real key and
//! mouse events and looks at the screen until the result is painted. Both apps get the same method, files and settings.
//! Windows only. It works on its own temporary copy of a generated project, never on real ones.
#![cfg_attr(not(windows), allow(dead_code))]
mod find;
mod gen_project;
mod report;
mod stats;
#[cfg(windows)] mod run;
#[cfg(windows)] mod screen;
#[cfg(windows)] mod win;

const HELP: &str = "rusty-bench [--app old|new|both] [--out <folder>] [--runs 3] [--keys 60] [--sizes 1600x900,1000x640]
            [--old <Cortex.exe>] [--new <rustycortex.exe>] [--shots] [--quick] [--yes]
            [--gdi]  (copy the screen instead of desktop duplication)
            [--cores <n>]  (only n processors for the apps: shows how much of a time is computing)
rusty-bench --keyboard-test [--app …]   real keys of the German layout, clipboard, saving; compares the file
rusty-bench --frames-test <exe> [--plain] [--args a|b] [--label name] [--sizes …]   pictures and processor time per picture
rusty-bench --report <results.json>      prints the tables of an earlier run again

Measures start-up, typing, typing during compiles, scrolling, tab switches, memory and CPU of Cortex and rustyCortex.
Default: both installed apps, results in the folder rusty-bench-results. About 3 to 4 minutes per run and app.";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let val = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1).cloned()); let has = |k: &str| a.iter().any(|x| x == k);
    if has("--help") || has("-h") { return println!("{HELP}"); }
    if let Some(f) = val("--report") { let d: report::Data = serde_json::from_str(&std::fs::read_to_string(f).expect("results.json")).expect("results of rusty-bench"); return println!("{}", d.markdown()); }
    #[cfg(not(windows))]
    { eprintln!("rusty-bench measures on Windows only.\n\n{HELP}"); std::process::exit(2); }
    #[cfg(windows)]
    {
        use std::path::PathBuf;
        win::init();
        let app = val("--app").unwrap_or("both".into()); let num = |k: &str, d: usize| val(k).and_then(|v| v.parse().ok()).unwrap_or(d); let runs = num("--runs", 3);
        let sizes: Vec<(i32, i32)> = val("--sizes").unwrap_or("1600x900,1000x640".into()).split(',').filter_map(|s| s.split_once('x')).filter_map(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).collect();
        let out = PathBuf::from(val("--out").unwrap_or("rusty-bench-results".into())); let apps: Vec<(&str, PathBuf)> = ["old", "new"].into_iter().filter(|x| app == "both" || app == *x).map(|x| (x, val(&format!("--{x}")).map(PathBuf::from).unwrap_or_else(|| run::installed(x)))).collect();
        if apps.is_empty() || sizes.is_empty() { println!("{HELP}"); std::process::exit(2); }
        if val("--frames-test").is_none() { for (n, p) in &apps { if !p.exists() { eprintln!("{} not found: {}", n, p.display()); std::process::exit(2); } } }
        println!("ATTENTION: for about {} minutes this program takes over the KEYBOARD FOCUS and the MOUSE.", runs * apps.len() * 4);
        println!("Do not touch keyboard or mouse. It types only into the tested app and stops if another window comes to the front.\nIt works on a temporary test project; your projects and settings are not opened. Close Cortex and rustyCortex first.\nFor steady values: plug in the power supply, close other programs, keep the screen on.");
        if (app != "new" || !has("--keyboard-test")) && win::running("cortex.exe") || win::running("rustycortex.exe") { eprintln!("\nCortex or rustyCortex is still running. Close it and start again."); std::process::exit(2); }
        if !has("--yes") { println!("\nPress Enter to begin, Ctrl+C to cancel."); let _ = std::io::stdin().read_line(&mut String::new()); }
        std::fs::create_dir_all(&out).expect("results folder"); let work = std::env::temp_dir().join(format!("rusty-bench-{}", std::process::id()));
        let mut d = report::Data { machine: { let mut m = win::machine(); m["screen_capture"] = screen::Screen::new(has("--gdi")).method.into(); println!("\nScreen: {}", m["screen_capture"]); m }, versions: serde_json::json!({}), ..Default::default() };
        for (n, p) in &apps { d.versions[*n] = serde_json::json!({"exe_mb": p.metadata().map(|m| m.len() / 1048576).unwrap_or(0)}); }
        let one = |d: &mut report::Data, (n, p): &(&str, PathBuf), session: usize, warm: bool| {
            println!("\n== {n}, {}", if warm { "warm-up start".into() } else { format!("run {session} of {runs}") });
            let c = run::Cfg { exe: p.clone(), app: n.to_string(), session, work: work.clone(), keys: num("--keys", 60), sizes: sizes.clone(), shots: (has("--shots") && session <= 1).then(|| out.clone()), quick: has("--quick"), cores: num("--cores", 0) as u32, gdi: has("--gdi") };
            let o = run::session(&c, warm); d.samples.extend(o.samples); d.values.extend(o.values); d.notes.extend(o.notes); if !warm { d.order.push(n.to_string()); }
        };
        if let Some(exe) = val("--frames-test") {
            let extra: Vec<String> = val("--args").map(|x| x.split('|').map(String::from).collect()).unwrap_or_default();
            println!("\n== frames: {}", val("--label").unwrap_or(exe.clone())); run::frames(&run::Cfg { exe: exe.into(), app: val("--label").unwrap_or("app".into()), session: 0, work: work.clone(), keys: 0, sizes, shots: Some(out.clone()), quick: false, cores: num("--cores", 0) as u32, gdi: false }, has("--plain"), &extra);
            let _ = std::fs::remove_dir_all(&work); return;
        }
        if has("--keyboard-test") {
            let mut ok = true; for (n, p) in &apps { println!("\n== keyboard test: {n}"); ok &= run::keyboard(&run::Cfg { exe: p.clone(), app: n.to_string(), session: 0, work: work.clone(), keys: 0, sizes: sizes.clone(), shots: Some(out.clone()), quick: false, cores: 0, gdi: true }); }
            let _ = std::fs::remove_dir_all(&work); std::process::exit(!ok as i32);
        }
        for a in &apps { one(&mut d, a, 0, true); }
        // ABBA: every app is as often first as second, so slow drifts of the machine hit both
        for i in 1..=runs { let mut o: Vec<_> = apps.iter().collect(); if i % 2 == 0 { o.reverse(); } for a in o { one(&mut d, a, i, false); std::fs::write(out.join("results.json"), serde_json::to_string_pretty(&d).unwrap()).unwrap(); } }
        let _ = std::fs::remove_dir_all(&work);
        std::fs::write(out.join("raw.csv"), d.csv()).unwrap(); std::fs::write(out.join("results.md"), d.markdown()).unwrap();
        println!("\n{}\nSaved in {}", d.markdown(), out.display());
        if d.notes.iter().any(|n| n.contains("stopped") || n.contains("does not start")) { std::process::exit(1); }
    }
}
