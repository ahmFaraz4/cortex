//! `Lang`: the shared state behind all synchronous questions of the editor.
use crate::{complete::{self, Completion, Source}, dict::{Dict, DictLang}, hover::{self, HoverTarget}, index::{Project, ProjectIndex, ScanInput}, spell::{self, Correction, SpellSpan, Speller, WordHint}};
use parking_lot::{Mutex, RwLock};
use rc_core::{fsio, paths, Settings, Waker};
use rc_text::Pos;
use rustc_hash::{FxHashMap, FxHashSet};
use std::{sync::{atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, Arc}, thread};

/// The open text and the caret: `Doc { lines: buf.lines(), caret: buf.sel.head }`.
#[derive(Clone, Copy, Debug)]
pub struct Doc<'a> { pub lines: &'a [Arc<str>], pub caret: Pos }

#[derive(Clone, Debug, PartialEq)]
struct Opts { ac: bool, words: bool, autocorrect: bool, nouns: bool, spell: bool, dict_lang: String }
/// Immutable; a change replaces the whole state, so the UI thread only ever copies one pointer under the lock.
struct State {
    opts: Opts, /// wanted language and its lists, once loaded
    lang: DictLang, dict: Option<&'static Dict>, user: Arc<FxHashSet<String>>, open: bool, ix: Arc<ProjectIndex>, nums: Arc<FxHashMap<String, u32>>,
    cache: Mutex<FxHashMap<Box<str>, bool>>,
}
impl State {
    fn speller(&self) -> Option<Speller<'_>> { Some(Speller { dict: self.dict?, user: &self.user, ix: &self.ix, nouns: self.opts.nouns, cache: &self.cache }) }
    /// Language by the settings, else by the document; German while no project is open.
    fn wanted(&self) -> DictLang { match self.opts.dict_lang.as_str() { "auto" | "" => if self.open { self.ix.doc_lang.unwrap_or(DictLang::En) } else { DictLang::De }, l => DictLang::parse(l) } }
}
struct Inner { state: RwLock<Arc<State>>, rev: AtomicU64, scan: AtomicU64, /// the dictionary file has been read; before that it must not be written
    user_loaded: AtomicBool, waker: Waker }

/// Handle to the language service; clones share the same state.
#[derive(Clone)]
pub struct Lang(Arc<Inner>);
fn user_file() -> std::path::PathBuf { paths::data().join("dictionary.txt") }
fn parse_words(t: &str) -> FxHashSet<String> { t.trim_start_matches('\u{feff}').lines().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).collect() }

