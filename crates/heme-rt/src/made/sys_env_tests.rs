//! Translated from `std.sys.env_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/env_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn opt_bytes_eq(got: &Option<Bytes>, want: &[u8]) -> bool {
    match got {
        Some(b) => b == want,
        None => false,
    }
}
