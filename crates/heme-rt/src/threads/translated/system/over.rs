//! What heme-rt asks of its pool beside the scopes, over the translated one.
use crate::threads::translated::*;
use std::any::Any;
use std::cell::Cell as Local;
use std::sync::atomic::{AtomicUsize, Ordering, fence};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

pub fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
thread_local! {
    /// Whether forks go to the threads that may block (`OffPoolTasks`).
    static OFF_POOL: Local<bool> = const { Local::new(false) };
    static PARKER: Arc<Parker> = Arc::new(Parker { word: Atomic::<u32>::new(0) });
}
/// Where the forks of this thread go, until it is dropped.
pub struct OffPool(bool);
pub fn off_pool() -> OffPool {
    OffPool(OFF_POOL.replace(true))
}
pub fn on_pool() -> OffPool {
    OffPool(OFF_POOL.replace(false))
}
pub fn is_off_pool() -> bool {
    OFF_POOL.get()
}
pub fn enter_layer(off: bool) -> OffPool {
    OffPool(OFF_POOL.replace(off))
}
impl Drop for OffPool {
    fn drop(&mut self) {
        OFF_POOL.set(self.0);
    }
}

thread_local!(static PLACES: Local<u64> = const { Local::new(0) });
/// `scope(max_concurrency = n)`: for the next scope of this thread.
pub fn scope_places(n: u64) {
    PLACES.set(n);
}
pub fn take_places() -> u64 {
    PLACES.take()
}
#[derive(Debug)]
pub struct Parker {
    word: Atomic<u32>,
}
impl Parker {
    pub fn current() -> Arc<Parker> {
        PARKER.with(Arc::clone)
    }
    pub(crate) fn word(&self) -> &Atomic<u32> {
        &self.word
    }
    pub(crate) fn seen(&self) -> u32 {
        self.word.load(Ordering::SeqCst)
    }
    pub fn wake(&self) {
        self.word.fetch_add(1, Ordering::SeqCst);
        os::wake_all(&self.word);
    }
}
/// Threads that wait for something to change.
#[derive(Debug, Default)]
pub struct Waiters {
    count: AtomicUsize,
    list: Mutex<Vec<Arc<Parker>>>,
}

impl Waiters {
    pub const fn new() -> Waiters {
        Waiters {
            count: AtomicUsize::new(0),
            list: Mutex::new(Vec::new()),
        }
    }

    /// Adds a thread. What it waits for has to be looked at once more after this.
    pub fn add(&self, p: &Arc<Parker>) {
        let mut list = lock(&self.list);
        list.push(Arc::clone(p));
        // With the lock, or the count could be 0 while another thread is on the list.
        self.count.fetch_add(1, Ordering::SeqCst);
    }

    /// Returns whether the thread was still there.
    pub fn remove(&self, p: &Arc<Parker>) -> bool {
        let mut list = lock(&self.list);
        let Some(i) = list.iter().position(|q| Arc::ptr_eq(p, q)) else {
            return false;
        };
        list.remove(i);
        self.count.fetch_sub(1, Ordering::SeqCst);
        true
    }

    fn has(&self, p: &Arc<Parker>) -> bool {
        lock(&self.list).iter().any(|q| Arc::ptr_eq(p, q))
    }

    /// Wakes the thread that waits the longest. Call after the change.
    pub fn wake_one(&self) {
        std::sync::atomic::fence(Ordering::SeqCst);
        if self.count.load(Ordering::SeqCst) == 0 {
            return;
        }
        let mut list = lock(&self.list);
        if !list.is_empty() {
            let p = list.remove(0);
            self.count.fetch_sub(1, Ordering::SeqCst);
            // Under the lock, so that no wake arrives after `remove`.
            p.wake();
        }
    }

    /// Wakes every thread. Call after the change.
    pub fn wake_all(&self) {
        std::sync::atomic::fence(Ordering::SeqCst);
        if self.count.load(Ordering::SeqCst) == 0 {
            return;
        }
        let mut list = lock(&self.list);
        self.count.fetch_sub(list.len(), Ordering::SeqCst);
        for p in list.drain(..) {
            p.wake();
        }
    }
}
pub fn block_on(waiters: &Waiters, end: Option<Instant>, ready: impl Fn() -> bool) {
    let me = Parker::current();
    let seen = me.word.load(Ordering::SeqCst);
    waiters.add(&me);
    if !ready() {
        let left = end.map(|e| e.saturating_duration_since(Instant::now()).as_nanos() as u64);
        park_point(&me.word, seen, left, 0);
    }
    waiters.remove(&me);
}

pub fn width() -> u64 {
    start_limit();
    pool_width()
}
pub fn carrier_limit() -> u64 {
    start_limit();
    pool_carrier_limit()
}
pub fn yield_now() {
    pool_yield_now();
}
pub fn start_limit() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(os::read_limit);
}
