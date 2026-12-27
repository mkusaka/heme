//! Translated from `std/rt/term_exit/host.blood`.
use super::*;

/// POSIX `ENOTTY` (25 on Linux and Darwin).
pub const TH_ENOTTY: i32 = 25;

/// POSIX `ENODEV` (19 on Linux and Darwin).
pub const TH_ENODEV: i32 = 19;

/// POSIX `EOPNOTSUPP` (95 on Linux, 102 on Darwin — distinct from Darwin `ENOTSUP` 45).
pub const TH_EOPNOTSUPP: i32 = if linux() { 95 } else { 102 };

/// POSIX `TCIFLUSH` (`tcflush` input queue selector: 0 on Linux, 1 on Darwin).
pub const TH_TCIFLUSH: i32 = if linux() { 0 } else { 1 };

/// POSIX `SA_RESTART` (`0x10000000` on Linux, `0x0002` on Darwin).
pub const TH_SA_RESTART: i32 = if linux() { 0x1000_0000 } else { 0x0002 };

/// POSIX `POLLNVAL` (`0x0020` on Linux and Darwin).
pub const TH_POLLNVAL: i16 = 32;

pub const TH_F_GETFD: i32 = 1;

pub const TH_SIGPIPE_BIT: u64 = 1u64 << 12u64;

pub const TH_INT32_MAX: i64 = 0x7fff_ffff;

pub const TH_INT64_MAX_U64: u64 = 0x7fff_ffff_ffff_ffff;

pub const TH_NS_PER_SEC: i64 = 1_000_000_000;

pub const TH_NS_PER_MS: i64 = 1_000_000;

pub const TH_KEVENT_MAX: i32 = 5;

/// Wait bitmask bits (matching `term.WAIT_*` in `pkg/terminal/wake.blood`).
pub const TH_BIT_INPUT: i32 = 1;

pub const TH_BIT_RESIZE: i32 = 2;

pub const TH_BIT_WAKE: i32 = 4;

pub const TH_BIT_EXTRA: i32 = 8;

pub const TH_BIT_RESUMED: i32 = 16;

/// Owner-only state fields (cache line 0) in the 4,096-byte `ROOT_TERM_STATE` mapping.
/// Descriptor words store `fd + 1` (`0` = `-1` / closed).
pub const TH_OFF_WAKE_R: u64 = 0;

pub const TH_OFF_WINCH_SET: u64 = 4;

pub const TH_OFF_USER_WAKE_R: u64 = 8;

pub const TH_OFF_KQ: u64 = 12;

pub const TH_OFF_KQ_REFUSED: u64 = 16;

pub const TH_OFF_WATCHED: u64 = 20;

pub const TH_OFF_WAKE_WATCHED: u64 = 24;

pub const TH_OFF_USER_WATCHED: u64 = 28;

pub const TH_OFF_EXTRA_WATCHED: u64 = 32;

/// Hot atomic coordination fields (cache line 1), separated from owner-only descriptors.
pub const TH_OFF_WAKE_W: u64 = 64;

pub const TH_OFF_WINCH_IN_FLIGHT: u64 = 68;

pub const TH_OFF_USER_WAKE_W: u64 = 72;

pub const TH_OFF_USER_WAKE_IN_FLIGHT: u64 = 76;

pub const TH_OFF_USER_WAKE_PENDING: u64 = 80;

pub const TH_OFF_USER_WAKE_GEN: u64 = 88;

pub const TH_OFF_USER_WAKE_NEXT_GEN: u64 = 96;

/// Cooperative lifecycle state word (`0` = closed, `1` = open, `2` = closing, `3` = busy).
/// Zero-initialized `mmap` memory starts closed. Never touched by `th_wake`, keeping
/// `blood_term_wake` lock-free and async-signal-safe. `TH_WAKE_BUSY` is held only inside the
/// three loop-free, `@cold`, `unit_name_is_step_uncounted` commit helpers so a
/// `@budget(max_steps)` or `@export` trap can never strand the state machine.
pub const TH_OFF_USER_WAKE_STATE: u64 = 104;

/// Encoded (`fd + 1`, `0` = none) write fd stashed while `TH_OFF_USER_WAKE_STATE == TH_WAKE_CLOSING`
/// so any concurrent or subsequent caller can cooperatively drain `IN_FLIGHT` and close it.
pub const TH_OFF_USER_WAKE_CLOSE_W: u64 = 108;

/// Lifecycle state word (`CLOSED -> BUSY -> OPEN -> CLOSING -> CLOSED`) for the
/// `SIGWINCH` resize-watch wake pipe (non-waiting single-owner bail-out; callers do not
/// cooperatively drain/finish `BUSY`/`CLOSING`, and unlike `TH_OFF_USER_WAKE_STATE`,
/// `th_watch_size`/`th_unwatch_size` are not `unit_name_is_step_uncounted`). Zero-initialized
/// `mmap` memory starts closed. Never touched by async-signal-safe `th_on_winch`, which
/// reads `ROOT_TERM_STATE`, increments/decrements `TH_OFF_WINCH_IN_FLIGHT` (`SeqCst`), and loads
/// `TH_OFF_WAKE_W` (`SeqCst`).
pub const TH_OFF_WAKE_STATE: u64 = 112;

pub const TH_WAKE_CLOSED: u32 = 0;

pub const TH_WAKE_OPEN: u32 = 1;

pub const TH_WAKE_CLOSING: u32 = 2;

pub const TH_WAKE_BUSY: u32 = 3;

/// Return-only sentinel from [[std.rt.term_wake_close_finish]] meaning this caller claimed the pipe.
pub const TH_WAKE_FINISHED: u32 = 4;

/// Saved `struct sigaction` for `SIGWINCH` (16 bytes on Darwin, 152 bytes on Linux glibc).
pub const TH_OFF_WINCH_BEFORE: u64 = 128;

pub const TH_WINCH_BEFORE_CAP: u64 = 152;

/// Lazily published pointer to the 20,480-byte `TermExitState` mapping (`std/rt/term_exit/`).
pub const TH_OFF_EXIT_STATE: u64 = 512;

pub const TH_STATE_BYTES: u64 = 4096;

/// Transparent `int *` wrapper returned by `__errno_location` / `__error`, avoiding any call into
/// generic `std.ffi.Ptr.raw` from async-signal-safe code.
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct ThErrnoPtr {
    pub addr: u64,
}

/// One-byte stack buffer passed by pointer to async-signal-safe `write(2)`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct ThByte {
    pub value: u8,
}

/// POSIX bridge to the four raw-entry and owned-descriptor I/O helpers in `std/rt/term_exit/`.
/// Supplied by `pkg/terminal` (`TermExitBridgeLive`, backed by `std.os.term_exit_*`).
pub trait TermExitBridge: Send + Sync {
    /// Enters raw mode and registers abnormal-exit cleanup; returns `0` or positive `errno`.
    fn enter_raw(&self, input: i32, output: i32) -> i32 {
        rt::service::undefined("std.os.TermExitBridge.enter_raw")
    }
    /// Bounded abnormal-exit rollback on failed entry.
    fn abort_enter(&self) -> i32 {
        rt::service::undefined("std.os.TermExitBridge.abort_enter")
    }
    /// Handles an owned-descriptor write; returns `(rc, handled)` where `handled != 0` when handled.
    fn write_owned_once(&self, fd: i32, buf: &[u8]) -> (i64, i32) {
        rt::service::undefined("std.os.TermExitBridge.write_owned_once")
    }
    /// Handles an owned-descriptor read; returns `(rc, handled)` where `handled != 0` when handled.
    fn read_owned_once(&self, fd: i32, buf: &mut [u8]) -> (i64, i32) {
        rt::service::undefined("std.os.TermExitBridge.read_owned_once")
    }
}
pub static TERM_EXIT_BRIDGE: rt::service::Service<dyn TermExitBridge> = rt::service::Service::new();
pub mod term_exit_bridge {
    use super::*;
    /// Enters raw mode and registers abnormal-exit cleanup; returns `0` or positive `errno`.
    pub fn enter_raw(input: i32, output: i32) -> i32 {
        match TERM_EXIT_BRIDGE.active() {
            Some(layer) => layer.enter_raw(input, output),
            None => TERM_EXIT_BRIDGE
                .required("std.os.TermExitBridge")
                .enter_raw(input, output),
        }
    }
    /// Bounded abnormal-exit rollback on failed entry.
    pub fn abort_enter() -> i32 {
        match TERM_EXIT_BRIDGE.active() {
            Some(layer) => layer.abort_enter(),
            None => TERM_EXIT_BRIDGE
                .required("std.os.TermExitBridge")
                .abort_enter(),
        }
    }
    /// Handles an owned-descriptor write; returns `(rc, handled)` where `handled != 0` when handled.
    pub fn write_owned_once(fd: i32, buf: &[u8]) -> (i64, i32) {
        match TERM_EXIT_BRIDGE.active() {
            Some(layer) => layer.write_owned_once(fd, buf),
            None => TERM_EXIT_BRIDGE
                .required("std.os.TermExitBridge")
                .write_owned_once(fd, buf),
        }
    }
    /// Handles an owned-descriptor read; returns `(rc, handled)` where `handled != 0` when handled.
    pub fn read_owned_once(fd: i32, buf: &mut [u8]) -> (i64, i32) {
        match TERM_EXIT_BRIDGE.active() {
            Some(layer) => layer.read_owned_once(fd, buf),
            None => TERM_EXIT_BRIDGE
                .required("std.os.TermExitBridge")
                .read_owned_once(fd, buf),
        }
    }
}