impl Lang {
    /// Starts loading the user dictionary (`~/RustyCortex/dictionary.txt`, on the first start a copy of `~/Cortex/dictionary.txt`)
    /// and the German word lists on threads. `waker` is called when something new is ready.
    pub fn new(waker: Waker) -> Self {
        let l = Self::empty(waker); let m = l.clone();
        thread::spawn(move || {
            complete::warm(); spell::warm();
            // no own file yet: take a copy of the old app's. Unreadable (locked …): never write over it.
            let own = user_file(); let gone = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
            let read = || { for i in 0.. { match fsio::read_text(&own) { Err(e) if !gone(&e) && i < 20 => thread::sleep(std::time::Duration::from_millis(250)), r => return r } } unreachable!() };
            let t = match read() { Ok(t) => t, Err(e) if gone(&e) => String::new(), Err(_) => return }; let first = t.is_empty() && !own.exists();
            let file = parse_words(&t); let mut all = file.clone(); if first { all.extend(parse_words(&fsio::read_text(&paths::old_data().join("dictionary.txt")).unwrap_or_default())); }
            // words added in the meantime stay; from now on edits save themselves
            m.update(|s| { all.extend(s.user.iter().cloned()); s.user = Arc::new(all); }); m.0.user_loaded.store(true, SeqCst);
            if *m.st().user != file { m.save_user(); }
        });
        l.load_dict(); l
    }
    /// Without files and threads (tests).
    pub(crate) fn empty(waker: Waker) -> Self {
        let s = Settings::default();
        Lang(Arc::new(Inner { state: RwLock::new(Arc::new(State { opts: opts(&s), lang: DictLang::De, dict: Dict::get(DictLang::De), user: Default::default(), open: false, ix: Default::default(), nums: Default::default(), cache: Default::default() })), rev: AtomicU64::new(1), scan: AtomicU64::new(0), user_loaded: AtomicBool::new(false), waker }))
    }
    fn st(&self) -> Arc<State> { self.0.state.read().clone() }
    fn update(&self, f: impl FnOnce(&mut State)) {
        { let mut g = self.0.state.write(); let s = &**g; let mut n = State { opts: s.opts.clone(), lang: s.lang, dict: s.dict, user: s.user.clone(), open: s.open, ix: s.ix.clone(), nums: s.nums.clone(), cache: Default::default() }; f(&mut n); *g = Arc::new(n); }
        self.0.rev.fetch_add(1, SeqCst); self.0.waker.wake();
    }
    /// Switches to the wanted language; loads its lists on a thread the first time.
    fn load_dict(&self) {
        let s = self.st(); let w = s.wanted(); if s.lang == w && s.dict.is_some() { return; }
        self.update(|s| { s.lang = w; s.dict = Dict::get(w); });
        if Dict::get(w).is_none() { let m = self.clone(); thread::spawn(move || { let d = Dict::load(w); m.update(|s| if s.lang == w { s.dict = Some(d); }); }); }
    }
    /// Takes over `ac`, `words`, `autocorrect`, `nouns`, `spell`, `dict_lang`. Call it at the start and after every settings change.
    pub fn set_options(&self, s: &Settings) { let o = opts(s); if self.st().opts != o { self.update(|s| s.opts = o); self.load_dict(); } }
    /// Changes whenever `spell_line` or an open suggestion list may answer differently (dictionary loaded, word added, index or
    /// citation numbers renewed, settings).
    pub fn rev(&self) -> u64 { self.0.rev.load(SeqCst) }
    /// Language of the dictionary in use (None while loading).
    pub fn dict_lang(&self) -> Option<DictLang> { self.st().dict.map(|d| d.lang) }
    /// The word lists are loaded.
    pub fn ready(&self) -> bool { self.st().dict.is_some() }
    /// Footer chip: ("Deutsch · Autocorrect on", tooltip)
    pub fn chip(&self) -> (String, &'static str) {
        let s = self.st(); (format!("{} · Autocorrect {}", s.lang.name(), if s.opts.autocorrect { "on" } else { "off" }), if s.dict.is_some() { "Click to turn autocorrect on/off. Language follows the document (babel) — change it in Settings." } else { "Dictionary not loaded" })
    }

