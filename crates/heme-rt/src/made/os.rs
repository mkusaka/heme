//! Translated from `std.os`.
#[cfg(test)]
pub use crate::made::os_fd_tests as fd_tests;
#[cfg(test)]
pub use crate::made::os_poll_entry_tests as poll_entry_tests;
#[cfg(test)]
pub use crate::made::os_sys_abi_tests as sys_abi_tests;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd.blood
/// `AT_FDCWD` for `*at(2)`: `-100` (Linux) or `-2` (Darwin).
pub const AT_FDCWD: i32 = if cfg!(target_os = "linux") { -100 } else { -2 };

// std/os/fd.blood
/// `AT_REALDEV` for Darwin `fstatat(2)` (`0x0200`; `0` on Linux).
pub const AT_REALDEV: i32 = if cfg!(target_os = "linux") { 0 } else { 512 };

// std/os/fd.blood
/// `AT_STATX_DONT_SYNC` for Linux `statx(2)` (`0x4000`; `0` on Darwin).
pub const AT_STATX_DONT_SYNC: i32 = if cfg!(target_os = "linux") { 16384 } else { 0 };

// std/os/fd.blood
/// `AT_SYMLINK_NOFOLLOW` for `fstatat(2)` / `statx(2)`: `0x100` (Linux) or `0x0020` (Darwin).
pub const AT_SYMLINK_NOFOLLOW: i32 = if cfg!(target_os = "linux") { 256 } else { 32 };

// std/os/poll.blood
/// `Kevent64.filter` values (`<sys/event.h>`): negative constants, never a bitmask, so arming
/// read and write on one descriptor takes two changes.
pub const EVFILT_READ: i16 = -1;

// std/os/poll.blood
pub const EVFILT_SIGNAL: i16 = -6;

// std/os/poll.blood
/// Darwin's kernel timer filter, kept for ABI checks only: std arms no kernel timers, and the
/// Linux `epoll` layer refuses it with `EINVAL` (see [[std.sys.TimerHeap]]).
pub const EVFILT_TIMER: i16 = -7;

// std/os/poll.blood
pub const EVFILT_WRITE: i16 = -2;

// std/sys/fs/os.blood
pub const F_GETFL: i32 = 3;

// std/sys/fs/os.blood
/// `fcntl` commands for reading and setting a descriptor's flags, the `FD_CLOEXEC` flag
/// `F_SETFD` sets on one, and one that flushes a file through the drive's own write cache.
pub const F_SETFD: i32 = 2;

// std/sys/fs/os.blood
pub const F_SETFL: i32 = 4;

// std/os/poll.blood
pub const NOTE_ABSOLUTE: u32 = 8;

// std/os/poll.blood
pub const NOTE_BACKGROUND: u32 = 64;

// std/os/poll.blood
pub const NOTE_CRITICAL: u32 = 32;

// std/os/poll.blood
pub const NOTE_LEEWAY: u32 = 16;

// std/os/poll.blood
pub const NOTE_MACHTIME: u32 = 256;

// std/os/poll.blood
pub const NOTE_MACH_CONTINUOUS_TIME: u32 = 128;

// std/os/poll.blood
pub const NOTE_NSECONDS: u32 = 4;

// std/os/poll.blood
/// `Kevent64.fflags` timer unit and coalescing flags (`<sys/event.h>`); `0` is milliseconds.
pub const NOTE_SECONDS: u32 = 1;

// std/os/poll.blood
pub const NOTE_USECONDS: u32 = 2;

// std/sys/fs/os.blood
pub const O_APPEND: i32 = if cfg!(target_os = "linux") { 1024 } else { 8 };

// std/sys/fs/os.blood
pub const O_CLOEXEC: i32 = if cfg!(target_os = "linux") {
    524288
} else {
    16777216
};

// std/sys/fs/os.blood
pub const O_CREAT: i32 = if cfg!(target_os = "linux") { 64 } else { 512 };

// std/sys/fs/os.blood
pub const O_EXCL: i32 = if cfg!(target_os = "linux") { 128 } else { 2048 };

// std/sys/fs/os.blood
pub const O_NONBLOCK: i32 = if cfg!(target_os = "linux") { 2048 } else { 4 };

// std/sys/fs/os.blood
/// Constants for the calls below: one value where Darwin and Linux agree, else chosen by
/// `std.os.linux()`.
///
/// `open` flags (`<fcntl.h>`).
pub const O_RDONLY: i32 = 0;

// std/sys/fs/os.blood
pub const O_RDWR: i32 = 2;

// std/sys/fs/os.blood
pub const O_TRUNC: i32 = if cfg!(target_os = "linux") { 512 } else { 1024 };

// std/sys/fs/os.blood
pub const O_WRONLY: i32 = 1;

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

// std/os/fd.blood
pub const SEEK_CUR: i32 = 1;

// std/os/fd.blood
pub const SEEK_END: i32 = 2;

// std/os/fd.blood
/// `lseek(2)` `whence` constants (`<unistd.h>`), identical on Linux and Darwin.
pub const SEEK_SET: i32 = 0;

// std/os/poll.blood
/// A child stopped or exited; ignoring it makes the kernel reap exited children.
pub const SIGCHLD: i32 = if cfg!(target_os = "linux") { 17 } else { 20 };

// std/os/poll.blood
pub const SIGCONT: i32 = if cfg!(target_os = "linux") { 18 } else { 19 };

// std/os/poll.blood
/// Signal numbers (`<sys/signal.h>`) monitored via `EVFILT_SIGNAL`. `EVFILT_SIGNAL` reports a
/// signal but does not suppress its default action, so a watcher ignores it with `signal(sig,
/// SIG_IGN)` first; `SIGSTOP` can be neither caught nor ignored.
pub const SIGHUP: i32 = 1;

// std/os/poll.blood
pub const SIGINT: i32 = 2;

// std/os/poll.blood
pub const SIGSTOP: i32 = if cfg!(target_os = "linux") { 19 } else { 17 };

// std/os/poll.blood
pub const SIGTERM: i32 = 15;

// std/os/poll.blood
pub const SIGTSTP: i32 = if cfg!(target_os = "linux") { 20 } else { 18 };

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
pub const SIG_UNBLOCK: i32 = if cfg!(target_os = "linux") { 1 } else { 2 };

// std/os/fd/statx.blood
pub const STATX_BLOCKS: u32 = 1024;

// std/os/fd/statx.blood
pub const STATX_INO: u32 = 256;

// std/os/fd/statx.blood
pub const STATX_LITE: u32 = rt::os::STATX_TYPE
    | rt::os::STATX_NLINK
    | rt::os::STATX_INO
    | rt::os::STATX_SIZE
    | rt::os::STATX_BLOCKS;

// std/os/fd/statx.blood
pub const STATX_LITE_MTIME: u32 = rt::os::STATX_LITE | rt::os::STATX_MTIME;

// std/os/fd/statx.blood
pub const STATX_MTIME: u32 = 64;

// std/sys/host.blood
/// `TIOCGWINSZ`: Darwin's `_IOR('t', 104, struct winsize)`, Linux's `0x5413`.
pub const TIOCGWINSZ: u64 = if cfg!(target_os = "linux") {
    0x5413
} else {
    0x40087468
};

// std/os/fd.blood
/// Special `tv_nsec` for [[std.os.futimens]] / [[std.os.utimensat]]: leave the slot unchanged.
pub const UTIME_OMIT: i64 = if cfg!(target_os = "linux") {
    1073741822
} else {
    -2
};

// std/os/fd.blood
/// `X_OK` for `faccessat(2)`: every execute bit that applies to the effective IDs.
pub const X_OK: i32 = 1;

// std/os.blood
/// The program's command-line arguments after its own name, in order: `./tool -l "a b"` gives
/// `["-l", "a b"]`, and so does `blood run ns.tool -l "a b"`.
///
/// Read through `std.sys.Env`, so this costs `.Env` and a package declaring `caps: [.Env]` is
/// enough: no `.Ffi`, because no C argument table is wired. A test that wires its own
/// `std.sys.Env` layer supplies its own arguments; arguments with
/// invalid UTF-8 bytes decode lossily with `U+FFFD` instead of trapping. [[std.os.args_bytes]]
/// hands back the same words as raw OS bytes under the same `.Env`.
pub fn args() -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    {
        let mut i: u64 = 0;
        loop {
            match rt::sys::env::arg(i) {
                Some(value) => {
                    out.push(value);
                    {
                        i = i + 1;
                        continue;
                    };
                }
                None => break,
            }
        }
    }
    out
}

// std/os.blood
/// Raw OS bytes of every command-line argument after the program's own name, in order, without
/// UTF-8 validation on POSIX (UTF-8 bytes decoded from UTF-16 `GetCommandLineW()` on Windows).
///
/// Collects [[std.os.arg_bytes]] until the first `None`. An empty argument is still a word.
pub fn args_bytes() -> Vec<Bytes> {
    let mut out: Vec<Bytes> = Vec::new();
    while let Some(value) = rt::os::arg_bytes(out.len() as u64) {
        out.push(value);
    }
    out
}

// std/os.blood
/// Raw OS bytes of the program's own name (`argv[0]`), or `None` when the active `std.sys.Env`
/// layer provides no argument table. Linux and macOS hand back `argv[0]` byte for byte, so
/// `./bawk`, `/tmp/bawk`, a symlink and `env FOO=1 bawk` all keep the exact word the kernel
/// received; Windows decodes token `0` of `GetCommandLineW()`. Never `ENVIRON["_"]`, which names
/// `env` under `env FOO=1 bawk`.
///
/// Read under `std.sys.Env`, the capability for the process's own environment and argument
/// table, so a package declaring `caps: [.Env]` reads it with no `.Ffi`. Reads through the active
/// `std.sys.Env` ([[std.sys.Env.arg0_bytes]]), like [[std.os.arg_bytes]]; layers that do not
/// override it return `None`.
pub fn argv0_bytes() -> Option<Bytes> {
    rt::sys::env::arg0_bytes()
}

// std/os.blood
pub fn close(fd: Fd) -> Result<(), Errno> {
    match fd {
        Fd { raw } => {
            rt::raw::os::fd_at_sys::close(raw)?;
            Ok(())
        }
    }
}

// std/sys/fs/os.blood
/// Closes `fd` on an error cleanup path, ignoring any secondary `close` error so the caller's
/// original `Errno` is preserved.
pub fn close_quiet(fd: Fd) {
    let _ = rt::os::close(fd);
}

// std/os.blood
/// The logical CPUs this process may run on (its affinity mask, else `_SC_NPROCESSORS_ONLN`), at least `1`.
pub fn cpu_count() -> u64 {
    rt::rt::cpu_count()
}

// std/os/unix.blood
/// Returns the calling process's effective user ID on Linux and macOS (`geteuid(2)`, which POSIX
/// specifies never fails), or `None` on Windows and Wasm. Returns `Option<u32>` instead of `0` on
/// unsupported targets so callers cannot mistake Windows or Wasm for `root` (`uid 0`).
pub fn current_euid() -> Option<u32> {
    { Some(rt::raw::sys::unix_sys::geteuid()) }
}

// std/sys/fs/os.blood
/// Returns the current process identifier across all targets: Win32 `GetCurrentProcessId` on
/// Windows, POSIX `getpid` on Linux/macOS, and `0` on WASM.
pub fn current_pid() -> u32 {
    { rt::raw::sys::fs_sys::getpid() as u32 }
}

// std/os/poll.blood
/// `Poll.wait` on epoll instance `ep`: applies `changes` (a failed one becomes an `EV_ERROR`
/// event when there is room, else fails), then waits and turns each epoll event into a read
/// and/or write event.
///
/// One epoll entry can report a read and a write, so the wait asks for half the slots, rounded
/// down: asking for more would take a readiness off the queue that the call has no room to
/// return, and an edge-triggered entry never reports it again. Reject a single slot before
/// applying any changes. Zero slots is the change-only form and never enters epoll_wait.
pub fn epoll_wait_kevents(
    ep: i32,
    changes: &[Kevent64],
    events: &mut [Kevent64],
    timeout: Option<Timespec>,
) -> Result<u64, Errno> {
    if !cfg!(target_os = "linux") {
        return Err(Errno { code: libc::ENOSYS });
    }
    if events.len() == 1 {
        return Err(Errno { code: libc::EINVAL });
    }
    let arch: CpuArch = rt::os::host_cpu();
    let mut wrote: u64 = 0;
    for i in 0..changes.len() as u64 {
        let c: Kevent64 = changes[i as usize];
        let code: i32 = rt::os::ep_apply_for(arch, ep, c);
        if code != 0 {
            if wrote < events.len() as u64 {
                events[wrote as usize] =
                    rt::os::ep_kevent(c.ident, c.filter, rt::os::EV_ERROR, code as i64, c.udata);
                wrote = wrote + 1;
            } else {
                return Err(Errno { code });
            }
        }
    }
    if wrote > 0 || events.is_empty() {
        Ok(wrote)
    } else {
        let room: u64 = (events.len() as u64 / 2).min(64);
        let mut batch: EpollEvents = EpollEvents { words: [0u32; 256] };
        let rc: i32 = match rt::raw::os::epoll_sys::epoll_wait(
            ep,
            &mut batch,
            room as i32,
            rt::os::timeout_ms(timeout),
        ) {
            Ok(v) => v,
            Err(Errno { code }) => {
                if matches!(rt::os::interrupted::<i32>(code), Attempt::Again) {
                    0
                } else {
                    return Err(Errno { code });
                }
            }
        };
        let got: u64 = rt::clamp_kevent_rc(rc, room);
        let layout: EpollLayout = rt::os::epoll_layout(arch);
        for j in 0..got {
            let flags: u32 = rt::os::ep_event_flags(batch, layout, j);
            let data: u64 = rt::os::ep_event_data(batch, layout, j);
            let udata: u64 = rt::os::ep_tag_udata(data);
            let ident: u64 = rt::os::ep_tag_fd(data) as u64;
            let hup: u32 = rt::os::EPOLLHUP | rt::os::EPOLLERR;
            let readable: u32 = rt::os::EPOLLIN | rt::os::EPOLLRDHUP | hup;
            if (flags & readable) != 0 && wrote < events.len() as u64 {
                let eof: u16 = if (flags & (rt::os::EPOLLRDHUP | hup)) != 0 {
                    rt::os::EV_EOF
                } else {
                    0
                };
                events[wrote as usize] =
                    rt::os::ep_kevent(ident, rt::os::EVFILT_READ, eof, 0, udata);
                wrote = wrote + 1;
            }
            if (flags & rt::os::EPOLLOUT) != 0 && wrote < events.len() as u64 {
                let eof: u16 = if (flags & hup) != 0 {
                    rt::os::EV_EOF
                } else {
                    0
                };
                events[wrote as usize] =
                    rt::os::ep_kevent(ident, rt::os::EVFILT_WRITE, eof, 0, udata);
                wrote = wrote + 1;
            }
        }
        Ok(wrote)
    }
}

// std/sys/fs/tree.blood
/// Whether anything stands at `path` — file, directory or symlink, a dangling symlink included,
/// since `lstat` never follows it — without opening or reading it: the presence probe
/// `std.os.open`-and-read once stood in for. `ENOENT` (or
/// `ENOTDIR`, a parent that is no directory) answers no; any other errno fails.
pub fn exists(path: &str) -> Result<bool, Errno> {
    let mut st: CStat = rt::sys::zero_stat();
    let code: i32 = rt::os::lstat_code(path, &mut st);
    if code == libc::ENOENT || code == libc::ENOTDIR {
        Ok(false)
    } else if code != 0 {
        Err(Errno { code })
    } else {
        Ok(true)
    }
}

// std/os.blood
/// Ends the process with exit status `code`, without returning. To set the status when a program
/// finishes normally, return a `u8` from `main`, which needs no FFI.
pub fn exit(code: u8) {
    rt::rt::profile_process_exit();
    {
        rt::raw::sys::proc_sys::_exit(code as i32);
    }
}

// std/sys/fs/os.blood
/// Sets POSIX permission bits `mode` on open descriptor `raw_fd` (or maps write bits to
/// `FILE_ATTRIBUTE_READONLY` on Windows regular files, no-op on directories), retrying `EINTR`.
pub fn fchmod(raw_fd: i32, mode: u32) -> Result<(), Errno> {
    loop {
        let got: Attempt<()> = match 'try_2: {
            {
                let _ = match rt::raw::sys::fs_sys::fchmod(raw_fd, mode) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
            }
            Ok(Attempt::Done(()))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if matches!(rt::os::settle(got)?, Some(..)) {
            break;
        }
    }
    Ok(())
}

