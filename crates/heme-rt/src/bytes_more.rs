//! Translated from `std/bytes.blood`: methods of `Bytes` that write into the spare part of the buffer.
#![allow(clippy::style, clippy::complexity, clippy::perf)]
use crate::block::*;
use crate::*;

/// Wipes the full backing block via volatile memset and resets `len` to `0`, keeping `cap`.
/// A buffer adopted by [[std.bytes.Bytes.from_vec]] can own a block larger than `cap` (a `Vec`
/// shortened by `truncate`, `pop` or `clear`), so its spare tail is wiped too.
pub fn zeroize(b: &mut Bytes) {
    block_wipe(b);
    block_set_len(b, 0);
}

/// Wipes `len..b.len()` via volatile memset and truncates `b` to `len`.
pub fn truncate_zeroize(b: &mut Bytes, len: u64) {
    if len < b.len() as u64 {
        let mut s = {
            let to = b.len() as u64;
            block_lend(b, len, to)
        };
        crate::volatile_zero(&mut s);
        block_set_len(b, len);
    }
}

fn next_grow_cap(cur: u64, want: u64) -> u64 {
    let first: u64 = if cur == 0 {
        if want > 64 { want } else { 64 }
    } else if cur > 9223372036854775807 {
        want
    } else {
        cur * 2
    };
    {
        let mut c: u64 = first;
        loop {
            if c >= want {
                break c;
            } else if c > 9223372036854775807 {
                break want;
            } else {
                {
                    c = c * 2;
                    continue;
                };
            }
        }
    }
}

/// Validates `from..to` (`from <= to <= len`) as UTF-8 and copies them into an owned `str`,
/// trapping `bounds_check` past `len` and failing with `Malformed { at }` on invalid UTF-8.
#[inline]
pub fn to_str_range(b: &Bytes, from: u64, to: u64) -> Result<Str, Malformed> {
    crate::bytes_to_str(&b[from as usize..to as usize])
}

/// [[std.bytes.to_str_ascii]] over the filled bytes `0..len`, ignoring any spare tail.
#[inline]
pub fn to_str_ascii(b: &Bytes) -> Result<Str, Malformed> {
    bytes::to_str_ascii(b)
}

/// Cold capacity growth helper shared by fixed-width and bulk append methods on
/// [[std.bytes.Bytes]]. Preserves the first `at` bytes via `grow_u8` and mirrors
/// [[std.bytes.Bytes.reserve]] through `next_grow_cap`. Precondition: `at <= block_len(data)`.
/// Takes and returns `data` by value so `&b` never escapes into the out-of-line call
/// (matching `push_byte_slow`). Uses default `@overflow(trap)` so `at + spare` traps
/// `integer_overflow` on wrap. Callers keep their own `@cold` `push_*_slow` wrapper so the
/// fast path does not merge before the store.
#[cold]
fn bytes_reserve_slow(mut data: Bytes, at: u64, spare: u64) -> Bytes {
    let want: u64 = at + spare;
    if want > block_len(&data) {
        {
            let cap = next_grow_cap(block_len(&data), want);
            block_grow(&mut data, at, cap)
        };
    }
    data
}

/// Cold fallback for [[std.bytes.Bytes.push_u16_le]]: grows `data` by value and stores `v` at
/// `at`. Precondition: `at <= block_len(data)`. Traps `integer_overflow` if `at + 2` wraps.
#[cold]
fn push_u16_le_slow(data: Bytes, at: u64, v: u16) -> Bytes {
    let mut d: Bytes = bytes_reserve_slow(data, at, 2);
    block_store_u16_le(&mut d, at, v);
    d
}

/// Cold fallback for [[std.bytes.Bytes.push_u24_le]]: grows `data` by value and stores the low
/// 24 bits of `v` at `at`. Precondition: `at <= block_len(data)`. Traps `integer_overflow` if
/// `at + 3` wraps.
#[cold]
fn push_u24_le_slow(data: Bytes, at: u64, v: u32) -> Bytes {
    let mut d: Bytes = bytes_reserve_slow(data, at, 3);
    block_store_u24_le(&mut d, at, v);
    d
}