/// POSIX bridge to the four wait/resume query helpers in `std/rt/term_exit/`.
/// Separated from [[std.os.TermExitBridge]] so `WakeChannel` supplies only wait/resume queries
/// without raw-entry or owned-I/O authority and with zero stub methods.
pub trait TermWaitBridge: Send + Sync {
    /// Consumes the pending `SIGCONT` resumed flag (`1` if set, `0` otherwise).
    fn take_resumed(&self) -> i32 {
        rt::service::undefined("std.os.TermWaitBridge.take_resumed")
    }
    /// Returns the sticky positive `errno` recorded for an owned output descriptor, or `0`.
    fn resume_err_for(&self, fd: i32) -> i32 {
        rt::service::undefined("std.os.TermWaitBridge.resume_err_for")
    }
    /// Returns the sticky positive `errno` affecting `fd` or `extra_fd`, or `0`.
    fn resume_err_for_wait(&self, fd: i32, extra_fd: i32) -> i32 {
        rt::service::undefined("std.os.TermWaitBridge.resume_err_for_wait")
    }
    /// Returns `1` when `SIGWINCH`/resume should be watched for the given descriptors, else `0`.
    fn wait_watch_tty(&self, fd: i32, extra_fd: i32, owner_in: i32, owner_out: i32) -> i32 {
        rt::service::undefined("std.os.TermWaitBridge.wait_watch_tty")
    }
}
pub static TERM_WAIT_BRIDGE: rt::service::Service<dyn TermWaitBridge> = rt::service::Service::new();
pub mod term_wait_bridge {
    use super::*;
    /// Consumes the pending `SIGCONT` resumed flag (`1` if set, `0` otherwise).
    pub fn take_resumed() -> i32 {
        match TERM_WAIT_BRIDGE.active() {
            Some(layer) => layer.take_resumed(),
            None => TERM_WAIT_BRIDGE
                .required("std.os.TermWaitBridge")
                .take_resumed(),
        }
    }
    /// Returns the sticky positive `errno` recorded for an owned output descriptor, or `0`.
    pub fn resume_err_for(fd: i32) -> i32 {
        match TERM_WAIT_BRIDGE.active() {
            Some(layer) => layer.resume_err_for(fd),
            None => TERM_WAIT_BRIDGE
                .required("std.os.TermWaitBridge")
                .resume_err_for(fd),
        }
    }
    /// Returns the sticky positive `errno` affecting `fd` or `extra_fd`, or `0`.
    pub fn resume_err_for_wait(fd: i32, extra_fd: i32) -> i32 {
        match TERM_WAIT_BRIDGE.active() {
            Some(layer) => layer.resume_err_for_wait(fd, extra_fd),
            None => TERM_WAIT_BRIDGE
                .required("std.os.TermWaitBridge")
                .resume_err_for_wait(fd, extra_fd),
        }
    }
    /// Returns `1` when `SIGWINCH`/resume should be watched for the given descriptors, else `0`.
    pub fn wait_watch_tty(fd: i32, extra_fd: i32, owner_in: i32, owner_out: i32) -> i32 {
        match TERM_WAIT_BRIDGE.active() {
            Some(layer) => layer.wait_watch_tty(fd, extra_fd, owner_in, owner_out),
            None => TERM_WAIT_BRIDGE
                .required("std.os.TermWaitBridge")
                .wait_watch_tty(fd, extra_fd, owner_in, owner_out),
        }
    }
}

/// Unforgeable, copyable wake handle minted exclusively by [[std.os.term_wake_open]].
/// Because `gen` is private, callers cannot construct a valid handle without [[std.os.Libc]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct TermWakeHandle {
    pub gen_: u64,
}
rt::shown_piece!(TermWakeHandle);
impl std::fmt::Display for TermWakeHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TermWakeHandle {{ gen: {} }}", self.gen_)
    }
}

impl TermWakeHandle {
    /// Returns an inert wake handle (`!is_valid()`) for which [[th_wake]] is a no-op.
    pub fn inert() -> TermWakeHandle {
        if (target_os() as u8) < 2 {
            // Keep `blood_term_wake` rooted even if a caller only constructs an inert handle.
            {
                if false {
                    let _ = th_wake(0);
                }
            }
        }
        TermWakeHandle { gen_: 0 }
    }
}

impl TermWakeHandle {
    /// Whether `h` was minted by a successful [[std.os.term_wake_open]] call (may still be stale
    /// after [[std.os.term_wake_close]], in which case [[th_wake]] is a no-op).
    #[inline]
    pub fn is_valid(self) -> bool {
        self.gen_ != 0
    }
}

impl TermWakeHandle {
    /// Returns the generation token carried by `h` (`0` when inert) for `term.TermWakeSys.wake`.
    /// Calling `term.TermWakeSys.wake` still requires holding `term.TermWakeSys`.
    #[inline]
    pub fn to_u64(self) -> u64 {
        self.gen_
    }
}

#[inline(always)]
pub fn th_encode_fd(fd: i32) -> u32 {
    if fd < 0 {
        0
    } else {
        (fd as u32).wrapping_add(1)
    }
}

#[inline(always)]
pub fn th_decode_fd(raw: u32) -> i32 {
    if raw == 0 {
        -1
    } else {
        raw.wrapping_sub(1) as i32
    }
}

#[inline]
pub fn th_load_u32(base: u64, off: u64) -> u32 {
    atomic_load_at::<u32>(base.wrapping_add(off), Ordering::Relaxed)
}

#[inline]
pub fn th_store_u32(base: u64, off: u64, val: u32) {
    atomic_store_at::<u32>(base.wrapping_add(off), val, Ordering::Relaxed);
}

#[inline]
pub fn th_get_fd(base: u64, off: u64) -> i32 {
    th_decode_fd(th_load_u32(base, off))
}

#[inline]
pub fn th_set_fd(base: u64, off: u64, fd: i32) {
    th_store_u32(base, off, th_encode_fd(fd));
}

#[inline]
pub fn th_get_fd_acq(base: u64, off: u64) -> i32 {
    th_decode_fd(atomic_load_at::<u32>(
        base.wrapping_add(off),
        Ordering::Acquire,
    ))
}

#[inline]
pub fn th_get_state() -> u64 {
    atomic_load_at::<u64>(
        rt_root_addr::<RtRoot>().wrapping_add(ROOT_TERM_STATE),
        Ordering::Acquire,
    )
}

/// Returns the lazily mapped zero-initialized POSIX terminal state page, or `0` on `mmap` failure
/// or non-POSIX targets. A concurrent initialization race unmaps the losing mapping immediately.
pub fn th_ensure_state() -> u64 {
    let cur: u64 = th_get_state();
    if cur != 0 {
        return cur;
    }
    if target_os() as u8 >= 2 {
        return 0;
    }
    let mem: u64 = {
        sys::mmap(
            0,
            TH_STATE_BYTES,
            PROT_READ | PROT_WRITE,
            MAP_PRIVATE | MAP_ANON,
            -1,
            0,
        )
    };
    if mem == 0 || mem == MAP_FAILED {
        return 0;
    }
    let (prev, won): (u64, bool) = atomic_cas_at::<u64>(
        rt_root_addr::<RtRoot>().wrapping_add(ROOT_TERM_STATE),
        0,
        mem,
        Ordering::SeqCst,
        Ordering::Acquire,
    );
    if won {
        mem
    } else {
        let _ = { sys::munmap(mem, TH_STATE_BYTES) };
        prev
    }
}

pub fn th_read_errno() -> i32 {
    let ptr_opt: Option<ThErrnoPtr> = if target_os() as u8 == 0 {
        { sys::linux_errno() }
    } else if target_os() as u8 == 1 {
        { sys::darwin_errno() }
    } else {
        None
    };
    match ptr_opt {
        Some(p) => {
            if p.addr != 0 {
                atomic_load_at::<u32>(p.addr, Ordering::Relaxed) as i32
            } else {
                0
            }
        }
        None => 0,
    }
}

/// Converts a nanosecond wait budget (`< 0` = infinite, `>= 0` = ceiling-rounded milliseconds,
/// clamped to `INT32_MAX`) for POSIX `poll(2)`.
pub fn th_ns_to_poll_ms(ns: i64) -> i32 {
    if ns < 0 {
        return -1;
    }
    let ms: i64 = (ns / TH_NS_PER_MS).wrapping_add((if (ns % TH_NS_PER_MS) != 0 { 1 } else { 0 }));
    if ms > TH_INT32_MAX {
        TH_INT32_MAX as i32
    } else {
        ms as i32
    }
}

/// Advances the monotonic 64-bit wake generation (`1..=INT64_MAX`, skipping `0`).
pub fn th_next_gen(cur: u64) -> u64 {
    let next: u64 = cur.wrapping_add(1);
    if next == 0 || next > TH_INT64_MAX_U64 {
        1
    } else {
        next
    }
}

/// Unpacks the 8-byte POSIX `struct winsize` (`ws_row`, `ws_col`, `ws_xpixel`, `ws_ypixel`) from
/// the start of `val`.
#[inline]
pub fn th_unpack_winsize(val: SockValue) -> Winsize {
    let cells: u32 = SockValue::load_u32_le(val, 0);
    let pixels: u32 = SockValue::load_u32_le(val, 4);
    Winsize {
        rows: (cells & 65535) as u16,
        cols: (cells >> 16u32) as u16,
        x_pixels: (pixels & 65535) as u16,
        y_pixels: (pixels >> 16u32) as u16,
    }
}

/// Builds a deduplicated `PollBatch` and parallel wait-bitmask array for `(fd, want_wake,
/// want_user, extra_fd)`, returning the populated slot count (`0..=4`).
pub fn th_fill_poll_batch(
    fd: i32,
    extra_fd: i32,
    want_wake: i32,
    want_user: i32,
    batch: &mut PollBatch,
    bits: &mut [i32; 4],
) -> u64 {
    let mut n: u64 = 0;
    if fd >= 0 {
        batch.items[n as usize] = PollFd {
            fd,
            events: POLLIN,
            revents: 0,
        };
        bits[n as usize] = TH_BIT_INPUT;
        n += 1;
    }
    if want_wake >= 0 {
        batch.items[n as usize] = PollFd {
            fd: want_wake,
            events: POLLIN,
            revents: 0,
        };
        bits[n as usize] = TH_BIT_RESIZE;
        n += 1;
    }
    if want_user >= 0 {
        batch.items[n as usize] = PollFd {
            fd: want_user,
            events: POLLIN,
            revents: 0,
        };
        bits[n as usize] = TH_BIT_WAKE;
        n += 1;
    }
    if extra_fd >= 0
        && extra_fd != fd
        && extra_fd != want_wake
        && (want_user < 0 || extra_fd != want_user)
    {
        batch.items[n as usize] = PollFd {
            fd: extra_fd,
            events: POLLIN,
            revents: 0,
        };
        bits[n as usize] = TH_BIT_EXTRA;
        n += 1;
    }
    n
}

#[inline]
pub fn th_empty_poll_batch() -> PollBatch {
    PollBatch {
        items: [PollFd {
            fd: 0,
            events: 0,
            revents: 0,
        }; 16],
    }
}

#[inline]
pub fn th_empty_kevent() -> Kevent64 {
    Kevent64 {
        ident: 0,
        filter: 0,
        flags: 0,
        fflags: 0,
        data: 0,
        udata: 0,
        ext: [0u64; 2],
    }
}

