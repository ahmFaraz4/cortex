//! Updates of rustyCortex: the quiet check after the start, its toasts, and "Restart & update".
use crate::g::G;
use rc_update::{Status, Updater};

pub struct Update { pub up: Updater, /// "Restart & update" was clicked: everything is being saved
    pub installing: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step { Wait, Install, /// not everything is on the disk: no update, the window stays
    Stop }
impl Update {
    pub fn new(g: &G) -> Update { let up = Updater::new(g.waker.clone()); if g.names.is_none() { up.quiet_check(); } Update { up, installing: false } }
    pub fn status(&self) -> &Status { self.up.status() }
    /// Once per frame. The toasts are left out while Settings are open, which show the same.
    pub fn poll(&mut self, g: &mut G, settings_open: bool) { for n in self.up.poll() { if !settings_open { g.toast(n.text()); } } }
}
/// Decides while the files are being saved. `failed`: files that could not be written; `secs`: since the click.
pub fn step(settled: bool, failed: usize, secs: f64) -> Step { if failed > 0 || !settled && secs > 12.0 { Step::Stop } else if settled { Step::Install } else { Step::Wait } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_installs_with_unsaved_files() { for (a, w) in [((true, 0, 0.1), Step::Install), ((false, 0, 1.0), Step::Wait), ((false, 0, 12.5), Step::Stop), ((true, 1, 0.1), Step::Stop), ((false, 2, 1.0), Step::Stop)] { assert_eq!(step(a.0, a.1, a.2), w, "{a:?}"); } }
}
