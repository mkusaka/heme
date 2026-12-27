//! What the translated files need of the system: the C functions that Blood binds with `extern service`, and the
//! operations of `std.rt` on raw addresses. Written by hand.
//!
//! # Addresses
//!
//! Blood keeps this state in mapped blocks and passes them as `u64`. Every address that reaches this file is one of: a
//! block of [`mmap`] or [`rt_alloc_host`] with an offset below its size, the static `ROOT`, `errno`, the context of a
//! running signal handler, or the start of a slice that the caller still borrows. Blocks of `mmap` are never unmapped
//! once they are published. The module exports nothing that takes an address.
use super::*;
use std::ptr::with_exposed_provenance_mut as at;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64};

// ---- std.rt on addresses ----

/// The block that `std.rt` keeps for a process (`RtRoot`, 1024 bytes). Only two of its fields are used here.
static ROOT: [AtomicU64; 128] = [const { AtomicU64::new(0) }; 128];
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const ROOT_BYTES: u64 = size_of::<[AtomicU64; 128]>() as u64;

pub fn rt_root_addr<T>() -> u64 {
    ROOT.as_ptr().expose_provenance() as u64
}

/// An integer that can be used atomically at an address.
pub trait Word: Copy {
    fn load(addr: u64, o: Ordering) -> Self;
    fn store(addr: u64, v: Self, o: Ordering);
    fn swap(addr: u64, v: Self, o: Ordering) -> Self;
    fn cas(addr: u64, from: Self, to: Self, ok: Ordering, no: Ordering) -> (Self, bool);
    fn sub(addr: u64, v: Self, o: Ordering) -> Self;
}
macro_rules! word {
    ($t:ty, $a:ty) => {
        impl Word for $t {
            #[inline(always)]
            fn load(addr: u64, o: Ordering) -> $t {
                // SAFETY: a live, aligned address (see the module).
                unsafe { <$a>::from_ptr(at(addr as usize)) }.load(o)
            }
            #[inline(always)]
            fn store(addr: u64, v: $t, o: Ordering) {
                // SAFETY: a live, aligned address (see the module).
                unsafe { <$a>::from_ptr(at(addr as usize)) }.store(v, o)
            }
            #[inline(always)]
            fn swap(addr: u64, v: $t, o: Ordering) -> $t {
                // SAFETY: a live, aligned address (see the module).
                unsafe { <$a>::from_ptr(at(addr as usize)) }.swap(v, o)
            }
            #[inline(always)]
            fn cas(addr: u64, from: $t, to: $t, ok: Ordering, no: Ordering) -> ($t, bool) {
                // SAFETY: a live, aligned address (see the module).
                match unsafe { <$a>::from_ptr(at(addr as usize)) }
                    .compare_exchange(from, to, ok, no)
                {
                    Ok(v) => (v, true),
                    Err(v) => (v, false),
                }
            }
            #[inline(always)]
            fn sub(addr: u64, v: $t, o: Ordering) -> $t {
                // SAFETY: a live, aligned address (see the module).
                unsafe { <$a>::from_ptr(at(addr as usize)) }.fetch_sub(v, o)
            }
        }
    };
}
word!(i32, AtomicI32);
word!(u32, AtomicU32);
word!(u64, AtomicU64);

#[inline(always)]
pub fn atomic_load_at<T: Word>(addr: u64, o: Ordering) -> T {
    T::load(addr, o)
}
#[inline(always)]
pub fn atomic_store_at<T: Word>(addr: u64, v: T, o: Ordering) {
    T::store(addr, v, o)
}
#[inline(always)]
pub fn atomic_swap_at<T: Word>(addr: u64, v: T, o: Ordering) -> T {
    T::swap(addr, v, o)
}
/// Answers what was there, and whether it was `from` and has been replaced.
#[inline(always)]
pub fn atomic_cas_at<T: Word>(addr: u64, from: T, to: T, ok: Ordering, no: Ordering) -> (T, bool) {
    T::cas(addr, from, to, ok, no)
}
#[inline(always)]
pub fn atomic_fetch_sub_at<T: Word>(addr: u64, v: T, o: Ordering) -> T {
    T::sub(addr, v, o)
}