#[inline]
pub fn th_empty_kevent_batch8() -> KeventBatch8 {
    KeventBatch8 {
        items: [th_empty_kevent(); 8],
    }
}

#[inline]
pub fn th_kevent_read(fd: i32, flags: u16) -> Kevent64 {
    Kevent64 {
        ident: fd as u64,
        filter: EVFILT_READ,
        flags,
        fflags: 0,
        data: 0,
        udata: 0,
        ext: [0u64; 2],
    }
}

#[inline]
pub fn th_kevent_timer(ns: i64, flags: u16, fflags: u32) -> Kevent64 {
    Kevent64 {
        ident: 0,
        filter: EVFILT_TIMER,
        flags,
        fflags,
        data: ns,
        udata: 0,
        ext: [0u64; 2],
    }
}

pub fn th_reset_kq_fields(base: u64) {
    th_set_fd(base, TH_OFF_KQ, -1);
    th_set_fd(base, TH_OFF_WATCHED, -1);
    th_set_fd(base, TH_OFF_WAKE_WATCHED, -1);
    th_set_fd(base, TH_OFF_USER_WATCHED, -1);
    th_set_fd(base, TH_OFF_EXTRA_WATCHED, -1);
}

pub fn th_close_and_reset_kq(base: u64, kq: i32) {
    if (target_os() as u8) < 2 && kq >= 0 {
        let _ = sys::close(kq);
    }
    th_reset_kq_fields(base);
}

pub fn th_save_darwin_sigaction(base: u64, act: DarwinSigaction) {
    rt_store_u64(base, TH_OFF_WINCH_BEFORE, act.handler);
    th_store_u32(base, TH_OFF_WINCH_BEFORE.wrapping_add(8), act.mask);
    th_store_u32(base, TH_OFF_WINCH_BEFORE.wrapping_add(12), act.flags as u32);
}

pub fn th_load_darwin_sigaction(base: u64) -> DarwinSigaction {
    DarwinSigaction {
        handler: rt_load_u64(base, TH_OFF_WINCH_BEFORE),
        mask: th_load_u32(base, TH_OFF_WINCH_BEFORE.wrapping_add(8)),
        flags: th_load_u32(base, TH_OFF_WINCH_BEFORE.wrapping_add(12)) as i32,
    }
}

pub fn th_save_linux_sigaction(base: u64, act: LinuxSigaction) {
    rt_store_u64(base, TH_OFF_WINCH_BEFORE, act.handler);
    for i in 0u64..16 {
        rt_store_u64(
            base,
            TH_OFF_WINCH_BEFORE
                .wrapping_add(8)
                .wrapping_add(i.wrapping_mul(8)),
            act.mask[i as usize],
        );
    }
    th_store_u32(
        base,
        TH_OFF_WINCH_BEFORE.wrapping_add(136),
        act.flags as u32,
    );
    th_store_u32(base, TH_OFF_WINCH_BEFORE.wrapping_add(140), act.pad as u32);
    rt_store_u64(base, TH_OFF_WINCH_BEFORE.wrapping_add(144), act.restorer);
}

pub fn th_load_linux_sigaction(base: u64) -> LinuxSigaction {
    let mut mask: [u64; 16] = [0u64; 16];
    for i in 0u64..16 {
        mask[i as usize] = rt_load_u64(
            base,
            TH_OFF_WINCH_BEFORE
                .wrapping_add(8)
                .wrapping_add(i.wrapping_mul(8)),
        );
    }
    LinuxSigaction {
        handler: rt_load_u64(base, TH_OFF_WINCH_BEFORE),
        mask,
        flags: th_load_u32(base, TH_OFF_WINCH_BEFORE.wrapping_add(136)) as i32,
        pad: th_load_u32(base, TH_OFF_WINCH_BEFORE.wrapping_add(140)) as i32,
        restorer: rt_load_u64(base, TH_OFF_WINCH_BEFORE.wrapping_add(144)),
    }
}

/// Async-signal-safe `SIGWINCH` handler: writes one byte to the non-blocking `wake_w` pipe (if
/// open) while preserving `errno`. Calls zero shared Blood helpers so it cannot inherit a
/// `@budget(max_steps)` cone or touch Blood TLS/arena/trap paths.
pub fn th_on_winch(_signo: i32) {
    if target_os() as u8 != 0 {
        if target_os() as u8 != 1 {
            return;
        }
    }
    let base: u64 = atomic_load_at::<u64>(
        rt_root_addr::<RtRoot>().wrapping_add(ROOT_TERM_STATE),
        Ordering::Acquire,
    );
    if base == 0 {
        return;
    }
    let errno_ptr: Option<ThErrnoPtr> = if target_os() as u8 == 0 {
        sys::linux_errno()
    } else if target_os() as u8 == 1 {
        sys::darwin_errno()
    } else {
        None
    };
    let errno_addr: u64 = match errno_ptr {
        Some(p) => p.addr,
        None => 0,
    };
    let saved: u32 = if errno_addr != 0 {
        atomic_load_at::<u32>(errno_addr, Ordering::Relaxed)
    } else {
        0
    };
    let _ = atomic_fetch_add_at::<u32>(
        base.wrapping_add(TH_OFF_WINCH_IN_FLIGHT),
        1,
        Ordering::SeqCst,
    );
    let raw_fd: u32 = atomic_load_at::<u32>(base.wrapping_add(TH_OFF_WAKE_W), Ordering::SeqCst);
    if raw_fd != 0 {
        let fd: i32 = raw_fd.wrapping_sub(1) as i32;
        // Ignore write errors (EAGAIN/EINTR): if the pipe is full a wake is already pending.
        let _ = sys::write_byte(fd, ThByte { value: 0 }, 1);
    }
    let _ = atomic_fetch_sub_at::<u32>(
        base.wrapping_add(TH_OFF_WINCH_IN_FLIGHT),
        1,
        Ordering::SeqCst,
    );
    if errno_addr != 0 {
        atomic_store_at::<u32>(errno_addr, saved, Ordering::Relaxed);
    }
}

pub fn th_make_nb_pipe(pair: &mut PipePair) -> i32 {
    if target_os() as u8 >= 2 {
        return libc::ENOSYS;
    }
    let pipe_err: i32 = match 'try_1: {
        let _ = match sys::proc_pipe(pair) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    if pipe_err != 0 {
        return pipe_err;
    }
    let r: i32 = pair.read;
    let w: i32 = pair.write;
    let flag_err: i32 = match 'try_2: {
        let _ = match sys::libc_fcntl(r, F_SETFD, FD_CLOEXEC) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        let _ = match sys::libc_fcntl(r, F_SETFL, O_NONBLOCK) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        let _ = match sys::libc_fcntl(w, F_SETFD, FD_CLOEXEC) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        let _ = match sys::libc_fcntl(w, F_SETFL, O_NONBLOCK) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    if flag_err != 0 {
        let _ = sys::close(r);
        let _ = sys::close(w);
        pair.read = -1;
        pair.write = -1;
        return flag_err;
    }
    0
}

pub fn th_drain_fd(fd: i32) {
    if target_os() as u8 >= 2 {
        return;
    }
    let mut buf: [u8; 64] = [0u8; 64];
    loop {
        let keep: bool = match 'try_2: {
            Ok((match sys::libc_read(fd, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }) > 0)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code == libc::EINTR,
        };
        if !keep {
            break;
        }
    }
}

pub fn th_watch_size(base: u64) -> i32 {
    if target_os() as u8 >= 2 {
        return libc::ENOSYS;
    }
    let state_a: u64 = base + TH_OFF_WAKE_STATE;
    let (_, won): (u32, bool) = atomic_cas_at::<u32>(
        state_a,
        TH_WAKE_CLOSED,
        TH_WAKE_BUSY,
        Ordering::Acquire,
        Ordering::Acquire,
    );
    if !won {
        return libc::EBUSY;
    }
    {
        // Keep `blood_term_on_winch` rooted for `@c_symbol("blood_term_on_winch")`.
        if false {
            th_on_winch(0);
        }
        let mut pair: PipePair = PipePair {
            read: -1,
            write: -1,
        };
        let err: i32 = th_make_nb_pipe(&mut pair);
        if err != 0 {
            atomic_store_at::<u32>(state_a, TH_WAKE_CLOSED, Ordering::Release);
            return err;
        }
        th_set_fd(base, TH_OFF_WAKE_R, pair.read);
        atomic_store_at::<u32>(
            base + TH_OFF_WAKE_W,
            th_encode_fd(pair.write),
            Ordering::Release,
        );
        let handler: u64 = CFn::raw(sys::on_winch());
        let sig_err: i32 = if target_os() as u8 == 0 {
            let act: LinuxSigaction = LinuxSigaction {
                handler,
                mask: [0u64; 16],
                flags: TH_SA_RESTART,
                pad: 0,
                restorer: 0,
            };
            let mut prev: LinuxSigaction = LinuxSigaction {
                handler: 0,
                mask: [0u64; 16],
                flags: 0,
                pad: 0,
                restorer: 0,
            };
            let rc = linux_sigaction_errno(SIGWINCH, Some(act), &mut prev);
            if rc == 0 {
                th_save_linux_sigaction(base, prev);
            }
            rc
        } else if target_os() as u8 == 1 {
            let act: DarwinSigaction = DarwinSigaction {
                handler,
                mask: 0,
                flags: TH_SA_RESTART,
            };
            let mut prev: DarwinSigaction = DarwinSigaction {
                handler: 0,
                mask: 0,
                flags: 0,
            };
            let rc: i32 = match 'try_1: {
                let _ = match sys::proc_darwin_sigaction(SIGWINCH, Some(act), &mut prev) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            if rc == 0 {
                th_save_darwin_sigaction(base, prev);
            }
            rc
        } else {
            libc::ENOSYS
        };
        if sig_err != 0 {
            atomic_store_at::<u32>(base + TH_OFF_WAKE_W, 0, Ordering::SeqCst);
            while atomic_load_at::<u32>(base + TH_OFF_WINCH_IN_FLIGHT, Ordering::SeqCst) != 0 {
                let _ = sys::yield_now();
            }
            th_set_fd(base, TH_OFF_WAKE_R, -1);
            let _ = sys::close(pair.read);
            let _ = sys::close(pair.write);
            atomic_store_at::<u32>(state_a, TH_WAKE_CLOSED, Ordering::Release);
            return sig_err;
        }
        th_store_u32(base, TH_OFF_WINCH_SET, 1);
        atomic_store_at::<u32>(state_a, TH_WAKE_OPEN, Ordering::Release);
        0
    }
}

