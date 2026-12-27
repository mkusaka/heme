//! Translated from `std.AtomicCell`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/poll.blood
#[cfg(test)]
impl AtomicCell {
    /// Spends this reference, handing back the cell's address for the caller to release.
    pub fn into_addr(self) -> u64 {
        let AtomicCell { addr } = self;
        addr
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl AtomicCell {
    pub fn new(addr: u64) -> AtomicCell {
        AtomicCell { addr }
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl AtomicCell {
    pub fn addr(&self) -> u64 {
        self.addr
    }
}
