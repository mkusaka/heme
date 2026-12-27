//! Translated from `std.sys.volume_swap`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/memfs.blood
pub fn swap(v: &mut MemoryVolume) {
    match VOLUME_SWAP.active() {
        Some(layer) => layer.swap(v),
        None => VOLUME_SWAP.required("std.sys.VolumeSwap").swap(v),
    }
}
