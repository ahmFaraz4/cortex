//! The native file dialogs. They block, so they run on worker threads.
use rc_core::paths;
use std::{path::{Path, PathBuf}, sync::Arc};

#[derive(Clone, Debug, PartialEq)]
pub enum Pick { /// choose a folder; starts there
    Folder { title: String, start: PathBuf }, /// choose one existing file with one of these extensions
    File { title: String, start: PathBuf, kind: String, ext: Vec<String> }, /// name for a new file
    Save { title: String, start: PathBuf, name: String, kind: String, ext: Vec<String> } }
impl Pick {
    /// `start` may be missing or begin with `~`; the nearest existing folder is taken.
    pub fn folder(title: &str, start: &str) -> Pick { Pick::Folder { title: title.into(), start: paths::expand(start) } }
}
/// Shows a dialog and waits for it; `None` = cancelled.
#[derive(Clone)]
pub struct Sys(Arc<dyn Fn(&Pick) -> Option<PathBuf> + Send + Sync>);
impl Default for Sys { fn default() -> Self { Sys(Arc::new(native)) } }
impl Sys {
    pub fn new(f: impl Fn(&Pick) -> Option<PathBuf> + Send + Sync + 'static) -> Self { Sys(Arc::new(f)) }
    /// Blocks: call it on a worker thread.
    pub fn pick(&self, p: &Pick) -> Option<PathBuf> { (self.0)(p) }
}
fn existing(p: &Path) -> PathBuf { p.ancestors().find(|d| d.is_dir()).map_or_else(paths::home, Path::to_path_buf) }
fn native(p: &Pick) -> Option<PathBuf> {
    let d = rfd::FileDialog::new();
    match p {
        Pick::Folder { title, start } => d.set_title(title).set_directory(existing(start)).pick_folder(),
        Pick::File { title, start, kind, ext } => d.set_title(title).set_directory(existing(start)).add_filter(kind, ext).pick_file(),
        Pick::Save { title, start, name, kind, ext } => d.set_title(title).set_directory(existing(start)).set_file_name(name).add_filter(kind, ext).save_file(),
    }
}
