//! Translated from `std.sys.MemoryVolume`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/memfs.blood
impl MemoryVolume {
    pub(crate) fn swap_state(mounted: &mut MemFsBox, v: &mut MemoryVolume) {
        std::mem::swap(mounted, &mut v.state);
    }
}

// std/test/memfs.blood
#[cfg(test)]
impl MemoryVolume {
    /// Close the volume after closing its descriptors while mounted.
    pub fn close(self) {
        let MemoryVolume { state } = self;
        let _ = state;
    }
}

// std/test/memfs.blood
#[cfg(test)]
impl MemoryVolume {
    pub fn new() -> MemoryVolume {
        MemoryVolume {
            state: rt::test::memfs_empty(),
        }
    }
}
