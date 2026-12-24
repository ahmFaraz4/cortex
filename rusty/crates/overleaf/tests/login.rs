//! The real sign-in window (WebView2) against the stand-in, never overleaf.com. Its own `main`, because the window is a second
//! process of the same exe. Windows only; needs a desktop.
#[cfg(not(windows))]
fn main() { println!("sign-in window: skipped, needs Windows"); }
#[cfg(windows)]
fn main() {
    use rc_overleaf::{fake::{Fake, P}, login, Jar, Web}; use std::{sync::Arc, time::Duration};
    if let Some(c) = login::main() { std::process::exit(c); }
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(150)); eprintln!("sign-in window: no end after 150 s"); std::process::exit(1); });
    let f = Fake::new(); f.with(|s| { s.cookie = Some("overleaf_session2=from-window".into()); }); let d = std::env::temp_dir().join(format!("rc-ol-login-{}", std::process::id())); let jar = Arc::new(Jar::memory());
    let web = Web::with_site(&f.url(), jar.clone(), Duration::from_secs(5), |s| println!("{s}")); assert!(web.review(P).is_err(), "not signed in yet"); f.with(|s| s.login = true);
    assert_eq!(login::sign_in(&jar, &f.url(), &d), Ok(true)); assert!(jar.has_session()); assert_eq!(web.who().unwrap().as_deref(), Some("me@example.org")); assert_eq!(web.review(P).unwrap().files.len(), 2); println!("signed in through the window: ok");
    // closing the app's end closes the window: no answer
    f.with(|s| s.login = false); login::forget(&d); jar.clear(); let (j, u, e) = (jar.clone(), f.url(), d.clone()); let t = std::thread::spawn(move || login::sign_in(&j, &u, &e)); std::thread::sleep(Duration::from_secs(6)); assert!(!t.is_finished()); let (j, u, e) = (jar.clone(), f.url(), d.clone()); let t2 = std::thread::spawn(move || login::sign_in(&j, &u, &e)); std::thread::sleep(Duration::from_secs(1)); assert!(!t2.is_finished() && !t.is_finished(), "second call waits for the same window");
    login::forget(&d); assert_eq!((t.join().unwrap(), t2.join().unwrap()), (Ok(false), Ok(false))); assert!(!jar.has_session()); login::forget(&d); assert!(!d.exists(), "data of the web view removed"); println!("closed without signing in, data removed: ok");
}
