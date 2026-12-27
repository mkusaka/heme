//! Translated from `std.Map`.
use crate::*;

// std/map.blood
impl<K, V> Map<K, V> {
    /// An empty map. There's no map literal, so fill it with `insert`.
    pub fn new() -> Map<K, V> {
        Map {
            keys: Vec::new(),
            values: Vec::new(),
            ctrl: Vec::new(),
            idx: Vec::new(),
            hash_lo: Vec::new(),
            growth_left: 0,
        }
    }
}