/// Cold fallback for [[std.bytes.Bytes.push_u32_le]]: grows `data` by value and stores `v` at
/// `at`. Precondition: `at <= block_len(data)`. Traps `integer_overflow` if `at + 4` wraps.
#[cold]
fn push_u32_le_slow(data: Bytes, at: u64, v: u32) -> Bytes {
    let mut d: Bytes = bytes_reserve_slow(data, at, 4);
    block_store_u32_le(&mut d, at, v);
    d
}

/// Cold fallback for [[std.bytes.Bytes.push_u64_le]]: grows `data` by value and stores `v` at
/// `at`. Precondition: `at <= block_len(data)`. Traps `integer_overflow` if `at + 8` wraps.
#[cold]
fn push_u64_le_slow(data: Bytes, at: u64, v: u64) -> Bytes {
    let mut d: Bytes = bytes_reserve_slow(data, at, 8);
    block_store_u64_le(&mut d, at, v);
    d
}

/// Cold fallback for [[std.bytes.Bytes.push_u24_be]]: grows `data` by value and stores the low
/// 24 bits of `v` at `at`. Precondition: `at <= block_len(data)`. Traps `integer_overflow` if
/// `at + 3` wraps.
#[cold]
fn push_u24_be_slow(data: Bytes, at: u64, v: u32) -> Bytes {
    let mut d: Bytes = bytes_reserve_slow(data, at, 3);
    block_store_u24_be(&mut d, at, v);
    d
}

/// Appends `v`'s two little-endian bytes: inline fast path when 2 spare bytes fit, cold reserve otherwise.
#[inline(always)]
pub fn push_u16_le(b: &mut Bytes, v: u16) {
    let at: u64 = b.len() as u64;
    let cap: u64 = block_len(b);
    if cap >= 2 && at <= cap.wrapping_sub(2) {
        block_store_u16_le(b, at, v);
        block_set_len(b, at.wrapping_add(2));
    } else {
        let d: Bytes = block_take(b);
        // Keep `b.len() <= block_len(b)` across any trap inside `push_u16_le_slow`.
        block_set_len(b, 0);
        block_give(b, push_u16_le_slow(d, at, v));
        block_set_len(b, at.wrapping_add(2));
    }
}

/// Appends the low 24 bits of `v` as three little-endian bytes, ignoring the high byte.
#[inline(always)]
pub fn push_u24_le(b: &mut Bytes, v: u32) {
    let at: u64 = b.len() as u64;
    let cap: u64 = block_len(b);
    if cap >= 3 && at <= cap.wrapping_sub(3) {
        block_store_u24_le(b, at, v);
        block_set_len(b, at.wrapping_add(3));
    } else {
        let d: Bytes = block_take(b);
        // Keep `b.len() <= block_len(b)` across any trap inside `push_u24_le_slow`.
        block_set_len(b, 0);
        *b = push_u24_le_slow(d, at, v);
        block_set_len(b, at.wrapping_add(3));
    }
}

/// Appends `v`'s four little-endian bytes: one reserve, one unaligned word store.
#[inline(always)]
pub fn push_u32_le(b: &mut Bytes, v: u32) {
    let at: u64 = b.len() as u64;
    let cap: u64 = block_len(b);
    if cap >= 4 && at <= cap.wrapping_sub(4) {
        block_store_u32_le(b, at, v);
        block_set_len(b, at.wrapping_add(4));
    } else {
        let d: Bytes = block_take(b);
        // Keep `b.len() <= block_len(b)` across any trap inside `push_u32_le_slow`.
        block_set_len(b, 0);
        block_give(b, push_u32_le_slow(d, at, v));
        block_set_len(b, at.wrapping_add(4));
    }
}

