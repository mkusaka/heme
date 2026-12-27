//! Translated from `std.sys.fs.Lock.Kind`.
pub use crate::made::types::*;
use crate::sys::fs::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/lock.blood
#[cfg(test)]
impl Kind {
    pub(crate) fn blocking_mode(self) -> FlockMode {
        match self {
            Kind::Shared => FlockMode::Shared,
            Kind::Exclusive => FlockMode::Exclusive,
        }
    }
}

// std/sys/fs/lock.blood
#[cfg(test)]
impl Kind {
    pub(crate) fn nonblocking_mode(self) -> FlockMode {
        match self {
            Kind::Shared => FlockMode::SharedNonBlocking,
            Kind::Exclusive => FlockMode::ExclusiveNonBlocking,
        }
    }
}
