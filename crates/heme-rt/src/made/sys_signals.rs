//! Translated from `std.sys.signals`.
pub use crate::made::sys_signals_test_control as test_control;
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/signals.blood
/// The machine's signal watcher: `kqueue`'s `EVFILT_SIGNAL` on Darwin, `signalfd` on Linux,
/// and `ENOSYS` on any other host. `needs { std.sys.Process }` is the capability its
/// process-global signal calls carry while the granular `Cap` set has no `Signals` variant.
/// See [[std.sys.Signals]].
pub struct Live;
impl Live {
    pub fn provide() -> Option<rt::service::Provided> {
        SIGNALS.active()?;
        Some(SIGNALS.provide_fixed(&(&Self as &dyn Signals)))
    }
}
impl Signals for Live {
    fn open(&self, signals: &Vec<Signal>) -> Result<SignalWatcher, IoError> {
        if cfg!(target_os = "linux") {
            rt::sys::linux_open(signals)
        } else if cfg!(target_os = "macos") {
            rt::sys::darwin_open(signals)
        } else {
            Err(rt::sys::io_of(libc::ENOSYS, ""))
        }
    }
    fn poll_fd(&self, w: &SignalWatcher) -> Option<BorrowedFd> {
        if w.mock_id == 0 {
            rt::os::borrow_fd_opt(w.fd)
        } else {
            None
        }
    }
    fn try_recv(&self, w: &SignalWatcher) -> Result<Option<Signal>, IoError> {
        if w.mock_id != 0 {
            return Err(rt::sys::io(IoKind::Invalid, "signal watcher"));
        }
        let raw: i32 = match w.fd {
            Some(f) => f.raw,
            None => return Err(rt::sys::io(IoKind::Invalid, "signal watcher")),
        };
        if cfg!(target_os = "linux") {
            rt::sys::linux_try_recv(raw)
        } else if cfg!(target_os = "macos") {
            rt::sys::darwin_try_recv(raw)
        } else {
            Err(rt::sys::io_of(libc::ENOSYS, ""))
        }
    }
    fn wait(&self, w: &SignalWatcher, timeout_ns: Option<u64>) -> Result<Option<Signal>, IoError> {
        if w.mock_id != 0 {
            return Err(rt::sys::io(IoKind::Invalid, "signal watcher"));
        }
        let raw: i32 = match w.fd {
            Some(f) => f.raw,
            None => return Err(rt::sys::io(IoKind::Invalid, "signal watcher")),
        };
        if cfg!(target_os = "linux") {
            rt::sys::signal_linux_wait(raw, timeout_ns)
        } else if cfg!(target_os = "macos") {
            rt::sys::signal_darwin_wait(raw, timeout_ns)
        } else {
            Err(rt::sys::io_of(libc::ENOSYS, ""))
        }
    }
    fn close(&self, w: SignalWatcher) -> Result<(), IoError> {
        match w {
            SignalWatcher {
                fd,
                mask,
                mock_id,
                owner_tid,
                win_cursor,
            } => {
                if mock_id != 0 {
                    match fd {
                        Some(f) => {
                            let _ = rt::os::into_raw(f);
                        }
                        None => {}
                    }
                    return Err(rt::sys::io(IoKind::Invalid, "signal watcher"));
                }
                if cfg!(target_os = "linux") {
                    rt::sys::linux_close(fd, mask, owner_tid);
                    Ok(())
                } else if cfg!(target_os = "macos") {
                    rt::sys::darwin_close(fd, mask);
                    Ok(())
                } else {
                    match fd {
                        Some(f) => {
                            let _ = rt::os::into_raw(f);
                        }
                        None => {}
                    }
                    Err(rt::sys::io_of(libc::ENOSYS, ""))
                }
            }
        }
    }
}

// std/sys/signals/test_layer.blood
/// A `std.sys.Signals` answered from memory: a test raises signals with `std.sys.Signals.Test.inject`
/// while code under test sees only `std.sys.Signals`. `poll_fd` answers `None` because a test
/// watcher owns no kernel descriptor (so `serve_on_signals` works cleanly over `Poll.Live` +
/// `Signals.Test` without `EBADF`). Nothing blocks, so `wait` answers the oldest pending signal or
/// `None` at once, with first-raised-first-read delivery and one pending delivery per signal (a
/// second raise before reading coalesces). Provide `std.sys.Signals.Test` alone — each `provide`
/// creates fresh state shared by `std.sys.Signals` and `std.sys.Signals.TestControl`. Close OS
/// watchers with `std.sys.Signals.Live` (`Signals.Test` holds no `Process` capability and fails `Invalid`
/// on a mislayered OS watcher).
pub struct Test {
    state: std::sync::Arc<rt::sync::Mutex<SignalsTestState>>,
}
impl Test {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(rt::sys::signals_test_empty()));
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = SIGNALS.provide(layer.clone());
        let guard_1 = TEST_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
