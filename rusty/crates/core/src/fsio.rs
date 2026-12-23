//! Safe file access. Every read and write of one file waits for the others, and a write never empties the file first:
//! the new content is written over the old one and the rest is cut off afterwards (like `putFile` in electron/main.js).
//! ALL project files must be read and written through this module, off the UI thread.
use parking_lot::Mutex;
use std::{collections::HashMap, fs::{File, OpenOptions}, io::{self, Read, Write}, path::Path, sync::{Arc, LazyLock}};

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

/// Without the lock (only inside [`in_turn`]).
pub fn read_raw(p: &Path) -> io::Result<Vec<u8>> { let mut v = vec![]; File::open(p)?.read_to_end(&mut v)?; Ok(v) }
/// Without the lock (only inside [`in_turn`]). Never truncates before the new content is written.
pub fn write_raw(p: &Path, data: &[u8]) -> io::Result<()> {
    match OpenOptions::new().write(true).open(p) {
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
}
