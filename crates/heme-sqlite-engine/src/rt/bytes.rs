//! Byte-slice helpers with `u64` offsets.

pub use super::decimal::{push_i64_text, push_u64_text};
pub use super::find::{common_prefix_len, find_byte};
use super::utf8::validate_utf8;
use super::{Malformed, NotFound};
use compact_str::CompactString;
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

pub use super::copy::{copy_bytes as copy_into, double_byte};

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
    // `std.bytes.cmp` of Blood.
    let i = common_prefix_len(a, b);
    if i == a.len() as u64 || i == b.len() as u64 {
        (a.len() as u64).cmp(&(b.len() as u64))
    } else {
        a[i as usize].cmp(&b[i as usize])
    }
}

/// Appends to a `Bytes` with the growth of Blood's: 64 bytes at first, then twice as much. A `Vec`
/// starts with just what the first piece needs, so that the second piece allocates again.
pub trait BytesExt {
    /// `Bytes.push_byte`.
    fn push_byte(&mut self, x: u8);
    /// `Bytes.push_bytes`.
    fn push_bytes(&mut self, xs: &[u8]);
    /// `Bytes.reserve`: an empty buffer takes what is asked for, but at least 64 bytes. Any other
    /// doubles until there is room.
    fn make_room(&mut self, spare: u64);
}

impl BytesExt for Vec<u8> {
    #[inline(always)]
    fn push_byte(&mut self, x: u8) {
        if self.len() == self.capacity() {
            self.make_room(1);
        }
        self.push(x);
    }
    #[inline(always)]
    fn push_bytes(&mut self, xs: &[u8]) {
        if xs.len() > self.capacity() - self.len() {
            self.make_room(xs.len() as u64);
        }
        self.extend_from_slice(xs);
    }
    #[inline]
    fn make_room(&mut self, spare: u64) {
        let want = self.len() + spare as usize;
        let cap = self.capacity();
        if want > cap {
            let mut next = if cap == 0 { want.max(64) } else { cap * 2 };
            while next < want {
                next *= 2;
            }
            self.reserve_exact(next - self.len());
        }
    }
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

/// `std.text.from_utf8_slice`, for spellings and labels.
#[inline]
pub fn str_from_utf8(b: &[u8]) -> Result<CompactString, Malformed> {
    validate_utf8(b)?;
    // SAFETY: `validate_utf8` has just accepted all of `b`. Its tests hold it against Rust's check.
    Ok(unsafe { CompactString::from_utf8_unchecked(b) })
}

/// `std.bytes.to_str`.
pub fn bytes_to_str(b: &[u8]) -> Result<String, Malformed> {
    validate_utf8(b)?;
    // SAFETY: as in `str_from_utf8`.
    Ok(unsafe { std::str::from_utf8_unchecked(b) }.to_owned())
}
