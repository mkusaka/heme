//! Blood's `std.sync` and `std.tasks` on top of Rust's.
use std::collections::VecDeque;
use std::sync::{Condvar, MutexGuard, PoisonError, TryLockError};
use std::time::Duration;

#[derive(Debug, Default)]
pub struct Mutex<T>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    pub fn new(value: T) -> Mutex<T> {
        Mutex(std::sync::Mutex::new(value))
    }
    pub fn with<R>(&self, body: impl FnOnce(&mut T) -> R) -> R {
        body(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
    /// Runs `body` unless another thread has the lock.
    pub fn try_with<R>(&self, body: impl FnOnce(&mut T) -> R) -> Option<R> {
        match self.0.try_lock() {
            Ok(mut value) => Some(body(&mut value)),
            Err(TryLockError::Poisoned(e)) => Some(body(&mut e.into_inner())),
            Err(TryLockError::WouldBlock) => None,
        }
    }
    pub fn into_inner(self) -> T {
        self.0.into_inner().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelClosed;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TryRecvError {
    Empty,
    Closed,
}

/// A queue whose receivers wait until an item comes or the queue is closed.
#[derive(Debug)]
pub struct Channel<T> {
    state: std::sync::Mutex<(VecDeque<T>, bool)>,
    ready: Condvar,
}

impl<T> Channel<T> {
    pub fn unbounded() -> Channel<T> {
        Channel {
            state: std::sync::Mutex::new((VecDeque::new(), false)),
            ready: Condvar::new(),
        }
    }
    fn lock(&self) -> MutexGuard<'_, (VecDeque<T>, bool)> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Queues `item`. Returns false and drops it once the queue is closed.
    pub fn send(&self, item: T) -> bool {
        let mut st = self.lock();
        if st.1 {
            return false;
        }
        st.0.push_back(item);
        drop(st);
        self.ready.notify_one();
        true
    }
    pub fn try_recv(&self) -> Result<T, TryRecvError> {
        let mut st = self.lock();
        match st.0.pop_front() {
            Some(item) => Ok(item),
            None if st.1 => Err(TryRecvError::Closed),
            None => Err(TryRecvError::Empty),
        }
    }
    pub fn recv(&self) -> Result<T, ChannelClosed> {
        let mut st = self.lock();
        loop {
            if let Some(item) = st.0.pop_front() {
                return Ok(item);
            }
            if st.1 {
                return Err(ChannelClosed);
            }
            st = self.ready.wait(st).unwrap_or_else(PoisonError::into_inner);
        }
    }
    pub fn close(&self) {
        self.lock().1 = true;
        self.ready.notify_all();
    }
}

/// A flag that is set once and wakes everybody who waits for it.
#[derive(Debug, Default)]
pub struct WaitFlag {
    set: std::sync::Mutex<bool>,
    ready: Condvar,
}

impl WaitFlag {
    pub fn new() -> WaitFlag {
        WaitFlag::default()
    }
    pub fn notify_all(&self) {
        *self.set.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.ready.notify_all();
    }
    /// Sets the flag when the returned value goes, also in a panic.
    pub fn on_drop(&self) -> impl Drop + '_ {
        struct Notify<'a>(&'a WaitFlag);
        impl Drop for Notify<'_> {
            fn drop(&mut self) {
                self.0.notify_all();
            }
        }
        Notify(self)
    }
    pub fn is_set(&self) -> bool {
        *self.set.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Waits for the flag, `timeout_ns` at most. Returns whether it is set.
    pub fn wait_timeout(&self, timeout_ns: usize) -> bool {
        let set = self.set.lock().unwrap_or_else(PoisonError::into_inner);
        let timeout = Duration::from_nanos(timeout_ns as u64);
        let waited = self.ready.wait_timeout_while(set, timeout, |set| !*set);
        *waited.unwrap_or_else(PoisonError::into_inner).0
    }
}

/// Runs `run_one(0..workers)`, each on its own thread except the first, and returns the results in
/// order.
pub fn run_workers<T: Send>(workers: usize, run_one: impl Fn(usize) -> T + Sync) -> Vec<T> {
    if workers <= 1 {
        return (0..workers).map(run_one).collect();
    }
    let run = &run_one;
    std::thread::scope(|s| {
        let spawned: Vec<_> = (1..workers).map(|i| s.spawn(move || run(i))).collect();
        let mut out = vec![run(0)];
        out.extend(spawned.into_iter().map(joined));
        out
    })
}

/// The threads worth starting at once.
pub fn task_width() -> usize {
    crate::os::cpu_count()
}
/// The result of a thread, or its panic.
pub fn joined<T>(t: std::thread::ScopedJoinHandle<'_, T>) -> T {
    t.join().unwrap_or_else(|p| std::panic::resume_unwind(p))
}
