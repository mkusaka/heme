//! Byte-slice helpers with `u64` offsets.

pub use crate::bytes_;
pub use crate::made::bytes::*;

/// `std.bytes.Bytes.push_str_range`: appends `s[from..from + count]`. Without a count, `from` is not checked.
#[inline(always)]
pub fn push_str_range(b: &mut Vec<u8>, s: &str, from: u64, count: u64) {
    if count > 0 {
        b.extend_from_slice(&s.as_bytes()[from as usize..][..count as usize]);
    }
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

/// `std.slice.copy_bytes`: copies as many bytes as both have room for, answering how many.
#[inline]
pub fn copy_into(dst: &mut [u8], src: &[u8]) -> u64 {
    let n = dst.len().min(src.len());
    dst[..n].copy_from_slice(&src[..n]);
    n as u64
}

/// Remove item `i`, shifting the rest down.
pub fn remove_at<T>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    if i < v.len() as u64 {
        Ok(v.remove(i as usize))
    } else {
        Err(NotFound {})
    }
}

/// Remove item `i` by moving the last one into its place.
pub fn swap_remove_at<T>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    if i < v.len() as u64 {
        Ok(v.swap_remove(i as usize))
    } else {
        Err(NotFound {})
    }
}

/// Insert `x` before item `i`; `i` may be the length.
pub fn insert_at<T>(v: &mut Vec<T>, i: u64, x: T) -> Result<(), NotFound> {
    if i > v.len() as u64 {
        return Err(NotFound {});
    }
    v.insert(i as usize, x);
    Ok(())
}

/// Replace item `i`.
pub fn set_at<T>(v: &mut [T], i: u64, x: T) -> Result<(), NotFound> {
    *v.get_mut(i as usize).ok_or(NotFound {})? = x;
    Ok(())
}

/// Move `n` items from `src` to `dst` inside one buffer; the ranges may overlap.
#[inline]
pub fn copy_within<T: Copy>(b: &mut [T], dst: u64, src: u64, n: u64) {
    let len = b.len() as u64;
    assert!(dst <= len && n <= len - dst && src <= len && n <= len - src);
    b.copy_within(src as usize..(src + n) as usize, dst as usize);
}

/// The text of `b`, or the place of the first byte that is not UTF-8.
///
/// `validate_utf8` alone decides what becomes text, here and in `bytes_into_str` and `raw_str_view`. The tests
/// `validate_utf8_is_std_*` in `tests/utf8.rs` hold it against `std`.
pub fn bytes_to_str(b: &[u8]) -> Result<crate::Str, Malformed> {
    validate_utf8(b)?;
    // SAFETY: `validate_utf8` in the line above has accepted all of `b`.
    Ok(crate::Str::from(unsafe {
        crate::raw_str_view_unchecked(b)
    }))
}
/// [`bytes_to_str`] without a copy.
pub fn bytes_into_str(b: Vec<u8>) -> Result<crate::Str, Malformed> {
    validate_utf8(&b)?;
    let len = b.len() as u64;
    // SAFETY: `validate_utf8` above has accepted all of `b`.
    Ok(unsafe { crate::text_into_str_unchecked(b, len) })
}
/// `Bytes.push_byte`, with the growth of [`bytes_reserve`].
#[inline(always)]
pub fn push_byte(b: &mut Vec<u8>, x: u8) {
    if b.len() == b.capacity() {
        bytes_reserve(b, 1);
    }
    b.push(x);
}
/// `Bytes.push_bytes`, with the growth of [`bytes_reserve`].
#[inline(always)]
pub fn push_bytes(b: &mut Vec<u8>, xs: &[u8]) {
    if xs.len() > b.capacity() - b.len() {
        bytes_reserve(b, xs.len() as u64);
    }
    b.extend_from_slice(xs);
}

