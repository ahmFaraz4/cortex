//! Earlier chats from Claude Code's own store (`~/.claude/projects/<folder name>/*.jsonl`), also those started in a
//! terminal, in VS Code or in a subfolder of the project. Read only. Everything here blocks (disk): call it in a job.
use serde_json::Value;
use std::{collections::HashMap, io::Read, path::{Path, PathBuf}, sync::{LazyLock, Mutex}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Clone, Debug, PartialEq)]
pub struct Session { pub id: String, pub title: String, /// last change, ms since 1970
    pub mtime: f64, /// number of prompts
    pub prompts: usize }
/// Only this much of a file is read for the list.
const LIST_MAX: u64 = 4 << 20;
const LIST_LEN: usize = 60;

/// How Claude Code names the folder of a project.
fn key(cwd: &Path) -> String { rc_core::paths::norm(cwd).encode_utf16().map(|u| match char::from_u32(u as u32) { Some(c) if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(), _ => '-' }).collect() }
/// (folder, is it the project folder itself?)
fn dirs(cwd: &Path) -> Vec<(PathBuf, bool)> {
    let want = key(cwd); let sub = format!("{want}-");
    let Ok(rd) = std::fs::read_dir(rc_core::paths::home().join(".claude").join("projects")) else { return vec![] };
    rd.flatten().filter_map(|e| { let n = e.file_name().to_string_lossy().to_lowercase(); (n == want || n.starts_with(&sub)).then(|| (e.path(), n == want)) }).collect()
}
fn read(p: &Path, max: u64) -> Option<String> { let mut b = vec![]; std::fs::File::open(p).ok()?.take(max).read_to_end(&mut b).ok()?; Some(String::from_utf8_lossy(&b).into_owned()) }

/// Text blocks of a message content.
pub fn text_of(c: &Value) -> String {
    match c { Value::String(s) => s.clone(), Value::Array(a) => a.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"), _ => String::new() }
}
/// Removes the line `[Cortex: …]` that the panel adds to every message.
pub fn strip_context(t: &str) -> &str { let e = t.trim_end(); if e.ends_with(']') && let Some(i) = e.rfind("[Cortex:") && !e[i..e.len() - 1].contains(']') { e[..i].trim_end_matches('\n') } else { t } }
fn clean_prompt(t: &str) -> String {
    let mut s = strip_context(t).to_string();
    while let Some(a) = s.find("<attached-file") { let Some(b) = s[a..].find("</attached-file>") else { break }; s.replace_range(a..a + b + 16, ""); }
    s.trim().to_string()
}
#[derive(Clone)]
struct Info { title: String, prompts: usize, cwd: Option<String> }
fn info(p: &Path) -> Option<Info> {
    let txt = read(p, LIST_MAX)?;
    let (mut title, mut first, mut n, mut cwd) = (String::new(), String::new(), 0, None);
    for l in txt.lines() {
        // most of a file is tool output and answers: look before parsing
        let user = l.contains("\"user\""); if !(user || cwd.is_none() && l.contains("\"cwd\"") || l.contains("\"custom-title\"") || l.contains("\"summary\"")) { continue; }
        let Ok(m) = serde_json::from_str::<Value>(l) else { continue };
        if cwd.is_none() { cwd = m["cwd"].as_str().filter(|s| !s.is_empty()).map(Into::into); }
        match m["type"].as_str() {
            Some("custom-title") => if let Some(t) = m["customTitle"].as_str().filter(|t| !t.is_empty()) { title = t.into(); },
            Some("summary") if title.is_empty() => if let Some(t) = m["summary"].as_str() { title = t.into(); },
            Some("user") if m["isMeta"] != true && m["isSidechain"] != true => { let t = clean_prompt(&text_of(&m["message"]["content"])); if !t.is_empty() && !t.starts_with('<') { n += 1; if first.is_empty() { first = t; } } }
            _ => {}
        }
    }
    let t = if title.is_empty() { first } else { title };
    Some(Info { title: t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect(), prompts: n, cwd })
}
type Cache = HashMap<PathBuf, (SystemTime, u64, Option<Info>)>;
static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);
fn cached(p: &Path, m: SystemTime, len: u64) -> Option<Info> {
    if let Some((a, b, i)) = CACHE.lock().unwrap().get(p) && *a == m && *b == len { return i.clone(); }
    let i = info(p); CACHE.lock().unwrap().insert(p.into(), (m, len, i.clone())); i
}
/// The 60 newest chats of a project, newest first.
pub fn list(cwd: &Path) -> Vec<Session> {
    let base = rc_core::paths::norm(cwd); let mut files = vec![];
    for (d, own) in dirs(cwd) { for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
        let p = e.path(); if p.extension().is_none_or(|x| x != "jsonl") { continue; }
        if let Ok(md) = e.metadata() && let Ok(m) = md.modified() { files.push((m, md.len(), p, own)); }
    } }
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    let mut out = vec![];
    for (m, len, p, own) in files {
        let Some(i) = cached(&p, m, len) else { continue }; if i.prompts == 0 { continue; }          // empty or tool-only
        // a folder name can also belong to another project ("a-b" and "a/b"): the chat must have run inside this one
        if !own && !i.cwd.as_deref().is_some_and(|c| under(c, &base)) { continue; }
        out.push(Session { id: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), title: i.title, mtime: m.duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1e3), prompts: i.prompts });
        if out.len() == LIST_LEN { break; }
    }
    out
}
fn under(c: &str, base: &str) -> bool { let c = rc_core::paths::norm(Path::new(c)).to_lowercase(); let b = base.to_lowercase(); c == b || c.strip_prefix(&b).is_some_and(|r| r.starts_with('/')) }
/// The messages of a chat (`type` and `message` of each), for [`crate::Chat::open`].
pub fn transcript(cwd: &Path, id: &str) -> Vec<Value> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) { return vec![]; }
    let Some(p) = dirs(cwd).into_iter().map(|(d, _)| d.join(format!("{id}.jsonl"))).find(|p| p.is_file()) else { return vec![] };
    read(&p, u64::MAX).unwrap_or_default().lines().filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|m| (m["type"] == "user" || m["type"] == "assistant") && m["isSidechain"] != true && m["isMeta"] != true && m["message"].is_object()).collect()
}
/// "now", "5 min", "3 h", "2 d"
pub fn ago(mtime: f64) -> String { let s = (rc_core::util::now_ms() - mtime) / 1000.0; if s < 60.0 { "now".into() } else if s < 3600.0 { format!("{} min", (s / 60.0).round()) } else if s < 86400.0 { format!("{} h", (s / 3600.0).round()) } else { format!("{} d", (s / 86400.0).round()) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_line() {
        assert_eq!(strip_context("Hello\n\n[Cortex: the user has a.tex open. Main document: a.tex.]"), "Hello");
        assert_eq!(strip_context("see [1]"), "see [1]"); assert_eq!(clean_prompt("<attached-file name=\"a\">\nx\n</attached-file>\nHi"), "Hi");
    }
    #[test]
    fn key_like_claude_code() { assert_eq!(key(Path::new("C:/Users/Me/Mein Übung_1")), "c--users-me-mein--bung-1"); assert!(under("/a/B/c", "/a/b") && !under("/a/bc", "/a/b")); }
}
