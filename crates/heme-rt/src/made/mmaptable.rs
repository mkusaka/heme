//! Translated from `std.MmapTable`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/mem/mmap_table.blood
impl MmapTable {
    /// Consumes `v` and unmaps its underlying `ReadMap` VMA; no-op for in-memory tables.
    pub fn close(self) -> Result<(), Errno> {
        match self {
            MmapTable { map, .. } => rt::ReadMap::close(map),
        }
    }
}

// std/mem/mmap_table.blood
impl MmapTable {
    /// Zero-allocation shortcut for looking up an 8-byte little-endian `u64` value.
    #[inline]
    pub fn lookup_u64(&self, key: [u8; 32]) -> Option<u64> {
        let Some(value) = self.lookup(key) else {
            return None;
        };
        if value.len == 8 {
            self.read_u64_le(value, 0)
        } else {
            None
        }
    }
}

// std/mem/mmap_table.blood
impl MmapTable {
    /// Maps `path` read-only via `std.os.mmap_ro` and validates its header in O(1).
    pub fn open_file(path: &str) -> Result<MmapTable, rt::OneOf2<Errno, MmapTableError>> {
        let map: ReadMap = rt::os::mmap_ro(path).map_err(rt::OneOf2::A)?;
        Ok(rt::MmapTable::open_map(map).map_err(rt::OneOf2::B)?)
    }
}

// std/mem/mmap_table.blood
impl MmapTable {
    /// Takes ownership of a linear `std.ReadMap`, validates its header in O(1), and unmaps it on error.
    pub fn open_map(map: ReadMap) -> Result<MmapTable, MmapTableError> {
        let parsed: Result<MmapTableHeader, MmapTableError> = match 'try_1: {
            Ok(Ok(match rt::mmap_table::open_slice(map.view_of()) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(err) => Err(err),
        };
        match parsed {
            Ok(header) => Ok(MmapTable {
                is_mapped: true,
                map,
                mem: Bytes::new(),
                header,
            }),
            Err(error) => {
                let _ = rt::ReadMap::close(map);
                Err(error)
            }
        }
    }
}

// std/mem/mmap_table.blood
impl MmapTable {
    /// Looks up `key` in `O(log(N/256))` with zero heap allocations and zero copies.
    #[inline]
    pub fn lookup(&self, key: [u8; 32]) -> Option<MmapTableValue> {
        rt::mmap_table::lookup_slice(rt::mmtbl_view_bytes(self), self.header, key)
    }
}

// std/mem/mmap_table.blood
impl MmapTable {
    /// Reads a little-endian `u64` at relative offset `rel` inside `val` with zero allocation.
    #[inline]
    pub fn read_u64_le(&self, val: MmapTableValue, rel: u64) -> Option<u64> {
        self.read_le(val, rel, 8)
    }
}

// std/mem/mmap_table.blood
impl MmapTable {
    /// Reads `width` little-endian bytes (`1..=8`) at relative offset `rel` inside `val`.
    pub fn read_le(&self, val: MmapTableValue, rel: u64, width: u64) -> Option<u64> {
        let s = rt::mmtbl_view_bytes(self);
        if width == 0
            || width > 8
            || !rt::mmtbl_val_fits(s.len() as u64, self.header, val)
            || rel > val.len
            || width > val.len - rel
        {
            return None;
        }
        Some(rt::mmtbl_slice_le(s, val.off + rel, width))
    }
}
