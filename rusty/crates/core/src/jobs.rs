//! Background work. The UI thread never waits: it starts jobs and picks up their results at the start of a frame.
use std::{sync::{mpsc, Arc}, thread};

/// Wakes the UI (requests a repaint) from any thread.
#[derive(Clone)]
pub struct Waker(Arc<dyn Fn() + Send + Sync>);
impl Waker {
    pub fn new(f: impl Fn() + Send + Sync + 'static) -> Self { Waker(Arc::new(f)) }
    pub fn none() -> Self { Waker(Arc::new(|| {})) }
    pub fn wake(&self) { (self.0)() }
}
impl std::fmt::Debug for Waker { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Waker") } }

/// A mailbox for results of type `T`: `spawn` runs a closure on its own thread, `poll` returns what has arrived.
pub struct Jobs<T> { tx: mpsc::Sender<T>, rx: mpsc::Receiver<T>, waker: Waker }
#[derive(Debug)]
pub struct Sender<T> { tx: mpsc::Sender<T>, waker: Waker }
impl<T> Clone for Sender<T> { fn clone(&self) -> Self { Sender { tx: self.tx.clone(), waker: self.waker.clone() } } }
impl<T> Sender<T> { /// false when the receiver is gone
    pub fn send(&self, v: T) -> bool { let ok = self.tx.send(v).is_ok(); self.waker.wake(); ok } }
impl<T: Send + 'static> Jobs<T> {
    pub fn new(waker: Waker) -> Self { let (tx, rx) = mpsc::channel(); Jobs { tx, rx, waker } }
    pub fn sender(&self) -> Sender<T> { Sender { tx: self.tx.clone(), waker: self.waker.clone() } }
    /// One result from one thread.
    pub fn spawn(&self, f: impl FnOnce() -> T + Send + 'static) { let s = self.sender(); thread::spawn(move || { s.send(f()); }); }
    /// Several results / progress from one thread.
    pub fn spawn_with(&self, f: impl FnOnce(Sender<T>) + Send + 'static) { let s = self.sender(); thread::spawn(move || f(s)); }
    pub fn poll(&self) -> Vec<T> { self.rx.try_iter().collect() }
    pub fn waker(&self) -> &Waker { &self.waker }
}
