//! Thin POSIX layer: raw descriptors, so a closed stdout is an error rather than ignored.
use std::ffi::{CStr, c_char, c_int};

pub const STDOUT: c_int = 1;
pub const STDERR: c_int = 2;

/// Copies `argv[1..]` as raw bytes. SIGPIPE keeps its inherited disposition, as in diff.
///
/// # Safety
/// `argc` and `argv` must be the values the C runtime passed to `main`.
pub unsafe fn init(argc: c_int, argv: *const *const c_char) -> Vec<Vec<u8>> {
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
    if let Some(result) = capture::write(fd, data) {
        return result;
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

/// One `read`, or `pread` when `at` is given.
pub fn read(fd: c_int, buf: &mut [u8], at: Option<u64>) -> Result<usize, i32> {
    #[cfg(test)]
    if fd == 0 {
        return Ok(capture::read(buf));
    }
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

pub fn is_tty(fd: c_int) -> bool {
    #[cfg(test)]
    if fd == STDOUT {
        return capture::with(|s| s.tty);
    }
    // SAFETY: isatty only inspects the descriptor.
    unsafe { libc::isatty(fd) == 1 }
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

/// Everything left to read. `hint` is the expected size.
pub fn read_all(fd: c_int, hint: usize) -> Result<Vec<u8>, i32> {
    let mut buf = vec![0; hint.max(64 * 1024) + 1];
    let mut n = 0;
    loop {
        if n == buf.len() {
            buf.resize(n * 2, 0);
        }
        match read(fd, &mut buf[n..], None)? {
            0 => break,
            got => n += got,
        }
    }
    buf.truncate(n);
    Ok(buf)
}

/// Local time and the offset from UTC in seconds.
pub fn local_time(seconds: i64) -> (libc::tm, i64) {
    let t = seconds as libc::time_t;
    let mut tm = std::mem::MaybeUninit::<libc::tm>::zeroed();
    // SAFETY: both pointers are valid; a zeroed `tm` is a valid value even if the call fails.
    unsafe {
        libc::localtime_r(&t, tm.as_mut_ptr());
        let tm = tm.assume_init();
        (tm, tm.tm_gmtoff)
    }
}

/// Standard streams of unit tests: buffers of the thread, like the capture layer of Blood's tests.
#[cfg(test)]
pub mod capture {
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct Streams {
        pub input: Vec<u8>,
        pub out: Vec<u8>,
        pub err: Vec<u8>,
        /// What writing to standard output fails with.
        pub fault: Option<i32>,
        pub tty: bool,
    }

    thread_local!(static STREAMS: RefCell<Streams> = RefCell::default());

    pub fn with<T>(f: impl FnOnce(&mut Streams) -> T) -> T {
        STREAMS.with_borrow_mut(f)
    }

    pub fn read(buf: &mut [u8]) -> usize {
        with(|s| {
            let n = buf.len().min(s.input.len());
            buf[..n].copy_from_slice(&s.input[..n]);
            s.input.drain(..n);
            n
        })
    }

    pub fn write(fd: i32, data: &[u8]) -> Option<Result<(), i32>> {
        with(|s| {
            match (fd, s.fault) {
                (super::STDOUT, Some(errno)) => return Some(Err(errno)),
                (super::STDOUT, None) => s.out.extend_from_slice(data),
                (super::STDERR, _) => s.err.extend_from_slice(data),
                _ => return None,
            }
            Some(Ok(()))
        })
    }
}
