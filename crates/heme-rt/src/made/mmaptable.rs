//! Translated from `std.MmapTable`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/mem/mmap_table.blood
#[cfg(test)]
impl MmapTable {
    /// Consumes `v` and unmaps its underlying `ReadMap` VMA; no-op for in-memory tables.
    pub fn close(self) -> Result<(), Errno> {
        match self {
            MmapTable { map, .. } => rt::ReadMap::close(map),
        }
    }
}

// std/mem/mmap_table.blood
#[cfg(test)]
impl MmapTable {
    /// Maps `path` read-only via `std.os.mmap_ro` and validates its header in O(1).
    pub fn open_file(path: &str) -> Result<MmapTable, rt::OneOf2<Errno, MmapTableError>> {
        let map: ReadMap = rt::os::mmap_ro(path).map_err(rt::OneOf2::A)?;
        Ok(rt::MmapTable::open_map(map).map_err(rt::OneOf2::B)?)
    }
}

// std/mem/mmap_table.blood
#[cfg(test)]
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
