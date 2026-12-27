//! Translated from `std.sys.dns_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/dns_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn remove_dir_best_effort(dir: &str) -> bool {
    match 'try_1: {
        match rt::os::remove_all(dir) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Errno { .. }) => false,
    }
}
