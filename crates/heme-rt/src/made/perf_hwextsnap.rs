//! Translated from `std.perf.HwExtSnap`.
pub use crate::made::types::*;
use crate::perf::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf.blood
impl HwExtSnap {
    /// Captures raw `(value, time_enabled, time_running)` readings from a handle opened with
    /// `open_profile_core` or `open_profile_aux`.
    pub(crate) fn from_fds(
        fi: i32,
        fc: i32,
        fb: i32,
        fcm: i32,
        fl1: i32,
        fdt: i32,
        fll: i32,
        ffe: i32,
        fbe: i32,
        fst: i32,
        w: u8,
    ) -> HwExtSnap {
        HwExtSnap {
            instructions: rt::perf::perf_read_scaled_opt(fi),
            cycles: rt::perf::perf_read_scaled_opt(fc),
            branch_misses: rt::perf::perf_read_scaled_opt(fb),
            cache_misses: rt::perf::perf_read_scaled_opt(fcm),
            l1d_misses: rt::perf::perf_read_scaled_opt(fl1),
            dtlb_misses: rt::perf::perf_read_scaled_opt(fdt),
            llc_misses: rt::perf::perf_read_scaled_opt(fll),
            fe_stalls: rt::perf::perf_read_scaled_opt(ffe),
            be_stall_slots: rt::perf::perf_read_scaled_opt(fbe),
            stlf_stalls: rt::perf::perf_read_scaled_opt(fst),
            be_dispatch_width: w,
        }
    }
}
