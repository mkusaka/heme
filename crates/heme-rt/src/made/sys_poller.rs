//! Translated from `std.sys.Poller`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/poll.blood
#[cfg(test)]
impl Poller {
    /// Lazily attaches a cross-thread wake channel to `p` (`eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC)`
    /// on Linux, `EVFILT_USER` on Darwin, atomic bit on [[std.sys.Poll.Test]])
    /// delivering `token` from `Poll.wait`, and returns an owned [[std.sys.Waker]].
    ///
    /// Calling again with the same `token` shares the existing wake channel without allocating another
    /// descriptor; calling with a different `token` fails `Exists`; calling on a closed queue fails
    /// `Invalid`.
    pub fn waker(&mut self, token: Token) -> Result<Waker, IoError> {
        if self.fd == rt::sys::CLOSED_QUEUE {
            return Err(rt::sys::io(IoKind::Invalid, "closed poller"));
        }
        if self.wake_cell != 0 {
            if !rt::sys::wake_bind(self, token) {
                return Err(rt::sys::io(
                    IoKind::Exists,
                    "waker already attached with another token",
                ));
            }
            Ok(rt::sys::waker_make(rt::sys::wake_cell_inc(self.wake_cell)))
        } else {
            Ok(rt::sys::waker_make(rt::sys::wake_attach(self, token)?))
        }
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Poller {
    /// Whether `p` is an open, host-backed readiness queue (an `epoll` or `kqueue` descriptor, or a
    /// live Windows `WSAPoll` queue) opened by [[std.sys.Poll.Live]]. Returns `false` for
    /// [[std.sys.Poll.Test]] / [[std.sys.test_poller]] handles and for any queue after
    /// [[std.sys.Poll.close]].
    pub fn is_system(&self) -> bool {
        self.fd >= 0
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Poller {
    /// Whether the last [[std.sys.Poll.wait]] on `p` returned early because a signal interrupted the
    /// kernel wait (`EINTR` / `WSAEINTR`). Starts `false` and is cleared to `false` at the start of
    /// every `wait` and on `close` under [[std.sys.Poll.Live]] and [[std.sys.Poll.Test]].
    pub fn was_interrupted(&self) -> bool {
        self.interrupted
    }
}
