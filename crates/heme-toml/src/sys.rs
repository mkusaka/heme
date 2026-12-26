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

pub fn read(fd: c_int, buf: &mut [u8]) -> Result<usize, i32> {
    loop {
        // SAFETY: the pointer and length describe the writable slice `buf`.
        let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if n >= 0 {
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

/// `stat`, or `lstat` when not to `follow` a link.
pub fn stat(path: &[u8], follow: bool) -> Result<libc::stat, i32> {
    let p = std::ffi::CString::new(path).map_err(|_| libc::EINVAL)?;
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    let get = if follow { libc::stat } else { libc::lstat };
    // SAFETY: `p` is NUL-terminated; `st` is read only when the call reports success.
    unsafe {
        if get(p.as_ptr(), st.as_mut_ptr()) == 0 {
            Ok(st.assume_init())
        } else {
            Err(errno())
        }
    }
}

pub fn open(path: &[u8], flags: c_int, mode: u32) -> Result<std::os::fd::OwnedFd, i32> {
    use std::os::fd::{FromRawFd, OwnedFd};
    let p = std::ffi::CString::new(path).map_err(|_| libc::EINVAL)?;
    loop {
        // SAFETY: `p` is NUL-terminated and the mode is passed as open expects it.
        let fd = unsafe { libc::open(p.as_ptr(), flags | libc::O_CLOEXEC, mode as libc::c_uint) };
        if fd >= 0 {
            // SAFETY: open just returned this descriptor and nothing else owns it.
            return Ok(unsafe { OwnedFd::from_raw_fd(fd) });
        }
        match errno() {
            libc::EINTR => {}
            e => return Err(e),
        }
    }
}

/// What `fsync`, `fchmod` and `close` report.
fn status(code: c_int) -> Result<(), i32> {
    if code == 0 { Ok(()) } else { Err(errno()) }
}

/// Flushes to the disk itself, which plain `fsync` does not do on macOS.
pub fn sync(fd: c_int) -> Result<(), i32> {
    #[cfg(target_os = "macos")]
    // SAFETY: F_FULLFSYNC takes no argument and only affects the descriptor.
    if unsafe { libc::fcntl(fd, libc::F_FULLFSYNC) } == 0 {
        return Ok(());
    }
    // SAFETY: fsync only affects the descriptor.
    match status(unsafe { libc::fsync(fd) }) {
        // Some file systems cannot flush a directory.
        Err(libc::EINVAL | libc::ENOTSUP) => Ok(()),
        other => other,
    }
}

pub fn chmod(fd: c_int, mode: u32) -> Result<(), i32> {
    // SAFETY: fchmod only affects the descriptor.
    status(unsafe { libc::fchmod(fd, mode as libc::mode_t) })
}

/// Closes and reports what a plain drop would hide.
pub fn close(fd: std::os::fd::OwnedFd) -> Result<(), i32> {
    use std::os::fd::IntoRawFd;
    // SAFETY: the descriptor is owned and given up here.
    status(unsafe { libc::close(fd.into_raw_fd()) })
}

/// Everything left to read. `hint` is the expected size.
pub fn read_all(fd: c_int, hint: usize) -> Result<Vec<u8>, i32> {
    let mut buf = vec![0; hint.max(64 * 1024) + 1];
    let mut n = 0;
    loop {
        if n == buf.len() {
            buf.resize(n * 2, 0);
        }
        match read(fd, &mut buf[n..])? {
            0 => break,
            got => n += got,
        }
    }
    buf.truncate(n);
    Ok(buf)
}