/// Appends `v`'s eight little-endian bytes: inline fast path when 8 spare bytes fit, cold reserve otherwise.
#[inline(always)]
pub fn push_u64_le(b: &mut Bytes, v: u64) {
    let at: u64 = b.len() as u64;
    let cap: u64 = block_len(b);
    if cap >= 8 && at <= cap.wrapping_sub(8) {
        block_store_u64_le(b, at, v);
        block_set_len(b, at.wrapping_add(8));
    } else {
        let d: Bytes = block_take(b);
        // Keep `b.len() <= block_len(b)` across any trap inside `push_u64_le_slow`.
        block_set_len(b, 0);
        block_give(b, push_u64_le_slow(d, at, v));
        block_set_len(b, at.wrapping_add(8));
    }
}

/// Appends `v`'s two big-endian bytes in one unaligned store.
#[inline(always)]
pub fn push_u16_be(b: &mut Bytes, v: u16) {
    push_u16_le(b, v.swap_bytes());
}

/// Appends the low 24 bits of `v` as three big-endian bytes, ignoring the high byte.
#[inline(always)]
pub fn push_u24_be(b: &mut Bytes, v: u32) {
    let at: u64 = b.len() as u64;
    let cap: u64 = block_len(b);
    if cap >= 3 && at <= cap.wrapping_sub(3) {
        block_store_u24_be(b, at, v);
        block_set_len(b, at.wrapping_add(3));
    } else {
        let d: Bytes = block_take(b);
        // Keep `b.len() <= block_len(b)` across any trap inside `push_u24_be_slow`.
        block_set_len(b, 0);
        *b = push_u24_be_slow(d, at, v);
        block_set_len(b, at.wrapping_add(3));
    }
}

/// Appends `v`'s four big-endian bytes in one unaligned store.
#[inline(always)]
pub fn push_u32_be(b: &mut Bytes, v: u32) {
    push_u32_le(b, v.swap_bytes());
}

/// Appends `v`'s eight big-endian bytes in one unaligned store.
#[inline(always)]
pub fn push_u64_be(b: &mut Bytes, v: u64) {
    push_u64_le(b, v.swap_bytes());
}

/// Overwrites two little-endian bytes at `at..at + 2` within `0..len`, trapping `bounds_check` past `len`.
#[inline]
pub fn put_u16_le(b: &mut Bytes, at: u64, v: u16) {
    if at <= b.len() as u64 && 2 <= b.len() as u64 - at {
        block_store_u16_le(b, at, v);
    } else {
        block_outside();
    }
}

/// Overwrites four little-endian bytes at `at..at + 4` within `0..len`, trapping `bounds_check` past `len`.
#[inline]
pub fn put_u32_le(b: &mut Bytes, at: u64, v: u32) {
    if at <= b.len() as u64 && 4 <= b.len() as u64 - at {
        block_store_u32_le(b, at, v);
    } else {
        block_outside();
    }
}

/// Overwrites eight little-endian bytes at `at..at + 8` within `0..len`, trapping `bounds_check` past `len`.
#[inline]
pub fn put_u64_le(b: &mut Bytes, at: u64, v: u64) {
    if at <= b.len() as u64 && 8 <= b.len() as u64 - at {
        block_store_u64_le(b, at, v);
    } else {
        block_outside();
    }
}

/// Overwrites two big-endian bytes at `at..at + 2` within `0..len`, trapping `bounds_check` past `len`.
#[inline]
pub fn put_u16_be(b: &mut Bytes, at: u64, v: u16) {
    store_u16_le(b, at, v.swap_bytes());
}

/// Overwrites four big-endian bytes at `at..at + 4` within `0..len`, trapping `bounds_check` past `len`.
#[inline]
pub fn put_u32_be(b: &mut Bytes, at: u64, v: u32) {
    store_u32_le(b, at, v.swap_bytes());
}

