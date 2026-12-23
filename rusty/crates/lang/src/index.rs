//! Project index: labels, citations, commands, words … of all files, built on a worker thread.
use std::{collections::HashMap, path::PathBuf, sync::Arc};

/// Where the project lives. All relative paths use `/`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project { pub dir: PathBuf, /// main file, relative ("chapters/main.tex")
    pub main: String, /// folder with the .aux/.bbl of the last build
    pub build: PathBuf, /// `lang` of the project config ("de"/"en"), if set
    pub lang: Option<String> }

/// Input of a scan. `files`: every file of the tree in tree order (relative paths; the top-level `build/` left out); the
/// index picks .tex/.bib/.sty/.cls and pictures itself. `open`: current text of open buffers, used instead of the disk.
#[derive(Clone, Debug, Default)]
pub struct ScanInput { pub project: Project, pub files: Vec<String>, pub open: HashMap<String, rc_text::Snapshot> }

#[derive(Clone, Debug, Default)]
pub struct ProjectIndex {
    pub project: Project,
    /// (file, text) of all text files, in tree order
    pub texts: Vec<(String, Arc<str>)>,
}
