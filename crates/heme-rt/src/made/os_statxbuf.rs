//! Translated from `std.os.StatxBuf`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/fd/statx.blood
#[cfg(test)]
impl StatxBuf {
    /// Combined 64-bit `dev_t` of `stx`'s `(dev_major, dev_minor)`.
    pub fn dev(self) -> u64 {
        rt::os::linux_makedev(self.dev_major, self.dev_minor)
    }
}
