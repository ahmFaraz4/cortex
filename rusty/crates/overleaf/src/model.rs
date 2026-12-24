//! Comments and tracked changes of a project as the Review panel shows them. The JSON is the one of the old app
//! (`.cortex-review.json`), so both can read each other's state. Positions `p` count UTF-16 units, like on Overleaf.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Review { pub project_id: String, pub user_id: String, pub permission: String, /// by file path
    pub files: BTreeMap<String, File>, /// by thread id
    pub threads: Threads, /// names by user id
    pub users: BTreeMap<String, String>, pub fetched_at: i64 }
pub type Threads = BTreeMap<String, Thread>;
/// `text` is the one the positions refer to; None = unknown (newer document format, then also `readonly`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct File { pub doc_id: String, pub text: Option<String>, pub readonly: bool, pub comments: Vec<Comment>, pub changes: Vec<Change> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Comment { pub thread_id: String, pub p: usize, pub text: String }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { #[default] Ins, Del }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Change { pub id: String, pub kind: Kind, pub p: usize, pub text: String, pub user_id: String, pub author: String, /// ms since 1970
    pub ts: i64 }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Thread { pub resolved: bool, pub resolved_at: Option<i64>, pub resolved_by: String, pub messages: Vec<Message> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Message { pub id: String, pub content: String, pub ts: i64, pub user_id: String, pub author: String }

impl Review {
    pub fn can_accept(&self) -> bool { matches!(self.permission.as_str(), "owner" | "readAndWrite") }
}
/// All comments and changes as CSV for Excel: UTF-8 with BOM, semicolons, one row per message. A cell that starts like a
/// formula is prefixed, so nothing written by others is executed.
pub fn csv(r: &Review) -> String {
    let cell = |s: &str| { let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.into() }; if s.contains(['"', ';', ',', '\r', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s } };
    let time = |ts: i64| if ts == 0 { String::new() } else { jiff::Timestamp::from_millisecond(ts).map(|t| t.strftime("%Y-%m-%d %H:%M").to_string()).unwrap_or_default() };
    let mut out = String::from("\u{feff}File;Line;Type;Text;Author;Time (UTC);Message;Resolved\r\n");
    for (path, f) in &r.files {
        let line = |p: usize| f.text.as_ref().map_or(String::new(), |t| (t.encode_utf16().take(p).filter(|c| *c == b'\n' as u16).count() + 1).to_string()); let mut rows: Vec<(usize, [String; 7])> = vec![];
        for c in &f.comments { let Some(t) = r.threads.get(&c.thread_id) else { continue }; for m in &t.messages { rows.push((c.p, [line(c.p), "Comment".into(), c.text.clone(), m.author.clone(), time(m.ts), m.content.clone(), if t.resolved { "yes" } else { "no" }.into()])); } }
        for c in &f.changes { rows.push((c.p, [line(c.p), if c.kind == Kind::Ins { "Insertion" } else { "Deletion" }.into(), c.text.clone(), c.author.clone(), time(c.ts), String::new(), String::new()])); }
        rows.sort_by_key(|x| x.0);
        for (_, r) in rows { out += &cell(path); for c in &r { out.push(';'); out += &cell(c); } out += "\r\n"; }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn csv_quoting_order_no_formulas() {
        let r: Review = serde_json::from_str(r#"{"files":{"a.tex":{"text":"x\nfoo bar","comments":[{"threadId":"t","p":6,"text":"bar"}],"changes":[{"kind":"del","p":2,"text":"=1+1","author":"A","ts":0}]}},"threads":{"t":{"resolved":true,"messages":[{"author":"B; \"C\"","ts":0,"content":"line 1\nline 2"}]}}}"#).unwrap();
        let l = csv(&r); assert!(l.starts_with("\u{feff}File;Line;")); assert!(l.contains("a.tex;2;Deletion;'=1+1;A;;;")); assert!(l.contains("a.tex;2;Comment;bar;\"B; \"\"C\"\"\";;\"line 1\nline 2\";yes")); assert!(l.find("Deletion") < l.find("Comment"));
        let mut r = r; r.threads.get_mut("t").unwrap().messages[0].ts = 1764590000000; assert!(csv(&r).contains(";2025-12-01 11:53;"));
    }
}
