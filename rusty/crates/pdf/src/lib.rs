//! PDF access through PDFium. PDFium is not thread-safe, so ONE worker thread does everything; the UI thread only puts
//! orders into a queue and picks up [`Event`]s. Nothing here blocks the caller (except [`render_page`], see there).
//!
//! ```no_run
//! let c = rc_pdf::Client::new(rc_core::Waker::none());      // one per view
//! c.open(rc_pdf::Source::Path("a.pdf".into()), true);       // → Event::Opened with a `Doc` (closed when dropped)
//! // c.render(doc tiles…) → Event::Tile, c.page(&doc, 0) → Event::Page (text + links), c.search(…) → Event::Hits
//! ```
//! Coordinates are big points (1/72 inch) from the top-left corner of the visible page (crop box, rotation applied),
//! exactly what `synctex edit -o page:x:y:file` expects and `synctex view` prints.
mod ffi;
mod text;
mod worker;

pub use ffi::LIB_NAME;
pub use text::{locate_hint, Ch, Line, PageText, WordHint, R};
pub use worker::{render_page, Client, Doc, Event, Image, Link, OpenError, Opened, Source, Target, Tile};
