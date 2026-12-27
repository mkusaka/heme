//! Translated from `std.test.MemFs`.
pub use crate::made::types::*;
use crate::test::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {
    pub fn exchange(&mut self, from: &str, to: &str) -> Result<(), IoError> {
        rt::sim::mem_tree_exchange(&mut self.tree, from, to)
    }
}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {
    /// A fresh `MemFs` with `/` and `.` directories and no files.
    pub fn new() -> rt::made::types::MemFs {
        MemFs {
            tree: rt::sim::mem_tree(),
        }
    }
}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {
    pub fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::sim::mem_tree_read_link(&self.tree, path)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        rt::sim::mem_tree_read_text(&self.tree, path)
    }
}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {}

// std/test/memfs.blood
impl MemFs {
    pub fn symlink(&mut self, link_path: &str, target: &str) -> Result<(), IoError> {
        rt::sim::mem_tree_symlink(&mut self.tree, link_path, target)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn write(&mut self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sim::mem_tree_write(&mut self.tree, path, bytes)
    }
}
