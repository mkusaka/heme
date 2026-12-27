//! Translated from `std.tests.json_derive`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json_derive_tests.blood
#[cfg(test)]
impl Default for DefCfg {
    fn default() -> DefCfg {
        DefCfg {
            host: Str::lit("localhost"),
            port: 8080,
        }
    }
}
