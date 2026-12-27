//! Translated from `std.sys.IoError`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/host.blood
impl IoError {
    /// `e` labelled with `label` when it names no path yet, so a stream or file the caller asked
    /// about is named at the boundary while an error that already says where it failed keeps its
    /// path.
    pub fn with_path(&self, label: &str) -> IoError {
        IoError {
            kind: self.kind,
            path: if !self.path.is_empty() {
                self.path.clone()
            } else {
                rt::owned(&label)
            },
        }
    }
}

// std/sys/host.blood
#[cfg(test)]
impl IoError {
    /// True when `e` failed with an interrupted system call (`IoKind.Other { code: std.os.EINTR }`).
    #[inline]
    pub fn is_interrupted(&self) -> bool {
        self.kind.is_interrupted()
    }
}
