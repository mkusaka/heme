//! Translated from `std.sys.ChildEnv`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/env.blood
#[cfg(test)]
impl ChildEnv {
    /// An explicitly empty child environment (`Exact { env: EnvMap.empty() }`).
    pub fn clear() -> ChildEnv {
        ChildEnv::Exact(rt::EnvMap::empty())
    }
}
