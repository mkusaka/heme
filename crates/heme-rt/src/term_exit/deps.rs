//! Types, constants and small functions of `std.os`, `std.sys` and `std.rt` that this module needs.
use super::*;

// std/ffi/types.blood

// std/os.blood

// std/sys/host.blood
/// `TIOCGWINSZ`: Darwin's `_IOR('t', 104, struct winsize)`, Linux's `0x5413`.
pub const TIOCGWINSZ: u64 = if linux() { 0x5413 } else { 0x40087468 };

// std/os.blood
/// A syscall's `errno` as a retry answer: `EINTR` means the signal arrived before the call did
/// anything, so it runs again, and every other code is the failure the call left.
pub fn interrupted<T>(code: i32) -> Attempt<T> {
    if code == libc::EINTR {
        Attempt::Again
    } else {
        Attempt::Err(code)
    }
}

// std/os.blood
/// One syscall attempt's answer as a loop step: `Some` with the value when it is done, `None` when
/// a signal interrupted it (`EINTR`, so the loop runs the attempt again), and any other `errno`
/// re-raised as the call's failure. Every interruptible call in `std.os` loops through here, so
/// each attempt ends with the same check:
/// `if std.os.settle(got)? is .Some(value) { break value } else { continue }`.
pub fn settle<T>(got: Attempt<T>) -> Result<Option<T>, Errno> {
    match got {
        Attempt::Done(value) => Ok(Some(value)),
        Attempt::Again => Ok(None),
        Attempt::Err(code) => Err(Errno { code }),
    }
}

// std/rt/mem.blood
/// Line 7: cached Linux `struct sigaction` ABI (`u32` at `448`, `std/rt/linux_sigaction.blood`;
/// `0` unset, `1` glibc/musl, `2` Bionic LP64), cached Linux raw-syscall probeability gates
/// (`u32` at `452`, `std/rt/libc.blood`), the accept-turns table
/// pointer (`u64` at `456`, `std/sys/net.blood`), then Windows' lock-free descriptor table root,
/// lazily resolved `ntdll.dll` entry points (`std/os/win_fd_table.blood`,
/// `std/sys/pal/win/fs.blood`), Winsock2 `WSAStartup` once-init state
/// (`std/sys/pal/win/net.blood`, packed into the unused high `u32` of [[ROOT_WIN_NT_STATE]] so
/// `RtRoot` stays 1024 B), the lazily mapped terminal abnormal-exit state pointer
/// (`std/rt/term_exit/win_exit.blood`), and Windows' per-thread FLS slot latch + index
/// (`std/rt/win32.blood`: low `u32` state, high `u32` raw FLS index).
pub const ROOT_LINUX_SIGACTION_ABI: u64 = 448;

// std/sys/process.blood
/// The signal that cannot be caught or ignored, for a child that outlived its run budget.
pub const SIGKILL: i32 = 9;

// std/os.blood
/// What one attempt at a syscall the kernel can interrupt answered: `Done` with the call's value,
/// `Again` when a signal interrupted it before it did anything, or `Err` with the `errno` any other
/// failure left.
#[derive(Clone, Copy, Debug)]
pub enum Attempt<T> {
    Done(T),
    Again,
    Err(i32),
}

// std/sys/fs/stat.blood
/// `struct stat` as `std.sys.FsSys.lstat` fills it, kept as words because the field layout
/// differs by OS (144 bytes on arm64 macOS, x86_64 Linux, and wasm32-wasi); `std.sys.stat_*` read
/// it at the build target's offsets.
pub use crate::CStat;

// std/os/poll.blood
/// Darwin `struct sigaction` (`16` bytes, 8-aligned): `sa_handler` at 0, `sa_mask` (`sigset_t`
/// = `u32`) at 8, and `sa_flags` (`i32`) at 12.
pub use crate::DarwinSigaction;

// std/os.blood
/// Darwin's `struct kevent64_s` (48 bytes, 8-aligned): one change or event for `kevent64`.
/// `filter` is a negative constant (`EVFILT_READ` = -1, `EVFILT_WRITE` = -2), never a bitmask.
/// `fflags`, `data` and `ext` default to zero, so a constructor names only what it sets.
pub use crate::Kevent64;

// std/os/poll.blood
/// Contiguous 8-slot `Kevent64` batch (`384` bytes, 8-aligned) passed by pointer to `kevent64`.
pub use crate::KeventBatch8;

// std/os/poll.blood
/// Linux glibc and musl `struct sigaction` (`152` bytes, 8-aligned): `sa_handler` at 0, `sa_mask`
/// (`128` bytes) at 8, `sa_flags` at 136, and `sa_restorer` at 144. Android's Bionic orders the
/// fields differently.
pub use crate::LinuxSigaction;

// std/sys/process.blood
/// Both ends of one pipe as `pipe` writes them.
pub use crate::PipePair;

// std/os.blood
/// The descriptors one `poll` waits on at once: sixteen `struct pollfd` in a row (128 bytes),
/// `nfds` counting the filled ones at the front. A wait on more goes in rounds, or through
/// `std.os.Poll`, the kernel's own readiness queue. `Libc.poll` takes one of these by pointer.
pub use crate::PollBatch;

