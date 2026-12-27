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
