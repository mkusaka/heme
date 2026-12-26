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

/// One `read`, or `pread` when `at` is given.
pub fn read(fd: c_int, buf: &mut [u8], at: Option<u64>) -> Result<usize, i32> {
    loop {
        let (p, len) = (buf.as_mut_ptr().cast(), buf.len());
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

/// Opens for reading without blocking on a FIFO.
pub fn open(path: &[u8], flags: c_int) -> Result<std::os::fd::OwnedFd, i32> {
    use std::os::fd::{FromRawFd, OwnedFd};
    let p = std::ffi::CString::new(path).map_err(|_| libc::EINVAL)?;
    let flags = libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NONBLOCK | flags;
    loop {
        // SAFETY: `p` is NUL-terminated.
        let fd = unsafe { libc::open(p.as_ptr(), flags) };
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

/// Appends the rest of `fd` to `buf`. `hint` is the expected size.
pub fn read_to_end(fd: c_int, buf: &mut Vec<u8>, hint: usize) -> Result<(), i32> {
    let mut n = buf.len();
    // One byte more than the size, so the second read reports the end.
    buf.resize(n + hint.max(4096) + 1, 0);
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
    Ok(())
}

/// The contents of a regular file up to `max` bytes; `None` for anything else.
pub fn read_regular(path: &[u8], max: u64) -> Result<Option<Vec<u8>>, i32> {
    use std::os::fd::AsRawFd;
    let fd = open(path, 0)?;
    let st = fstat(fd.as_raw_fd())?;
    match st.st_mode & libc::S_IFMT {
        libc::S_IFREG if st.st_size as u64 <= max => {}
        libc::S_IFDIR => return Err(libc::EISDIR),
        _ => return Ok(None),
    }
    let mut buf = Vec::new();
    read_to_end(fd.as_raw_fd(), &mut buf, st.st_size as usize)?;
    Ok((buf.len() as u64 <= max).then_some(buf))
}