// std/os/net.blood
/// Sets (`nonblocking`) or clears `O_NONBLOCK` on `raw` through `fcntl` on POSIX or
/// `ioctlsocket(FIONBIO)` on Windows, keeping every other flag.
pub fn fcntl_nonblocking(raw: i32, nonblocking: bool) -> Result<(), Errno> {
    let flags: i32 = loop {
        let got: Attempt<i32> = match 'try_2: {
            Ok(Attempt::Done(
                match rt::raw::os::libc::fcntl(raw, rt::os::F_GETFL, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if let Some(value) = rt::os::settle(got)? {
            break value;
        } else {
            continue;
        }
    };
    let set: bool = (flags & rt::os::O_NONBLOCK) != 0;
    if set == nonblocking {
        return Ok(());
    }
    let wanted: i32 = if nonblocking {
        flags | rt::os::O_NONBLOCK
    } else {
        flags - rt::os::O_NONBLOCK
    };
    loop {
        let got: Attempt<()> = match 'try_4: {
            match rt::raw::os::libc::fcntl(raw, rt::os::F_SETFL, wanted) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(Attempt::Done(()))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if let Some(value) = rt::os::settle(got)? {
            break value;
        } else {
            continue;
        }
    }
    Ok(())
}

// std/os.blood
/// Takes ownership of the open descriptor `raw`, as `std.os.into_raw` gave it up or as C or
/// the parent process handed it over (`0` for standard input). The caller promises nothing else
/// owns `raw`; two `Fd`s for one descriptor close it twice.
pub fn from_raw(raw: i32) -> Fd {
    Fd { raw }
}

// std/os/fd/paths.blood
/// Sets access and modification timestamps on open descriptor `raw_fd` (`futimens(2)`), matching
/// [[std.os.fchmod]]'s raw descriptor convention. Retries `EINTR` and fails `ENOSYS` on Windows
/// and WASM.
pub fn futimens(raw_fd: i32, times: FileTimes) -> Result<(), Errno> {
    if raw_fd < 0 {
        return Err(Errno { code: libc::EBADF });
    }
    loop {
        let got: Attempt<()> = match 'try_2: {
            {
                let _ = match rt::raw::os::fd_at_sys::futimens_sys(raw_fd, times) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
            }
            Ok(Attempt::Done(()))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if matches!(rt::os::settle(got)?, Some(..)) {
            break;
        }
    }
    Ok(())
}

// std/os/poll.blood
/// The host CPU for records std must shape now: every supported Linux and macOS CPU is one of
/// the two std has shapes for, so an unnamed host keeps the x86_64 shape std shipped with.
///
/// A thread asks the kernel once ([[std.rt.host_cpu_word]] keeps the answer): `uname(2)` is a
/// system call, and every `stat` and `dirent` shapes its record with this, so a walk would pay
/// one call a file without it. A failed or unrecognized probe (`None`) is not cached, so a
/// transient failure never pins `X86_64` into TLS.
pub fn host_cpu() -> CpuArch {
    let cell: u64 = rt::rt::host_cpu_word();
    if cell == 2 {
        return CpuArch::Aarch64;
    }
    if cell == 1 {
        return CpuArch::X86_64;
    }
    match rt::os::uname_arch_raw() {
        Some(arch) => {
            rt::rt::set_host_cpu_word(if matches!(arch, CpuArch::Aarch64) {
                2
            } else {
                1
            });
            arch
        }
        None => CpuArch::X86_64,
    }
}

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
/// Gives up ownership of `fd` and returns its descriptor, still open. Whoever holds the integer
/// must hand it back with `std.os.from_raw` before it is closed.
pub fn into_raw(fd: Fd) -> i32 {
    match fd {
        Fd { raw } => raw,
    }
}

// std/os/fd/statx.blood
/// Whether Linux `statfs.f_type` `magic` identifies a virtual kernel pseudo-filesystem
/// (`proc`, `sysfs`, `cgroup`/`cgroup2`, `debugfs`, `tracefs`, `securityfs`, `selinuxfs`,
/// `smackfs`, `devfs`, `devpts`, `pstore`, `efivarfs`, `bpf`, `binfmt_misc`, `configfs`,
/// `fusectl`, `nsfs`), matching `ncdu --exclude-kernfs`.
pub fn is_linux_kernfs_magic(magic: u64) -> bool {
    magic == 0x9FA0
        || magic == 0x6265_6572
        || magic == 0x27_E0EB
        || magic == 0x6367_7270
        || magic == 0x6462_6720
        || magic == 0x7472_6163
        || magic == 0x7363_6673
        || magic == 0xF97C_FF8C
        || magic == 0x4341_5D53
        || magic == 0x1373
        || magic == 0x1CD1
        || magic == 0x6165_676C
        || magic == 0xDE5E_81E4
        || magic == 0xCAFE_4A11
        || magic == 0x4249_4E4D
        || magic == 0x6265_6570
        || magic == 0x6573_5543
        || magic == 0x6E73_6673
}

// std/sys/fs/os.blood
/// Gives `to` a second name for the file at `from`, one directory entry of the same bytes, and
/// fails `EEXIST` when `to` already stands (also used as the `FailIfExists` publish fallback on
/// hosts lacking atomic no-replace rename).
pub fn link(from: &str, to: &str) -> Result<(), Errno> {
    loop {
        let got: Attempt<()> = match 'try_2: {
            {
                let _ = match rt::raw::sys::fs_sys::link(from, to) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
            }
            Ok(Attempt::Done(()))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if let Some(value) = rt::os::settle(got)? {
            break value;
        } else {
            continue;
        }
    }
    Ok(())
}

// std/os/fd/statx.blood
/// Encodes Linux `(major, minor)` device numbers into glibc `dev_t` (`makedev(3)`), matching
/// `std.sys.stat_dev(CStat)`.
pub fn linux_makedev(major: u32, minor: u32) -> u64 {
    let maj: u64 = major as u64;
    let min: u64 = minor as u64;
    (min & 0xFF) | ((maj & 0xFFF) << 8u64) | ((min & !0xFF) << 12u64) | ((maj & !0xFFF) << 32u64)
}

// std/sys/fs/stat.blood
/// Reads host metadata for `path` itself, including a symbolic link rather than its target.
/// Use [[std.sys.Fs.lstat]] to query the active filesystem through `std.sys.Fs`.
pub fn lstat(path: &str) -> Result<CStat, Errno> {
    let mut st: CStat = rt::sys::zero_stat();
    let code: i32 = rt::os::lstat_code(path, &mut st);
    if code != 0 {
        return Err(Errno { code });
    }
    Ok(st)
}

// std/sys/fs/os.blood
/// A read-only memory-mapped view of the whole file at `path`: its bytes without reading
/// them, each `byte` and `read_slice` answered by the host's page cache, handed back with
/// `ReadMap.close`. The file is opened read-only with `O_NONBLOCK` (so a writerless POSIX FIFO
/// reaches `fstat` instead of blocking in `open(2)`), sized with `fstat` and mapped
/// `PROT_READ | MAP_PRIVATE`, so the view never writes it; only a regular file maps — once
/// opened, the `st_mode` check is `S_IFMT` (61440) against `S_IFREG` (32768), so a non-regular
/// file fails `EINVAL` (while earlier `open` failures such as `EISDIR` on Windows directories,
/// `ENXIO`/`ENODEV`, or `ENOENT` propagate directly). The descriptor is closed before
/// the view returns; the mapping outlives it. An empty file is an empty view, not a failure. Map a file
/// nothing truncates: a truncation under a mapped view is a fault the host raises, not a failure
/// this call can carry.
pub fn mmap_ro(path: &str) -> Result<ReadMap, Errno> {
    rt::mmap_ro_range(path, None)
}

// std/os/fd.blood
/// Maps the first `len` bytes of already-open regular-file descriptor `fd` read-only
/// (`PROT_READ | MAP_PRIVATE`) directly over the descriptor, without re-resolving any pathname
/// or `/dev/fd/<N>` link. Fails `EBADF` if `fd` is negative or closed, `EINVAL` if `fd` is not
/// a regular file or is shorter than `len`, and the host `Errno` if `mmap(2)` refuses.
/// A zero `len` on a valid open regular file returns an empty view without calling `mmap(2)`.
/// Does not close `fd`; the mapping outlives `fd` until `ReadMap.close`.
pub fn mmap_ro_fd(fd: BorrowedFd, len: u64) -> Result<ReadMap, Errno> {
    rt::mmap_ro_fd_range(fd, Some(len))
}

// std/os/fd/limits.blood
/// Queries the current process soft descriptor limit (`getrlimit(RLIMIT_NOFILE)` `rlim_cur`).
pub fn nofile_soft_limit() -> u64 {
    let res_id: i32 = if cfg!(target_os = "linux") { 7 } else { 8 };
    let mut rl: RlimitBuf = RlimitBuf { cur: 0, max: 0 };
    let ok: bool = match 'try_1: {
        match rt::os::getrlimit_once(res_id, &mut rl) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Errno { .. }) => false,
    };
    if ok && rl.cur > 0 { rl.cur } else { 256 }
}

// std/os/fd/dir.blood
/// The running host's `O_NOFOLLOW` flag for `std.os.open`, refusing a trailing symlink with
/// `ELOOP`.
pub fn o_nofollow() -> i32 {
    if !cfg!(target_os = "linux") {
        256
    } else {
        rt::os::o_nofollow_for(true, rt::os::host_cpu())
    }
}

// std/sys/fs/os.blood
/// Opens `path` with `open` `flags` (`O_*`), creating it with permission bits `mode` when
/// `flags` has `O_CREAT`. The descriptor is close-on-exec.
pub fn open(path: &str, flags: i32, mode: u32) -> Result<Fd, Errno> {
    let open_flags: i32 = flags | rt::os::O_CLOEXEC;
    Ok(loop {
        let got: Attempt<i32> = match 'try_2: {
            Ok(Attempt::Done(
                match rt::raw::os::libc::open(path, open_flags, mode) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if let Some(raw) = rt::os::settle(got)? {
            break rt::os::from_raw(raw);
        } else {
            continue;
        }
    })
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

// std/sys/fs/os.blood
/// Reserves backing storage and extends regular file `fd` to `len` bytes when shorter: Linux uses
/// `posix_fallocate(fd, 0, len)` over `[0, len)`, while macOS uses `fcntl(F_PREALLOCATE)` with
/// `F_PEOFPOSMODE` + `ftruncate`, reserving `[cur, len)` past EOF (where `cur` is the current
/// size) without materializing pre-existing sparse holes (so `cur >= len` is a no-op after
/// validation, and a failed `ftruncate` trims best-effort back to `cur`). Leaves `fd`'s cursor
/// unchanged and never shrinks a file already at least `len` bytes long. On Linux and macOS,
/// `len == 0` still validates `fd` without extending the file or calling `posix_fallocate` with a
/// zero length. Fails `EBADF` on a negative, invalid, or non-writable descriptor, `EINVAL` on a
/// non-regular file or when `len` exceeds `std.sys.MAX_FILE_LEN`, and `ENOSYS` on Windows and
/// WASM.
pub fn preallocate(fd: Fd, len: u64) -> Result<(), Errno> {
    let raw: i32 = fd.raw;
    if raw < 0 {
        return Err(Errno { code: libc::EBADF });
    }
    if len > rt::sys::MAX_FILE_LEN {
        return Err(Errno { code: libc::EINVAL });
    }
    let fl: i32 = loop {
        let got: Attempt<i32> = match 'try_2: {
            Ok(Attempt::Done(
                match rt::raw::os::libc::fcntl(raw, rt::os::F_GETFL, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if let Some(value) = rt::os::settle(got)? {
            break value;
        } else {
            continue;
        }
    };
    let acc: i32 = fl & 3;
    if acc != rt::os::O_WRONLY && acc != rt::os::O_RDWR {
        return Err(Errno { code: libc::EBADF });
    }
    let st: CStat = fd.fstat()?;
    if (rt::sys::stat_mode(st) & 0xf000) != 0x8000 {
        return Err(Errno { code: libc::EINVAL });
    }
    if len == 0 {
        return Ok(());
    }
    if cfg!(target_os = "linux") {
        loop {
            let rc: i32 = rt::raw::sys::fs_sys::posix_fallocate(raw, 0, len as i64);
            if rc == 0 {
                break;
            } else if rc == libc::EINTR {
                continue;
            } else {
                return Err(Errno { code: rc });
            }
        }
        Ok(())
    } else {
        let cur_i: i64 = rt::sys::stat_size(st);
        let cur: u64 = if cur_i > 0 { cur_i as u64 } else { 0 };
        if cur >= len {
            return Ok(());
        }
        let add: u64 = len - cur;
        let rc: i32 = rt::darwin_fpreallocate(raw, rt::F_ALLOCATECONTIG | rt::F_ALLOCATEALL, add);
        if rc != 0 {
            if rc == libc::EBADF {
                return Err(Errno { code: rc });
            }
            let rc2: i32 = rt::darwin_fpreallocate(raw, rt::F_ALLOCATEALL, add);
            if rc2 != 0 {
                return Err(Errno { code: rc2 });
            }
        }
        let end_4__ = { rt::ftruncate_raw(raw, len as i64) };
        if end_4__.is_err() {
            let _ = rt::ftruncate_raw(raw, cur as i64);
        }
        end_4__
    }
}

// std/os/fd/limits.blood
/// Asks the kernel for a soft `RLIMIT_STACK` of `want` bytes and answers the soft limit in effect
/// afterwards (`0` where the platform has no stack rlimit, such as Windows). Linux lets a running
/// process grow its main-thread stack up to this limit — the kernel checks it when the stack
/// faults — so a program whose own recursion needs more than the usual 8 MiB can ask for it at
/// startup. Darwin fixes the main thread's stack when the process starts, so there it only
/// reports the limit.
pub fn raise_stack_limit(want: u64) -> u64 {
    let mut rl: RlimitBuf = RlimitBuf { cur: 0, max: 0 };
    let got: bool = match 'try_1: {
        let _ = match rt::raw::os::fd_at_sys::getrlimit(rt::STACK_RESOURCE, &mut rl) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Errno { .. }) => false,
    };
    if !got {
        return 0;
    }
    if cfg!(target_os = "linux") {
        let target: u64 = if rl.max < want { rl.max } else { want };
        if rl.cur < target {
            let raised: bool = match 'try_2: {
                let _ = match rt::raw::os::fd_at_sys::setrlimit(
                    rt::STACK_RESOURCE,
                    RlimitBuf {
                        cur: target,
                        max: rl.max,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(Errno { .. }) => false,
            };
            if raised {
                return target;
            }
        }
    }
    rl.cur
}

// std/sys/fs/tree.blood
/// Removes the file, link or whole directory tree at `path`, like `rm -r`: directories are
/// opened `O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC` and emptied via descriptor-relative `openat` /
/// `unlinkat`, so symlinks — at `path` or inside it — are unlinked and never followed. Holds at
/// most `RM_TREE_MAX_OPEN_DIRS` (64) open descriptors at once, unwinding and re-descending on deep
/// trees or `EMFILE`. A `path` that is already gone is the answer, not a failure.
/// Roots and final "." or ".." components fail EINVAL. On Windows, incomplete prefixes and
/// non-verbatim non-'.' / non-'..' components ending in ASCII '.' or ' ' also fail EINVAL (pass
/// a strict "\\?\" path to target a literal entry). A trailing separator requires a
/// directory, except that a final symlink is still unlinked without touching its target.
pub fn remove_all(path: &str) -> Result<(), Errno> {
    let target = rt::remove_tree_target(path)?;
    // POSIX permits removing an empty directory without permission to read its entries.
    // POSIX permits removing an empty directory without permission to read its entries.
    {
        let fast = match 'try_1: {
            match rt::os::rmdir_bytes(target.as_bytes()) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(0i32)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        if fast == 0 || fast == libc::ENOENT {
            return Ok(());
        }
    }
    let mut opened = false;
    let err = match 'try_2: {
        let dir = match rt::DirFd::open_dir_nofollow(&target) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        let mut dir_scope = Scoped::new(dir, rt::DirFd::close_quiet);
        let dir = &mut *dir_scope;
        opened = true;
        match rt::clear_tree_root(dir) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(0i32)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    if err == 0 {
        let rerr = match 'try_3: {
            match rt::os::rmdir(&target) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(0i32)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        if rerr != 0 && rerr != libc::ENOENT {
            return Err(Errno { code: rerr });
        };
        Ok(())
    } else if !opened && err == libc::ENOENT {
        Ok(())
    } else if !opened && (err == libc::ENOTDIR || err == libc::ELOOP) {
        if target.len() < path.len() {
            let mut st = rt::sys::zero_stat();
            let code = rt::os::lstat_code(&target, &mut st);
            if code == libc::ENOENT {
                return Ok(());
            }
            if code != 0 {
                return Err(Errno { code });
            }
            if !matches!(rt::mode_kind(rt::sys::stat_mode(st)), FileKind::Symlink) {
                return Err(Errno {
                    code: libc::ENOTDIR,
                });
            }
        }
        let uerr: i32 = match 'try_4: {
            match rt::os::unlink(&target) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        if uerr != 0 && uerr != libc::ENOENT {
            return Err(Errno { code: uerr });
        };
        Ok(())
    } else {
        Err(Errno { code: err })
    }
}

// std/sys/fs/os.blood
/// The running program's own path as the platform states it: `/proc/self/exe` on Linux, read
/// like any link (`read_link_text`; not UTF-8 fails `EINVAL`), `_NSGetExecutablePath` canonicalized
/// through symlink resolution on macOS. The macOS read fills one
/// `std.os.SELF_BUF_LEN`-byte buffer and writes no length back on success, so the path is
/// the bytes up to its first NUL: no NUL there fails `EINVAL`.
pub fn self_path() -> Result<Str, Errno> {
    if cfg!(target_os = "linux") {
        rt::read_link_text("/proc/self/exe")
    } else if cfg!(target_os = "macos") {
        let mut b: SelfBuf = SelfBuf { bytes: [0u8; 1024] };
        let mut size: u32 = rt::os::SELF_BUF_LEN;
        let rc: i32 = rt::raw::os::proc_sys::exec_path(&mut b, &mut size);
        if rc != 0 {
            Err(Errno {
                code: libc::ENAMETOOLONG,
            })
        } else {
            match rt::os::self_end(b) {
                None => Err(Errno { code: libc::EINVAL }),
                Some(at) => {
                    let raw: Str = {
                        let buf = &mut rt::filled::<u8>(0, at)[..];
                        for i in 0..at {
                            buf[i as usize] = b.bytes[i as usize];
                        }
                        match bytes_to_str(buf) {
                            Ok(v) => v,
                            Err(Malformed { at: _ }) => return Err(Errno { code: libc::EINVAL }),
                        }
                    };
                    Ok(rt::self_path_canonicalize(&raw))
                }
            }
        }
    } else {
        Err(Errno { code: libc::ENOSYS })
    }
}

// std/os/fd/paths.blood
/// Creates a symbolic link `name` under `dir` pointing to `target` (`symlinkat(2)`).
/// See [[std.os.BorrowedDirFd.symlinkat]].
pub fn symlinkat(target: &str, dir: &DirFd, name: &str) -> Result<(), Errno> {
    dir.borrow_dir().symlinkat(target, name)
}

// std/sys/fs/tree.blood
/// A fresh empty directory for scratch work: `<dir>/.<what>.heme-tmp-<pid>-<n>`, the first
/// of those names nothing holds. The folder is the caller's to take back — `std.os.remove_all` —
/// on every path that continues past it; one that fails leaves it, as a failed process leaves
/// anything. For scoped cleanup, pair with `defer` or use `std/test/temp_dir.blood`.
/// On Windows, `"/tmp"` redirects to `TEMP`, `TMP`, `TMPDIR`, or `%SystemRoot%\Temp` (defaulting
/// `SystemRoot` to `C:\Windows`). The parent `dir` must already exist; the 64th name in use fails
/// `EEXIST`.
pub fn temp_dir(dir: &str, what: &str) -> Result<Str, Errno> {
    let flavor: PathFlavor = rt::path::host_flavor();
    for i in 0..what.len() as u64 {
        let b: u8 = what.as_bytes()[i as usize];
        if rt::path::is_sep_in(flavor, b) || b == 0 {
            return Err(Errno { code: libc::EINVAL });
        }
    }
    let base_dir: Str = { rt::owned(&dir) };
    let pid: i32 = rt::os::current_pid() as i32;
    let seed: u64 = rt::rt::temp_nonce(pid, what);
    Ok('find_2: {
        for attempt in 0u64..64 {
            let name: Str = rt::os::temp_name(&base_dir, what, pid, seed.wrapping_add(attempt));
            let fresh: bool = match 'try_4: {
                match rt::os::mkdir(&name, 448) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(Errno { code }) => {
                    if code == libc::EEXIST {
                        false
                    } else {
                        return Err(Errno { code });
                    }
                }
            };
            if fresh {
                break 'find_2 name;
            }
        }
        return Err(Errno { code: libc::EEXIST });
    })
}

// std/sys/fs/tree.blood
/// The `n`th name `std.os.replace_file` tries for its temp file beside `leaf` in `dir`:
/// `.<leaf>.heme-tmp-<pid>-<n>`, trimming `leaf` at a UTF-8 boundary when needed so the entry
/// never exceeds `NAME_MAX` (255 bytes).
pub fn temp_name(dir: &str, leaf: &str, pid: i32, n: u64) -> Str {
    rt::os::temp_name_in(rt::path::host_flavor(), dir, leaf, pid, n)
}

// std/sys/fs/tree.blood
/// The `n`th sibling temp path beside raw `leaf` in `dir` under `flavor`:
/// `<dir><sep>.<leaf>.heme-tmp-<pid>-<n>`, bounded to `NAME_MAX` (255 bytes).
pub fn temp_name_bytes_in(flavor: PathFlavor, dir: &[u8], leaf: &[u8], pid: i32, n: u64) -> OsPath {
    let mut suffix: Str = Str::lit(".heme-tmp-");
    rt::text::push_i64(&mut suffix, pid as i64);
    suffix.push_str("-");
    rt::text::push_u64(&mut suffix, n);
    let max_leaf: u64 = if suffix.len() as u64 + 1 < rt::TEMP_NAME_MAX {
        rt::TEMP_NAME_MAX - 1 - suffix.len() as u64
    } else {
        0
    };
    let cut: u64 = rt::raw_leaf_prefix_len(leaf, max_leaf);
    let mut name: Bytes = Bytes::with_capacity((1 + cut + suffix.len() as u64) as usize);
    rt::push_byte(&mut name, b'.');
    rt::push_bytes(&mut name, &leaf[..cut as usize]);
    rt::push_bytes(&mut name, suffix.as_bytes());
    rt::OsPath::from_bytes(dir).join_in(flavor, &name)
}

// std/sys/fs/tree.blood
/// The `n`th sibling temp path beside `leaf` in `dir` under `flavor`:
/// `<dir><sep>.<leaf>.heme-tmp-<pid>-<n>`, trimming `leaf` at a UTF-8 boundary so the entry
/// never exceeds `NAME_MAX` (255 bytes) and joining with flavor-appropriate separators.
pub fn temp_name_in(flavor: PathFlavor, dir: &str, leaf: &str, pid: i32, n: u64) -> Str {
    let mut suffix: Str = Str::lit(".heme-tmp-");
    rt::text::push_i64(&mut suffix, pid as i64);
    suffix.push_str("-");
    rt::text::push_u64(&mut suffix, n);
    let max_leaf: u64 = if suffix.len() as u64 + 1 < rt::TEMP_NAME_MAX {
        rt::TEMP_NAME_MAX - 1 - suffix.len() as u64
    } else {
        0
    };
    let cut: u64 = rt::utf8_prefix_len(leaf, max_leaf);
    let mut name: Str = if cut == leaf.len() as u64 {
        rt::str_concat(".", leaf)
    } else {
        rt::str_concat(".", &leaf[..cut as usize])
    };
    name.push_str(&suffix);
    rt::path::join_in(flavor, dir, &name)
}

// std/rt/term_exit/win_exit.blood
/// Arms the Windows abnormal-exit snapshot and installs `SetConsoleCtrlHandler`, leaving state in
/// `UPDATING` until the caller finishes switching modes and invokes `term_win_exit_end_op` (or
/// `term_win_exit_disarm` on failure). Returns `0` on success, `1` if allocation or
/// `SetConsoleCtrlHandler` failed (preserving `GetLastError`), `2` if already armed/updating, `3`
/// if a trap claimed teardown during entry, or `4` if a detached write worker remained active.
pub fn term_win_exit_arm(
    in_handle: u64,
    out_handle: u64,
    in_mode: u32,
    out_mode: u32,
    in_cp: u32,
    out_cp: u32,
) -> i32 {
    { 1 }
}

// std/rt/term_exit/win_exit.blood
/// Begins a forward-only Windows console write by transitioning `ARMED -> UPDATING`.
/// Returns `0` on success, `3` if already disarmed, updating, or restoring.
pub fn term_win_exit_begin_op() -> i32 {
    { 3 }
}

// std/rt/term_exit/win_exit.blood
/// Coordinates normal teardown with any concurrent Windows control handler or trap hook.
/// Returns `1` iff the caller claimed teardown, or `0` if abnormal exit already completed it.
pub fn term_win_exit_disarm() -> i32 {
    { 0 }
}

// std/rt/term_exit/win_exit.blood
/// Ends an arm/undo/write critical section by transitioning `UPDATING -> ARMED`.
/// Returns `0` on success, or `3` (after waiting for any in-flight restore) if preempted.
pub fn term_win_exit_end_op() -> i32 {
    { 3 }
}

// std/rt/term_exit/win_exit.blood
/// Publishes a complete LIFO undo byte slice into the inactive snapshot slot and leaves state in
/// `UPDATING` until `term_win_exit_end_op`. Returns `0` on success, `1` on null non-empty slice,
/// `2` if `buf.len() > 32768`, or `3` if already disarmed or restoring.
pub fn term_win_exit_set_undo(buf: &[u8]) -> i32 {
    { 3 }
}

// std/rt/term_exit/win_exit.blood
/// Bounded inverse-sequence write used by Windows normal close and rollback so a stalled console
/// cannot hang before `SetConsoleMode` / `SetConsoleCP` restoration. Returns `0` iff all bytes
/// wrote, `9` (`EBADF`) on invalid handle, `22` (`EINVAL`) on null non-empty slice, `138`
/// (`ETIMEDOUT`) on timeout, or `5` (`EIO`) otherwise.
pub fn term_win_exit_write_bounded(out_handle: u64, buf: &[u8], budget_ms: u32) -> i32 {
    let len: u64 = buf.len() as u64;
    if len == 0 {
        return 0;
    }
    { 5 }
}

// std/sys/fs/os.blood
pub fn unlink(path: &str) -> Result<(), Errno> {
    loop {
        let got: Attempt<()> = match 'try_2: {
            match rt::raw::os::libc::unlink(path) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Attempt::Done(()))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if let Some(value) = rt::os::settle(got)? {
            break value;
        } else {
            continue;
        }
    }
    Ok(())
}

// std/os/poll.blood
/// The CPU `uname(2)` wrote into `name`: the `machine` field, at byte 260 on Linux (its fourth
/// of six 65-byte fields) and byte 1024 on Darwin (its fifth of five 256-byte ones), compared
/// where the kernel left it, so the answer builds no `str` and allocates nothing.
pub fn uts_arch(name: UtsName) -> Option<CpuArch> {
    let at: u64 = if cfg!(target_os = "linux") { 260 } else { 1024 };
    if rt::uts_named(name, at, &rt::os::MACHINE_X86_64) {
        Some(CpuArch::X86_64)
    } else if rt::uts_named(name, at, &rt::os::MACHINE_AARCH64) {
        Some(CpuArch::Aarch64)
    } else {
        None
    }
}

// std/sys/fs/os.blood
/// Writes all of `bytes` to `fd`, writing again after each short write.
pub fn write_all(fd: Fd, bytes: &[u8]) -> Result<(), Errno> {
    rt::os::write_raw_all(fd.raw, bytes)
}

// std/sys/fs/os.blood
/// Writes all of `bytes` to raw descriptor `raw`, retrying `EINTR` and continuing short writes.
pub fn write_raw_all(raw: i32, bytes: &[u8]) -> Result<(), Errno> {
    let mut written: u64 = 0;
    rt::write_posix_all(raw, bytes, &mut written)
}

// std/os/fd.blood
/// Writes `bytes` to stderr (`fd 2`) via thread-safe `FdAtSys.write` on POSIX,
/// ignoring secondary errors. Windows consoles use `WriteConsoleW` for valid UTF-8.
pub fn write_stderr(bytes: &[u8]) {
    let mut written: u64 = 0;
    let _ = rt::write_std_raw(2, bytes, &mut written);
}

// std/os/fd/statx.blood
/// Zero-initialized `StatxBuf` for reuse across `DirFd.statx_in` / `DirFd.statx_self` calls.
pub fn zero_statx() -> StatxBuf {
    StatxBuf {
        mask: 0,
        blksize: 0,
        attributes: 0,
        nlink: 0,
        uid: 0,
        gid: 0,
        mode: 0,
        pad0: 0,
        ino: 0,
        size: 0,
        blocks: 0,
        attributes_mask: 0,
        atime_sec: 0,
        atime_nsec: 0,
        atime_pad: 0,
        btime_sec: 0,
        btime_nsec: 0,
        btime_pad: 0,
        ctime_sec: 0,
        ctime_nsec: 0,
        ctime_pad: 0,
        mtime_sec: 0,
        mtime_nsec: 0,
        mtime_pad: 0,
        rdev_major: 0,
        rdev_minor: 0,
        dev_major: 0,
        dev_minor: 0,
        spare: [0u64; 14],
    }
}

// std/os/fd.blood
/// Borrows an optional open descriptor without consuming or dismantling it, tying the returned
/// [[std.os.BorrowedFd]]'s borrow origin directly to `opt`.
pub fn borrow_fd_opt(opt: Option<Fd>) -> Option<BorrowedFd> {
    match opt {
        Some(f) => Some(rt::os::wrap_borrowed_fd(f.raw)),
        None => None,
    }
}

// std/sys/fs/os.blood
/// Atomically exchanges the directory entries at `from` and `to` without following a trailing
/// symbolic link on either path (`syscall(SYS_renameat2, AT_FDCWD, ..., RENAME_EXCHANGE)` on Linux;
/// `renameatx_np(AT_FDCWD, ..., RENAME_SWAP)` on macOS), retrying `EINTR`. Both entries must already exist
/// and may differ in kind (for example a regular file and a directory, or a file and a symbolic
/// link). Exchanging a path with itself is a no-op when it exists and fails `ENOENT` when missing.
/// Never falls back to a non-atomic three-way rename: Windows fails `ENOTSUP`, WASM fails
/// `ENOSYS`, and filesystems without swap support propagate the kernel error unchanged. Rejects
/// embedded NUL bytes with `EINVAL` and empty paths with `ENOENT`.
pub fn exchange(from: &str, to: &str) -> Result<(), Errno> {
    if rt::text::find_byte_in(from, 0, from.len() as u64, 0) < from.len() as u64
        || rt::text::find_byte_in(to, 0, to.len() as u64, 0) < to.len() as u64
    {
        return Err(Errno { code: libc::EINVAL });
    }
    if from.is_empty() || to.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    rt::os::unix_rename_at_flags(
        rt::os::AT_FDCWD,
        from,
        rt::os::AT_FDCWD,
        to,
        rt::os::RENAME_EXCHANGE,
        rt::os::RENAME_SWAP,
    )
}

// std/sys/fs/tree.blood
/// Presence probe (`lstat`) over raw OS-byte `path`, matching [[std.os.exists]].
pub fn exists_bytes(path: &[u8]) -> Result<bool, Errno> {
    let mut st: CStat = rt::sys::zero_stat();
    let code: i32 = rt::os::lstat_bytes_code(path, &mut st);
    if code == libc::ENOENT || code == libc::ENOTDIR {
        Ok(false)
    } else if code != 0 {
        Err(Errno { code })
    } else {
        Ok(true)
    }
}

// std/sys/fs/os.blood
/// Takes or probes the advisory lock `mode` names on the file open as `fd`. Fails `ENOSYS`
/// cleanly on targets without OS file locking (`wasm`).
pub fn flock(fd: Fd, mode: FlockMode) -> Result<(), Errno> {
    let raw: i32 = fd.raw;
    match mode {
        FlockMode::RangeShared { start, len } => {
            rt::posix_range_lock(raw, start, len, 0)?;
            return Ok(());
        }
        FlockMode::RangeExclusive { start, len } => {
            rt::posix_range_lock(raw, start, len, 1)?;
            return Ok(());
        }
        FlockMode::RangeTestExclusive { start, len } => {
            rt::posix_range_lock(raw, start, len, 2)?;
            return Ok(());
        }
        FlockMode::RangeUnlock { start, len } => {
            rt::posix_range_lock(raw, start, len, 3)?;
            return Ok(());
        }
        _ => {}
    }
    loop {
        let got: Attempt<()> = match 'try_2: {
            match rt::raw::os::libc::flock(raw, rt::os::flock_flags(mode)) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Attempt::Done(()))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if let Some(value) = rt::os::settle(got)? {
            break value;
        } else {
            continue;
        }
    }
    Ok(())
}

// std/os/fd/paths.blood
/// Hard-links raw OS-byte `from` to `to`, failing `EEXIST` when `to` already exists.
pub fn link_bytes(from: &[u8], to: &[u8]) -> Result<(), Errno> {
    if from.is_empty() || to.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    let b1: Bytes = rt::heap_cpath_buf(from)?;
    let b2: Bytes = rt::heap_cpath_buf(to)?;
    rt::linkat_cpath_raw(
        rt::os::AT_FDCWD,
        rt::cpath_in_bytes(&b1, 0, from.len() as u64)?,
        rt::os::AT_FDCWD,
        rt::cpath_in_bytes(&b2, 0, to.len() as u64)?,
        0,
    )?;
    if b1[from.len()] != 0 || b2[to.len()] != 0 {
        return Err(Errno { code: libc::EINVAL });
    };
    Ok(())
}

// std/sys/fs/stat.blood
/// Lists `path` as [[std.os.list_dir]] does, and also returns the raw bytes of every name that is
/// not valid UTF-8 (`invalid`), so a caller can report a name no `str` spells instead of losing
/// it. One directory pass; unsorted, like `std.os.list_dir`.
pub fn list_dir_lossless(path: &str) -> Result<DirListing, Errno> {
    let mut out: Vec<DirEntry> = Vec::new();
    let mut invalid: Vec<Vec<u8>> = Vec::new();
    let code: i32 = rt::list_into_lossless(path, &mut out, &mut invalid);
    if code != 0 {
        return Err(Errno { code });
    }
    Ok(DirListing {
        entries: out,
        invalid,
    })
}

// std/os/fd/paths.blood
/// `lstat`s raw OS-byte `path` without following symlinks.
pub fn lstat_bytes(path: &[u8]) -> Result<CStat, Errno> {
    let mut st: CStat = rt::sys::zero_stat();
    let code: i32 = rt::os::lstat_bytes_code(path, &mut st);
    if code != 0 {
        return Err(Errno { code });
    }
    Ok(st)
}

// std/sys/fs/tree.blood
/// Makes the directory `path` and every missing one above it, like `mkdir -p`. Empty paths
/// and interior NUL bytes fail `EINVAL`. A directory or a symlink already standing at a step is
/// fine; anything else in the way fails that step's `EEXIST`, and deeper steps are not made.
/// The drivers' `make_dir` shapes this by hand.
pub fn mkdir_all(path: &str) -> Result<(), Errno> {
    if path.is_empty() || rt::text::find_byte_in(path, 0, path.len() as u64, 0) < path.len() as u64
    {
        return Err(Errno { code: libc::EINVAL });
    }
    let end: u64 = rt::path::trim_slashes(path);
    if end > 0 && rt::mkdir_all_leaf((&path[..end as usize]).as_bytes()) {
        return Ok(());
    }
    for i in 1..end + 1 {
        if (i == end || path.as_bytes()[i as usize] == 47)
            && path.as_bytes()[(i - 1) as usize] != 47
        {
            let part: Str = Str::from(&path[..i as usize]);
            match 'try_2: {
                {
                    match rt::raw::sys::fs_sys::mkdir(&part, 511) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                }
                Ok(())
            } {
                Ok(()) => {}
                Err(Errno { code }) => {
                    if code != libc::EEXIST || !rt::is_dir_or_link(&part) {
                        return Err(Errno { code });
                    }
                }
            };
        }
    }
    Ok(())
}

// std/os/fd/paths.blood
/// Creates directory at raw OS-byte `path` with permission bits `mode`.
pub fn mkdir_bytes(path: &[u8], mode: u32) -> Result<(), Errno> {
    if path.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    rt::with_cpath_bytes::<_, ()>(path, |p| -> Result<_, Errno> {
        {
            rt::mkdirat_cpath_raw(rt::os::AT_FDCWD, p, mode)?;
            Ok(())
        }
    })
    .map_err(|e| match e {
        rt::OneOf2::A(e) => e,
        rt::OneOf2::B(e) => e,
    })?;
    Ok(())
}

// std/sys/fs/os.blood
/// Read-only memory-mapped view of the regular file at raw OS-byte `path`, closing the descriptor
/// before returning. Opens with `O_NONBLOCK` so a planted FIFO reaches `fstat` (and fails
/// `EINVAL` as non-regular) instead of blocking forever for a writer.
pub fn mmap_ro_bytes(path: &[u8]) -> Result<ReadMap, Errno> {
    let fd: Fd = rt::os::open_bytes(path, rt::MMAP_RO_OPEN_FLAGS, 0)?;
    let end_1__ = { rt::mmap_ro_fd_range(fd, None) };
    rt::os::close_quiet(fd);
    end_1__
}

// std/os/fd/paths.blood
/// Opens raw OS-byte `path` (supporting arbitrary non-UTF-8 POSIX filenames) with `flags` and
/// permission bits `mode` (`O_CLOEXEC` forced), rejecting embedded NUL bytes with `EINVAL`.
pub fn open_bytes(path: &[u8], flags: i32, mode: u32) -> Result<Fd, Errno> {
    if path.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    Ok(rt::wrap_fd_raw(rt::openat_slice_raw(
        rt::os::AT_FDCWD,
        path,
        flags,
        mode,
    )?))
}

// std/sys/fs/os.blood
/// Appends the whole of the file at raw OS-byte `path` to `into`.
pub fn read_file_bytes(path: &[u8], into: &mut Bytes) -> Result<(), Errno> {
    let fd: Fd = rt::os::open_bytes(path, rt::os::O_RDONLY, 0)?;
    let start_len: u64 = into.len() as u64;
    let read_err: Option<i32> = match 'try_1: {
        match rt::read_to_end(fd, into) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Errno { code }) => Some(code),
    };
    match read_err {
        Some(code) => {
            rt::os::close_quiet(fd);
            Err(Errno { code })
        }
        None => {
            match 'try_2: {
                match rt::os::close(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };

                Ok(())
            } {
                Ok(()) => {}
                Err(Errno { code }) => {
                    into.truncate(start_len as usize);
                    return Err(Errno { code });
                }
            };
            Ok(())
        }
    }
}