/// Restores the saved `SIGWINCH` disposition, drains any in-flight `SIGWINCH` handler, and closes
/// the resize wake pipe, claiming `TH_WAKE_OPEN -> TH_WAKE_CLOSING -> TH_WAKE_CLOSED`. Idempotent:
/// returns without touching any wake field unless this call won the `OPEN -> CLOSING` CAS.
pub fn th_unwatch_size(base: u64) {
    if target_os() as u8 >= 2 {
        return;
    }
    let state_a: u64 = base.wrapping_add(TH_OFF_WAKE_STATE);
    let (_, won): (u32, bool) = atomic_cas_at::<u32>(
        state_a,
        TH_WAKE_OPEN,
        TH_WAKE_CLOSING,
        Ordering::SeqCst,
        Ordering::Acquire,
    );
    if !won {
        return;
    }
    {
        let raw_w: u32 =
            atomic_swap_at::<u32>(base.wrapping_add(TH_OFF_WAKE_W), 0, Ordering::SeqCst);
        let w: i32 = th_decode_fd(raw_w);
        if th_load_u32(base, TH_OFF_WINCH_SET) != 0 {
            if target_os() as u8 == 0 {
                let prev: LinuxSigaction = th_load_linux_sigaction(base);
                let mut dummy: LinuxSigaction = LinuxSigaction {
                    handler: 0,
                    mask: [0u64; 16],
                    flags: 0,
                    pad: 0,
                    restorer: 0,
                };
                let _ = linux_sigaction_errno(SIGWINCH, Some(prev), &mut dummy);
            } else if target_os() as u8 == 1 {
                let prev: DarwinSigaction = th_load_darwin_sigaction(base);
                let mut dummy: DarwinSigaction = DarwinSigaction {
                    handler: 0,
                    mask: 0,
                    flags: 0,
                };
                let _ = match sys::proc_darwin_sigaction(SIGWINCH, Some(prev), &mut dummy) {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
            }
        }
        while atomic_load_at::<u32>(base.wrapping_add(TH_OFF_WINCH_IN_FLIGHT), Ordering::SeqCst)
            != 0
        {
            let _ = sys::yield_now();
        }
        th_store_u32(base, TH_OFF_WINCH_SET, 0);
        let r: i32 = th_get_fd(base, TH_OFF_WAKE_R);
        th_set_fd(base, TH_OFF_WAKE_R, -1);
        if r >= 0 {
            let _ = sys::close(r);
        }
        if w >= 0 {
            let _ = sys::close(w);
        }
    }
    atomic_store_at::<u32>(state_a, TH_WAKE_CLOSED, Ordering::Release);
}

pub fn th_wait_poll(fd: i32, extra_fd: i32, want_wake: i32, want_user: i32, ns: i64) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    let mut batch: PollBatch = th_empty_poll_batch();
    let mut bits: [i32; 4] = [0i32; 4];
    let n: u64 = th_fill_poll_batch(fd, extra_fd, want_wake, want_user, &mut batch, &mut bits);
    let ready: i32 = if target_os() as u8 == 0 {
        let ts: Option<Timespec> = if ns < 0 {
            None
        } else {
            Some(Timespec {
                sec: ns / TH_NS_PER_SEC,
                nsec: ns % TH_NS_PER_SEC,
            })
        };
        {
            match sys::ppoll(&mut batch, CNfds::from_u64(n), ts, None) {
                Ok(v) => v,
                Err(Errno { code }) => -code,
            }
        }
    } else if target_os() as u8 == 1 {
        let ms: i32 = th_ns_to_poll_ms(ns);
        match sys::libc_poll(&mut batch, CNfds::from_u64(n), ms) {
            Ok(v) => v,
            Err(Errno { code }) => -code,
        }
    } else {
        -libc::ENOSYS
    };
    if ready < 0 {
        return ready;
    }
    let mut got: i32 = 0;
    for i in 0u64..n {
        if batch.items[i as usize].revents != 0 {
            got = got | bits[i as usize];
        }
    }
    got
}

pub fn th_fd_is_ebadf(fd: i32) -> bool {
    if target_os() as u8 >= 2 || fd < 0 {
        return false;
    }
    match 'try_1: {
        let _ = match sys::libc_fcntl(fd, TH_F_GETFD, 0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code == libc::EBADF,
    }
}

pub fn th_darwin_delete_one(kq: i32, ch: Kevent64) -> i32 {
    if target_os() as u8 != 1 {
        return 0;
    }
    {
        let mut receipt: Kevent64 = th_empty_kevent();
        loop {
            let err: i32 = match 'try_2: {
                let _ = match sys::kevent64_one(kq, ch, 1, &mut receipt, 0, 0, None) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            if err != libc::EINTR {
                break err;
            }
        }
    }
}

pub fn th_wait_darwin(
    base: u64,
    fd: i32,
    want_extra: i32,
    want_wake: i32,
    want_user: i32,
    ns: i64,
) -> i32 {
    if target_os() as u8 != 1 {
        return th_wait_poll(fd, want_extra, want_wake, want_user, ns);
    }
    {
        let mut kq: i32 = th_get_fd(base, TH_OFF_KQ);
        // Avoid lazily opening kqueue() into a closed caller fd slot (which would reuse fd and make kq watch itself).
        if kq < 0 && th_load_u32(base, TH_OFF_KQ_REFUSED) == 0 {
            let bad_fd: bool = th_fd_is_ebadf(fd) || th_fd_is_ebadf(want_extra);
            if !bad_fd {
                let opened: i32 = match sys::kqueue() {
                    Ok(v) => v,
                    Err(Errno { .. }) => -1,
                };
                if opened >= 0 {
                    let _ = match sys::libc_fcntl(opened, F_SETFD, FD_CLOEXEC) {
                        Ok(v) => v,
                        Err(Errno { .. }) => 0,
                    };
                    th_set_fd(base, TH_OFF_KQ, opened);
                    kq = opened;
                }
            }
        }
        if kq < 0 {
            return th_wait_poll(fd, want_extra, want_wake, want_user, ns);
        }
        // Submit each stale delete individually so a single ENOENT or EINTR never aborts later deletes.
        let mut del: [i32; 4] = [-1i32; 4];
        let mut nd: u64 = 0;
        let watched: i32 = th_get_fd(base, TH_OFF_WATCHED);
        if watched >= 0 && watched != fd {
            del[nd as usize] = watched;
            nd += 1;
            th_set_fd(base, TH_OFF_WATCHED, -1);
        }
        let wake_watched: i32 = th_get_fd(base, TH_OFF_WAKE_WATCHED);
        if wake_watched >= 0 && wake_watched != want_wake {
            del[nd as usize] = wake_watched;
            nd += 1;
            th_set_fd(base, TH_OFF_WAKE_WATCHED, -1);
        }
        let user_watched: i32 = th_get_fd(base, TH_OFF_USER_WATCHED);
        if user_watched >= 0 && user_watched != want_user {
            del[nd as usize] = user_watched;
            nd += 1;
            th_set_fd(base, TH_OFF_USER_WATCHED, -1);
        }
        let extra_watched: i32 = th_get_fd(base, TH_OFF_EXTRA_WATCHED);
        if extra_watched >= 0 && extra_watched != want_extra {
            del[nd as usize] = extra_watched;
            nd += 1;
            th_set_fd(base, TH_OFF_EXTRA_WATCHED, -1);
        }
        for i in 0u64..nd {
            let err: i32 = th_darwin_delete_one(kq, th_kevent_read(del[i as usize], EV_DELETE));
            if err != 0 && err != libc::ENOENT && err != libc::EBADF {
                th_close_and_reset_kq(base, kq);
                kq = -1;
                break;
            }
        }
        if kq < 0 {
            return th_wait_poll(fd, want_extra, want_wake, want_user, ns);
        }
        let mut ch: KeventBatch8 = th_empty_kevent_batch8();
        let mut ev: KeventBatch8 = th_empty_kevent_batch8();
        let mut n: u64 = 0;
        let mut timer: bool = false;
        // Always EV_ADD active descriptors: closing a prior fd drops its knote without clearing the cache.
        if fd >= 0 {
            ch.items[n as usize] = th_kevent_read(fd, EV_ADD);
            n += 1;
        }
        if want_wake >= 0 {
            ch.items[n as usize] = th_kevent_read(want_wake, EV_ADD);
            n += 1;
        }
        if want_user >= 0 {
            ch.items[n as usize] = th_kevent_read(want_user, EV_ADD);
            n += 1;
        }
        if want_extra >= 0 {
            ch.items[n as usize] = th_kevent_read(want_extra, EV_ADD);
            n += 1;
        }
        if ns > 0 {
            ch.items[n as usize] =
                th_kevent_timer(ns, EV_ADD | EV_ONESHOT, NOTE_NSECONDS | NOTE_CRITICAL);
            n += 1;
            timer = true;
        }
        let timeout: Option<Timespec> = if ns == 0 {
            Some(Timespec { sec: 0, nsec: 0 })
        } else {
            None
        };
        let ready: i32 = match sys::kevent64_8(kq, ch, n as i32, &mut ev, TH_KEVENT_MAX, 0, timeout)
        {
            Ok(v) => v,
            Err(Errno { code }) => -code,
        };
        let mut got: i32 = 0;
        let mut fired: bool = false;
        let mut refused: bool = false;
        let mut fallback_poll: bool = false;
        if ready < 0 {
            // kevent64 may have applied part of the changelist before EINTR; drop kq so a later
            // wait recreates a clean set with no untracked registrations.
            th_close_and_reset_kq(base, kq);
            got = ready;
        } else {
            th_set_fd(base, TH_OFF_WATCHED, fd);
            th_set_fd(base, TH_OFF_WAKE_WATCHED, want_wake);
            th_set_fd(base, TH_OFF_USER_WATCHED, want_user);
            th_set_fd(base, TH_OFF_EXTRA_WATCHED, want_extra);
            let count: u64 = if ready > TH_KEVENT_MAX {
                TH_KEVENT_MAX as u64
            } else {
                ready as u64
            };
            for i in 0u64..count {
                let item: Kevent64 = ev.items[i as usize];
                if (item.flags & EV_ERROR) != 0 {
                    let id: i32 = item.ident as i32;
                    let err: i64 = item.data;
                    if item.filter == EVFILT_TIMER {
                        refused = true;
                    } else if item.filter == EVFILT_READ && err != 0 && err != libc::ENOENT as i64 {
                        if want_extra >= 0 && id == want_extra {
                            th_set_fd(base, TH_OFF_EXTRA_WATCHED, -1);
                            fallback_poll = true;
                        } else if fd >= 0 && id == fd {
                            th_set_fd(base, TH_OFF_WATCHED, -1);
                            if err == TH_ENODEV as i64
                                || err == libc::EPERM as i64
                                || err == TH_EOPNOTSUPP as i64
                            {
                                refused = true;
                            } else {
                                fallback_poll = true;
                            }
                        } else if want_wake >= 0 && id == want_wake {
                            th_set_fd(base, TH_OFF_WAKE_WATCHED, -1);
                            fallback_poll = true;
                        } else if want_user >= 0 && id == want_user {
                            th_set_fd(base, TH_OFF_USER_WATCHED, -1);
                            fallback_poll = true;
                        }
                    }
                } else if item.filter == EVFILT_TIMER {
                    fired = true;
                } else if fd >= 0 && item.ident as i32 == fd {
                    got = got | TH_BIT_INPUT;
                } else if want_wake >= 0 && item.ident as i32 == want_wake {
                    got = got | TH_BIT_RESIZE;
                } else if want_user >= 0 && item.ident as i32 == want_user {
                    got = got | TH_BIT_WAKE;
                } else if want_extra >= 0 && item.ident as i32 == want_extra {
                    got = got | TH_BIT_EXTRA;
                }
            }
        }
        let cur_kq: i32 = th_get_fd(base, TH_OFF_KQ);
        if timer && !fired && !refused && cur_kq >= 0 {
            let _ = th_darwin_delete_one(cur_kq, th_kevent_timer(0, EV_DELETE, 0));
        }
        if refused {
            th_close_and_reset_kq(base, cur_kq);
            th_store_u32(base, TH_OFF_KQ_REFUSED, 1);
            th_wait_poll(fd, want_extra, want_wake, want_user, ns)
        } else if fallback_poll {
            th_wait_poll(fd, want_extra, want_wake, want_user, ns)
        } else {
            got
        }
    }
}

