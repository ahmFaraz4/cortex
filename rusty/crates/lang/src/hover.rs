//! What is under the mouse, the data of the preview card, and drawing of formulas and pictures (worker thread).
use crate::service::Lang;
use rc_core::Waker;
use std::{ops::Range, path::{Path, PathBuf}, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Formula { pub tex: String, pub display: bool }

#[derive(Clone, Debug, PartialEq)]
pub enum HoverTarget {
    /// `tex` is ready for drawing; `range`: bytes of the text
    Math { formula: Formula, range: Range<usize> },
    /// `\ref`-like, `\label` or `label=`
    Label(String),
    Cite(String),
    Image(String),
}
impl HoverTarget {
    /// Same id = same card, do not reopen it.
    pub fn id(&self) -> String {
        match self { HoverTarget::Math { formula, range } => format!("math:{}:{}", range.start, formula.tex.len()), HoverTarget::Label(k) => format!("ref:{k}"), HoverTarget::Cite(k) => format!("cite:{k}"), HoverTarget::Image(k) => format!("img:{k}") }
    }
}

/// How a piece of a caption or title looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style { pub bold: bool, pub italic: bool, /// monospace
    pub code: bool, /// a reference key: monospace 0.92 em in accent
    pub key: bool }
#[derive(Clone, Debug, PartialEq)]
pub enum Inline { Text(String, Style), Math(Formula) }

#[derive(Clone, Debug, PartialEq)]
pub enum Picture { File(PathBuf), /// muted text instead ("Image not found: …", "… — no preview for .eps")
    Note(String) }

/// Rows of the card, top to bottom (CSS classes of the old app in brackets).
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// [hvh] chip `kind` (upper case, accent on --sel), bold monospace `key`, right-aligned muted `right` ("page 3", year)
    Head { kind: String, key: String, right: String },
    /// [hvmath] formula, 1.08 × the card font × KaTeX's 1.21
    Math(Formula),
    /// [hvimg] picture, at most 280 px high, on white, centred
    Image(Picture),
    /// [hvcap]
    Caption(Vec<Inline>),
    /// [hvtitle] weight 600
    Title(Vec<Inline>),
    /// [hvau] opacity .85
    Authors(String),
    /// [hvm] muted
    Muted(String),
    /// [hvf] muted, 11 px, 6 px above
    Foot(String),
    /// [hvtab] rows of cells
    Table(Vec<Vec<Vec<Inline>>>),
    /// [hvcode] lines with numbers from `first`
    Code { first: usize, lines: Vec<String> },
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card { pub blocks: Vec<Block> }

/// Not premultiplied RGBA.
#[derive(Clone, PartialEq)]
pub struct RgbaImage { pub w: usize, pub h: usize, pub rgba: Vec<u8> }
impl std::fmt::Debug for RgbaImage { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "RgbaImage {}x{}", self.w, self.h) } }
/// A drawn formula with transparent background. `baseline`: pixels from the top to the baseline (for formulas inside text).
#[derive(Clone, Debug, PartialEq)]
pub struct MathImage { pub img: RgbaImage, pub baseline: f32 }

/// Worker thread for cards, formulas and pictures. All methods return at once; the waker is called when something is ready.
#[derive(Clone)]
pub struct Previews(Arc<()>);
impl Previews {
    pub fn new(lang: &Lang, waker: Waker) -> Self { let _ = (lang, waker); Previews(Arc::new(())) }
    /// Draws the first page of a PDF (max. pixel width given); set by the app, which owns PDFium. Called on the worker thread.
    pub fn set_pdf_loader(&self, f: impl Fn(&Path, u32) -> Option<RgbaImage> + Send + Sync + 'static) { let _ = f; }
    /// Starts building a card; `file`: the open file (relative), `text`: its current text. A newer request replaces an unfinished one.
    pub fn request(&self, t: &HoverTarget, file: &str, text: Arc<str>) -> u64 { let _ = (t, file, text); 0 }
    /// The finished card for the number `request` returned.
    pub fn card(&self, ticket: u64) -> Option<Arc<Card>> { let _ = ticket; None }
    /// The drawn formula, or None while it is being drawn. `px`: font size in physical pixels per em (KaTeX draws at 1.21 × the text
    /// size); `color`: text colour. Cheap when cached: call it every frame.
    pub fn math(&self, f: &Formula, color: [u8; 4], px: f32) -> Option<Arc<MathImage>> { let _ = (f, color, px); None }
    /// `None`: still loading; `Some(Err)`: text to show instead ("Could not show x"). Kept until the app restarts.
    pub fn image(&self, p: &Path) -> Option<Result<Arc<RgbaImage>, String>> { let _ = p; None }
    /// Everything on the card is drawn (open the card only then, so that it does not jump).
    pub fn ready(&self, c: &Card, color: [u8; 4], px: f32) -> bool { let _ = (c, color, px); true }
}
pub(crate) fn target(_t: &str, _p: usize) -> Option<HoverTarget> { None }
