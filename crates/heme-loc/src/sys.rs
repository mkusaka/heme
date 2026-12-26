//! Thin POSIX layer: raw descriptors, so a closed stdout is an error rather than ignored.
use std::ffi::{CStr, c_char, c_int};

pub const STDOUT: c_int = 1;
pub const STDERR: c_int = 2;

/// Copies `argv[1..]` as raw bytes and makes a closed pipe an `EPIPE` error instead of a signal.
///
/// # Safety
/// `argc` and `argv` must be the values the C runtime passed to `main`.
pub unsafe fn init(argc: c_int, argv: *const *const c_char) -> Vec<Vec<u8>> {
    // SAFETY: setting a signal disposition before any thread exists.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    (1..argc.max(1) as usize)
        // SAFETY: the caller promises `argc` valid NUL-terminated strings in `argv`.
        .map(|i| unsafe { CStr::from_ptr(*argv.add(i)) }.to_bytes().to_vec())
        .collect()
}

pub fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// Writes all of `data`, or returns the errno of the failing `write`.
pub fn write_all(fd: c_int, mut data: &[u8]) -> Result<(), i32> {
    #[cfg(test)]
    if let Some(done) = crate::tests::write(fd, data) {
        return done;
    }
    while !data.is_empty() {
        // SAFETY: the pointer and length describe the live slice `data`.
        let n = unsafe { libc::write(fd, data.as_ptr().cast(), data.len()) };
        if n >= 0 {
            data = &data[n as usize..];
            continue;
        }
        match errno() {
            libc::EINTR => {}
            libc::EAGAIN => {
                let mut p = libc::pollfd {
                    fd,
                    events: libc::POLLOUT,
                    revents: 0,
                };
                // SAFETY: `p` is one valid pollfd.
                unsafe { libc::poll(&mut p, 1, -1) };
            }
            e => return Err(e),
        }
    }
    Ok(())
}

/// Best-effort diagnostics; a failed write to stderr is dropped.
pub fn warn(line: &[u8]) {
    let _ = write_all(STDERR, line);
}

/// The system's text for `errno`, without Rust's `(os error N)` suffix.
pub fn message(errno: i32) -> String {
    // SAFETY: strerror returns a NUL-terminated string valid until the next call; it is copied.
    unsafe { CStr::from_ptr(libc::strerror(errno)) }
        .to_string_lossy()
        .into_owned()
}

/// The most one call reads. macOS refuses more than `i32::MAX`.
const READ_MAX: usize = 1 << 30;

/// Adds the bytes of one `read`, at most `most`, to `buf`, which has room for them.
pub fn read(fd: c_int, buf: &mut Vec<u8>, most: usize) -> Result<usize, i32> {
    #[cfg(test)]
    if let Some(done) = crate::tests::faults::read(buf) {
        return done;
    }
    let room = buf.spare_capacity_mut();
    let len = room.len().min(most).min(READ_MAX);
    loop {
        // SAFETY: `len` bytes from the pointer on are spare capacity of `buf`.
        let n = unsafe { libc::read(fd, room.as_mut_ptr().cast(), len) };
        if n >= 0 {
            // SAFETY: `read` has just written `n` bytes behind the old end.
            unsafe { buf.set_len(buf.len() + n as usize) };
            return Ok(n as usize);
        }
        match errno() {
            libc::EINTR => {}
            e => return Err(e),
        }
    }
}

pub fn fstat(fd: c_int) -> Result<libc::stat, i32> {
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `st` is writable; it is read only when fstat reports success.
    unsafe {
        if libc::fstat(fd, st.as_mut_ptr()) == 0 {
            Ok(st.assume_init())
        } else {
            Err(errno())
        }
    }
}

pub fn stat(path: &[u8]) -> Result<libc::stat, i32> {
    let p = std::ffi::CString::new(path).map_err(|_| libc::EINVAL)?;
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `p` is NUL-terminated; `st` is read only when stat reports success.
    unsafe {
        if libc::stat(p.as_ptr(), st.as_mut_ptr()) == 0 {
            Ok(st.assume_init())
        } else {
            Err(errno())
        }
    }
}

/// Opens for reading without blocking on a FIFO.
pub fn open(path: &[u8], flags: c_int) -> Result<std::os::fd::OwnedFd, i32> {
    use std::os::fd::{FromRawFd, OwnedFd};
    let p = std::ffi::CString::new(path).map_err(|_| libc::EINVAL)?;
    #[cfg(test)]
    crate::tests::faults::before_open()?;
    let flags = libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NONBLOCK | flags;
    loop {
        // SAFETY: `p` is NUL-terminated.
        let fd = unsafe { libc::open(p.as_ptr(), flags) };
        if fd >= 0 {
            #[cfg(test)]
            crate::tests::faults::opened(fd);
            // SAFETY: open just returned this descriptor and nothing else owns it.
            return Ok(unsafe { OwnedFd::from_raw_fd(fd) });
        }
        match errno() {
            libc::EINTR => {}
            e => return Err(e),
        }
    }
}

/// The magic number of the file system that holds `fd`.
#[cfg(target_os = "linux")]
pub fn file_system(fd: c_int) -> Result<u64, i32> {
    let mut st = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `st` is writable; it is read only when fstatfs reports success.
    unsafe {
        if libc::fstatfs(fd, st.as_mut_ptr()) == 0 {
            Ok(st.assume_init().f_type as u64)
        } else {
            Err(errno())
        }
    }
}
