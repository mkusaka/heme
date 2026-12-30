//! `pkg/binfmt/endian.blood`.
use crate::*;

/// Reads a little-endian `u16` at `at`, or `None` when fewer than two bytes remain.
#[inline]
pub fn u16_le(bytes: &[u8], at: u64) -> Option<u16> {
if at > bytes.len() as u64 || bytes.len() as u64 - at < 2 {
return None;
}
Some(load_u16_le(bytes, at))
}

/// Reads a big-endian `u16` at `at`, or `None` when fewer than two bytes remain.
#[inline]
pub fn u16_be(bytes: &[u8], at: u64) -> Option<u16> {
if at > bytes.len() as u64 || bytes.len() as u64 - at < 2 {
return None;
}
Some(load_u16_be(bytes, at))
}

/// Reads a little-endian `u32` at `at`, or `None` when fewer than four bytes remain.
#[inline]
pub fn u32_le(bytes: &[u8], at: u64) -> Option<u32> {
if at > bytes.len() as u64 || bytes.len() as u64 - at < 4 {
return None;
}
Some(load_u32_le(bytes, at))
}

/// Reads a big-endian `u32` at `at`, or `None` when fewer than four bytes remain.
#[inline]
pub fn u32_be(bytes: &[u8], at: u64) -> Option<u32> {
if at > bytes.len() as u64 || bytes.len() as u64 - at < 4 {
return None;
}
Some(load_u32_be(bytes, at))
}

/// Reads a little-endian `u64` at `at`, or `None` when fewer than eight bytes remain.
#[inline]
pub fn u64_le(bytes: &[u8], at: u64) -> Option<u64> {
if at > bytes.len() as u64 || bytes.len() as u64 - at < 8 {
return None;
}
Some(load_u64_le(bytes, at))
}

/// Reads a big-endian `u64` at `at`, or `None` when fewer than eight bytes remain.
#[inline]
pub fn u64_be(bytes: &[u8], at: u64) -> Option<u64> {
if at > bytes.len() as u64 || bytes.len() as u64 - at < 8 {
return None;
}
Some(load_u64_be(bytes, at))
}

/// `a + b`, or `None` when the sum does not fit in 64 bits. Every file offset that comes out of a
/// parsed header goes through this before it is used, so a crafted `u64` offset is a value the
/// caller refuses rather than an `integer_overflow` trap.
#[inline]
pub fn checked_add(a: u64, b: u64) -> Option<u64> {
if a > 0xFFFF_FFFF_FFFF_FFFF - b {
return None;
}
Some(a + b)
}

/// Answers `bytes[at .. at + len]`, or `None` when the half-open span leaves the buffer. The
/// addition never overflows: `len` is compared against what remains first.
#[inline]
pub fn span(bytes: &[u8], at: u64, len: u64) -> Option<&[u8]> {
if at > bytes.len() as u64 || len > bytes.len() as u64 - at {
return None;
}
Some(&bytes[at as usize..(at + len) as usize])
}

/// Answers the NUL-terminated printable prefix of `bytes[at .. at + cap]` as a lossy UTF-8 string,
/// or `None` when `at` is outside the buffer. A buffer with no NUL yields the whole window.
pub fn cstr(bytes: &[u8], at: u64, cap: u64) -> Option<Str> {
if at > bytes.len() as u64 {
return None;
}
let stop: u64 = if cap > bytes.len() as u64 - at {
bytes.len() as u64
} else {
at + cap
};
let end: u64 = rt::bytes::find_byte(bytes, at, stop, 0);
Some(rt::text::from_utf8_lossy(&bytes[at as usize..end as usize]))
}

/// Reads a NUL-terminated string within the next `max` bytes (including the terminator) and
/// advances past the terminator, or answers `None` without moving when no terminator is found
/// within `max` bytes.
pub fn read_cstr(r: &mut Reader<'_>, max: u64) -> Option<Str> {
let bytes = r.view_of();
let at: u64 = r.pos();
if at >= bytes.len() as u64 {
return None;
}
let stop: u64 = if max > bytes.len() as u64 - at {
bytes.len() as u64
} else {
at + max
};
let end: u64 = rt::bytes::find_byte(bytes, at, stop, 0);
if end >= stop {
return None;
}
let s: Str = rt::text::from_utf8_lossy(&bytes[at as usize..end as usize]);
let _ = r.seek(end + 1);
Some(s)
}

/// Appends `count` zero bytes to `out`.
#[inline]
pub fn push_zeros(out: &mut Vec<u8>, count: u64) {
if count > 0 {
{ let new_len = out.len() as u64 + count; rt::vec_::resize_u8(out, new_len, 0) };
}
}

/// Appends `count` zero bytes to `out` and answers the offset at which they start.
#[inline]
pub fn reserve_zeros(out: &mut Vec<u8>, count: u64) -> u64 {
let at: u64 = out.len() as u64;
push_zeros(out, count);
at
}

/// Overwrites the byte at `at`, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u8(out: &mut Vec<u8>, at: u64, v: u8) -> bool {
if at >= out.len() as u64 {
return false;
}
out[at as usize] = v;
true
}

/// Overwrites `xs.len()` bytes at `at` with `xs`, refusing a patch that does not fit.
pub fn patch_bytes(out: &mut Vec<u8>, at: u64, xs: &[u8]) -> bool {
if at > out.len() as u64 || xs.len() as u64 > out.len() as u64 - at {
return false;
}
copy_bytes(out, at, xs, 0, xs.len() as u64);
true
}

