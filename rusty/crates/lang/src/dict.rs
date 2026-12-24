//! The word lists: `<lang>.txt` (most frequent first), `<lang>_stems.txt` (with capitals), German compound parts.
use rustc_hash::FxHashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DictLang { De, En }
impl DictLang {
    pub fn name(self) -> &'static str { match self { DictLang::De => "Deutsch", DictLang::En => "English" } }
    /// "de…" → German, anything else English
    pub fn parse(s: &str) -> Self { if s.to_lowercase().starts_with("de") { DictLang::De } else { DictLang::En } }
    pub(crate) fn alphabet(self) -> &'static [char] {
        const A: [char; 30] = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z', 'ä', 'ö', 'ü', 'ß'];
        if self == DictLang::De { &A } else { &A[..26] }
    }
}

pub(crate) const NONE: u32 = u32::MAX;
#[derive(Clone, Copy)]
pub(crate) struct Entry { /// place in the frequency list or NONE
    pub rank: u32, /// index into `cased` or NONE
    cased: u32, pub stem: bool, pub part: bool, lower: bool }
impl Default for Entry { fn default() -> Self { Entry { rank: NONE, cased: NONE, stem: false, part: false, lower: false } } }

pub(crate) struct Dict {
    pub lang: DictLang, map: FxHashMap<&'static str, Entry>, cased: Vec<&'static str>,
    pub words: Vec<&'static str>, /// words by their first two letters, in order of frequency
    by2: FxHashMap<[char; 2], Vec<u32>>,
    pub stems: Vec<&'static str>,
}
static DE: OnceLock<Dict> = OnceLock::new();
static EN: OnceLock<Dict> = OnceLock::new();

impl Dict {
    /// If it is loaded already.
    pub fn get(l: DictLang) -> Option<&'static Dict> { match l { DictLang::De => DE.get(), DictLang::En => EN.get() } }
    /// Loads it if necessary (a few 10 ms: call it on a worker thread).
    pub fn load(l: DictLang) -> &'static Dict {
        match l {
            DictLang::De => DE.get_or_init(|| Self::build(l, include_str!("../dict/de.txt"), include_str!("../dict/de_stems.txt"), include_str!("../dict/de_parts.txt"))),
            DictLang::En => EN.get_or_init(|| Self::build(l, include_str!("../dict/en.txt"), include_str!("../dict/en_stems.txt"), "")),
        }
    }
    fn build(lang: DictLang, words: &'static str, stems: &'static str, parts: &'static str) -> Dict {
        let words: Vec<&'static str> = words.split('\n').collect();
        let mut map: FxHashMap<&'static str, Entry> = FxHashMap::with_capacity_and_hasher(260_000, Default::default());
        for (i, w) in words.iter().enumerate() { if !w.is_empty() { map.entry(w).or_default().rank = i as u32; } }
        let lower: &'static str = Box::leak(stems.to_lowercase().into_boxed_str());   // once per program run
        let (mut cased, mut sorted) = (vec![], vec![]);
        for (s, lw) in stems.split('\n').zip(lower.split('\n')) {
            if s.is_empty() { continue; }
            let e = map.entry(lw).or_default();
            if !e.stem { e.stem = true; sorted.push(lw); }
            if s == lw { e.lower = true; } else if e.cased == NONE { e.cased = cased.len() as u32; cased.push(s); }
        }
        for p in parts.split('\n') { if !p.is_empty() { map.entry(p).or_default().part = true; } }
        for e in map.values_mut() { if e.lower { e.cased = NONE; } }   // also exists in lower case (verb, adverb …) → not a pure noun
        sorted.sort_unstable();
        let mut by2: FxHashMap<[char; 2], Vec<u32>> = FxHashMap::default();
        for (i, w) in words.iter().enumerate() { let mut c = w.chars(); if let (Some(a), Some(b)) = (c.next(), c.next()) { by2.entry([a, b]).or_default().push(i as u32); } }
        Dict { lang, map, cased, words, by2, stems: sorted }
    }
    pub fn entry(&self, lw: &str) -> Option<&Entry> { self.map.get(lw) }
    pub fn rank(&self, lw: &str) -> Option<u32> { self.map.get(lw).map(|e| e.rank).filter(|r| *r != NONE) }
    pub fn stem(&self, lw: &str) -> bool { self.map.get(lw).is_some_and(|e| e.stem) }
    /// Proper capitals of a word that only exists with a capital (a noun, name or acronym).
    pub fn cased(&self, lw: &str) -> Option<&'static str> { self.map.get(lw).and_then(|e| self.cased.get(e.cased as usize)).copied() }
    /// Frequent words starting with `p`, most frequent first.
    pub fn starting<'a>(&'a self, p: &'a str) -> Box<dyn Iterator<Item = &'static str> + 'a> {
        let mut c = p.chars();
        match (c.next(), c.next()) {
            (Some(a), Some(b)) => Box::new(self.by2.get(&[a, b]).into_iter().flatten().map(|i| self.words[*i as usize]).filter(move |w| w.starts_with(p))),
            _ => Box::new(self.words.iter().copied().filter(move |w| w.starts_with(p))),
        }
    }

    pub fn suffix_known(&self, lw: &str) -> bool {
        if self.map.get(lw).is_some_and(|e| e.stem || e.rank != NONE) { return true; }
        const DE: &[&str] = &["n", "s", "e", "en", "er", "es", "em", "ern", "ens", "nen", "innen", "in", "st", "t", "te", "ten", "tes", "ter"];
        const EN: &[&str] = &["s", "es", "ed", "d", "ing", "ly", "er", "ers", "est", "ness", "ment"];
        for s in if self.lang == DictLang::De { DE } else { EN } {
            let Some(st) = lw.strip_suffix(s) else { continue };
            if st.chars().take(3).count() < 3 || s.starts_with('s') && st.ends_with('s') { continue; }
            if self.stem(st) { return true; }
        }
        if self.lang == DictLang::En {
            if let Some(b) = lw.strip_suffix("ies") && self.stem(&format!("{b}y")) { return true; }
            if let Some(b) = lw.strip_suffix("ing").or_else(|| lw.strip_suffix("ed")) && self.stem(&format!("{b}e")) { return true; }
        }
        false
    }
    fn head(&self, h: &str, n: usize) -> bool { self.map.get(h).is_some_and(|e| e.stem || e.part || n >= 4 && e.rank != NONE) }
    /// German compound: known part (+ linking s) + known tail, up to 3 joins.
    pub fn compound(&self, lw: &str, depth: u32) -> bool {
        let at: Vec<usize> = lw.char_indices().map(|c| c.0).collect(); let n = at.len();
        if depth > 2 || n < 6 { return false; }
        for k in (3..=n - 4).rev() {
            let (h, t) = lw.split_at(at[k]);
            if !(self.head(h, k) || k > 4 && h.strip_suffix('s').is_some_and(|x| self.head(x, k - 1))) { continue; }
            let e = self.map.get(t);
            if e.is_some_and(|e| e.stem) || (if n - k >= 6 { self.suffix_known(t) } else { e.is_some_and(|e| e.rank < 15_000) }) || self.compound(t, depth + 1) { return true; }
        }
        false
    }
}
