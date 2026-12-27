//! Translated from `std.ffi.CFn`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/ffi/cfn.blood
impl<F> CFn<F> {
    /// The address this holds: C compares it with `NULL`; Blood never mints another `CFn` from it.
    pub fn raw(self) -> u64 {
        self.addr
    }
}
