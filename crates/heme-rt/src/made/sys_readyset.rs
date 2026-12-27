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

// std/sys/poll.blood
#[cfg(test)]
impl ReadySet {
    /// A `ReadySet` containing only `flag`.
    #[inline(always)]
    pub fn of(flag: Ready) -> ReadySet {
        ReadySet {
            inner: rt::Flags8::of(flag),
        }
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl ReadySet {
    /// Returns `r` with `flag` added.
    #[inline(always)]
    pub fn with(self, flag: Ready) -> ReadySet {
        ReadySet {
            inner: self.inner.with(flag),
        }
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl ReadySet {
    /// Whether `r` reports `flag`.
    #[inline(always)]
    pub fn contains(self, flag: Ready) -> bool {
        self.inner.contains(flag)
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl ReadySet {
    /// Returns the intersection of `a` and `b`.
    #[inline(always)]
    pub fn intersection(self, b: ReadySet) -> ReadySet {
        ReadySet {
            inner: self.inner.intersection(b.inner),
        }
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl ReadySet {
    /// Whether `r` reports no flags.
    #[inline(always)]
    pub fn is_empty(self) -> bool {
        self.inner.is_empty()
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl ReadySet {
    /// Returns the union of `a` and `b`.
    #[inline(always)]
    pub fn union(self, b: ReadySet) -> ReadySet {
        ReadySet {
            inner: self.inner.union(b.inner),
        }
    }
}
