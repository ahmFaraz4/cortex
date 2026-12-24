//! SyncTeX: from the PDF to the source and back, through the `synctex` program. [`inverse`] and [`forward`] block: call them on a thread.
use crate::{re, tex_command, Job};
use std::time::Duration;
use unicode_normalization::UnicodeNormalization;

/// Messages of the old app.
pub const NO_SOURCE: &str = "SyncTeX found no source position here";
pub const NO_PDF: &str = "SyncTeX found no PDF position (compile first)";

#[derive(Clone, Debug, PartialEq)]
pub struct SourcePos { /// relative to the project
    pub file: String, /// false: not in the project → toast `Source: <file>`
    pub exists: bool, /// 1-based
    pub line: u32 }
/// All in PDF points from the top left corner of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PdfPos { /// 1-based
    pub page: u32, pub y: f32, pub x: f32, /// box around the line: left, baseline, width, height
    pub h: f32, pub v: f32, pub width: f32, pub height: f32 }
/// The word that was double-clicked in the PDF and up to 4 words before and after it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WordHint { pub word: String, pub before: Vec<String>, pub after: Vec<String> }

/// Source position of a point of the compiled PDF (page 1-based, points from the top left).
pub fn inverse(job: &Job, texbin: &str, page: u32, x: f32, y: f32) -> Option<SourcePos> {
    let mut at = std::ffi::OsString::from(format!("{page}:{x:.1}:{y:.1}:")); at.push(job.pdf());
    let r = tex_command("synctex", texbin).args(["edit", "-o"]).arg(at).cwd(&job.cwd()).timeout(Duration::from_secs(15)).run();
    let f = re!(r"Input:(.*)").captures(&r.out)?[1].trim().to_string();
    let line = re!(r"Line:(-?\d+)").captures(&r.out)?[1].parse::<i64>().ok()?.max(1) as u32;
    let mut file = job.rel_file(&f); if !re!(r"\.\w+$").is_match(&file) { file += ".tex"; }
    Some(SourcePos { exists: job.project.join(&file).is_file(), file, line })
}
/// PDF position of a source line (`rel` to the project, `line` 1-based).
pub fn forward(job: &Job, texbin: &str, rel: &str, line: u32) -> Option<PdfPos> {
    let from_main = (!job.main_dir().is_empty()).then(|| rel.strip_prefix(job.main_dir())?.strip_prefix('/')).flatten().unwrap_or(rel);
    let full = format!("{}/{rel}", rc_core::paths::norm(&job.project));
    [full, from_main.to_string(), format!("./{from_main}")].iter().find_map(|f| {
        let r = tex_command("synctex", texbin).args(["view", "-i"]).arg(format!("{line}:1:{f}")).arg("-o").arg(job.pdf()).cwd(&job.cwd()).timeout(Duration::from_secs(15)).run();
        parse_view(&r.out)
    })
}
fn parse_view(out: &str) -> Option<PdfPos> {
    let page = re!(r"Page:(\d+)").captures(out)?[1].parse().ok()?;
    let mut p = PdfPos { page, ..Default::default() }; let mut seen = 0;
    for l in out.lines() {
        if l.starts_with("Page:") { seen += 1; if seen > 1 { break; } }
        let Some((k, v)) = l.split_once(':') else { continue }; let Ok(v) = v.trim().parse::<f32>() else { continue };
        match k { "x" => p.x = v, "y" => p.y = v, "h" => p.h = v, "v" => p.v = v, "W" => p.width = v, "H" => p.height = v, _ => {} }
    }
    Some(p)
}

fn words(s: &str) -> Vec<String> { s.nfkc().collect::<String>().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(Into::into).collect() }
/// SyncTeX gives the line (often the end of a paragraph); the clicked word and its neighbours find the exact spot in the
/// ±6 lines around it. `line` 1-based; returns the 1-based line and the byte column of the word.
pub fn locate_hint(text: &str, line: u32, hint: &WordHint) -> Option<(u32, usize)> {
    let w = hint.word.strip_suffix('-').unwrap_or(&hint.word); if w.is_empty() { return None; }
    let lines: Vec<&str> = text.split('\n').collect(); let line = line as i64;
    let mut best: Option<(f64, u32, usize)> = None;
    for d in 0..=6i64 { for ln in if d == 0 { vec![line] } else { vec![line - d, line + d] } {
        if ln < 1 || ln > lines.len() as i64 { continue; }
        let ln = ln as usize; let src = lines[ln - 1]; if src.trim_start().starts_with('%') { continue; }
        for (i, _) in src.match_indices(w) {
            if src[..i].chars().next_back().is_some_and(char::is_alphanumeric) { continue; }
            let mut pre = words(&format!("{} {}", lines[ln.saturating_sub(3)..ln - 1].join(" "), &src[..i])); if pre.len() > 6 { pre.drain(..pre.len() - 6); }
            let mut post = words(&format!("{} {}", &src[i + w.len()..], lines[ln..lines.len().min(ln + 2)].join(" "))); post.truncate(6);
            let mut score = -(d as f64) * 0.6 + if src[i..].starts_with(&hint.word) { 0.5 } else { 0.0 };
            let nb = hint.before.len();
            for (k, x) in hint.before.iter().enumerate() { if pre.contains(x) { score += 1.0 + if (pre.len() + k).checked_sub(nb).and_then(|j| pre.get(j)) == Some(x) { 1.0 } else { 0.0 }; } }
            for (k, x) in hint.after.iter().enumerate() { if post.contains(x) { score += 1.0 + if post.get(k) == Some(x) { 1.0 } else { 0.0 }; } }
            if best.is_none_or(|b| score > b.0) { best = Some((score, ln as u32, i)); }
        }
    } }
    best.map(|b| (b.1, b.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hint(w: &str, b: &[&str], a: &[&str]) -> WordHint { WordHint { word: w.into(), before: b.iter().map(|x| x.to_string()).collect(), after: a.iter().map(|x| x.to_string()).collect() } }
    #[test]
    fn finds_the_word() {
        let t = "% das Haus steht hier\nWir sehen das Haus am See,\ndann das Haus im Wald.\nÜber das Baum-\nhaus.\n";
        assert_eq!(locate_hint(t, 3, &hint("Haus", &["sehen", "das"], &["am", "See"])), Some((2, 14)));
        assert_eq!(locate_hint(t, 3, &hint("Haus", &["dann", "das"], &["im", "Wald"])), Some((3, 9)));
        assert_eq!(locate_hint(t, 2, &hint("Baum-", &["Über", "das"], &[])), Some((4, 10)));
        assert_eq!(locate_hint(t, 2, &hint("aus", &[], &[])), None);
        assert_eq!(locate_hint(t, 2, &hint("", &[], &[])), None);
        assert_eq!(locate_hint("", 9, &hint("x", &[], &[])), None);
    }
    #[test]
    fn view_output() { let p = parse_view("SyncTeX result begin\nOutput:x\nPage:2\nx:70.8\ny:81.8\nh:70\nv:84\nW:453\nH:10\nbefore:\nPage:3\ny:5\n").unwrap(); assert_eq!((p.page, p.y, p.height), (2, 81.8, 10.0)); assert_eq!(parse_view("SyncTeX ERROR"), None); }
}
