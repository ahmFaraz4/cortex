//! One running instance per data folder. A second start hands its project path to the first one, brings it to the front and
//! ends. The names are rustyCortex' own, so it runs beside the Electron app.
use std::{io::Write, sync::mpsc::Sender};
#[cfg(not(windows))]
use std::io::Read;

/// What a second start asks for; empty = only come to the front.
pub type Msg = String;
fn key() -> String { rc_core::util::hash(&rc_core::paths::norm(&rc_core::paths::data()).to_lowercase()) }

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ptr::null;
    use windows_sys::Win32::{Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE}, Storage::FileSystem::{ReadFile, PIPE_ACCESS_INBOUND}, System::{Pipes::{ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT}, Threading::CreateMutexW}, UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY}};
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn pipe() -> String { format!(r"\\.\pipe\de.faraz.rustycortex-{}", key()) }
    pub fn first() -> bool { unsafe { let h = CreateMutexW(null(), 0, wide(&format!("Local\\de.faraz.rustycortex-{}", key())).as_ptr()); h.is_null() || GetLastError() != ERROR_ALREADY_EXISTS } }   // kept open until the process ends
    pub fn send(m: &str) -> bool {
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };          // else Windows only lets the taskbar button blink
        for _ in 0..50 { if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open(pipe()) { return f.write_all(m.as_bytes()).is_ok(); } std::thread::sleep(std::time::Duration::from_millis(100)); }
        false
    }
    pub fn listen(tx: Sender<Msg>, wake: impl Fn() + Send + 'static) {
        std::thread::spawn(move || unsafe {
            loop {
                let h: HANDLE = CreateNamedPipeW(wide(&pipe()).as_ptr(), PIPE_ACCESS_INBOUND, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 4, 0, 65536, 0, null());
                if h == INVALID_HANDLE_VALUE { return; }
                if ConnectNamedPipe(h, std::ptr::null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED {
                    let mut all = vec![]; let mut buf = [0u8; 4096];
                    loop { let mut n = 0u32; if ReadFile(h, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n, std::ptr::null_mut()) == 0 || n == 0 || all.len() > 65536 { break; } all.extend_from_slice(&buf[..n as usize]); }
                    if tx.send(String::from_utf8_lossy(&all).into_owned()).is_err() { return; } wake();
                }
                DisconnectNamedPipe(h); CloseHandle(h);
            }
        });
    }
}
#[cfg(unix)]
mod imp {
    use super::*;
    use std::os::unix::net::{UnixListener, UnixStream};
    fn sock() -> std::path::PathBuf { std::env::temp_dir().join(format!("rustycortex-{}.sock", key())) }
    static L: parking_lot::Mutex<Option<UnixListener>> = parking_lot::Mutex::new(None);
    pub fn first() -> bool {
        if UnixStream::connect(sock()).is_ok() { return false; }
        let _ = std::fs::remove_file(sock()); *L.lock() = UnixListener::bind(sock()).ok(); true
    }
    pub fn send(m: &str) -> bool { UnixStream::connect(sock()).is_ok_and(|mut s| s.write_all(m.as_bytes()).is_ok()) }
    pub fn listen(tx: Sender<Msg>, wake: impl Fn() + Send + 'static) {
        let Some(l) = L.lock().take() else { return };
        std::thread::spawn(move || for s in l.incoming().flatten() { let mut t = String::new(); if s.take(65536).read_to_string(&mut t).is_ok() { if tx.send(t).is_err() { return; } wake(); } });
    }
}
pub use imp::*;
