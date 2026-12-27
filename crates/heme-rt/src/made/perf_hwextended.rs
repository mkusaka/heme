//! Translated from `std.perf.HwExtended`.
pub use crate::made::types::*;
use crate::perf::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf.blood
impl HwExtended {
    /// Per-counter `time_enabled / time_running`-scaled delta `after - before`.
    /// `time_enabled` and `time_running` report the lowest-residency (`dr / de`) non-regressing
    /// counter delta with `de > 0` (including unscheduled counters with `dr == 0`), or `Option.None`
    /// when no counter advanced `time_enabled`.
    /// Each counter clamps `dr` to `de` (`dr <= de`) before comparing residency, matching
    /// `scale_perf_delta` and `bbench --ingest-jsonl`. For residency helpers, `enabled == 0` yields
    /// `mux_residency_pct = None` and `is_full_mux = false`, and `(None, None)` yields
    /// `is_full_mux = false`.
    pub fn diff(after: HwExtSnap, before: HwExtSnap) -> HwExtended {
        let pairs: [(Option<PerfScaledCount>, Option<PerfScaledCount>); 10] = [
            (after.instructions, before.instructions),
            (after.cycles, before.cycles),
            (after.branch_misses, before.branch_misses),
            (after.cache_misses, before.cache_misses),
            (after.l1d_misses, before.l1d_misses),
            (after.dtlb_misses, before.dtlb_misses),
            (after.llc_misses, before.llc_misses),
            (after.fe_stalls, before.fe_stalls),
            (after.be_stall_slots, before.be_stall_slots),
            (after.stlf_stalls, before.stlf_stalls),
        ];
        let mut worst: Option<(u64, u64)> = None;
        for i in 0u64..10 {
            match pairs[i as usize] {
                (Some(a), Some(b)) => {
                    if a.value >= b.value
                        && a.time_enabled >= b.time_enabled
                        && a.time_running >= b.time_running
                    {
                        let de: u64 = a.time_enabled - b.time_enabled;
                        let raw_dr: u64 = a.time_running - b.time_running;
                        let dr: u64 = if raw_dr > de { de } else { raw_dr };
                        if de > 0 {
                            worst = match worst {
                                None => Some((de, dr)),
                                Some((be, br)) => {
                                    let lhs: rt::u64_::Wide = rt::u64_::mul_wide(dr, be);
                                    let rhs: rt::u64_::Wide = rt::u64_::mul_wide(br, de);
                                    if lhs.hi < rhs.hi || (lhs.hi == rhs.hi && lhs.lo < rhs.lo) {
                                        Some((de, dr))
                                    } else {
                                        Some((be, br))
                                    }
                                }
                            };
                        }
                    }
                }
                _ => {}
            }
        }
        let (time_enabled, time_running) = match worst {
            Some((e, r)) => (Some(e), Some(r)),
            None => (None, None),
        };
        HwExtended {
            instructions: rt::perf::scale_perf_delta(after.instructions, before.instructions),
            cycles: rt::perf::scale_perf_delta(after.cycles, before.cycles),
            branch_misses: rt::perf::scale_perf_delta(after.branch_misses, before.branch_misses),
            cache_misses: rt::perf::scale_perf_delta(after.cache_misses, before.cache_misses),
            l1d_misses: rt::perf::scale_perf_delta(after.l1d_misses, before.l1d_misses),
            dtlb_misses: rt::perf::scale_perf_delta(after.dtlb_misses, before.dtlb_misses),
            llc_misses: rt::perf::scale_perf_delta(after.llc_misses, before.llc_misses),
            fe_stalls: rt::perf::scale_perf_delta(after.fe_stalls, before.fe_stalls),
            be_stall_slots: rt::perf::scale_perf_delta(after.be_stall_slots, before.be_stall_slots),
            stlf_stalls: rt::perf::scale_perf_delta(after.stlf_stalls, before.stlf_stalls),
            be_dispatch_width: after.be_dispatch_width,
            time_enabled,
            time_running,
        }
    }
}
