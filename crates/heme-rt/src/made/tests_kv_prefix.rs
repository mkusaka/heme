//! Translated from `std.tests.kv_prefix`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/memdb_layer_tests.blood
#[cfg(test)]
pub fn tag() -> u64 {
    match KV_PREFIX.active() {
        Some(layer) => layer.tag(),
        None => KV_PREFIX.required("KvPrefix").tag(),
    }
}
