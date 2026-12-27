//! Translated from `std.io.TransformStep`.
use crate::io::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io.blood
#[cfg(test)]
impl TransformStep {
    /// A paused transform step whose destination slice had insufficient room for the next output unit.
    #[inline]
    pub fn destination_too_small(read: u64, written: u64) -> TransformStep {
        TransformStep {
            status: TransformStatus::DestinationTooSmall,
            read,
            written,
        }
    }
}

// std/io.blood
#[cfg(test)]
impl TransformStep {
    /// A completed transform step after consuming `read` bytes and writing `written` bytes.
    #[inline]
    pub fn done(read: u64, written: u64) -> TransformStep {
        TransformStep {
            status: TransformStatus::Done,
            read,
            written,
        }
    }
}

// std/io.blood
#[cfg(test)]
impl TransformStep {
    /// A halted transform step stopped at invalid input byte `read` after emitting `written` bytes.
    #[inline]
    pub fn invalid_input(read: u64, written: u64) -> TransformStep {
        TransformStep {
            status: TransformStatus::InvalidInput,
            read,
            written,
        }
    }
}

// std/io.blood
#[cfg(test)]
impl TransformStep {
    /// A paused transform step whose trailing source bytes form an incomplete input sequence.
    #[inline]
    pub fn need_more_input(read: u64, written: u64) -> TransformStep {
        TransformStep {
            status: TransformStatus::NeedMoreInput,
            read,
            written,
        }
    }
}

// std/io.blood
#[cfg(test)]
impl TransformStep {
    /// Whether `step` completed cleanly with [[std.io.TransformStatus.Done]].
    #[inline]
    pub fn is_done(self) -> bool {
        matches!(self.status, TransformStatus::Done)
    }
}