pub fn th_resume_err_for_owner(fd: i32, want_extra: i32, owner_in: i32, owner_out: i32) -> i32 {
    if target_os() as u8 >= 2 {
        return 0;
    }
    let e0: i32 = term_wait_bridge::resume_err_for_wait(fd, want_extra);
    if e0 != 0 {
        return e0;
    }
    if owner_in >= 0 && owner_in != fd && owner_in != want_extra {
        let e1: i32 = term_wait_bridge::resume_err_for_wait(owner_in, -1);
        if e1 != 0 {
            return e1;
        }
    }
    if owner_out >= 0 {
        let e2: i32 = term_wait_bridge::resume_err_for(owner_out);
        if e2 != 0 {
            return e2;
        }
    }
    0
}

pub fn th_clamp_ns_i64(ns: u64) -> i64 {
    if ns > TH_INT64_MAX_U64 {
        TH_INT64_MAX_U64 as i64
    } else {
        ns as i64
    }
}

pub fn th_wait_once(
    base: u64,
    fd: i32,
    want_extra: i32,
    want_wake: i32,
    want_user: i32,
    ns: i64,
) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    if target_os() as u8 == 1 && base != 0 {
        th_wait_darwin(base, fd, want_extra, want_wake, want_user, ns)
    } else {
        th_wait_poll(fd, want_extra, want_wake, want_user, ns)
    }
}

/// Runs a blocking (`ns != 0`) terminal wait inside `enter_blocking(.Syscall)`, slicing by
/// [[pool_host_wait_slice_ns]] when no confirmed rescue thread is running (matching `std.sys.Poll`).
pub fn th_wait_blocking(
    base: u64,
    fd: i32,
    want_extra: i32,
    want_wake: i32,
    want_user: i32,
    ns: i64,
) -> i32 {
    let tok: BlockToken = enter_blocking(BlockKind::Syscall);
    let result = (|| {
        if pool_host_wait_slice_ns() == 0 {
            return th_wait_once(base, fd, want_extra, want_wake, want_user, ns);
        }
        if ns < 0 {
            loop {
                let s: u64 = pool_host_wait_slice_ns();
                let step: i64 = if s == 0 { -1 } else { th_clamp_ns_i64(s) };
                let rc: i32 = th_wait_once(base, fd, want_extra, want_wake, want_user, step);
                if rc != 0 || s == 0 {
                    return rc;
                }
                pool_block_hint();
            }
        }
        let budget: u64 = ns as u64;
        let deadline: u64 = add_sat_u64(monotonic_ns(), budget);
        {
            let (mut polled, mut rem_left): (bool, u64) = (false, budget);
            loop {
                let s: u64 = pool_host_wait_slice_ns();
                let now: u64 = monotonic_ns();
                let clock_rem: u64 = if now >= deadline { 0 } else { deadline - now };
                let rem: u64 = if clock_rem < rem_left {
                    clock_rem
                } else {
                    rem_left
                };
                if rem == 0 {
                    return if polled {
                        0
                    } else {
                        th_wait_once(base, fd, want_extra, want_wake, want_user, 0)
                    };
                }
                let step_u: u64 = if s != 0 && s < rem { s } else { rem };
                let step: i64 = th_clamp_ns_i64(step_u);
                let rc: i32 = th_wait_once(base, fd, want_extra, want_wake, want_user, step);
                if rc != 0 {
                    return rc;
                }
                if step_u < rem {
                    pool_block_hint();
                    {
                        (polled, rem_left) = (true, sub_sat_u64(rem_left, step_u));
                        continue;
                    };
                }
                return 0;
            }
        }
    })();
    exit_blocking(tok);
    result
}

pub fn th_wait_inner(
    fd: i32,
    extra_fd: i32,
    watch_user: bool,
    owner_in: i32,
    owner_out: i32,
    ns: i64,
) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    let mut base: u64 = th_get_state();
    if target_os() as u8 == 1 && base == 0 {
        base = th_ensure_state();
    }
    let user_wake_r: i32 = if base != 0 {
        th_get_fd_acq(base, TH_OFF_USER_WAKE_R)
    } else {
        -1
    };
    let wake_r: i32 = if base != 0 {
        th_get_fd(base, TH_OFF_WAKE_R)
    } else {
        -1
    };
    let want_user: i32 = if watch_user && user_wake_r >= 0 {
        user_wake_r
    } else {
        -1
    };
    let want_extra_raw: i32 = if extra_fd >= 0 && extra_fd != fd && extra_fd != want_user {
        extra_fd
    } else {
        -1
    };
    let watch_tty: bool =
        term_wait_bridge::wait_watch_tty(fd, want_extra_raw, owner_in, owner_out) != 0;
    let want_wake: i32 = if watch_tty && wake_r >= 0 { wake_r } else { -1 };
    let want_extra: i32 = if want_extra_raw >= 0 && want_extra_raw != want_wake {
        want_extra_raw
    } else {
        -1
    };
    let rerr0: i32 = th_resume_err_for_owner(fd, want_extra, owner_in, owner_out);
    if rerr0 != 0 {
        if want_wake >= 0 {
            th_drain_fd(want_wake);
        }
        return -rerr0;
    }
    let mut resumed: i32 = if watch_tty && term_wait_bridge::take_resumed() != 0 {
        TH_BIT_RESIZE | TH_BIT_RESUMED
    } else {
        0
    };
    let eff_ns: i64 = if resumed != 0 { 0 } else { ns };
    let got: i32 = if eff_ns != 0 {
        th_wait_blocking(base, fd, want_extra, want_wake, want_user, eff_ns)
    } else {
        th_wait_once(base, fd, want_extra, want_wake, want_user, 0)
    };
    let rerr1: i32 = th_resume_err_for_owner(fd, want_extra, owner_in, owner_out);
    if rerr1 != 0 {
        if got > 0 && (got & TH_BIT_RESIZE) != 0 && want_wake >= 0 {
            th_drain_fd(want_wake);
        }
        return -rerr1;
    }
    if got < 0 {
        return if resumed != 0 { resumed } else { got };
    }
    if (got & TH_BIT_RESIZE) != 0 && want_wake >= 0 {
        th_drain_fd(want_wake);
    }
    if watch_tty && term_wait_bridge::take_resumed() != 0 {
        resumed = TH_BIT_RESIZE | TH_BIT_RESUMED;
        if want_wake >= 0 {
            th_drain_fd(want_wake);
        }
    }
    if (got & TH_BIT_WAKE) != 0 && want_user >= 0 {
        // Drain first, then clear pending with SeqCst (Dekker ordering with `th_wake`).
        th_drain_fd(want_user);
        if base != 0 {
            atomic_store_at::<u32>(base + TH_OFF_USER_WAKE_PENDING, 0, Ordering::SeqCst);
        }
    }
    got | resumed
}

pub fn th_drain_sigpipe(set: SigSet, had: bool, saw_epipe: bool, saw_short: bool) {
    if had || target_os() as u8 >= 2 {
        return;
    }
    if target_os() as u8 == 0 {
        if saw_epipe || saw_short {
            let zero: Timespec = Timespec { sec: 0, nsec: 0 };
            {
                loop {
                    let rc: i32 = sys::sigtimedwait(set, 0, zero);
                    if rc >= 0 || th_read_errno() != libc::EINTR {
                        break;
                    }
                }
            }
        }
    } else if target_os() as u8 == 1 {
        let mut pending: SigSet = SigSet { words: [0u64; 16] };
        if saw_epipe
            && sys::sigpending(&mut pending) == 0
            && (pending.words[0] & TH_SIGPIPE_BIT) != 0
        {
            let mut sig: i32 = 0;
            {
                let _ = sys::sigwait(set, &mut sig);
            }
        }
    }
}

