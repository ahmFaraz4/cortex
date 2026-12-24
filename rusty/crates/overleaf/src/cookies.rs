//! Cookies of the Overleaf web session. They come from the sign-in window, are sent only to the hosts they belong to, are
//! kept encrypted on disk and are never logged.
use crate::{store::Secret, Result};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use url::Url;

/// `domain` without a leading dot; `host_only`: not for sub-domains. `expires` in ms since 1970, None = until signed out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cookie { pub name: String, pub value: String, pub domain: String, pub path: String, pub host_only: bool, pub secure: bool, pub expires: Option<i64> }
pub struct Jar { list: Mutex<Vec<Cookie>>, store: Option<Secret> }
fn now() -> i64 { rc_core::util::now_ms() as i64 }
impl Cookie {
    fn matches(&self, u: &Url) -> bool {
        let h = u.host_str().unwrap_or_default().to_lowercase(); let p = u.path();
        (h == self.domain || !self.host_only && h.strip_suffix(&self.domain).is_some_and(|x| x.ends_with('.'))) && (!self.secure || u.scheme() == "https")
            && (p == self.path || p.starts_with(&self.path) && (self.path.ends_with('/') || p.as_bytes().get(self.path.len()) == Some(&b'/')))
    }
    fn parse(s: &str, u: &Url) -> Option<Cookie> {
        let mut it = s.split(';'); let (n, v) = it.next()?.split_once('=')?; let host = u.host_str()?.to_lowercase();
        let dir = u.path().rsplit_once('/').map_or("/", |x| if x.0.is_empty() { "/" } else { x.0 });
        let mut c = Cookie { name: n.trim().into(), value: v.trim().into(), domain: host.clone(), path: dir.into(), host_only: true, ..Cookie::default() }; let mut age = None;
        for a in it {
            let (k, v) = a.split_once('=').unwrap_or((a, "")); let v = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "domain" => { let d = v.trim_start_matches('.').to_lowercase(); if d.is_empty() { continue; } if host != d && !host.ends_with(&format!(".{d}")) || !d.contains('.') && d != host { return None; } c.domain = d; c.host_only = false; }
                "path" if v.starts_with('/') => c.path = v.into(), "secure" => c.secure = true,
                "max-age" => age = v.parse::<i64>().ok(),
                "expires" => c.expires = jiff::fmt::rfc2822::parse(&v.replace('-', " ")).ok().map(|z| z.timestamp().as_millisecond()), _ => {}
            }
        }
        if let Some(a) = age { c.expires = Some(now() + a.clamp(0, 1 << 31) * 1000 - (a <= 0) as i64); } (!c.name.is_empty()).then_some(c)
    }
}
impl Jar {
    /// Loads the saved session; changes are saved again.
    pub fn open(store: Secret) -> Jar { let l = store.load().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(); Jar { list: Mutex::new(l), store: Some(store) } }
    pub fn memory() -> Jar { Jar { list: Mutex::default(), store: None } }
    /// A new session (after signing in).
    pub fn replace(&self, l: Vec<Cookie>) -> Result<()> { let mut g = self.list.lock(); *g = l; self.save(&g) }
    pub fn clear(&self) { self.list.lock().clear(); if let Some(s) = &self.store { s.clear(); } }
    fn save(&self, l: &[Cookie]) -> Result<()> { match &self.store { Some(s) => s.save(&serde_json::to_string(l).unwrap_or_default()), None => Ok(()) } }
    /// Is there a session cookie at all? (No network, so it may have expired on the server.)
    pub fn has_session(&self) -> bool { self.list.lock().iter().any(|c| c.name.to_lowercase().contains("sess") && c.expires.is_none_or(|e| e > now())) }
    /// Value of the `Cookie` header.
    pub fn header(&self, u: &Url) -> String { let t = now(); let l = self.list.lock(); let mut v: Vec<_> = l.iter().filter(|c| c.expires.is_none_or(|e| e > t) && c.matches(u)).collect(); v.sort_by_key(|c| std::cmp::Reverse(c.path.len())); v.iter().map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; ") }
    /// `Set-Cookie` headers of an answer. The file is written only when a value changed or an expiry moved by more than an hour.
    pub fn set(&self, u: &Url, headers: &[String]) {
        let mut l = self.list.lock(); let mut dirty = false;
        for c in headers.iter().filter_map(|h| Cookie::parse(h, u)) {
            let same = |o: &Cookie| o.name == c.name && o.domain == c.domain && o.path == c.path; let old = l.iter().find(|o| same(o)).cloned();
            l.retain(|o| !same(o)); if c.expires.is_some_and(|e| e <= now()) { dirty |= old.is_some(); continue; }
            dirty |= old.is_none_or(|o| o.value != c.value || o.expires.unwrap_or(0).abs_diff(c.expires.unwrap_or(0)) > 3_600_000); l.push(c);
        }
        if dirty { let _ = self.save(&l); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn u(s: &str) -> Url { Url::parse(s).unwrap() }
    fn set(j: &Jar, url: &str, c: &str) { j.set(&u(url), &[c.into()]); }
    #[test]
    fn only_to_their_hosts() {
        let j = Jar::memory(); set(&j, "https://www.overleaf.com/login", "sess=1; Domain=.overleaf.com; Path=/; Secure; HttpOnly"); set(&j, "https://www.overleaf.com/a/b", "x=2"); set(&j, "https://www.overleaf.com/", "evil=1; Domain=com"); set(&j, "https://www.overleaf.com/", "evil=1; Domain=google.com");
        assert!(j.has_session()); assert_eq!(j.header(&u("https://www.overleaf.com/a/c")), "x=2; sess=1"); assert_eq!(j.header(&u("https://www.overleaf.com/ab")), "sess=1"); assert_eq!(j.header(&u("https://sub.overleaf.com/a")), "sess=1");
        for x in ["http://www.overleaf.com/", "https://notoverleaf.com/", "https://overleaf.com.evil.org/", "https://google.com/"] { assert_eq!(j.header(&u(x)), "", "{x}"); }
        set(&j, "https://www.overleaf.com/", "sess=9; Domain=overleaf.com; Path=/; Max-Age=60"); assert_eq!(j.header(&u("https://overleaf.com/")), "sess=9");
        set(&j, "https://www.overleaf.com/", "sess=; Domain=overleaf.com; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT"); assert!(!j.has_session());
        set(&j, "https://www.overleaf.com/", "sess=; Path=/; Max-Age=0"); assert!(!j.has_session());
        set(&j, "https://www.overleaf.com/", "sess=5; Path=/; Expires=Wed, 21-Oct-2099 07:28:00 GMT"); assert!(j.has_session());
    }
    #[test]
    fn kept_over_a_restart() {
        let d = std::env::temp_dir().join(format!("rc-ol-jar-{}", std::process::id())); let f = d.join("c.bin"); let j = Jar::open(Secret::new(&f)); assert!(!j.has_session());
        j.replace(vec![Cookie { name: "overleaf_session2".into(), value: "v".into(), domain: "overleaf.com".into(), path: "/".into(), ..Cookie::default() }]).unwrap(); assert!(Jar::open(Secret::new(&f)).has_session());
        j.clear(); assert!(!f.exists() && !Jar::open(Secret::new(&f)).has_session()); let _ = std::fs::remove_dir_all(d);
    }
}