// std/os.blood
/// One `struct pollfd` (8 bytes): the descriptor, the `POLL*` events wanted and the ones it
/// reported.
pub use crate::PollFd;

// std/rt/mem.blood
/// The process's runtime root: one zeroed linker-placed block (`@__blood_rt_root`, `.bss` on ELF),
/// shared by every thread, every unit and, under `--export-rt`, every `--dylib`. Its words are
/// addressed by the `ROOT_*` offsets below ([[root_at]]), one 64-byte line per subsystem so a word
/// that takes hot compare-and-set traffic never shares a line with a read-mostly latch. It is never a
/// value, only an address: its one field is private and nothing in `std.rt` builds one.
#[derive(Debug)]
#[repr(C)]
pub struct RtRoot {
    pub words: [u64; 128],
}

// std/sys/process.blood
/// A `sigset_t`: 4 bytes on Darwin and 128 on glibc Linux. Signal `n` is bit `n - 1` of the
/// first word on both, so a set of the low signals is that one word.
pub use crate::SigSet;

// std/os.blood
/// The buffer a kernel call fills through a pointer: 128 zero bytes, enough for `getsockopt`
/// (`TCP_INFO`, 104 or 112 bytes; an integer option takes the first 4, `std.os.get_option`) and
/// `ioctl`'s request-sized argument (a `struct winsize` is 8, a `termios` 72). The caller reads the
/// bytes back in the layout its `level`/`request` defines.
pub use crate::SockValue;

// std/rt/libc.blood
/// A C `timespec`: `{ time_t tv_sec; long tv_nsec; }`, two 64-bit integers on every supported
/// target.
pub use crate::Timespec;

// std/sys/host.blood
/// A terminal's line discipline or console mode saved by `std.sys.Tty.raw_mode` and passed back
/// to `std.sys.Tty.restore`: 72 bytes (`[u64; 9]`), sized for Darwin's 72-byte `struct termios`
/// and large enough for Linux's 60-byte `struct termios` (36-byte kernel `TCGETS` payload) and
/// Windows's 4-byte `GetConsoleMode` mask (stored in `words[0]`). Only `std.sys.Tty.Live` reads
/// the words.
pub use crate::TtyMode;

// std/os/poll.blood
/// `struct utsname` room for both kernels' shapes: Linux writes six 65-byte fields (390
/// bytes) and Darwin five 256-byte ones (1280), so the buffer takes the larger and
/// [[std.os.uts_arch]] reads `machine` at that kernel's offset.
pub use crate::UtsName;

// std/sys/host.blood
/// A terminal's size in character cells and pixels, as `TIOCGWINSZ` answers it.
pub use crate::Winsize;

// std/os/poll.blood
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const SIGUSR1: i32 = if linux() { 10 } else { 30 };

// std/os/poll.blood
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const SIGUSR2: i32 = if linux() { 12 } else { 31 };

// std/os.blood

// std/rt/sync.blood
/// Runnable-token target, what [[pool_width]] answers. `0` on a synthetic page: read as the cap.
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const POOL_TARGET_OFF: u64 = 80;

// std/rt/sync.blood
/// Carrier slot cap: slots `0..cap` may ever hold a thread (`pool_cap_for_budget(total_os_threads_max(cpus))`, up to `POOL_MAX_SLOTS`).
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const POOL_WIDTH_OFF: u64 = 8;

// std/rt/mem.blood
/// Line 6: the `PoolTasks` page, mapped on first use, the CPUs this process may run on, asked once
/// (`std/rt/sync.blood`), and `std.sys.Signals.Live`' lazy process-wide refcount table.
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const ROOT_POOL_PAGE: u64 = 384;

// std/rt/mem.blood
/// Lines 8..15: the slab radix's first level, one word per 4 TiB of a 48-bit address space, each
/// the address of that range's chunk bitmap or zero ([[SLAB_L1_WORDS]] words).
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const ROOT_SLAB_L1: u64 = 512;

// std/rt/mem.blood
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const ROOT_WIN_FLS_IDX: u64 = 504;

// std/rt/mem.blood
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const ROOT_WIN_NT_CREATE_FILE: u64 = 480;

// std/rt/mem.blood
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const ROOT_WIN_NT_STATE: u64 = 472;

// std/rt/mem.blood
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const ROOT_WIN_NT_STATUS_FN: u64 = 488;

// std/rt/mem.blood
/// Winsock2 `WSAStartup` once-init latch (`u32`, high half of [[ROOT_WIN_NT_STATE]], `std/sys/pal/win/net.blood`).
#[cfg(test)]
#[allow(dead_code, reason = "only macOS uses it")]
pub const ROOT_WSA_INIT: u64 = 476;

// std/ffi/types.blood
/// C nfds_t: unsigned descriptor count for `poll(2)` (8 bytes on Linux, 4 on Darwin/Windows).
pub use crate::CNfds;
