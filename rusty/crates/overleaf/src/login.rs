//! Sign-in to overleaf.com in a window of its own: the only place with a web view (WebView2), in a separate process of the
//! same exe (`rustycortex --overleaf-login <site> <folder>`), so that nothing of a browser is loaded into the app.
//! The user may sign in with Google, ORCID, an institution …, so moving between https pages is free; no password passes
//! through rustyCortex. When Overleaf shows the project list, the cookies of overleaf.com go to the app through the pipe of
//! the process, are kept encrypted ([`Jar`]), and the window closes.
use crate::{Cookie, Jar};
use parking_lot::Mutex;
use std::{io::{BufRead, BufReader, Write}, path::Path, process::{ChildStdin, Command, Stdio}, sync::atomic::{AtomicBool, Ordering}, time::Duration};
use url::Url;

pub const FLAG: &str = "--overleaf-login"; pub const TITLE: &str = "Sign in to Overleaf";
/// Pages that may open as a second window (sign-in of other services); other links go to the normal browser.
const POPUP: [&str; 6] = ["overleaf.com", "google.com", "orcid.org", "apple.com", "microsoftonline.com", "live.com"];
fn below(host: &str, d: &str) -> bool { let h = host.to_lowercase(); h == d || h.strip_suffix(d).is_some_and(|x| x.ends_with('.')) }
/// The real service, or a stand-in on this computer (tests).
fn site_ok(s: &str) -> bool { s == crate::web::SITE || Url::parse(s).is_ok_and(|u| u.scheme() == "http" && u.host_str() == Some("127.0.0.1")) }
fn of_site(u: &Url, site: &str) -> bool { u.scheme() == "https" && below(u.host_str().unwrap_or(""), "overleaf.com") || site != crate::web::SITE && u.origin() == Url::parse(site).map_or(url::Origin::new_opaque(), |s| s.origin()) }
/// Signed in: Overleaf shows the project list or a project.
#[cfg_attr(not(windows), allow(dead_code))]
fn finished(url: &str, site: &str) -> bool { Url::parse(url).is_ok_and(|u| of_site(&u, site) && (u.path() == "/project" || u.path().starts_with("/project/"))) }
/// Only https pages.
#[cfg_attr(not(windows), allow(dead_code))]
fn may_go(url: &str, site: &str) -> bool { Url::parse(url).is_ok_and(|u| u.scheme() == "https" || of_site(&u, site)) }
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum Popup { Window, Browser, No }
#[cfg_attr(not(windows), allow(dead_code))]
fn popup(url: &str) -> Popup { match Url::parse(url) { Ok(u) if u.scheme() == "https" && POPUP.iter().any(|d| below(u.host_str().unwrap_or(""), d)) => Popup::Window, Ok(u) if matches!(u.scheme(), "http" | "https") => Popup::Browser, _ => Popup::No } }

/// What the window's process answers, in one line.
#[derive(serde::Serialize, serde::Deserialize)]
enum Answer { SignedIn(Vec<Cookie>), Failed(String) }

struct Open { stdin: Option<ChildStdin>, pid: u32 }
static OPEN: Mutex<Option<Open>> = Mutex::new(None); static LAST: AtomicBool = AtomicBool::new(false);
fn marker(dir: &Path) -> std::path::PathBuf { dir.with_extension("delete") }