// std/sys/fs/os.blood
/// Moves `from` to `to` in one step, replacing any file at `to`.
pub fn rename(from: &str, to: &str) -> Result<(), Errno> {
    loop {
        let got: Attempt<()> = match 'try_2: {
            match rt::raw::os::libc::rename(from, to) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Attempt::Done(()))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if let Some(value) = rt::os::settle(got)? {
            break value;
        } else {
            continue;
        }
    }
    Ok(())
}

// std/os/fd/paths.blood
/// Atomically renames raw OS-byte `from` over `to`.
pub fn rename_bytes(from: &[u8], to: &[u8]) -> Result<(), Errno> {
    if from.is_empty() || to.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    let b1: Bytes = rt::heap_cpath_buf(from)?;
    let b2: Bytes = rt::heap_cpath_buf(to)?;
    rt::renameat_cpath_raw(
        rt::os::AT_FDCWD,
        rt::cpath_in_bytes(&b1, 0, from.len() as u64)?,
        rt::os::AT_FDCWD,
        rt::cpath_in_bytes(&b2, 0, to.len() as u64)?,
    )?;
    if b1[from.len()] != 0 || b2[to.len()] != 0 {
        return Err(Errno { code: libc::EINVAL });
    };
    Ok(())
}

// std/sys/fs/tree.blood
/// Durable crash-safe atomic replacement of raw OS-byte `path` (`Durability.Synced`).
pub fn save_atomic_bytes(path: &[u8], bytes: &[u8]) -> Result<(), Errno> {
    rt::os::replace_file_bytes(path, bytes, Durability::Synced)
}

