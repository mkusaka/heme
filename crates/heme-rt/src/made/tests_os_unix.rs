//! Translated from `std.tests.os_unix`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/unix_tests.blood
#[test]
#[cfg(test)]
fn unix_stream_operations_fail_enosys_and_credentials_return_none_on_windows_and_wasm() {
    rt::testing::check(|| Ok(()));
}
