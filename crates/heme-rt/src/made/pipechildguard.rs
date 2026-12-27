//! Translated from `std.PipeChildGuard`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process/capture.blood
#[cfg(test)]
impl PipeChildGuard {
    pub(crate) fn close(self) {
        let PipeChildGuard {} = self;
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl PipeChildGuard {
    pub(crate) fn open() -> PipeChildGuard {
        PipeChildGuard {}
    }
}
