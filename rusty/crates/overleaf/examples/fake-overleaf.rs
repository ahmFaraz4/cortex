//! `cargo run -p rc-overleaf --features fake --example fake-overleaf [port]`: local stand-in for overleaf.com; with a second
//! argument (an empty folder) also for its Git bridge.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let f = rc_overleaf::fake::Fake::on(a.first().and_then(|p| p.parse().ok()).unwrap_or(4599)); println!("fake overleaf on {}", f.url());
    if let Some(d) = a.get(1) { println!("git base {}", f.git_bridge(std::path::Path::new(d))); } loop { std::thread::park(); }
}