/// Atomically claims `TH_OFF_USER_WAKE_STATE` (`TH_WAKE_CLOSED -> TH_WAKE_BUSY`), creates and
/// configures the non-blocking `O_CLOEXEC` wake pipe, publishes `(r, w)` with the next monotonic
/// generation (`1..=INT64_MAX`, skipping `0`), and transitions to `TH_WAKE_OPEN`. On `pipe`/`fcntl`
/// failure, closes any opened descriptors and restores `TH_WAKE_CLOSED` before returning
/// `(0, -errno, TH_WAKE_CLOSED)`. If the state was not `TH_WAKE_CLOSED`, returns `(0, 0, seen)`
/// without calling `pipe`.
///
/// Registered in `compiler.unit_name_is_step_uncounted` and kept `@cold` (`cold noinline`, never
/// mirrored as a leaf) with direct `@intrinsic`s and `extern service` syscalls only (no loops, no
/// Blood helper calls) so a recoverable `@budget(max_steps)` or `@export` trap can neither strand
/// `TH_WAKE_BUSY` nor leak an unpublished pipe pair.
#[cold]
pub fn term_wake_open_commit() -> (u64, i32, u32) {
    if target_os() as u8 >= 2 {
        return (0, libc::ENOSYS.wrapping_neg(), TH_WAKE_CLOSED);
    }
    let base: u64 = atomic_load_at::<u64>(
        rt_root_addr::<RtRoot>().wrapping_add(ROOT_TERM_STATE),
        Ordering::Acquire,
    );
    if base == 0 {
        return (0, libc::ENOMEM.wrapping_neg(), TH_WAKE_CLOSED);
    }
    let state_a: u64 = base.wrapping_add(TH_OFF_USER_WAKE_STATE);
    let (cur, won): (u32, bool) = atomic_cas_at::<u32>(
        state_a,
        TH_WAKE_CLOSED,
        TH_WAKE_BUSY,
        Ordering::Acquire,
        Ordering::Acquire,
    );
    if !won {
        return (0, 0, cur);
    }
    let mut pair: PipePair = PipePair {
        read: -1,
        write: -1,
    };
    {
        let pipe_err: i32 = match 'try_1: {
            let _ = match sys::proc_pipe(&mut pair) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        if pipe_err != 0 {
            atomic_store_at::<u32>(state_a, TH_WAKE_CLOSED, Ordering::SeqCst);
            wake_all_u32_raw(state_a);
            return (0, pipe_err.wrapping_neg(), TH_WAKE_CLOSED);
        }
        let r: i32 = pair.read;
        let w: i32 = pair.write;
        let flag_err: i32 = match 'try_2: {
            let _ = match sys::libc_fcntl(r, F_SETFD, FD_CLOEXEC) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match sys::libc_fcntl(r, F_SETFL, O_NONBLOCK) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match sys::libc_fcntl(w, F_SETFD, FD_CLOEXEC) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let _ = match sys::libc_fcntl(w, F_SETFL, O_NONBLOCK) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        if flag_err != 0 {
            let _ = sys::close(r);
            let _ = sys::close(w);
            atomic_store_at::<u32>(state_a, TH_WAKE_CLOSED, Ordering::SeqCst);
            wake_all_u32_raw(state_a);
            return (0, flag_err.wrapping_neg(), TH_WAKE_CLOSED);
        }
        atomic_store_at::<u32>(
            base.wrapping_add(TH_OFF_USER_WAKE_R),
            (r as u32).wrapping_add(1),
            Ordering::Release,
        );
        let prev: u64 = atomic_load_at::<u64>(
            base.wrapping_add(TH_OFF_USER_WAKE_NEXT_GEN),
            Ordering::Relaxed,
        );
        let next: u64 = prev.wrapping_add(1);
        let gen_: u64 = if next == 0 || next > TH_INT64_MAX_U64 {
            1
        } else {
            next
        };
        atomic_store_at::<u64>(
            base.wrapping_add(TH_OFF_USER_WAKE_NEXT_GEN),
            gen_,
            Ordering::Relaxed,
        );
        atomic_store_at::<u32>(
            base.wrapping_add(TH_OFF_USER_WAKE_PENDING),
            0,
            Ordering::SeqCst,
        );
        atomic_store_at::<u64>(
            base.wrapping_add(TH_OFF_USER_WAKE_GEN),
            gen_,
            Ordering::SeqCst,
        );
        atomic_store_at::<u32>(
            base.wrapping_add(TH_OFF_USER_WAKE_W),
            (w as u32).wrapping_add(1),
            Ordering::SeqCst,
        );
        atomic_store_at::<u32>(state_a, TH_WAKE_OPEN, Ordering::SeqCst);
        wake_all_u32_raw(state_a);
        (gen_, 0, TH_WAKE_OPEN)
    }
}

/// Atomically transitions `TH_OFF_USER_WAKE_STATE` from `TH_WAKE_OPEN` to `TH_WAKE_CLOSING`,
/// clearing `GEN` and `W` (`SeqCst`) and stashing the encoded write fd in `TH_OFF_USER_WAKE_CLOSE_W`
/// for cooperative draining. Returns `TH_WAKE_CLOSING` when this call started closing, or the
/// observed state otherwise.
///
/// Registered in `compiler.unit_name_is_step_uncounted` (`@cold`, direct `@intrinsic`s only).
#[cold]
pub fn term_wake_close_begin() -> u32 {
    let base: u64 = atomic_load_at::<u64>(
        rt_root_addr::<RtRoot>().wrapping_add(ROOT_TERM_STATE),
        Ordering::Acquire,
    );
    if base == 0 {
        return TH_WAKE_CLOSED;
    }
    let state_a: u64 = base.wrapping_add(TH_OFF_USER_WAKE_STATE);
    let (cur, won): (u32, bool) = atomic_cas_at::<u32>(
        state_a,
        TH_WAKE_OPEN,
        TH_WAKE_BUSY,
        Ordering::Acquire,
        Ordering::Acquire,
    );
    if !won {
        return cur;
    }
    atomic_store_at::<u64>(base.wrapping_add(TH_OFF_USER_WAKE_GEN), 0, Ordering::SeqCst);
    let raw_w: u32 =
        atomic_swap_at::<u32>(base.wrapping_add(TH_OFF_USER_WAKE_W), 0, Ordering::SeqCst);
    atomic_store_at::<u32>(
        base.wrapping_add(TH_OFF_USER_WAKE_CLOSE_W),
        raw_w,
        Ordering::Relaxed,
    );
    atomic_store_at::<u32>(state_a, TH_WAKE_CLOSING, Ordering::SeqCst);
    wake_all_u32_raw(state_a);
    TH_WAKE_CLOSING
}

