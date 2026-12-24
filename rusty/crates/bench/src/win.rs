//! Thin layer over the Windows API: clock, screen capture, input, windows and process trees.
use std::{ffi::c_void, mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::OnceLock};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, Media::timeBeginPeriod,
    System::{DataExchange::*, Diagnostics::ToolHelp::*, Memory::*, Ole::CF_UNICODETEXT, Performance::*, ProcessStatus::*, Registry::*, SystemInformation::*, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub fn init() { unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); timeBeginPeriod(1); } }
/// Milliseconds of the performance counter.
pub fn now() -> f64 { let mut c = 0; unsafe { QueryPerformanceCounter(&mut c); } qpc_ms(c) }
pub fn qpc_ms(c: i64) -> f64 {
    static F: OnceLock<f64> = OnceLock::new();
    c as f64 / *F.get_or_init(|| unsafe { let mut f = 0; QueryPerformanceFrequency(&mut f); f as f64 / 1e3 })
}
pub fn sleep(ms: f64) { if ms > 0.0 { std::thread::sleep(std::time::Duration::from_micros((ms * 1e3) as u64)); } }

/// Copies a rectangle of the screen as it is composed on the desktop (BGRX pixels).
pub struct Grab { mem: HDC, bmp: HBITMAP, bits: *mut u32, pub w: i32, pub h: i32 }
impl Grab {
    pub fn new(w: i32, h: i32) -> Self {
        unsafe {
            let scr = GetDC(null_mut()); let mem = CreateCompatibleDC(scr); ReleaseDC(null_mut(), scr);
            let mut bi: BITMAPINFO = zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..zeroed() };
            let mut bits: *mut c_void = null_mut(); let bmp = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null(), "no bitmap of {w} x {h}"); SelectObject(mem, bmp as _);
            Grab { mem, bmp, bits: bits as *mut u32, w, h }
        }
    }
    pub fn take(&mut self, x: i32, y: i32) -> &[u32] {
        unsafe { let scr = GetDC(null_mut()); BitBlt(self.mem, 0, 0, self.w, self.h, scr, x, y, SRCCOPY); ReleaseDC(null_mut(), scr); GdiFlush(); std::slice::from_raw_parts(self.bits, (self.w * self.h) as usize) }
    }
}
impl Drop for Grab { fn drop(&mut self) { unsafe { DeleteDC(self.mem); DeleteObject(self.bmp as _); } } }

