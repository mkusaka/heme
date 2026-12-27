//! Methods of `std.bytes.Bytes` by hand. The others are translated, in `bytes_more.rs` and `made/bytes.rs`. Each of these has a
//! reason. The factors are instructions of the translation against the function here, on macOS ARM64.
pub use crate::bytes_more::*;
use crate::*;

/// The text of the bytes. What is not UTF-8 becomes U+FFFD.
// By hand: takes over the block of the list without a copy, which needs `String::from_utf8`.
#[inline]
pub fn into_str_lossy(b: Bytes) -> Str {
    match crate::Str::from_utf8(b) {
        Ok(s) => s,
        Err(e) => {
            let b = e.into_bytes();
            let at = bytes::validate_utf8(&b).map_or_else(|e| e.at, |()| b.len() as u64);
            from_utf8_lossy_from(&b, at)
        }
    }
}

/// Appends after making room by the rule of `Bytes.reserve`.
#[inline(always)]
fn append(b: &mut Bytes, src: &[u8]) {
    if src.len() > b.capacity() - b.len() {
        bytes_reserve(b, src.len() as u64);
    }
    b.extend_from_slice(src);
}
#[inline]
fn overwrite(b: &mut Bytes, at: u64, src: &[u8]) {
    let at = at as usize;
    let end = at.checked_add(src.len()).expect("bounds_check");
    b[at..end].copy_from_slice(src);
}
// By hand: the translation, in two writes, takes 6.6 times the instructions.
#[inline]
pub fn put_u24_le(b: &mut Bytes, at: u64, v: u32) {
    overwrite(b, at, &v.to_le_bytes()[..3]);
}
// By hand: as `put_u24_le`.
#[inline]
pub fn put_u24_be(b: &mut Bytes, at: u64, v: u32) {
    overwrite(b, at, &v.to_be_bytes()[1..]);
}
/// Appends the UTF-8 form of a scalar and answers its length. What is no scalar becomes U+FFFD.
// By hand: the translation takes 1.6 times the instructions.
#[inline]
pub fn push_scalar(b: &mut Bytes, input: u32) -> u64 {
    if input < 0x80 {
        append(b, &[input as u8]);
        return 1;
    }
    let c = char::from_u32(input).unwrap_or(char::REPLACEMENT_CHARACTER);
    let mut buf = [0; 4];
    let s = c.encode_utf8(&mut buf).as_bytes();
    append(b, s);
    s.len() as u64
}
/// Appends `x` in hexadecimal digits, with zeroes in front up to `width`.
// By hand: the translation takes 1.3 times the instructions.
pub fn push_hex(b: &mut Bytes, x: u64, width: u64, case: Case) {
    let need = if x == 0 {
        1
    } else {
        u64::from(67 - x.leading_zeros()) / 4
    };
    let n = width.max(need);
    bytes_reserve(b, n);
    b.extend((0..n).rev().map(|i| {
        if i >= 16 {
            b'0'
        } else {
            enc::hex_digit_in(x >> (i * 4), case)
        }
    }));
}
/// Appends the bytes that the hexadecimal text `s` stands for. On an error nothing is appended.
// By hand: Blood leaves the digits before an error in the spare part, which is not part of a `Vec`.
pub fn push_hex_decoded(b: &mut Bytes, s: &str) -> Result<u64, Malformed> {
    let len = s.len() as u64;
    if len & 1 != 0 {
        return Err(Malformed { at: len });
    }
    let at = b.len();
    bytes_reserve(b, len / 2);
    for i in (0..s.len()).step_by(2) {
        let digit = |i: usize| {
            char::from(s.as_bytes()[i])
                .to_digit(16)
                .ok_or(Malformed { at: i as u64 })
        };
        match digit(i).and_then(|hi| Ok(hi << 4 | digit(i + 1)?)) {
            Ok(x) => b.push(x as u8),
            Err(e) => {
                b.truncate(at);
                return Err(e);
            }
        }
    }
    Ok(len / 2)
}

pub use crate::fd_read::{read_at, read_from_fd, read_from_fd_upto};

/// Reads once into all the room there is, at least `min_spare` bytes.
// By hand: the system call writes into the spare part, see `fd_read.rs`.
pub fn read_from_borrowed_fd(b: &mut Bytes, fd: BorrowedFd, min_spare: u64) -> Result<u64, Errno> {
    read_from_fd(b, fd, min_spare)
}
/// Reads once, and at most `max` bytes.
// By hand: as `read_from_borrowed_fd`.
pub fn read_from_borrowed_fd_upto(b: &mut Bytes, fd: BorrowedFd, max: u64) -> Result<u64, Errno> {
    read_from_fd_upto(b, fd, max)
}
