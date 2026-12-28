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

/// A cursor over one borrowed buffer. Every read either advances past exactly the bytes it
/// returns or leaves the cursor where it was and answers `None`.
#[derive(Clone, Copy, Debug)]
pub struct SpanCursor<'a> {
pub(crate) reader: Reader<'a>,
}

impl SpanCursor<'_> {
/// A cursor at the start of `bytes`.
#[inline]
pub fn new(bytes: &[u8]) -> SpanCursor<'_> {
SpanCursor { reader: rt::Reader::new(bytes) }
}
}

impl SpanCursor<'_> {
/// The cursor's current byte offset.
#[inline(always)]
pub fn offset(self) -> u64 {
self.reader.pos()
}
}

impl SpanCursor<'_> {
/// The bytes the cursor has not consumed.
#[inline]
pub fn remaining(self) -> u64 {
self.reader.remaining()
}
}

impl SpanCursor<'_> {
/// Whether every byte has been consumed.
#[inline(always)]
pub fn at_end(self) -> bool {
self.reader.is_empty()
}
}

impl SpanCursor<'_> {
/// Moves the cursor to `at`, refusing a position outside the buffer.
#[inline]
pub fn seek(&mut self, at: u64) -> bool {
matches!(self.reader.seek(at), Some(()))
}
}

impl SpanCursor<'_> {
/// Advances by `count` bytes, refusing a move past the end (and then not moving at all).
#[inline]
pub fn skip(&mut self, count: u64) -> bool {
matches!(self.reader.skip(count), Some(()))
}
}

impl SpanCursor<'_> {
/// Reads one byte.
#[inline(always)]
pub fn read_u8(&mut self) -> Option<u8> {
self.reader.u8()
}
}

impl SpanCursor<'_> {
/// Reads a little-endian `u16`.
#[inline]
pub fn read_u16_le(&mut self) -> Option<u16> {
self.reader.u16_le()
}
}

impl SpanCursor<'_> {
/// Reads a big-endian `u16`.
#[inline]
pub fn read_u16_be(&mut self) -> Option<u16> {
self.reader.u16_be()
}
}

impl SpanCursor<'_> {
/// Reads a little-endian `u32`.
#[inline]
pub fn read_u32_le(&mut self) -> Option<u32> {
self.reader.u32_le()
}
}

impl SpanCursor<'_> {
/// Reads a big-endian `u32`.
#[inline]
pub fn read_u32_be(&mut self) -> Option<u32> {
self.reader.u32_be()
}
}

impl SpanCursor<'_> {
/// Reads a little-endian `u64`.
#[inline]
pub fn read_u64_le(&mut self) -> Option<u64> {
self.reader.u64_le()
}
}

impl SpanCursor<'_> {
/// Reads a big-endian `u64`.
#[inline]
pub fn read_u64_be(&mut self) -> Option<u64> {
self.reader.u64_be()
}
}

impl<'a> SpanCursor<'a> {
/// Borrows `len` bytes at `at` without moving the cursor.
pub fn view_at(self, at: u64, len: u64) -> Option<&'a [u8]> {
span(self.reader.view_of(), at, len)
}
}

impl SpanCursor<'_> {
/// Reads a NUL-terminated string within the next `max` bytes (including the terminator) and
/// advances past the terminator, or answers `None` without moving when no terminator is found
/// within `max` bytes.
pub fn read_cstr(&mut self, max: u64) -> Option<Str> {
let bytes = self.reader.view_of();
let at: u64 = self.reader.pos();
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
let _ = self.reader.seek(end + 1);
Some(s)
}
}

/// A growable little-endian byte buffer for the writers in this package. `reserve` hands back a
/// position whose bytes are patched once their final value is known, which is how a length or a
/// checksum field is filled after the body it describes has been written.
#[derive(Clone, Debug)]
pub struct ByteSink {
pub(crate) writer: Writer,
}

impl ByteSink {
/// An empty sink.
pub fn new() -> ByteSink {
ByteSink { writer: rt::Writer::new() }
}
}

