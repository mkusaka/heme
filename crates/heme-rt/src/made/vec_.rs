//! Translated from `std.vec_`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/vec/find.blood
/// Whether every item passes `pred`. Stops at the first that does not.
#[inline]
pub fn all<T>(v: &Vec<T>, mut pred: impl FnMut(&T) -> bool) -> bool {
    let s = &v[..v.len()];
    'find_1: {
        for i in 0..s.len() as u64 {
            if !pred(&s[i as usize]) {
                break 'find_1 false;
            }
        }
        true
    }
}

// std/vec/find.blood
#[inline]
pub fn any<T>(v: &Vec<T>, mut pred: impl FnMut(&T) -> bool) -> bool {
    let s = &v[..v.len()];
    'find_1: {
        for i in 0..s.len() as u64 {
            if pred(&s[i as usize]) {
                break 'find_1 true;
            }
        }
        false
    }
}

// std/vec.blood
/// Reserves once and appends clones of `more`'s items in order, leaving `more` intact.
pub fn append_cloned<T: Clone>(v: &mut Vec<T>, more: &Vec<T>) {
    let src = &more[..more.len()];
    if !src.is_empty() {
        buf_reserve(v, src.len() as u64);
        for i in 0u64..src.len() as u64 {
            v.push(src[i as usize].clone());
        }
    }
}

// std/vec/find.blood
/// How many items pass `pred`.
#[inline]
pub fn count<T>(v: &Vec<T>, mut pred: impl FnMut(&T) -> bool) -> u64 {
    let s = &v[..v.len()];
    let mut n: u64 = 0;
    for i in 0..s.len() as u64 {
        n = n.wrapping_add(if pred(&s[i as usize]) { 1 } else { 0 });
    }
    n
}

// std/vec.blood
pub fn dedup<T: PartialEq>(v: &mut Vec<T>) {
    let n: u64 = v.len() as u64;
    if n <= 1 {
        return;
    }
    let mut first: u64 = 1;
    {
        let r = &v[..n as usize];
        while first < n && !(r[first as usize] == r[first.wrapping_sub(1) as usize]) {
            first = first.wrapping_add(1);
        }
    }
    if first == n {
        return;
    }
    let s = &mut v[..n as usize];
    let kept: u64 = rt::dedup_compact::<T>(s, first, n);
    v.truncate(kept as usize);
}

// std/vec.blood
/// Removes the first `n` items (every item when `n` is past the end), unsharing once via
/// `buf.slice_mut` and shifting the rest down in place: a queue's `q.drop_front(1)`.
pub fn drop_front<T>(v: &mut Vec<T>, n: u64) {
    {
        let to = n.min(v.len() as u64);
        rt::vec_::drop_range(v, 0, to)
    }
}

// std/vec.blood
/// Swaps keep every slot initialized. Only the removed items reach the truncated tail.
pub(crate) fn drop_range<T>(v: &mut Vec<T>, from: u64, to: u64) {
    assert!(from <= to && to <= v.len() as u64);
    if from == to {
        return;
    }
    let count = to - from;
    let len = v.len() as u64;
    if to < len {
        let s = &mut v[..len as usize];
        for i in to..len {
            s.swap((i - count) as usize, i as usize);
        }
    }
    v.truncate((len - count) as usize);
}

// std/vec.blood
/// The index of the first item that passes `pred`, if any. Stops at the first match.
#[inline]
pub fn find_index<T>(v: &Vec<T>, mut pred: impl FnMut(&T) -> bool) -> Option<u64> {
    let s = &v[..v.len()];
    'find_1: {
        for i in 0u64..s.len() as u64 {
            if pred(&s[i as usize]) {
                break 'find_1 Some(i);
            }
        }
        None
    }
}

// std/vec.blood
/// Folds `v` from left to right starting from `init`, passing each item to `f` without copying.
#[inline]
pub fn fold<T, U>(v: &Vec<T>, init: U, mut f: impl FnMut(&U, &T) -> U) -> U {
    let mut acc: U = init;
    for x in v.iter() {
        acc = f(&acc, x);
    }
    acc
}

// std/vec.blood
/// Runs `f` on every item of `v` in order, borrowing each item without copying.
#[inline]
pub fn for_each<T>(v: &Vec<T>, mut f: impl FnMut(&T)) {
    for x in v.iter() {
        f(x);
    }
}

