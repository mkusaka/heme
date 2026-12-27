//! Methods of `std.bytes.Bytes`. By hand: Blood's bodies write into the spare part of a buffer and
//! then raise the length. A `Vec` does the same through its own appending methods. Growth follows
//! [`bytes_reserve`], and texts that Blood writes in the spare part are made on the stack first.
use crate::*;

/// Wipes the whole block and empties it. The writes are volatile, so they are not left out.
pub fn zeroize(b: &mut Bytes) {
    truncate_zeroize(b, 0);
    let cap = b.capacity();
    b.resize(cap, 0);
    truncate_zeroize(b, 0);
}
/// Wipes everything from `len` on and removes it.
pub fn truncate_zeroize(b: &mut Bytes, len: u64) {
    if let Some(tail) = b.get_mut(len as usize..) {
        for x in &mut *tail {
            // SAFETY: the pointer comes from a reference to a byte of this buffer.
            unsafe { std::ptr::write_volatile(x, 0) };
        }
        b.truncate(len as usize);
    }
}
/// The text of the bytes. What is not UTF-8 becomes U+FFFD.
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
#[inline]
pub fn to_str_range(b: &Bytes, from: u64, to: u64) -> Result<Str, Malformed> {
    bytes_to_str(&b[from as usize..to as usize])
}
#[inline]
pub fn to_str_ascii(b: &Bytes) -> Result<Str, Malformed> {
    bytes::to_str_ascii(b)
}

macro_rules! words {
    ($($t:ty: $push_le:ident $push_be:ident $put_le:ident $put_be:ident;)*) => {$(
        #[inline(always)]
        pub fn $push_le(b: &mut Bytes, v: $t) {
            append(b, &v.to_le_bytes());
        }
        #[inline(always)]
        pub fn $push_be(b: &mut Bytes, v: $t) {
            append(b, &v.to_be_bytes());
        }
        #[inline]
        pub fn $put_le(b: &mut Bytes, at: u64, v: $t) {
            overwrite(b, at, &v.to_le_bytes());
        }
        #[inline]
        pub fn $put_be(b: &mut Bytes, at: u64, v: $t) {
            overwrite(b, at, &v.to_be_bytes());
        }
    )*};
}
words! {
    u16: push_u16_le push_u16_be put_u16_le put_u16_be;
    u32: push_u32_le push_u32_be put_u32_le put_u32_be;
    u64: push_u64_le push_u64_be put_u64_le put_u64_be;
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
/// The low 24 bits, lowest byte first.
#[inline(always)]
pub fn push_u24_le(b: &mut Bytes, v: u32) {
    append(b, &v.to_le_bytes()[..3]);
}
/// The low 24 bits, highest byte first.
#[inline(always)]
pub fn push_u24_be(b: &mut Bytes, v: u32) {
    append(b, &v.to_be_bytes()[1..]);
}
#[inline]
pub fn put_u24_le(b: &mut Bytes, at: u64, v: u32) {
    overwrite(b, at, &v.to_le_bytes()[..3]);
}
#[inline]
pub fn put_u24_be(b: &mut Bytes, at: u64, v: u32) {
    overwrite(b, at, &v.to_be_bytes()[1..]);
}
#[inline]
pub fn push_u64(b: &mut Bytes, x: u64) {
    if x < 10 {
        append(b, &[b'0' + x as u8]);
        return;
    }
    let mut digits = [0; 20];
    let end = text::write_decimal(&mut digits, 0, x);
    append(b, &digits[..end as usize]);
}
#[inline]
pub fn push_i64(b: &mut Bytes, x: i64) {
    let mut digits = [0; 21];
    let end = text::write_i64(&mut digits, 0, x);
    append(b, &digits[..end as usize]);
}
/// Appends the UTF-8 form of a scalar and answers its length. What is no scalar becomes U+FFFD.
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
