//! Translated from `std.sys.Stat`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs.blood
impl Stat {
    /// An all-zero file number is unavailable, even on a known device. Device zero is
    /// legitimate (including in-memory filesystems). Two absent identities never prove aliasing.
    pub fn file_id(self) -> Option<FileId> {
        if self.inode == 0 && self.inode_hi == 0 {
            return None;
        }
        Some(FileId {
            dev: self.dev,
            low: self.inode,
            high: self.inode_hi,
        })
    }
}
