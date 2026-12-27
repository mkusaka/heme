//! Translated from `std.Reverse`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/heap/binary_heap.blood
impl<T> Reverse<T> {
    /// Wraps `value` so its [[std.Ord]] ordering is reversed, moving it in without copying.
    #[inline(always)]
    pub fn new(value: T) -> Reverse<T> {
        Reverse::<T> { value }
    }
}
