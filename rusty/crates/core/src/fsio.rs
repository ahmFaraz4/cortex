//! Safe file access. Every read and write of one file waits for the others, and a write never empties the file first:
//! the new content is written over the old one and the rest is cut off afterwards (like `putFile` in electron/main.js).
//! ALL project files must be read and written through this module, off the UI thread.
use parking_lot::Mutex;
use std::{collections::HashMap, fs::{File, OpenOptions}, io::{self, Read, Seek, SeekFrom, Write}, path::Path, sync::{Arc, LazyLock}, time::{Duration, Instant}};

static LOCKS: LazyLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = LazyLock::new(Default::default);

fn key(p: &Path) -> String { std::path::absolute(p).unwrap_or_else(|_| p.into()).to_string_lossy().replace('\\', "/").to_lowercase() }

/// Runs `f` while no other rustyCortex thread reads or writes `p`. Use it for read-compare-write. Not re-entrant:
/// inside, use [`read_raw`] / [`write_raw`].
pub fn in_turn<T>(p: &Path, f: impl FnOnce() -> T) -> T {
    let k = key(p);
    let l = LOCKS.lock().entry(k.clone()).or_default().clone();
    let r = { let _g = l.lock(); f() };
    let mut m = LOCKS.lock();
    if Arc::strong_count(&l) == 2 { m.remove(&k); }
    r
}
pub fn read(p: &Path) -> io::Result<Vec<u8>> { in_turn(p, || read_raw(p)) }
pub fn write(p: &Path, data: &[u8]) -> io::Result<()> { in_turn(p, || write_raw(p, data)) }
/// UTF-8 text; invalid bytes become U+FFFD (like Node's `readFile(…, 'utf8')`, but the BOM is kept). Prefer
/// [`read_text_strict`] for files that will be edited and saved again.
pub fn read_text(p: &Path) -> io::Result<String> { read(p).map(|b| String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())) }
/// Fails with `InvalidData` if the file is not UTF-8, so that an editor never writes replacement characters back.
pub fn read_text_strict(p: &Path) -> io::Result<String> { read(p).and_then(|b| String::from_utf8(b).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "not UTF-8 text"))) }

