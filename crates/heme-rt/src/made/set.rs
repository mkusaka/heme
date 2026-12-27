//! Translated from `std.Set`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/map/table.blood
/// A set of items: a `Map` with no values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set<T> {
    pub(crate) map: Map<T, ()>,
}

/// The empty set, by the same rule as `Default for Map`.
impl<T> Default for Set<T> {
    fn default() -> Set<T> {
        rt::Set::<T>::new()
    }
}

/// Prints the items in entry order as a Blood set literal (`[a, b]`, or `[]` when empty),
/// each through its own `Show`, so `@derive(std.Show)` takes a `Set` field.
impl<T: std::fmt::Display> std::fmt::Display for Set<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        s.push_str("[");
        let n: u64 = self.map.keys.len() as u64;
        for i in 0..n {
            if i > 0 {
                s.push_str(", ");
            }
            Piece::put(&self.map.keys[i as usize], &mut s);
        }
        s.push_str("]");
        f.write_str(&s)
    }
}
impl<T: std::fmt::Display> rt::Piece for Set<T> {
    fn size(&self) -> usize {
        0
    }
    fn put(&self, s: &mut Str) {
        s.push_str(&self.to_string());
    }
}
