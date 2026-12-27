//! Translated from `std.perf.HwCounters`.
pub use crate::made::types::*;
use crate::perf::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf.blood
impl HwCounters {
    /// Whether this handle reports any counter: a `PERF_FORMAT_GROUP` leader, a Darwin rusage probe,
    /// or any of the four descriptors `open` takes. `none`, and a host that refused every descriptor,
    /// answer false; the `open_profile_*` handles are read by `snap_extended`, not `read`.
    pub fn available(&self) -> bool {
        self.darwin_fp != 0
            || self.fd_inst >= 0
            || self.fd_cycles >= 0
            || self.fd_branch_misses >= 0
            || self.fd_cache_misses >= 0
    }
}

// std/perf.blood
impl HwCounters {
    /// Closes all open counter descriptors, consuming the linear handle.
    pub fn close(self) {
        match self {
            HwCounters {
                fd_inst,
                fd_cycles,
                fd_branch_misses,
                fd_cache_misses,
                slot_cycles: _,
                slot_branch_misses: _,
                slot_cache_misses: _,
                group_count: _,
                darwin_fp: _,
                fd_stlf,
                fd_l1d_misses,
                fd_dtlb_misses,
                fd_llc_misses,
                fd_fe_stalls,
                fd_be_stalls,
                be_dispatch_width: _,
                self_budget_fds,
            } => {
                rt::perf::perf_close_raw(fd_be_stalls);
                rt::perf::perf_close_raw(fd_fe_stalls);
                rt::perf::perf_close_raw(fd_llc_misses);
                rt::perf::perf_close_raw(fd_dtlb_misses);
                rt::perf::perf_close_raw(fd_l1d_misses);
                rt::perf::perf_close_raw(fd_stlf);
                rt::perf::perf_close_raw(fd_cache_misses);
                rt::perf::perf_close_raw(fd_branch_misses);
                rt::perf::perf_close_raw(fd_cycles);
                rt::perf::perf_close_raw(fd_inst);
                if self_budget_fds > 0 {
                    rt::rt::perf_self_fd_release(self_budget_fds as u32);
                }
            }
        }
    }
}

// std/perf.blood
impl HwCounters {
    /// An inactive `HwCounters` handle holding zero OS descriptors; every `read` returns all `None`.
    pub fn none() -> HwCounters {
        HwCounters {
            fd_inst: -1,
            fd_cycles: -1,
            fd_branch_misses: -1,
            fd_cache_misses: -1,
            slot_cycles: rt::perf::SLOT_NONE,
            slot_branch_misses: rt::perf::SLOT_NONE,
            slot_cache_misses: rt::perf::SLOT_NONE,
            group_count: 0,
            darwin_fp: 0,
            fd_stlf: -1,
            fd_l1d_misses: -1,
            fd_dtlb_misses: -1,
            fd_llc_misses: -1,
            fd_fe_stalls: -1,
            fd_be_stalls: -1,
            be_dispatch_width: 0,
            self_budget_fds: 0,
        }
    }
}

// std/perf.blood
impl HwCounters {
    /// Opens the 3-counter core inherited bank (`instructions`, `cycles`, `branch_misses`) with
    /// `time_enabled / time_running` scaling. Capping active inherited fds at 3 avoids a Linux 6.12
    /// KVM Zen 4 vPMU bug where `inherit=1` PMC slot >= 3 silently reads 0 across child exec. Charges
    /// its three descriptors against the process-wide self-PMU budget; `close` releases them.
    /// Returns an inactive `HwCounters.none()` when the active `std.sys.Process` layer is not
    /// [[std.sys.SystemProcess]].
    pub fn open_profile_core() -> HwCounters {
        if !rt::sys::allows_native_spawn() {
            return rt::HwCounters::none();
        }
        if !cfg!(target_os = "linux") {
            return rt::HwCounters::none();
        }
        if !rt::rt::perf_self_fd_try_acquire(3) {
            return rt::HwCounters::none();
        }
        let fl: u64 = rt::perf::PERF_ATTR_EXCLUDE_KERNEL_HV | rt::perf::PERF_ATTR_INHERIT;
        let fd_inst: i32 = rt::perf::perf_open_typed(
            rt::perf::PERF_TYPE_HARDWARE,
            rt::perf::PERF_COUNT_HW_INSTRUCTIONS,
            -1,
            rt::perf::PERF_FORMAT_SCALED,
            fl,
        );
        let fd_cycles: i32 = rt::perf::perf_open_typed(
            rt::perf::PERF_TYPE_HARDWARE,
            rt::perf::PERF_COUNT_HW_CPU_CYCLES,
            -1,
            rt::perf::PERF_FORMAT_SCALED,
            fl,
        );
        let fd_branch: i32 = rt::perf::perf_open_typed(
            rt::perf::PERF_TYPE_HARDWARE,
            rt::perf::PERF_COUNT_HW_BRANCH_MISSES,
            -1,
            rt::perf::PERF_FORMAT_SCALED,
            fl,
        );
        let opened: u8 = (if fd_inst >= 0 { 1 } else { 0 })
            + (if fd_cycles >= 0 { 1 } else { 0 })
            + (if fd_branch >= 0 { 1 } else { 0 });
        HwCounters {
            fd_inst,
            fd_cycles,
            fd_branch_misses: fd_branch,
            fd_cache_misses: -1,
            slot_cycles: rt::perf::SLOT_NONE,
            slot_branch_misses: rt::perf::SLOT_NONE,
            slot_cache_misses: rt::perf::SLOT_NONE,
            group_count: 0,
            darwin_fp: 0,
            self_budget_fds: rt::perf::perf_self_fd_settle(3, opened),
            fd_stlf: -1,
            fd_l1d_misses: -1,
            fd_dtlb_misses: -1,
            fd_llc_misses: -1,
            fd_fe_stalls: -1,
            fd_be_stalls: -1,
            be_dispatch_width: 0,
        }
    }
}

// std/perf.blood
impl HwCounters {
    /// Captures raw `(value, time_enabled, time_running)` readings from a profile counter handle.
    pub fn snap_extended(&self) -> HwExtSnap {
        rt::HwExtSnap::from_fds(
            self.fd_inst,
            self.fd_cycles,
            self.fd_branch_misses,
            self.fd_cache_misses,
            self.fd_l1d_misses,
            self.fd_dtlb_misses,
            self.fd_llc_misses,
            self.fd_fe_stalls,
            self.fd_be_stalls,
            self.fd_stlf,
            self.be_dispatch_width,
        )
    }
}
