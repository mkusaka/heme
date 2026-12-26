//! The calls of the system that `heme_walk` does not wrap.

use heme_walk::os::with_cstr;
use heme_walk::{DirFd, Stat};
use std::ffi::CStr;
use std::io;
use std::os::fd::RawFd;

/// The metadata of `path`.
pub fn stat_path(path: &[u8], follow: bool) -> io::Result<Stat> {
    Ok(with_cstr(path, |_| heme_walk::os::stat_path(path, follow))?)
}

/// Opens the directory `path`, whatever its length.
pub fn open_root(path: &[u8]) -> io::Result<DirFd> {
    Ok(DirFd::open_path_bytes(path, true)?)
}

/// Whether the effective user may execute `path`, following a symlink.
pub fn can_execute(at: RawFd, path: &CStr) -> bool {
    // SAFETY: `path` is NUL-terminated and outlives the call.
    unsafe { libc::faccessat(at, path.as_ptr(), libc::X_OK, libc::AT_EACCESS) == 0 }
}

/// The operating system's text for an error, without Rust's `(os error N)` suffix.
pub fn message(e: &io::Error) -> String {
    let code = match e.raw_os_error() {
        Some(libc::EPERM) => libc::EACCES,
        Some(c) => c,
        None if e.kind() == io::ErrorKind::NotFound => libc::ENOENT,
        None if e.kind() == io::ErrorKind::PermissionDenied => libc::EACCES,
        None => libc::EINVAL,
    };
    let full = io::Error::from_raw_os_error(code).to_string();
    match full.rfind(" (os error ") {
        Some(at) => full[..at].to_string(),
        None => full,
    }
}

/// A variable of the environment. The tests of this crate set their own.
pub fn env_var(key: &str) -> Option<Vec<u8>> {
    #[cfg(test)]
    return crate::tests::host::env_var(key);
    #[cfg(not(test))]
    std::env::var_os(key).map(std::os::unix::ffi::OsStringExt::into_vec)
}

/// Whether standard output is a terminal.
pub fn stdout_is_tty() -> bool {
    #[cfg(test)]
    return crate::tests::host::is_tty();
    #[cfg(not(test))]
    // SAFETY: `isatty` only inspects the descriptor.
    return unsafe { libc::isatty(1) == 1 };
}

/// Seconds east of UTC in the local zone at `utc` seconds.
pub fn zone_offset(utc: i64) -> i64 {
    #[cfg(test)]
    if let Some(offset) = crate::tests::host::zone_offset(utc) {
        return offset;
    }
    let bound = i64::MAX / 1_000_000_000;
    let t = utc.clamp(-bound, bound) as libc::time_t;
    // SAFETY: an all-zero `tm` is a valid value to be overwritten.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers refer to live locals, and `localtime_r` keeps neither.
    let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
    if ok { tm.tm_gmtoff } else { 0 }
}

/// Writes to standard error, where a failure has nowhere to be reported.
pub fn write_stderr(bytes: &[u8]) {
    #[cfg(test)]
    if crate::tests::host::write_stderr(bytes) {
        return;
    }
    let _ = io::Write::write_all(&mut io::stderr(), bytes);
}

/// Prints one line of a message to standard error.
macro_rules! complain {
    ($($message:tt)*) => {
        crate::sys::write_stderr(format!("hfd: {}\n", format_args!($($message)*)).as_bytes())
    };
}
pub(crate) use complain;

/// Writes all of `bytes` to standard output: `false` once the reader has gone away.
pub fn write_stdout(mut bytes: &[u8]) -> io::Result<bool> {
    #[cfg(test)]
    if let Some(result) = crate::tests::host::write_stdout(bytes) {
        return result;
    }
    while !bytes.is_empty() {
        // SAFETY: the pointer and length describe `bytes`.
        let n = unsafe { libc::write(1, bytes.as_ptr().cast(), bytes.len().min(1 << 30)) };
        if n >= 0 {
            bytes = &bytes[n as usize..];
            continue;
        }
        let e = io::Error::last_os_error();
        match e.raw_os_error() {
            Some(libc::EINTR) => {}
            Some(libc::EPIPE) => return Ok(false),
            Some(libc::EAGAIN) => std::thread::sleep(std::time::Duration::from_millis(1)),
            _ => return Err(e),
        }
    }
    Ok(true)
}
