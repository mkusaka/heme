//! Types, constants and small functions of `std.os`, `std.sys` and `std.rt` that this module needs.
use super::*;

// std/ffi/types.blood

// std/os/poll.blood
/// <time.h>'s `CLOCK_MONOTONIC`: 1 on Linux, 6 on Darwin.
pub const CLOCK_MONOTONIC: i32 = if linux() { 1 } else { 6 };

// std/os/poll.blood
/// `Kevent64.filter` values (`<sys/event.h>`): negative constants, never a bitmask, so arming
/// read and write on one descriptor takes two changes.
pub const EVFILT_READ: i16 = -1;

// std/os/poll.blood
/// Darwin's kernel timer filter, kept for ABI checks only: std arms no kernel timers, and the
/// Linux `epoll` layer refuses it with `EINVAL` (see [[std.sys.TimerHeap]]).
pub const EVFILT_TIMER: i16 = -7;

// std/os/poll.blood
/// `Kevent64.flags` bits: what a change does (`EV_ADD` .. `EV_CLEAR`) and what an event reports
/// (`EV_EOF`: the peer closed its side; `EV_ERROR`: the change failed, `data` holds its errno).
pub const EV_ADD: u16 = 1;

// std/os/poll.blood
pub const EV_DELETE: u16 = 2;

// std/os/poll.blood
pub const EV_ERROR: u16 = 16384;

// std/os/poll.blood
pub const EV_ONESHOT: u16 = 16;

// std/sys/fs/os.blood
pub const FD_CLOEXEC: i32 = 1;

// std/sys/fs/os.blood
pub const F_GETFL: i32 = 3;

// std/sys/fs/os.blood
/// `fcntl` commands for reading and setting a descriptor's flags, the `FD_CLOEXEC` flag
/// `F_SETFD` sets on one, and one that flushes a file through the drive's own write cache.
pub const F_SETFD: i32 = 2;

// std/sys/fs/os.blood
pub const F_SETFL: i32 = 4;

// std/os/poll.blood
pub const MACHINE_AARCH64: [&str; 2] = ["aarch64", "arm64"];

// std/os/poll.blood
/// The names a CPU answers to: `uname(2)`'s `machine` field spells each architecture both
/// ways, so its reader takes this one table.
pub const MACHINE_X86_64: [&str; 2] = ["x86_64", "amd64"];

// std/os/poll.blood
pub const NOTE_CRITICAL: u32 = 32;

// std/os/poll.blood
pub const NOTE_NSECONDS: u32 = 4;

// std/sys/fs/os.blood
pub const O_NONBLOCK: i32 = if linux() { 2048 } else { 4 };

// std/os/net.blood
pub const POLLERR: i16 = 8;

// std/os/net.blood
pub const POLLHUP: i16 = 16;

// std/os/net.blood
/// POSIX `poll` event bits (`<poll.h>`), the same numbers on Linux and Darwin.
/// Windows `WSAPoll` uses distinct bit flags (`std.sys.WSA_POLL*`).
pub const POLLIN: i16 = 1;

// std/os/net.blood
pub const POLLOUT: i16 = 4;

// std/os/poll.blood
pub const SIGCONT: i32 = if linux() { 18 } else { 19 };

// std/os/poll.blood
/// Signal numbers (`<sys/signal.h>`) monitored via `EVFILT_SIGNAL`. `EVFILT_SIGNAL` reports a
/// signal but does not suppress its default action, so a watcher ignores it with `signal(sig,
/// SIG_IGN)` first; `SIGSTOP` can be neither caught nor ignored.
pub const SIGHUP: i32 = 1;

// std/os/poll.blood
pub const SIGINT: i32 = 2;

// std/os/net.blood
pub const SIGPIPE: i32 = 13;

// std/os/poll.blood
/// A terminal's quit key, the sibling of `SIGINT` a shell keeps for a core dump.
pub const SIGQUIT: i32 = 3;

// std/os/poll.blood
pub const SIGTERM: i32 = 15;

// std/os/poll.blood
pub const SIGTSTP: i32 = if linux() { 20 } else { 18 };

// std/os/poll.blood
pub const SIGWINCH: i32 = 28;

// std/os/poll.blood
/// `signal(2)` handler for the default action.
pub const SIG_DFL: u64 = 0;

