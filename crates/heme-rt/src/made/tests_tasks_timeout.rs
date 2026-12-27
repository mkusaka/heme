//! Translated from `std.tests.tasks_timeout`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/tasks_timeout_tests.blood
#[test]
#[cfg(test)]
fn timeout_is_zero_sized_copy_with_eq_and_show_and_raises_catches() {
    rt::testing::check(|| {
        let t1 = Timeout {};
        let t2 = t1;
        assert_eq!(
            std::mem::size_of::<Timeout>() as u64,
            std::mem::size_of::<()>() as u64
        );
        assert!(t1 == t2);
        assert!(rt::shown_text(&t1).contains("Timeout"));
        let caught = match 'try_1: {
            let _ = match rt::tasks::raise_timeout() {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Timeout {}) => true,
        };
        assert!(caught);
        Ok(())
    });
}
