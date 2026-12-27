//! Translated from `std.tests.kv_clock`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/memdb_layer_tests.blood
#[cfg(test)]
pub fn tick() -> u64 {
    match KV_CLOCK.active() {
        Some(layer) => layer.tick(),
        None => KV_CLOCK.required("KvClock").tick(),
    }
}