fn key_input(vk: u16, up: bool) -> INPUT {
    let ext = matches!(vk, VK_HOME | VK_END | VK_DELETE | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT);
    unsafe { let mut i: INPUT = zeroed(); i.r#type = INPUT_KEYBOARD; i.Anonymous.ki = KEYBDINPUT { wVk: vk, wScan: MapVirtualKeyW(vk as u32, 0) as u16, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 } | if ext { KEYEVENTF_EXTENDEDKEY } else { 0 }, time: 0, dwExtraInfo: 0 }; i }
}
fn send(i: &[INPUT]) { unsafe { SendInput(i.len() as u32, i.as_ptr(), size_of::<INPUT>() as i32); } }
pub fn key(vk: u16, up: bool) { send(&[key_input(vk, up)]) }
pub fn vk(c: char) -> u16 { unsafe { (VkKeyScanW(c as u16) & 0xff) as u16 } }
pub fn tap(vk: u16) { key(vk, false); sleep(12.0); key(vk, true); }
/// A key by its place on the keyboard; what it means is decided by the layout of the receiving window, as with a real keyboard.
pub fn scan(code: u16, ext: bool, up: bool) { unsafe { let mut i: INPUT = zeroed(); i.r#type = INPUT_KEYBOARD; i.Anonymous.ki = KEYBDINPUT { wVk: 0, wScan: code, dwFlags: KEYEVENTF_SCANCODE | if ext { KEYEVENTF_EXTENDEDKEY } else { 0 } | if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 }; send(&[i]); } }
/// Whether the window handles its messages within the time.
pub fn answers(h: HWND, ms: u32) -> bool { let mut r = 0; unsafe { SendMessageTimeoutW(h, WM_NULL, 0, 0, SMTO_NORMAL, ms, &mut r) != 0 } }
pub fn scan_tap(code: u16) { scan(code, false, false); sleep(25.0); scan(code, false, true); sleep(35.0); }
pub struct Layout(HKL);
/// Loads the German keyboard layout.
pub fn german() -> Option<Layout> { let n: Vec<u16> = "00000407\0".encode_utf16().collect(); let h = unsafe { LoadKeyboardLayoutW(n.as_ptr(), KLF_ACTIVATE) }; (!h.is_null() && h as usize & 0xffff == 0x407).then_some(Layout(h)) }
impl Layout {
    /// Asks the window to use it, as Win+Space does; true if its thread then has it.
    pub fn give(&self, h: HWND) -> bool { for _ in 0..20 { unsafe { if GetKeyboardLayout(GetWindowThreadProcessId(h, null_mut())) == self.0 { return true; } PostMessageW(h, WM_INPUTLANGCHANGEREQUEST, 0, self.0 as LPARAM); } sleep(150.0); } false }
    /// Presses the keys for a character (Shift and AltGr included). False if the layout has no key for it.
    pub fn key(&self, c: char) -> bool {
        let v = unsafe { VkKeyScanExW(c as u16, self.0) }; if v == -1 { return false; }
        let code = unsafe { MapVirtualKeyExW((v & 0xff) as u32, MAPVK_VK_TO_VSC, self.0) } as u16; let (shift, altgr) = (v & 0x100 != 0, v & 0x600 == 0x600);
        if shift { scan(0x2a, false, false); sleep(15.0); } if altgr { scan(0x38, true, false); sleep(15.0); }
        scan_tap(code); if altgr { scan(0x38, true, true); } if shift { scan(0x2a, false, true); } sleep(20.0); true
    }
}
/// Text of the Windows clipboard.
pub fn clip_get() -> Option<String> {
    unsafe {
        for _ in 0..20 { if OpenClipboard(null_mut()) != 0 { let h = GetClipboardData(CF_UNICODETEXT as u32); let mut r = None;
            if !h.is_null() { let p = GlobalLock(h as _) as *const u16; if !p.is_null() { let mut n = 0; while *p.add(n) != 0 { n += 1; } r = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n))); GlobalUnlock(h as _); } } CloseClipboard(); return r; } sleep(50.0); }
        None
    }
}
pub fn clip_set(t: &str) -> bool {
    let w: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe { for _ in 0..20 { if OpenClipboard(null_mut()) != 0 { EmptyClipboard(); let g = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2); std::ptr::copy_nonoverlapping(w.as_ptr(), GlobalLock(g) as *mut u16, w.len()); GlobalUnlock(g); let ok = !SetClipboardData(CF_UNICODETEXT as u32, g as _).is_null(); CloseClipboard(); return ok; } sleep(50.0); } }
    false
}
pub fn combo(m: u16, vk: u16) { key(m, false); sleep(15.0); key(vk, false); sleep(20.0); key(vk, true); sleep(10.0); key(m, true); }
fn mouse(flags: u32, data: i32) { unsafe { let mut i: INPUT = zeroed(); i.r#type = INPUT_MOUSE; i.Anonymous.mi = MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 }; send(&[i]); } }
pub fn wheel(d: i32) { mouse(MOUSEEVENTF_WHEEL, d) }
pub fn point(x: i32, y: i32) { unsafe { SetCursorPos(x, y); } }
pub fn press() { mouse(MOUSEEVENTF_LEFTDOWN, 0); sleep(30.0); mouse(MOUSEEVENTF_LEFTUP, 0); }

pub struct Proc { pub pid: u32, pub parent: u32, pub name: String }
fn wide(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }
fn all() -> Vec<Proc> {
    let mut v = vec![];
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0); if s == INVALID_HANDLE_VALUE { return v; }
        let mut e: PROCESSENTRY32W = zeroed(); e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(s, &mut e);
        while ok != 0 { v.push(Proc { pid: e.th32ProcessID, parent: e.th32ParentProcessID, name: wide(&e.szExeFile).to_lowercase() }); ok = Process32NextW(s, &mut e); }
        CloseHandle(s);
    }
    v
}
/// The process and everything it started.
pub fn tree(root: u32) -> Vec<Proc> {
    let mut rest = all(); let mut out: Vec<Proc> = vec![]; let mut want = vec![root];
    while let Some(w) = want.pop() {
        let mut i = 0;
        while i < rest.len() { if rest[i].pid == w || rest[i].parent == w && rest[i].pid != 0 { let p = rest.swap_remove(i); if p.pid != w { want.push(p.pid); } out.push(p); } else { i += 1; } }
    }
    out
}
pub fn running(name: &str) -> bool { all().iter().any(|p| p.name == name) }
fn with<T>(pid: u32, access: u32, f: impl FnOnce(HANDLE) -> T) -> Option<T> { unsafe { let h = OpenProcess(access, 0, pid); if h.is_null() { return None; } let r = f(h); CloseHandle(h); Some(r) } }
/// CPU time of a process so far, in ms (all cores).
pub fn cpu(pid: u32) -> f64 {
    with(pid, PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe { let mut t: [FILETIME; 4] = zeroed(); let [a, b, k, u] = &mut t; GetProcessTimes(h, a, b, k, u); let ms = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e4; ms(k) + ms(u) }).unwrap_or(0.0)
}
/// (working set, private bytes) in MB
pub fn mem(pid: u32) -> (f64, f64) {
    with(pid, PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe { let mut c: PROCESS_MEMORY_COUNTERS_EX = zeroed(); c.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32; K32GetProcessMemoryInfo(h, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb); (c.WorkingSetSize as f64 / 1048576.0, c.PrivateUsage as f64 / 1048576.0) }).unwrap_or((0.0, 0.0))
}
/// Which graphics libraries a process has loaded (shows whether it draws with the GPU, WARP or SwiftShader).
pub fn gfx_modules(pid: u32) -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid); if s == INVALID_HANDLE_VALUE { return v; }
        let mut e: MODULEENTRY32W = zeroed(); e.dwSize = size_of::<MODULEENTRY32W>() as u32;
        let mut ok = Module32FirstW(s, &mut e);
        while ok != 0 { let n = wide(&e.szModule).to_lowercase(); if ["d3d10warp.dll", "vk_swiftshader.dll", "d3d12core.dll", "d3d11.dll", "libglesv2.dll", "opengl32.dll", "vulkan-1.dll"].contains(&n.as_str()) { v.push(n); } ok = Module32NextW(s, &mut e); }
        CloseHandle(s);
    }
    v
}
/// Limits a process and what it starts to some processors.
pub fn affinity(pid: u32, mask: usize) { with(pid, PROCESS_SET_INFORMATION | PROCESS_QUERY_INFORMATION, |h| unsafe { SetProcessAffinityMask(h, mask); }); }
pub fn kill(pid: u32) { with(pid, PROCESS_TERMINATE, |h| unsafe { TerminateProcess(h, 1); }); }

