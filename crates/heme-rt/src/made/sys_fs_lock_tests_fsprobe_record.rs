//! Translated from `std.sys.fs_lock_tests.FsProbe.Record`.
pub use crate::made::types::*;
use crate::sys::fs_lock_tests::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
impl Record {
    pub(crate) fn assert_closed_without_unlock(&self) {
        assert_eq!(self.open_calls, 1);
        assert_eq!(self.unlock_calls, 0);
        assert_eq!(self.close_calls, 1);
        assert!(self.last_opened_fd.is_some());
        assert!(self.last_closed_fd == self.last_opened_fd);
    }
}

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
impl Record {
    pub(crate) fn empty() -> Record {
        Record {
            open_calls: 0,
            stat_calls: 0,
            lock_calls: 0,
            unlock_calls: 0,
            close_calls: 0,
            last_path: Str::new(),
            error_path: Str::new(),
            last_how: None,
            last_mode: None,
            last_opened_fd: None,
            last_closed_fd: None,
            open_error: None,
            unlock_error: None,
            stat_fault: StatFault::PassThrough,
            lock_fault: LockFault::PassThrough,
        }
    }
}
