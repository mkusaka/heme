//! Translated from `std.sys.ReadySet`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/poll.blood
impl ReadySet {
    /// An empty `ReadySet` reporting nothing.
    #[inline(always)]
    pub fn empty() -> ReadySet {
        ReadySet {
            inner: rt::Flags8::empty(),
        }
    }
}
