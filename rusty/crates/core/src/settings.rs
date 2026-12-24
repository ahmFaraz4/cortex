//! All settings, stored as `~/RustyCortex/settings.json` with the same key names as the Electron app, so its settings can
//! be imported once as a copy. Unknown keys are kept (`other`).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent { pub path: String, pub name: String, #[serde(default)] pub t: f64 }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EdTabs { pub open: Vec<serde_json::Value>, #[serde(flatten)] pub other: BTreeMap<String, serde_json::Value> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PdfRef { pub path: String, #[serde(default)] pub name: String, #[serde(default)] pub page: u32 }

type Map<T> = BTreeMap<String, T>;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub root: String, pub last_loc: String, pub recent: Vec<Recent>, pub archived: serde_json::Value, #[serde(rename = "archivedT")] pub archived_t: serde_json::Value,
    /// "fast" (precompiled preamble) or "full"
    pub mode: String,
    pub engine: String, pub auto: bool, /// auto-compile delay in ms
    pub delay: u64, pub texbin: String, pub show_build: bool, pub fast_files: Option<bool>,
    pub last: String, /// open project tabs (paths) and the active one
    pub tabs: Vec<serde_json::Value>, pub active_tab: serde_json::Value,
    pub ac: bool, pub words: bool, pub autocorrect: bool, pub nouns: bool, pub spell: bool, pub brackets: Option<bool>,
    /// "auto" | "de" | "en" | …
    pub dict_lang: String,
    /// "dark" | "light" | "system"
    pub theme: String, pub ui_dark: String, pub ui_light: String, pub ed_scheme: String, pub ed_font: f32, pub tab_size: u32,
    /// pane layout per project folder (typed by the app crate)
    pub layouts: Map<serde_json::Value>, pub ed_tabs: Map<serde_json::Value>, pub pdf_refs: Map<Vec<PdfRef>>, pub tab_colors: Map<Map<String>>,
    pub split_w: serde_json::Value, pub split_side: serde_json::Value,
    pub cp_mode: String, pub cp_model: Option<String>, pub cp_effort: Option<String>, pub cp_models: serde_json::Value, pub claude_open: bool,
    /// "edit" | "review" per project folder
    pub ol_mode: serde_json::Value, pub ol_show: serde_json::Value,
    pub last_tpl: Option<String>, pub tpl_values: serde_json::Value, pub fig_w: Option<f64>, pub cfg_ver: u32,
    #[serde(flatten)] pub other: Map<serde_json::Value>,
}
impl Default for Settings {
    fn default() -> Self {
        use serde_json::Value::Null;
        Settings {
            root: "~/RustyCortex/Projects".into(), last_loc: "".into(), recent: vec![], archived: Null, archived_t: Null, mode: "fast".into(), engine: "pdflatex".into(), auto: true, delay: 400, texbin: "".into(), show_build: false, fast_files: None,
            last: "".into(), tabs: vec![], active_tab: Null, ac: true, words: true, autocorrect: true, nouns: true, spell: true, brackets: None, dict_lang: "auto".into(),
            theme: "dark".into(), ui_dark: "slate".into(), ui_light: "stone".into(), ed_scheme: "cortex".into(), ed_font: 13.5, tab_size: 4,
            layouts: Map::new(), ed_tabs: Map::new(), pdf_refs: Map::new(), tab_colors: Map::new(), split_w: Null, split_side: Null,
            cp_mode: "acceptEdits".into(), cp_model: None, cp_effort: None, cp_models: Null, claude_open: false, ol_mode: Null, ol_show: Null, last_tpl: None, tpl_values: Null, fig_w: None, cfg_ver: 0, other: Map::new(),
        }
    }
}
fn file() -> std::path::PathBuf { crate::paths::data().join("settings.json") }
impl Settings {
    /// Own settings, or `None` on the first start.
    pub fn load() -> Option<Self> {
        for _ in 0..10 { match crate::fsio::read_text(&file()) {
            Ok(t) => return Self::parse(&t), Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),                // there, but not readable at the moment
        } }
        None
    }
    /// Key by key, so that one odd value never throws all settings away.
    pub fn parse(t: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
        if let Ok(s) = serde_json::from_value(v.clone()) { return Some(s); }
        let mut good = serde_json::to_value(Self::default()).ok()?;
        for (k, x) in v.as_object()? { let mut t = good.clone(); t[k] = x.clone(); if serde_json::from_value::<Self>(t.clone()).is_ok() { good = t; } }
        serde_json::from_value(good).ok()
    }
    pub fn save(&self) -> std::io::Result<()> { std::fs::create_dir_all(crate::paths::data())?; crate::fsio::replace(&file(), serde_json::to_string_pretty(self)?.as_bytes()) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_unknown_and_survives_odd_values() {
        let s = Settings::parse(r#"{"edFont":15,"foo":{"a":1},"delay":"x","uiDark":"jade"}"#).unwrap();
        assert_eq!((s.ed_font, s.ui_dark.as_str(), s.delay), (15.0, "jade", 400));
        assert_eq!(s.other["foo"]["a"], 1);
        assert_eq!(Settings::parse(&serde_json::to_string(&s).unwrap()).unwrap(), s);
    }
}