// std/os/fd/paths.blood
/// `stat`s raw OS-byte `path` (following symlinks).
pub fn stat_bytes(path: &[u8]) -> Result<CStat, Errno> {
    if path.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    let mut st: CStat = rt::sys::zero_stat();
    rt::fstatat_slice_raw(rt::os::AT_FDCWD, path, &mut st, 0)?;
    Ok(st)
}

// std/os/fd/paths.blood
/// Creates a symbolic link at `link` pointing to `target` (`symlinkat(AT_FDCWD, ...)`), matching
/// `symlink(2)` semantics without opening the parent directory. Rejects empty paths with `ENOENT`,
/// embedded NULs with `EINVAL`, retries `EINTR`, and fails `ENOSYS` on Windows and WASM.
pub fn symlink(target: &str, link: &str) -> Result<(), Errno> {
    if target.is_empty() || link.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    let b1: Bytes = rt::heap_cpath_buf(target.as_bytes())?;
    let b2: Bytes = rt::heap_cpath_buf(link.as_bytes())?;
    rt::symlinkat_cpath_raw(
        rt::cpath_in_bytes(&b1, 0, target.len() as u64)?,
        rt::os::AT_FDCWD,
        rt::cpath_in_bytes(&b2, 0, link.len() as u64)?,
    )?;
    if b1[target.len()] != 0 || b2[link.len()] != 0 {
        return Err(Errno { code: libc::EINVAL });
    };
    Ok(())
}

// std/sys/fs/os.blood
/// Flushes `fd`'s written bytes as `mode` asks: the ordered data flush, or the stable one.
pub fn sync_as(fd: Fd, mode: SyncMode) -> Result<(), Errno> {
    match mode {
        SyncMode::Ordered => rt::os::sync_ordered(fd),
        SyncMode::Stable => rt::os::sync(fd),
    }
}

// std/sys/fs/os.blood
/// Flushes directory at raw OS-byte `dir` (`b""` is the working directory `b"."`).
pub fn sync_dir_bytes(dir: &[u8]) -> Result<(), Errno> {
    let at: &[u8] = if dir.is_empty() { &b"."[..] } else { dir };
    let fd: Fd = rt::os::open_bytes(at, rt::os::O_RDONLY | rt::os::o_directory(), 0)?;
    let err: Option<i32> = match 'try_1: {
        match rt::os::sync(fd) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Errno { code }) => {
            if code == libc::EINVAL || code == libc::ENOTSUP {
                None
            } else {
                Some(code)
            }
        }
    };
    match err {
        Some(code) => {
            rt::os::close_quiet(fd);
            Err(Errno { code })
        }
        None => rt::os::close(fd),
    }
}

// std/os/fd/paths.blood
/// `lstat`s raw OS-byte `path` into `st` without following symlinks: `0`, or the `errno`.
pub fn lstat_bytes_code(path: &[u8], st: &mut CStat) -> i32 {
    if path.is_empty() {
        return libc::ENOENT;
    }
    match 'try_1: {
        match rt::fstatat_slice_raw(rt::os::AT_FDCWD, path, st, rt::os::AT_SYMLINK_NOFOLLOW) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/sys/fs/tree.blood
/// Replaces the file at `path` with `bytes` so the save survives a crash or power loss once it
/// returns: `std.os.replace_file` with `Durability.Synced`.
pub fn save_atomic(path: &str, bytes: &[u8]) -> Result<(), Errno> {
    rt::os::replace_file(path, bytes, Durability::Synced)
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

// std/sys/fs/os.blood
/// The most bytes one `read` or `write` call asks for: macOS rejects counts over `INT_MAX`
/// and Linux caps one call at `0x7ffff000`, so bigger transfers go in chunks.
pub const IO_MAX: u64 = 1073741824;

// std/os/fd/dir.blood
pub(crate) fn wrap_borrowed_dir_fd(raw: i32) -> BorrowedDirFd {
    BorrowedDirFd {
        inner: rt::wrap_borrowed_fd_raw(raw),
    }
}

// std/os/fd/dir.blood
pub(crate) fn open_dir_flags(path: &str, extra: i32) -> Result<DirFd, Errno> {
    Ok(DirFd {
        raw: rt::open_raw(path, rt::os::O_RDONLY | rt::os::o_directory() | extra, 0)?,
    })
}

// std/os/fd/dir.blood
/// The running host's `O_DIRECTORY` flag for `std.os.open`, refusing non-directories with
/// `ENOTDIR`.
pub fn o_directory() -> i32 {
    if !cfg!(target_os = "linux") {
        1048576
    } else {
        rt::os::o_directory_for(true, rt::os::host_cpu())
    }
}

// std/os/fd/pin_pool.blood
pub(crate) fn unwrap_pin_pool(pool: DirPinPool) -> DirPinInner {
    match pool {
        DirPinPool { cell } => rt::Mutex::into_inner(cell),
    }
}

// std/os/fd/pin_pool.blood
pub(crate) fn mk_pin_pool(budget: u32) -> DirPinPool {
    DirPinPool {
        cell: rt::Mutex::new(DirPinInner {
            pool_id: rt::next_dir_pin_pool_id(),
            slots: Vec::new(),
            free_list: Vec::new(),
            pinned: 0,
            budget,
        }),
    }
}

// std/os/fd/pin_pool.blood
pub(crate) fn mk_dir_pin(pool_id: u64, slot: u32, gen_: u32) -> DirPin {
    DirPin {
        pool_id,
        slot,
        gen_,
    }
}

// std/os/fd/pin_pool.blood
pub(crate) fn pin_pool_cell(pool: &DirPinPool) -> &rt::sync::Mutex<DirPinInner> {
    &pool.cell
}

// std/os/fd/pin_pool.blood
pub(crate) fn dir_pin_gen(p: DirPin) -> u32 {
    p.gen_
}

// std/os/fd/pin_pool.blood
pub(crate) fn dir_pin_pool_id(p: DirPin) -> u64 {
    p.pool_id
}

// std/os/fd/pin_pool.blood
pub(crate) fn dir_pin_slot(p: DirPin) -> u32 {
    p.slot
}

// std/os/fd/statx.blood
pub const STATX_NLINK: u32 = 4;

// std/os/fd/statx.blood
pub const STATX_SIZE: u32 = 512;

// std/os/fd/statx.blood
/// Linux `statx(2)` field request mask bits (`<linux/stat.h>`).
pub const STATX_TYPE: u32 = 1;

// std/os.blood
/// Raw OS bytes of the `index`th command-line argument after the program's own name
/// (`argv[index + 1]`), or `None` past the last, without UTF-8 validation on POSIX. On Windows
/// (when reading the process command line), returns UTF-8 bytes decoded from UTF-16
/// `GetCommandLineW()`.
///
/// Reads through the active `std.sys.Env`; [[std.os.args]] gives the same arguments as text.
pub fn arg_bytes(index: u64) -> Option<Bytes> {
    rt::sys::env::arg_bytes(index)
}

// std/os/poll.blood
pub const EPOLLERR: u32 = 8;

// std/os/poll.blood
pub const EPOLLHUP: u32 = 16;

// std/os/poll.blood
pub const EPOLLIN: u32 = 1;

// std/os/poll.blood
pub const EPOLLOUT: u32 = 4;

// std/os/poll.blood
pub const EPOLLRDHUP: u32 = 8192;

// std/os/poll.blood
pub const EV_EOF: u16 = 32768;

// std/os/poll.blood
pub const EV_ERROR: u16 = 16384;

// std/os/poll.blood
/// `ep_apply` for `arch`: one wait's changes read the CPU once and hand it down.
pub fn ep_apply_for(arch: CpuArch, ep: i32, c: Kevent64) -> i32 {
    let off: bool = (c.flags & (rt::os::EV_DELETE | rt::os::EV_DISABLE)) != 0;
    let on: bool = (c.flags & (rt::os::EV_ADD | rt::os::EV_ENABLE)) != 0;
    if c.filter == rt::os::EVFILT_READ || c.filter == rt::os::EVFILT_WRITE {
        if c.ident >= rt::os::EP_FD_LIMIT {
            return libc::EINVAL;
        }
        let fd: i32 = c.ident as i32;
        let read: bool = c.filter == rt::os::EVFILT_READ;
        if off {
            if read {
                rt::os::ep_ctl(
                    ep,
                    rt::os::EPOLL_CTL_DEL,
                    fd,
                    rt::os::ep_entry_for(arch, 0, 0),
                )
            } else {
                rt::ep_update_io(arch, ep, fd, None)
            }
        } else if on {
            let edge: u32 = if (c.flags & rt::os::EV_CLEAR) != 0 {
                rt::os::EPOLLET
            } else {
                0
            };
            let once: u32 = if (c.flags & rt::os::EV_ONESHOT) != 0 {
                rt::os::EPOLLONESHOT
            } else {
                0
            };
            let want: u32 = if read {
                rt::os::EPOLLIN | rt::os::EPOLLRDHUP
            } else {
                rt::os::EPOLLOUT
            };
            let bits = want | edge | once;
            let code = rt::os::ep_arm_for(arch, ep, rt::os::EPOLL_CTL_ADD, fd, bits, c.udata);
            if code == libc::EEXIST {
                rt::ep_update_io(arch, ep, fd, Some((bits, c.udata)))
            } else {
                code
            }
        } else {
            0
        }
    } else if c.filter == rt::os::EVFILT_SIGNAL {
        0
    } else {
        libc::EINVAL
    }
}

// std/os/poll.blood
/// The `data` word of event `index` in `buffer`: its low half at `layout.data_at`, high after.
pub fn ep_event_data(buffer: EpollEvents, layout: EpollLayout, index: u64) -> u64 {
    rt::os::ep_event_data_in(&buffer.words, layout, index)
}

// std/os/poll.blood
/// The `events` bits of event `index` in `buffer`, at `layout`'s stride.
pub fn ep_event_flags(buffer: EpollEvents, layout: EpollLayout, index: u64) -> u32 {
    rt::os::ep_event_flags_in(&buffer.words, layout, index)
}

// std/os/poll.blood
pub fn ep_kevent(ident: u64, filter: i16, flags: u16, data: i64, udata: u64) -> Kevent64 {
    Kevent64 {
        ident,
        filter,
        flags,
        data,
        udata,
        fflags: 0,
        ext: [0u64; 2],
    }
}

// std/os/poll.blood
/// The descriptor an `EpollEvent.data` word names.
pub fn ep_tag_fd(data: u64) -> i32 {
    ((data >> rt::os::EP_FD_SHIFT) & rt::os::EP_FD_MASK) as i32
}

// std/os/poll.blood
/// The tag an `EpollEvent.data` word carries.
pub fn ep_tag_udata(data: u64) -> u64 {
    data & rt::os::EP_UDATA
}

// std/os/poll.blood
/// The kernel's `epoll_event` shape for `arch`.
pub fn epoll_layout(arch: CpuArch) -> EpollLayout {
    match arch {
        CpuArch::X86_64 => EpollLayout {
            stride: 3,
            data_at: 1,
        },
        CpuArch::Aarch64 => EpollLayout {
            stride: 4,
            data_at: 2,
        },
    }
}

// std/os/net.blood
/// `timeout` in whole milliseconds rounded up (what `poll` and `epoll_wait` take): `-1` for none,
/// `0` for `sec < 0` or `sec == 0` with `nsec <= 0`, and `1` for positive sub-millisecond values
/// (`sec == 0`, `0 < nsec < 1_000_000`). For `sec >= 0`, `sec` is clamped to `2_000_000` and `nsec`
/// to `0..=999_999_999`; negative `sec` returns `0` instead of clamping so its `nsec` never waits.
pub fn timeout_ms(timeout: Option<Timespec>) -> i32 {
    match timeout {
        None => -1,
        Some(t) => {
            if t.sec < 0 {
                0
            } else {
                let sec: i64 = if t.sec > 2000000 { 2000000 } else { t.sec };
                let nsec: i64 = if t.nsec < 0 {
                    0
                } else if t.nsec > 999999999 {
                    999999999
                } else {
                    t.nsec
                };
                (sec * 1000 + (nsec + 999999) / 1000000) as i32
            }
        }
    }
}

// std/sys/fs/stat.blood
/// `lstat`s `path` into `st`, which describes a symbolic link itself rather than its target:
/// `0`, or the `errno` it failed with.
pub fn lstat_code(path: &str, st: &mut CStat) -> i32 {
    match 'try_1: {
        Ok({
            match rt::raw::sys::fs_sys::lstat(path, st) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            0
        })
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/os/poll.blood
/// Queries the host CPU directly from the OS (`GetNativeSystemInfo` on Windows, `uname(2)` on
/// POSIX) into a stack buffer without consulting `getenv("OS")`, so scoped worker threads can
/// query CPU record layouts without touching the unsynchronized process environment.
pub(crate) fn uname_arch_raw() -> Option<CpuArch> {
    {
        let mut name: UtsName = UtsName { bytes: [0u8; 1536] };
        let rc: i32 = rt::raw::os::uname_sys::uname(&mut name);
        if rc < 0 {
            return None;
        }
        rt::os::uts_arch(name)
    }
}

// std/os/fd/limits.blood
pub(crate) fn getrlimit_once(res_id: i32, rl: &mut RlimitBuf) -> Result<(), Errno> {
    {
        let _ = rt::raw::os::fd_at_sys::getrlimit(res_id, rl)?;
        Ok(())
    }
}

// std/os/fd/dir.blood
/// `O_NOFOLLOW` for the given OS and CPU: Darwin `256` (`0x100`), Linux `x86_64` `131072`
/// (`0400000`), Linux `aarch64` `32768` (`0100000`).
pub fn o_nofollow_for(is_linux: bool, arch: CpuArch) -> i32 {
    if !is_linux {
        256
    } else {
        match arch {
            CpuArch::Aarch64 => 32768,
            CpuArch::X86_64 => 131072,
        }
    }
}

// std/sys/fs/os.blood
/// Removes an empty directory at `path`.
pub fn rmdir(path: &str) -> Result<(), Errno> {
    {
        let _ = rt::raw::sys::fs_sys::rmdir(path)?;
        Ok(())
    }
}

// std/os/fd/paths.blood
/// Removes empty directory at raw OS-byte `path`.
pub fn rmdir_bytes(path: &[u8]) -> Result<(), Errno> {
    if path.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    rt::unlinkat_slice_raw(rt::os::AT_FDCWD, path, rt::os::AT_REMOVEDIR)
}

// std/sys/fs/os.blood
/// The bytes `std.os.SelfBuf` holds — the count `_NSGetExecutablePath` is offered. The call
/// writes no length back on success, so the path ends at the buffer's first NUL.
pub const SELF_BUF_LEN: u32 = 1024;

// std/sys/fs/os.blood
/// The place of the first NUL among `b`'s bytes, or none: `_NSGetExecutablePath` writes no
/// length back on success, so the path is the bytes before that NUL.
pub fn self_end(b: SelfBuf) -> Option<u64> {
    'find_1: {
        for i in 0..rt::os::SELF_BUF_LEN as u64 {
            if b.bytes[i as usize] == 0 {
                break 'find_1 Some(i);
            }
        }
        None
    }
}

// std/sys/fs/os.blood
/// Creates a single directory at `path` with POSIX permission bits `mode` (ignored on Windows).
pub fn mkdir(path: &str, mode: u32) -> Result<(), Errno> {
    {
        let _ = rt::raw::sys::fs_sys::mkdir(path, mode)?;
        Ok(())
    }
}

// std/os/poll.blood
pub const MACHINE_AARCH64: [&str; 2] = ["aarch64", "arm64"];

// std/os/poll.blood
/// The names a CPU answers to: `uname(2)`'s `machine` field spells each architecture both
/// ways, so its reader takes this one table.
pub const MACHINE_X86_64: [&str; 2] = ["x86_64", "amd64"];

// std/os/poll.blood
/// A terminal's quit key, the sibling of `SIGINT` a shell keeps for a core dump.
pub const SIGQUIT: i32 = 3;

// std/os/poll.blood
pub const SIGUSR1: i32 = if cfg!(target_os = "linux") { 10 } else { 30 };

// std/os/poll.blood
pub const SIGUSR2: i32 = if cfg!(target_os = "linux") { 12 } else { 31 };

// std/sys/fs/os.blood
pub const FD_CLOEXEC: i32 = 1;

// std/os/poll.blood
/// Darwin `<time.h>`'s `CLOCK_UPTIME_RAW` (8): matches `mach_absolute_time()` (~41 ns ticks on
/// Apple Silicon) and pauses while the system is asleep, matching Linux `CLOCK_MONOTONIC`.
pub const CLOCK_UPTIME_RAW: i32 = 8;

// std/os/fd.blood
pub(crate) fn wrap_borrowed_fd(raw: i32) -> BorrowedFd {
    BorrowedFd { raw }
}

// std/sys/fs/os.blood
/// Linux `renameat2(2)` flag that atomically exchanges two existing entries (`<linux/fs.h>`).
pub const RENAME_EXCHANGE: u32 = 2;

// std/sys/fs/os.blood
/// Darwin `renamex_np(2)` / `renameatx_np(2)` flag that atomically exchanges two existing entries
/// (`<sys/stdio.h>`).
pub const RENAME_SWAP: u32 = 2;

// std/sys/fs/os.blood
/// Shared Linux `renameat2(2)` / macOS `renameatx_np(2)` helper with `EINTR` retry, used by
/// [[std.os.exchange]], [[publish_rename_noreplace]], and `std/os/unix.blood`'s
/// `unix_publish_noreplace`.
pub(crate) fn unix_rename_at_flags(
    from_dirfd: i32,
    from: &str,
    to_dirfd: i32,
    to: &str,
    linux_flags: u32,
    macos_flags: u32,
) -> Result<(), Errno> {
    if cfg!(target_os = "linux") {
        let nr = rt::linux_renameat2_nr()?;
        let fdfd = from_dirfd as i64;
        let tdfd = to_dirfd as i64;
        let flags = linux_flags as i64;
        loop {
            let got: Attempt<()> = match 'try_2: {
                {
                    let _ = match rt::raw::os::exchange_sys::renameat2_sys(
                        nr, fdfd, from, tdfd, to, flags,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                }
                Ok(Attempt::Done(()))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted(code),
            };
            if matches!(rt::os::settle(got)?, Some(_)) {
                break;
            }
        }
        Ok(())
    } else if cfg!(target_os = "macos") {
        loop {
            let got: Attempt<()> = match 'try_4: {
                {
                    let _ = match rt::raw::os::exchange_sys::renameatx_np_sys(
                        from_dirfd,
                        from,
                        to_dirfd,
                        to,
                        macos_flags,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                }
                Ok(Attempt::Done(()))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted(code),
            };
            if matches!(rt::os::settle(got)?, Some(_)) {
                break;
            }
        }
        Ok(())
    } else {
        Err(Errno { code: libc::ENOSYS })
    }
}

// std/sys/fs/os.blood
/// The `flock` operation `mode` names — public, like `std.os.full_sync_unsupported`, so a
/// test can read the rule the raw `std.os.Libc.flock` flags spell (`0` for byte-range `fcntl` asks).
pub fn flock_flags(mode: FlockMode) -> i32 {
    match mode {
        FlockMode::Shared => rt::os::LOCK_SH,
        FlockMode::SharedNonBlocking => rt::os::LOCK_SH | rt::os::LOCK_NB,
        FlockMode::Exclusive => rt::os::LOCK_EX,
        FlockMode::ExclusiveNonBlocking => rt::os::LOCK_EX | rt::os::LOCK_NB,
        FlockMode::Unlock => rt::os::LOCK_UN,
        _ => 0,
    }
}

// std/sys/fs/tree.blood
/// Atomically replaces raw OS-byte `path` with `bytes`, matching [[std.os.replace_file]]
/// (new files are created with mode `0600`).
pub fn replace_file_bytes(path: &[u8], bytes: &[u8], durability: Durability) -> Result<(), Errno> {
    rt::os::replace_file_bytes_with_mode(path, bytes, durability, 384)
}

// std/sys/fs/os.blood
/// Flushes `fd`'s written bytes to stable storage: `fsync` on Linux, `fcntl(F_FULLFSYNC)` on
/// macOS, and `FlushFileBuffers` on Windows.
pub fn sync(fd: Fd) -> Result<(), Errno> {
    let raw: i32 = fd.raw;
    if cfg!(target_os = "linux") {
        loop {
            let got: Attempt<()> = match 'try_2: {
                match rt::raw::os::libc::fsync(raw) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(Attempt::Done(()))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted(code),
            };
            if let Some(value) = rt::os::settle(got)? {
                break value;
            } else {
                continue;
            }
        }
        Ok(())
    } else {
        rt::fcntl_or_fsync(raw, rt::os::F_FULLFSYNC)
    }
}

// std/sys/fs/os.blood
/// The ordered flush `std.os.sync_as`'s `Ordered` asks for: `fdatasync` on Linux,
/// `fcntl(F_BARRIERFSYNC)` on macOS, `FlushFileBuffers` on Windows.
pub fn sync_ordered(fd: Fd) -> Result<(), Errno> {
    let raw: i32 = fd.raw;
    if cfg!(target_os = "linux") {
        loop {
            let got: Attempt<()> = match 'try_2: {
                match rt::raw::os::libc::fdatasync(raw) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(Attempt::Done(()))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted(code),
            };
            if let Some(value) = rt::os::settle(got)? {
                break value;
            } else {
                continue;
            }
        }
        Ok(())
    } else {
        rt::fcntl_or_fsync(raw, rt::os::F_BARRIERFSYNC)
    }
}

