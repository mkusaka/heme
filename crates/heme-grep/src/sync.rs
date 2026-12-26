//! Blood's `std.sync` and `std.tasks` on top of Rust's.
use std::collections::VecDeque;
use std::sync::{Condvar, MutexGuard, PoisonError};

pub use std::sync::atomic::Ordering;

#[derive(Debug, Default)]
pub struct Mutex<T>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    pub fn new(value: T) -> Mutex<T> {
        Mutex(std::sync::Mutex::new(value))
    }
    fn lock(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn with<R>(&self, body: impl FnOnce(&mut T) -> R) -> R {
        body(&mut self.lock())
    }
    pub fn into_inner(self) -> T {
        self.0.into_inner().unwrap_or_else(PoisonError::into_inner)
    }
    /// The standard mutex, for `heme-walk`.
    pub fn std(&self) -> &std::sync::Mutex<T> {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendError<T> {
    Full { item: T },
    Closed { item: T },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelClosed;

/// An unbounded queue whose receivers wait until an item comes or the queue is closed.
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
    pub fn send(&self, item: T) -> Result<(), SendError<T>> {
        let mut st = self.lock();
        if st.1 {
            return Err(SendError::Closed { item });
        }
        st.0.push_back(item);
        drop(st);
        self.ready.notify_one();
        Ok(())
    }
    pub fn try_send(&self, item: T) -> Result<(), SendError<T>> {
        self.send(item)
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
            #[cfg(test)]
            {
                crate::tasks::turns::while_waiting(|| drop(self.ready.wait(st)));
                st = self.lock();
            }
            #[cfg(not(test))]
            {
                st = self.ready.wait(st).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }
    pub fn close(&self) {
        self.lock().1 = true;
        self.ready.notify_all();
    }
    pub fn into_vec(self) -> Vec<T> {
        let st = self.state.into_inner();
        st.unwrap_or_else(PoisonError::into_inner).0.into()
    }
}

/// Stores `new` if the value is `current`. Returns the value from before and whether it was stored.
pub fn cas(
    a: &std::sync::atomic::AtomicUsize,
    current: usize,
    new: usize,
    ok: Ordering,
    fail: Ordering,
) -> (usize, bool) {
    match a.compare_exchange(current, new, ok, fail) {
        Ok(v) => (v, true),
        Err(v) => (v, false),
    }
}