#[inline(always)]
pub fn rt_load_u64(base: u64, off: u64) -> u64 {
    // SAFETY: 8 readable bytes (see the module); no alignment is needed.
    unsafe { at::<u64>((base + off) as usize).read_unaligned() }
}
#[inline(always)]
pub fn rt_store_u64(base: u64, off: u64, v: u64) {
    // SAFETY: 8 writable bytes (see the module); no alignment is needed.
    unsafe { at::<u64>((base + off) as usize).write_unaligned(v) }
}
#[inline(always)]
pub fn rt_load_u8(base: u64, off: u64) -> u8 {
    // SAFETY: a readable byte (see the module).
    unsafe { at::<u8>((base + off) as usize).read() }
}
#[inline(always)]
pub fn rt_store_u8(base: u64, off: u64, v: u8) {
    // SAFETY: a writable byte (see the module).
    unsafe { at::<u8>((base + off) as usize).write(v) }
}
pub fn rt_alloc_host(bytes: u64) -> u64 {
    // SAFETY: any size is allowed; the caller tests for 0.
    unsafe { libc::malloc(bytes as usize) }.expose_provenance() as u64
}
pub fn rt_free_host(addr: u64) {
    // SAFETY: `addr` came from `rt_alloc_host` and is freed once.
    unsafe { libc::free(at(addr as usize)) }
}

