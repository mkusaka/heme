//! Translated from `std.sys.AtomicCommitError`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs.blood
impl AtomicCommitError {
    /// Unwraps the underlying [[std.sys.IoError]], discarding which commit stage failed.
    pub fn into_io_error(self) -> IoError {
        match self {
            AtomicCommitError::Sync(error) => error,
            AtomicCommitError::Close(error) => error,
            AtomicCommitError::Rename(error) => error,
            AtomicCommitError::SyncDir(error) => error,
        }
    }
}

// std/sys/fs.blood
#[cfg(test)]
impl AtomicCommitError {
    /// Whether `rename` already replaced the target before the failure (`true` only for `SyncDir`).
    pub fn is_published(&self) -> bool {
        matches!(self, AtomicCommitError::SyncDir(..))
    }
}