// std/bytes.blood
/// Grows `v`'s backing capacity to hold at least `want` total bytes using
/// [[std.bytes.Bytes.grow]]'s 64-byte empty floor and doubling policy, keeping `v.len()` intact.
/// Use [[std.Vec.reserve_u8]] to request additional spare bytes past `v.len()`.
pub fn grow_u8(v: &mut Vec<u8>, want: u64) {
    let used: u64 = v.len() as u64;
    let next_cap: u64 = rt::next_grow_cap(v.capacity() as u64, want);
    rt::vec_grow_u8_raw(v, used, next_cap);
    v.truncate(used as usize);
}

// std/vec.blood
/// The index of the first item equal to `x`, or `NotFound`.
#[inline]
pub fn index_of<T: PartialEq>(v: &Vec<T>, x: &T) -> Result<u64, NotFound> {
    let s = &v[..v.len()];
    let n: u64 = s.len() as u64;
    let blocks: u64 = n / 16;
    let found_base: u64 = {
        let mut blk: u64 = 0;
        loop {
            if blk >= blocks {
                break n;
            }
            let base: u64 = blk * 16;
            let chunk = &s[base as usize..(base + 16) as usize];
            let mut hit: u8 = 0;
            for k in 0u64..16 {
                hit = hit | (if chunk[k as usize] == *x { 1 } else { 0 });
            }
            if hit != 0 {
                break base;
            }
            {
                blk = blk + 1;
                continue;
            };
        }
    };
    let start: u64 = if found_base < n {
        found_base
    } else {
        blocks * 16
    };
    let end: u64 = if found_base < n { found_base + 16 } else { n };
    for i in start..end {
        if s[i as usize] == *x {
            return Ok(i);
        }
    }
    Err(NotFound {})
}

// std/vec.blood
/// Builds a new `Vec` by applying `f` to every item of `v` in order.
#[inline]
pub fn map<T, U>(v: &Vec<T>, mut f: impl FnMut(&T) -> U) -> Vec<U> {
    let mut out: Vec<U> = Vec::with_capacity(v.len());
    for x in v.iter() {
        out.push(f(x));
    }
    out
}

