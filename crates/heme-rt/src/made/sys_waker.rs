//! Translated from `std.sys.Waker`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/poll.blood
#[cfg(test)]
impl Waker {
    /// Drops this [[std.sys.Waker]] handle; frees the shared wake cell when the last handle (and the
    /// owning [[std.sys.Poller]]) have been released. Under `BLOOD_RT_LOCKDEP=1` or `strict`, traps
    /// with `TRAP_DEADLOCK` if called while holding any tracked mutex.
    pub fn release(self) {
        rt::rt::lockdep_forbid_waker_under_lock(rt::rt::LOCKDEP_WAKER_RELEASE, 0);
        let Waker { cell } = self;
        rt::sys::wake_cell_dec(cell.into_addr());
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Waker {
    /// How many uncoalesced wake attempts `w`'s channel has issued, including retries
    /// after a failed kernel signal.
    pub fn signal_count(&self) -> u64 {
        rt::rt::atomic_load_at::<u64>(
            rt::sys::waker_ptr(self) + rt::sys::WAKE_OFF_SIGNALS,
            rt::sync::Ordering::Relaxed,
        )
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Waker {
    /// Wakes a thread blocked in `Poll.wait` on `w`'s queue. Thread-safe (`Shareable`), zero-alloc,
    /// 1-bit coalesced (repeated calls before `wait` drains emit at most one kernel signal), and a
    /// lock-free no-op after `Poll.close`. Under `BLOOD_RT_LOCKDEP=1` or `strict`, traps with
    /// `TRAP_DEADLOCK` if called while holding any tracked mutex.
    pub fn wake(&self) {
        rt::rt::lockdep_forbid_waker_under_lock(rt::rt::LOCKDEP_WAKER_WAKE, 0);
        rt::sys::wake_signal(rt::sys::waker_ptr(self));
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Waker {
    /// Whether the [[std.sys.Poller]] behind `w` has been closed.
    pub fn is_closed(&self) -> bool {
        (rt::rt::atomic_load_at::<u64>(
            rt::sys::waker_ptr(self) + rt::sys::WAKE_OFF_STATE,
            rt::sync::Ordering::Acquire,
        ) & rt::sys::WAKE_STATE_CLOSED)
            != 0
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Waker {
    /// Clones `w` by bumping its atomic reference count (release each clone with
    /// [[std.sys.Waker.release]]).
    pub fn share(&self) -> Waker {
        rt::sys::waker_make(rt::sys::wake_cell_inc(rt::sys::waker_ptr(self)))
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Waker {
    /// The [[std.sys.Token]] delivered by `Poll.wait` when `w` triggers.
    pub fn token(&self) -> Token {
        Token {
            raw: rt::sys::wake_cell_token(rt::sys::waker_ptr(self)),
        }
    }
}
