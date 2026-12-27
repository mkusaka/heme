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
        Some(POLL.provide_fixed(&(&Self as &dyn Poll)))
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
/// Replaces what `fd`'s events report and ask for. Fails `NotFound` when `fd` is not registered.
/// When [[std.sys.InterestFlag.Edge]] is set, modifying an existing registration rearms kept filters on Linux
/// and macOS even if the token is unchanged (matching `epoll_ctl(EPOLL_CTL_MOD)`).
pub fn modify(p: &mut Poller, fd: i32, token: Token, interest: Interest) -> Result<(), IoError> {
    match POLL.active() {
        Some(layer) => layer.modify(p, fd, token, interest),
        None => Live.modify(p, fd, token, interest),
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
/// Single-wait event-count threshold the active provider uses to judge whether `wait` may have
/// left more ready descriptors behind. Defaults to [[std.sys.POLL_BATCH]] (64);
/// [[std.sys.Poll.Live]] overrides this to `LINUX_POLL_BATCH` (512) on Linux.
/// [[std.sys.Poll.Test]] drains every ready registration without a cap and inherits the 64
/// default. Wrapper layers that forward `..` to an inner `Poll` and cap `wait` below the inner
/// provider's batch size must also override `batch_capacity`.
pub fn batch_capacity() -> u64 {
    match POLL.active() {
        Some(layer) => layer.batch_capacity(),
        None => Live.batch_capacity(),
    }
}

// std/sys/poll/test_layer.blood
/// A queue a test drives: the handle holds the registrations, the test says what is ready,
/// [[std.sys.Waker.wake]] sets an atomic coalesced pending bit, and no system call runs, so a wait
/// is deterministic on every machine and in every run.
#[cfg(test)]
pub struct Test;
#[cfg(test)]
impl Test {
    pub fn provide() -> rt::service::Provided {
        POLL.provide_fixed(&(&Self as &dyn Poll))
    }
}
#[cfg(test)]
impl Poll for Test {
    fn open(&self) -> Result<Poller, IoError> {
        Ok(rt::sys::test_poller())
    }
    fn register(
        &self,
        p: &mut Poller,
        fd: i32,
        token: Token,
        interest: Interest,
    ) -> Result<(), IoError> {
        rt::sys::poll_test_register(p, fd, token, interest)
    }
    fn modify(
        &self,
        p: &mut Poller,
        fd: i32,
        token: Token,
        interest: Interest,
    ) -> Result<(), IoError> {
        rt::sys::poll_test_modify(p, fd, token, interest)
    }
    fn deregister(&self, p: &mut Poller, fd: i32) -> Result<(), IoError> {
        rt::sys::poll_test_deregister(p, fd)
    }
    fn wait(
        &self,
        p: &mut Poller,
        out: &mut Vec<PollEvent>,
        timeout_ns: Option<u64>,
    ) -> Result<u64, IoError> {
        rt::sys::poll_test_wait(p, out, timeout_ns)
    }
    fn close(&self, p: &mut Poller) -> Result<(), IoError> {
        rt::sys::poll_test_close(p)
    }
}

// std/sys/poll.blood
/// Stops watching borrowed descriptor `fd` on `p` (no-op if not registered). Delegates to
/// [[std.sys.Poll.deregister]] with the same validation (`EBADF` on negative descriptors under
/// `Poll.Live`).
#[cfg(test)]
pub fn deregister_fd(p: &mut Poller, fd: BorrowedFd) -> Result<(), IoError> {
    rt::sys::poll::deregister(p, fd.raw_fd())
}

// std/sys/poll.blood
/// Replaces `token` and `interest` for borrowed descriptor `fd` on `p`. Delegates to
/// [[std.sys.Poll.modify]] with the same validation (`EBADF` on negative descriptors under
/// `Poll.Live` and `Poll.Test`).
#[cfg(test)]
pub fn modify_fd(
    p: &mut Poller,
    fd: BorrowedFd,
    token: Token,
    interest: Interest,
) -> Result<(), IoError> {
    rt::sys::poll::modify(p, fd.raw_fd(), token, interest)
}

// std/sys/poll.blood
/// Registers borrowed descriptor `fd` on `p` for `interest` tagged with `token`, without
/// dismantling the caller's linear [[std.os.Fd]] via `into_raw` / `from_raw`. Delegates to
/// [[std.sys.Poll.register]] (so [[std.sys.Poll.Live]], [[std.sys.Poll.Test]],
/// and custom `Poll` layers inherit it unchanged, and `Poll.Live` and `Poll.Test` reject
/// negative descriptors with `EBADF`).
#[cfg(test)]
pub fn register_fd(
    p: &mut Poller,
    fd: BorrowedFd,
    token: Token,
    interest: Interest,
) -> Result<(), IoError> {
    rt::sys::poll::register(p, fd.raw_fd(), token, interest)
}

// std/sys/timer_heap.blood
/// [[std.sys.Poll]]'s `wait` bounded by `timers`. With no timer armed it is exactly
/// `Poll.wait(p, out, timeout_ns)` and reads no clock. Otherwise it reads [[std.sys.Clock]]
/// (nanoseconds) once, asks the queue to wait at most `min(timeout_ns, earliest - now)` (`None`
/// means no caller bound; a past deadline asks for `0`), reads the clock again after the wait,
/// and appends one event per timer due by that second reading, after the descriptor events, in
/// firing order: tagged [[std.sys.timer_token]], every readiness bit clear, the deadline removed
/// and the slot marked fired. Answers how many events `out` holds.
///
/// Handling the descriptor events first can cancel, re-arm or free a slot whose timer event is
/// already queued later in the same `out`, so dispatch a timer event only when
/// [[std.sys.TimerHeap.take_fired]] answers true for its slot; any `set` on the slot clears the mark.
/// The mark names the slot, not one firing, so finish a batch before the next `wait_timers`.
///
/// The bound is a request, not a guarantee: `epoll_wait` (the `epoll_pwait2` fallback) and
/// `WSAPoll` round up to whole milliseconds and the scheduler can run late, so a timer fires on
/// the first wait that ends at or after its deadline. A wait that ends just short of one reports
/// what it saw; call again. Under [[std.sys.Poll.Test]] with a stepped clock, or `std.sim.NetEnv`
/// (whose `SimPoll` advances the virtual clock through the wait), a run fires the same timers in
/// the same order every time.
#[cfg(test)]
pub fn wait_timers(
    p: &mut Poller,
    timers: &mut TimerHeap,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
) -> Result<u64, IoError> {
    let bound: Option<u64> = match timers.next() {
        None => timeout_ns,
        Some(due) => {
            let now: u64 = rt::sys::clock::now();
            let left: u64 = if due > now { due - now } else { 0 };
            match timeout_ns {
                Some(ns) => Some(if ns < left { ns } else { left }),
                None => Some(left),
            }
        }
    };
    let _ = rt::sys::poll::wait(p, out, bound)?;
    if timers.len() > 0 {
        let now: u64 = rt::sys::clock::now();
        while let Some(slot) = timers.pop_fired(now) {
            out.push(PollEvent {
                token: rt::sys::timer_token(slot),
                readable: false,
                writable: false,
                hangup: false,
                error: false,
            });
        }
    }
    Ok(out.len() as u64)
}
