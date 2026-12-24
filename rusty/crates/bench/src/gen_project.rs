//! The test project: same text as `tests/perf.js` of the old app (900 blocks, about 5,400 lines) plus a preamble that
//! makes a real compile (biblatex/biber, references), and the settings both apps start with.
use serde_json::json;
use std::{fs, io, path::Path};

pub const PROJECT: &str = "BenchProject";
const PREAMBLE: &str = r"\documentclass[11pt,a4paper]{report}
\usepackage[T1]{fontenc}
\usepackage[utf8]{inputenc}
\usepackage[english]{babel}
\usepackage{amsmath,amssymb,graphicx,booktabs,siunitx,csquotes}
\usepackage[backend=biber,style=numeric-comp,sorting=none]{biblatex}
\addbibresource{references.bib}
\usepackage[hidelinks]{hyperref}
\begin{document}
\tableofcontents
\input{chapters/big}
\input{chapters/small}
\printbibliography
\end{document}
";
/// Line (0-based) where the caret is placed, in the middle of the long file, and its byte offset and scroll position.
pub struct Files { pub big: String, pub caret: usize, #[cfg(test)] pub lines: usize }
pub fn big() -> Files {
    let mut t = String::new();
    for i in 0..900 {
        if i % 30 == 0 { t += &format!("\\section{{Section {}}}\n", i / 30); }
        t += &format!("The measurement number {i} shows that the \\textbf{{ionisation chamber}} works stably at $U = {i}\\,\\mathrm{{V}}$ \\cite{{key{}}}. More values are listed in section \\ref{{sec:{}}}.\n\\begin{{itemize}}\n    \\item First point\n    \\item Second point\n\\end{{itemize}}\n\n", i % 50, i % 3);
    }
    let caret = t.find("The measurement number 451").unwrap() - 1; // the empty line above it
    Files { #[cfg(test)] lines: t.lines().count(), big: t, caret }
}
fn put(dir: &Path, rel: &str, t: &str) -> io::Result<()> { let p = dir.join(rel); fs::create_dir_all(p.parent().unwrap())?; fs::write(p, t) }

/// Fresh home folder for one app with the project in it. `data` is the name of the app's folder (`Cortex` / `RustyCortex`).
pub fn home(home: &Path, data: &str, window: [i32; 4]) -> io::Result<()> {
    let f = big(); let p = home.join("Projects").join(PROJECT); let dir = p.to_string_lossy().replace('\\', "/");
    put(&p, "main.tex", PREAMBLE)?;
    put(&p, "chapters/big.tex", &f.big)?;
    let small: String = (0..3).map(|i| format!("\\section{{Short section {i}}}\\label{{sec:{i}}}\nA few lines about topic {i}, which are visible when the other tab is shown.\n\n\\[ a_{i} = \\int_0^1 x^{i}\\,dx \\]\n\n")).collect();
    put(&p, "chapters/small.tex", &small)?;
    put(&p, "references.bib", &(0..50).map(|i| format!("@article{{key{i},\n  title = {{Title {i}}},\n  author = {{Author, A.}},\n  journal = {{Journal}},\n  year = {{20{}}}\n}}\n", 10 + i % 10)).collect::<String>())?;
    let line = f.big[..f.caret].matches('\n').count();
    // identical settings; auto-compile off, so that compiles only run when the benchmark starts one
    let s = json!({
        "auto": false, "mode": "fast", "engine": "pdflatex", "theme": "dark", "uiDark": "slate", "edScheme": "cortex", "edFont": 13.5, "spell": true, "ac": true, "words": true, "autocorrect": true, "nouns": true,
        "dictLang": "en", "claudeOpen": false, "cfgVer": 2, "root": "~/Projects", "last": "", "recent": [{"path": dir, "name": PROJECT, "t": 1.8e12}],
        "edTabs": {(dir.clone()): {"open": ["chapters/small.tex", "chapters/big.tex"], "cur": "chapters/big.tex", "pos": {"chapters/big.tex": [(line.saturating_sub(12)) as f64 * 22.0, f.caret, f.caret]}}},
    });
    put(&home.join(data), "settings.json", &serde_json::to_string_pretty(&s)?)?;
    let w = json!({"x": window[0], "y": window[1], "width": window[2], "height": window[3], "max": false}).to_string();
    put(&home.join(data), if data == "Cortex" { ".electron/window.json" } else { ".state/window.json" }, &w)
}
/// Home folder for the keyboard test: one small file, suggestions and corrections off, so that the keys arrive as they are.
pub const KEYS_START: &str = "\\documentclass{article}\n\\begin{document}\n\\end{document}\n% keys\n";
pub fn home_keys(home: &Path, data: &str) -> io::Result<()> {
    let p = home.join("Projects").join(PROJECT); let dir = p.to_string_lossy().replace('\\', "/"); put(&p, "main.tex", KEYS_START)?;
    let s = json!({"auto": false, "theme": "dark", "spell": false, "ac": false, "words": false, "autocorrect": false, "nouns": false, "claudeOpen": false, "cfgVer": 2, "root": "~/Projects", "last": "", "recent": [{"path": dir, "name": PROJECT, "t": 1.8e12}]});
    put(&home.join(data), "settings.json", &serde_json::to_string_pretty(&s)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caret_on_empty_line_in_the_middle() {
        let f = big();
        assert!(f.lines > 5000 && f.big.is_ascii());
        assert_eq!(&f.big[f.caret - 1..f.caret + 1], "\n\n");
    }
}
