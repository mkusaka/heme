//! Translated from `std.sys.SigpipeGuard`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/signals.blood
impl SigpipeGuard {
    /// Whether this guard belongs to a `SIG_IGN` installed by `ignore_sigpipe_scoped` (rather than an
    /// inherited `SIG_IGN`, a non-native `Process` layer, or a Windows/WASM no-op). [[std.sys.WatchedSpawn]]
    /// resets `SIGPIPE` to `SIG_DFL` in children while an owning guard is live; callers may also pass
    /// this to `SpawnOptions.reset_sigpipe`.
    pub fn owned(&self) -> bool {
        self.is_owned
    }
}

// std/sys/signals/sigpipe.blood
impl SigpipeGuard {
    /// Restores `g` like [[std.sys.SigpipeGuard.restore]], then sends `SIGPIPE` to this process through `std.sys.Process`,
    /// ignoring delivery errors; dies only if the restored disposition is the default and the signal is unblocked.
    /// Returns when SIGPIPE stays ignored (inherited ignore, another live guard, permanent `Process.ignore_sigpipe()`),
    /// when a handler catches it, it is blocked, delivery fails, or `g` is inactive (Windows, Wasm, non-native layer).
    pub fn reraise(self) {
        let active: bool = self.active;
        rt::SigpipeGuard::restore(self);
        if !active {
            return;
        }
        let _ = match 'try_1: {
            match rt::sys::process::kill(rt::sys::process::pid() as u64, rt::sys::SIGPIPE) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(Errno { .. }) => false,
        };
    }
}

// std/sys/signals/sigpipe.blood
impl SigpipeGuard {
    /// Consumes `g`, decrementing the `SIGPIPE` refcount and restoring the full saved `sigaction` on
    /// the `1 -> 0` transition when `owned` is true and our `SIG_IGN` is still installed.
    pub fn restore(self) {
        let SigpipeGuard {
            active,
            is_owned: _,
        } = self;
        if !active {
            return;
        }
        let tbl: u64 = rt::sys::sig_table_get();
        rt::sys::sig_table_lock(tbl);
        'defer_1: {
            let count: u32 = rt::sys::sigpipe_count_get(tbl);
            if count == 0 {
                break 'defer_1;
            }
            rt::sys::sigpipe_count_set(tbl, count - 1);
            if count == 1 {
                let owned: bool = rt::sys::sigpipe_owned_get(tbl);
                rt::sys::sigpipe_owned_set(tbl, false);
                if owned {
                    if cfg!(target_os = "macos") {
                        let mut cur: DarwinSigaction = DarwinSigaction {
                            handler: 0,
                            mask: 0,
                            flags: 0,
                        };
                        if rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, None, &mut cur) == 0
                            && cur.handler == rt::os::SIG_IGN
                            && cur.mask == 0
                            && cur.flags == 0
                        {
                            let prev: DarwinSigaction = rt::sys::sigpipe_saved_darwin_get(tbl);
                            let mut dummy: DarwinSigaction = DarwinSigaction {
                                handler: 0,
                                mask: 0,
                                flags: 0,
                            };
                            let _ = rt::sys::darwin_sigaction_retry(
                                rt::sys::SIGPIPE,
                                Some(prev),
                                &mut dummy,
                            );
                        }
                    } else if cfg!(target_os = "linux") {
                        let mut cur: LinuxSigaction = LinuxSigaction {
                            handler: 0,
                            mask: [0u64; 16],
                            flags: 0,
                            pad: 0,
                            restorer: 0,
                        };
                        // Mask Linux SA_RESTORER (0x0400_0000), which glibc sets even for SIG_IGN, and
                        // compare word 0 of sa_mask (Linux rt_sigaction writes 8 bytes for signals
                        // 1..=64 and leaves glibc's trailing padding words untouched).
                        // Mask Linux SA_RESTORER (0x0400_0000), which glibc sets even for SIG_IGN, and
                        // compare word 0 of sa_mask (Linux rt_sigaction writes 8 bytes for signals
                        // 1..=64 and leaves glibc's trailing padding words untouched).
                        if rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, None, &mut cur) == 0
                            && cur.handler == rt::os::SIG_IGN
                            && cur.mask[0] == 0
                            && (cur.flags as u32 & (!0x0400_0000)) == 0
                        {
                            let prev: LinuxSigaction = rt::sys::sigpipe_saved_linux_get(tbl);
                            let mut dummy: LinuxSigaction = LinuxSigaction {
                                handler: 0,
                                mask: [0u64; 16],
                                flags: 0,
                                pad: 0,
                                restorer: 0,
                            };
                            let _ = rt::sys::linux_sigaction_retry(
                                rt::sys::SIGPIPE,
                                Some(prev),
                                &mut dummy,
                            );
                        }
                    }
                }
            }
        };
        rt::sys::sig_table_unlock(tbl);
    }
}