/// `Bytes.reserve`: an empty buffer takes what is asked for, but at least 64 bytes. Any other
/// doubles until there is room.
#[inline]
pub fn bytes_reserve(b: &mut Vec<u8>, spare: u64) {
    let want = b.len() + spare as usize;
    let cap = b.capacity();
    if want > cap {
        let mut next = if cap == 0 { want.max(64) } else { cap * 2 };
        while next < want {
            next *= 2;
        }
        crate::map::regrow(b, next);
    }
}

/// `buf.copy_from_slice`: writes `src[from..from + n]` at `at`. It may go past the length, up to the
/// capacity, and then the length grows.
#[inline(always)]
pub fn buf_copy<T: Copy>(b: &mut Vec<T>, at: u64, src: &[T], from: u64, n: u64) {
    let (at, end) = (at as usize, (at + n) as usize);
    let src = &src[from as usize..(from + n) as usize];
    if end <= b.len() {
        b[at..end].copy_from_slice(src);
        return;
    }
    assert!(
        end <= b.capacity(),
        "index out of bounds: the copy runs past the buffer"
    );
    let old = src.len().min(b.len() - at);
    b[at..at + old].copy_from_slice(&src[..old]);
    b.extend_from_slice(&src[old..]);
}

/// `buf.copy_within`: moves `n` items from `from` to `at`. As with `buf_copy`, the length grows up to
/// the capacity.
#[inline]
pub fn buf_copy_within<T: Copy>(b: &mut Vec<T>, at: u64, from: u64, n: u64) {
    let (at, from, n) = (at as usize, from as usize, n as usize);
    let len = b.len();
    assert!(
        at + n <= b.capacity() && at <= len,
        "index out of bounds: the copy runs past the buffer"
    );
    if at + n > len {
        // What lies behind the length is overwritten below.
        b.extend_from_within(from..from + (at + n - len));
    }
    b.copy_within(from..from + n, at);
}

/// `buf_class_usable`: how many bytes a block for `bytes` has room for. Blood's allocator has blocks for
/// 24, 56, 64, 96, 128, 192 .. 4096 bytes, and larger ones of any size.
fn class_usable(bytes: usize) -> usize {
    match bytes {
        0..=24 => 24,
        25..=56 => 56,
        57..=64 => 64,
        65..=4096 => {
            let whole = bytes.next_power_of_two();
            let between = whole / 4 * 3;
            if bytes <= between { between } else { whole }
        }
        _ => bytes,
    }
}

/// `.clone()` of a list (`buf_copy_val_aligned`): the copy may use all of its block, so that a few
/// more items do not move it.
pub fn clone_vec<T: Clone>(v: &[T]) -> Vec<T> {
    let size = size_of::<T>();
    if v.is_empty() || size == 0 {
        return v.to_vec();
    }
    let room = v
        .len()
        .checked_mul(size)
        .map_or(v.len(), |n| class_usable(n) / size);
    let mut copy = Vec::with_capacity(room);
    copy.extend_from_slice(v);
    copy
}

/// The `N` items from `at` on, with one check for all of them: see `window.py` of the converter. Vector loads inside of it
/// need none.
#[inline(always)]
#[track_caller]
pub fn window<T, const N: usize>(s: &[T], at: u64) -> &[T; N] {
    match s.get(at as usize..).and_then(|rest| rest.first_chunk()) {
        Some(part) => part,
        None => outside(at, N, s.len()),
    }
}

/// `d` from `a` on and from `b` on, both as long as the shorter, for a loop that reads at two starts in each round.
/// Never stops: a start past the end gives an empty slice.
#[inline(always)]
pub fn starts(d: &[u8], a: u64, b: u64) -> (&[u8], &[u8]) {
    let (x, y) = (&d[d.len().min(a as usize)..], &d[d.len().min(b as usize)..]);
    let n = x.len().min(y.len());
    (&x[..n], &y[..n])
}

