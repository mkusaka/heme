//! Translated from `std.test.MemFs`.
pub use crate::made::types::*;
use crate::test::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/memfs.blood
impl MemFs {
    pub fn create_dir(&mut self, path: &str) -> Result<(), IoError> {
        rt::sim::mem_tree_create_dir(&mut self.tree, path)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn exchange(&mut self, from: &str, to: &str) -> Result<(), IoError> {
        rt::sim::mem_tree_exchange(&mut self.tree, from, to)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn exists(&self, path: &str) -> Result<bool, IoError> {
        rt::sim::mem_tree_exists(&self.tree, path)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        rt::sim::mem_tree_list(&self.tree, dir)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn make_dir_all(&mut self, path: &str) -> Result<(), IoError> {
        rt::sim::mem_tree_make_dir_all(&mut self.tree, path)
    }
}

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
impl MemFs {
    pub fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::sim::mem_tree_read(&self.tree, path)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        rt::sim::mem_tree_read_into(&self.tree, path, into)
    }
}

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
impl MemFs {
    pub fn remove(&mut self, path: &str) -> Result<(), IoError> {
        rt::sim::mem_tree_remove(&mut self.tree, path)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn remove_tree(&mut self, path: &str) -> Result<(), IoError> {
        rt::sim::mem_tree_remove_tree(&mut self.tree, path)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), IoError> {
        rt::sim::mem_tree_rename(&mut self.tree, from, to)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::sim::mem_tree_resolve(&self.tree, path)
    }
}

// std/test/memfs.blood
impl MemFs {
    pub fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::sim::mem_tree_stat(&self.tree, path)
    }
}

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
