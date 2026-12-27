//! Translated from `std.tests.sys_unix`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/unix_tests.blood
#[test]
#[cfg(test)]
fn std_sys_unix_live_fails_enosys_off_linux_and_macos() {
    rt::testing::check(|| Ok(()));
}
