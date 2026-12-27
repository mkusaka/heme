//! Translated from `std.PipeChildGuard`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process/capture.blood
impl PipeChildGuard {
    pub fn close(self) {
        let PipeChildGuard {} = self;
    }
}

// std/sys/process/capture.blood
impl PipeChildGuard {
    pub fn open() -> PipeChildGuard {
        PipeChildGuard {}
    }
}