/// Windows: another program has the file open right now (sharing or lock violation). It is over in a moment, so try again.
fn busy(e: &io::Error) -> bool { cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) }
fn patient<T>(mut f: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let t = Instant::now(); loop { match f() { Err(e) if busy(&e) && t.elapsed() < Duration::from_millis(1500) => std::thread::sleep(Duration::from_millis(15)), r => return r } }
}
/// Without the lock (only inside [`in_turn`]).
pub fn read_raw(p: &Path) -> io::Result<Vec<u8>> { patient(|| { let mut v = vec![]; File::open(p)?.read_to_end(&mut v)?; Ok(v) }) }
/// Read, decide, write with ONE handle: `f` gets the content and returns the new one, or `None` = write nothing (`false`).
/// Windows: nobody else can write, replace or delete the file until this returns; if somebody is writing it, this waits up to 1.5 s
/// and then fails. Elsewhere there is no such lock: a write of another program between our read and our write (the time
/// `f` needs) is lost. Without the lock (only inside [`in_turn`]). Never truncates before the new content is written.
pub fn update_raw(p: &Path, f: impl FnOnce(&[u8]) -> Option<Vec<u8>>) -> io::Result<bool> {
    let mut o = OpenOptions::new(); o.read(true).write(true);
    #[cfg(windows)]
    { use std::os::windows::fs::OpenOptionsExt; o.share_mode(1); }                          // FILE_SHARE_READ
    let mut h = patient(|| o.open(p))?; let mut v = vec![]; h.read_to_end(&mut v)?;
    let Some(n) = f(&v) else { return Ok(false) };
    h.seek(SeekFrom::Start(0))?; h.write_all(&n)?; h.set_len(n.len() as u64)?; h.flush()?; Ok(true)
}
/// Creates a file; fails with `AlreadyExists` if another program was faster.
pub fn create_raw(p: &Path, data: &[u8]) -> io::Result<()> { OpenOptions::new().write(true).create_new(true).open(p)?.write_all(data) }
/// For the app's own data: a crash or a power cut leaves either the old or the new file. Not for the user's documents: replacing a
/// file loses its access rights and links and disturbs programs that have it open; those are written in place ([`update_raw`]).
pub fn replace(p: &Path, data: &[u8]) -> io::Result<()> {
    in_turn(p, || {
        let mut n = p.as_os_str().to_owned(); n.push(".new"); let n = std::path::PathBuf::from(n);
        { let mut f = File::create(&n)?; f.write_all(data)?; f.sync_all()?; }
        patient(|| std::fs::rename(&n, p)).inspect_err(|_| { let _ = std::fs::remove_file(&n); })
    })
}
/// Without the lock (only inside [`in_turn`]). Never truncates before the new content is written.
pub fn write_raw(p: &Path, data: &[u8]) -> io::Result<()> {
    match patient(|| OpenOptions::new().write(true).open(p)) {
        Ok(mut f) => { f.write_all(data)?; f.set_len(data.len() as u64)?; f.flush() }
        Err(e) if e.kind() == io::ErrorKind::NotFound => { let mut f = OpenOptions::new().write(true).create(true).truncate(false).open(p)?; f.write_all(data)?; f.set_len(data.len() as u64) }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> std::path::PathBuf { let d = std::env::temp_dir().join(format!("rc-core-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d.join(n) }
    #[test]
    fn overwrite_shrinks_and_grows() {
        let p = tmp("a.txt");
        for s in ["hello world", "hi", "a longer text than before", ""] { write(&p, s.as_bytes()).unwrap(); assert_eq!(read_text(&p).unwrap(), s); }
    }
    /// A foreign reader (not using our lock) must never see an empty file while we save.
    #[test]
    fn never_empty_for_foreign_readers() {
        let p = tmp("b.txt"); write(&p, &vec![b'x'; 200_000]).unwrap();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (q, s) = (p.clone(), stop.clone());
        let t = std::thread::spawn(move || { let mut min = usize::MAX; while !s.load(std::sync::atomic::Ordering::Relaxed) { if let Ok(b) = std::fs::read(&q) { min = min.min(b.len()); } } min });
        for i in 0..200 { write(&p, &vec![b'y'; 200_000 + i]).unwrap(); }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(t.join().unwrap() >= 200_000);
    }
    #[test]
    fn parallel_writers_do_not_mix() {
        let p = tmp("c.txt"); write(&p, b"").unwrap();
        std::thread::scope(|s| { for c in b'a'..=b'f' { let p = &p; s.spawn(move || for n in 0..50 { write(p, &vec![c; 10_000 + n * 7]).unwrap(); let b = read(p).unwrap(); assert!(b.iter().all(|x| *x == b[0])); }); } });
        assert!(LOCKS.lock().keys().all(|k| !k.ends_with("c.txt")));
    }
    #[test]
    fn replaces_as_a_whole() { let p = tmp("r.json"); for s in ["{}", "a longer one", "x"] { replace(&p, s.as_bytes()).unwrap(); assert_eq!(read_text(&p).unwrap(), s); } assert!(!tmp("r.json.new").exists()); }
    #[test]
    fn update_with_one_handle() {
        let p = tmp("d.txt"); write(&p, b"old").unwrap(); assert!(!update_raw(&p, |_| None).unwrap()); assert_eq!(read(&p).unwrap(), b"old");
        assert!(update_raw(&p, |v| { assert_eq!(v, b"old"); assert_eq!(std::fs::read(&p).unwrap(), b"old"); Some(b"x".to_vec()) }).unwrap()); assert_eq!(read(&p).unwrap(), b"x");
        assert_eq!(create_raw(&p, b"y").unwrap_err().kind(), io::ErrorKind::AlreadyExists); assert_eq!(update_raw(&tmp("none"), |_| None).unwrap_err().kind(), io::ErrorKind::NotFound);
    }
    /// The gap between compare and write is closed: others can neither write nor replace nor delete the file meanwhile.
    #[cfg(windows)]
    #[test]
    fn nobody_can_write_in_between() {
        let (p, q) = (tmp("e.txt"), tmp("e2.txt")); write(&p, b"old").unwrap(); write(&q, b"theirs").unwrap();
        update_raw(&p, |_| { for e in [std::fs::write(&p, "theirs"), std::fs::rename(&q, &p), std::fs::remove_file(&p)] { assert!(e.is_err()); } Some(b"mine".to_vec()) }).unwrap(); assert_eq!(read(&p).unwrap(), b"mine");
        // somebody has it open for writing: wait for a short one, fail for a long one, never write
        let h = OpenOptions::new().write(true).open(&p).unwrap(); let t = Instant::now(); assert!(busy(&update_raw(&p, |_| panic!()).unwrap_err())); assert!(t.elapsed() < Duration::from_secs(4)); drop(h);
        let h = OpenOptions::new().write(true).open(&p).unwrap(); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(200)); drop(h) }); assert!(update_raw(&p, |_| Some(b"2".to_vec())).unwrap());
    }
}