impl ByteSink {
/// An empty sink with room for `cap` bytes.
pub fn with_capacity(cap: u64) -> ByteSink {
ByteSink { writer: rt::Writer::with_capacity(cap) }
}
}

impl ByteSink {
/// The number of bytes written so far.
#[inline]
pub fn len(&self) -> u64 {
self.writer.len()
}
}

impl ByteSink {
/// The bytes written so far.
#[inline]
pub fn view(&self) -> &[u8] {
self.writer.view_of()
}
}

impl ByteSink {
/// The bytes written so far, owned.
pub fn into_vec(self) -> Vec<u8> {
self.writer.into_vec()
}
}

impl ByteSink {
/// Appends one byte.
#[inline]
pub fn push_u8(&mut self, v: u8) {
self.writer.push_u8(v);
}
}

impl ByteSink {
/// Appends every byte of `xs`.
#[inline]
pub fn push_bytes(&mut self, xs: &[u8]) {
self.writer.push_bytes(xs);
}
}

impl ByteSink {
/// Appends `count` zero bytes.
#[inline]
pub fn zeros(&mut self, count: u64) {
if count > 0 {
{ let new_len = self.writer.len() + count; self.writer.resize(new_len, 0) };
}
}
}

impl ByteSink {
/// Appends a little-endian `u16`.
#[inline]
pub fn push_u16_le(&mut self, v: u16) {
self.writer.push_u16_le(v);
}
}

impl ByteSink {
/// Appends a little-endian `u32`.
#[inline]
pub fn push_u32_le(&mut self, v: u32) {
self.writer.push_u32_le(v);
}
}

impl ByteSink {
/// Appends a little-endian `u64`.
#[inline]
pub fn push_u64_le(&mut self, v: u64) {
self.writer.push_u64_le(v);
}
}

impl ByteSink {
/// Appends a big-endian `u16`.
#[inline]
pub fn push_u16_be(&mut self, v: u16) {
self.writer.push_u16_be(v);
}
}

impl ByteSink {
/// Appends a big-endian `u32`.
#[inline]
pub fn push_u32_be(&mut self, v: u32) {
self.writer.push_u32_be(v);
}
}

impl ByteSink {
/// Appends a big-endian `u64`.
#[inline]
pub fn push_u64_be(&mut self, v: u64) {
self.writer.push_u64_be(v);
}
}

impl ByteSink {
/// Overwrites the byte at `at`, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u8(&mut self, at: u64, v: u8) -> bool {
if at >= self.writer.len() {
return false;
}
self.writer.put_u8(at, v);
true
}
}

impl ByteSink {
/// Overwrites `len` bytes at `at` with `xs`, refusing a patch that does not fit.
pub fn patch_bytes(&mut self, at: u64, xs: &[u8]) -> bool {
if at > self.writer.len() || xs.len() as u64 > self.writer.len() - at {
return false;
}
self.writer.put_bytes(at, xs);
true
}
}

impl ByteSink {
/// Reserves `count` zero bytes and answers the offset at which they start.
#[inline]
pub fn reserve(&mut self, count: u64) -> u64 {
let at: u64 = self.writer.len();
self.zeros(count);
at
}
}

impl ByteSink {
/// Overwrites the two bytes at `at` with `v`, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u16_le(&mut self, at: u64, v: u16) -> bool {
if at > self.writer.len() || self.writer.len() - at < 2 {
return false;
}
self.writer.put_u16_le(at, v);
true
}
}

impl ByteSink {
/// Overwrites the four bytes at `at` with `v`, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u32_le(&mut self, at: u64, v: u32) -> bool {
if at > self.writer.len() || self.writer.len() - at < 4 {
return false;
}
self.writer.put_u32_le(at, v);
true
}
}

impl ByteSink {
/// Overwrites the eight bytes at `at` with `v`, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u64_le(&mut self, at: u64, v: u64) -> bool {
if at > self.writer.len() || self.writer.len() - at < 8 {
return false;
}
self.writer.put_u64_le(at, v);
true
}
}

