//! Translated from `std.MmapTableBuilder`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/mem/mmap_table.blood
impl MmapTableBuilder {
    /// Adds a 32-byte key mapped to an 8-byte little-endian `u64`.
    pub fn add_u64(&mut self, key: [u8; 32], value: u64) {
        let off: u64 = self.val_data.len() as u64;
        rt::mmtbl_push_le(&mut self.val_data, value, 8);
        self.keys.push(key);
        self.val_offs.push(off);
        self.val_lens.push(8);
    }
}

// std/mem/mmap_table.blood
impl MmapTableBuilder {
    /// Emits the canonical immutable `MmapTable` bytes (header + fanout + sorted keys + offsets +
    /// values + 32-byte BLAKE3 footer). Fails `DuplicateKey` if two entries share a key.
    pub fn finish(&self) -> Result<Bytes, MmapTableError> {
        let n: u64 = self.keys.len() as u64;
        if n > rt::MMAP_MAX_ENTRIES {
            return Err(MmapTableError::TooManyEntries(n));
        }
        if self.val_offs.len() as u64 != n || self.val_lens.len() as u64 != n {
            return Err(MmapTableError::BadOffsets);
        }
        let values_len: u64 = self.val_data.len() as u64;
        let mut val_sum: u64 = 0;
        for i in 0..n {
            let off: u64 = self.val_offs[i as usize];
            let len: u64 = self.val_lens[i as usize];
            if off > values_len || len > values_len - off || len > values_len - val_sum {
                return Err(MmapTableError::BadOffsets);
            }
            val_sum = val_sum + len;
        }
        if val_sum != values_len {
            return Err(MmapTableError::BadOffsets);
        }
        let mut fanout: [u32; 256] = [0u32; 256];
        let order: Vec<u64> = rt::mmtbl_build_sorted_order(&self.keys, &mut fanout)?;
        let fixed_len: u64 = rt::MMAP_KEYS_OFF
            + n * rt::MMAP_KEY_BYTES
            + (n + 1) * rt::MMAP_OFFSET_BYTES
            + rt::MMAP_FOOTER_BYTES;
        if values_len > u64::MAX - fixed_len {
            return Err(MmapTableError::SizeMismatch {
                have: values_len,
                expected: u64::MAX,
            });
        }
        let total_len: u64 = fixed_len + values_len;
        let mut out: Bytes = Bytes::with_capacity(total_len as usize);
        rt::mmtbl_write_header(&mut out, n, values_len, fanout);
        for i in 0..n {
            rt::mmtbl_push_key(&mut out, self.keys[order[i as usize] as usize]);
        }
        let mut val_cursor: u64 = 0;
        for i in 0..n {
            rt::mmtbl_push_le(&mut out, val_cursor, rt::MMAP_OFFSET_BYTES);
            val_cursor = val_cursor + self.val_lens[order[i as usize] as usize];
        }
        rt::mmtbl_push_le(&mut out, val_cursor, rt::MMAP_OFFSET_BYTES);
        let raw = &self.val_data[..];
        for i in 0..n {
            let idx: u64 = order[i as usize];
            let s: u64 = self.val_offs[idx as usize];
            let l: u64 = self.val_lens[idx as usize];
            if l > 0 {
                rt::push_bytes(&mut out, &raw[s as usize..(s + l) as usize]);
            }
        }
        let digest: [u8; 32] = rt::hash::blake3(&out);
        rt::mmtbl_push_key(&mut out, digest);
        Ok(out)
    }
}

// std/mem/mmap_table.blood
impl MmapTableBuilder {
    pub fn new() -> MmapTableBuilder {
        MmapTableBuilder {
            keys: Vec::new(),
            val_offs: Vec::new(),
            val_lens: Vec::new(),
            val_data: Bytes::new(),
        }
    }
}