// std/sys/fs/os.blood
/// Appends the whole of the file at `path` to `into`.
pub fn read_file(path: &str, into: &mut Bytes) -> Result<(), Errno> {
    let fd: Fd = rt::os::open(path, rt::os::O_RDONLY, 0)?;
    let start_len: u64 = into.len() as u64;
    let read_err: Option<i32> = match 'try_1: {
        match rt::read_to_end(fd, into) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Errno { code }) => Some(code),
    };
    match read_err {
        Some(code) => {
            rt::os::close_quiet(fd);
            Err(Errno { code })
        }
        None => {
            match 'try_2: {
                match rt::os::close(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };

                Ok(())
            } {
                Ok(()) => {}
                Err(Errno { code }) => {
                    into.truncate(start_len as usize);
                    return Err(Errno { code });
                }
            };
            Ok(())
        }
    }
}

// std/os/fd/paths.blood
/// Unlinks raw OS-byte `path` without following symlinks.
pub fn unlink_bytes(path: &[u8]) -> Result<(), Errno> {
    if path.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    rt::unlinkat_slice_raw(rt::os::AT_FDCWD, path, 0)
}

// std/os/fd/paths.blood
/// Sets access and modification timestamps on `path` (`utimensat(AT_FDCWD, ...)`) without opening
/// a directory descriptor. Pass `0` to follow a trailing symbolic link or
/// `std.os.AT_SYMLINK_NOFOLLOW` to update the link itself. Rejects empty `path` with `ENOENT`,
/// embedded NULs with `EINVAL`, retries `EINTR`, and fails `ENOSYS` on Windows and WASM.
pub fn utimens(path: &str, times: FileTimes, flags: i32) -> Result<(), Errno> {
    if path.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    rt::with_cpath_bytes::<_, ()>(path.as_bytes(), |p| -> Result<_, Errno> {
        {
            rt::utimensat_cpath_raw(rt::os::AT_FDCWD, p, times, flags)?;
            Ok(())
        }
    })
    .map_err(|e| match e {
        rt::OneOf2::A(e) => e,
        rt::OneOf2::B(e) => e,
    })?;
    Ok(())
}

// std/sys/host.blood
/// `tcsetattr`'s "after the output drains, dropping unread input", the same on both.
pub const TCSAFLUSH: i32 = 2;

// std/sys/fs/tree.blood
/// Replaces the file at `path` with `bytes` atomically, with `durability`: writes a new
/// `.<leaf>.heme-tmp-<pid>-<n>` beside it (`O_EXCL`, mode `0600`, so two writers never share
/// one and partial writes are never group/world-readable), preserves an existing regular target's
/// `0o777` permission bits via `fchmod` (leaving new files `0600`), then renames it over `path`.
/// A failure before the `rename` leaves `path` as it was and no temp file behind; a `Synced`
/// failure after it (flushing the directory) leaves the new bytes there, not yet safe from a
/// crash. Two processes saving one path each land whole; the last `rename` wins.
pub fn replace_file(path: &str, bytes: &[u8], durability: Durability) -> Result<(), Errno> {
    rt::os::replace_file_bytes(path.as_bytes(), bytes, durability)
}

// std/os/fd/cpath.blood
pub(crate) fn statx_cpath_raw(
    raw_dir: i32,
    p: RawCPath,
    flags: i32,
    mask: u32,
    stx: &mut StatxBuf,
) -> Result<(), Errno> {
    if !cfg!(target_os = "linux") {
        return Err(Errno { code: libc::ENOSYS });
    }
    if !rt::linux_statx_allowed() {
        return Err(Errno { code: libc::ENOSYS });
    }
    let (nr, dfd, fl, mk) = (rt::nr_statx(), raw_dir as i64, flags as i64, mask as i64);
    {
        let _ = rt::retry_fdat_eintr::<i64>(|| {
            rt::raw::os::fd_at_sys::statx_sys(nr, dfd, p, fl, mk, stx)
        })?;
        Ok(())
    }
}

// std/sys/fs/os.blood
/// The end of the next chunk of `at..end` one `read` or `write` call may take, at most
/// `std.os.IO_MAX` bytes past `at`.
pub fn io_end(at: u64, end: u64) -> u64 {
    if end > at && end - at > rt::os::IO_MAX {
        at + rt::os::IO_MAX
    } else {
        end
    }
}

// std/os/fd.blood
/// One Linux directory read, including on glibc versions without a `getdents64` wrapper.
pub fn getdents64(fd: i32, buf: &mut [u8]) -> Result<i64, Errno> {
    if !cfg!(target_os = "linux") {
        return Err(Errno { code: libc::ENOSYS });
    }
    let nr: i64 = match rt::os::host_cpu() {
        CpuArch::Aarch64 => 61,
        CpuArch::X86_64 => 217,
    };
    let raw_count = buf.len() as u64;
    if raw_count == 0 {
        return Err(Errno { code: libc::EINVAL });
    }
    // Linux getdents64 takes an unsigned int count; clamp to INT_MAX like glibc so a >= 4 GiB slice never truncates to 0.
    // Linux getdents64 takes an unsigned int count; clamp to INT_MAX like glibc so a >= 4 GiB slice never truncates to 0.
    let count: u64 = if raw_count > 2147483647 {
        2147483647
    } else {
        raw_count
    };
    let ptr = rt::MutPtr::from_raw::<u8>(rt::dents_buf_addr(buf));
    rt::raw::os::fd_at_sys::getdents64_sys(nr, fd as i64, ptr, count)
}

// std/os/fd.blood
/// `AT_EACCESS` for `faccessat(2)`: test the effective user/group IDs, as `fd` does via
/// `faccess`. `0x200` (Linux) or `0x0010` (Darwin).
pub const AT_EACCESS: i32 = if cfg!(target_os = "linux") { 512 } else { 16 };

// std/os/fd.blood
/// Packages a kernel descriptor opened by `std.os` as a linear `Fd` without `from_raw`.
pub(crate) fn wrap_fd(raw: i32) -> Fd {
    Fd { raw }
}

// std/os/fd/dir.blood
pub(crate) fn wrap_dir_fd(raw: i32) -> DirFd {
    DirFd { raw }
}

// std/os/fd/cpath.blood
pub(crate) fn openat_cpath_raw(
    raw_dir: i32,
    p: RawCPath,
    flags: i32,
    mode: u32,
) -> Result<i32, Errno> {
    let open_flags: i32 = flags | rt::os::O_CLOEXEC;
    rt::retry_fdat_eintr::<i32>(|| {
        rt::raw::os::fd_at_sys::openat_cpath(raw_dir, p, open_flags, mode)
    })
}

// std/os/fd/dir.blood
/// `O_DIRECTORY` for the given OS and CPU: Darwin `1048576` (`0x100000`), Linux `x86_64`
/// `65536` (`0200000`), Linux `aarch64` `16384` (`040000`).
pub fn o_directory_for(is_linux: bool, arch: CpuArch) -> i32 {
    if !is_linux {
        1048576
    } else {
        match arch {
            CpuArch::Aarch64 => 16384,
            CpuArch::X86_64 => 65536,
        }
    }
}

// std/os/fd.blood
/// `AT_REMOVEDIR` for `unlinkat(2)`: `0x200` (Linux) or `0x0080` (Darwin).
pub const AT_REMOVEDIR: i32 = if cfg!(target_os = "linux") { 512 } else { 128 };

// std/os/fd.blood
/// `AT_EMPTY_PATH` for Linux `statx(2)` (`0x1000`; `0` on Darwin).
pub const AT_EMPTY_PATH: i32 = if cfg!(target_os = "linux") { 4096 } else { 0 };

// std/os/fd/cpath.blood
pub(crate) fn fstatat_cpath_raw(
    raw_dir: i32,
    p: RawCPath,
    st: &mut CStat,
    flags: i32,
) -> Result<(), Errno> {
    {
        let _ = rt::retry_fdat_eintr::<i32>(|| {
            rt::raw::os::fd_at_sys::fstatat_cpath(raw_dir, p, st, flags)
        })?;
        Ok(())
    }
}

// std/os/fd/dir.blood
pub(crate) fn unwrap_dir_fd(dir: DirFd) -> i32 {
    match dir {
        DirFd { raw } => raw,
    }
}

// std/os/poll.blood
pub const EPOLLET: u32 = 2147483648;

// std/os/poll.blood
pub const EPOLLONESHOT: u32 = 1073741824;

// std/os/poll.blood
pub const EPOLL_CTL_ADD: i32 = 1;

// std/os/poll.blood
pub const EPOLL_CTL_DEL: i32 = 2;

// std/os/poll.blood
pub const EP_FD_LIMIT: u64 = 1073741824;

// std/os/poll.blood
/// `Kevent64.flags` bits: what a change does (`EV_ADD` .. `EV_CLEAR`) and what an event reports
/// (`EV_EOF`: the peer closed its side; `EV_ERROR`: the change failed, `data` holds its errno).
pub const EV_ADD: u16 = 1;

