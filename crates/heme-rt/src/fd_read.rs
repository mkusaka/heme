//! Reads from a descriptor to the unfilled end of a `Bytes`: `std.bytes.Bytes.read_from_fd`, `read_from_fd_upto`,
//! `read_at`. Written by hand, because a Rust vector does not lend memory that is not filled yet.
use crate::os::{IO_MAX, io_end};
use crate::raw::last_errno;
use crate::sys::MAX_FILE_LEN;
use crate::{Bytes, Errno, Fd, bytes_reserve as reserve};

/// Repeats a call that a signal interrupted.
fn retry(call: impl Fn() -> i64) -> Result<u64, Errno> {
    loop {
        let got = call();
        if let Ok(got) = u64::try_from(got) {
            return Ok(got);
        }
        let e = last_errno();
        if e.code != libc::EINTR {
            return Err(e);
        }
    }
}

/// Appends what `read(address, length)` puts into the first `n` free bytes of `b`.
fn fill(
    b: &mut Bytes,
    n: u64,
    read: impl Fn(*mut libc::c_void, usize) -> i64,
) -> Result<u64, Errno> {
    let room = &mut b.spare_capacity_mut()[..n as usize];
    let (at, len) = (room.as_mut_ptr().cast(), room.len());
    let got = retry(|| read(at, len))?;
    assert!(got <= n, "the system answered more than it was asked for");
    // SAFETY: the system wrote the `got` bytes behind the old end, and `got` is within `room`.
    unsafe { b.set_len(b.len() + got as usize) };
    Ok(got)
}

fn read_spare(fd: Fd, b: &mut Bytes, n: u64) -> Result<u64, Errno> {
    // SAFETY: `fill` passes memory of `b` that is writable for `len` bytes.
    fill(b, n, |at, len| unsafe { libc::read(fd.raw, at, len) }
        as i64)
}

/// Reads once into all the room there is, at least `min_spare` bytes.
pub fn read_from_fd(b: &mut Bytes, fd: Fd, min_spare: u64) -> Result<u64, Errno> {
    reserve(b, min_spare.max(1));
    let spare = (b.capacity() - b.len()) as u64;
    read_spare(fd, b, io_end(0, spare))
}

/// Reads once, and at most `max` bytes.
pub fn read_from_fd_upto(b: &mut Bytes, fd: Fd, max: u64) -> Result<u64, Errno> {
    if max == 0 {
        return Ok(0);
    }
    let n = io_end(0, max);
    reserve(b, n);
    read_spare(fd, b, n)
}

const READ_AT_INIT_CHUNK: u64 = 65_536;

/// Appends up to `len` bytes from offset `at`; fewer only at the end of the file. What was read
/// before a failure stays in `b`.
pub fn read_at(b: &mut Bytes, raw: i32, at: u64, len: u64) -> Result<u64, Errno> {
    let Some(left) = MAX_FILE_LEN.checked_sub(at) else {
        return Err(Errno { code: libc::EINVAL });
    };
    let len = len.min(left);
    let (mut total, mut chunk) = (0, len.min(READ_AT_INIT_CHUNK));
    while total < len {
        let rem = len - total;
        let (want, spare) = (rem.min(chunk), (b.capacity() - b.len()) as u64);
        if spare < want && (spare == 0 || spare < chunk / 2) {
            reserve(b, want);
        }
        let step = io_end(0, rem.min((b.capacity() - b.len()) as u64));
        let from = (at + total) as i64;
        // SAFETY: `fill` passes memory of `b` that is writable for `len` bytes.
        let got = fill(
            b,
            step,
            |to, len| unsafe { libc::pread(raw, to, len, from) } as i64,
        )?;
        if got == 0 {
            break;
        }
        total += got;
        if got == step && chunk < IO_MAX {
            chunk = (chunk * 2).min(IO_MAX);
        }
    }
    Ok(total)
}
