//! Translated from `std.mmap_table`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/mem/mmap_table.blood
/// Validates a byte slice's header, fanout tail, and offset sentinels in O(1).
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

// std/mem/mmap_table.blood
/// Zero-copy, zero-heap-allocation `O(log(N/256))` lookup directly over `bytes`.
pub fn lookup_slice(bytes: &[u8], hdr: MmapTableHeader, key: [u8; 32]) -> Option<MmapTableValue> {
    if hdr.count == 0 || !rt::mmtbl_header_fits(bytes.len() as u64, hdr) {
        return None;
    }
    let b: u64 = key[0] as u64;
    let lo: u64 = if b == 0 {
        0
    } else {
        load_u32_le(bytes, rt::MMAP_FANOUT_OFF + (b - 1) * 4) as u64
    };
    let hi: u64 = load_u32_le(bytes, rt::MMAP_FANOUT_OFF + b * 4) as u64;
    if lo >= hi || hi > hdr.count {
        return None;
    }
    {
        let (mut left, mut right): (u64, u64) = (lo, hi);
        loop {
            if left >= right {
                break None;
            }
            let mid: u64 = left + (right - left) / 2;
            match rt::mmtbl_cmp_slice_key(bytes, hdr.keys_off + mid * rt::MMAP_KEY_BYTES, key) {
                Ordering::Less => {
                    left = mid + 1;
                    continue;
                }
                Ordering::Greater => {
                    right = mid;
                    continue;
                }
                Ordering::Equal => {
                    let s: u64 = load_u64_le(bytes, hdr.offsets_off + mid * rt::MMAP_OFFSET_BYTES);
                    let e: u64 =
                        load_u64_le(bytes, hdr.offsets_off + (mid + 1) * rt::MMAP_OFFSET_BYTES);
                    if s > e || e > hdr.values_len {
                        break None;
                    }
                    break Some(MmapTableValue {
                        index: mid,
                        off: hdr.values_off + s,
                        len: e - s,
                    });
                }
            }
        }
    }
}
