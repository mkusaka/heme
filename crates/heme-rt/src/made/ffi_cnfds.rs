//! Translated from `std.ffi.CNfds`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/ffi/types.blood
impl CNfds {
    pub fn from_u64(v: u64) -> CNfds {
        CNfds { bits: v as i64 }
    }
}
