//! `std.os`: `Libc`, `FdAtSys`, `ExchangeSys`, `UnameSys`.
use super::{done, done_long, missing, stat_words, with_c_string};
use crate::{CStat, DirSeek, Errno, FileTimes, RawCPath, SelfBuf, UtsName};

type Got<T> = Result<T, Errno>;

pub mod libc {
    use super::*;
    use ::libc as c;

    pub fn open(path: &str, flags: i32, mode: u32) -> Got<i32> {
        with_c_string(path.as_bytes(), |p| {
            // SAFETY: `p` is a C string for the length of the call.
            done(unsafe { c::open(p, flags, mode) })
        })
    }
    pub fn fcntl(fd: i32, cmd: i32, arg: i32) -> Got<i32> {
        // SAFETY: std only uses this for commands that take an integer.
        done(unsafe { c::fcntl(fd, cmd, arg) })
    }
    /// `arg` is the address of what `cmd` reads and writes.
    pub(crate) fn fcntl_ptr(fd: i32, cmd: i32, arg: u64) -> Got<i32> {
        let at = std::ptr::with_exposed_provenance_mut::<c::flock>(arg as usize);
        // SAFETY: the caller took `arg` from four live words, which hold a `flock`.
        done(unsafe { c::fcntl(fd, cmd, at) })
    }
    pub fn read(fd: i32, buf: &mut [u8]) -> Got<i64> {
        super::fd_at_sys::read(fd, buf)
    }
    pub fn write(fd: i32, buf: &[u8]) -> Got<i64> {
        super::fd_at_sys::write(fd, buf)
    }
    pub fn open_cstr(path: crate::CStr, flags: i32, mode: u32) -> Got<i32> {
        let crate::CStr::Raw(at) = path;
        let at = std::ptr::with_exposed_provenance(at as usize);
        // SAFETY: a `CStr` of Blood is the address of a C string that is still there.
        done(unsafe { c::open(at, flags, mode) })
    }
    /// Blood uses it for the size of a terminal and for `termios`, which are integers.
    pub fn ioctl(fd: i32, request: u64, value: &mut crate::SockValue) -> Got<i32> {
        // SAFETY: `value` is 128 writable bytes, more than any of these requests uses.
        done(unsafe { c::ioctl(fd, request as _, std::ptr::from_mut(value)) })
    }
    pub fn poll(fds: &mut crate::PollBatch, count: crate::CNfds, ms: i32) -> Got<i32> {
        const { assert!(size_of::<crate::PollFd>() == size_of::<c::pollfd>()) };
        let count = count.bits as u64;
        assert!(count <= fds.items.len() as u64);
        // SAFETY: the batch is `count` or more writable `pollfd`s.
        done(unsafe { c::poll(fds.items.as_mut_ptr().cast(), count as c::nfds_t, ms) })
    }
    pub fn fstat(fd: i32, st: &mut CStat) -> Got<i32> {
        // SAFETY: `at` is writable for a `stat`.
        stat_words(st, |at| unsafe { c::fstat(fd, at) })
    }
    pub fn fsync(fd: i32) -> Got<i32> {
        // SAFETY: the call takes an integer.
        done(unsafe { c::fsync(fd) })
    }
    pub fn fdatasync(fd: i32) -> Got<i32> {
        #[cfg(target_os = "linux")]
        // SAFETY: the call takes an integer.
        return done(unsafe { c::fdatasync(fd) });
        #[cfg(not(target_os = "linux"))]
        return fsync(fd);
    }
    pub fn flock(fd: i32, operation: i32) -> Got<i32> {
        // SAFETY: the call takes integers.
        done(unsafe { c::flock(fd, operation) })
    }
    pub fn unlink(path: &str) -> Got<i32> {
        // SAFETY: `p` is a C string for the length of the call.
        with_c_string(path.as_bytes(), |p| done(unsafe { c::unlink(p) }))
    }
    pub fn rename(from: &str, to: &str) -> Got<i32> {
        with_c_string(from.as_bytes(), |a| {
            // SAFETY: both are C strings for the length of the call.
            with_c_string(to.as_bytes(), |b| done(unsafe { c::rename(a, b) }))
        })
    }
}