// std/os/poll.blood
pub const EV_CLEAR: u16 = 32;

// std/os/poll.blood
pub const EV_DELETE: u16 = 2;

// std/os/poll.blood
pub const EV_DISABLE: u16 = 8;

// std/os/poll.blood
pub const EV_ENABLE: u16 = 4;

// std/os/poll.blood
pub const EV_ONESHOT: u16 = 16;

// std/os/poll.blood
/// `ep_ctl` on `fd`'s entry for `arch`, naming `fd` and `udata` (`EINVAL` if tag overflows).
pub fn ep_arm_for(arch: CpuArch, ep: i32, op: i32, fd: i32, events: u32, udata: u64) -> i32 {
    match rt::os::ep_tag(fd, udata) {
        None => libc::EINVAL,
        Some(data) => rt::os::ep_ctl(ep, op, fd, rt::os::ep_entry_for(arch, events, data)),
    }
}

// std/os/poll.blood
/// `epoll_ctl`, as `0` or the `errno` it failed with.
pub fn ep_ctl(ep: i32, op: i32, fd: i32, ev: EpollEntry) -> i32 {
    if !cfg!(target_os = "linux") {
        return libc::ENOSYS;
    }
    match 'try_1: {
        match rt::raw::os::epoll_sys::epoll_ctl(ep, op, fd, ev) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/os/poll.blood
/// An epoll entry carrying `events` and the word `data` ([[std.os.ep_tag]]) for `arch`:
/// x86_64's 12 packed bytes, or aarch64's 16 with `data` after a pad word.
pub fn ep_entry_for(arch: CpuArch, events: u32, data: u64) -> EpollEntry {
    let lo: u32 = (data & 4294967295) as u32;
    let hi: u32 = (data >> 32) as u32;
    let words: [u32; 4] = match arch {
        CpuArch::X86_64 => [events, lo, hi, 0],
        CpuArch::Aarch64 => [events, 0, lo, hi],
    };
    EpollEntry { words }
}

// std/os/poll.blood
/// The `data` word of event `index` in a raw `epoll_event` word slice: its low half at
/// `layout.data_at`, high after.
pub fn ep_event_data_in(words: &[u32], layout: EpollLayout, index: u64) -> u64 {
    let at: u64 = index * layout.stride + layout.data_at;
    words[at as usize] as u64 | ((words[(at + 1) as usize] as u64) << 32)
}

// std/os/poll.blood
/// The `events` bits of event `index` in a raw `epoll_event` word slice at `layout`'s stride.
pub fn ep_event_flags_in(words: &[u32], layout: EpollLayout, index: u64) -> u32 {
    words[(index * layout.stride) as usize]
}

// std/os/poll.blood
pub const EP_FD_MASK: u64 = 1073741823;

// std/os/poll.blood
pub const EP_FD_SHIFT: u64 = 32;

// std/os/poll.blood
/// An `EpollEvent.data` word is `udata` in bits 0..=31 and the descriptor in bits 32..=61 (bits
/// 62..=63 stay zero). A tag of `2^32` or more, or a descriptor of `2^30` or more, does not fit
/// those fields, so [[std.os.ep_tag]] answers `None` and the registration is refused with
/// `EINVAL` rather than losing the descriptor (which used to overwrite the fd and name
/// descriptor 0).
pub const EP_UDATA: u64 = 4294967295;

// std/sys/fs/os.blood
/// Darwin's `fcntl` command that preallocates backing storage (`<sys/fcntl.h>`).
pub const F_PREALLOCATE: i32 = 42;

// std/os/fd/dirent.blood
/// Whether `leaf` is exactly one path component under `is_windows`'s rules, failing `EINVAL`
/// when it is not: empty, `.`, `..` and a NUL are never a leaf, and neither is a separator
/// (`/` always; `\` on Windows) nor a Windows drive colon — so `..\victim`, `sub\leaf`,
/// `C:\victim`, `C:foo` and `\\server\share` can never reach a descriptor-relative call. A
/// POSIX name may hold a backslash and a colon, and both stay legal there.
///
/// The rule arrives as `is_windows: bool` instead of being read here because `std.os` sits below
/// `std.path`: [[validate_single_leaf_bytes]] states this build's flavour once, and a caller above
/// both layers (a `*at` helper over a foreign filesystem) states its own.
#[inline]
pub fn validate_single_leaf_bytes_in(is_windows: bool, leaf: &[u8]) -> Result<(), Errno> {
    if leaf.is_empty() {
        return Err(Errno { code: libc::EINVAL });
    }
    if leaf[0] == b'.' && (leaf.len() == 1 || (leaf.len() == 2 && leaf[1] == b'.')) {
        return Err(Errno { code: libc::EINVAL });
    }
    let n: u64 = leaf.len() as u64;
    if n >= 24 {
        if !rt::validate_leaf_long(is_windows, leaf) {
            return Err(Errno { code: libc::EINVAL });
        }
        return Ok(());
    }
    for i in 0..n {
        let b: u8 = leaf[i as usize];
        if b == 0 || b == b'/' || (is_windows && (b == b'\\' || b == b':')) {
            return Err(Errno { code: libc::EINVAL });
        }
    }
    Ok(())
}

// std/os/poll.blood
/// <time.h>'s `CLOCK_MONOTONIC`: 1 on Linux, 6 on Darwin.
pub const CLOCK_MONOTONIC: i32 = if cfg!(target_os = "linux") { 1 } else { 6 };

// std/os/poll.blood
/// `kevent64` `flags` bit (`<sys/event.h>`): apply `changelist` and emit only `EV_ERROR` receipts.
pub const KEVENT_FLAG_ERROR_EVENTS: u32 = 2;

// std/os/poll.blood
pub const SFD_NONBLOCK_CLOEXEC: i32 = rt::os::O_CLOEXEC | rt::os::O_NONBLOCK;

// std/os/fd.blood
/// Special `tv_nsec` for [[std.os.futimens]] / [[std.os.utimensat]]: set to the current time.
pub const UTIME_NOW: i64 = if cfg!(target_os = "linux") {
    1073741823
} else {
    -1
};

// std/sys/fs/os.blood
/// Clones the file open as `src_fd` to the new path `dst_path` in one call on macOS
/// (`fclonefileat`, which shares the bytes copy-on-write and copies the source's mode too).
/// Answers `true` when the clone landed, and `false` when this host or file system cannot
/// clone ([[std.os.clone_unsupported]]) so the caller copies the bytes; a real failure
/// (`EEXIST`, `ENOSPC`, `EIO`) fails. Non-macOS targets (Linux, Windows, WASM) answer `false`
/// at once without reaching the `@target(os = "macos")` symbol.
pub fn clone_file_fd_to_path(src_fd: Fd, dst_path: &str) -> Result<bool, Errno> {
    if cfg!(target_os = "macos") {
        let raw: i32 = src_fd.raw;
        Ok(loop {
            let got: Attempt<bool> = match 'try_2: {
                Ok({
                    let rc: i32 = match rt::raw::sys::fs_sys::fclonefileat(
                        raw,
                        rt::os::AT_FDCWD,
                        dst_path,
                        0,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Attempt::Done(rc == 0)
                })
            } {
                Ok(v) => v,
                Err(Errno { code }) => {
                    if rt::os::clone_unsupported(code) {
                        Attempt::Done(false)
                    } else {
                        rt::os::interrupted(code)
                    }
                }
            };
            if let Some(value) = rt::os::settle(got)? {
                break value;
            } else {
                continue;
            }
        })
    } else {
        Ok(false)
    }
}

// std/sys/fs/os.blood
pub const LOCK_EX: i32 = 2;

// std/sys/fs/os.blood
pub const LOCK_NB: i32 = 4;

// std/sys/fs/os.blood
/// `flock` operations, the same four values on Darwin and Linux.
pub const LOCK_SH: i32 = 1;

// std/sys/fs/os.blood
pub const LOCK_UN: i32 = 8;

// std/sys/fs/os.blood
/// Open File Description (`OFD`) advisory byte-range lock `fcntl` commands and lock types
/// (`<fcntl.h>` on Linux 3.15+, `<sys/fcntl.h>` on Darwin 10.12+). Unlike legacy `F_SETLK`,
/// OFD locks belong to the open file description rather than `(pid, inode)`, so closing a
/// second descriptor to the same inode in the same process never strips locks held on `fd`,
/// while interoperating in the kernel VFS lock table with foreign processes' `F_SETLK`.
pub const F_OFD_GETLK: i32 = if cfg!(target_os = "linux") { 36 } else { 92 };

// std/sys/fs/os.blood
pub const F_OFD_SETLK: i32 = if cfg!(target_os = "linux") { 37 } else { 90 };

// std/sys/fs/os.blood
pub const F_RDLCK: i32 = if cfg!(target_os = "linux") { 0 } else { 1 };

// std/sys/fs/os.blood
pub const F_UNLCK: i32 = 2;

// std/sys/fs/os.blood
pub const F_WRLCK: i32 = if cfg!(target_os = "linux") { 1 } else { 3 };

// std/os/fd/cpath.blood
pub(crate) fn linkat_cpath_raw(
    old_dir: i32,
    old_p: RawCPath,
    new_dir: i32,
    new_p: RawCPath,
    flags: i32,
) -> Result<(), Errno> {
    {
        let _ = rt::retry_fdat_eintr::<i32>(|| {
            rt::raw::os::fd_at_sys::linkat_cpath(old_dir, old_p, new_dir, new_p, flags)
        })?;
        Ok(())
    }
}

// std/os/fd/cpath.blood
pub(crate) fn mkdirat_cpath_raw(raw_dir: i32, p: RawCPath, mode: u32) -> Result<(), Errno> {
    {
        let _ = rt::retry_fdat_eintr::<i32>(|| {
            rt::raw::os::fd_at_sys::mkdirat_cpath(raw_dir, p, mode)
        })?;
        Ok(())
    }
}

// std/os/fd/cpath.blood
pub(crate) fn renameat_cpath_raw(
    old_dir: i32,
    old_p: RawCPath,
    new_dir: i32,
    new_p: RawCPath,
) -> Result<(), Errno> {
    {
        let _ = rt::retry_fdat_eintr::<i32>(|| {
            rt::raw::os::fd_at_sys::renameat_cpath(old_dir, old_p, new_dir, new_p)
        })?;
        Ok(())
    }
}

// std/sys/fs/tree.blood
/// Atomically replaces raw OS-byte `path` with `bytes`, using `create_mode` (subject to the
/// process `umask` on POSIX) when creating a new file and preserving an existing regular target's
/// `0o777` permission bits (staging overwrites at `0600` before `fchmod`).
pub fn replace_file_bytes_with_mode(
    path: &[u8],
    bytes: &[u8],
    durability: Durability,
    create_mode: u32,
) -> Result<(), Errno> {
    {
        let _layer_1 = rt::HostReplaceModeProbe::provide();

        rt::replace_file_bytes_with_probe(path, bytes, durability, create_mode)
    }
}

// std/os/fd/cpath.blood
pub(crate) fn symlinkat_cpath_raw(
    target: RawCPath,
    raw_dir: i32,
    p: RawCPath,
) -> Result<(), Errno> {
    {
        let _ = rt::retry_fdat_eintr::<i32>(|| {
            rt::raw::os::fd_at_sys::symlinkat_cpath(target, raw_dir, p)
        })?;
        Ok(())
    }
}

// std/sys/fs/os.blood
pub const F_FULLFSYNC: i32 = 51;

// std/sys/fs/os.blood
/// Darwin's `fcntl` command that orders a file's data blocks without the drive-cache flush
/// `F_FULLFSYNC` does: the ordered half of `std.os.sync_as` there.
pub const F_BARRIERFSYNC: i32 = 85;

// std/os/fd/cpath.blood
pub(crate) fn faccessat_cpath_raw(
    raw_dir: i32,
    p: RawCPath,
    mode: i32,
    flags: i32,
) -> Result<bool, Errno> {
    {
        let _ = rt::retry_fdat_eintr::<i32>(|| {
            rt::raw::os::fd_at_sys::faccessat_cpath(raw_dir, p, mode, flags)
        })?;
    }
    Ok(true)
}

// std/os/fd/statx.blood
pub(crate) fn fstatfs_once(nr: i64, raw: i64, sfs: &mut LinuxStatfsBuf) -> Result<(), Errno> {
    if !cfg!(target_os = "linux") {
        return Err(Errno { code: libc::ENOSYS });
    }
    {
        let _ = rt::raw::os::fd_at_sys::fstatfs_sys(nr, raw, sfs)?;
        Ok(())
    }
}

// std/os/fd/cpath.blood
pub(crate) fn unlinkat_cpath_raw(raw_dir: i32, p: RawCPath, flags: i32) -> Result<(), Errno> {
    {
        let _ = rt::retry_fdat_eintr::<i32>(|| {
            rt::raw::os::fd_at_sys::unlinkat_cpath(raw_dir, p, flags)
        })?;
        Ok(())
    }
}

// std/os/poll.blood
pub const EPOLL_CTL_MOD: i32 = 3;

// std/os/poll.blood
/// The `EpollEvent.data` word naming descriptor `fd` and tag `udata`; `None` when they do not
/// fit one word (see [[std.os.EP_UDATA]]).
pub fn ep_tag(fd: i32, udata: u64) -> Option<u64> {
    if fd < 0 || fd as u64 >= rt::os::EP_FD_LIMIT || udata > rt::os::EP_UDATA {
        None
    } else {
        Some(udata | ((fd as u64) << rt::os::EP_FD_SHIFT))
    }
}

// std/os/poll.blood
/// `<sys/epoll.h>`.
pub const EPOLL_CLOEXEC: i32 = rt::os::O_CLOEXEC;

// std/sys/fs/os.blood
/// Unlinks `path` on an error cleanup path, ignoring any secondary `unlink` error.
pub fn unlink_quiet(path: &str) {
    let _ = rt::os::unlink(path);
}

// std/sys/fs/os.blood
/// Whether a failed `fclonefileat` means this host or file system cannot clone a file, so the
/// caller copies the bytes instead: a cross-device pair (`EXDEV`), a file system or kernel
/// without cloning (`ENOTSUP`, `EINVAL`, `ENOSYS`), or a permission only the clone needs
/// (`EACCES`, `EPERM`). `EEXIST`, `ENOSPC` and `EIO` are real failures, not fallbacks.
/// Public, like `std.os.full_sync_unsupported`, so a test can read the rule the copy path spells.
pub fn clone_unsupported(code: i32) -> bool {
    code == libc::EXDEV
        || code == libc::ENOTSUP
        || code == libc::EINVAL
        || code == libc::ENOSYS
        || code == libc::EACCES
        || code == libc::EPERM
}

// std/os/poll.blood
/// The CPU the OS itself reports, without consulting the `OS` environment: `GetNativeSystemInfo`
/// on Windows and `uname(2)` on POSIX. `None` means std has no `CpuArch` shape for this host; a
/// caller that needs a release artifact refuses instead of falling back to x86_64.
pub fn host_arch_raw() -> Option<CpuArch> {
    rt::os::uname_arch_raw()
}

// std/sys/fs/os.blood
/// Whether a full flush that failed with `code` means the file system has none (`EINVAL`,
/// `ENOTSUP`), so a plain `fsync` is the right fallback. Any other code (`EIO`) is a disk error.
/// It's a public function so other files can share the rule and tests can check it directly, because
/// the compiler refuses a test layer over `std.os.Libc`.
pub fn full_sync_unsupported(code: i32) -> bool {
    code == libc::EINVAL || code == libc::ENOTSUP
}

// std/os/fd/cpath.blood
pub(crate) fn utimensat_cpath_raw(
    raw_dir: i32,
    p: RawCPath,
    times: FileTimes,
    flags: i32,
) -> Result<(), Errno> {
    {
        let _ = rt::retry_fdat_eintr::<i32>(|| {
            rt::raw::os::fd_at_sys::utimensat_cpath(raw_dir, p, times, flags)
        })?;
        Ok(())
    }
}

// std/os/poll.blood
/// User-triggered wakeup filter (`<sys/event.h>`): triggered cross-thread with [[std.os.NOTE_TRIGGER]].
pub const EVFILT_USER: i16 = -10;

// std/sys/fs/os.blood
/// Copies all of `src_fd`'s remaining bytes into `dst_fd` in the kernel (`copy_file_range`),
/// answering the byte count, or `None` when the first call says this pair cannot be copied that
/// way ([[std.os.copy_range_unsupported]]) and the caller must stream the bytes instead. Neither
/// descriptor's own offset moves; macOS has no such call and answers `None` at once.
pub fn copy_file_range_all(src_fd: Fd, dst_fd: Fd) -> Result<Option<u64>, Errno> {
    if cfg!(target_os = "linux") {
        let raw_in: i32 = src_fd.raw;
        let raw_out: i32 = dst_fd.raw;
        let mut off_in: i64 = 0;
        let mut off_out: i64 = 0;
        let mut total: u64 = 0;
        Ok(loop {
            let tried: Attempt<Option<i64>> = match 'try_2: {
                Ok(Attempt::Done(Some(
                    match rt::raw::sys::fs_sys::copy_file_range(
                        raw_in,
                        &mut off_in,
                        raw_out,
                        &mut off_out,
                        rt::os::IO_MAX,
                        0,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    },
                )))
            } {
                Ok(v) => v,
                Err(Errno { code }) => {
                    if total == 0 && rt::os::copy_range_unsupported(code) {
                        Attempt::Done(None)
                    } else {
                        rt::os::interrupted(code)
                    }
                }
            };
            let step: Option<Option<i64>> = rt::os::settle(tried)?;
            if let Some(moved) = step {
                match moved {
                    None => break None,
                    Some(n) => {
                        if n == 0 {
                            break Some(total);
                        }
                        total = total + n as u64;
                    }
                }
            }
        })
    } else {
        Ok(None)
    }
}

