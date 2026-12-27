//! Translated from `std.sys.Interest`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/poll.blood
impl Interest {
    /// An `Interest` containing only `flag`.
    #[inline(always)]
    pub fn of(flag: InterestFlag) -> Interest {
        Interest {
            inner: rt::Flags8::of(flag),
        }
    }
}

// std/sys/poll.blood
impl Interest {
    /// An empty `Interest` asking for nothing (rejected by `register` / `modify` with `EINVAL`).
    #[inline(always)]
    pub fn empty() -> Interest {
        Interest {
            inner: rt::Flags8::empty(),
        }
    }
}

// std/sys/poll.blood
impl Interest {
    /// Returns `i` with `flag` added.
    #[inline(always)]
    pub fn with(self, flag: InterestFlag) -> Interest {
        Interest {
            inner: self.inner.with(flag),
        }
    }
}

// std/sys/poll.blood
impl Interest {
    /// Whether `i` asks for `flag`.
    #[inline(always)]
    pub fn contains(self, flag: InterestFlag) -> bool {
        self.inner.contains(flag)
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Interest {
    /// Returns the intersection of `a` and `b`.
    #[inline(always)]
    pub fn intersection(self, b: Interest) -> Interest {
        Interest {
            inner: self.inner.intersection(b.inner),
        }
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Interest {
    /// Whether `i` asks for no flags.
    #[inline(always)]
    pub fn is_empty(self) -> bool {
        self.inner.is_empty()
    }
}

// std/sys/poll.blood
#[cfg(test)]
impl Interest {
    /// Returns the union of `a` and `b`.
    #[inline(always)]
    pub fn union(self, b: Interest) -> Interest {
        Interest {
            inner: self.inner.union(b.inner),
        }
    }
}