/// The `N` bytes of `d` at `at + start`, for a round of such a loop. `from` is what `starts` gave for `start`; what is not
/// in there is taken where the source says.
#[inline(always)]
#[track_caller]
pub fn round<'a, const N: usize>(from: &'a [u8], at: u64, d: &'a [u8], start: u64) -> &'a [u8; N] {
    match from.get(at as usize..).and_then(|x| x.first_chunk()) {
        Some(x) => x,
        None => rare(d, at.wrapping_add(start)),
    }
}

#[cold]
#[inline(never)]
#[track_caller]
fn rare<const N: usize>(d: &[u8], at: u64) -> &[u8; N] {
    window(d, at)
}

#[cold]
#[inline(never)]
#[track_caller]
fn outside(at: u64, want: usize, len: usize) -> ! {
    panic!("range {at}..+{want} out of bounds for a slice of length {len}")
}

/// `std.slice.eq` for bytes: whether `a` and `b` hold the same.
#[inline(always)]
pub fn eq_bytes(a: &[u8], b: &[u8]) -> bool {
    match a.len() {
        n if n != b.len() => false,
        0 => true,
        1 => a[0] == b[0],
        _ => slice_eq_nonempty(a, b),
    }
}

/// The body behind the short cases, for items of one byte. The loops over single items in Blood are vectors when they run.
fn slice_eq_nonempty(a: &[u8], b: &[u8]) -> bool {
    use crate::{U8x16, U8x32};
    let n = a.len();
    if n != b.len() {
        return false;
    }
    let mut i = 0;
    while n - i >= 128 {
        let (x, y): (&[u8; 128], &[u8; 128]) = (window(a, i as u64), window(b, i as u64));
        let same = |at| U8x32::load(x, at).eq(U8x32::load(y, at));
        if !((same(0) & same(32)) & (same(64) & same(96))).all() {
            return false;
        }
        i += 128;
    }
    while n - i >= 32 {
        if !U8x32::load(a, i).eq(U8x32::load(b, i)).all() {
            return false;
        }
        i += 32;
    }
    if n - i >= 16 {
        if !U8x16::load(a, i).eq(U8x16::load(b, i)).all() {
            return false;
        }
        i += 16;
    }
    if n - i >= 8 {
        if a[i..].first_chunk::<8>() != b[i..].first_chunk() {
            return false;
        }
        i += 8;
    }
    if n - i >= 4 {
        if a[i..].first_chunk::<4>() != b[i..].first_chunk() {
            return false;
        }
        i += 4;
    }
    (i..n).all(|j| a[j] == b[j])
}

/// sums below it cannot overflow and loops up to it need fewer checks.
#[inline(always)]
pub fn len<T>(s: &[T]) -> u64 {
    let n = s.len();
    // SAFETY: no slice is larger than `isize::MAX` bytes, and this only looks at items that take room.
    unsafe { std::hint::assert_unchecked(size_of::<T>() == 0 || n <= isize::MAX as usize) };
    n as u64
}

#[cfg(test)]
mod clone_tests {
    use super::clone_vec;

    /// Lengths and capacities as a program built with Blood reports them.
    #[test]
    fn a_copy_has_the_room_of_its_block() {
        let words = [
            (1, 3),
            (2, 3),
            (3, 3),
            (4, 7),
            (7, 7),
            (8, 8),
            (9, 12),
            (12, 12),
            (13, 16),
        ];
        let more = [(33, 48), (100, 128), (512, 512), (513, 513), (700, 700)];
        for (len, room) in words.into_iter().chain(more) {
            assert_eq!(clone_vec(&vec![7u64; len]).capacity(), room, "{len} words");
        }
        let bytes = [
            (1, 24),
            (24, 24),
            (25, 56),
            (57, 64),
            (65, 96),
            (97, 128),
            (129, 192),
        ];
        for (len, room) in bytes
            .into_iter()
            .chain([(400, 512), (4096, 4096), (4097, 4097)])
        {
            assert_eq!(clone_vec(&vec![7u8; len]).capacity(), room, "{len} bytes");
        }
        assert_eq!(clone_vec(&Vec::<u8>::with_capacity(9)).capacity(), 0);
    }
}
