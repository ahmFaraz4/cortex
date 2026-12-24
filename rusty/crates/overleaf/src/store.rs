//! Secrets on disk: the Git token and the cookies of the web session, encrypted for this Windows account (DPAPI), each in
//! its own file below `~/RustyCortex/.state`.
//! On other systems (development and tests only) the files are NOT encrypted, just readable by the user alone (0600).
use crate::{Error, Result};
use std::path::{Path, PathBuf};

pub trait TokenStore: Send + Sync { fn get(&self) -> Option<String>; }

/// Encryption of the system; replaceable in tests.
pub trait Crypt: Send + Sync { fn available(&self) -> bool; fn encrypt(&self, b: &[u8]) -> Option<Vec<u8>>; fn decrypt(&self, b: &[u8]) -> Option<Vec<u8>>; }

pub struct System;
#[cfg(windows)]
impl System {
    fn call(b: &[u8], encrypt: bool) -> Option<Vec<u8>> {
        use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB}};
        let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }; let mut o = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: both blobs live for the whole call; the output is allocated by Windows and freed with LocalFree
        unsafe {
            let ok = if encrypt { CryptProtectData(&i, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o) } else { CryptUnprotectData(&i, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut o) };
            if ok == 0 || o.pbData.is_null() { return None; }
            let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec(); LocalFree(o.pbData as _); Some(v)
        }
    }
}
#[cfg(windows)]
impl Crypt for System { fn available(&self) -> bool { true } fn encrypt(&self, b: &[u8]) -> Option<Vec<u8>> { Self::call(b, true) } fn decrypt(&self, b: &[u8]) -> Option<Vec<u8>> { Self::call(b, false) } }
#[cfg(not(windows))]
impl Crypt for System { fn available(&self) -> bool { true } fn encrypt(&self, b: &[u8]) -> Option<Vec<u8>> { Some([b"NOT ENCRYPTED (development only)\n", b].concat()) } fn decrypt(&self, b: &[u8]) -> Option<Vec<u8>> { b.strip_prefix(b"NOT ENCRYPTED (development only)\n").map(<[u8]>::to_vec) } }

/// One secret in one file.
pub struct Secret { file: PathBuf, crypt: Box<dyn Crypt> }
impl Secret {
    pub fn new(file: impl Into<PathBuf>) -> Self { Self::with(file, Box::new(System)) }
    pub fn with(file: impl Into<PathBuf>, crypt: Box<dyn Crypt>) -> Self { Secret { file: file.into(), crypt } }
    pub fn exists(&self) -> bool { self.file.exists() }
    pub fn load(&self) -> Option<String> { String::from_utf8(self.crypt.decrypt(&std::fs::read(&self.file).ok()?)?).ok() }
    /// Written to a temporary file first, then renamed.
    pub fn save(&self, s: &str) -> Result<()> {
        let no = || Error::with("nocrypt", "Secure storage is not available on this computer, so the token cannot be saved safely.");
        if !self.crypt.available() { return Err(no()); } let b = self.crypt.encrypt(s.as_bytes()).ok_or_else(no)?;
        if let Some(d) = self.file.parent() { std::fs::create_dir_all(d)?; } let tmp = self.file.with_extension("tmp"); private(&tmp, &b)?; std::fs::rename(&tmp, &self.file)?; Ok(())
    }
    pub fn clear(&self) { let _ = std::fs::remove_file(&self.file); }
}
fn private(p: &Path, b: &[u8]) -> std::io::Result<()> {
    use std::io::Write; let _ = std::fs::remove_file(p); let mut o = std::fs::OpenOptions::new(); o.write(true).create_new(true);
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    o.open(p)?.write_all(b)
}
/// The Git token of the user.
pub struct Token(pub Secret);
impl Token {
    pub fn new() -> Self { Token(Secret::new(rc_core::paths::state().join("overleaf-token.bin"))) }
    pub fn saved(&self) -> bool { self.0.exists() }
    pub fn set(&self, t: &str) -> Result<()> {
        let t = t.trim(); let ok = (10..=200).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
        if !ok { return Err(Error::with("badtoken", "This does not look like an Overleaf Git token (it starts with \"olp_\").")); } self.0.save(t)
    }
    pub fn clear(&self) { self.0.clear(); }
}
impl Default for Token { fn default() -> Self { Self::new() } }
impl TokenStore for Token { fn get(&self) -> Option<String> { self.0.load() } }

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("rc-ol-store-{}-{n}", std::process::id())); let _ = std::fs::remove_dir_all(&d); d.join("s.bin") }
    const T: &str = "olp_SECRETtoken1234567890";
    struct Rev(bool); impl Crypt for Rev { fn available(&self) -> bool { self.0 } fn encrypt(&self, b: &[u8]) -> Option<Vec<u8>> { Some(b.iter().rev().map(|x| x ^ 1).collect()) } fn decrypt(&self, b: &[u8]) -> Option<Vec<u8>> { self.encrypt(b) } }
    #[test]
    fn token_rules() {
        let f = tmp("a"); let s = Token(Secret::with(&f, Box::new(Rev(true)))); assert_eq!((s.get(), s.saved()), (None, false));
        s.set(&format!(" {T}\n")).unwrap(); assert_eq!(s.get().as_deref(), Some(T)); assert!(!String::from_utf8_lossy(&std::fs::read(&f).unwrap()).contains(T)); assert_eq!(std::fs::read_dir(f.parent().unwrap()).unwrap().count(), 1);
        for bad in ["no spaces allowed here", "short", "", &"x".repeat(201), "olp_ümlaut_token"] { assert_eq!(s.set(bad).unwrap_err().code, "badtoken"); } assert_eq!(s.get().as_deref(), Some(T));
        s.clear(); assert_eq!(s.get(), None); assert_eq!(Token(Secret::with(tmp("b"), Box::new(Rev(false)))).set(T).unwrap_err().code, "nocrypt");
    }
    /// The real encryption of the system (DPAPI on the Windows runner).
    #[test]
    fn system() {
        let f = tmp("c"); let s = Secret::new(&f); s.save(T).unwrap(); assert_eq!(s.load().as_deref(), Some(T)); let raw = std::fs::read(&f).unwrap();
        if cfg!(windows) { assert!(!String::from_utf8_lossy(&raw).contains("SECRET")); let mut bad = raw.clone(); let n = bad.len(); bad[n / 2] ^= 255; std::fs::write(&f, bad).unwrap(); assert_eq!(s.load(), None); }
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600); }
    }
}
