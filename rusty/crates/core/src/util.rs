//! Small helpers ported from index.html ("utilities").

/// FNV-1a over UTF-16 code units, like `hash()` in index.html (hex, no padding).
pub fn hash(s: &str) -> String {
    let mut h: u32 = 2166136261;
    for u in s.encode_utf16() { h ^= u as u32; h = h.wrapping_mul(16777619); }
    format!("{h:x}")
}
/// Lower-case extension without the dot, "" if there is none.
pub fn ext_of(p: &str) -> String {
    let name = p.rsplit(['/', '\\']).next().unwrap_or(p);
    match name.rfind('.') { Some(i) if i + 1 < name.len() => name[i + 1..].to_lowercase(), _ => String::new() }
}
pub fn base_name(p: &str) -> &str { p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(p) }
/// Parent folder of a relative path ("" at the top).
pub fn dir_of(rel: &str) -> &str { rel.rfind('/').map_or("", |i| &rel[..i]) }
pub fn join_rel(dir: &str, name: &str) -> String { if dir.is_empty() { name.into() } else { format!("{dir}/{name}") } }

pub const TEXT: &[&str] = &["tex", "bib", "sty", "cls", "txt", "md", "bst", "bbx", "cbx", "csv", "dat", "json", "tikz", "ltx", "dtx", "ins", "cfg", "def", "latexmkrc", "gitignore", "yml", "yaml", "py", "m", "lua"];
pub const IMG: &[&str] = &["png", "jpg", "jpeg", "gif", "svg", "webp"];
pub fn is_text(p: &str) -> bool { TEXT.contains(&ext_of(p).as_str()) }
pub fn is_img(p: &str) -> bool { IMG.contains(&ext_of(p).as_str()) }
/// TeX by-products that the file tree hides (`HIDE` in index.html).
pub fn is_hidden_aux(name: &str) -> bool {
    let n = name.to_lowercase();
    [".aux", ".log", ".out", ".toc", ".lof", ".lot", ".fls", ".fdb_latexmk", ".synctex.gz", ".synctex", ".bbl", ".blg", ".bcf", ".run.xml", ".nav", ".snm", ".vrb", ".xdv", ".fmt"].iter().any(|e| n.ends_with(e))
}
pub fn now_ms() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hash_like_js() { assert_eq!(hash(""), "811c9dc5"); assert_eq!(hash("a"), "e40c292c"); }
    #[test]
    fn ext() { assert_eq!(ext_of("a/b.TEX"), "tex"); assert_eq!(ext_of("a.b/c"), ""); assert_eq!(ext_of(".gitignore"), "gitignore"); }
}