    // ---- user dictionary
    /// Sorted, lower case.
    pub fn user_words(&self) -> Vec<String> { let mut v: Vec<_> = self.st().user.iter().cloned().collect(); v.sort(); v }
    /// Adds one or several words (separated by blanks, commas or semicolons); the file is written on a thread.
    pub fn add_user_word(&self, w: &str) { let n: Vec<String> = w.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|x| !x.is_empty()).map(|x| x.to_lowercase()).collect(); if !n.is_empty() { self.edit_user(|u| u.extend(n)); } }
    pub fn remove_user_word(&self, w: &str) { let w = w.trim().to_lowercase(); self.edit_user(|u| { u.remove(&w); }); }
    fn edit_user(&self, f: impl FnOnce(&mut FxHashSet<String>)) {
        self.update(|s| f(Arc::make_mut(&mut s.user))); if self.0.user_loaded.load(SeqCst) { let m = self.clone(); thread::spawn(move || m.save_user()); }
    }
    /// Takes the newest list while the file is locked, so that two quick changes cannot be written in the wrong order.
    fn save_user(&self) { let p = user_file(); let _ = std::fs::create_dir_all(paths::data()); let _ = fsio::in_turn(&p, || fsio::write_raw(&p, self.user_words().join("\n").as_bytes())); }

    // ---- project
    /// Reads and indexes the project on a thread, then loads the fitting dictionary and the citation numbers. Call it 1.2 s after
    /// the last edit, after opening a project and after Settings. A newer call wins over a running one.
    pub fn scan(&self, input: ScanInput) {
        let n = self.0.scan.fetch_add(1, SeqCst) + 1; let m = self.clone();
        thread::spawn(move || {
            let ix = ProjectIndex::scan(&input); let nums = ix.cite_numbers();
            m.update(|s| if m.0.scan.load(SeqCst) == n { s.open = true; s.ix = Arc::new(ix); s.nums = Arc::new(nums); }); m.load_dict();
        });
    }
    /// For tests and for callers that scan themselves (`ProjectIndex::scan`).
    pub fn set_index(&self, ix: ProjectIndex) { self.0.scan.fetch_add(1, SeqCst); self.update(|s| { s.open = true; s.ix = Arc::new(ix); }); self.load_dict(); }
    pub fn index(&self) -> Arc<ProjectIndex> { self.st().ix.clone() }
    pub fn close_project(&self) { self.0.scan.fetch_add(1, SeqCst); self.update(|s| { s.open = false; s.ix = Default::default(); s.nums = Default::default(); }); self.load_dict(); }
    /// After a compile: reads the citation numbers from the build folder again (thread).
    pub fn build_finished(&self) {
        let m = self.clone(); let (n, ix) = (self.0.scan.load(SeqCst), self.index());
        thread::spawn(move || { let nums = ix.cite_numbers(); if *m.st().nums != nums && m.0.scan.load(SeqCst) == n { m.update(|s| s.nums = Arc::new(nums)); } });
    }
    pub fn project(&self) -> Project { self.st().ix.project.clone() }
    /// Path to write into `\includegraphics{…}` for a project file: relative to the main file, shortened by `\graphicspath`.
    pub fn gfx_ref(&self, rel: &str) -> String { self.st().ix.gfx_ref(rel) }

    // ---- spelling
    /// Words of the line to underline. `math`: state at the start of the line; `caret`: byte column if the caret is in this line
    /// (its word is left out). Empty when the setting is off or the dictionary is not loaded.
    pub fn spell_line(&self, line: &str, math: bool, caret: Option<usize>) -> Vec<SpellSpan> { let s = self.st(); if !s.opts.spell { return vec![]; } s.speller().map_or(vec![], |p| p.line(line, math, caret)) }
    /// Misspelled or wrongly capitalised word at a byte column, for the right-click menu.
    pub fn word_hint(&self, line: &str, col: usize) -> Option<WordHint> { self.st().speller()?.hint(line, col) }
    /// The same for the footer hint: nothing when underlining is switched off.
    pub fn footer_hint(&self, line: &str, col: usize) -> Option<WordHint> { let s = self.st(); if !s.opts.spell { return None; } s.speller()?.hint(line, col) }
    /// Up to 5 suggestions for an unknown word.
    pub fn suggestions(&self, word: &str) -> Vec<String> { self.st().speller().map_or(vec![], |p| p.suggestions(word)) }
    pub fn known(&self, word: &str) -> bool { self.st().speller().is_none_or(|p| p.known(word)) }
    /// Call it before Space, Enter or `. , ; : ! ? )` is inserted at `col` (no selection, no Ctrl/Alt).
    pub fn autocorrect(&self, line: &str, col: usize) -> Option<Correction> { let s = self.st(); if !s.opts.autocorrect { return None; } s.speller()?.autocorrect(line, col) }

    // ---- suggestions
    /// The suggestion list for the caret, or None if nothing fits. `force`: Ctrl+Space (words from 1 letter). Pass the list that is
    /// open as `prev`: the same typed text keeps the picked entry.
    pub fn complete(&self, doc: Doc, force: bool, prev: Option<&Completion>) -> Option<Completion> { let s = self.st(); Source { dict: s.dict, ix: &s.ix, nums: &s.nums, ac: s.opts.ac, words: s.opts.words }.complete(doc, force, prev) }

    // ---- previews
    /// What is under the mouse. `text`: the whole text, `pos`: byte offset.
    pub fn hover_target(&self, text: &str, pos: usize) -> Option<HoverTarget> { hover::target(text, pos) }
}
fn opts(s: &Settings) -> Opts { Opts { ac: s.ac, words: s.words, autocorrect: s.autocorrect, nouns: s.nouns, spell: s.spell, dict_lang: s.dict_lang.clone() } }

#[cfg(test)]
impl Lang {
    pub(crate) fn test(lang: DictLang, user: &[&str], ix: Option<ProjectIndex>) -> Self {
        let l = Self::empty(Waker::none()); let d = Dict::load(lang); let open = ix.is_some(); let nums = ix.as_ref().map(|i| i.cite_numbers()).unwrap_or_default();
        l.update(|s| { s.lang = lang; s.dict = Some(d); s.user = Arc::new(user.iter().map(|x| x.to_string()).collect()); s.open = open; if let Some(i) = ix { s.ix = Arc::new(i); } s.nums = Arc::new(nums); }); l
    }
    pub(crate) fn test_speller<R>(&self, f: impl FnOnce(&Speller) -> R) -> R { f(&self.st().speller().unwrap()) }
    pub(crate) fn test_options(&self, s: &Settings) { self.update(|x| x.opts = opts(s)); }
}