pub mod fd_at_sys {
    use super::*;
    use ::libc as c;

    pub use super::libc::open;

    pub fn close(fd: i32) -> Got<i32> {
        // SAFETY: the call takes an integer. The caller gives up `fd`.
        done(unsafe { c::close(fd) })
    }
    pub fn read(fd: i32, buf: &mut [u8]) -> Got<i64> {
        // SAFETY: `buf` is writable for its whole length.
        done_long(unsafe { c::read(fd, buf.as_mut_ptr().cast(), buf.len()) })
    }
    pub fn pread(fd: i32, buf: &mut [u8], offset: i64) -> Got<i64> {
        // SAFETY: `buf` is writable for its whole length.
        done_long(unsafe { c::pread(fd, buf.as_mut_ptr().cast(), buf.len(), offset) })
    }
    pub fn write(fd: i32, buf: &[u8]) -> Got<i64> {
        // SAFETY: `buf` is readable for its whole length.
        done_long(unsafe { c::write(fd, buf.as_ptr().cast(), buf.len()) })
    }
    pub fn pwrite(fd: i32, buf: &[u8], offset: i64) -> Got<i64> {
        // SAFETY: `buf` is readable for its whole length.
        done_long(unsafe { c::pwrite(fd, buf.as_ptr().cast(), buf.len(), offset) })
    }
    pub fn lseek(fd: i32, offset: i64, whence: i32) -> Got<i64> {
        // SAFETY: the call takes integers.
        match unsafe { c::lseek(fd, offset, whence) } {
            -1 => Err(super::super::last_errno()),
            at => Ok(at),
        }
    }
    pub fn fstat(fd: i32, st: &mut CStat) -> Got<i32> {
        super::libc::fstat(fd, st)
    }
    /// `long *basep` is kept between calls in `base`.
    #[cfg(target_os = "macos")]
    pub fn getdirentries(fd: i32, buf: &mut [u8], base: &mut DirSeek) -> Got<i64> {
        unsafe extern "C" {
            #[link_name = "__getdirentries64"]
            fn getdirentries(
                fd: i32,
                buf: *mut c::c_void,
                len: usize,
                base: *mut c::c_long,
            ) -> isize;
        }
        // SAFETY: `buf` is writable for its whole length and `base` for the length of the call.
        done_long(unsafe {
            getdirentries(fd, buf.as_mut_ptr().cast(), buf.len(), &raw mut base.pos)
        })
    }
    #[cfg(not(target_os = "macos"))]
    pub fn getdirentries(_fd: i32, _buf: &mut [u8], _base: &mut DirSeek) -> Got<i64> {
        missing()
    }
    pub(crate) fn getrlimit(resource: i32, limit: &mut crate::RlimitBuf) -> Got<i32> {
        const { assert!(size_of::<crate::RlimitBuf>() == size_of::<c::rlimit>()) };
        // SAFETY: `RlimitBuf` is the two unsigned 64-bit words of a `struct rlimit`, and writable.
        done(unsafe { c::getrlimit(resource as _, std::ptr::from_mut(limit).cast()) })
    }
    pub(crate) fn setrlimit(resource: i32, limit: crate::RlimitBuf) -> Got<i32> {
        // SAFETY: as above, and only read.
        done(unsafe { c::setrlimit(resource as _, std::ptr::from_ref(&limit).cast()) })
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn fstatfs_sys(nr: i64, fd: i64, buf: &mut crate::LinuxStatfsBuf) -> Got<i64> {
        const { assert!(size_of::<crate::LinuxStatfsBuf>() >= size_of::<c::statfs>()) };
        let at = std::ptr::from_mut(buf);
        // SAFETY: `at` is writable for the integers of a `struct statfs`.
        done_long(unsafe { c::syscall(nr as c::c_long, fd, at) } as isize)
    }
    #[cfg(not(target_os = "linux"))]
    pub(crate) fn fstatfs_sys(_nr: i64, _fd: i64, _buf: &mut crate::LinuxStatfsBuf) -> Got<i64> {
        missing()
    }
    /// `buf` is the address of `count` writable bytes.
    #[cfg(target_os = "linux")]
    pub(crate) fn getdents64_sys(
        nr: i64,
        fd: i64,
        buf: crate::ffi::MutPtr,
        count: u64,
    ) -> Got<i64> {
        let at = std::ptr::with_exposed_provenance_mut::<u8>(buf.0 as usize);
        // SAFETY: the caller took `buf` and `count` from a live buffer.
        done_long(unsafe { c::syscall(nr as c::c_long, fd, at, count) } as isize)
    }
    #[cfg(not(target_os = "linux"))]
    pub(crate) fn getdents64_sys(
        _nr: i64,
        _fd: i64,
        _buf: crate::ffi::MutPtr,
        _count: u64,
    ) -> Got<i64> {
        missing()
    }
    pub fn openat_cpath(dir: i32, path: RawCPath, flags: i32, mode: u32) -> Got<i32> {
        // SAFETY: `path` is a C string for the length of the call.
        done(unsafe { c::openat(dir, path.as_ptr(), flags, mode) })
    }
    pub fn mkdirat_cpath(dir: i32, path: RawCPath, mode: u32) -> Got<i32> {
        // SAFETY: `path` is a C string for the length of the call.
        done(unsafe { c::mkdirat(dir, path.as_ptr(), mode as c::mode_t) })
    }
    pub fn fstatat_cpath(dir: i32, path: RawCPath, st: &mut CStat, flags: i32) -> Got<i32> {
        // SAFETY: `path` is a C string for the length of the call, and `at` is writable for a
        // `stat`.
        stat_words(st, |at| unsafe {
            c::fstatat(dir, path.as_ptr(), at, flags)
        })
    }
    #[cfg(test)]
    pub(crate) fn openat(dir: i32, path: crate::CStr, flags: i32, mode: u32) -> Got<i32> {
        let crate::CStr::Raw(path) = path;
        let path = std::ptr::with_exposed_provenance(path as usize);
        // SAFETY: a `CStr` of Blood is the address of a C string that is still there.
        done(unsafe { c::openat(dir, path, flags, mode) })
    }
    #[cfg(test)]
    pub fn stat(path: &str, st: &mut CStat) -> Got<i32> {
        with_c_string(path.as_bytes(), |p| {
            // SAFETY: `p` is a C string, and `at` is writable for a `stat`.
            stat_words(st, |at| unsafe { c::stat(p, at) })
        })
    }
    #[cfg(test)]
    pub(crate) fn fstatat(dir: i32, path: crate::CStr, st: &mut CStat, flags: i32) -> Got<i32> {
        let crate::CStr::Raw(path) = path;
        let path = std::ptr::with_exposed_provenance(path as usize);
        // SAFETY: a `CStr` of Blood is the address of a C string that is still there, and `at` is
        // writable for a `stat`.
        stat_words(st, |at| unsafe { c::fstatat(dir, path, at, flags) })
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn statx_sys(
        nr: i64,
        dir: i64,
        path: RawCPath,
        flags: i64,
        mask: i64,
        stat: &mut crate::StatxBuf,
    ) -> Got<i64> {
        const { assert!(size_of::<crate::StatxBuf>() == size_of::<c::statx>()) };
        let at = std::ptr::from_mut(stat);
        // SAFETY: `path` is a C string for the length of the call, and `at` is writable for the
        // integers of a `struct statx`.
        let got = unsafe { c::syscall(nr as c::c_long, dir, path.as_ptr(), flags, mask, at) };
        done_long(got as isize)
    }
    #[cfg(not(target_os = "linux"))]
    pub(crate) fn statx_sys(
        _nr: i64,
        _dir: i64,
        _path: RawCPath,
        _flags: i64,
        _mask: i64,
        _stat: &mut crate::StatxBuf,
    ) -> Got<i64> {
        missing()
    }
    pub fn faccessat_cpath(dir: i32, path: RawCPath, mode: i32, flags: i32) -> Got<i32> {
        // SAFETY: `path` is a C string for the length of the call.
        done(unsafe { c::faccessat(dir, path.as_ptr(), mode, flags) })
    }
    #[cfg(test)]
    pub fn readlinkat_cpath(dir: i32, path: RawCPath, buf: &mut [u8]) -> Got<i64> {
        // SAFETY: `path` is a C string, and `buf` is writable for its whole length.
        done_long(unsafe { c::readlinkat(dir, path.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) })
    }
    pub fn unlinkat_cpath(dir: i32, path: RawCPath, flags: i32) -> Got<i32> {
        // SAFETY: `path` is a C string for the length of the call.
        done(unsafe { c::unlinkat(dir, path.as_ptr(), flags) })
    }
    pub fn linkat_cpath(
        old_dir: i32,
        old: RawCPath,
        new_dir: i32,
        new: RawCPath,
        flags: i32,
    ) -> Got<i32> {
        // SAFETY: both are C strings for the length of the call.
        done(unsafe { c::linkat(old_dir, old.as_ptr(), new_dir, new.as_ptr(), flags) })
    }
    pub fn renameat_cpath(old_dir: i32, old: RawCPath, new_dir: i32, new: RawCPath) -> Got<i32> {
        // SAFETY: both are C strings for the length of the call.
        done(unsafe { c::renameat(old_dir, old.as_ptr(), new_dir, new.as_ptr()) })
    }
    pub fn symlinkat_cpath(target: RawCPath, dir: i32, link: RawCPath) -> Got<i32> {
        // SAFETY: both are C strings for the length of the call.
        done(unsafe { c::symlinkat(target.as_ptr(), dir, link.as_ptr()) })
    }
    fn timespecs(times: FileTimes) -> [c::timespec; 2] {
        [times.access, times.modified].map(|t| c::timespec {
            tv_sec: t.sec as _,
            tv_nsec: t.nsec as _,
        })
    }
    pub fn futimens_sys(fd: i32, times: FileTimes) -> Got<i32> {
        // SAFETY: the two elements live until the call returns.
        done(unsafe { c::futimens(fd, timespecs(times).as_ptr()) })
    }
    pub fn utimensat_cpath(dir: i32, path: RawCPath, times: FileTimes, flags: i32) -> Got<i32> {
        // SAFETY: `path` is a C string, and the two elements live until the call returns.
        done(unsafe { c::utimensat(dir, path.as_ptr(), timespecs(times).as_ptr(), flags) })
    }
}

pub mod exchange_sys {
    use super::*;

    #[cfg(target_os = "linux")]
    pub fn renameat2_sys(
        nr: i64,
        from_dir: i64,
        from: &str,
        to_dir: i64,
        to: &str,
        flags: i64,
    ) -> Got<i64> {
        with_c_string(from.as_bytes(), |a| {
            with_c_string(to.as_bytes(), |b| {
                // SAFETY: both are C strings for the length of the call, which takes no other
                // pointer.
                let got =
                    unsafe { ::libc::syscall(nr as ::libc::c_long, from_dir, a, to_dir, b, flags) };
                done_long(got as isize)
            })
        })
    }
    #[cfg(not(target_os = "linux"))]
    pub fn renameat2_sys(
        _nr: i64,
        _from_dir: i64,
        _from: &str,
        _to_dir: i64,
        _to: &str,
        _flags: i64,
    ) -> Got<i64> {
        missing()
    }
    #[cfg(target_os = "macos")]
    pub fn renameatx_np_sys(
        from_dir: i32,
        from: &str,
        to_dir: i32,
        to: &str,
        flags: u32,
    ) -> Got<i32> {
        with_c_string(from.as_bytes(), |a| {
            with_c_string(to.as_bytes(), |b| {
                // SAFETY: both are C strings for the length of the call.
                done(unsafe { ::libc::renameatx_np(from_dir, a, to_dir, b, flags) })
            })
        })
    }
    #[cfg(not(target_os = "macos"))]
    pub fn renameatx_np_sys(
        _from_dir: i32,
        _from: &str,
        _to_dir: i32,
        _to: &str,
        _flags: u32,
    ) -> Got<i32> {
        missing()
    }
}

pub mod uname_sys {
    use super::*;

    pub fn uname(name: &mut UtsName) -> i32 {
        const { assert!(size_of::<::libc::utsname>() <= size_of::<UtsName>()) };
        // SAFETY: the bytes are writable, have room for a `utsname`, and it is made of characters.
        unsafe { ::libc::uname(name.bytes.as_mut_ptr().cast()) }
    }
}

pub mod random_sys {
    use super::*;

    /// Fills up to 256 bytes.
    pub fn getentropy(buf: &mut [u8]) -> Got<i32> {
        // SAFETY: `buf` is writable for its whole length.
        done(unsafe { ::libc::getentropy(buf.as_mut_ptr().cast(), buf.len()) })
    }
}

pub mod proc_sys {
    use super::*;

    /// `_NSGetExecutablePath`: 0 when the path fits.
    #[cfg(target_os = "macos")]
    pub fn exec_path(buf: &mut SelfBuf, size: &mut u32) -> i32 {
        assert!(*size as usize <= buf.bytes.len());
        #[allow(deprecated, reason = "another crate for one function of the C library")]
        // SAFETY: `buf` is writable for `size` bytes, as checked above.
        unsafe {
            ::libc::_NSGetExecutablePath(buf.bytes.as_mut_ptr().cast(), size)
        }
    }
    #[cfg(not(target_os = "macos"))]
    pub fn exec_path(_buf: &mut SelfBuf, _size: &mut u32) -> i32 {
        -1
    }
}

/// Waiting for events on macOS.
pub(crate) mod kqueue_sys {
    use super::*;
    use crate::{Kevent64, KeventBatch8, KeventBatch64, Timespec};

    #[cfg(target_os = "macos")]
    pub fn kqueue() -> Got<i32> {
        // SAFETY: the call takes nothing.
        done(unsafe { ::libc::kqueue() })
    }
    #[cfg(target_os = "macos")]
    fn batch(
        queue: i32,
        changes: &[Kevent64],
        count: i32,
        events: &mut [Kevent64],
        room: i32,
        flags: u32,
        timeout: Option<Timespec>,
    ) -> Got<i32> {
        const { assert!(size_of::<Kevent64>() == size_of::<::libc::kevent64_s>()) };
        const { assert!(size_of::<Timespec>() == size_of::<::libc::timespec>()) };
        assert!(usize::try_from(count).is_ok_and(|n| n <= changes.len()));
        assert!(usize::try_from(room).is_ok_and(|n| n <= events.len()));
        let timeout = timeout
            .as_ref()
            .map_or(std::ptr::null(), std::ptr::from_ref);
        let (from, to) = (changes.as_ptr().cast(), events.as_mut_ptr().cast());
        // SAFETY: both lists have as many `kevent64_s` as is said, and `to` is writable. The time
        // lives through the call.
        done(unsafe { ::libc::kevent64(queue, from, count, to, room, flags, timeout.cast()) })
    }
    #[cfg(target_os = "macos")]
    pub fn kevent64_one(
        queue: i32,
        change: Kevent64,
        count: i32,
        event: &mut Kevent64,
        room: i32,
        flags: u32,
        timeout: Option<Timespec>,
    ) -> Got<i32> {
        let event = std::slice::from_mut(event);
        batch(queue, &[change], count, event, room, flags, timeout)
    }
    #[cfg(target_os = "macos")]
    pub fn kevent64_8(
        queue: i32,
        changes: KeventBatch8,
        count: i32,
        events: &mut KeventBatch8,
        room: i32,
        flags: u32,
        timeout: Option<Timespec>,
    ) -> Got<i32> {
        batch(
            queue,
            &changes.items,
            count,
            &mut events.items,
            room,
            flags,
            timeout,
        )
    }
    #[cfg(target_os = "macos")]
    pub fn kevent64_64(
        queue: i32,
        changes: Option<KeventBatch8>,
        count: i32,
        events: &mut KeventBatch64,
        room: i32,
        flags: u32,
        timeout: Option<Timespec>,
    ) -> Got<i32> {
        let changes = changes.as_ref().map_or(&[][..], |c| &c.items);
        batch(
            queue,
            changes,
            count,
            &mut events.items,
            room,
            flags,
            timeout,
        )
    }
    #[cfg(not(target_os = "macos"))]
    pub fn kqueue() -> Got<i32> {
        missing()
    }
    #[cfg(not(target_os = "macos"))]
    pub fn kevent64_one(
        _queue: i32,
        _change: Kevent64,
        _changes: i32,
        _event: &mut Kevent64,
        _events: i32,
        _flags: u32,
        _timeout: Option<Timespec>,
    ) -> Got<i32> {
        missing()
    }
    #[cfg(not(target_os = "macos"))]
    pub fn kevent64_8(
        _queue: i32,
        _changes: KeventBatch8,
        _count: i32,
        _events: &mut KeventBatch8,
        _room: i32,
        _flags: u32,
        _timeout: Option<Timespec>,
    ) -> Got<i32> {
        missing()
    }
    #[cfg(not(target_os = "macos"))]
    pub fn kevent64_64(
        _queue: i32,
        _changes: Option<KeventBatch8>,
        _count: i32,
        _events: &mut KeventBatch64,
        _room: i32,
        _flags: u32,
        _timeout: Option<Timespec>,
    ) -> Got<i32> {
        missing()
    }
}

/// Waiting for events on Linux.
pub(crate) mod epoll_sys {
    use super::*;
    use crate::{
        EpollEntry, EpollEvents, EpollEvents512, EventFdBuf, SigSet, SignalfdSiginfo, Timespec,
    };

    #[cfg(target_os = "linux")]
    pub fn epoll_create1(flags: i32) -> Got<i32> {
        // SAFETY: the call takes an integer.
        done(unsafe { ::libc::epoll_create1(flags) })
    }
    #[cfg(target_os = "linux")]
    pub fn epoll_ctl(ep: i32, op: i32, fd: i32, event: EpollEntry) -> Got<i32> {
        const { assert!(size_of::<::libc::epoll_event>() <= size_of::<EpollEntry>()) };
        let mut event = event;
        // SAFETY: Blood has laid the words out as the `epoll_event` of this machine.
        done(unsafe { ::libc::epoll_ctl(ep, op, fd, std::ptr::from_mut(&mut event).cast()) })
    }
    #[cfg(target_os = "linux")]
    pub fn epoll_wait_512(ep: i32, events: &mut EpollEvents512, max: i32, ms: i32) -> Got<i32> {
        assert!(max <= 512);
        const { assert!(size_of::<::libc::epoll_event>() * 512 <= size_of::<EpollEvents512>()) };
        // SAFETY: there is room for `max` events.
        done(unsafe { ::libc::epoll_wait(ep, std::ptr::from_mut(events).cast(), max, ms) })
    }
    #[cfg(target_os = "linux")]
    pub fn epoll_pwait2_ts_512(
        nr: i64,
        ep: i64,
        events: &mut EpollEvents512,
        max: i64,
        timeout: Timespec,
        mask: i64,
        mask_size: i64,
    ) -> Got<i64> {
        assert!(max <= 512 && mask == 0);
        let events = std::ptr::from_mut(events);
        let timeout = std::ptr::from_ref(&timeout);
        // SAFETY: there is room for `max` events, the time lives through the call, and no set of
        // signals is given.
        let got = unsafe {
            ::libc::syscall(
                nr as ::libc::c_long,
                ep,
                events,
                max,
                timeout,
                mask,
                mask_size,
            )
        };
        done_long(got as isize)
    }
    #[cfg(target_os = "linux")]
    pub fn eventfd(value: u32, flags: i32) -> Got<i32> {
        // SAFETY: the call takes integers.
        done(unsafe { ::libc::eventfd(value, flags) })
    }
    #[cfg(target_os = "linux")]
    pub fn epoll_wait(ep: i32, events: &mut EpollEvents, max: i32, ms: i32) -> Got<i32> {
        assert!(max <= 64);
        const { assert!(size_of::<::libc::epoll_event>() * 64 <= size_of::<EpollEvents>()) };
        // SAFETY: there is room for `max` events.
        done(unsafe { ::libc::epoll_wait(ep, std::ptr::from_mut(events).cast(), max, ms) })
    }
    #[cfg(not(target_os = "linux"))]
    pub fn epoll_wait(_ep: i32, _events: &mut EpollEvents, _max: i32, _ms: i32) -> Got<i32> {
        missing()
    }
    #[cfg(not(target_os = "linux"))]
    pub fn epoll_create1(_flags: i32) -> Got<i32> {
        missing()
    }
    #[cfg(not(target_os = "linux"))]
    pub fn epoll_ctl(_ep: i32, _op: i32, _fd: i32, _event: EpollEntry) -> Got<i32> {
        missing()
    }
    #[cfg(not(target_os = "linux"))]
    pub fn epoll_wait_512(_ep: i32, _events: &mut EpollEvents512, _max: i32, _ms: i32) -> Got<i32> {
        missing()
    }
    #[cfg(not(target_os = "linux"))]
    pub fn epoll_pwait2_ts_512(
        _nr: i64,
        _ep: i64,
        _events: &mut EpollEvents512,
        _max: i64,
        _timeout: Timespec,
        _mask: i64,
        _mask_size: i64,
    ) -> Got<i64> {
        missing()
    }
    #[cfg(not(target_os = "linux"))]
    pub fn eventfd(_value: u32, _flags: i32) -> Got<i32> {
        missing()
    }
    pub fn eventfd_read(fd: i32, value: &mut EventFdBuf, count: u64) -> Got<i64> {
        assert!(count <= size_of::<EventFdBuf>() as u64);
        // SAFETY: `value` is writable for `count` bytes, and any bytes are an integer.
        done_long(unsafe { ::libc::read(fd, std::ptr::from_mut(value).cast(), count as usize) })
    }
    #[cfg(test)]
    pub fn eventfd_write(fd: i32, value: EventFdBuf, count: u64) -> Got<i64> {
        assert!(count <= size_of::<EventFdBuf>() as u64);
        // SAFETY: `value` is readable for `count` bytes.
        done_long(unsafe { ::libc::write(fd, std::ptr::from_ref(&value).cast(), count as usize) })
    }
    #[cfg(target_os = "linux")]
    pub fn signalfd(fd: i32, mask: SigSet, flags: i32) -> Got<i32> {
        const { assert!(size_of::<::libc::sigset_t>() <= size_of::<SigSet>()) };
        // SAFETY: `mask` is a live set.
        done(unsafe { ::libc::signalfd(fd, std::ptr::from_ref(&mask).cast(), flags) })
    }
    #[cfg(not(target_os = "linux"))]
    pub fn signalfd(_fd: i32, _mask: SigSet, _flags: i32) -> Got<i32> {
        missing()
    }
    pub fn signalfd_read(fd: i32, info: &mut SignalfdSiginfo, count: u64) -> Got<i64> {
        assert!(count <= size_of::<SignalfdSiginfo>() as u64);
        // SAFETY: `info` is writable for `count` bytes, and any bytes are integers.
        done_long(unsafe { ::libc::read(fd, std::ptr::from_mut(info).cast(), count as usize) })
    }
}

pub mod argv {
    /// The `i`th argument after the name of the program. What is not UTF-8 becomes U+FFFD.
    pub fn get(i: u64) -> Option<crate::Str> {
        let word = crate::ffi::arg_bytes_at(i)?;
        Some(crate::Str::from(String::from_utf8_lossy(&word).as_ref()))
    }
}