/// Atomically claims the stashed pipe once `TH_OFF_USER_WAKE_IN_FLIGHT == 0` under `TH_WAKE_BUSY`,
/// resets `R`, `CLOSE_W`, `USER_WATCHED`, and `PENDING`, removes any Darwin `kqueue` watch, closes
/// both descriptors, and only then publishes `TH_WAKE_CLOSED`. Re-checking `IN_FLIGHT` while holding
/// `TH_WAKE_BUSY` eliminates ABA against a reopened pipe that entered `TH_WAKE_CLOSING` with an
/// active [[th_wake]] writer; closing inside the step-uncounted frame before publishing
/// `TH_WAKE_CLOSED` prevents recoverable `@budget(max_steps)` traps from leaking descriptors or
/// leaving an untracked Darwin knote, and ensures any concurrent closer observing `TH_WAKE_CLOSED`
/// returns only after both descriptors are closed. Returns `TH_WAKE_FINISHED` on completion, or the
/// observed state otherwise.
///
/// Registered in `compiler.unit_name_is_step_uncounted` (`@cold`, direct `@intrinsic`s and
/// `extern service` syscalls only; no loops, no Blood helper calls). Callers must also serialize
/// this call with [[std.os.term_leave]] and [[std.os.term_abort]] (on Darwin it reads
/// `TH_OFF_KQ` to call `EV_DELETE` on the cached `kqueue`).
#[cold]
pub fn term_wake_close_finish() -> u32 {
    if target_os() as u8 >= 2 {
        return TH_WAKE_CLOSED;
    }
    let base: u64 = atomic_load_at::<u64>(
        rt_root_addr::<RtRoot>().wrapping_add(ROOT_TERM_STATE),
        Ordering::Acquire,
    );
    if base == 0 {
        return TH_WAKE_CLOSED;
    }
    let state_a: u64 = base.wrapping_add(TH_OFF_USER_WAKE_STATE);
    let (cur, won): (u32, bool) = atomic_cas_at::<u32>(
        state_a,
        TH_WAKE_CLOSING,
        TH_WAKE_BUSY,
        Ordering::SeqCst,
        Ordering::Acquire,
    );
    if !won {
        return cur;
    }
    if atomic_load_at::<u32>(
        base.wrapping_add(TH_OFF_USER_WAKE_IN_FLIGHT),
        Ordering::SeqCst,
    ) != 0
    {
        atomic_store_at::<u32>(state_a, TH_WAKE_CLOSING, Ordering::SeqCst);
        wake_all_u32_raw(state_a);
        return TH_WAKE_CLOSING;
    }
    let raw_r: u32 =
        atomic_swap_at::<u32>(base.wrapping_add(TH_OFF_USER_WAKE_R), 0, Ordering::AcqRel);
    let raw_w: u32 = atomic_swap_at::<u32>(
        base.wrapping_add(TH_OFF_USER_WAKE_CLOSE_W),
        0,
        Ordering::AcqRel,
    );
    let raw_uw: u32 =
        atomic_swap_at::<u32>(base.wrapping_add(TH_OFF_USER_WATCHED), 0, Ordering::AcqRel);
    atomic_store_at::<u32>(
        base.wrapping_add(TH_OFF_USER_WAKE_PENDING),
        0,
        Ordering::SeqCst,
    );
    if target_os() as u8 == 1 {
        let raw_kq: u32 = atomic_load_at::<u32>(base.wrapping_add(TH_OFF_KQ), Ordering::Relaxed);
        if raw_kq != 0 && raw_uw != 0 {
            {
                let change: Kevent64 = Kevent64 {
                    ident: raw_uw.wrapping_sub(1) as u64,
                    filter: EVFILT_READ,
                    flags: EV_DELETE,
                    fflags: 0,
                    data: 0,
                    udata: 0,
                    ext: [0u64; 2],
                };
                let mut receipt: Kevent64 = Kevent64 {
                    ident: 0,
                    filter: 0,
                    flags: 0,
                    fflags: 0,
                    data: 0,
                    udata: 0,
                    ext: [0u64; 2],
                };
                let _ = match sys::kevent64_one(
                    raw_kq.wrapping_sub(1) as i32,
                    change,
                    1,
                    &mut receipt,
                    0,
                    0,
                    None,
                ) {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
            }
        }
    }
    {
        if raw_r != 0 {
            let _ = sys::close(raw_r.wrapping_sub(1) as i32);
        }
        if raw_w != 0 {
            let _ = sys::close(raw_w.wrapping_sub(1) as i32);
        }
    }
    atomic_store_at::<u32>(state_a, TH_WAKE_CLOSED, Ordering::SeqCst);
    wake_all_u32_raw(state_a);
    TH_WAKE_FINISHED
}

pub fn th_wake_close_drain(base: u64) {
    if target_os() as u8 >= 2 {
        return;
    }
    let state_a: u64 = base.wrapping_add(TH_OFF_USER_WAKE_STATE);
    {
        loop {
            let st: u32 = atomic_load_at::<u32>(state_a, Ordering::Acquire);
            if st == TH_WAKE_BUSY {
                park_u32_raw(state_a, TH_WAKE_BUSY);
                continue;
            }
            if st != TH_WAKE_CLOSING {
                return;
            }
            if atomic_load_at::<u32>(
                base.wrapping_add(TH_OFF_USER_WAKE_IN_FLIGHT),
                Ordering::SeqCst,
            ) != 0
            {
                let _ = sys::yield_now();
                continue;
            }
            let res: u32 = term_wake_close_finish();
            if res == TH_WAKE_BUSY {
                park_u32_raw(state_a, TH_WAKE_BUSY);
            } else if res == TH_WAKE_CLOSING {
                let _ = sys::yield_now();
            } else {
                return;
            }
        }
    }
}

/// Opens the single-owner cross-thread wake pipe (isolated from `SIGWINCH`). Serialized with
/// concurrent [[std.os.term_wake_open]] and [[std.os.term_wake_close]] calls via
/// `TH_OFF_USER_WAKE_STATE` (cooperatively finishing any in-progress or budget-aborted close).
/// Wait, leave, and abort (`term_wait_ex*`, [[std.os.term_leave]], [[std.os.term_abort]]) remain
/// under the single-owner contract; this call is neither async-signal-safe nor `fork(2)`-safe.
/// Returns `(handle, 0)` with an unforgeable
/// [[std.os.TermWakeHandle]] on success, or `(inert, -errno)` on failure (`-EBUSY` if already open,
/// `-ENOSYS` on non-POSIX).
pub fn term_wake_open() -> (TermWakeHandle, i32) {
    if target_os() as u8 >= 2 {
        return (TermWakeHandle::inert(), libc::ENOSYS.wrapping_neg());
    }
    // Keep `blood_term_wake` rooted for `term.TermWakeSys.wake`.
    {
        if false {
            let _ = th_wake(0);
        }
    }
    let base: u64 = th_ensure_state();
    if base == 0 {
        return (TermWakeHandle::inert(), libc::ENOMEM.wrapping_neg());
    }
    let state_a: u64 = base.wrapping_add(TH_OFF_USER_WAKE_STATE);
    loop {
        let st: u32 = atomic_load_at::<u32>(state_a, Ordering::Acquire);
        if st == TH_WAKE_OPEN {
            return (TermWakeHandle::inert(), libc::EBUSY.wrapping_neg());
        }
        if st == TH_WAKE_CLOSING {
            th_wake_close_drain(base);
            continue;
        }
        if st == TH_WAKE_BUSY {
            park_u32_raw(state_a, TH_WAKE_BUSY);
            continue;
        }
        let (gen_, err, seen): (u64, i32, u32) = term_wake_open_commit();
        if gen_ != 0 {
            return (TermWakeHandle { gen_ }, 0);
        }
        if err != 0 {
            return (TermWakeHandle::inert(), err);
        }
        if seen == TH_WAKE_OPEN {
            return (TermWakeHandle::inert(), libc::EBUSY.wrapping_neg());
        }
        if seen == TH_WAKE_CLOSING {
            th_wake_close_drain(base);
        } else if seen == TH_WAKE_BUSY {
            park_u32_raw(state_a, TH_WAKE_BUSY);
        }
    }
}

/// Closes the cross-thread wake pipe after draining every concurrent [[th_wake]] call
/// so no late writer can touch a reused descriptor or raise `SIGPIPE`. Serialized with
/// concurrent [[std.os.term_wake_open]] and [[std.os.term_wake_close]] calls via
/// `TH_OFF_USER_WAKE_STATE` (and completes any prior budget-aborted close). Wait, leave, and abort
/// (`term_wait_ex*`, [[std.os.term_leave]], [[std.os.term_abort]]) remain under the single-owner
/// contract; this call is neither async-signal-safe nor `fork(2)`-safe.
pub fn term_wake_close() -> i32 {
    if target_os() as u8 >= 2 {
        return 0;
    }
    let base: u64 = th_get_state();
    if base == 0 {
        return 0;
    }
    let state_a: u64 = base.wrapping_add(TH_OFF_USER_WAKE_STATE);
    loop {
        let st: u32 = term_wake_close_begin();
        if st == TH_WAKE_CLOSED {
            return 0;
        }
        if st == TH_WAKE_BUSY {
            park_u32_raw(state_a, TH_WAKE_BUSY);
            continue;
        }
        if st == TH_WAKE_OPEN {
            continue;
        }
        th_wake_close_drain(base);
        return 0;
    }
}

/// Lock-free, async-signal-safe, 1-bit coalesced wake hook for [[std.os.term_wait_ex]], bound
/// by `pkg/terminal`'s `term.TermWakeSys.wake` (`= "blood_term_wake"`). Ignores stale or zero
/// generations and is safe concurrently with [[std.os.term_wake_close]]. Returns `0` immediately
/// when `gen == 0`, when `ROOT_TERM_STATE == 0`, or on non-POSIX targets.
pub fn th_wake(gen_: u64) -> i32 {
    if target_os() as u8 != 0 {
        if target_os() as u8 != 1 {
            return 0;
        }
    }
    if gen_ == 0 {
        return 0;
    }
    let base: u64 = atomic_load_at::<u64>(
        rt_root_addr::<RtRoot>().wrapping_add(ROOT_TERM_STATE),
        Ordering::Acquire,
    );
    if base == 0 {
        return 0;
    }
    let errno_ptr: Option<ThErrnoPtr> = if target_os() as u8 == 0 {
        sys::linux_errno()
    } else if target_os() as u8 == 1 {
        sys::darwin_errno()
    } else {
        None
    };
    let errno_addr: u64 = match errno_ptr {
        Some(p) => p.addr,
        None => 0,
    };
    let saved: u32 = if errno_addr != 0 {
        atomic_load_at::<u32>(errno_addr, Ordering::Relaxed)
    } else {
        0
    };
    let _ = atomic_fetch_add_at::<u32>(
        base.wrapping_add(TH_OFF_USER_WAKE_IN_FLIGHT),
        1,
        Ordering::SeqCst,
    );
    let raw_fd: u32 =
        atomic_load_at::<u32>(base.wrapping_add(TH_OFF_USER_WAKE_W), Ordering::SeqCst);
    let cur: u64 = atomic_load_at::<u64>(base.wrapping_add(TH_OFF_USER_WAKE_GEN), Ordering::SeqCst);
    if raw_fd != 0
        && cur == gen_
        && atomic_swap_at::<u32>(
            base.wrapping_add(TH_OFF_USER_WAKE_PENDING),
            1,
            Ordering::SeqCst,
        ) == 0
    {
        let fd: i32 = raw_fd.wrapping_sub(1) as i32;
        loop {
            let wrote: i64 = sys::write_byte(fd, ThByte { value: 1 }, 1);
            if wrote >= 0 {
                break;
            }
            let code: i32 = if errno_addr != 0 {
                atomic_load_at::<u32>(errno_addr, Ordering::Relaxed) as i32
            } else {
                0
            };
            if code != libc::EINTR {
                break;
            }
        }
    }
    let _ = atomic_fetch_sub_at::<u32>(
        base.wrapping_add(TH_OFF_USER_WAKE_IN_FLIGHT),
        1,
        Ordering::SeqCst,
    );
    if errno_addr != 0 {
        atomic_store_at::<u32>(errno_addr, saved, Ordering::Relaxed);
    }
    0
}

/// Restores the saved `SIGWINCH` disposition, drains any in-flight `SIGWINCH` handler before
/// closing the wake pipe, drops the cached Darwin `kqueue`, and flushes unread input if `input`
/// refers to a terminal. Single-owner teardown: callers must serialize this call with
/// [[std.os.term_enter]], waits (`term_wait*`), wake-pipe lifecycle ([[std.os.term_wake_open]],
/// [[std.os.term_wake_close]], [[std.rt.term_wake_close_finish]]), and each other (on Darwin,
/// `TH_OFF_KQ` teardown closes the cached `kqueue` outside `th_unwatch_size`'s state CAS while
/// `term_wake_close_finish` issues `EV_DELETE` on it); it neither waits on nor joins an in-progress
/// `BUSY`/`CLOSING` resize-watch transition.
pub fn term_leave(input: i32) -> i32 {
    if target_os() as u8 >= 2 {
        return 0;
    }
    {
        let base: u64 = th_get_state();
        if base != 0 {
            th_unwatch_size(base);
            if target_os() as u8 == 1 {
                let kq: i32 = th_get_fd(base, TH_OFF_KQ);
                th_close_and_reset_kq(base, kq);
                th_store_u32(base, TH_OFF_KQ_REFUSED, 0);
            }
        }
        if input >= 0 && sys::isatty(input) != 0 {
            let _ = sys::tcflush(input, TH_TCIFLUSH);
        }
    }
    0
}

/// Entry rollback: releases `SIGWINCH`/wake/kqueue state and delegates bounded abnormal-exit
/// rollback through [[std.os.TermExitBridge]]. Single-owner teardown: callers must serialize
/// this call with [[std.os.term_enter]], waits (`term_wait*`), wake-pipe lifecycle
/// ([[std.os.term_wake_open]], [[std.os.term_wake_close]], [[std.rt.term_wake_close_finish]]), and
/// each other (on Darwin, `TH_OFF_KQ` teardown closes the cached `kqueue` outside
/// `th_unwatch_size`'s state CAS while `term_wake_close_finish` issues `EV_DELETE` on it); it
/// neither waits on nor joins an in-progress `BUSY`/`CLOSING` resize-watch transition.
pub fn term_abort() -> i32 {
    if target_os() as u8 >= 2 {
        return 0;
    }
    let _ = term_leave(-1);
    term_exit_bridge::abort_enter()
}

/// Verifies both descriptors are TTYs, enters raw mode via [[std.os.TermExitBridge]], and
/// installs the `SIGWINCH` wake pipe (rolling back via [[std.os.term_abort]] on failure).
/// When `th_watch_size` returns `EBUSY`, calls `TermExitBridge.abort_enter()` alone instead
/// of `std.os.term_abort()` so it does not tear down an active owner's watch pipe; other
/// non-zero errors still call `std.os.term_abort()`.
pub fn term_enter(input: i32, output: i32) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    let both_tty: bool = { sys::isatty(input) != 0 && sys::isatty(output) != 0 };
    if !both_tty {
        return -TH_ENOTTY;
    }
    let raw_err: i32 = term_exit_bridge::enter_raw(input, output);
    if raw_err != 0 {
        return -raw_err;
    }
    let base: u64 = th_ensure_state();
    if base == 0 {
        let _ = term_abort();
        return -libc::ENOMEM;
    }
    let err: i32 = th_watch_size(base);
    if err == libc::EBUSY {
        let _ = term_exit_bridge::abort_enter();
    } else if err != 0 {
        let _ = term_abort();
    }
    -err
}

