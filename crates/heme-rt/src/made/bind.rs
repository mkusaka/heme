//! Translated from `std.bind`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bind/scalars.blood
/// Encode `x` as `bind`'s canonical unsigned LEB128 varint (matching `u64.pack`) directly into
/// `dst` starting at `at` without allocating, returning the number of bytes written (`1..=10`).
/// Requires `at <= dst.len && dst.len - at >= varint_len(x)`; bytes outside
/// `dst[at..at + written]` are left untouched.
#[inline]
pub fn put_u64_varint(dst: &mut [u8], at: u64, x: u64) -> u64 {
    assert!(
        at <= dst.len() as u64 && (dst.len() as u64).wrapping_sub(at) >= rt::bind::varint_len(x)
    );
    let mut v: u64 = x;
    let mut i: u64 = at;
    loop {
        if v < 128 {
            dst[i as usize] = v as u8;
            return i.wrapping_sub(at).wrapping_add(1);
        }
        dst[i as usize] = ((v & 127) | 128) as u8;
        v >>= 7u64;
        i = i.wrapping_add(1);
    }
}

// std/bind/scalars.blood
/// Decode one unsigned LEB128 varint from `bytes` starting at `at` without allocating.
///
/// Accepts any encoding up to [[MAX_VARINT_U64_BYTES]] (10) bytes whose value fits in `u64`,
/// including non-canonical (overlong) zero-padded encodings used by DWARF, Mach-O, Protobuf,
/// Thrift, and Snappy (use `u64`'s [[Pack]] impl or [[unsigned]] for `bind`'s canonical minimal
/// encoding). Returns `.Truncated` when `at >= bytes.len` or the slice ends mid-varint, and
/// `.Overflow` when the tenth byte exceeds `1` (including a continuation bit).
#[inline]
pub fn read_uleb128(bytes: &[u8], at: u64) -> VarintStatus {
    if at >= bytes.len() as u64 {
        return VarintStatus::Truncated;
    }
    let first: u8 = bytes[at as usize];
    if first < 0x80 {
        return VarintStatus::Ok {
            value: first as u64,
            next: at.wrapping_add(1),
        };
    }
    rt::bind::read_uleb128_slow(bytes, at, first)
}

// std/bind/scalars.blood
/// Encoded byte length (`1..=10`) of `x` as `bind`'s unsigned LEB128 varint (matching `u64.pack`).
/// `0` encodes as one byte (`1`).
#[inline]
pub fn varint_len(x: u64) -> u64 {
    (63u64
        .wrapping_sub((x | 1).leading_zeros() as u64)
        .wrapping_mul(37)
        >> 8u64)
        .wrapping_add(1)
}

// std/bind/scalars.blood
/// Cold multi-byte ULEB128 decoder tail (`bytes[at] == first >= 0x80`).
#[cold]
pub(crate) fn read_uleb128_slow(bytes: &[u8], at: u64, first: u8) -> VarintStatus {
    let mut pos: u64 = at.wrapping_add(1);
    let mut value: u64 = (first & 0x7f) as u64;
    let mut shift: u64 = 7;
    while pos < bytes.len() as u64 {
        let b: u8 = bytes[pos as usize];
        pos = pos.wrapping_add(1);
        if shift == 63 {
            if b > 1 {
                return VarintStatus::Overflow;
            }
            return VarintStatus::Ok {
                value: value | ((b as u64) << 63u64),
                next: pos,
            };
        }
        value |= ((b & 0x7f) as u64).wrapping_shl(shift as u32);
        if b < 0x80 {
            return VarintStatus::Ok { value, next: pos };
        }
        shift = shift.wrapping_add(7);
    }
    VarintStatus::Truncated
}
