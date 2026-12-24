//! What all projects share: Git sync, web session, token, sign-in.
use rc_core::{paths, util::now_ms};
use rc_dialogs::{Account, Sys};
use rc_overleaf::{login, web::SITE, Git, Jar, Secret, Token, Web};
use std::{path::PathBuf, sync::Arc};

/// Opens the sign-in window and waits until it closes; the session is in the jar afterwards. false = closed without signing in.
pub type Login = Arc<dyn Fn(&Jar) -> Result<bool, String> + Send + Sync>;
/// Cheap to clone. One per app.
#[derive(Clone)]
pub struct Services { pub git: Git, pub web: Web, pub token: Arc<Token>, pub jar: Arc<Jar>, pub sys: Sys, login: Login, logout: Arc<dyn Fn() + Send + Sync>, mail: PathBuf }
/// What the web view of the sign-in window stores.
fn login_data() -> PathBuf { paths::state().join("overleaf-webview") }
impl Services {
    /// The real service.
    pub fn system(sys: Sys) -> Services {
        let token = Arc::new(Token::new()); let jar = Arc::new(Jar::open(Secret::new(paths::state().join("overleaf-session.bin"))));
        Services { git: Git::new(token.clone(), rc_overleaf::log), web: Web::new(jar.clone(), rc_overleaf::log), token, jar, sys, login: Arc::new(|j| login::sign_in(j, SITE, &login_data())), logout: Arc::new(|| login::forget(&login_data())), mail: paths::state().join("overleaf-web.json") }
    }
    /// Parts put together by a test or an end-to-end run; `mail` keeps the address of the account.
    pub fn with(git: Git, web: Web, token: Arc<Token>, jar: Arc<Jar>, sys: Sys, login: Login, mail: PathBuf) -> Services { Services { git, web, token, jar, sys, login, logout: Arc::new(|| {}), mail } }
    fn mail(&self) -> String { std::fs::read(&self.mail).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v["email"].as_str().map(String::from)).unwrap_or_default() }
    fn keep_mail(&self, m: &str) { let _ = rc_core::fsio::write(&self.mail, serde_json::json!({"email": m}).to_string().as_bytes()); }
    /// Who is signed in, without asking Overleaf. Blocks (disk).
    pub fn account_offline(&self) -> Account { if self.jar.has_session() { Account::SignedIn(self.mail()) } else { Account::SignedOut } }
    /// Asks Overleaf. Blocks (network).
    pub fn account(&self) -> Account {
        if !self.jar.has_session() { return Account::SignedOut; }
        match self.web.who() { Ok(Some(m)) => { let m = if m.is_empty() { self.mail() } else { self.keep_mail(&m); m }; Account::SignedIn(m) } Ok(None) => Account::SignedOut, Err(_) => Account::Unknown }
    }
    /// The whole sign-in, blocks until the window is closed: signed in as (address, may be empty), `None` = closed before.
    pub fn sign_in(&self) -> Result<Option<String>, String> {
        let t = now_ms(); let ok = (self.login)(&self.jar)?; self.web.forget(); rc_overleaf::log(&format!("sign-in {} ({} s)", if ok { "ok" } else { "cancelled" }, ((now_ms() - t) / 1000.0).round()));
        if !ok { return Ok(None); }
        match self.account() { Account::SignedIn(m) => Ok(Some(m)), Account::Unknown => Err("Overleaf is not reachable".into()), _ => Ok(None) }
    }
    /// Blocks for a moment (files of the web view).
    pub fn sign_out(&self) { (self.logout)(); self.web.sign_out(); let _ = std::fs::remove_file(&self.mail); }
}
/// The toast after [`Services::sign_in`].
pub fn sign_in_toast(r: &Result<Option<String>, String>) -> String { match r {
    Ok(Some(m)) if m.is_empty() => "Signed in to Overleaf".into(), Ok(Some(m)) => format!("Signed in to Overleaf as {m}"), Ok(None) => "Not signed in to Overleaf".into(), Err(e) => format!("Overleaf sign-in failed: {e}"),
} }