pub fn th_poll_once(batch: &mut PollBatch, timeout_ms: i32) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    match sys::libc_poll(batch, CNfds::from_u64(1), timeout_ms) {
        Ok(v) => v,
        Err(Errno { code }) => -code,
    }
}

/// Single-descriptor POSIX `poll(2)` returning the ready count (`>= 0`) or `-errno`.
/// Blocking calls (`timeout_ms != 0`) hand off the caller's runnable token via
/// [[enter_blocking]] and slice by [[pool_host_wait_slice_ns]] when no rescue thread is active.
pub fn term_poll(fd: i32, events: i16, timeout_ms: i32) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    let mut batch: PollBatch = poll_batch(fd, events);
    if timeout_ms == 0 {
        return th_poll_once(&mut batch, 0);
    }
    let tok: BlockToken = enter_blocking(BlockKind::Syscall);
    let result = (|| {
        if pool_host_wait_slice_ns() == 0 {
            return th_poll_once(&mut batch, timeout_ms);
        }
        if timeout_ms < 0 {
            loop {
                let s: u64 = pool_host_wait_slice_ns();
                let cap: i32 = if s == 0 {
                    -1
                } else {
                    th_ns_to_poll_ms(th_clamp_ns_i64(s))
                };
                let rc: i32 = th_poll_once(&mut batch, cap);
                if rc != 0 || cap < 0 {
                    return rc;
                }
                pool_block_hint();
            }
        }
        let budget_ms: u64 = timeout_ms as u64;
        let deadline: u64 = add_sat_u64(monotonic_ns(), budget_ms * TH_NS_PER_MS as u64);
        {
            let (mut polled, mut rem_left_ms): (bool, u64) = (false, budget_ms);
            loop {
                let s: u64 = pool_host_wait_slice_ns();
                let now: u64 = monotonic_ns();
                let clock_rem: u64 = if now >= deadline { 0 } else { deadline - now };
                let clock_ms: u64 = if clock_rem == 0 {
                    0
                } else {
                    th_ns_to_poll_ms(th_clamp_ns_i64(clock_rem)) as u64
                };
                let rem_ms: u64 = if clock_ms < rem_left_ms {
                    clock_ms
                } else {
                    rem_left_ms
                };
                if rem_ms == 0 {
                    return if polled {
                        0
                    } else {
                        th_poll_once(&mut batch, 0)
                    };
                }
                let left_ms: i32 = rem_ms as i32;
                let step: i32 = if s != 0 {
                    let cap: i32 = th_ns_to_poll_ms(th_clamp_ns_i64(s));
                    if cap < left_ms { cap } else { left_ms }
                } else {
                    left_ms
                };
                let rc: i32 = th_poll_once(&mut batch, step);
                if rc != 0 {
                    return rc;
                }
                if step < left_ms {
                    pool_block_hint();
                    {
                        (polled, rem_left_ms) = (true, sub_sat_u64(rem_left_ms, step as u64));
                        continue;
                    };
                }
                return 0;
            }
        }
    })();
    exit_blocking(tok);
    result
}

/// Waits up to `ns` nanoseconds (`< 0` forever, `0` poll once) for input on `fd` or a window-size
/// change/resume tied to `(owner_in, owner_out)`.
pub fn term_wait_for(fd: i32, owner_in: i32, owner_out: i32, ns: i64) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    if fd < 0 {
        return -libc::EBADF;
    }
    th_wait_inner(fd, -1, false, owner_in, owner_out, ns)
}

/// Waits up to `ns` nanoseconds for input on `fd` or a window-size change/resume.
pub fn term_wait(fd: i32, ns: i64) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    if fd < 0 {
        return -libc::EBADF;
    }
    th_wait_inner(fd, -1, false, -1, -1, ns)
}

/// Extended wait covering optional `fd`, `SIGWINCH`, the user-wake pipe, and optional `extra_fd`,
/// tied to `(owner_in, owner_out)`.
pub fn term_wait_ex_for(fd: i32, extra_fd: i32, owner_in: i32, owner_out: i32, ns: i64) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    let base: u64 = th_get_state();
    let user_r: i32 = if base != 0 {
        th_get_fd_acq(base, TH_OFF_USER_WAKE_R)
    } else {
        -1
    };
    let wake_r: i32 = if base != 0 {
        th_get_fd(base, TH_OFF_WAKE_R)
    } else {
        -1
    };
    if fd < 0 && extra_fd < 0 && user_r < 0 && wake_r < 0 {
        return -libc::EBADF;
    }
    th_wait_inner(fd, extra_fd, true, owner_in, owner_out, ns)
}

/// Extended wait covering optional `fd`, `SIGWINCH`, the user-wake pipe, and optional `extra_fd`.
pub fn term_wait_ex(fd: i32, extra_fd: i32, ns: i64) -> i32 {
    if target_os() as u8 >= 2 {
        return -libc::ENOSYS;
    }
    let base: u64 = th_get_state();
    let user_r: i32 = if base != 0 {
        th_get_fd_acq(base, TH_OFF_USER_WAKE_R)
    } else {
        -1
    };
    let wake_r: i32 = if base != 0 {
        th_get_fd(base, TH_OFF_WAKE_R)
    } else {
        -1
    };
    if fd < 0 && extra_fd < 0 && user_r < 0 && wake_r < 0 {
        return -libc::EBADF;
    }
    th_wait_inner(fd, extra_fd, true, -1, -1, ns)
}

/// Queries `fd` for visible character-cell (and POSIX pixel) dimensions: `TIOCGWINSZ` (retrying
/// `EINTR`) on POSIX, and `GetConsoleScreenBufferInfo` (`srWindow`; `CONOUT$` for validated
/// console input handles, zero pixels) on Windows. Fails `std.os.Errno` (`ENOSYS` on Wasm; on
/// Windows, `EBADF`, `EACCES` for console handles without read access, `ENOTTY`, or `EIO` for
/// negative or inverted `srWindow` coordinates; on POSIX, the underlying `errno`).
pub fn term_winsize(fd: i32) -> Result<Winsize, Errno> {
    if matches!(target_os(), Os::Windows) {
        return win_tty_winsize(fd);
    }
    if target_os() as u8 >= 2 {
        return Err(Errno { code: libc::ENOSYS });
    }
    let mut val: SockValue = SockValue { bytes: [0u8; 128] };
    Ok(loop {
        let got: Attempt<Winsize> = match 'try_2: {
            let _ = match sys::libc_ioctl(fd, TIOCGWINSZ, &mut val) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Attempt::Done(th_unpack_winsize(val)))
        } {
            Ok(v) => v,
            Err(Errno { code }) => interrupted(code),
        };
        if let Some(ws) = settle(got)? {
            break ws;
        } else {
            continue;
        }
    })
}

/// Single non-retrying write with thread-local `SIGPIPE` blocking and draining (delegating owned
/// terminal descriptors through [[std.os.TermExitBridge]]). Returns bytes written or `-errno`.
pub fn term_write_once(fd: i32, buf: &[u8]) -> i64 {
    if target_os() as u8 >= 2 {
        return -(libc::ENOSYS as i64);
    }
    if buf.is_empty() {
        return 0;
    }
    if fd < 0 || th_slice_ptr(buf) == 0 {
        return -(libc::EBADF as i64);
    }
    let (owned_rc, handled) = term_exit_bridge::write_owned_once(fd, buf);
    if handled != 0 {
        return owned_rc;
    }
    {
        let set: SigSet = SigSet {
            words: [TH_SIGPIPE_BIT, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        };
        let mut old: SigSet = SigSet { words: [0u64; 16] };
        let mut pending: SigSet = SigSet { words: [0u64; 16] };
        let blocked: bool = sys::pthread_sigmask(SIG_BLOCK, set, &mut old) == 0;
        let had: bool = blocked
            && sys::sigpending(&mut pending) == 0
            && (pending.words[0] & TH_SIGPIPE_BIT) != 0;
        let n: i64 = sys::write_raw(fd, buf);
        let saved: i32 = if n < 0 { th_read_errno() } else { 0 };
        if blocked {
            th_drain_sigpipe(
                set,
                had,
                saved == libc::EPIPE,
                n > 0 && (n as u64) < buf.len() as u64,
            );
            let mut dummy: SigSet = SigSet { words: [0u64; 16] };
            let _ = sys::pthread_sigmask(SIG_SETMASK, old, &mut dummy);
        }
        if n < 0 { -(saved as i64) } else { n }
    }
}

/// Single non-retrying read (delegating owned terminal descriptors through
/// [[std.os.TermExitBridge]]). Returns bytes read or `-errno` (falling back to `-EIO` if `errno == 0`).
pub fn term_read_once(fd: i32, buf: &mut [u8]) -> i64 {
    if target_os() as u8 >= 2 {
        return -(libc::ENOSYS as i64);
    }
    if buf.is_empty() {
        return 0;
    }
    if fd < 0 || th_slice_ptr(buf) == 0 {
        return -(libc::EBADF as i64);
    }
    let (owned_rc, handled) = term_exit_bridge::read_owned_once(fd, buf);
    if handled != 0 {
        return owned_rc;
    }
    {
        let n: i64 = sys::read_raw(fd, buf);
        if n < 0 {
            let saved: i32 = th_read_errno();
            let code: i32 = if saved == libc::EAGAIN {
                libc::EAGAIN
            } else if saved != 0 {
                saved
            } else {
                libc::EIO
            };
            return -(code as i64);
        }
        n
    }
}
