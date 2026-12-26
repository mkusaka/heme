//! Byte-slice helpers with `u64` offsets.

use super::simd::search;
use super::{Malformed, NotFound};
use std::cmp::Ordering;

/// A byte range inside a buffer (`std.bytes.Span`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub off: u32,
    pub len: u32,
}

#[inline]
pub fn view_span(b: &[u8], s: Span) -> &[u8] {
    &b[s.off as usize..][..s.len as usize]
}

macro_rules! words {
    ($($t:ty, $n:literal, $load_be:ident, $load_le:ident, $store_be:ident, $store_le:ident;)*) => {$(
        #[inline(always)]
        pub fn $load_be(b: &[u8], at: u64) -> $t {
            <$t>::from_be_bytes(*b[at as usize..].first_chunk::<$n>().expect("load past the end"))
        }
        #[inline(always)]
        pub fn $load_le(b: &[u8], at: u64) -> $t {
            <$t>::from_le_bytes(*b[at as usize..].first_chunk::<$n>().expect("load past the end"))
        }
        #[inline(always)]
        pub fn $store_be(b: &mut [u8], at: u64, v: $t) {
            *b[at as usize..].first_chunk_mut::<$n>().expect("store past the end") = v.to_be_bytes();
        }
        #[inline(always)]
        pub fn $store_le(b: &mut [u8], at: u64, v: $t) {
            *b[at as usize..].first_chunk_mut::<$n>().expect("store past the end") = v.to_le_bytes();
        }
    )*};
}
words! {
    u16, 2, load_u16_be, load_u16_le, store_u16_be, store_u16_le;
    u32, 4, load_u32_be, load_u32_le, store_u32_be, store_u32_le;
    u64, 8, load_u64_be, load_u64_le, store_u64_be, store_u64_le;
}

/// Copy `src[from..from + n]` over `dst[at..]`.
#[inline]
pub fn copy_bytes(dst: &mut [u8], at: u64, src: &[u8], from: u64, n: u64) {
    dst[at as usize..][..n as usize].copy_from_slice(&src[from as usize..][..n as usize]);
}

/// Copy `src` over the front of `dst`, answering its length.
#[inline]
pub fn copy_into(dst: &mut [u8], src: &[u8]) -> u64 {
    dst[..src.len()].copy_from_slice(src);
    src.len() as u64
}

/// Remove item `i`, shifting the rest down.
pub fn remove_at<T>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    if i < v.len() as u64 {
        Ok(v.remove(i as usize))
    } else {
        Err(NotFound)
    }
}

/// Remove item `i` by moving the last one into its place.
pub fn swap_remove_at<T>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    if i < v.len() as u64 {
        Ok(v.swap_remove(i as usize))
    } else {
        Err(NotFound)
    }
}

/// Insert `x` before item `i`; `i` may be the length.
pub fn insert_at<T>(v: &mut Vec<T>, i: u64, x: T) -> Result<(), NotFound> {
    if i > v.len() as u64 {
        return Err(NotFound);
    }
    v.insert(i as usize, x);
    Ok(())
}

/// Replace item `i`.
pub fn set_at<T>(v: &mut [T], i: u64, x: T) -> Result<(), NotFound> {
    *v.get_mut(i as usize).ok_or(NotFound)? = x;
    Ok(())
}

/// Move `n` items from `src` to `dst` inside one buffer; the ranges may overlap.
#[inline]
pub fn copy_within<T: Copy>(b: &mut [T], dst: u64, src: u64, n: u64) {
    b.copy_within(src as usize..(src + n) as usize, dst as usize);
}

#[inline]
pub fn cmp_bytes(a: &[u8], b: &[u8]) -> Ordering {
    a.cmp(b)
}

/// Append `src`, growing the way Blood's buffers grow.
///
/// The engine charges a spool's capacity against its memory budget, so where a
/// statement hits the limit depends on this growth: at least 64 bytes at
/// first, then doubling whatever block the allocator's size class gave.
pub fn push_counted(b: &mut Vec<u8>, src: &[u8]) {
    const CLASSES: [usize; 15] = [
        24, 56, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096,
    ];
    let want = b.len() + src.len();
    let cap = b.capacity();
    if want > cap {
        let next = if cap == 0 {
            want.max(64)
        } else {
            let mut next = cap * 2;
            while next < want {
                next *= 2;
            }
            let block = CLASSES.into_iter().find(|&c| c >= cap).unwrap_or(cap);
            if next <= block {
                next
            } else {
                next.max(block * 2)
            }
        };
        b.reserve_exact(next - b.len());
    }
    b.extend_from_slice(src);
}

/// The first `needle` in `b[from..to]`, or `to`.
#[inline]
pub fn find_byte(b: &[u8], from: u64, to: u64, needle: u8) -> u64 {
    search!(b, from, to, v => v.eq(needle), c => c == needle)
}

/// How many leading bytes `a` and `b` share.
#[inline]
pub fn common_prefix_len(a: &[u8], b: &[u8]) -> u64 {
    let n = a.len().min(b.len());
    let mut i = 0;
    while i + 8 <= n {
        let x = load_u64_le(a, i as u64) ^ load_u64_le(b, i as u64);
        if x != 0 {
            return i as u64 + u64::from(x.trailing_zeros() >> 3);
        }
        i += 8;
    }
    while i < n && a[i] == b[i] {
        i += 1;
    }
    i as u64
}

pub fn bytes_to_str(b: &[u8]) -> Result<String, Malformed> {
    std::str::from_utf8(b)
        .map(str::to_string)
        .map_err(|_| Malformed)
}

/// Append `x` in decimal.
pub fn push_u64_text(b: &mut Vec<u8>, x: u64) {
    if b.capacity() == 0 {
        // A small vector grows in steps of 8, 16 and 32 bytes, and most numbers go into new ones.
        b.reserve(32);
    }
    let mut buf = [0u8; 20];
    let mut at = buf.len();
    let mut x = x;
    loop {
        at -= 1;
        buf[at] = b'0' + (x % 10) as u8;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    b.extend_from_slice(&buf[at..]);
}

/// Append `x` in decimal.
pub fn push_i64_text(b: &mut Vec<u8>, x: i64) {
    if x < 0 {
        b.push(b'-');
    }
    push_u64_text(b, x.unsigned_abs());
}
