//! Translated from `std.sys.EnvCase`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/env.blood
impl EnvCase {
    /// The name-matching rule for the current host (`AsciiFold` on Windows, `Exact` elsewhere).
    #[inline]
    pub fn host() -> EnvCase {
        { EnvCase::Exact }
    }
}
