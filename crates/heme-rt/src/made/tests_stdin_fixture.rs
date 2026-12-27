//! Translated from `std.tests.stdin_fixture`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
pub fn meta() -> Option<Stat> {
    match STDIN_FIXTURE.active() {
        Some(layer) => layer.meta(),
        None => STDIN_FIXTURE.required("StdinFixture").meta(),
    }
}