// std/os/poll.blood
/// Size in bytes of Linux's kernel `sigset_t` on 64-bit `x86_64` and `aarch64`.
pub const LINUX_SIGSET_BYTES: i64 = 8;

// std/os/poll.blood
/// Linux `SYS_epoll_pwait2` syscall number (`441` on both `x86_64` and `aarch64`, Linux >= 5.11).
/// Invoked through `syscall(2)` so Darwin `-O0` links carry no undefined `_epoll_pwait2` symbol.
pub const SYS_EPOLL_PWAIT2: i64 = 441;

// std/sys/fs/os.blood
/// Darwin `renamex_np(2)` / `renameatx_np(2)` flag that fails `EEXIST` instead of replacing an
/// existing target (`<sys/stdio.h>`).
pub const RENAME_EXCL: u32 = 4;

// std/sys/fs/os.blood
/// Linux `renameat2(2)` flag that fails `EEXIST` instead of replacing an existing target
/// (`<linux/fs.h>`).
pub const RENAME_NOREPLACE: u32 = 1;

// std/sys/fs/os.blood
/// Whether a failed `copy_file_range` means the kernel cannot copy this pair, so the caller
/// streams the bytes instead: a cross-device pair (`EXDEV`), a kernel or file system without
/// the call (`ENOSYS`, `ENOTSUP`, `EINVAL`), or a seccomp/container sandbox blocking it
/// (`EPERM`). Public for the same reason as `std.os.clone_unsupported`.
pub fn copy_range_unsupported(code: i32) -> bool {
    code == libc::EXDEV
        || code == libc::ENOSYS
        || code == libc::ENOTSUP
        || code == libc::EINVAL
        || code == libc::EPERM
}

// std/os/fd/paths.blood
/// Unlinks raw OS-byte `path` on an error cleanup path, ignoring secondary errors.
pub fn unlink_bytes_quiet(path: &[u8]) {
    let _ = rt::os::unlink_bytes(path);
}

// std/os/poll.blood
pub const EFD_NONBLOCK_CLOEXEC: i32 = rt::os::O_CLOEXEC | rt::os::O_NONBLOCK;

// std/os/poll.blood
/// `Kevent64.fflags` for [[std.os.EVFILT_USER]] (`<sys/event.h>`).
pub const NOTE_FFNOP: u32 = 0;

// std/os/poll.blood
/// Applies one `Kevent64` change to epoll instance `ep`; `0` or the `errno`.
#[cfg(test)]
pub fn ep_apply(ep: i32, c: Kevent64) -> i32 {
    rt::os::ep_apply_for(rt::os::host_cpu(), ep, c)
}

// std/os.blood
/// Every environment entry as raw `"NAME=value"` bytes, in the order the active `std.sys.Env`
/// layer supplies them, without UTF-8 validation: a parent's `LC_ALL=C` keys and values keep every
/// byte. Delegates to [[std.sys.Env.vars_bytes]], so entries without `=` or with an empty key are
/// omitted and the active `std.sys.Env` layer supplies its own entries. For one named lookup use
/// [[std.os.env]] (text) or [[std.os.env_bytes]] (raw).
///
/// Read under `std.sys.Env`, the capability that already reaches every variable: a `needs {}`
/// pure function cannot call this.
#[cfg(test)]
pub fn environ_bytes() -> Vec<Bytes> {
    let entries: Vec<EnvEntryBytes> = rt::sys::env::vars_bytes();
    let mut out: Vec<Bytes> = Vec::with_capacity(entries.len());
    for entry in entries.iter() {
        let mut line: Bytes = Bytes::with_capacity(entry.key.len() + 1 + entry.value.len());
        rt::push_bytes(&mut line, &entry.key);
        rt::push_byte(&mut line, b'=');
        rt::push_bytes(&mut line, &entry.value);
        out.push(line);
    }
    out
}

// std/os.blood
/// `x` quoted for `/bin/sh`: one single-quoted word with every `'` closed, escaped and
/// reopened, so no byte of `x` can end the word or trigger shell expansion.
#[cfg(test)]
pub fn shell_quote(x: &str) -> Str {
    let bytes = x.as_bytes();
    let count = bytes.len() as u64;
    if count == 0 {
        return Str::lit("''");
    }
    let first = rt::bytes::find_byte(bytes, 0, count, b'\'');
    // Pre-size via `Bytes` rather than `std.text.with_capacity` (whose runtime path reads TLS and
    // raw memory) so `shell_quote` stays `Pure` and `const`-evaluable, and tests calling it stay
    // cacheable. Splitting only on ASCII `'` (0x27) preserves UTF-8.
    // Pre-size via `Bytes` rather than `std.text.with_capacity` (whose runtime path reads TLS and
    // raw memory) so `shell_quote` stays `Pure` and `const`-evaluable, and tests calling it stay
    // cacheable. Splitting only on ASCII `'` (0x27) preserves UTF-8.
    if first == count {
        let mut out = Bytes::with_capacity((count + 2) as usize);
        rt::push_byte(&mut out, b'\'');
        rt::push_bytes(&mut out, bytes);
        rt::push_byte(&mut out, b'\'');
        let len = out.len() as u64;
        return rt::text_into_str(out, len);
    }
    let mut out = Bytes::with_capacity((count + 5) as usize);
    rt::push_byte(&mut out, b'\'');
    let mut start: u64 = 0;
    let mut hit = first;
    while hit < count {
        if hit > start {
            rt::push_bytes(&mut out, &bytes[start as usize..hit as usize]);
        }
        rt::push_bytes(&mut out, "'\\''".as_bytes());
        start = hit + 1;
        hit = rt::bytes::find_byte(bytes, start, count, b'\'');
    }
    if start < count {
        rt::push_bytes(&mut out, &bytes[start as usize..count as usize]);
    }
    rt::push_byte(&mut out, b'\'');
    let len = out.len() as u64;
    rt::text_into_str(out, len)
}

// std/os/net.blood
/// How many whole milliseconds a `poll` may still wait until the monotonic instant `deadline` (a
/// `std.os.tcp_connect` deadline's clock reading) at `now`: rounded up, and `0` once the deadline
/// has passed, which is what makes a deadline hold across a signal that interrupts the wait again
/// and again.
#[cfg(test)]
pub fn remaining_ms(deadline: u64, now: u64) -> i32 {
    if now >= deadline {
        0
    } else {
        let diff: u64 = deadline - now;
        if diff >= 2000000000000000 {
            2000000000
        } else {
            ((diff + 999999) / 1000000) as i32
        }
    }
}

// std/os.blood
/// Reads environment variable `name` as valid UTF-8 text, delegating to the active
/// `std.sys.Env` layer. Fails `NotFound` when `name` is unset, empty (`""`), contains `=` or an
/// embedded NUL, or when its value contains invalid UTF-8 bytes; use [[std.os.env_bytes]] for
/// raw OS bytes.
///
/// Read under `std.sys.Env`, the capability for the process's own environment, so a package
/// declaring `caps: [.Env]` reads it with no `.Ffi`.
#[cfg(test)]
pub fn env(name: &str) -> Result<Str, NotFound> {
    match rt::sys::env::var(name) {
        Some(value) => Ok(value),
        None => Err(NotFound {}),
    }
}

// std/os.blood
/// Reads environment variable `name` as an owned copy of its raw OS bytes (without the trailing
/// NUL), delegating to the active `std.sys.Env.var_bytes` layer. Yields `None` when unset, when
/// `name` is empty (`""`), contains `=`, or holds an embedded NUL. Never validates UTF-8 or
/// traps on non-UTF-8 values; on Windows `SystemEnv` delegates to
/// `std.rt.env_live_var_bytes` with lossless WTF-8 and ASCII-only case folding matching
/// `std.sys.Env.var_bytes`.
///
/// Read under `std.sys.Env`, the capability for the process's own environment, so a package
/// declaring `caps: [.Env]` reads it with no `.Ffi`.
#[cfg(test)]
pub fn env_bytes(name: &str) -> Option<Bytes> {
    rt::sys::env::var_bytes(name)
}

// std/os.blood
/// Dynamic library filename prefix for the target OS (`""` on Windows, `"lib"` elsewhere).
#[cfg(test)]
pub const DLL_PREFIX: &str = rt::os::os_names(target_os()).dll_prefix;

// std/os.blood
/// Dynamic library filename suffix for the target OS (`".dll"` on Windows, `".dylib"` on macOS,
/// `".so"` elsewhere).
#[cfg(test)]
pub const DLL_SUFFIX: &str = rt::os::os_names(target_os()).dll_suffix;

// std/os.blood
/// Executable file suffix for the target OS (`".exe"` on Windows, `""` elsewhere).
#[cfg(test)]
pub const EXE_SUFFIX: &str = rt::os::os_names(target_os()).exe_suffix;

// std/os.blood
/// Null device path for the target OS (`"NUL"` on Windows, `"/dev/null"` elsewhere).
#[cfg(test)]
pub const NULL_DEVICE: &str = rt::os::os_names(target_os()).null_device;

// std/os.blood
/// Test harness binary suffix for the target OS (`".exe"` on Windows, `".bin"` elsewhere).
#[cfg(test)]
pub const TEST_BIN_SUFFIX: &str = rt::os::os_names(target_os()).test_bin_suffix;

// std/os.blood
/// The one target-specific filename and null-device mapping for `os`.
#[cfg(test)]
pub const fn os_names(os: Os) -> OsNames {
    match os {
        Os::Linux => OsNames {
            exe_suffix: "",
            test_bin_suffix: ".bin",
            dll_prefix: "lib",
            dll_suffix: ".so",
            null_device: "/dev/null",
        },
        Os::MacOs => OsNames {
            exe_suffix: "",
            test_bin_suffix: ".bin",
            dll_prefix: "lib",
            dll_suffix: ".dylib",
            null_device: "/dev/null",
        },
        Os::Windows => OsNames {
            exe_suffix: ".exe",
            test_bin_suffix: ".exe",
            dll_prefix: "",
            dll_suffix: ".dll",
            null_device: "NUL",
        },
        Os::Wasm => OsNames {
            exe_suffix: "",
            test_bin_suffix: ".bin",
            dll_prefix: "lib",
            dll_suffix: ".so",
            null_device: "/dev/null",
        },
    }
}

// std/sys/fs/os.blood
/// Maps ONLY the first `prefix` bytes of `path` read-only (`PROT_READ | MAP_PRIVATE`), failing
/// `EINVAL` if the file is shorter than `prefix` or not a regular file. Opens with `O_NONBLOCK`
/// so a writerless POSIX FIFO reaches `fstat` instead of blocking in `open(2)`, failing `EINVAL`
/// if the opened file is not regular or is shorter than `prefix` (earlier `open` failures
/// propagate directly). The descriptor is always closed before returning. Use this for
/// append-only files whose tail past `prefix` may be truncated by recovery, so no mapped page
/// ever lies past EOF.
#[cfg(test)]
pub fn mmap_ro_prefix(path: &str, prefix: u64) -> Result<ReadMap, Errno> {
    rt::mmap_ro_range(path, Some(prefix))
}

// std/os/fd.blood
/// Maps `len` bytes of already-open regular-file descriptor `fd` starting at `offset` read-only
/// (`PROT_READ | MAP_PRIVATE`) directly over the descriptor, without re-resolving any pathname
/// or `/dev/fd/<N>` link. Fails `EBADF` if `fd` is negative or closed, `EINVAL` if `fd` is not
/// a regular file, `offset` exceeds the file size, or `len` exceeds the remaining bytes, and the
/// host `Errno` (`EINVAL` for a misaligned `offset`) if `mmap(2)` refuses.
/// `offset` must be page-aligned when `len > 0`; a zero `len` on a valid open regular file
/// returns an empty view without calling `mmap(2)`. Non-zero `offset` fails `ENOSYS` on Windows,
/// and any non-empty mapping fails `ENOSYS` on WASM. Does not close `fd`; the mapping outlives
/// `fd` until `ReadMap.close`. The mapping aliases the file's current bytes, so callers must
/// prevent concurrent truncation below `offset + len` (accessing truncated pages can raise
/// `SIGBUS`).
#[cfg(test)]
pub fn mmap_ro_fd_at(fd: BorrowedFd, offset: u64, len: u64) -> Result<ReadMap, Errno> {
    let st: CStat = fd.fstat()?;
    let raw_size: i64 = rt::sys::stat_size(st);
    let size: u64 = if raw_size < 0 { 0 } else { raw_size as u64 };
    if raw_size < 0
        || !matches!(rt::mode_kind(rt::sys::stat_mode(st)), FileKind::File)
        || offset > size
        || len > size - offset
    {
        return Err(Errno { code: libc::EINVAL });
    }
    let (addr, mapped): (u64, u64) = rt::rt::read_map_raw_at(fd.raw_fd(), offset, len)?;
    Ok(rt::read_map_from_raw(addr, mapped))
}

// std/os/fd/paths.blood
/// Reads the target of symbolic link `name` relative to `dir` (`readlinkat(2)`) into `buf`.
/// See [[std.os.BorrowedDirFd.readlinkat]].
#[cfg(test)]
pub fn readlinkat(dir: &DirFd, name: &str, buf: &mut [u8]) -> Result<u64, Errno> {
    dir.borrow_dir().readlinkat(name, buf)
}

// std/os/fd/paths.blood
/// Sets access and modification timestamps on `name` relative to `dir` (`utimensat(2)`).
/// See [[std.os.BorrowedDirFd.utimensat]].
#[cfg(test)]
pub fn utimensat(dir: &DirFd, name: &str, times: FileTimes, flags: i32) -> Result<(), Errno> {
    dir.borrow_dir().utimensat(name, times, flags)
}

// std/os/net.blood
/// `struct sockaddr_in` for target OS `os` (`0` Linux, `1` macOS, `2` Windows) with IPv4 `addr`
/// and `port` already in network byte order. Only Darwin carries a 1-byte `sin_len = 16` + 1-byte
/// `sin_family = 2`; Linux and Windows use a 2-byte little-endian `sin_family = 2` (`(2, 0)`).
#[cfg(test)]
pub fn sockaddr_in_for(os: u8, port: u16, addr: u32) -> SockAddrIn {
    let target: Os = match os {
        0 => Os::Linux,
        1 => Os::MacOs,
        2 => Os::Windows,
        _ => Os::Wasm,
    };
    rt::os::sockaddr_in_of(target, port, addr)
}

// std/os/net.blood
#[cfg(test)]
pub const FIONREAD: u64 = rt::os::net_consts_for_os(target_os()).fionread;

// std/sys/fs/os.blood
/// Appends all of standard input (descriptor 0) to `into`, reading until end of file, from a
/// pipe, a file or a terminal alike. A redirected regular file is sized from `fstat` and read
/// into one allocation, like `read_file`. Leaves descriptor 0 open; on an error `into` keeps
/// only what it held before.
#[cfg(test)]
pub fn read_stdin(into: &mut Bytes) -> Result<(), Errno> {
    let fd: Fd = rt::os::from_raw(0);
    let read_err: Option<i32> = match 'try_1: {
        match rt::read_to_end(fd, into) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(Errno { code }) => Some(code),
    };
    let _ = rt::os::into_raw(fd);
    match read_err {
        Some(code) => Err(Errno { code }),
        None => Ok(()),
    }
}

// std/sys/fs/tree.blood
/// Whether `std.os.replace_file` probes and preserves an existing regular file's POSIX mode bits.
/// On Windows (`target_os == 2u8`) with `Durability.RenameOnly`, skip the `win_lstat` pre-probe
/// and `win_fchmod` (Windows has no POSIX mode bits to preserve across rename), saving 3-4 NTFS
/// minifilter syscalls per temp-file write while preserving POSIX and `Durability.Synced` behavior.
#[cfg(test)]
pub fn replace_preserves_mode(target_os: u8, durability: Durability) -> bool {
    rt::replace_preserves_mode_os(rt::os_from_tag(target_os), durability)
}

// std/sys/fs/tree.blood
/// An exclusive lock on the regular file at `path` (created when missing), held until the returned
/// descriptor closes, the process's exit included. Opens with `O_NOFOLLOW` and verifies via
/// `fstat` that the descriptor is a regular file before taking the lock, rejecting trailing
/// symlinks (`ELOOP`), directories (`EISDIR`), and other non-regular files such as FIFOs
/// (`EINVAL`). A second holder, another process or another `lock_file` in this one, fails `EAGAIN`
/// at once instead of waiting. Lock a file that nothing renames over: a lock follows the file, not
/// the name.
#[cfg(test)]
pub fn lock_file(path: &str) -> Result<Fd, Errno> {
    rt::lock_file_with(path, FlockMode::ExclusiveNonBlocking)
}

// std/sys/fs/tree.blood
/// Resolves the effective parent directory for [[std.os.temp_dir]] under `flavor`: on Windows,
/// redirects the POSIX sentinel `"/tmp"` to `TEMP` or `TMP` via [[std.path.temp_base_of_in]].
#[cfg(test)]
pub fn temp_dir_base_in(flavor: PathFlavor, dir: &str, win_temp: &str, win_tmp: &str) -> Str {
    if matches!(flavor, PathFlavor::Windows) && dir == "/tmp" {
        let raw: &str = if !win_temp.is_empty() {
            win_temp
        } else {
            win_tmp
        };
        if !raw.is_empty() {
            return rt::path::temp_base_of_in(PathFlavor::Windows, raw);
        }
    }
    rt::owned(&dir)
}

// std/os/fd/statx.blood
#[cfg(test)]
pub const STATX_BTIME: u32 = 2048;

