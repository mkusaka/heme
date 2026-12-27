//! Translated from `std.tests.asserts`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/asserts_tests.blood
#[test]
#[cfg(test)]
fn assert_msg_passing_control_accepts_short_empty_and_long_messages_without_failing() {
    rt::testing::check(|| {
        assert!(true, "{}", "short ok");
        assert!(true, "{}", "");
        let long_msg = rt::text::repeat("segment-café-🚀 ", 160);
        assert!(true, "{}", long_msg);
        assert!(42u64 == 42u64, "{}", "eq ok");
        Ok(())
    });
}