#[derive(Clone, Copy, Debug, Default)]
pub struct Area { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
struct Find { pids: Vec<u32>, best: (i64, HWND) }
unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 {
    unsafe {
        let f = &mut *(l as *mut Find); let mut pid = 0; GetWindowThreadProcessId(h, &mut pid);
        if f.pids.contains(&pid) && IsWindowVisible(h) != 0 && GetWindow(h, GW_OWNER).is_null() {
            let mut r: RECT = zeroed(); GetWindowRect(h, &mut r); let a = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
            if r.right - r.left > 300 && r.bottom - r.top > 200 && a > f.best.0 { f.best = (a, h); }
        }
        1
    }
}
/// The largest visible top-level window of these processes.
pub fn window(pids: Vec<u32>) -> Option<HWND> { let mut f = Find { pids, best: (0, null_mut()) }; unsafe { EnumWindows(Some(each), &mut f as *mut _ as LPARAM); } (f.best.0 > 0).then_some(f.best.1) }
pub fn title(h: HWND) -> String { let mut b = [0u16; 300]; unsafe { let n = GetWindowTextW(h, b.as_mut_ptr(), 300); String::from_utf16_lossy(&b[..n.max(0) as usize]) } }
pub fn client(h: HWND) -> Area { unsafe { let mut r: RECT = zeroed(); GetClientRect(h, &mut r); let mut p = POINT { x: 0, y: 0 }; ClientToScreen(h, &mut p); Area { x: p.x, y: p.y, w: r.right, h: r.bottom } } }
pub fn scale(h: HWND) -> f64 { unsafe { GetDpiForWindow(h) as f64 / 96.0 } }
/// Gives the window a client area of exactly this size.
pub fn resize(h: HWND, x: i32, y: i32, w: i32, hh: i32) {
    unsafe { ShowWindow(h, SW_RESTORE); }
    let (mut ow, mut oh) = (w, hh);
    for _ in 0..3 { unsafe { SetWindowPos(h, null_mut(), x, y, ow, oh, SWP_NOZORDER | SWP_NOACTIVATE); } sleep(400.0); let c = client(h); if (c.w, c.h) == (w, hh) { break; } ow += w - c.w; oh += hh - c.h; }
}
pub fn to_front(h: HWND) { unsafe { if GetForegroundWindow() != h { key(VK_MENU, false); SetForegroundWindow(h); key(VK_MENU, true); } } }
pub fn front_pid() -> u32 { unsafe { let mut p = 0; GetWindowThreadProcessId(GetForegroundWindow(), &mut p); p } }
pub fn close(h: HWND) { unsafe { PostMessageW(h, WM_CLOSE, 0, 0); } }

fn reg(path: &str, name: &str) -> Option<String> {
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>(); let mut b = [0u16; 256]; let mut n = 512u32;
    unsafe { (RegGetValueW(HKEY_LOCAL_MACHINE, w(path).as_ptr(), w(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut c_void, &mut n) == 0).then(|| wide(&b).trim().to_string()) }
}
/// Facts about the machine that matter for the numbers; no user or computer name.
pub fn machine() -> serde_json::Value {
    unsafe {
        let mut gpus = vec![]; let mut i = 0;
        loop { let mut d: DISPLAY_DEVICEW = zeroed(); d.cb = size_of::<DISPLAY_DEVICEW>() as u32; if EnumDisplayDevicesW(null(), i, &mut d, 0) == 0 { break; } let n = wide(&d.DeviceString); if !gpus.contains(&n) { gpus.push(n); } i += 1; }
        let mut m: DEVMODEW = zeroed(); m.dmSize = size_of::<DEVMODEW>() as u16; EnumDisplaySettingsW(null(), ENUM_CURRENT_SETTINGS, &mut m);
        let mut si: SYSTEM_INFO = zeroed(); GetSystemInfo(&mut si); let mut ms: MEMORYSTATUSEX = zeroed(); ms.dwLength = size_of::<MEMORYSTATUSEX>() as u32; GlobalMemoryStatusEx(&mut ms);
        const NT: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        serde_json::json!({"cpu": reg(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString"), "logical_cpus": si.dwNumberOfProcessors, "ram_gb": (ms.ullTotalPhys as f64 / 1073741824.0).round(), "display_adapters": gpus,
            "screen": [m.dmPelsWidth, m.dmPelsHeight], "refresh_hz": m.dmDisplayFrequency, "windows": reg(NT, "ProductName"), "build": reg(NT, "CurrentBuildNumber")})
    }
}