// std/os/poll.blood
/// `signal(2)` handler that ignores a signal, the same number on Darwin and Linux.
pub const SIG_IGN: u64 = 1;

// std/os/poll.blood
/// `sigprocmask`'s "remove these from the mask", beside [[std.sys.SIG_BLOCK]] and
/// [[std.sys.SIG_SETMASK]].
pub const SIG_UNBLOCK: i32 = if linux() { 1 } else { 2 };

// std/os.blood

// std/sys/host.blood
/// `tcsetattr`'s timing selectors, identical on Linux and Darwin.
pub const TCSANOW: i32 = 0;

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
/// A batch whose first descriptor is `fd`, waiting for `events` (`std.os.POLLIN`,
/// `std.os.POLLOUT`): the one-descriptor wait, as `nfds` of 1.
pub fn poll_batch(fd: i32, events: i16) -> PollBatch {
    let mut fds: PollBatch = PollBatch {
        items: [PollFd {
            fd: 0,
            events: 0,
            revents: 0,
        }; 16],
    };
    fds.items[0] = PollFd {
        fd,
        events,
        revents: 0,
    };
    fds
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

// std/rt/mem.blood
/// Lazily mapped zero-initialized terminal runtime state pointer (`u64`, `0` until first use, `std/rt/term_exit/win_exit.blood`).
pub const ROOT_TERM_STATE: u64 = 496;

// std/sys/process.blood
/// The signal that cannot be caught or ignored, for a child that outlived its run budget.
pub const SIGKILL: i32 = 9;

// std/sys/process.blood
/// `sigprocmask`'s "add these to the mask" and "set the mask to this" (`SIG_BLOCK`, `SIG_SETMASK`).
pub const SIG_BLOCK: i32 = if linux() { 0 } else { 1 };

// std/sys/process.blood
pub const SIG_SETMASK: i32 = if linux() { 2 } else { 3 };

// std/sys/fs/stat.blood
pub fn zero_stat() -> CStat {
    CStat { words: [0i64; 18] }
}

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
pub const SIGUSR1: i32 = if linux() { 10 } else { 30 };

// std/os/poll.blood
#[cfg(test)]
pub const SIGUSR2: i32 = if linux() { 12 } else { 31 };

// std/os.blood

// std/rt/sync.blood
/// Runnable-token target, what [[pool_width]] answers. `0` on a synthetic page: read as the cap.
#[cfg(test)]
pub const POOL_TARGET_OFF: u64 = 80;

// std/rt/sync.blood
/// Carrier slot cap: slots `0..cap` may ever hold a thread (`pool_cap_for_budget(total_os_threads_max(cpus))`, up to `POOL_MAX_SLOTS`).
#[cfg(test)]
pub const POOL_WIDTH_OFF: u64 = 8;

// std/rt/mem.blood
/// Line 6: the `PoolTasks` page, mapped on first use, the CPUs this process may run on, asked once
/// (`std/rt/sync.blood`), and `std.sys.Signals.Live`' lazy process-wide refcount table.
#[cfg(test)]
pub const ROOT_POOL_PAGE: u64 = 384;

// std/rt/mem.blood
/// Lines 8..15: the slab radix's first level, one word per 4 TiB of a 48-bit address space, each
/// the address of that range's chunk bitmap or zero ([[SLAB_L1_WORDS]] words).
#[cfg(test)]
pub const ROOT_SLAB_L1: u64 = 512;

// std/rt/mem.blood
#[cfg(test)]
pub const ROOT_WIN_FLS_IDX: u64 = 504;

// std/rt/mem.blood
#[cfg(test)]
pub const ROOT_WIN_NT_CREATE_FILE: u64 = 480;

// std/rt/mem.blood
#[cfg(test)]
pub const ROOT_WIN_NT_STATE: u64 = 472;

// std/rt/mem.blood
#[cfg(test)]
pub const ROOT_WIN_NT_STATUS_FN: u64 = 488;

// std/rt/mem.blood
/// Winsock2 `WSAStartup` once-init latch (`u32`, high half of [[ROOT_WIN_NT_STATE]], `std/sys/pal/win/net.blood`).
#[cfg(test)]
pub const ROOT_WSA_INIT: u64 = 476;

// std/ffi/types.blood
/// C nfds_t: unsigned descriptor count for `poll(2)` (8 bytes on Linux, 4 on Darwin/Windows).
pub use crate::CNfds;