// std/bytes.blood
/// Appends `x` as hex digits in `case`, most significant first, zero-filled to at least
/// `width` (`width = 0` is the shortest spelling, `0` for zero; high digits never truncate),
/// straight into `v`'s spare tail with no temporary allocation.
pub fn push_hex(v: &mut Vec<u8>, x: u64, width: u64, case: Case) {
    let need: u64 = if x == 0 {
        1
    } else {
        (67 - x.leading_zeros() as u64) / 4
    };
    let n: u64 = if width > need { width } else { need };
    let (used, want): (u64, u64) = rt::grow_spare(v, n);
    {
        let dst = &mut v[used as usize..want as usize];
        for i in 0..n {
            let shift: u64 = (n - 1 - i) * 4;
            dst[i as usize] = if shift >= 64 {
                48
            } else {
                rt::enc::hex_digit_in(x >> shift, case)
            };
        }
    }
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends a signed decimal integer straight into `v`'s spare tail, including the most negative `i64`.
/// Stays free of raw header loads so it remains `const`/VM-evaluable.
#[inline]
pub fn push_i64(v: &mut Vec<u8>, x: i64) {
    if x >= 0 {
        rt::vec_::push_u64(v, x as u64);
        return;
    }
    let digits: u64 = rt::text::i64_len(x);
    let (used, want): (u64, u64) = rt::grow_spare(v, digits);
    {
        let dst = &mut v[used as usize..want as usize];
        let _ = rt::text::write_i64(dst, 0, x);
    }
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends the UTF-8 encoding of scalar `input` (`1` to `4` bytes) and returns how many bytes that
/// took. Invalid scalars append U+FFFD, matching `std.text.from_scalar`.
pub fn push_scalar(v: &mut Vec<u8>, input: u32) -> u64 {
    if input < 0x80 {
        v.push(input as u8);
        return 1;
    }
    if input < 0x800 {
        let (at, want): (u64, u64) = rt::grow_spare(v, 2);
        v[at as usize] = 0xC0 | (input >> 6u32) as u8;
        v[at.wrapping_add(1) as usize] = 0x80 | (input & 0x3F) as u8;
        v.truncate(want as usize);
        2
    } else if input > 0x10FFFF || (input >= 0xD800 && input <= 0xDFFF) {
        let (at, want): (u64, u64) = rt::grow_spare(v, 3);
        v[at as usize] = 0xEF;
        v[at.wrapping_add(1) as usize] = 0xBF;
        v[at.wrapping_add(2) as usize] = 0xBD;
        v.truncate(want as usize);
        3
    } else if input < 0x10000 {
        let (at, want): (u64, u64) = rt::grow_spare(v, 3);
        v[at as usize] = 0xE0 | (input >> 12u32) as u8;
        v[at.wrapping_add(1) as usize] = 0x80 | ((input >> 6u32) & 0x3F) as u8;
        v[at.wrapping_add(2) as usize] = 0x80 | (input & 0x3F) as u8;
        v.truncate(want as usize);
        3
    } else {
        let (at, want): (u64, u64) = rt::grow_spare(v, 4);
        v[at as usize] = 0xF0 | (input >> 18u32) as u8;
        v[at.wrapping_add(1) as usize] = 0x80 | ((input >> 12u32) & 0x3F) as u8;
        v[at.wrapping_add(2) as usize] = 0x80 | ((input >> 6u32) & 0x3F) as u8;
        v[at.wrapping_add(3) as usize] = 0x80 | (input & 0x3F) as u8;
        v.truncate(want as usize);
        4
    }
}

// std/bytes.blood
/// Appends the low 24 bits of `x` as three big-endian bytes, ignoring the high byte.
#[inline]
pub fn push_u24_be(v: &mut Vec<u8>, x: u32) {
    let (used, want): (u64, u64) = rt::grow_spare(v, 3);
    rt::store_u24_be(v, used, x);
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends the low 24 bits of `x` as three little-endian bytes, ignoring the high byte.
#[inline]
pub fn push_u24_le(v: &mut Vec<u8>, x: u32) {
    let (used, want): (u64, u64) = rt::grow_spare(v, 3);
    rt::store_u24_le(v, used, x);
    v.truncate(want as usize);
}

// std/bytes.blood
/// Appends an unsigned decimal integer straight into `v`'s spare tail with zero `Arena` or
/// temporary heap allocation. Stays free of raw header loads so it remains `const`/VM-evaluable.
#[inline]
pub fn push_u64(v: &mut Vec<u8>, x: u64) {
    if x < 10 {
        v.push(48u8.wrapping_add(x as u8));
        return;
    }
    let digits: u64 = rt::text::decimal_len(x);
    let (used, want): (u64, u64) = rt::grow_spare(v, digits);
    {
        let dst = &mut v[used as usize..want as usize];
        let _ = rt::text::write_decimal(dst, 0, x);
    }
    v.truncate(want as usize);
}

// std/bytes.blood
/// Overwrites `at..at + 3` with the low 24 bits of `x` in big-endian order, ignoring the high
/// byte. Traps `bounds_check` past `v.len()` before writing any byte.
#[inline]
pub fn put_u24_be(v: &mut Vec<u8>, at: u64, x: u32) {
    let cur: u64 = v.len() as u64;
    if at <= cur && 3 <= cur - at {
        rt::store_u24_be(v, at, x);
    } else {
        let _ = v[cur as usize];
    }
}

// std/bytes.blood
/// Overwrites `at..at + 3` with the low 24 bits of `x` in little-endian order, ignoring the high
/// byte. Traps `bounds_check` past `v.len()` before writing any byte.
#[inline]
pub fn put_u24_le(v: &mut Vec<u8>, at: u64, x: u32) {
    let cur: u64 = v.len() as u64;
    if at <= cur && 3 <= cur - at {
        rt::store_u24_le(v, at, x);
    } else {
        let _ = v[cur as usize];
    }
}

// std/vec.blood
/// Replaces item `i` with `x` in place and returns its previous value, in O(1) with zero copies
/// or allocation, or `NotFound` past the end (dropping `x`). Like [[std.mem.replace]], `T` must
/// be `std.Storable`; for `linear` elements (`?Discard`), call `std.mem.replace(mut v[i], move x)`
/// directly (traps `bounds_check` past the end so `x` is never discarded).
#[inline]
pub fn replace<T>(v: &mut Vec<T>, i: u64, x: T) -> Result<T, NotFound> {
    if i < v.len() as u64 {
        Ok(std::mem::replace(&mut v[i as usize], x))
    } else {
        Err(NotFound {})
    }
}

// std/vec.blood
pub fn reserve_u8(v: &mut Vec<u8>, spare: u64) {
    buf_reserve(v, spare);
}

// std/bytes.blood
/// Sets `v`'s length to `new_len`, truncating in place when `new_len <= v.len()` and filling
/// `v.len()..new_len` with `fill` when growing so spare capacity is never exposed uninitialized.
pub fn resize_u8(v: &mut Vec<u8>, new_len: u64, fill: u8) {
    let cur: u64 = v.len() as u64;
    if new_len <= cur {
        v.truncate(new_len as usize);
    } else {
        rt::grow_u8(v, cur, new_len);
        {
            let tail = &mut v[cur as usize..new_len as usize];
            {
                let n = tail.len() as u64;
                rt::fill_bytes_upto(tail, fill, n)
            };
        }
        v.truncate(new_len as usize);
    }
}

// std/vec.blood
/// Replaces item `i`, or `NotFound` past the end.
pub fn set<T>(v: &mut Vec<T>, i: u64, x: T) -> Result<(), NotFound> {
    if i < v.len() as u64 {
        v[i as usize] = x;
        Ok(())
    } else {
        Err(NotFound {})
    }
}

// std/vec.blood
/// Moves out item `i` and leaves `std.Default.default()` in its place, or `NotFound` past the end
/// without constructing a default. Matches [[std.mem.take]] (`std.Default + std.Storable + ?Discard`),
/// so linear slots with a default (such as `Option<T>`) work too.
#[inline]
pub fn take<T: Default>(v: &mut Vec<T>, i: u64) -> Result<T, NotFound> {
    if i < v.len() as u64 {
        Ok(std::mem::take(&mut v[i as usize]))
    } else {
        Err(NotFound {})
    }
}

// std/bytes.blood
/// [[std.bytes.to_str_ascii]] over `v`'s bytes.
#[inline]
pub fn to_str_ascii(v: &Vec<u8>) -> Result<Str, Malformed> {
    rt::bytes::to_str_ascii(v)
}

// std/bytes.blood
/// Validates `from..to` (`from <= to <= v.len()`) as UTF-8 and copies them into an owned `str`,
/// trapping `bounds_check` past `v.len()` and failing with `Malformed { at }` on invalid UTF-8.
#[inline]
pub fn to_str_range(v: &Vec<u8>, from: u64, to: u64) -> Result<Str, Malformed> {
    bytes_to_str(&v[from as usize..to as usize])
}

// std/vec.blood
/// The index of an item equal to `x` in `v`, which is sorted, or `NotFound`: `[0, 10, 20]`
/// finds `20` at 2 and fails on `5`.
#[cfg(test)]
pub fn binary_search<T: Ord>(v: &Vec<T>, x: &T) -> Result<u64, NotFound> {
    let s = &v[..v.len()];
    let mut len: u64 = s.len() as u64;
    if len == 0 {
        return Err(NotFound {});
    }
    let mut lo: u64 = 0;
    while len > 1 {
        let half: u64 = len >> 1;
        let mid: u64 = lo.wrapping_add(half);
        if !matches!(s[mid as usize].cmp(x), Ordering::Greater) {
            lo = mid;
        }
        len = len.wrapping_sub(half);
    }
    if matches!(s[lo as usize].cmp(x), Ordering::Equal) {
        Ok(lo)
    } else {
        Err(NotFound {})
    }
}

// std/vec.blood
/// Removes item `i` and returns it, shifting the tail down in place, or `None` past the end.
/// Non-failing counterpart to [[std.Vec.remove]].
#[cfg(test)]
pub fn try_remove<T>(v: &mut Vec<T>, i: u64) -> Option<T> {
    let n: u64 = v.len() as u64;
    if i >= n {
        None
    } else {
        Some(rt::remove_in_bounds::<T>(v, i, n))
    }
}