/// Overwrites the two bytes at `at` with `v`, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u16_le(out: &mut Vec<u8>, at: u64, v: u16) -> bool {
if at > out.len() as u64 || out.len() as u64 - at < 2 {
return false;
}
store_u16_le(out, at, v);
true
}

/// Overwrites the four bytes at `at` with `v`, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u32_le(out: &mut Vec<u8>, at: u64, v: u32) -> bool {
if at > out.len() as u64 || out.len() as u64 - at < 4 {
return false;
}
store_u32_le(out, at, v);
true
}

/// Overwrites the eight bytes at `at` with `v`, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u64_le(out: &mut Vec<u8>, at: u64, v: u64) -> bool {
if at > out.len() as u64 || out.len() as u64 - at < 8 {
return false;
}
store_u64_le(out, at, v);
true
}

/// Overwrites the four bytes at `at` with `v` big-endian, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u32_be(out: &mut Vec<u8>, at: u64, v: u32) -> bool {
if at > out.len() as u64 || out.len() as u64 - at < 4 {
return false;
}
store_u32_be(out, at, v);
true
}

/// Overwrites the eight bytes at `at` with `v` big-endian, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u64_be(out: &mut Vec<u8>, at: u64, v: u64) -> bool {
if at > out.len() as u64 || out.len() as u64 - at < 8 {
return false;
}
store_u64_be(out, at, v);
true
}

/// Pads `out` with `fill` to the next multiple of `alignment` (a power of two, or `1`) and answers
/// the new length.
#[inline]
pub fn align(out: &mut Vec<u8>, alignment: u64, fill: u8) -> u64 {
let a: u64 = if alignment == 0 {
1
} else {
alignment
};
let mask: u64 = a - 1;
let pad: u64 = (a - (out.len() as u64 & mask)) & mask;
if pad > 0 {
{ let new_len = out.len() as u64 + pad; rt::vec_::resize_u8(out, new_len, fill) };
}
out.len() as u64
}

/// Reads an unsigned LEB128 value, refusing a truncated stream, a ninth continuation byte, and a
/// value that does not fit in 64 bits.
#[inline(always)]
pub fn read_uleb128(r: &mut Reader<'_>) -> Option<u64> {
match rt::bind::read_uleb128(r.view_of(), r.pos()) {
VarintStatus::Ok { value, next } => {
let _ = r.seek(next);
Some(value)
},
VarintStatus::Truncated => None,
VarintStatus::Overflow => None,
}
}

#[cold]
pub(crate) fn read_sleb128_slow(r: &mut Reader<'_>, first: u8) -> Option<i64> {
let bytes = r.view_of();
let mut at: u64 = r.pos() + 1;
let mut raw: u64 = (first & 0x7F) as u64;
let mut shift: u64 = 7;
loop {
if at >= bytes.len() as u64 {
return None;
}
let byte: u8 = bytes[at as usize];
at += 1;
let chunk: u64 = (byte & 0x7F) as u64;
if shift == 63 && chunk != 0x00 && chunk != 0x7F {
return None;
}
raw |= chunk << shift;
shift += 7;
if byte < 0x80 {
if (byte & 0x40) != 0 && shift < 64 {
raw |= 0xFFFF_FFFF_FFFF_FFFFu64 << shift;
}
let _ = r.seek(at);
return Some(raw as i64);
}
if shift >= 70 {
return None;
}
}
}

/// Reads a signed LEB128 value, refusing a truncated stream and a value outside 64-bit range:
/// the tenth byte carries bit 63 plus six sign bits, so only `0x00` and `0x7F` are in range.
#[inline(always)]
pub fn read_sleb128(r: &mut Reader<'_>) -> Option<i64> {
let first: u8 = r.peek_u8()?;
if first < 0x80 {
let _ = r.skip(1);
return Some(if first >= 0x40 {
first as i64 - 128
} else {
first as i64
});
}
read_sleb128_slow(r, first)
}

#[cold]
pub(crate) fn push_uleb128_slow(out: &mut Vec<u8>, v: u64) {
let mut scratch: [u8; 10] = [0u8; 10];
let n: u64 = rt::bind::put_u64_varint(&mut scratch, 0, v);
out.extend_from_slice(&scratch[..n as usize]);
}

/// Appends an unsigned LEB128 value.
#[inline(always)]
pub fn push_uleb128(out: &mut Vec<u8>, v: u64) {
if v < 0x80 {
out.push(v as u8);
return;
}
push_uleb128_slow(out, v);
}

#[cold]
pub(crate) fn push_sleb128_slow(out: &mut Vec<u8>, v: i64) {
let mut buf: [u8; 10] = [0u8; 10];
let mut x: i64 = v;
let mut n: u64 = 0;
loop {
let byte: u8 = (x & 0x7F) as u8;
let sign: bool = (byte & 0x40) != 0;
x >>= 7i64;
if (x == 0 && !sign) || (x == -1 && sign) {
buf[n as usize] = byte;
out.extend_from_slice(&buf[..(n + 1) as usize]);
return;
}
buf[n as usize] = byte | 0x80;
n += 1;
}
}

/// Appends a signed LEB128 value.
#[inline(always)]
pub fn push_sleb128(out: &mut Vec<u8>, v: i64) {
if v >= -64 && v < 64 {
out.push((v as u64 & 0x7F) as u8);
return;
}
push_sleb128_slow(out, v);
}