// ---- waiting on a word ----

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn __ulock_wait(op: u32, addr: *mut libc::c_void, value: u64, timeout_us: u32) -> i32;
    fn __ulock_wake(op: u32, addr: *mut libc::c_void, value: u64) -> i32;
}
/// Sleeps while the word at `addr` is `expected`. May return for no reason.
pub fn park_u32_raw(addr: u64, expected: u32) {
    let tok = enter_blocking(BlockKind::Syscall);
    #[cfg(target_os = "macos")]
    // SAFETY: a live word (see the module). 1 is UL_COMPARE_AND_WAIT; a timeout of 0 is none.
    unsafe {
        __ulock_wait(1, at(addr as usize), u64::from(expected), 0);
    }
    #[cfg(target_os = "linux")]
    // SAFETY: a live word (see the module), and no timeout.
    unsafe {
        libc::syscall(
            libc::SYS_futex,
            at::<u32>(addr as usize),
            libc::FUTEX_WAIT | libc::FUTEX_PRIVATE_FLAG,
            expected,
            std::ptr::null::<libc::timespec>(),
        );
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    if atomic_load_at::<u32>(addr, Ordering::Acquire) == expected {
        std::thread::sleep(std::time::Duration::from_micros(100));
    }
    exit_blocking(tok);
}
fn wake(addr: u64, all: bool) {
    #[cfg(target_os = "macos")]
    // SAFETY: only the address is used. 0x100 is ULF_WAKE_ALL.
    unsafe {
        __ulock_wake(if all { 0x101 } else { 1 }, at(addr as usize), 0);
    }
    #[cfg(target_os = "linux")]
    // SAFETY: only the address is used.
    unsafe {
        libc::syscall(
            libc::SYS_futex,
            at::<u32>(addr as usize),
            libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG,
            if all { i32::MAX } else { 1 },
        );
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = (addr, all);
}
pub fn wake_one_u32_raw(addr: u64) {
    wake(addr, false)
}
pub fn wake_all_u32_raw(addr: u64) {
    wake(addr, true)
}

// ---- the task pool ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Syscall,
}
/// Whether this thread gave its place in the pool away.
pub struct BlockToken(bool);
/// Lets another task of the pool run while this thread waits in the system.
pub fn enter_blocking(_: BlockKind) -> BlockToken {
    BlockToken(crate::pool::enter_blocking())
}
pub fn exit_blocking(tok: BlockToken) {
    crate::pool::exit_blocking(tok.0)
}
/// 0: a wait need not be cut into slices. Blood does that for a pool whose rescue thread is not running; the pool here
/// starts a thread for a queued task when a place is given away.
pub fn pool_host_wait_slice_ns() -> u64 {
    0
}

// ---- C functions ----

pub fn errno_ptr() -> *mut i32 {
    #[cfg(any(target_os = "macos", target_os = "freebsd", target_os = "dragonfly"))]
    // SAFETY: no arguments; the address of this thread's `errno`.
    return unsafe { libc::__error() };
    #[cfg(any(target_os = "netbsd", target_os = "openbsd"))]
    // SAFETY: as above.
    return unsafe { libc::__errno() };
    #[cfg(not(any(
        target_os = "macos",
        target_os = "freebsd",
        target_os = "dragonfly",
        target_os = "netbsd",
        target_os = "openbsd"
    )))]
    // SAFETY: no arguments; the address of this thread's `errno`.
    return unsafe { libc::__errno_location() };
}
fn failed() -> Errno {
    // SAFETY: this thread's `errno`.
    let code = unsafe { *errno_ptr() };
    Errno { code }
}
/// The answer of a call, or its `errno` for -1.
fn res(rc: i32) -> Result<i32, Errno> {
    if rc == -1 { Err(failed()) } else { Ok(rc) }
}
pub fn rt_posix_errno(fallback: i32) -> i32 {
    let e = failed().code;
    if e != 0 { e } else { fallback }
}
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
pub fn close(fd: i32) -> i32 {
    // SAFETY: takes an integer.
    unsafe { libc::close(fd) }
}
#[cfg(target_os = "linux")]
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
pub fn ppoll(
    b: &mut PollBatch,
    n: CNfds,
    timeout: Option<Timespec>,
    mask: Option<SigSet>,
) -> Result<i32, Errno> {
    let n = (n.bits as u64).min(b.items.len() as u64);
    let t = timeout
        .as_ref()
        .map_or(std::ptr::null(), |t| (&raw const *t).cast());
    let m = mask
        .as_ref()
        .map_or(std::ptr::null(), |m| (&raw const *m).cast());
    // SAFETY: `n` entries of `b`, and structures with the layouts of C that outlive the call.
    res(unsafe { libc::ppoll(b.items.as_mut_ptr().cast(), n as libc::nfds_t, t, m) })
}
#[cfg(not(target_os = "linux"))]
#[allow(dead_code, reason = "macOS does not use it")]
pub fn ppoll(
    _: &mut PollBatch,
    _: CNfds,
    _: Option<Timespec>,
    _: Option<SigSet>,
) -> Result<i32, Errno> {
    Err(Errno { code: libc::ENOSYS })
}
const _: () = assert!(
    size_of::<libc::termios>() <= size_of::<TtyMode>()
        && size_of::<libc::sigset_t>() <= size_of::<SigSet>()
);
fn sigaction<T>(sig: i32, act: Option<T>, old: &mut T) -> i32 {
    let act = act
        .as_ref()
        .map_or(std::ptr::null(), |a| (&raw const *a).cast());
    // SAFETY: both have the layout of this system's `struct sigaction`; a handler in `act` is one of this module or
    // was read from the system.
    unsafe { libc::sigaction(sig, act, (&raw mut *old).cast()) }
}
#[cfg(target_os = "macos")]
const _: () = assert!(size_of::<libc::sigaction>() == size_of::<DarwinSigaction>());
#[cfg(target_os = "linux")]
const _: () = assert!(size_of::<libc::sigaction>() == size_of::<LinuxSigaction>());
pub fn c_linux_sigaction(sig: i32, act: Option<LinuxSigaction>, old: &mut LinuxSigaction) -> i32 {
    if cfg!(target_os = "linux") {
        sigaction(sig, act, old)
    } else {
        -1
    }
}
#[cfg(target_os = "linux")]
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
pub fn sigtimedwait(set: SigSet, _info: u64, timeout: Timespec) -> i32 {
    // SAFETY: structures with the layouts of C, and no place for the details of the signal.
    unsafe {
        libc::sigtimedwait(
            (&raw const set).cast(),
            std::ptr::null_mut(),
            (&raw const timeout).cast(),
        )
    }
}
#[cfg(not(target_os = "linux"))]
#[allow(dead_code, reason = "macOS does not use it")]
pub fn sigtimedwait(_: SigSet, _: u64, _: Timespec) -> i32 {
    -1
}
pub fn ioctl_sock(fd: i32, request: u64, value: &mut SockValue) -> i32 {
    // SAFETY: the requests used here write 4 or 8 bytes, and `value` has 128.
    unsafe { libc::ioctl(fd, request as _, &raw mut *value) }
}
pub fn libc_ioctl(fd: i32, request: u64, value: &mut SockValue) -> Result<i32, Errno> {
    res(ioctl_sock(fd, request, value))
}
#[cfg(target_os = "macos")]
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
fn kevent64(
    kq: i32,
    ch: &[Kevent64],
    n: i32,
    ev: &mut [Kevent64],
    max: i32,
    flags: u32,
    timeout: Option<Timespec>,
) -> Result<i32, Errno> {
    let t = timeout
        .as_ref()
        .map_or(std::ptr::null(), |t| (&raw const *t).cast());
    let (n, max) = (n.min(ch.len() as i32), max.min(ev.len() as i32));
    // SAFETY: `n` changes and room for `max` events, in the layout of `struct kevent64_s`.
    res(unsafe {
        libc::kevent64(
            kq,
            ch.as_ptr().cast(),
            n,
            ev.as_mut_ptr().cast(),
            max,
            flags,
            t,
        )
    })
}
#[cfg(target_os = "macos")]
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
pub fn kqueue() -> Result<i32, Errno> {
    // SAFETY: no arguments.
    res(unsafe { libc::kqueue() })
}
#[cfg(not(target_os = "macos"))]
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
fn kevent64(
    _: i32,
    _: &[Kevent64],
    _: i32,
    _: &mut [Kevent64],
    _: i32,
    _: u32,
    _: Option<Timespec>,
) -> Result<i32, Errno> {
    Err(Errno { code: libc::ENOSYS })
}
#[cfg(not(target_os = "macos"))]
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
pub fn kqueue() -> Result<i32, Errno> {
    Err(Errno { code: libc::ENOSYS })
}

// ---- handlers and the parts that are not on these systems ----

/// The address of a C function.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
pub struct CFn(pub u64);
pub fn win_tty_winsize(_: i32) -> Result<Winsize, Errno> {
    Err(Errno { code: libc::ENOSYS })
}

// ---- two functions of std/rt/linux_sigaction.blood that pass a C function as a value, which the converter cannot ----

fn raw_sigaction(sig: i32, act: Option<LinuxSigaction>, old: &mut LinuxSigaction) -> i32 {
    if linux() {
        c_linux_sigaction(sig, act, old)
    } else {
        -1
    }
}
pub fn linux_sigaction(signo: i32, act: Option<LinuxSigaction>, old: &mut LinuxSigaction) -> i32 {
    if !linux() {
        return -1;
    }
    let cached = linux_sigaction_abi_load();
    let mut next = cached;
    let rc = linux_sigaction_core(&mut next, signo, act, old, raw_sigaction);
    if cached == LINUX_SA_ABI_UNKNOWN && next != LINUX_SA_ABI_UNKNOWN {
        linux_sigaction_abi_publish(next);
    }
    rc
}
