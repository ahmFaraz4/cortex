//! Grammar and style check with the Claude CLI, on demand.
pub use crate::tables::GR_PROMPT;
use crate::index::re;
use parking_lot::Mutex;
use rc_core::{proc::{Cmd, Killer}, Waker};
use std::{path::Path, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Arc}, time::Duration};

/// One suggestion: `find` at byte offset `a` of the text → `replace`. `style` (green underline) or anything else (blue).
#[derive(Clone, Debug, PartialEq)]
pub struct GrItem { pub a: usize, pub find: String, pub replace: String, pub why: String, pub kind: String }
impl GrItem {
    pub fn end(&self) -> usize { self.a + self.find.len() }
    pub fn is_style(&self) -> bool { self.kind == "style" }
    /// Footer: `✎ why → „replacement“ (click to apply)`
    pub fn footer(&self) -> String { format!("✎ {}→ „{}“ (click to apply)", if self.why.is_empty() { String::new() } else { format!("{} ", self.why) }, self.replace) }
    /// Menu: (`→ replacement`, reason)
    pub fn menu(&self) -> (String, String) { (format!("→ {}", if self.replace.is_empty() { "(delete)" } else { &self.replace }), if self.why.is_empty() { "Suggestion".into() } else { self.why.clone() }) }
}
/// A finished check of `file`.
#[derive(Clone, Debug, PartialEq)]
pub struct GrResult { pub file: String, pub items: Vec<GrItem>, pub parts: usize, pub failed: usize }
impl GrResult { /// Toast text
    pub fn message(&self) -> String {
        if self.failed == self.parts { return "The grammar check failed — is Claude Code signed in?".into(); }
        let s = |n: usize| if n == 1 { "" } else { "s" }; let (n, f) = (self.items.len(), self.failed);
        (if n > 0 { format!("{n} suggestion{} — click an underlined word", s(n)) } else { "No mistakes found ✓".into() }) + &if f > 0 { format!(" ({f} part{} could not be checked)", s(f)) } else { String::new() }
    }
}

/// Command line of the check: no tools, no saved session, no MCP servers. Prompt and text go to stdin.
const ARGS: [&str; 9] = ["-p", "--output-format", "json", "--model", "sonnet", "--tools", "", "--no-session-persistence", "--strict-mcp-config"];
re! { NOPROSE r"(?m)\\[A-Za-z@]+|%.*$"; PROSE r"[A-Za-zÄÖÜäöüß]{3,}"; }

/// Byte offset `n` JavaScript characters (UTF-16 units) after `a`.
fn ahead(t: &str, a: usize, n: usize) -> usize { let mut k = 0; t[a..].char_indices().find(|(_, c)| { k += c.len_utf16(); k > n }).map_or(t.len(), |(i, _)| a + i) }
/// Prose between `\begin{document}` and `\end{document}` in parts of about 6000 characters, cut at paragraphs: (byte offset, part).
pub(crate) fn chunks(t: &str) -> Vec<(usize, &str)> {
    let mut a = t.find("\\begin{document}").map_or(0, |i| i + 16); let end = t[a..].find("\\end{document}").map_or(t.len(), |i| a + i); let mut out = vec![];
    while a < end {
        let mut b = ahead(t, a, 6000).min(end); if b < end && let Some(k) = t.as_bytes()[..(b + 2).min(t.len())].windows(2).rposition(|w| w == b"\n\n") && k > ahead(t, a, 1500) { b = k; }
        out.push((a, &t[a..b])); a = b;
    }
    out.retain(|c| PROSE.is_match(&NOPROSE.replace_all(c.1, ""))); out
}
/// The answer of the CLI for one part (`{"result": "[…]"}`, warnings may stand around it) → suggestions with offsets in the part.
fn parse(out: &str, part: &str) -> Option<Vec<GrItem>> {
    let r = out.match_indices('{').find_map(|(i, _)| { let v: serde_json::Value = serde_json::Deserializer::from_str(&out[i..]).into_iter().next()?.ok()?; v.get("result")?.as_str().map(String::from) })?;
    let list: Vec<serde_json::Value> = serde_json::from_str(r.get(r.find('[')?..=r.rfind(']')?)?).ok()?;
    Some(list.iter().filter_map(|x| {
        let (find, replace) = (x["find"].as_str()?, x["replace"].as_str()?); if find.is_empty() || find == replace { return None; }
        let kind = x["kind"].as_str().filter(|k| !k.is_empty()).unwrap_or("grammar"); Some(GrItem { a: part.find(find)?, find: find.into(), replace: replace.into(), why: x["why"].as_str().unwrap_or("").into(), kind: kind.into() })
    }).collect())
}

