//! Translated from `std.sys.WatchedSpawn`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/signals.blood
impl WatchedSpawn {
    /// Locks the signal table and answers what a child spawned before [[std.sys.WatchedSpawn.release]]
    /// must not inherit from the watchers and [[std.sys.SigpipeGuard]] guards open now: the Darwin
    /// watcher dispositions, any owning scoped `SIGPIPE` ignore (Linux and Darwin), and the Linux
    /// masks the open watchers installed. Each host answers from one pass under `SIG_TBL_LOCK`: the
    /// Darwin walk reads the per-signal counts and saved handlers, while the Linux one reads the
    /// live-watcher and deferred-slot counts, flushing any eligible deferred unblocks for the calling
    /// thread and reporting both still-deferred and flushed bits in `unblock`.
    pub fn hold() -> WatchedSpawn {
        let tbl: u64 = rt::sys::sig_table_get();
        let tid: u64 = if cfg!(target_os = "linux") {
            rt::sys::linux_tid_lookup(tbl)
        } else {
            0
        };
        rt::sys::sig_table_lock(tbl);
        let mut sigdef: u64 = 0;
        let unblock: u64 = if cfg!(target_os = "linux") {
            let paid: u8 = if tid != 0 {
                rt::sys::linux_flush_deferred_locked(tbl, tid, 0)
            } else {
                0
            };
            rt::sys::linux_spawn_unblock_mask(tbl, tid) | rt::sys::signal_set_word(paid)
        } else {
            0
        };
        if cfg!(target_os = "macos") {
            for i in 0..rt::sys::WATCHED_BITS {
                if rt::sys::sig_count_get(tbl, i) > 0
                    && rt::sys::sig_saved_darwin_get(tbl, i).handler != rt::os::SIG_IGN
                {
                    sigdef = sigdef | (1u64 << (rt::sys::signal_number_at(i) - 1) as u64);
                }
            }
        }
        if (cfg!(target_os = "macos") || cfg!(target_os = "linux"))
            && rt::sys::sigpipe_count_get(tbl) > 0
            && rt::sys::sigpipe_owned_get(tbl)
        {
            sigdef = sigdef | (1u64 << (rt::sys::SIGPIPE - 1) as u64);
        }
        WatchedSpawn {
            tbl,
            sigdef,
            unblock,
        }
    }
}

// std/sys/signals.blood
impl WatchedSpawn {
    /// Spends `held` and unlocks the signal table [[std.sys.WatchedSpawn.hold]] locked.
    pub fn release(self) {
        match &self {
            WatchedSpawn {
                tbl,
                sigdef,
                unblock,
            } => {
                let _ = *sigdef;
                let _ = *unblock;
                rt::sys::sig_table_unlock(*tbl);
            }
        }
    }
}