/// Shows the window and waits until it is closed. true: the new session is in `jar`. While it is open, a second call
/// brings it to the front and waits for the same result. `dir`: data of the web view, used by nothing else.
pub fn sign_in(jar: &Jar, site: &str, dir: &Path) -> Result<bool, String> {
    if !cfg!(windows) { return Err("The sign-in window needs Windows.".into()); } if !site_ok(site) { return Err("Unknown address".into()); }
    let mut g = OPEN.lock();
    if let Some(o) = &mut *g { front(o); drop(g); while OPEN.lock().is_some() { std::thread::sleep(Duration::from_millis(100)); } return Ok(LAST.load(Ordering::SeqCst)); }
    let e = |e: std::io::Error| e.to_string(); let mut c = Command::new(std::env::current_exe().map_err(e)?).arg(FLAG).arg(site).arg(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(e)?;
    let mut o = Open { stdin: c.stdin.take(), pid: c.id() }; front(&mut o); *g = Some(o); drop(g);
    // the cookies come before the process ends; nothing = the window was closed
    let mut l = String::new(); let r = BufReader::new(c.stdout.take().unwrap()).read_line(&mut l); let _ = c.wait();
    let r = r.map_err(e).and_then(|_| if l.trim().is_empty() { Ok(false) } else { match serde_json::from_str(&l).map_err(|_| "unexpected answer of the sign-in window")? { Answer::SignedIn(c) => jar.replace(c).map(|()| true).map_err(|e| e.message), Answer::Failed(e) => Err(e) } });
    LAST.store(r == Ok(true), Ordering::SeqCst); *OPEN.lock() = None; r
}
fn front(o: &mut Open) {
    #[cfg(windows)] unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(o.pid); }
    let _ = o.pid; if let Some(i) = &mut o.stdin { let _ = i.write_all(b"front\n").and_then(|()| i.flush()); }
}
/// Signing out: closes the window and removes everything the web view has stored (cookies, storage, cache).
pub fn forget(dir: &Path) {
    if let Some(o) = &mut *OPEN.lock() { o.stdin = None; }                       // end of its input: it closes itself
    if !dir.exists() { return; } let _ = std::fs::write(marker(dir), b""); remove(dir, 20);
}
/// WebView2 needs a moment to let go of its files. What cannot be removed now is removed before the next window opens.
fn remove(dir: &Path, tries: u32) -> bool {
    for i in 0..tries { if i > 0 { std::thread::sleep(Duration::from_millis(150)); } match std::fs::remove_dir_all(dir) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => {} _ => { let _ = std::fs::remove_file(marker(dir)); return true; } } } false
}

