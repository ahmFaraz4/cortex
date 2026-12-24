//! The part of PDFium's C interface that rustyCortex uses, loaded at run time from `pdfium.dll` / `libpdfium.so`
//! (pinned by `tools/get-pdfium.py`). PDFium is not thread-safe: only `worker.rs` calls these functions, on one thread.
#![allow(non_snake_case)]
use std::{ffi::{c_char, c_int, c_uint, c_ulong, c_void}, path::{Path, PathBuf}};

pub type Ptr = *mut c_void;
#[repr(C)] #[derive(Default, Clone, Copy, Debug)]
pub struct RectF { pub left: f32, pub top: f32, pub right: f32, pub bottom: f32 }
#[repr(C)] #[derive(Default, Clone, Copy, Debug)]
pub struct SizeF { pub width: f32, pub height: f32 }
#[repr(C)]
pub struct Pause { pub version: c_int, pub need_to_pause: unsafe extern "C" fn(*mut Pause) -> c_int, pub user: Ptr }

macro_rules! api { ($($name:ident($($t:ty),*) $(-> $r:ty)?;)*) => {
    pub struct Api { $(pub $name: unsafe extern "C" fn($($t),*) $(-> $r)?,)* _lib: libloading::Library }
    impl Api {
        fn load(p: &Path) -> Result<Api, String> {
            // SAFETY: the signatures below are those of fpdfview.h, fpdf_text.h, fpdf_doc.h and fpdf_progressive.h
            unsafe { let lib = libloading::Library::new(p).map_err(|e| e.to_string())?;
                Ok(Api { $($name: *lib.get(concat!(stringify!($name), "\0").as_bytes()).map_err(|e| e.to_string())?,)* _lib: lib }) }
        }
    }
} }
api! {
    FPDF_InitLibrary();
    FPDF_LoadMemDocument64(*const c_void, usize, *const c_char) -> Ptr;
    FPDF_CloseDocument(Ptr);
    FPDF_GetLastError() -> c_ulong;
    FPDF_GetPageCount(Ptr) -> c_int;
    FPDF_GetPageSizeByIndexF(Ptr, c_int, *mut SizeF) -> c_int;
    FPDF_LoadPage(Ptr, c_int) -> Ptr;
    FPDF_ClosePage(Ptr);
    FPDF_DeviceToPage(Ptr, c_int, c_int, c_int, c_int, c_int, c_int, c_int, *mut f64, *mut f64) -> c_int;
    FPDFBitmap_CreateEx(c_int, c_int, c_int, Ptr, c_int) -> Ptr;
    FPDFBitmap_Destroy(Ptr);
    FPDF_RenderPageBitmap_Start(Ptr, Ptr, c_int, c_int, c_int, c_int, c_int, c_int, *mut Pause) -> c_int;
    FPDF_RenderPage_Continue(Ptr, *mut Pause) -> c_int;
    FPDF_RenderPage_Close(Ptr);
    FPDFText_LoadPage(Ptr) -> Ptr;
    FPDFText_ClosePage(Ptr);
    FPDFText_CountChars(Ptr) -> c_int;
    FPDFText_GetUnicode(Ptr, c_int) -> c_uint;
    FPDFText_GetLooseCharBox(Ptr, c_int, *mut RectF) -> c_int;
    FPDFLink_Enumerate(Ptr, *mut c_int, *mut Ptr) -> c_int;
    FPDFLink_GetAnnotRect(Ptr, *mut RectF) -> c_int;
    FPDFLink_GetDest(Ptr, Ptr) -> Ptr;
    FPDFLink_GetAction(Ptr) -> Ptr;
    FPDFAction_GetType(Ptr) -> c_ulong;
    FPDFAction_GetDest(Ptr, Ptr) -> Ptr;
    FPDFAction_GetURIPath(Ptr, Ptr, Ptr, c_ulong) -> c_ulong;
    FPDFDest_GetDestPageIndex(Ptr, Ptr) -> c_int;
    FPDFDest_GetLocationInPage(Ptr, *mut c_int, *mut c_int, *mut c_int, *mut f32, *mut f32, *mut f32) -> c_int;
}
pub const ERR_PASSWORD: c_ulong = 4;
pub const ERR_SECURITY: c_ulong = 5;
pub const FORMAT_BGRA: c_int = 4;
pub const FLAG_ANNOT: c_int = 0x01;
pub const FLAG_RGBA: c_int = 0x10;
pub const RENDER_TOBECONTINUED: c_int = 1;

pub const LIB_NAME: &str = if cfg!(windows) { "pdfium.dll" } else if cfg!(target_os = "macos") { "libpdfium.dylib" } else { "libpdfium.so" };
/// Next to the exe, one folder up (test binaries live in `deps/`), then `RUSTYCORTEX_PDFIUM` (file or folder).
fn places() -> Vec<PathBuf> {
    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let mut v: Vec<PathBuf> = dir.iter().flat_map(|d| [Some(d.join(LIB_NAME)), d.parent().map(|p| p.join(LIB_NAME))]).flatten().collect();
    if let Some(e) = std::env::var_os("RUSTYCORTEX_PDFIUM").map(PathBuf::from) { v.push(if e.is_dir() { e.join(LIB_NAME) } else { e }); }
    v
}
pub fn load() -> Result<Api, String> {
    let mut err = format!("{LIB_NAME} was not found next to the program");
    for p in places().into_iter().filter(|p| p.exists()) {
        match Api::load(&p) { Ok(a) => { unsafe { (a.FPDF_InitLibrary)() }; return Ok(a) } Err(e) => err = format!("{}: {e}", p.display()) }
    }
    Err(err)
}