/// Overwrites eight big-endian bytes at `at..at + 8` within `0..len`, trapping `bounds_check` past `len`.
#[inline]
pub fn put_u64_be(b: &mut Bytes, at: u64, v: u64) {
    store_u64_le(b, at, v.swap_bytes());
}

#[inline]
fn block_store_u24_le(data: &mut Bytes, at: u64, v: u32) {
    block_store_u16_le(data, at, v as u16);
    block_set(data, at + 2, (v >> 16) as u8);
}

#[inline]
fn block_store_u24_be(data: &mut Bytes, at: u64, v: u32) {
    block_set(data, at, (v >> 16) as u8);
    block_store_u16_le(data, at + 1, (v as u16).swap_bytes());
}

/// Cold fallback for [[std.bytes.Bytes.push_str_range]]: grows `data` by value and copies `count`
/// bytes of `s` starting at `from` to `base`. Precondition: `base <= block_len(data)`, `from <= s.len()`,
/// and `count <= s.len() - from`. Traps `integer_overflow` if `base + count` wraps.
#[cold]
fn push_str_range_slow(data: Bytes, base: u64, s: &str, from: u64, count: u64) -> Bytes {
    let mut d: Bytes = bytes_reserve_slow(data, base, count);
    block_copy_str(&mut d, base, s, from, count);
    d
}

/// Appends `s[from..from + count]` directly into `b` without allocating an intermediate slice.
#[inline(always)]
pub fn push_str_range(b: &mut Bytes, s: &str, from: u64, count: u64) {
    if count > 0 {
        let base: u64 = b.len() as u64;
        let cap: u64 = block_len(b);
        if cap >= count && base <= cap.wrapping_sub(count) {
            block_copy_str(b, base, s, from, count);
            block_set_len(b, base.wrapping_add(count));
        } else {
            let d: Bytes = block_take(b);
            // Keep `b.len() <= block_len(b)` across any trap inside `push_str_range_slow`.
            block_set_len(b, 0);
            block_give(b, push_str_range_slow(d, base, s, from, count));
            block_set_len(b, base.wrapping_add(count));
        }
    }
}

/// Appends an unsigned decimal integer straight into `b`'s spare tail with zero `Arena` or
/// temporary heap allocation.
#[inline]
pub fn push_u64(b: &mut Bytes, x: u64) {
    if x < 10 {
        push_byte(b, 48u8.wrapping_add(x as u8));
        return;
    }
    let start: u64 = b.len() as u64;
    let cap: u64 = block_len(b);
    if cap >= start && cap.wrapping_sub(start) >= 20 {
        let dst = block_lend(b, start, start.wrapping_add(20));
        let end: u64 = write_decimal_fit20(dst, 0, x, true);
        block_set_len(b, start.wrapping_add(end));
        return;
    }
    let digits: u64 = text::decimal_len(x);
    bytes_reserve(b, digits);
    let end: u64 = start.wrapping_add(digits);
    let dst = block_lend(b, start, end);
    let _ = text::write_decimal(dst, 0, x);
    block_set_len(b, end);
}

/// Appends a signed decimal integer straight into `b`'s spare tail, including the most negative i64.
#[inline]
pub fn push_i64(b: &mut Bytes, x: i64) {
    if x >= 0 {
        push_u64(b, x as u64);
        return;
    }
    let start: u64 = b.len() as u64;
    let cap: u64 = block_len(b);
    if cap >= start && cap.wrapping_sub(start) >= 21 {
        let dst = block_lend(b, start, start.wrapping_add(21));
        let end: u64 = write_i64_fit21(dst, 0, x);
        block_set_len(b, start.wrapping_add(end));
        return;
    }
    let digits: u64 = text::i64_len(x);
    bytes_reserve(b, digits);
    let end: u64 = start.wrapping_add(digits);
    let dst = block_lend(b, start, end);
    let _ = text::write_i64(dst, 0, x);
    block_set_len(b, end);
}