/// First thing in `main`: this process is the sign-in window if it was started as one. Returns its exit code.
pub fn main() -> Option<i32> {
    let a: Vec<String> = std::env::args().skip(1).collect(); if a.first().map(String::as_str) != Some(FLAG) { return None; }
    let [_, site, dir] = &a[..] else { return Some(2) }; if !site_ok(site) { return Some(2); } let dir = Path::new(dir);
    let fresh = !marker(dir).exists() || remove(dir, 20);
    match window(site, dir, !fresh) { Ok(()) => Some(0), Err(e) => { answer(&Answer::Failed(e)); Some(1) } }
}
fn answer(a: &Answer) { let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{}", serde_json::to_string(a).unwrap_or_default()).and_then(|()| o.flush()); }

#[cfg(not(windows))]
fn window(_: &str, _: &Path, _: bool) -> Result<(), String> { Err("The sign-in window needs Windows.".into()) }
#[cfg(windows)]
fn window(site: &str, dir: &Path, private: bool) -> Result<(), String> {
    use tao::{dpi::LogicalSize, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, platform::{run_return::EventLoopExtRunReturn, windows::IconExtWindows}, window::{Icon, WindowBuilder}};
    enum E { Look, Front, End }
    let mut el = EventLoopBuilder::<E>::with_user_event().build(); let icon = Icon::from_resource(1, None).ok();
    let w = WindowBuilder::new().with_title(TITLE).with_inner_size(LogicalSize::new(1000.0, 800.0)).with_min_inner_size(LogicalSize::new(420.0, 500.0)).with_window_icon(icon).build(&el).map_err(|e| e.to_string())?;
    let (p, t, q) = (el.create_proxy(), el.create_proxy(), el.create_proxy()); let (s, s2) = (site.to_string(), site.to_string()); let mut cx = wry::WebContext::new(Some(dir.into()));
    let view = wry::WebViewBuilder::new_with_web_context(&mut cx).with_url(format!("{site}/login")).with_incognito(private).with_devtools(false)
        .with_navigation_handler(move |u| may_go(&u, &s)).with_permission_handler(|_| wry::PermissionResponse::Deny).with_download_started_handler(|_, _| false)
        .with_new_window_req_handler(move |u, _| { if of_site(&Url::parse(&u).unwrap_or_else(|_| Url::parse("about:blank").unwrap()), &s2) { return wry::NewWindowResponse::Allow; } match popup(&u) { Popup::Window => wry::NewWindowResponse::Allow, Popup::Browser => { browser(&u); wry::NewWindowResponse::Deny } Popup::No => wry::NewWindowResponse::Deny } })
        // the address is checked in the event loop: after a new page, and when only the address or title changes
        .with_on_page_load_handler(move |_, _| { let _ = p.send_event(E::Look); }).with_document_title_changed_handler(move |_| { let _ = t.send_event(E::Look); })
        .build(&w).map_err(|e| format!("The sign-in window could not be opened. It needs Microsoft Edge WebView2 ({e})."))?;
    // the app asks for the window to come to the front; when the app ends, the window closes
    std::thread::spawn(move || { for l in std::io::stdin().lock().lines() { if l.is_err() || q.send_event(E::Front).is_err() { break; } } let _ = q.send_event(E::End); });
    el.run_return(|e, _, flow| {
        *flow = ControlFlow::Wait;
        match e {
            Event::WindowEvent { event: WindowEvent::CloseRequested, window_id, .. } if window_id == w.id() => *flow = ControlFlow::Exit,
            Event::UserEvent(E::End) => *flow = ControlFlow::Exit, Event::UserEvent(E::Front) => { w.set_minimized(false); w.set_visible(true); w.set_focus(); }
            Event::UserEvent(E::Look) => if view.url().is_ok_and(|u| finished(&u, site)) && let Ok(l) = view.cookies() {
                let host = Url::parse(site).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
                // cookies of other services stay in the web view
                let l: Vec<Cookie> = l.into_iter().filter_map(|c| { let d = c.domain()?.to_lowercase(); (below(&d, "overleaf.com") || d == host).then(|| Cookie { name: c.name().into(), value: c.value().into(), path: c.path().unwrap_or("/").into(), secure: c.secure().unwrap_or(false), expires: c.expires_datetime().map(|t| t.unix_timestamp() * 1000).filter(|t| *t > 0), host_only: false, domain: d }) }).collect();
                if l.iter().any(|c| c.name.to_lowercase().contains("sess")) { answer(&Answer::SignedIn(l)); *flow = ControlFlow::Exit; }
            },
            _ => {}
        }
    });
    Ok(())
}
#[cfg(windows)]
fn browser(u: &str) { let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>(); let (v, u) = (w("open"), w(u)); unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(std::ptr::null_mut(), v.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), 1); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules() {
        let s = crate::web::SITE; for u in ["https://www.overleaf.com/project", "https://de.overleaf.com/project/5f0000000000000000000001", "https://www.overleaf.com/project?x=1"] { assert!(finished(u, s), "{u}"); }
        for u in ["https://www.overleaf.com/login", "https://www.overleaf.com/projects-x", "http://www.overleaf.com/project", "https://overleaf.com.evil.org/project", "https://evil.org/project", "https://notoverleaf.com/project", "", "http://127.0.0.1:80/project"] { assert!(!finished(u, s), "{u}"); }
        assert!(may_go("https://idp.uni.example/sso", s) && !may_go("http://a.b/", s) && !may_go("file:///c:/x", s) && !may_go("javascript:1", s)); let l = "http://127.0.0.1:81"; assert!(may_go("http://127.0.0.1:81/login", l) && finished("http://127.0.0.1:81/project", l) && !may_go("http://127.0.0.1:82/", l));
        assert_eq!([popup("https://accounts.google.com/o"), popup("https://google.com.evil.org/"), popup("http://google.com/"), popup("mailto:a@b"), popup("https://login.microsoftonline.com/")], [Popup::Window, Popup::Browser, Popup::Browser, Popup::No, Popup::Window]);
        assert!(site_ok(s) && site_ok(l) && !site_ok("https://evil.org") && !site_ok("http://127.0.0.1.evil.org"));
    }
    #[test]
    fn signing_out_removes_the_data() { let d = std::env::temp_dir().join(format!("rc-ol-wv-{}", std::process::id())); std::fs::create_dir_all(d.join("a/b")).unwrap(); std::fs::write(d.join("a/b/c"), "x").unwrap(); forget(&d); assert!(!d.exists() && !marker(&d).exists()); }
}
