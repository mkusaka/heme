//! Translated from `std.sys.fs_os_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn raw_os_join(dir: &str, leaf: &[u8]) -> OsPath {
    let mut b: Bytes = Bytes::with_capacity(dir.len() + 1 + leaf.len());
    rt::push_bytes(&mut b, dir.as_bytes());
    rt::push_byte(&mut b, b'/');
    rt::push_bytes(&mut b, leaf);
    rt::OsPath::from_bytes(&b)
}

// std/sys/fs/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn make_seeded_symlink_fs() -> rt::made::types::SimFs {
    let mut init: rt::made::types::SimFs = rt::sim::sim_fs(SimFsFaults {
        eio_at: 0,
        space: 0,
        eintr_mask: 0,
        read_eio_at: 0,
        meta_eio_at: 0,
        short_write_at: 0,
        drop_dirty_on_sync_eio: false,
        ordered_volatile: false,
        subsector_tear: false,
    });
    let _ = rt::sim::mem_tree_create_dir(&mut init.live, "/real_dir").ok();
    let _ = rt::sim::mem_tree_symlink(&mut init.live, "/sym_dir", "/real_dir").ok();
    init
}
