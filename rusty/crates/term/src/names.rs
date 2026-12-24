//! Tab names of Claude Code tabs: made from the first prompt typed into the terminal.
use regex::Regex;
use std::sync::LazyLock;

macro_rules! re { ($n:ident, $s:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap()); } }
re!(FILL, r"(?i)^(?:(?:hey|hi|hallo|hello|moin|ok|okay|also|ja|genau|so|bitte|please|pls|kannst|könntest|koenntest|kann|could|can|would|will|you|du|ich|i|möchte|moechte|want|need|brauche|würde|wuerde|gerne|gern|mal|einfach|mir|me|uns|let's|lets)[\s,.:;!]+)+");
re!(PLEASE, r"(?i)^(?:bitte|please)\s+");
re!(ARTICLE, r"(?i)^(?:(?:dass|that|the|a|an|die|der|das|den|dem|ein|eine|einen|mal|bitte|please)\s+)+");
re!(ODD, r"[^\p{L}\p{N}\s\-_./\\#+]");
re!(TAIL, r"(?i)(?:\s+(?:und|and|oder|or|in|im|of|to|zu|mit|with|for|für|fuer|the|die|der|das|den|dem|des|ein|eine|a|an|auf|on|von|from|bei|at|dass|that|bitte|please))+$");
re!(PASTE, r"(?s)\x1b\[200~(.*?)\x1b\[201~");
re!(ESC, r"(?s)\x1b\[[0-9;?]*[A-Za-z~]|\x1bO[A-Za-z]|\x1b.?");

/// At most 4 words / 28 characters of the first sentence, without filler words at both ends.
pub fn short_name(text: &str) -> String {
    let s = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = s.char_indices().zip(s.chars().skip(1)).find(|((_, c), n)| matches!(c, '.' | '!' | '?') && *n == ' ').map_or(s.len(), |((i, _), _)| i + 1);
    let s = FILL.replace(&s[..end], ""); let s = PLEASE.replace(&s, ""); let s = ARTICLE.replace(&s, "");
    let s = ODD.replace_all(&s, " "); let mut out = String::new();
    for w in s.split_whitespace() {
        let n = if out.is_empty() { w.to_string() } else { format!("{out} {w}") };
        if n.chars().count() > 28 && !out.is_empty() { break; }
        out = n; if out.split(' ').count() >= 4 { break; }
    }
    let out = TAIL.replace(&out, ""); let out: String = if out.is_empty() { "Chat".into() } else { out.chars().take(32).collect() };
    let mut c = out.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
/// Follows what is typed into a terminal until the first real prompt is sent.
#[derive(Clone, Debug, Default)]
pub struct Tracker { buf: String }
impl Tracker {
    /// `input` = the bytes sent to the program. Returns the name once a prompt was submitted.
    pub fn input(&mut self, input: &str) -> Option<String> {
        let s = PASTE.replace_all(input, |c: &regex::Captures| c[1].split(['\r', '\n']).collect::<Vec<_>>().join(" "));
        for ch in ESC.replace_all(&s, "").chars() {
            match ch {
                '\r' | '\n' => { let l = std::mem::take(&mut self.buf); let l = l.trim(); if l.chars().count() >= 3 && l.chars().any(char::is_alphabetic) && !l.starts_with(['/', '!']) { return Some(short_name(l)); } }
                '\x7f' | '\x08' => { self.buf.pop(); }
                '\x15' | '\x03' => self.buf.clear(),
                c if c >= ' ' => self.buf.push(c),
                _ => {}
            }
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        for (a, b) in [("Please fix the compile error in main.tex. Then stop.", "Fix the compile error"), ("Kannst du bitte mal die Einleitung kürzen?", "Einleitung kürzen"), ("hi", "Hi"), ("???", "Chat"), ("ich möchte eine Tabelle mit den Werten", "Tabelle mit den Werten"), ("Antidisestablishmentarianismus-und-mehr-davon ok", "Antidisestablishmentarianismus-u")] { assert_eq!(short_name(a), b, "{a}"); }
    }
    #[test]
    fn follows_editing() {
        let mut t = Tracker::default();
        assert_eq!(t.input("/help\r"), None); assert_eq!(t.input("xx\x15"), None); assert_eq!(t.input("Rewritt\x7fe\x1b[D the abstract"), None);
        assert_eq!(t.input("\r").as_deref(), Some("Rewrite the abstract"));
        assert_eq!(Tracker::default().input("\x1b[200~Check\nthe units\x1b[201~\r").as_deref(), Some("Check the units"));
        assert_eq!(Tracker::default().input("12\r"), None);
    }
}