// std/sys/fs/physical_path.blood
/// Resolves an existing file or directory `path` to its absolute physical path with symlinks
/// expanded and `.` / `..` segments folded. Fails `ENOENT` when `path` is empty or any component
/// (including the final one) is missing on POSIX, and `EINVAL` on interior NUL bytes or non-UTF-8
/// paths. On Windows, ordinary (non-verbatim) paths have `.` and `..` folded lexically by Win32
/// before `CreateFileW` opens them, so `missing\..\existing` resolves to `existing` without
/// inspecting `missing` (while POSIX fails `ENOENT`).
///
/// On macOS (`F_GETPATH`) and Windows (`GetFinalPathNameByHandleW`), the returned path uses the
/// filesystem's stored case. On macOS, `F_GETPATH` opens the target with `O_RDONLY`, so search-only
/// (`0111`) directories fail with `EACCES`. On Windows, a leading `\\?\` verbatim prefix is
/// stripped only when reopening the normalized path without following reparse points yields the
/// same `FileIdInfo` identity; otherwise the verbatim path is kept. On Linux, symlink expansion
/// and dot folding run via [[std.sys.SystemFs]] and do not recover stored case on
/// case-insensitive Linux mounts. Other targets fail `ENOSYS`.
#[cfg(test)]
pub fn physical_path(path: &str) -> Result<Str, Errno> {
    if path.is_empty() {
        return Err(Errno { code: libc::ENOENT });
    }
    if rt::text::find_byte_in(path, 0, path.len() as u64, 0) < path.len() as u64 {
        return Err(Errno { code: libc::EINVAL });
    }
    if cfg!(target_os = "macos") {
        rt::physical_path_darwin(path)
    } else if cfg!(target_os = "linux") {
        rt::physical_path_linux(path)
    } else {
        Err(Errno { code: libc::ENOSYS })
    }
}

// std/os/poll.blood
/// `<sys/eventfd.h>` creation flags (`EFD_CLOEXEC == O_CLOEXEC`, `EFD_NONBLOCK == O_NONBLOCK`).
#[cfg(test)]
pub const EFD_CLOEXEC: i32 = rt::os::O_CLOEXEC;

// std/os/poll.blood
#[cfg(test)]
pub const EFD_NONBLOCK: i32 = rt::os::O_NONBLOCK;

// std/os/poll.blood
#[cfg(test)]
pub const NOTE_TRIGGER: u32 = 16777216;

// std/os/poll.blood
/// Borrowed-descriptor counterpart of [[std.os.poll_batch]]: a batch whose first entry watches
/// `fd` for `events` (`nfds = 1`). Must only be polled while `fd`'s owner stays open.
#[cfg(test)]
pub fn poll_batch_fd(fd: BorrowedFd, events: i16) -> PollBatch {
    rt::os::poll_batch(fd.raw_fd(), events)
}

// std/sys/fs/os.blood
/// The size of the regular file open as `fd` (`fstat`), or `0` when it is not a regular file
/// or `fstat` fails, as for a pipe. Use it only to size a buffer: the file can grow or shrink
/// before it is read.
#[cfg(test)]
pub fn regular_file_size(fd: Fd) -> u64 {
    let mut st: CStat = rt::sys::zero_stat();
    if rt::fstat_code(fd.raw, &mut st) != 0 {
        return 0;
    }
    let n: StatLayout = rt::sys::stat_layout();
    let size: i64 = st.words[n.size_at as usize];
    if matches!(rt::mode_kind(rt::mode_of(st, n)), FileKind::File) && size > 0 {
        size as u64
    } else {
        0
    }
}

// std/os/net.blood
/// Makes reads, writes and accepts on `fd` fail `EAGAIN` instead of waiting (`O_NONBLOCK` / `FIONBIO`).
#[cfg(test)]
pub fn set_nonblocking(fd: Fd) -> Result<(), Errno> {
    rt::os::fcntl_nonblocking(fd.raw, true)
}

// std/os/net.blood
/// Bytes waiting in `fd`'s receive queue, readable without blocking (`FIONREAD`), for a caller
/// sizing its next read.
#[cfg(test)]
pub fn bytes_readable(fd: Fd) -> Result<u64, Errno> {
    rt::os::ioctl_int(fd.raw, rt::os::FIONREAD)
}

// std/os/net.blood
#[cfg(test)]
pub(crate) fn sockaddr_in_of(os: Os, port: u16, addr: u32) -> SockAddrIn {
    let darwin: bool = matches!(os, Os::MacOs);
    SockAddrIn {
        len: if darwin { 16 } else { 2 },
        family: if darwin { 2 } else { 0 },
        port,
        addr,
        zero: [0u8; 120],
    }
}

// std/os/net.blood
/// Target-varying socket constants for `os`.
#[cfg(test)]
pub(crate) const fn net_consts_for_os(os: Os) -> NetConsts {
    let linux: bool = matches!(os, Os::Linux);
    NetConsts {
        af_inet6: match os {
            Os::Windows => 23,
            Os::Linux => 10,
            Os::MacOs | Os::Wasm => 30,
        },
        sol_socket: if linux { 1 } else { 65535 },
        so_reuseaddr: if linux { 2 } else { 4 },
        so_error: if linux { 4 } else { 4103 },
        so_sndbuf: if linux { 7 } else { 4097 },
        so_rcvbuf: if linux { 8 } else { 4098 },
        fionread: if linux { 0x541b } else { 0x4004667f },
    }
}

// std/sys/fs/tree.blood
/// Like [[std.os.lock_file]] but waits for an exclusive lock instead of failing `EAGAIN` when
/// another holder has it: passes `FlockMode.Exclusive`, whose `std.os.flock` retries `EINTR`.
/// Brackets the blocking `flock` wait with `std.rt.enter_blocking(.Syscall)` on non-WASM targets.
/// Same regular-file checks (`O_NOFOLLOW`, `fstat`) and descriptor cleanup on failure.
#[cfg(test)]
pub fn lock_file_blocking(path: &str) -> Result<Fd, Errno> {
    rt::lock_file_with(path, FlockMode::Exclusive)
}

// std/os/net.blood
/// `ioctl` `request` (`TIOCOUTQ`, `FIONREAD`) on `raw`, whose answer is one `int`; a negative answer
/// reads as `0`.
#[cfg(test)]
pub(crate) fn ioctl_int(raw: i32, request: u64) -> Result<u64, Errno> {
    Ok(loop {
        let got: Attempt<u64> = {
            let mut value: SockValue = SockValue { bytes: [0u8; 128] };
            match 'try_2: {
                match rt::raw::os::libc::ioctl(raw, request, &mut value) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                let answer: i32 = rt::SockValue::load_u32_le(value, 0) as i32;
                Ok(Attempt::Done(if answer < 0 { 0 } else { answer as u64 }))
            } {
                Ok(v) => v,
                Err(Errno { code }) => rt::os::interrupted(code),
            }
        };
        if let Some(value) = rt::os::settle(got)? {
            break value;
        } else {
            continue;
        }
    })
}

// std/os/fd/cpath.blood
#[cfg(test)]
pub(crate) fn readlinkat_cpath_raw(
    raw_dir: i32,
    p: RawCPath,
    buf: &mut [u8],
) -> Result<u64, Errno> {
    Ok(
        rt::retry_fdat_eintr::<i64>(|| rt::raw::os::fd_at_sys::readlinkat_cpath(raw_dir, p, buf))?
            as u64,
    )
}

// std/os/net.blood
#[cfg(test)]
pub const AF_INET: i32 = 2;

// std/os/net.blood
#[cfg(test)]
pub const AF_INET6: i32 = rt::os::net_consts_for_os(target_os()).af_inet6;

// std/os/net.blood
/// Socket constants (`<sys/socket.h>`, `<netinet/in.h>`, `<netinet/tcp.h>`, `<sys/ioctl.h>`,
/// `<poll.h>`, `<winsock2.h>`): one value where all platforms agree, else selected per target OS.
#[cfg(test)]
pub const AF_UNSPEC: i32 = 0;

// std/os/net.blood
#[cfg(test)]
pub const IPPROTO_TCP: i32 = 6;

// std/os/net.blood
/// UDP protocol number for `setsockopt`/`getsockopt` (identical on Linux, Darwin, and Windows).
#[cfg(test)]
pub const IPPROTO_UDP: i32 = 17;

// std/os/net.blood
/// Linux `send(2)` flag hinting that more data follows immediately so TCP delays pushing a
/// partial segment (`0x8000`); `0` on Darwin and Windows.
#[cfg(test)]
pub const MSG_MORE: i32 = if cfg!(target_os = "linux") { 32768 } else { 0 };

// std/os/net.blood
/// Linux `send(2)` flag that suppresses `SIGPIPE` per call (`0x4000`); `0` on Darwin and Windows.
#[cfg(test)]
pub const MSG_NOSIGNAL: i32 = if cfg!(target_os = "linux") { 16384 } else { 0 };

// std/sys/fs/os.blood
/// Darwin's `open` flag that takes `flock(LOCK_EX)` on the file as it opens it.
#[cfg(test)]
pub const O_EXLOCK: i32 = 32;

// std/os/poll.blood
/// `<sys/signalfd.h>` creation flags (`SFD_CLOEXEC == O_CLOEXEC`, `SFD_NONBLOCK == O_NONBLOCK`).
#[cfg(test)]
pub const SFD_CLOEXEC: i32 = rt::os::O_CLOEXEC;

// std/os/poll.blood
#[cfg(test)]
pub const SFD_NONBLOCK: i32 = rt::os::O_NONBLOCK;

// std/os/net.blood
/// `shutdown(2)` / Winsock `SD_SEND` how: reading (`0`), writing (`1`), both; identical on all 3 OSes.
#[cfg(test)]
pub const SHUT_WR: i32 = 1;

// std/os/net.blood
#[cfg(test)]
pub const SIGPIPE: i32 = 13;

// std/os/net.blood
/// Asked of `socket` itself so a fork or exec between the call and a `fcntl` cannot leak the socket.
/// Only Linux has the flag; XNU knows no `SOCK_CLOEXEC` and refuses any type with an unknown bit
/// set (`EPROTOTYPE`), so Darwin passes `0` here and `std.os.socket_of` marks the descriptor itself.
#[cfg(test)]
pub const SOCK_CLOEXEC: i32 = if cfg!(target_os = "linux") { 524288 } else { 0 };

// std/os/net.blood
#[cfg(test)]
pub const SOCK_DGRAM: i32 = 2;

// std/os/net.blood
#[cfg(test)]
pub const SOCK_STREAM: i32 = 1;

// std/os/net.blood
#[cfg(test)]
pub const SOL_SOCKET: i32 = rt::os::net_consts_for_os(target_os()).sol_socket;

// std/os/net.blood
/// The `errno` (or Winsock error on Windows) a failed non-blocking `connect` left for `SO_ERROR`.
#[cfg(test)]
pub const SO_ERROR: i32 = rt::os::net_consts_for_os(target_os()).so_error;

// std/os/net.blood
/// Linux `SOL_SOCKET` option setting the netfilter/routing packet mark (`36`); `0` elsewhere.
#[cfg(test)]
pub const SO_MARK: i32 = if cfg!(target_os = "linux") { 36 } else { 0 };

// std/os/net.blood
/// Darwin only: suppresses `SIGPIPE` per socket; Linux passes `std.os.MSG_NOSIGNAL` on `send`.
#[cfg(test)]
pub const SO_NOSIGPIPE: i32 = 4130;

// std/os/net.blood
/// Darwin only: bytes written and not yet acknowledged (`getsockopt`).
#[cfg(test)]
pub const SO_NWRITE: i32 = 4132;

// std/os/net.blood
#[cfg(test)]
pub const SO_RCVBUF: i32 = rt::os::net_consts_for_os(target_os()).so_rcvbuf;

// std/os/net.blood
#[cfg(test)]
pub const SO_REUSEADDR: i32 = rt::os::net_consts_for_os(target_os()).so_reuseaddr;

// std/os/net.blood
#[cfg(test)]
pub const SO_SNDBUF: i32 = rt::os::net_consts_for_os(target_os()).so_sndbuf;

// std/os/net.blood
#[cfg(test)]
pub const TCP_CONNECTION_INFO: i32 = 262;

// std/os/net.blood
/// Linux `IPPROTO_TCP` option to hold partial frames until uncorked (`3`); `0` elsewhere.
#[cfg(test)]
pub const TCP_CORK: i32 = if cfg!(target_os = "linux") { 3 } else { 0 };

// std/os/net.blood
/// Linux `IPPROTO_TCP` listener option waking `accept` only once data arrives (`9`); `0` elsewhere.
#[cfg(test)]
pub const TCP_DEFER_ACCEPT: i32 = if cfg!(target_os = "linux") { 9 } else { 0 };

// std/os/net.blood
/// `IPPROTO_TCP` TCP Fast Open option (`23` Linux, `261` Darwin, `15` Windows).
#[cfg(test)]
pub const TCP_FASTOPEN: i32 = match target_os() {
    Os::Linux => 23,
    Os::MacOs => 261,
    _ => 15,
};

// std/os/net.blood
/// `getsockopt(IPPROTO_TCP, ..)` names for the connection's own counters: Linux's `struct tcp_info`,
/// Darwin's `struct tcp_connection_info`.
#[cfg(test)]
pub const TCP_INFO: i32 = 11;

// std/os/net.blood
#[cfg(test)]
pub const TCP_NODELAY: i32 = 1;

// std/os/net.blood
/// Darwin `IPPROTO_TCP` counterpart to `TCP_CORK` (`4`); `0` elsewhere.
#[cfg(test)]
pub const TCP_NOPUSH: i32 = if cfg!(target_os = "macos") { 4 } else { 0 };

// std/os/net.blood
#[cfg(test)]
pub const TCP_NOTSENT_LOWAT: i32 = if cfg!(target_os = "linux") { 25 } else { 513 };

// std/os/net.blood
/// Linux `IPPROTO_TCP` one-shot option disabling delayed ACK (`12`, non-sticky); `0` elsewhere.
#[cfg(test)]
pub const TCP_QUICKACK: i32 = if cfg!(target_os = "linux") { 12 } else { 0 };

// std/sys/host.blood
#[cfg(test)]
pub const TCSADRAIN: i32 = 1;

// std/sys/host.blood
/// `tcsetattr`'s timing selectors, identical on Linux and Darwin.
#[cfg(test)]
pub const TCSANOW: i32 = 0;

// std/os/net.blood
/// Bytes in the send queue: Linux answers `ioctl(TIOCOUTQ)`; Darwin has no `TIOCOUTQ` (it fails
/// `ENXIO`) and uses `SO_NWRITE` instead. `FIONREAD` works on Linux, Darwin,
/// and Windows (`0x4004667f` on Darwin & Windows).
#[cfg(test)]
pub const TIOCOUTQ: u64 = if cfg!(target_os = "linux") {
    0x5411
} else {
    0x40047473
};

// std/os/net.blood
/// Linux `IPPROTO_UDP` generic receive offload (GRO) toggle (`104`); `0` elsewhere.
#[cfg(test)]
pub const UDP_GRO: i32 = if cfg!(target_os = "linux") { 104 } else { 0 };

// std/os/net.blood
/// Linux `IPPROTO_UDP` generic segmentation offload (GSO) segment size (`103`); `0` elsewhere.
#[cfg(test)]
pub const UDP_SEGMENT: i32 = if cfg!(target_os = "linux") { 103 } else { 0 };

// std/os/net.blood
/// Non-blocking socket `ioctlsocket` command on Windows (and BSD `FIONBIO`).
#[cfg(test)]
pub const FIONBIO: u64 = 0x8004667e;

// std/os/net.blood
/// Windows only (`((int)(~SO_REUSEADDR))` = `-5`): prevents active port hijacking on listeners.
#[cfg(test)]
pub const SO_EXCLUSIVEADDRUSE: i32 = -5;

// std/os/unix.blood
/// `AF_UNIX` on macOS and Linux (`1`), matching `std.os.AF_INET`.
#[cfg(test)]
pub const AF_UNIX: i32 = 1;

// std/os/unix.blood
/// Darwin `O_SEARCH` (`<sys/fcntl.h>`): pins a searchable directory descriptor without requiring
/// read permission (handles `0o300` directories under `umask 0o400`).
#[cfg(test)]
pub const UNIX_DARWIN_O_SEARCH: i32 = 0x4010_0000;

// std/os/unix.blood
/// Linux `O_PATH` (`<asm-generic/fcntl.h>`, shared by `x86_64` and `aarch64`): pins a directory
/// descriptor without requiring read/exec permission (even mode `0o000` under `umask 0o777`).
#[cfg(test)]
pub const UNIX_LINUX_O_PATH: i32 = 0x0020_0000;

// std/os/unix.blood
/// Longest pathname a Unix-domain `sockaddr_un` carries with its trailing NUL: `107` on Linux
/// (`sun_path[108]`) and `103` on macOS (`sun_path[104]`); `0` on unsupported targets.
#[cfg(test)]
pub const UNIX_PATH_MAX: u64 = match target_os() {
    Os::Linux => 107,
    Os::MacOs => 103,
    _ => 0,
};

// std/os/unix.blood
/// Linux `SO_PEERCRED` (`<sys/socket.h>`): the kernel's `struct ucred` peer credentials.
#[cfg(test)]
pub const UNIX_SO_PEERCRED: i32 = 17;

// std/os/unix.blood
/// Linux `struct ucred`: `{ pid_t pid; uid_t uid; gid_t gid; }`, 12 bytes.
#[cfg(test)]
pub const UNIX_UCRED_LEN: u32 = 12;
