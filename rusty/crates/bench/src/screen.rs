//! What is on the screen, and since when. With DXGI desktop duplication Windows reports every new desktop picture together
//! with the time it was presented, so the result does not depend on how often one looks. Where that is not available
//! (remote desktop, wine) the screen is copied again and again with GDI; then the time is that of the first copy that shows the change.
use crate::win::{self, Area, Grab};
use windows::{Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}}, core::Interface};

struct Dup { ctx: ID3D11DeviceContext, dev: ID3D11Device, out: IDXGIOutput1, dup: IDXGIOutputDuplication, desk: ID3D11Texture2D, stage: Option<(ID3D11Texture2D, i32, i32)>, seen: bool, n: u32 }
pub struct Screen { dup: Option<Dup>, grab: Option<Grab>, pub method: String }

fn duplicate(a: &IDXGIAdapter1, out: &IDXGIOutput) -> windows::core::Result<Dup> {
    unsafe {
        let (mut dev, mut ctx) = (None, None);
        D3D11CreateDevice(a, D3D_DRIVER_TYPE_UNKNOWN, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
        let (dev, ctx) = (dev.unwrap(), ctx.unwrap()); let out: IDXGIOutput1 = out.cast()?; let dup = out.DuplicateOutput(&dev)?; let m = dup.GetDesc().ModeDesc;
        let desk = texture(&dev, m.Width as i32, m.Height as i32, false)?; Ok(Dup { ctx, dev, out, dup, desk, stage: None, seen: false, n: 0 })
    }
}
impl Dup {
    fn new() -> windows::core::Result<Dup> {
        unsafe {
            let f: IDXGIFactory1 = CreateDXGIFactory1()?; let mut last = None;
            for i in 0.. { let Ok(a) = f.EnumAdapters1(i) else { break }; for o in 0.. { let Ok(out) = a.EnumOutputs(o) else { break };
                let d = out.GetDesc()?.DesktopCoordinates; if d.left != 0 || d.top != 0 { continue; }        // the primary screen
                match duplicate(&a, &out) { Ok(d) => return Ok(d), Err(e) => last = Some(e) } } }
            Err(last.unwrap_or_else(windows::core::Error::empty))
        }
    }
    /// Waits for the next desktop picture and returns when it was presented (ms of the performance counter).
    fn next(&mut self, ms: u32) -> Option<f64> {
        unsafe {
            let mut i = DXGI_OUTDUPL_FRAME_INFO::default(); let mut r = None;
            match self.dup.AcquireNextFrame(ms, &mut i, &mut r) {
                Ok(()) => { let t = i.LastPresentTime; if t != 0 { self.n += i.AccumulatedFrames.max(1); } if t != 0 && let Some(r) = r && let Ok(x) = r.cast::<ID3D11Texture2D>() { self.ctx.CopyResource(&self.desk, &x); self.seen = true; } let _ = self.dup.ReleaseFrame(); (t != 0).then(|| win::qpc_ms(t)) }
                Err(e) if e.code() == DXGI_ERROR_ACCESS_LOST => { if let Ok(d) = self.out.DuplicateOutput(&self.dev) { self.dup = d; } win::sleep(5.0); None }
                Err(_) => None,
            }
        }
    }
    fn read(&mut self, a: Area) -> Option<Vec<u32>> {
        unsafe {
            if !self.stage.as_ref().is_some_and(|s| (s.1, s.2) == (a.w, a.h)) { self.stage = Some((texture(&self.dev, a.w, a.h, true).ok()?, a.w, a.h)); }
            let s = &self.stage.as_ref()?.0; let b = D3D11_BOX { left: a.x.max(0) as u32, top: a.y.max(0) as u32, front: 0, right: (a.x + a.w).max(0) as u32, bottom: (a.y + a.h).max(0) as u32, back: 1 };
            self.ctx.CopySubresourceRegion(s, 0, 0, 0, 0, &self.desk, 0, Some(&b)); let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(s, 0, D3D11_MAP_READ, 0, Some(&mut m)).ok()?;
            let mut v = Vec::with_capacity((a.w * a.h) as usize); for y in 0..a.h as usize { v.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize) as *const u32, a.w as usize)); }
            self.ctx.Unmap(s, 0); for p in &mut v { *p &= 0xffffff; } Some(v)
        }
    }
}
fn texture(d: &ID3D11Device, w: i32, h: i32, read: bool) -> windows::core::Result<ID3D11Texture2D> {
    let t = D3D11_TEXTURE2D_DESC { Width: w as u32, Height: h as u32, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: if read { D3D11_USAGE_STAGING } else { D3D11_USAGE_DEFAULT }, BindFlags: 0, CPUAccessFlags: if read { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 }, MiscFlags: 0 };
    let mut o = None; unsafe { d.CreateTexture2D(&t, None, Some(&mut o))?; } o.ok_or_else(windows::core::Error::empty)
}
impl Screen {
    pub fn new(gdi: bool) -> Self {
        if gdi { return Screen { dup: None, grab: None, method: "GDI copies".into() }; }
        match Dup::new() { Ok(d) => Screen { dup: Some(d), grab: None, method: "DXGI desktop duplication (time of presentation)".into() }, Err(e) => Screen { dup: None, grab: None, method: format!("GDI copies, no desktop duplication: {}", e.message()) } }
    }
    /// The newest picture of this area.
    pub fn take(&mut self, a: Area) -> Vec<u32> {
        if let Some(d) = &mut self.dup { for _ in 0..200 { if d.next(if d.seen { 0 } else { 20 }).is_none() && d.seen { break; } } if let Some(v) = d.read(a) { return v; } }
        self.gdi(a)
    }
    fn gdi(&mut self, a: Area) -> Vec<u32> { if !self.grab.as_ref().is_some_and(|g| (g.w, g.h) == (a.w, a.h)) { self.grab = Some(Grab::new(a.w, a.h)); } self.grab.as_mut().unwrap().take(a.x, a.y).iter().map(|p| p & 0xffffff).collect() }
    /// Desktop pictures presented during the next `ms` ms. None without desktop duplication.
    pub fn count(&mut self, ms: f64) -> Option<u32> { let d = self.dup.as_mut()?; let n = d.n; let t = win::now(); while win::now() - t < ms { d.next(10); } Some(d.n - n) }
    /// Waits a few ms for a new picture; returns it with the time it appeared, or None if the desktop did not change.
    pub fn next(&mut self, a: Area) -> Option<(f64, Vec<u32>)> {
        match &mut self.dup { Some(d) => { let t = d.next(4)?; Some((t, d.read(a)?)) } None => { win::sleep(0.5); let v = self.gdi(a); Some((win::now(), v)) } }
    }
}
