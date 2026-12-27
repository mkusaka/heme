//! Translated from `std.sys.poll`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/poll.blood
/// The machine's readiness queue. See [[std.sys.Poll]].
pub struct Live;
impl Live {
    pub fn provide() -> Option<rt::service::Provided> {
        POLL.active()?;
        Some(POLL.provide(std::sync::Arc::new(Self)))
    }
}
impl Poll for Live {
    fn open(&self) -> Result<Poller, IoError> {
        { Ok(rt::sys::poller_of(rt::sys::poll_open_raw()?)) }
    }
    fn register(
        &self,
        p: &mut Poller,
        fd: i32,
        token: Token,
        interest: Interest,
    ) -> Result<(), IoError> {
        if p.fd < 0 {
            return Err(rt::sys::io(IoKind::Invalid, "test poller"));
        }
        rt::sys::system_register(p, fd, token, interest)
    }
    fn modify(
        &self,
        p: &mut Poller,
        fd: i32,
        token: Token,
        interest: Interest,
    ) -> Result<(), IoError> {
        if p.fd < 0 {
            return Err(rt::sys::io(IoKind::Invalid, "test poller"));
        }
        rt::sys::system_modify(p, fd, token, interest)
    }
    fn deregister(&self, p: &mut Poller, fd: i32) -> Result<(), IoError> {
        if p.fd < 0 {
            return Err(rt::sys::io(IoKind::Invalid, "test poller"));
        }
        rt::sys::system_deregister(p, fd)
    }
    /// A blocking wait inside a task scope also ends, early and like `EINTR` with whatever is
    /// ready (often nothing), once that scope or an enclosing one is cancelled, and in a scope
    /// already cancelled it blocks at most 20 ms: see [[system_wait_cancellable]].
    fn wait(
        &self,
        p: &mut Poller,
        out: &mut Vec<PollEvent>,
        timeout_ns: Option<u64>,
    ) -> Result<u64, IoError> {
        out.clear();
        p.timed_out_ns = None;
        if p.fd < 0 {
            return Err(rt::sys::io(IoKind::Invalid, "test poller"));
        }
        let blocks: bool = match timeout_ns {
            Some(ns) => ns != 0,
            None => true,
        };
        if blocks {
            let tok = rt::rt::enter_blocking(rt::rt::BlockKind::Syscall);
            let end_1__ = { rt::sys::system_wait_rescued(p, out, timeout_ns) };
            rt::rt::exit_blocking(tok);
            end_1__
        } else {
            rt::sys::system_wait(p, out, timeout_ns)
        }
    }
    fn close(&self, p: &mut Poller) -> Result<(), IoError> {
        if p.fd == rt::sys::MOCK_QUEUE {
            return Err(rt::sys::io(IoKind::Invalid, "test poller"));
        }
        if p.fd >= 0 {
            let raw: i32 = p.fd;
            let cell: u64 = p.wake_cell;
            p.fd = rt::sys::CLOSED_QUEUE;
            p.wake_cell = 0;
            rt::sys::poll_clear_wait_status(p);
            {
                p.darwin_regs.clear();
                rt::sys::wake_close_and_release(cell);
                rt::sys::system_close(raw)?;
            }
        };
        Ok(())
    }
    fn batch_capacity(&self) -> u64 {
        if cfg!(target_os = "linux") {
            rt::sys::LINUX_POLL_BATCH
        } else {
            rt::sys::POLL_BATCH
        }
    }
}

// std/sys/poll.blood
/// A new, empty queue.
pub fn open() -> Result<Poller, IoError> {
    match POLL.active() {
        Some(layer) => layer.open(),
        None => Live.open(),
    }
}
/// Asks for `interest` on descriptor `fd` (`some_fd.raw`), its events tagged `token`.
/// Registering a descriptor the queue already holds fails `Exists`. Callers holding a linear
/// `std.os.Fd`, `std.os.DirFd`, or `std.os.BorrowedFd` should prefer [[std.sys.Poll.register_fd]].
pub fn register(p: &mut Poller, fd: i32, token: Token, interest: Interest) -> Result<(), IoError> {
    match POLL.active() {
        Some(layer) => layer.register(p, fd, token, interest),
        None => Live.register(p, fd, token, interest),
    }
}
/// Stops watching `fd`. A descriptor that is not registered is not an error: the answer is the
/// same either way, and a caller closing an fd it may or may not have registered says it once.
/// Events a `wait` has already returned stay in its buffer, so skip a closed descriptor's.
pub fn deregister(p: &mut Poller, fd: i32) -> Result<(), IoError> {
    match POLL.active() {
        Some(layer) => layer.deregister(p, fd),
        None => Live.deregister(p, fd),
    }
}
/// Clears `out` at entry before validation (keeping its room), so `out` remains empty on error
/// or timeout. Waits until at least one registered descriptor is ready or `timeout_ns` passes
/// (`None` waits until one is), appends the ready events and answers how many. A signal that
/// ends the wait early reports none (under [[std.sys.Poll.Live]], setting
/// [[std.sys.Poller.was_interrupted]] until the next `wait` or `close`); call again.
pub fn wait(
    p: &mut Poller,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
) -> Result<u64, IoError> {
    match POLL.active() {
        Some(layer) => layer.wait(p, out, timeout_ns),
        None => Live.wait(p, out, timeout_ns),
    }
}
/// Closes the queue, releasing the kernel's descriptor, and leaves `p` spent: every later op
/// on it fails `Invalid` rather than reaching a descriptor the process has since reused. A
/// second close is a no-op, so a caller that unwinds twice does not fail on the way out.
/// Registered descriptors are not closed.
pub fn close(p: &mut Poller) -> Result<(), IoError> {
    match POLL.active() {
        Some(layer) => layer.close(p),
        None => Live.close(p),
    }
}
