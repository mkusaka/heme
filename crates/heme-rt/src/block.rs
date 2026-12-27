//! The buffer behind `std.bytes.Bytes` (`buf<u8>` of the compiler), as the translated bodies of
//! `std/bytes.blood` use it.
//!
//! In Blood its length is the size of the block, and bytes that were never written are part of it.
//! Here a `Vec<u8>` is both the buffer and its owner: the capacity is the size of the block, and the
//! list's own length says how far it is written. A write at that place moves it on, and what is lent
//! for writing beyond it is filled with zeroes first. So no byte that was never written can be read,
//! and nothing here is unsafe.
use crate::Bytes;

/// `std.mem.replace(mut b.data, std.buf.new())`.
#[inline(always)]
pub(crate) fn block_take(b: &mut Bytes) -> Bytes {
    std::mem::take(b)
}
#[inline(always)]
pub(crate) fn block_give(b: &mut Bytes, block: Bytes) {
    *b = block;
}
/// Reading or writing outside of the block, which Blood does on purpose to stop.
#[cold]
#[inline(never)]
pub(crate) fn block_outside() -> ! {
    panic!("bounds_check");
}
/// All bytes of the block, written or not.
#[inline(always)]
pub(crate) fn block_len(b: &Bytes) -> u64 {
    b.capacity() as u64
}
/// `b.len = n`: that many bytes count. They have to be written.
#[inline(always)]
pub(crate) fn block_set_len(b: &mut Bytes, n: u64) {
    if n as usize > b.len() {
        block_outside();
    }
    b.truncate(n as usize);
}
#[inline(always)]
pub(crate) fn block_set(b: &mut Bytes, at: u64, x: u8) {
    if at as usize == b.len() && b.len() < b.capacity() {
        b.push(x);
    } else {
        put_over(b, at as usize, &[x]);
    }
}
#[inline(always)]
pub(crate) fn block_copy(b: &mut Bytes, at: u64, xs: &[u8], from: u64, n: u64) {
    put(b, at, &xs[from as usize..][..n as usize]);
}
#[inline(always)]
pub(crate) fn block_copy_str(b: &mut Bytes, at: u64, s: &str, from: u64, n: u64) {
    block_copy(b, at, s.as_bytes(), from, n);
}
#[inline(always)]
pub(crate) fn block_store_u16_le(b: &mut Bytes, at: u64, v: u16) {
    put(b, at, &v.to_le_bytes());
}
#[inline(always)]
pub(crate) fn block_store_u32_le(b: &mut Bytes, at: u64, v: u32) {
    put(b, at, &v.to_le_bytes());
}
#[inline(always)]
pub(crate) fn block_store_u64_le(b: &mut Bytes, at: u64, v: u64) {
    put(b, at, &v.to_le_bytes());
}
/// Writes `src` at `at`, which is not beyond the written bytes, inside of the block.
#[inline(always)]
fn put(b: &mut Bytes, at: u64, src: &[u8]) {
    let (at, len) = (at as usize, b.len());
    if at == len && src.len() <= b.capacity() - len {
        b.extend_from_slice(src);
    } else {
        put_over(b, at, src);
    }
}
#[inline(never)]
fn put_over(b: &mut Bytes, at: usize, src: &[u8]) {
    if at > b.len() || src.len() > b.capacity() - at {
        block_outside();
    }
    let (old, new) = src.split_at(src.len().min(b.len() - at));
    b[at..at + old.len()].copy_from_slice(old);
    b.extend_from_slice(new);
}
/// `b.data.slice_u8_mut(from, to)`: a part of the block for writing.
#[inline(always)]
pub(crate) fn block_lend(b: &mut Bytes, from: u64, to: u64) -> &mut [u8] {
    let to = to as usize;
    if to > b.capacity() {
        block_outside();
    }
    if to > b.len() {
        b.resize(to, 0);
    }
    &mut b[from as usize..to]
}
/// `buf_grow_u8`: a block of `cap` bytes that keeps the first `used`.
#[inline]
pub(crate) fn block_grow(b: &mut Bytes, used: u64, cap: u64) {
    b.truncate(used as usize);
    b.reserve_exact((cap as usize).saturating_sub(b.len()));
}
/// Overwrites the whole block with zeroes, in a way that is not left out.
pub(crate) fn block_wipe(b: &mut Bytes) {
    b.resize(b.capacity(), 0);
    crate::intrinsics::volatile_zero(b);
}
pub(crate) use crate::made::root::write_decimal_fit20;
/// `write_i64_fit21` of `std/text/fmt.blood`.
#[inline]
pub(crate) fn write_i64_fit21(out: &mut [u8], at: u64, x: i64) -> u64 {
    if x < 0 {
        out[at as usize] = 45;
        write_decimal_fit20(out, at.wrapping_add(1), x.unsigned_abs(), true)
    } else {
        write_decimal_fit20(out, at, x as u64, true)
    }
}
