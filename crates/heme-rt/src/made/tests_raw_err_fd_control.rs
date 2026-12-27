//! Translated from `std.tests.raw_err_fd_control`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
pub fn set_fd(fd: i32) {
    match RAW_ERR_FD_CONTROL.active() {
        Some(layer) => layer.set_fd(fd),
        None => RAW_ERR_FD_CONTROL.required("RawErrFdControl").set_fd(fd),
    }
}
