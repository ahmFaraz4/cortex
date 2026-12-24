//! `.cortex.json` in the project folder, shared with the old app: unknown keys stay, it is written only when something changes.
use rc_core::fsio;
use serde_json::{Map, Value};
use std::{io, path::Path};

pub const FILE: &str = ".cortex.json";
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config(pub Map<String, Value>);
fn parse(b: &[u8]) -> Option<Map<String, Value>> { match serde_json::from_str(String::from_utf8_lossy(b).trim_start_matches('\u{feff}')) { Ok(Value::Object(m)) => Some(m), _ => None } }
impl Config {
    /// `.cortex.json`, else the older `.galley.json`.
    pub fn read(dir: &Path) -> Option<Self> { [FILE, ".galley.json"].iter().find_map(|f| parse(&fsio::read(&dir.join(f)).ok()?)).map(Config) }
    pub fn get(&self, k: &str) -> Option<&str> { self.0.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()) }
    /// Main document, relative with `/`.
    pub fn main(&self) -> Option<String> { self.get("main").map(|m| m.replace('\\', "/")) }
    /// The project's own compiler; `None` = the default from Settings.
    pub fn engine(&self) -> Option<&str> { self.get("engine") }
    /// "de" | "en"
    pub fn lang(&self) -> Option<&str> { self.get("lang") }
    pub fn template(&self) -> Option<&str> { self.get("template") }
    /// Changes some keys of the file on disk (`Value::Null` removes one) and returns the new config. A file that is not
    /// valid JSON is an error, it is never overwritten.
    pub fn update(dir: &Path, changes: &[(&str, Value)]) -> io::Result<Config> {
        let p = dir.join(FILE);
        fsio::in_turn(&p, || {
            let old = match fsio::read_raw(&p) { Ok(b) if b.iter().all(u8::is_ascii_whitespace) => None, Ok(b) => Some(parse(&b).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("{FILE} is not valid JSON")))?), Err(e) if e.kind() == io::ErrorKind::NotFound => None, Err(e) => return Err(e) };
            let mut m = old.clone().or_else(|| parse(&fsio::read(&dir.join(".galley.json")).ok()?)).unwrap_or_default();
            for (k, v) in changes { if v.is_null() { m.shift_remove(*k); } else { m.insert((*k).into(), v.clone()); } }
            if old.as_ref() != Some(&m) { fsio::write_raw(&p, serde_json::to_string_pretty(&m)?.as_bytes())?; }
            Ok(Config(m))
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdir;
    #[test]
    fn keeps_unknown_keys_and_writes_only_changes() {
        let d = testdir("config"); let p = d.join(FILE);
        assert_eq!(Config::read(&d), None);
        std::fs::write(&p, "{\n  \"zeta\": [1, 2],\n  \"main\": \"a.tex\",\n  \"engine\": \"xelatex\"\n}").unwrap();
        let t = std::fs::metadata(&p).unwrap().modified().unwrap(); std::thread::sleep(std::time::Duration::from_millis(20));
        Config::update(&d, &[("main", "a.tex".into())]).unwrap(); assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), t);
        let c = Config::update(&d, &[("main", "b/m.tex".into()), ("engine", Value::Null)]).unwrap();
        assert_eq!((c.main().as_deref(), c.engine()), (Some("b/m.tex"), None));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\n  \"zeta\": [\n    1,\n    2\n  ],\n  \"main\": \"b/m.tex\"\n}");
        std::fs::write(&p, "{ broken").unwrap(); assert!(Config::update(&d, &[("main", "x".into())]).is_err()); assert_eq!(std::fs::read_to_string(&p).unwrap(), "{ broken");
    }
}
