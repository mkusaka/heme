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

/// The most one call reads. macOS refuses more than `i32::MAX`.
const READ_MAX: usize = 1 << 30;

/// One `read`, or `pread` when `at` is given.
pub fn read(fd: c_int, buf: &mut [u8], at: Option<u64>) -> Result<usize, i32> {
    loop {
        let (p, len) = (buf.as_mut_ptr().cast(), buf.len().min(READ_MAX));
        // SAFETY: `p` and `len` describe the writable slice `buf`.
        let n = unsafe {
            match at {
                Some(at) => libc::pread(fd, p, len, at as libc::off_t),
                None => libc::read(fd, p, len),
            }
        };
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

/// The new offset, or -1.
pub fn seek(fd: c_int, to: i64, whence: c_int) -> i64 {
    // SAFETY: lseek only moves the offset of `fd`.
    unsafe { libc::lseek(fd, to as libc::off_t, whence) as i64 }
}

pub fn is_tty(fd: c_int) -> bool {
    // SAFETY: isatty only inspects the descriptor.
    unsafe { libc::isatty(fd) == 1 }
}