impl Signals for Test {
    fn open(&self, signals: &Vec<Signal>) -> Result<SignalWatcher, IoError> {
        Ok(rt::sys::signals_test_open(&self.state, signals))
    }
    fn poll_fd(&self, w: &SignalWatcher) -> Option<BorrowedFd> {
        let _ = w;
        None
    }
    fn try_recv(&self, w: &SignalWatcher) -> Result<Option<Signal>, IoError> {
        if w.mock_id == 0 || matches!(w.fd, Some(..)) || w.win_cursor != 0 {
            return Err(rt::sys::io(IoKind::Invalid, "signal watcher"));
        }
        rt::sys::signals_test_try_recv(&self.state, w.mock_id)
    }
    fn wait(&self, w: &SignalWatcher, timeout_ns: Option<u64>) -> Result<Option<Signal>, IoError> {
        let _ = timeout_ns;
        if w.mock_id == 0 || matches!(w.fd, Some(..)) || w.win_cursor != 0 {
            return Err(rt::sys::io(IoKind::Invalid, "signal watcher"));
        }
        rt::sys::signals_test_try_recv(&self.state, w.mock_id)
    }
    fn close(&self, w: SignalWatcher) -> Result<(), IoError> {
        let (id, had_os_fd): (u64, bool) = rt::sys::consume_mock_signal_watcher(w);
        if id == 0 || had_os_fd {
            return Err(rt::sys::io(IoKind::Invalid, "signal watcher"));
        }
        rt::sys::signals_test_close(&self.state, id)
    }
}
impl TestControl for Test {
    fn inject(&self, sig: Signal) {
        rt::sys::signals_test_inject(&self.state, sig);
    }
    fn open_count(&self) -> u64 {
        rt::sys::signals_test_open_count(&self.state)
    }
    fn is_watching(&self, sig: Signal) -> bool {
        rt::sys::signals_test_is_watching(&self.state, sig)
    }
}

// std/sys/signals.blood
/// Watches `signals` and answers the handle that reads them. The named signals no longer run
/// their default action (the process no longer dies on a watched `SIGINT`), and `close`
/// restores dispositions and the closing thread's mask once the last watcher for each signal
/// closes (deferring earlier closing Linux threads until they next enter `Signals` or spawn).
pub fn open(signals: &Vec<Signal>) -> Result<SignalWatcher, IoError> {
    match SIGNALS.active() {
        Some(layer) => layer.open(signals),
        None => Live.open(signals),
    }
}
/// Non-owning tracked borrow of the watcher's pollable descriptor (tied to `w` via
/// `from { w }`), or `None` when the watcher owns no kernel descriptor (a tape's watcher).
pub fn poll_fd(w: &SignalWatcher) -> Option<BorrowedFd> {
    match SIGNALS.active() {
        Some(layer) => layer.poll_fd(w),
        None => Live.poll_fd(w),
    }
}
/// One signal that already arrived, or `None` when none is pending. Never blocks.
pub fn try_recv(w: &SignalWatcher) -> Result<Option<Signal>, IoError> {
    match SIGNALS.active() {
        Some(layer) => layer.try_recv(w),
        None => Live.try_recv(w),
    }
}
/// Suspends until one watched signal arrives or `timeout_ns` passes (`None` waits until one
/// does), and answers it, or `None` when the timeout passed or a signal ended the wait early.
pub fn wait(w: &SignalWatcher, timeout_ns: Option<u64>) -> Result<Option<Signal>, IoError> {
    match SIGNALS.active() {
        Some(layer) => layer.wait(w, timeout_ns),
        None => Live.wait(w, timeout_ns),
    }
}
/// Spends the handle: closes the kernel descriptor and restores dispositions/masks on the
/// process-wide `1 -> 0` watcher refcount transition (on Linux, earlier closes defer their
/// per-thread unblock until the next `Signals.open`, `Signals.close`, or
/// [[std.sys.WatchedSpawn.hold]] on that thread once the count reaches zero). A watcher from
/// another layer fails `Invalid`.
pub fn close(w: SignalWatcher) -> Result<(), IoError> {
    match SIGNALS.active() {
        Some(layer) => layer.close(w),
        None => Live.close(w),
    }
}

// std/sys/signals/test_layer.blood
/// Internal control service for `std.sys.Signals.Test` (no duplicate `std.sys.Signals` ops).
/// Call `std.sys.Signals.Test.{inject, open_count, is_watching}` rather than its ops directly;
/// list `std.sys.Signals.TestControl` in `needs { ... }` on helpers that drive test signals.
pub trait TestControl: Send + Sync {
    /// Raises `sig` for every open watcher that watches it. A raise while the signal is already
    /// pending is coalesced, as a blocked signal is: the mask bit stays set and the queue keeps
    /// one delivery.
    fn inject(&self, sig: Signal) {
        rt::service::undefined("std.sys.Signals.TestControl.inject")
    }
    /// How many watchers are still open.
    fn open_count(&self) -> u64 {
        rt::service::undefined("std.sys.Signals.TestControl.open_count")
    }
    /// Whether any open watcher watches `sig`.
    fn is_watching(&self, sig: Signal) -> bool {
        rt::service::undefined("std.sys.Signals.TestControl.is_watching")
    }
}
pub static TEST_CONTROL: rt::service::Service<dyn TestControl> = rt::service::Service::new();