struct Run { killers: Vec<Killer> }
#[derive(Default)]
struct Slot { run: Option<Arc<Run>>, done: Option<GrResult> }
/// Runs one check at a time (button text "Checking…" while `busy`).
pub struct Checker { slot: Arc<Mutex<Slot>>, waker: Waker }
impl Checker {
    pub fn new(waker: Waker) -> Self { Checker { slot: Default::default(), waker } }
    pub fn busy(&self) -> bool { self.slot.lock().run.is_some() }
    /// Sends the text of `file` in parts to `claude` (3 at a time, on threads); `dir`: project folder.
    /// Err: message for a toast ("The grammar check is still running", "No text to check in …").
    pub fn start(&self, claude: &Path, dir: &Path, file: &str, text: &str) -> Result<(), String> {
        let mut slot = self.slot.lock(); if slot.run.is_some() { return Err("The grammar check is still running".into()); }
        let parts: Vec<(usize, String)> = chunks(text).into_iter().map(|(o, t)| (o, t.to_string())).collect(); if parts.is_empty() { return Err(format!("No text to check in {}", rc_core::util::base_name(file))); }
        let run = Arc::new(Run { killers: (0..3).map(|_| Killer::default()).collect() }); slot.run = Some(run.clone()); slot.done = None; drop(slot);
        let cmd = Cmd::new(claude.as_os_str()).args(ARGS).cwd(dir).timeout(Duration::from_secs(600)); let (file, slot, waker) = (file.to_string(), self.slot.clone(), self.waker.clone());
        std::thread::spawn(move || {
            let (next, found) = (AtomicUsize::new(0), Mutex::new((vec![], 0)));
            std::thread::scope(|s| for k in &run.killers { let (next, found, parts, cmd) = (&next, &found, &parts, &cmd); s.spawn(move || while let Some((off, t)) = parts.get(next.fetch_add(1, SeqCst)) {
                if k.is_killed() { break; } let r = parse(&cmd.clone().stdin(format!("{GR_PROMPT}{t}")).run_with(k, |_| {}).out, t); let mut f = found.lock();
                match r { Some(v) => f.0.extend(v.into_iter().map(|i| GrItem { a: i.a + off, ..i })), None => f.1 += 1 }
            }); });
            let (mut items, failed) = found.into_inner(); items.sort_by_key(|i: &GrItem| i.a); let mut s = slot.lock();
            // a cancelled check leaves no result, also when a new one has started since
            if s.run.as_ref().is_some_and(|r| Arc::ptr_eq(r, &run)) { *s = Slot { run: None, done: Some(GrResult { file, items, parts: parts.len(), failed }) }; drop(s); waker.wake(); }
        });
        Ok(())
    }
    /// The finished check, once. Then call `validate` with the current text (it may have changed meanwhile) and show `message()`.
    pub fn poll(&self) -> Option<GrResult> { self.slot.lock().done.take() }
    /// Stops the running check (project closed, app quits); no result follows.
    pub fn cancel(&self) { let mut s = self.slot.lock(); s.done = None; if let Some(r) = s.run.take() { drop(s); r.killers.iter().for_each(Killer::kill); } }
}
impl Drop for Checker { fn drop(&mut self) { self.cancel(); } }
/// Follows edits: a suggestion whose text moved is found again nearby (up to 3000 characters), one whose text is gone is dropped.
/// Call it after every edit of the file and once when a result arrives.
pub fn validate(items: &mut Vec<GrItem>, text: &str) {
    const FAR: usize = 3000; let floor = |mut i: usize| { i = i.min(text.len()); while !text.is_char_boundary(i) { i -= 1; } i }; let units = |s: &str| s.chars().map(char::len_utf16).sum::<usize>();
    items.retain_mut(|it| {
        let (a, n) = (it.a, it.find.len()); if text.as_bytes().get(a..).is_some_and(|t| t.starts_with(it.find.as_bytes())) { return true; }
        // 3000 characters are at most 9000 bytes: only that window is searched
        let p = floor(a); let w = floor(p.saturating_sub(3 * FAR)); let back = text[w..floor(p + n)].rfind(&it.find).map(|k| w + k); let fwd = text[p..floor(p + 3 * FAR + n + 3)].find(&it.find).map(|k| p + k);
        let d = |k: Option<usize>| k.map_or(usize::MAX, |k| units(&text[k.min(p)..k.max(p)]) + if p == text.len() { a - p } else { 0 }); let (d1, d2) = (d(back), d(fwd));
        if d1.min(d2) > FAR { return false; } it.a = if d1 <= d2 { back } else { fwd }.unwrap_or(a); true
    });
}
/// The suggestion at a byte offset (both ends included).
pub fn at(items: &[GrItem], pos: usize) -> Option<usize> { items.iter().position(|i| pos >= i.a && pos <= i.end()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn answers() {
        let one = r#"{"type":"result","result":"Hier: [{\"find\":\"dem Haus\",\"replace\":\"das Haus\",\"why\":\"Fall\",\"kind\":\"grammar\"},{\"find\":\"x\",\"replace\":\"x\"},{\"find\":\"fehlt\",\"replace\":\"y\"},{\"find\":\"ist gut\",\"replace\":\"\"}]"}"#;
        let r = parse(&format!("warning: {{odd}}\n{one}\nbye"), "Für dem Haus ist gut").unwrap(); assert_eq!(r.iter().map(|i| (i.a, i.kind.as_str())).collect::<Vec<_>>(), [(5, "grammar"), (14, "grammar")]);
        assert_eq!(r[0].footer(), "✎ Fall → „das Haus“ (click to apply)"); assert_eq!(r[1].menu(), ("→ (delete)".into(), "Suggestion".into())); assert_eq!(at(&r, 13), Some(0)); assert_eq!(parse(r#"{"result":"Please log in"}"#, "x"), None); assert_eq!(parse(r#"{"result":"[]"}"#, "x"), Some(vec![])); assert_eq!(parse("no json", "x"), None);
    }
    #[test]
    fn messages() {
        let m = |n, parts, failed| GrResult { file: "a".into(), items: vec![GrItem { a: 0, find: "a".into(), replace: "b".into(), why: "".into(), kind: "style".into() }; n], parts, failed }.message();
        assert_eq!([m(1, 2, 0), m(2, 3, 1), m(0, 3, 2), m(0, 2, 2)], ["1 suggestion — click an underlined word", "2 suggestions — click an underlined word (1 part could not be checked)", "No mistakes found ✓ (2 parts could not be checked)", "The grammar check failed — is Claude Code signed in?"]);
    }
    /// A stand-in for the Claude CLI: checks the arguments, reads the prompt, answers like the real one.
    #[cfg(unix)]
    #[test]
    fn cut_next_to_wide_characters() { for (n, c) in (5990..6004).flat_map(|n| ["ä", "–", "😀"].map(|c| (n, c))) { let t = format!("{}{}", "a".repeat(n), c.repeat(9000)); let l = chunks(&t); assert!(l[0].1.starts_with("aaa")); } }
    #[test]
    fn whole_check() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("rc-gram-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = d.join("claude");
        let wait = |c: &Checker| { for _ in 0..500 { if let Some(r) = c.poll() { return Some(r); } if !c.busy() { return None; } std::thread::sleep(Duration::from_millis(20)); } panic!("timeout") };
        let script = |s: &str| { std::fs::write(&f, format!("#!/bin/sh\n{s}\n")).unwrap(); std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap(); };
        script("[ \"$*\" = '-p --output-format json --model sonnet --tools  --no-session-persistence --strict-mcp-config' ] || exit 1\nt=$(cat); case \"$t\" in 'You proofread'*) ;; *) exit 1;; esac\necho note >&2\ncase \"$t\" in *Zweiter*) echo '{\"result\":\"[{\\\"find\\\":\\\"Zweiter\\\",\\\"replace\\\":\\\"Der zweite\\\",\\\"kind\\\":\\\"style\\\"}]\"}';; *Dritter*) echo broken;; *) echo '{\"result\":\"[]\"}';; esac");
        let c = Checker::new(Waker::none()); let fill = "Wort und Text. ".repeat(380); let t = format!("Ä {fill}\n\nZweiter {fill}\n\nDritter {fill}"); c.start(&f, &d, "k/a.tex", &t).unwrap(); assert!(c.busy()); assert_eq!(c.start(&f, &d, "a.tex", &t), Err("The grammar check is still running".into()));
        let r = wait(&c).unwrap(); assert_eq!((r.file.as_str(), r.parts, r.failed, r.items.len()), ("k/a.tex", 3, 1, 1)); assert!(r.items[0].is_style() && r.items[0].a == t.find("Zweiter").unwrap()); assert!(!c.busy());
        assert_eq!(c.start(&f, &d, "k/a.tex", "\\section{}"), Err("No text to check in a.tex".into()));
        script("sleep 60"); let t0 = std::time::Instant::now(); c.start(&f, &d, "a.tex", &t).unwrap(); std::thread::sleep(Duration::from_millis(100)); c.cancel(); assert!(!c.busy()); assert_eq!(wait(&c), None); assert!(t0.elapsed().as_secs() < 5);
        c.start(&d.join("missing"), &d, "a.tex", &t).unwrap(); assert_eq!(wait(&c).unwrap().message(), "The grammar check failed — is Claude Code signed in?"); let _ = std::fs::remove_dir_all(d);
    }
}
