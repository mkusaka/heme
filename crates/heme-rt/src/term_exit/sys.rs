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
    fn add(addr: u64, v: Self, o: Ordering) -> Self;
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
            fn add(addr: u64, v: $t, o: Ordering) -> $t {
                // SAFETY: a live, aligned address (see the module).
                unsafe { <$a>::from_ptr(at(addr as usize)) }.fetch_add(v, o)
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
pub fn atomic_fetch_add_at<T: Word>(addr: u64, v: T, o: Ordering) -> T {
    T::add(addr, v, o)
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
/// The address of the bytes, which the caller keeps borrowed while it uses it. 0 for none, as in Blood.
pub fn te_slice_ptr(s: &[u8]) -> u64 {
    if s.is_empty() {
        0
    } else {
        s.as_ptr().expose_provenance() as u64
    }
}
/// The same for a buffer that a call fills.
pub fn te_slice_mut_ptr(s: &mut [u8]) -> u64 {
    if s.is_empty() {
        0
    } else {
        s.as_mut_ptr().expose_provenance() as u64
    }
}
pub fn th_slice_ptr(s: &[u8]) -> u64 {
    te_slice_ptr(s)
}
pub fn rt_alloc_host(bytes: u64) -> u64 {
    // SAFETY: any size is allowed; the caller tests for 0.
    unsafe { libc::malloc(bytes as usize) }.expose_provenance() as u64
}
pub fn rt_free_host(addr: u64) {
    // SAFETY: `addr` came from `rt_alloc_host` and is freed once.
    unsafe { libc::free(at(addr as usize)) }
}
pub const PROT_READ: i32 = libc::PROT_READ;
pub const PROT_WRITE: i32 = libc::PROT_WRITE;
pub const MAP_PRIVATE: i32 = libc::MAP_PRIVATE;
pub const MAP_ANON: i32 = libc::MAP_ANON;
pub const MAP_FAILED: u64 = u64::MAX;
pub fn mmap(addr: u64, bytes: u64, prot: i32, flags: i32, fd: i32, off: u64) -> u64 {
    // SAFETY: only called for new anonymous memory.
    unsafe {
        libc::mmap(
            at(addr as usize),
            bytes as usize,
            prot,
            flags,
            fd,
            off as libc::off_t,
        )
    }
    .expose_provenance() as u64
}
pub fn munmap(addr: u64, bytes: u64) -> i32 {
    // SAFETY: a block of `mmap` that lost the race to be published, so nobody else has its address.
    unsafe { libc::munmap(at(addr as usize), bytes as usize) }
}
pub fn monotonic_ns() -> u64 {
    let mut ts = Timespec { sec: 0, nsec: 0 };
    clock_gettime(CLOCK_MONOTONIC, &mut ts);
    ts.sec as u64 * 1_000_000_000 + ts.nsec as u64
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
pub fn pool_block_hint() {}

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
pub fn linux_errno() -> Option<ThErrnoPtr> {
    Some(ThErrnoPtr {
        addr: errno_ptr().expose_provenance() as u64,
    })
}
pub fn darwin_errno() -> Option<ThErrnoPtr> {
    linux_errno()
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
fn ptr(p: Option<TePtr>) -> *mut libc::c_void {
    at(p.map_or(0, |p| p.addr) as usize)
}
pub fn write_ptr(fd: i32, buf: Option<TePtr>, count: u64) -> i64 {
    // SAFETY: `count` readable bytes (see the module).
    unsafe { libc::write(fd, ptr(buf), count as usize) as i64 }
}
pub fn read_ptr(fd: i32, buf: Option<TePtr>, count: u64) -> i64 {
    // SAFETY: `count` writable bytes (see the module).
    unsafe { libc::read(fd, ptr(buf), count as usize) as i64 }
}
pub fn write_byte(fd: i32, byte: ThByte, _one: u64) -> i64 {
    // SAFETY: one readable byte.
    unsafe { libc::write(fd, (&raw const byte.value).cast(), 1) as i64 }
}
pub fn read_raw(fd: i32, buf: &mut [u8]) -> i64 {
    // SAFETY: the slice is writable.
    unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) as i64 }
}
pub fn write_raw(fd: i32, buf: &[u8]) -> i64 {
    // SAFETY: the slice is readable.
    unsafe { libc::write(fd, buf.as_ptr().cast(), buf.len()) as i64 }
}
pub fn close(fd: i32) -> i32 {
    // SAFETY: takes an integer.
    unsafe { libc::close(fd) }
}
pub fn fcntl(fd: i32, cmd: i32, arg: i32) -> i32 {
    // SAFETY: only commands with an integer argument are used.
    unsafe { libc::fcntl(fd, cmd, arg) }
}
pub fn libc_fcntl(fd: i32, cmd: i32, arg: i32) -> Result<i32, Errno> {
    res(fcntl(fd, cmd, arg))
}
pub fn libc_read(fd: i32, buf: &mut [u8]) -> Result<i64, Errno> {
    let n = read_raw(fd, buf);
    if n < 0 { Err(failed()) } else { Ok(n) }
}
pub fn poll_one(pfd: &mut PollFd, _n: CNfds, timeout_ms: i32) -> i32 {
    // SAFETY: one `struct pollfd`, which has the layout of `PollFd`.
    unsafe { libc::poll((&raw mut *pfd).cast(), 1, timeout_ms) }
}
pub fn libc_poll(b: &mut PollBatch, n: CNfds, timeout_ms: i32) -> Result<i32, Errno> {
    let n = (n.bits as u64).min(b.items.len() as u64);
    // SAFETY: `n` entries of `b`.
    res(unsafe { libc::poll(b.items.as_mut_ptr().cast(), n as libc::nfds_t, timeout_ms) })
}
#[cfg(target_os = "linux")]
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
pub fn ppoll(
    _: &mut PollBatch,
    _: CNfds,
    _: Option<Timespec>,
    _: Option<SigSet>,
) -> Result<i32, Errno> {
    Err(Errno { code: libc::ENOSYS })
}
pub fn select_sleep(
    _n: i32,
    _r: Option<TePtr>,
    _w: Option<TePtr>,
    _e: Option<TePtr>,
    tv: &mut TeTimeval,
) -> i32 {
    let null = std::ptr::null_mut();
    // SAFETY: no descriptors, and a `struct timeval`.
    unsafe { libc::select(0, null, null, null, (&raw mut *tv).cast()) }
}
pub fn clock_gettime(clock: i32, ts: &mut Timespec) -> i32 {
    // SAFETY: a `struct timespec`.
    unsafe { libc::clock_gettime(clock as libc::clockid_t, (&raw mut *ts).cast()) }
}
const _: () = assert!(
    size_of::<libc::termios>() <= size_of::<TtyMode>()
        && size_of::<libc::sigset_t>() <= size_of::<SigSet>()
);
pub fn tcgetattr(fd: i32, mode: &mut TtyMode) -> i32 {
    // SAFETY: `TtyMode` has room for a `struct termios`.
    unsafe { libc::tcgetattr(fd, (&raw mut *mode).cast()) }
}
pub fn tcsetattr(fd: i32, action: i32, mode: TtyMode) -> i32 {
    // SAFETY: `mode` came from `tcgetattr` or `cfmakeraw`.
    unsafe { libc::tcsetattr(fd, action, (&raw const mode).cast()) }
}
pub fn cfmakeraw(mode: &mut TtyMode) {
    // SAFETY: a `struct termios`.
    unsafe { libc::cfmakeraw((&raw mut *mode).cast()) }
}
pub fn tcflush(fd: i32, queue: i32) -> i32 {
    // SAFETY: takes integers.
    unsafe { libc::tcflush(fd, queue) }
}
fn speeds(mode: TtyMode) -> (u64, u64) {
    let m = (&raw const mode).cast();
    // SAFETY: a `struct termios`.
    unsafe { (libc::cfgetispeed(m) as u64, libc::cfgetospeed(m) as u64) }
}
pub fn linux_cfgetispeed(mode: TtyMode) -> u32 {
    speeds(mode).0 as u32
}
pub fn linux_cfgetospeed(mode: TtyMode) -> u32 {
    speeds(mode).1 as u32
}
pub fn darwin_cfgetispeed(mode: TtyMode) -> u64 {
    speeds(mode).0
}
pub fn darwin_cfgetospeed(mode: TtyMode) -> u64 {
    speeds(mode).1
}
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
pub fn darwin_sigaction(sig: i32, act: Option<DarwinSigaction>, old: &mut DarwinSigaction) -> i32 {
    if cfg!(target_os = "macos") {
        sigaction(sig, act, old)
    } else {
        -1
    }
}
pub fn proc_darwin_sigaction(
    sig: i32,
    act: Option<DarwinSigaction>,
    old: &mut DarwinSigaction,
) -> Result<i32, Errno> {
    res(darwin_sigaction(sig, act, old))
}
pub fn pthread_sigmask(how: i32, set: SigSet, old: &mut SigSet) -> i32 {
    // SAFETY: `SigSet` has room for a `sigset_t`.
    unsafe { libc::pthread_sigmask(how, (&raw const set).cast(), (&raw mut *old).cast()) }
}
pub fn sigpending(set: &mut SigSet) -> i32 {
    // SAFETY: `SigSet` has room for a `sigset_t`.
    unsafe { libc::sigpending((&raw mut *set).cast()) }
}
#[cfg(target_os = "linux")]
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
pub fn sigtimedwait(_: SigSet, _: u64, _: Timespec) -> i32 {
    -1
}
pub fn sigwait(set: SigSet, sig: &mut i32) -> i32 {
    // SAFETY: `SigSet` has room for a `sigset_t`.
    unsafe { libc::sigwait((&raw const set).cast(), sig) }
}
pub fn pthread_self() -> u64 {
    // SAFETY: no arguments.
    unsafe { libc::pthread_self() as u64 }
}
pub fn raise(sig: i32) -> i32 {
    // SAFETY: takes an integer.
    unsafe { libc::raise(sig) }
}
pub fn kill(pid: i32, sig: i32) -> i32 {
    // SAFETY: takes integers.
    unsafe { libc::kill(pid, sig) }
}
pub fn getpid() -> i32 {
    // SAFETY: no arguments.
    unsafe { libc::getpid() }
}
pub fn sched_yield() -> i32 {
    // SAFETY: no arguments.
    unsafe { libc::sched_yield() }
}
pub fn yield_now() -> i32 {
    sched_yield()
}
pub fn exit_now(code: i32) {
    // SAFETY: takes an integer.
    unsafe { libc::_exit(code) }
}
pub fn fstat(fd: i32, st: &mut CStat) -> i32 {
    // SAFETY: the place is writable for a `struct stat`.
    crate::raw::stat_words(st, |at| unsafe { libc::fstat(fd, at) }).unwrap_or(-1)
}
pub fn isatty(fd: i32) -> i32 {
    // SAFETY: takes an integer.
    unsafe { libc::isatty(fd) }
}
pub fn ioctl_sock(fd: i32, request: u64, value: &mut SockValue) -> i32 {
    // SAFETY: the requests used here write 4 or 8 bytes, and `value` has 128.
    unsafe { libc::ioctl(fd, request as _, &raw mut *value) }
}
pub fn libc_ioctl(fd: i32, request: u64, value: &mut SockValue) -> Result<i32, Errno> {
    res(ioctl_sock(fd, request, value))
}
pub fn proc_pipe(p: &mut PipePair) -> Result<i32, Errno> {
    // SAFETY: two integers.
    res(unsafe { libc::pipe((&raw mut *p).cast()) })
}
pub fn uname(name: &mut UtsName) -> i32 {
    const { assert!(size_of::<libc::utsname>() <= size_of::<UtsName>()) };
    // SAFETY: `UtsName` has room for a `struct utsname`, which has no alignment.
    unsafe { libc::uname((&raw mut *name).cast()) }
}
#[cfg(target_os = "macos")]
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
pub fn kqueue() -> Result<i32, Errno> {
    // SAFETY: no arguments.
    res(unsafe { libc::kqueue() })
}
#[cfg(not(target_os = "macos"))]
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
pub fn kqueue() -> Result<i32, Errno> {
    Err(Errno { code: libc::ENOSYS })
}
pub fn kevent64_one(
    kq: i32,
    ch: Kevent64,
    n: i32,
    ev: &mut Kevent64,
    max: i32,
    flags: u32,
    timeout: Option<Timespec>,
) -> Result<i32, Errno> {
    kevent64(kq, &[ch], n, std::slice::from_mut(ev), max, flags, timeout)
}
pub fn kevent64_8(
    kq: i32,
    ch: KeventBatch8,
    n: i32,
    ev: &mut KeventBatch8,
    max: i32,
    flags: u32,
    timeout: Option<Timespec>,
) -> Result<i32, Errno> {
    kevent64(kq, &ch.items, n, &mut ev.items, max, flags, timeout)
}

// ---- handlers and the parts that are not on these systems ----

/// The address of a C function.
#[derive(Clone, Copy, Debug)]
pub struct CFn(pub u64);
impl CFn {
    pub fn raw(f: CFn) -> u64 {
        f.0
    }
}
extern "C" fn blood_term_on_signal(sig: i32, _info: *mut libc::siginfo_t, uctx: *mut libc::c_void) {
    te_on_signal(sig, 0, uctx.expose_provenance() as u64)
}
extern "C" fn blood_term_on_sigcont(sig: i32) {
    te_on_sigcont(sig)
}
extern "C" fn blood_term_on_winch(sig: i32) {
    th_on_winch(sig)
}
pub fn on_signal() -> CFn {
    CFn((blood_term_on_signal as *const ()).expose_provenance() as u64)
}
pub fn on_sigcont() -> CFn {
    CFn((blood_term_on_sigcont as *const ()).expose_provenance() as u64)
}
pub fn on_winch() -> CFn {
    CFn((blood_term_on_winch as *const ()).expose_provenance() as u64)
}
pub fn win_tty_winsize(_: i32) -> Result<Winsize, Errno> {
    Err(Errno { code: libc::ENOSYS })
}
pub fn add_sat_u64(a: u64, b: u64) -> u64 {
    a.saturating_add(b)
}
pub fn sub_sat_u64(a: u64, b: u64) -> u64 {
    a.saturating_sub(b)
}

// ---- two functions of std/rt/linux_sigaction.blood that pass a C function as a value, which the converter cannot ----

fn raw_sigaction(sig: i32, act: Option<LinuxSigaction>, old: &mut LinuxSigaction) -> i32 {
    if linux() {
        c_linux_sigaction(sig, act, old)
    } else {
        -1
    }
}
pub fn linux_sigaction_abi() -> u32 {
    if !linux() {
        return LINUX_SA_ABI_UNKNOWN;
    }
    let cached = linux_sigaction_abi_load();
    if cached != LINUX_SA_ABI_UNKNOWN {
        return cached;
    }
    let tag = linux_sigaction_probe(raw_sigaction);
    if tag != LINUX_SA_ABI_UNKNOWN {
        linux_sigaction_abi_publish(tag);
    }
    tag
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
pub fn str_byte(s: &str, i: u64) -> u8 {
    s.as_bytes()[i as usize]
}
