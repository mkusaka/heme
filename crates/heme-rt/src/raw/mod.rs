//! The C library, as Blood's `extern service`s declare it.
//!
//! This is the only part of `std.sys` that is written by hand. A function has the name, the
//! arguments and the answer of its declaration. One that `fails std.os.Errno` answers `Err` for
//! -1. A text with a NUL is `EINVAL`, as in Blood. A function that a system lacks answers
//! `ENOSYS` there, so that both branches of a `cfg!` compile.
//!
//! Some functions take an address as a number, because Blood does. They are only for the
//! translated code of std, which takes such an address from a live value right before the call.
pub mod os;
pub mod rt;
pub mod sys;
pub mod test;

use crate::Errno;
use std::ffi::{CStr, CString, c_char};

pub(crate) fn last_errno() -> Errno {
    let e = std::io::Error::last_os_error();
    Errno {
        code: e.raw_os_error().unwrap_or(libc::EIO),
    }
}

/// The answer of a call that says -1 when `errno` has the reason.
fn done(got: i32) -> Result<i32, Errno> {
    if got == -1 {
        Err(last_errno())
    } else {
        Ok(got)
    }
}
fn done_long(got: isize) -> Result<i64, Errno> {
    if got == -1 {
        Err(last_errno())
    } else {
        Ok(got as i64)
    }
}

/// Calls `f` with `text` as a C string. A short one stays on the stack.
pub(crate) fn with_c_string<R>(
    text: &[u8],
    f: impl FnOnce(*const c_char) -> Result<R, Errno>,
) -> Result<R, Errno> {
    const STACK: usize = 256;
    let invalid = Errno { code: libc::EINVAL };
    if text.len() < STACK {
        let mut buf = [0u8; STACK];
        buf[..text.len()].copy_from_slice(text);
        let Ok(c) = CStr::from_bytes_with_nul(&buf[..=text.len()]) else {
            return Err(invalid);
        };
        return f(c.as_ptr());
    }
    match CString::new(text) {
        Ok(c) => f(c.as_ptr()),
        Err(_) => Err(invalid),
    }
}

/// `ENOSYS`, for what this system does not have.
#[allow(dead_code, reason = "each system lacks other functions")]
fn missing<T>() -> Result<T, Errno> {
    Err(Errno { code: libc::ENOSYS })
}

/// Lets the system write a `stat` over Blood's, which is the same memory as 18 words.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) fn stat_words(
    st: &mut crate::CStat,
    call: impl FnOnce(*mut libc::stat) -> i32,
) -> Result<i32, Errno> {
    const { assert!(size_of::<libc::stat>() <= size_of::<crate::CStat>()) };
    const { assert!(align_of::<libc::stat>() <= align_of::<crate::CStat>()) };
    done(call(std::ptr::from_mut(st).cast()))
}

/// The same for another system: Blood reads the words of macOS there, so the fields go to the places
/// that they have in its `struct stat`.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) fn stat_words(
    st: &mut crate::CStat,
    call: impl FnOnce(*mut libc::stat) -> i32,
) -> Result<i32, Errno> {
    let mut got = std::mem::MaybeUninit::<libc::stat>::zeroed();
    let code = done(call(got.as_mut_ptr()))?;
    // SAFETY: the call has filled it, and zeros are a valid `struct stat` as well.
    let s = unsafe { got.assume_init() };
    let pair = |low: u32, high: u32| (u64::from(high) << 32 | u64::from(low)) as i64;
    let kind = (s.st_mode as u32 & 0xffff) | (s.st_nlink as u32) << 16;
    let (changed, changed_ns) = (s.st_ctime as i64, s.st_ctime_nsec as i64);
    st.words = [
        pair(s.st_dev as u32, kind),
        s.st_ino as i64,
        pair(s.st_uid, s.st_gid),
        pair(s.st_rdev as u32, 0),
        s.st_atime as i64,
        s.st_atime_nsec as i64,
        s.st_mtime as i64,
        s.st_mtime_nsec as i64,
        changed,
        changed_ns,
        changed,
        changed_ns,
        s.st_size as i64,
        s.st_blocks as i64,
        pair(s.st_blksize as u32, 0),
        0,
        0,
        0,
    ];
    Ok(code)
}
