//! Translated from `std.mmap_table`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/mem/mmap_table.blood
/// Validates a byte slice's header, fanout tail, and offset sentinels in O(1).
#[cfg(test)]
pub fn open_slice(bytes: &[u8]) -> Result<MmapTableHeader, MmapTableError> {
    if (bytes.len() as u64) < rt::MMAP_MIN_BYTES {
        return Err(MmapTableError::Truncated {
            have: bytes.len() as u64,
            need: rt::MMAP_MIN_BYTES,
        });
    }
    if bytes[0] != rt::MMAP_MAGIC_0
        || bytes[1] != rt::MMAP_MAGIC_1
        || bytes[2] != rt::MMAP_MAGIC_2
        || bytes[3] != rt::MMAP_MAGIC_3
    {
        return Err(MmapTableError::BadMagic);
    }
    let version: u32 = load_u32_le(bytes, 4);
    let count: u64 = load_u64_le(bytes, 8);
    let values_len: u64 = load_u64_le(bytes, 16);
    let reserved: u64 = load_u64_le(bytes, 24);
    let hdr: MmapTableHeader =
        rt::mmtbl_build_header(bytes.len() as u64, version, count, values_len, reserved)?;
    let mut prev_fan: u64 = 0;
    for b in 0..rt::MMAP_FANOUT_COUNT {
        let cur: u64 = load_u32_le(bytes, rt::MMAP_FANOUT_OFF + b * 4) as u64;
        if cur < prev_fan || cur > count {
            return Err(MmapTableError::BadFanout(b));
        }
        prev_fan = cur;
    }
    if prev_fan != count {
        return Err(MmapTableError::BadFanout(255));
    }
    let first_off: u64 = load_u64_le(bytes, hdr.offsets_off);
    let end_off: u64 = load_u64_le(bytes, hdr.offsets_off + count * rt::MMAP_OFFSET_BYTES);
    if first_off != 0 || end_off != values_len {
        return Err(MmapTableError::BadOffsets);
    }
    Ok(hdr)
}