impl ByteSink {
/// Overwrites the four bytes at `at` with `v` big-endian, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u32_be(&mut self, at: u64, v: u32) -> bool {
if at > self.writer.len() || self.writer.len() - at < 4 {
return false;
}
self.writer.put_u32_be(at, v);
true
}
}

impl ByteSink {
/// Overwrites the eight bytes at `at` with `v` big-endian, refusing an out-of-bounds patch.
#[inline]
pub fn patch_u64_be(&mut self, at: u64, v: u64) -> bool {
if at > self.writer.len() || self.writer.len() - at < 8 {
return false;
}
self.writer.put_u64_be(at, v);
true
}
}

impl ByteSink {
/// Pads with `fill` to the next multiple of `align` (a power of two, or `1`) and answers the
/// new length.
#[inline]
pub fn align(&mut self, align: u64, fill: u8) -> u64 {
let a: u64 = if align == 0 {
1
} else {
align
};
let mask: u64 = a - 1;
let pad: u64 = (a - (self.writer.len() & mask)) & mask;
if pad > 0 {
{ let new_len = self.writer.len() + pad; self.writer.resize(new_len, fill) };
}
self.writer.len()
}
}

/// Reads an unsigned LEB128 value, refusing a truncated stream, a ninth continuation byte, and a
/// value that does not fit in 64 bits.
#[inline(always)]
pub fn read_uleb128(c: &mut SpanCursor<'_>) -> Option<u64> {
match rt::bind::read_uleb128(c.reader.view_of(), c.reader.pos()) {
VarintStatus::Ok { value, next } => {
let _ = c.reader.seek(next);
Some(value)
},
VarintStatus::Truncated => None,
VarintStatus::Overflow => None,
}
}

#[cold]
pub(crate) fn read_sleb128_slow(c: &mut SpanCursor<'_>, first: u8) -> Option<i64> {
let bytes = c.reader.view_of();
let mut at: u64 = c.reader.pos() + 1;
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
let _ = c.reader.seek(at);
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
pub fn read_sleb128(c: &mut SpanCursor<'_>) -> Option<i64> {
let first: u8 = c.reader.peek_u8()?;
if first < 0x80 {
let _ = c.reader.skip(1);
return Some(if first >= 0x40 {
first as i64 - 128
} else {
first as i64
});
}
read_sleb128_slow(c, first)
}

#[cold]
pub(crate) fn push_uleb128_slow(s: &mut ByteSink, v: u64) {
let mut scratch: [u8; 10] = [0u8; 10];
let n: u64 = rt::bind::put_u64_varint(&mut scratch, 0, v);
s.writer.push_bytes(&scratch[..n as usize]);
}

/// Appends an unsigned LEB128 value.
#[inline(always)]
pub fn push_uleb128(s: &mut ByteSink, v: u64) {
if v < 0x80 {
s.writer.push_u8(v as u8);
return;
}
push_uleb128_slow(s, v);
}

#[cold]
pub(crate) fn push_sleb128_slow(s: &mut ByteSink, v: i64) {
let mut buf: [u8; 10] = [0u8; 10];
let mut x: i64 = v;
let mut n: u64 = 0;
loop {
let byte: u8 = (x & 0x7F) as u8;
let sign: bool = (byte & 0x40) != 0;
x >>= 7i64;
if (x == 0 && !sign) || (x == -1 && sign) {
buf[n as usize] = byte;
s.writer.push_bytes(&buf[..(n + 1) as usize]);
return;
}
buf[n as usize] = byte | 0x80;
n += 1;
}
}

/// Appends a signed LEB128 value.
#[inline(always)]
pub fn push_sleb128(s: &mut ByteSink, v: i64) {
if v >= -64 && v < 64 {
s.writer.push_u8((v as u64 & 0x7F) as u8);
return;
}
push_sleb128_slow(s, v);
}
