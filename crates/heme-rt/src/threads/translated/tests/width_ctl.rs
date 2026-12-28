use crate::threads::translated::os;
#[allow(unused_imports)]
use crate::threads::translated::tests::shim3::{cgroup_fifo_sys, rt, *};
use crate::threads::translated::*;
use crate::threads::translated::{BlockKind, BlockToken};

/// A scripted host: cumulative counters plus the knobs a tape turns.
#[derive(Debug)]
pub struct WctHost {
    pub now_ns: u64,
    pub proc_cpu_ns: u64,
    pub nr_periods: u64,
    pub nr_throttled: u64,
    pub throttled_us: u64,
    pub logical: u32,
    pub quota_us: u64,
    pub period_us: u64,
    /// Offset of the CFS period boundaries from time zero.
    pub phase_ns: u64,
    pub steal_pm: u32,
    pub psi_bp: u32,
    pub mem_high: bool,
    pub jobserver: u32,
    /// Whether the kernel reports `nr_periods` (otherwise the controller falls back to wall time).
    pub count_periods: bool,
    /// An outside cap on usable CPU in milli-CPUs (`0` is none).
    pub cpu_cap_pm: u64,
}

/// How much runnable work the tape offers each epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WctLoad {
    /// Every applied slot busy, plus `extra_pm` milli-CPUs of work outside the pool.
    Saturated(u64),
    /// A fixed demand in milli-CPUs.
    Fixed(u64),
}

pub fn wct_snap(h: &WctHost) -> TelemetrySnapshot {
    TelemetrySnapshot {
        now_ns: h.now_ns,
        logical_cpus: h.logical,
        perf_cpus: h.logical,
        quota_us: h.quota_us,
        period_us: h.period_us,
        nr_periods: h.nr_periods,
        nr_throttled: h.nr_throttled,
        throttled_us: h.throttled_us,
        psi_some_avg10_bp: h.psi_bp,
        proc_cpu_ns: h.proc_cpu_ns,
        cpu_steal_pm: h.steal_pm,
        mem_pressure_high: h.mem_high,
        jobserver_ceiling: h.jobserver,
        pids_max: 0,
        pids_current: 0,
        cpu_total_ticks: 0,
        cpu_steal_ticks: 0,
    }
}

/// Runs `dt_ns` of wall time with `demand_pm` milli-CPUs runnable: CFS boundaries crossed charge
/// the throttle of demand above quota, and steal takes its share of the CPU that ran.
pub fn wct_advance(h: &mut WctHost, dt_ns: u64, demand_pm: u64) {
    let mut cap_pm = h.logical as u64 * 1000;
    if h.cpu_cap_pm > 0 && h.cpu_cap_pm < cap_pm {
        cap_pm = h.cpu_cap_pm;
    }
    let mut used_pm = if demand_pm < cap_pm {
        demand_pm
    } else {
        cap_pm
    };
    if h.quota_us > 0 {
        let p_ns = h.period_us * 1000;
        let q_pm = h.quota_us * 1000 / h.period_us;
        let k = (h.now_ns + dt_ns - h.phase_ns) / p_ns - (h.now_ns - h.phase_ns) / p_ns;
        if used_pm > q_pm {
            h.throttled_us += k * ((used_pm - q_pm) * h.period_us / 1000);
            h.nr_throttled += k;
            used_pm = q_pm;
        }
        if h.count_periods {
            h.nr_periods += k;
        }
    }
    let ran_pm = used_pm * (1000 - h.steal_pm as u64) / 1000;
    h.proc_cpu_ns += ran_pm * dt_ns / 1000;
    h.now_ns += dt_ns;
}

/// One closed-loop epoch: the host runs `last`'s applied width for `last`'s delay, then the
/// controller steps on the new snapshot.
pub fn wct_epoch(
    c: &mut WidthController,
    h: &mut WctHost,
    obs: CtlObs,
    load: WctLoad,
    last: CtlDecision,
) -> CtlDecision {
    let demand = match load {
        WctLoad::Saturated(extra_pm) => last.applied_target as u64 * 1000 + extra_pm,
        WctLoad::Fixed(pm) => pm,
    };
    wct_advance(h, last.next_epoch_ns, demand);
    c.step(&wct_snap(h), obs)
}

pub fn wct_active() -> CtlConfig {
    CtlConfig {
        mode: CtlMode::Active,
        epoch_base_ns: 230_000_000,
        epoch_jitter_ns: 23_000_000,
        wake_lag_codel_ns: 2_000_000,
        keep_warm_floor: true,
        steal_shrink_pm: 100,
        throttle_excess_pm: 100,
        psi_shrink_bp: 1500,
        probe_gain_num: 500,
        cooldown_epochs: 3,
        max_slots: 256,
    }
}

/// Resizes over `epochs` saturated epochs under `quota_us` on a 16-CPU host at CFS phase
/// `phase_ns`, or `999` when the first step missed `want` or a step exceeded it.
pub fn wct_quota_resizes_period(
    quota_us: u64,
    period_us: u64,
    want: u32,
    phase_ns: u64,
    count_periods: bool,
    extra_pm: u64,
    epochs: u32,
) -> u32 {
    let mut c = WidthController::new(wct_active(), 0x5eed + phase_ns);
    let mut h = WctHost {
        logical: 16,
        quota_us,
        period_us,
        phase_ns,
        count_periods,
        now_ns: 1_000_000_000,
        proc_cpu_ns: 0,
        nr_periods: 0,
        nr_throttled: 0,
        throttled_us: 0,
        steal_pm: 0,
        psi_bp: 0,
        mem_high: false,
        jobserver: 0,
        cpu_cap_pm: 0,
    };
    let obs = CtlObs {
        has_any_backlog: true,
        mutex_contended: false,
        codel_min_wake_lag_ns: 0,
        tasks_completed: 0,
    };
    let mut d = c.step(&wct_snap(&h), obs);
    if d.applied_target != want || d.p_eff_int != want {
        return 999;
    }
    let mut resizes: u32 = 0;
    for _ in 0..epochs {
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(extra_pm), d);
        if d.resized {
            resizes += 1;
        }
        if d.recommended_target > want {
            return 999;
        }
    }
    resizes
}

pub fn wct_quota_resizes(
    quota_us: u64,
    want: u32,
    phase_ns: u64,
    count_periods: bool,
    extra_pm: u64,
    epochs: u32,
) -> u32 {
    wct_quota_resizes_period(
        quota_us,
        100_000,
        want,
        phase_ns,
        count_periods,
        extra_pm,
        epochs,
    )
}

/// Drains `cpus` slots with `steal_pm` steal, then clears it and counts epochs until the target
/// is back at `cpus`: `(drained_to, epochs_to_recover, probes_rejected)`.
pub fn wct_recover(cpus: u32, steal_pm: u32) -> (u32, u32, u32) {
    let mut c = WidthController::new(wct_active(), 7);
    let mut h = WctHost {
        logical: cpus,
        steal_pm,
        now_ns: 1_000_000_000,
        proc_cpu_ns: 0,
        nr_periods: 0,
        nr_throttled: 0,
        throttled_us: 0,
        quota_us: 0,
        period_us: 100_000,
        phase_ns: 0,
        psi_bp: 0,
        mem_high: false,
        jobserver: 0,
        count_periods: true,
        cpu_cap_pm: 0,
    };
    let obs = CtlObs {
        has_any_backlog: true,
        mutex_contended: false,
        codel_min_wake_lag_ns: 0,
        tasks_completed: 0,
    };
    let mut d = c.step(&wct_snap(&h), obs);
    for _ in 0u32..6 {
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
    }
    let drained = d.recommended_target;
    h.steal_pm = 0;
    let mut rejected: u32 = 0;
    let took: u32 = 'find_3: {
        for e in 0u32..80 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            if d.reason == CtlReason::ProbeRejected {
                rejected += 1;
            }
            if d.recommended_target > cpus {
                break 'find_3 999;
            }
            if d.recommended_target == cpus && d.phase != CtlPhase::ProbeUp {
                break 'find_3 e + 1;
            }
        }
        999
    };
    (drained, took, rejected)
}

#[test]
fn cold_start_answers_p_eff_int_on_the_first_step_with_zero_ramp() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 1);
        let d = c.step(
            &wct_snap(&WctHost {
                logical: 16,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            CtlObs {
                has_any_backlog: false,
                mutex_contended: false,
                codel_min_wake_lag_ns: 0,
                tasks_completed: 0,
            },
        );
        assert!(d.reason == CtlReason::Init && !d.resized);
        assert!(
            d.applied_target == 16
                && d.recommended_target == 16
                && d.p_eff_int == 16
                && d.c_eff_pm == 16000
        );
        let mut q = WidthController::new(CtlConfig::default(), 1);
        let dq = q.step(
            &wct_snap(&WctHost {
                logical: 16,
                quota_us: 200000,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            CtlObs {
                has_any_backlog: false,
                mutex_contended: false,
                codel_min_wake_lag_ns: 0,
                tasks_completed: 0,
            },
        );
        assert!(dq.applied_target == 2 && dq.recommended_target == 2 && dq.c_eff_pm == 2000);
        let mut f = WidthController::new(CtlConfig::default(), 1);
        let df = f.step(
            &wct_snap(&WctHost {
                logical: 16,
                quota_us: 150000,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            CtlObs {
                has_any_backlog: false,
                mutex_contended: false,
                codel_min_wake_lag_ns: 0,
                tasks_completed: 0,
            },
        );
        assert!(df.applied_target == 2 && df.c_eff_pm == 1500);
        Ok(())
    });
}

#[test]
fn a_2_cpu_cpu_max_on_a_16_cpu_host_clamps_at_once_and_resizes_at_most_twice_per_10_s_at_every_cfs_phase()
 {
    rt::testing::check(|| {
        for k in 0u64..10 {
            let phase = k * 10_000_000;
            assert!(wct_quota_resizes(200000, 2, phase, true, 100, 44) <= 2);
            assert!(wct_quota_resizes(200000, 2, phase, false, 100, 44) <= 2);
        }
        // A quota that appears mid-run clamps in the same step.
        let mut c = WidthController::new(wct_active(), 3);
        let mut h = WctHost {
            logical: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 16);
        h.quota_us = 200000;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::EntitlementChanged && d.applied_target == 2 && d.resized);
        // And lifting it follows the entitlement back up.
        h.quota_us = 0;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::EntitlementChanged && d.applied_target == 16);
        Ok(())
    });
}

#[test]
fn fractional_1_5_and_2_3_cpu_quotas_never_oscillate_on_their_natural_throttle() {
    rt::testing::check(|| {
        for k in 0u64..10 {
            let phase = k * 10_000_000 + 3_000_000;
            assert_eq!(wct_quota_resizes(150000, 2, phase, true, 0, 40), 0);
            assert_eq!(wct_quota_resizes(230000, 3, phase, true, 0, 40), 0);
            assert_eq!(wct_quota_resizes(150000, 2, phase, false, 0, 40), 0);
            assert_eq!(wct_quota_resizes(230000, 3, phase, false, 0, 40), 0);
        }
        Ok(())
    });
}

#[test]
fn a_2_3_cpu_quota_drained_by_psi_probes_back_to_3_without_rejecting_on_300_milli_cpus_of_headroom()
{
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 97);
        let mut h = WctHost {
            logical: 16,
            quota_us: 230000,
            psi_bp: 5000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(d.applied_target == 3 && d.c_eff_pm == 2300 && d.p_eff_int == 3);
        let drained = 'find_7: {
            for e in 0u32..8 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
                if d.resized {
                    break 'find_7 e + 1;
                }
            }
            0
        };
        assert!(drained >= 2 && d.applied_target == 2 && d.reason == CtlReason::PsiPressure);
        h.psi_bp = 0;
        let mut rejected: u32 = 0;
        let mut accepted: u32 = 0;
        let landed = 'find_9: {
            for e in 0u32..20 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
                if d.reason == CtlReason::ProbeRejected {
                    rejected += 1;
                }
                if d.reason == CtlReason::ProbeAccepted {
                    accepted += 1;
                }
                if d.applied_target == 3 && d.phase != CtlPhase::ProbeUp {
                    break 'find_9 e + 1;
                }
            }
            0
        };
        assert!(rejected == 0 && accepted >= 1 && landed >= 1);
        assert_eq!(d.applied_target, 3);
        for _ in 0u32..12 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target == 3 && !d.resized && d.reason != CtlReason::ProbeRejected);
        }
        Ok(())
    });
}

#[test]
fn one_throttle_spike_under_the_wall_time_fallback_never_strikes_twice() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 47);
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let base = WctHost {
            logical: 16,
            quota_us: 400000,
            count_periods: false,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&base), obs);
        assert_eq!(d.applied_target, 4);
        let spikes = [0u64, 230000, 920, 0, 0];
        let mut now = base.now_ns;
        let mut thr: u64 = 0;
        let mut cpu: u64 = 0;
        for &s in spikes.iter() {
            now += 230_000_000;
            thr += s;
            cpu += 4 * 230_000_000;
            d = c.step(
                &wct_snap(&WctHost {
                    logical: 16,
                    quota_us: 400000,
                    count_periods: false,
                    now_ns: now,
                    throttled_us: thr,
                    proc_cpu_ns: cpu,
                    nr_periods: 0,
                    nr_throttled: 0,
                    period_us: 100_000,
                    phase_ns: 0,
                    steal_pm: 0,
                    psi_bp: 0,
                    mem_high: false,
                    jobserver: 0,
                    cpu_cap_pm: 0,
                }),
                obs,
            );
            assert!(d.applied_target == 4 && !d.resized);
        }
        Ok(())
    });
}

#[test]
fn sustained_throttle_under_a_1_s_cfs_period_sheds_across_epochs_without_a_boundary() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 67);
        let mut h = WctHost {
            logical: 16,
            quota_us: 4000000,
            period_us: 1000000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 4);
        let shed = 'find_13: {
            for e in 0u32..14 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(2000), d);
                if d.resized {
                    break 'find_13 e + 1;
                }
            }
            0
        };
        assert!(shed >= 2 && d.applied_target == 3 && d.reason == CtlReason::CfsThrottle);
        Ok(())
    });
}

#[test]
fn t_1_s_cfs_period_without_period_counts_still_sheds_on_sustained_throttle() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 67);
        let mut h = WctHost {
            logical: 16,
            quota_us: 4000000,
            period_us: 1000000,
            count_periods: false,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 4);
        let shed = 'find_15: {
            for e in 0u32..20 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(2000), d);
                if d.resized {
                    break 'find_15 e + 1;
                }
            }
            0
        };
        assert!(shed >= 2 && d.applied_target == 3 && d.reason == CtlReason::CfsThrottle);
        Ok(())
    });
}

#[test]
fn wall_time_fallback_clears_cfs_throttle_strikes_after_a_full_clean_period() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 79);
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut h = WctHost {
            logical: 16,
            quota_us: 4000000,
            period_us: 1000000,
            count_periods: false,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 4);
        h.now_ns += 230_000_000;
        h.throttled_us += 2_000_000;
        h.proc_cpu_ns += 4 * 230_000_000;
        d = c.step(&wct_snap(&h), obs);
        assert!(d.reason == CtlReason::CfsThrottle && d.applied_target == 4);
        for _ in 0u32..5 {
            h.now_ns += 230_000_000;
            h.proc_cpu_ns += 4 * 230_000_000;
            d = c.step(&wct_snap(&h), obs);
            assert!(d.applied_target == 4 && d.reason == CtlReason::Steady);
        }
        h.now_ns += 230_000_000;
        h.throttled_us += 2_000_000;
        h.proc_cpu_ns += 4 * 230_000_000;
        d = c.step(&wct_snap(&h), obs);
        assert!(d.reason == CtlReason::CfsThrottle && d.applied_target == 4 && !d.resized);
        Ok(())
    });
}

#[test]
fn isolated_psi_spikes_inside_one_incomplete_cfs_period_decay_on_clean_epochs() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 83);
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut h = WctHost {
            logical: 16,
            quota_us: 4000000,
            period_us: 1000000,
            nr_periods: 1,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 4);
        h.now_ns += 230_000_000;
        h.proc_cpu_ns += 4 * 230_000_000;
        h.psi_bp = 5000;
        d = c.step(&wct_snap(&h), obs);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 4);
        h.now_ns += 230_000_000;
        h.proc_cpu_ns += 4 * 230_000_000;
        h.psi_bp = 0;
        d = c.step(&wct_snap(&h), obs);
        assert!(d.reason == CtlReason::Steady && d.applied_target == 4);
        h.now_ns += 230_000_000;
        h.proc_cpu_ns += 4 * 230_000_000;
        h.psi_bp = 5000;
        d = c.step(&wct_snap(&h), obs);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 4 && !d.resized);
        Ok(())
    });
}

#[test]
fn throttle_beyond_the_quota_s_natural_share_sheds_as_cfsthrottle() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 5);
        let mut h = WctHost {
            logical: 16,
            quota_us: 400000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 4);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(2000), d);
        assert!(d.reason == CtlReason::CfsThrottle && d.applied_target == 4);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(2000), d);
        assert!(
            d.reason == CtlReason::CfsThrottle
                && d.applied_target == 3
                && d.resized
                && d.phase == CtlPhase::Drain
        );
        Ok(())
    });
}

#[test]
fn t_32_and_64_cpu_hosts_recover_above_w_20_through_the_1_w_scaled_cpu_gain() {
    rt::testing::check(|| {
        let (d32, t32, r32) = wct_recover(32, 250);
        assert_eq!(d32, 24);
        assert!(t32 <= 20 && r32 == 0);
        let (d64, t64, r64) = wct_recover(64, 250);
        assert_eq!(d64, 48);
        assert!(t64 <= 30 && r64 == 0);
        Ok(())
    });
}

#[test]
fn t_40_vm_steal_sheds_to_the_stolen_share_holds_there_and_hands_back_unused_leases() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 9);
        let mut h = WctHost {
            logical: 16,
            steal_pm: 400,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(d.applied_target == 16 && d.unused_jobserver_leases == 0);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::VmSteal && d.applied_target == 16);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(
            d.reason == CtlReason::VmSteal && d.recommended_target == 10 && d.applied_target == 10
        );
        assert!(d.resized && d.unused_jobserver_leases == 6);
        for _ in 0u32..20 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.recommended_target == 10 && !d.resized);
        }
        // Observing only, the recommendation moves but the applied width and leases do not.
        let mut o = WidthController::new(CtlConfig::default(), 9);
        let mut ho = WctHost {
            logical: 16,
            steal_pm: 400,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut e = o.step(&wct_snap(&ho), obs);
        for _ in 0u32..4 {
            e = wct_epoch(&mut o, &mut ho, obs, WctLoad::Saturated(0), e);
        }
        assert!(
            e.recommended_target == 10 && e.applied_target == 16 && e.unused_jobserver_leases == 0
        );
        Ok(())
    });
}

#[test]
fn honoring_returned_jobserver_leases_holds_a_steal_shed_width_at_the_stolen_share() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 101);
        let mut h = WctHost {
            logical: 16,
            steal_pm: 400,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(d.applied_target == 16 && d.unused_jobserver_leases == 0);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::VmSteal && d.applied_target == 16);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(
            d.recommended_target == 10 && d.applied_target == 10 && d.unused_jobserver_leases == 6
        );
        h.jobserver = d.applied_target;
        for _ in 0u32..30 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            h.jobserver = d.applied_target;
            assert!(d.recommended_target == 10 && d.applied_target == 10 && !d.resized);
            assert!(d.unused_jobserver_leases == 0 && d.p_eff_int == 10 && d.c_eff_pm == 16000);
        }
        Ok(())
    });
}

#[test]
fn heavy_steal_halves_per_shed_until_it_reaches_the_stolen_share() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 53);
        let mut h = WctHost {
            logical: 16,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        let mut seen8 = false;
        for _ in 0u32..12 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target >= 4);
            if d.applied_target == 8 {
                seen8 = true;
            }
        }
        assert!(seen8 && d.applied_target == 4);
        Ok(())
    });
}

#[test]
fn steal_that_eases_but_persists_lets_the_width_probe_back_up_to_its_new_share() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 71);
        let mut h = WctHost {
            logical: 16,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..12 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.applied_target, 4);
        h.steal_pm = 125;
        for _ in 0u32..40 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target <= 14);
        }
        assert!(d.applied_target == 14 && d.reason == CtlReason::VmSteal);
        Ok(())
    });
}

#[test]
fn recovery_from_a_75_steal_drain_probes_back_under_persistent_25_steal() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 89);
        let mut h = WctHost {
            logical: 16,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 16);
        for _ in 0u32..12 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.applied_target, 4);
        h.steal_pm = 250;
        let mut rejected: u32 = 0;
        for _ in 0u32..40 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            if d.reason == CtlReason::ProbeRejected {
                rejected += 1;
            }
            assert!(d.applied_target <= 12);
        }
        assert!(rejected == 0 && d.applied_target == 12);
        Ok(())
    });
}

#[test]
fn an_entitlement_increase_never_grows_into_a_contended_lock_or_memory_pressure() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 73);
        let locked = CtlObs {
            has_any_backlog: true,
            mutex_contended: true,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(
            &wct_snap(&WctHost {
                logical: 16,
                jobserver: 4,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            locked,
        );
        assert_eq!(d.applied_target, 4);
        d = c.step(
            &wct_snap(&WctHost {
                logical: 16,
                jobserver: 16,
                now_ns: 1_230_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            locked,
        );
        assert!(
            d.reason == CtlReason::EntitlementChanged && d.p_eff_int == 16 && d.applied_target == 4
        );
        let mut m = WidthController::new(wct_active(), 73);
        let calm = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut dm = m.step(
            &wct_snap(&WctHost {
                logical: 16,
                jobserver: 4,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            calm,
        );
        dm = m.step(
            &wct_snap(&WctHost {
                logical: 16,
                jobserver: 16,
                mem_high: true,
                now_ns: 1_230_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            calm,
        );
        assert_eq!(dm.applied_target, 4);
        let mut g = WidthController::new(wct_active(), 73);
        let mut dg = g.step(
            &wct_snap(&WctHost {
                logical: 16,
                jobserver: 4,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            calm,
        );
        dg = g.step(
            &wct_snap(&WctHost {
                logical: 16,
                jobserver: 16,
                now_ns: 1_230_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            calm,
        );
        assert!(dg.applied_target == 16 && dg.resized);
        Ok(())
    });
}

#[test]
fn a_lease_capped_entitlement_still_sheds_under_psi_pressure() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 59);
        let mut h = WctHost {
            logical: 16,
            jobserver: 4,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(d.p_eff_int == 4 && d.c_eff_pm == 16000);
        for _ in 0u32..2 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert!(
            d.reason == CtlReason::PsiPressure
                && d.applied_target == 3
                && d.unused_jobserver_leases == 1
        );
        for _ in 0u32..20 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.applied_target, 2);
        Ok(())
    });
}

#[test]
fn an_entitlement_change_mid_probe_keeps_clean_probes_within_capacity_and_clamps_below_it() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // Growing entitlement above the probed width (8 -> 9 while probing 6 -> 7) keeps the probe.
        let mut c = WidthController::new(wct_active(), 61);
        let mut h = WctHost {
            logical: 8,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..2 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.recommended_target, 6);
        h.steal_pm = 0;
        for _ in 0u32..4 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert!(d.reason == CtlReason::ProbeStart && d.recommended_target == 7);
        h.logical = 9;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(
            d.reason == CtlReason::ProbeAccepted
                && d.recommended_target == 8
                && d.phase == CtlPhase::ProbeUp
                && d.p_eff_int == 9
        );
        // Shrinking entitlement below the probed width (8 -> 6) clamps cleanly without reject backoff.
        let mut s = WidthController::new(wct_active(), 61);
        let mut hs = WctHost {
            logical: 8,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut ds = s.step(&wct_snap(&hs), obs);
        for _ in 0u32..2 {
            ds = wct_epoch(&mut s, &mut hs, obs, WctLoad::Saturated(0), ds);
        }
        hs.steal_pm = 0;
        for _ in 0u32..4 {
            ds = wct_epoch(&mut s, &mut hs, obs, WctLoad::Saturated(0), ds);
        }
        assert!(ds.reason == CtlReason::ProbeStart && ds.recommended_target == 7);
        hs.logical = 6;
        ds = wct_epoch(&mut s, &mut hs, obs, WctLoad::Saturated(0), ds);
        assert!(
            ds.reason == CtlReason::EntitlementChanged
                && ds.recommended_target == 6
                && ds.phase == CtlPhase::Cruise
        );
        hs.logical = 8;
        ds = wct_epoch(&mut s, &mut hs, obs, WctLoad::Saturated(0), ds);
        assert!(ds.reason == CtlReason::ProbeStart && ds.recommended_target == 7);
        // Active pressure during a non-clamping entitlement change still reverts and cools down.
        let mut p = WidthController::new(wct_active(), 61);
        let mut hp = WctHost {
            logical: 8,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dp = p.step(&wct_snap(&hp), obs);
        for _ in 0u32..2 {
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        }
        hp.steal_pm = 0;
        for _ in 0u32..4 {
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        }
        hp.logical = 9;
        hp.psi_bp = 3000;
        dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        assert!(
            dp.reason == CtlReason::EntitlementChanged
                && dp.recommended_target == 6
                && dp.phase == CtlPhase::Drain
        );
        Ok(())
    });
}

#[test]
fn a_64_way_mutex_storm_never_grows_the_width_or_probes() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 11);
        let mut h = WctHost {
            logical: 64,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let storm = CtlObs {
            has_any_backlog: true,
            mutex_contended: true,
            codel_min_wake_lag_ns: 5_000_000,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), storm);
        for _ in 0u32..40 {
            let prev = d.recommended_target;
            d = wct_epoch(&mut c, &mut h, storm, WctLoad::Fixed(1500), d);
            assert!(d.recommended_target <= prev && d.phase != CtlPhase::ProbeUp);
            assert!(d.reason != CtlReason::WakeLag && d.reason != CtlReason::ProbeStart);
        }
        assert_eq!(d.recommended_target, 64);
        // From a drained width the storm still holds: no probe toward entitlement.
        h.steal_pm = 250;
        let calm = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        for _ in 0u32..3 {
            d = wct_epoch(&mut c, &mut h, calm, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.recommended_target, 48);
        h.steal_pm = 0;
        let mut seen_hold = false;
        for _ in 0u32..40 {
            d = wct_epoch(&mut c, &mut h, storm, WctLoad::Saturated(0), d);
            assert!(d.recommended_target == 48 && d.phase != CtlPhase::ProbeUp);
            if d.reason == CtlReason::MutexContended {
                seen_hold = true;
            }
        }
        assert!(seen_hold);
        // Nor does a storm with no backlog and idle CPUs count as idle for the warm floor.
        let idle_locked = CtlObs {
            mutex_contended: true,
            has_any_backlog: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        for _ in 0u32..10 {
            d = wct_epoch(&mut c, &mut h, idle_locked, WctLoad::Fixed(0), d);
            assert!(d.recommended_target == 48 && d.reason != CtlReason::IdleHold);
        }
        Ok(())
    });
}

#[test]
fn steady_state_servers_with_zero_completions_keep_accepted_probes() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 13);
        let mut h = WctHost {
            logical: 8,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            tasks_completed: 1000,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..3 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.recommended_target, 6);
        h.steal_pm = 0;
        let mut accepted: u32 = 0;
        for _ in 0u32..20 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.reason != CtlReason::ProbeRejected);
            if d.reason == CtlReason::ProbeAccepted {
                accepted += 1;
            }
        }
        assert!(accepted >= 1 && d.recommended_target == 8 && c.completed_delta() == 0);
        Ok(())
    });
}

#[test]
fn backlog_on_any_deque_starts_a_probe_and_no_backlog_never_does() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 17);
        let mut h = WctHost {
            logical: 8,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..2 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.recommended_target, 6);
        h.steal_pm = 0;
        let started = 'find_41: {
            for e in 0u32..6 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
                if d.reason == CtlReason::ProbeStart {
                    break 'find_41 e + 1;
                }
            }
            0
        };
        assert!(started == 4 && d.phase == CtlPhase::ProbeUp && d.recommended_target == 7);
        let mut n = WidthController::new(wct_active(), 17);
        let mut hn = WctHost {
            logical: 8,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dn = n.step(&wct_snap(&hn), obs);
        for _ in 0u32..3 {
            dn = wct_epoch(&mut n, &mut hn, obs, WctLoad::Saturated(0), dn);
        }
        hn.steal_pm = 0;
        let quiet = CtlObs {
            has_any_backlog: false,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        for _ in 0u32..20 {
            dn = wct_epoch(&mut n, &mut hn, quiet, WctLoad::Saturated(0), dn);
            assert!(dn.reason != CtlReason::ProbeStart && dn.recommended_target == 6);
        }
        Ok(())
    });
}

#[test]
fn observeonly_is_the_default_and_keeps_applied_target_at_p_eff_int() {
    rt::testing::check(|| {
        assert!(CtlConfig::default().mode == CtlMode::ObserveOnly);
        assert!(CtlConfig::default().keep_warm_floor);
        let mut c = WidthController::new(CtlConfig::default(), 19);
        let mut h = WctHost {
            logical: 16,
            steal_pm: 400,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        let mut lowest = d.recommended_target;
        for _ in 0u32..30 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target == 16 && d.p_eff_int == 16 && !d.resized);
            if d.recommended_target < lowest {
                lowest = d.recommended_target;
            }
        }
        assert_eq!(lowest, 10);
        Ok(())
    });
}

#[test]
fn observeonly_reports_no_unused_jobserver_leases() {
    rt::testing::check(|| {
        let mut c = WidthController::new(CtlConfig::default(), 103);
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut h = WctHost {
            logical: 16,
            quota_us: 200000,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(d.applied_target == 2 && d.p_eff_int == 2 && d.unused_jobserver_leases == 0);
        for _ in 0u32..6 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target == 2 && d.unused_jobserver_leases == 0);
        }
        Ok(())
    });
}

#[test]
fn the_warm_floor_restores_entitlement_when_idle_and_uncontended() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 23);
        let mut h = WctHost {
            logical: 16,
            steal_pm: 400,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let busy = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let idle = CtlObs {
            has_any_backlog: false,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), busy);
        for _ in 0u32..3 {
            d = wct_epoch(&mut c, &mut h, busy, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.applied_target, 10);
        // Idle while the steal lasts: hold the shed width.
        for _ in 0u32..6 {
            d = wct_epoch(&mut c, &mut h, idle, WctLoad::Fixed(0), d);
            assert_eq!(d.applied_target, 10);
        }
        h.steal_pm = 0;
        let restored = 'find_49: {
            for e in 0u32..6 {
                d = wct_epoch(&mut c, &mut h, idle, WctLoad::Fixed(0), d);
                if d.reason == CtlReason::IdleHold {
                    break 'find_49 e + 1;
                }
            }
            0
        };
        assert!(restored >= 1 && d.applied_target == 16 && d.resized);
        for _ in 0u32..10 {
            d = wct_epoch(&mut c, &mut h, idle, WctLoad::Fixed(0), d);
            assert!(d.applied_target >= d.p_eff_int);
        }
        // Without the floor the shed width stays.
        let mut n = WidthController::new(
            CtlConfig {
                mode: CtlMode::Active,
                keep_warm_floor: false,
                epoch_base_ns: 230_000_000,
                epoch_jitter_ns: 23_000_000,
                wake_lag_codel_ns: 2_000_000,
                steal_shrink_pm: 100,
                throttle_excess_pm: 100,
                psi_shrink_bp: 1500,
                probe_gain_num: 500,
                cooldown_epochs: 3,
                max_slots: 256,
            },
            23,
        );
        let mut hn = WctHost {
            logical: 16,
            steal_pm: 400,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dn = n.step(&wct_snap(&hn), busy);
        for _ in 0u32..3 {
            dn = wct_epoch(&mut n, &mut hn, busy, WctLoad::Saturated(0), dn);
        }
        hn.steal_pm = 0;
        for _ in 0u32..12 {
            dn = wct_epoch(&mut n, &mut hn, idle, WctLoad::Fixed(0), dn);
        }
        assert_eq!(dn.applied_target, 10);
        Ok(())
    });
}

#[test]
fn epoch_jitter_is_deterministic_per_seed_and_stays_inside_230_ms_10() {
    rt::testing::check(|| {
        let mut a = WidthController::new(CtlConfig::default(), 42);
        let mut b = WidthController::new(CtlConfig::default(), 42);
        let mut x = WidthController::new(CtlConfig::default(), 43);
        let snap_at: u64 = 1_000_000_000;
        let mut lo: u64 = u64::MAX;
        let mut hi: u64 = 0;
        let mut differs = false;
        for i in 0u64..1000 {
            let s = wct_snap(&WctHost {
                now_ns: snap_at + i * 230_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                logical: 16,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            });
            let da = a.step(
                &s,
                CtlObs {
                    has_any_backlog: false,
                    mutex_contended: false,
                    codel_min_wake_lag_ns: 0,
                    tasks_completed: 0,
                },
            );
            let db = b.step(
                &s,
                CtlObs {
                    has_any_backlog: false,
                    mutex_contended: false,
                    codel_min_wake_lag_ns: 0,
                    tasks_completed: 0,
                },
            );
            let dx = x.step(
                &s,
                CtlObs {
                    has_any_backlog: false,
                    mutex_contended: false,
                    codel_min_wake_lag_ns: 0,
                    tasks_completed: 0,
                },
            );
            assert!(da.next_epoch_ns >= 207_000_000 && da.next_epoch_ns <= 253_000_000);
            assert!(dx.next_epoch_ns >= 207_000_000 && dx.next_epoch_ns <= 253_000_000);
            assert!(da == db);
            if da.next_epoch_ns != dx.next_epoch_ns {
                differs = true;
            }
            if da.next_epoch_ns < lo {
                lo = da.next_epoch_ns;
            }
            if da.next_epoch_ns > hi {
                hi = da.next_epoch_ns;
            }
        }
        assert!(differs && lo < 212_000_000 && hi > 248_000_000);
        let mut z = WidthController::new(CtlConfig::default(), 0);
        let dz = z.step(
            &wct_snap(&WctHost {
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                logical: 16,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            CtlObs {
                has_any_backlog: false,
                mutex_contended: false,
                codel_min_wake_lag_ns: 0,
                tasks_completed: 0,
            },
        );
        assert!(dz.next_epoch_ns >= 207_000_000 && dz.next_epoch_ns <= 253_000_000);
        Ok(())
    });
}

#[test]
fn a_probe_with_no_cpu_gain_rolls_back_and_cools_down() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 29);
        let mut h = WctHost {
            logical: 32,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..3 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.recommended_target, 24);
        h.steal_pm = 0;
        h.cpu_cap_pm = 24000;
        let mut rejects: u32 = 0;
        for _ in 0u32..40 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.recommended_target <= 25);
            if d.reason == CtlReason::ProbeRejected {
                rejects += 1;
                assert_eq!(d.recommended_target, 24);
            }
        }
        assert!(rejects >= 1 && rejects <= 8);
        Ok(())
    });
}

#[test]
fn memory_pressure_blocks_probes() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 31);
        let mut h = WctHost {
            logical: 8,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..3 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        h.steal_pm = 0;
        h.mem_high = true;
        let mut seen = false;
        for _ in 0u32..20 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.recommended_target == 6 && d.phase != CtlPhase::ProbeUp);
            if d.reason == CtlReason::MemPressure {
                seen = true;
            }
        }
        assert!(seen);
        Ok(())
    });
}

#[test]
fn psi_pressure_and_host_wake_lag_shed_but_lock_held_wake_lag_does_not() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 37);
        let mut h = WctHost {
            logical: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..2 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 12);
        let mut w = WidthController::new(wct_active(), 41);
        let mut hw = WctHost {
            logical: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let lag = CtlObs {
            has_any_backlog: true,
            codel_min_wake_lag_ns: 5_000_000,
            mutex_contended: false,
            tasks_completed: 0,
        };
        let mut dw = w.step(&wct_snap(&hw), lag);
        for _ in 0u32..2 {
            dw = wct_epoch(&mut w, &mut hw, lag, WctLoad::Fixed(4000), dw);
        }
        assert!(dw.reason == CtlReason::WakeLag && dw.applied_target == 12);
        let mut m = WidthController::new(wct_active(), 41);
        let mut hm = WctHost {
            logical: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let locked = CtlObs {
            has_any_backlog: true,
            mutex_contended: true,
            codel_min_wake_lag_ns: 5_000_000,
            tasks_completed: 0,
        };
        let mut dm = m.step(&wct_snap(&hm), locked);
        for _ in 0u32..10 {
            dm = wct_epoch(&mut m, &mut hm, locked, WctLoad::Fixed(4000), dm);
        }
        assert_eq!(dm.applied_target, 16);
        Ok(())
    });
}

#[test]
fn hostile_counters_never_trap_or_leave_1_p_eff_int() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 43);
        let obs = CtlObs {
            has_any_backlog: true,
            codel_min_wake_lag_ns: u64::MAX,
            tasks_completed: u64::MAX,
            mutex_contended: false,
        };
        let mut d = c.step(
            &wct_snap(&WctHost {
                logical: 16,
                now_ns: u64::MAX,
                proc_cpu_ns: u64::MAX,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            }),
            obs,
        );
        let tapes = [
            WctHost {
                logical: 16,
                now_ns: 5,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            },
            WctHost {
                logical: 16,
                now_ns: u64::MAX,
                proc_cpu_ns: u64::MAX,
                throttled_us: u64::MAX,
                nr_periods: 1,
                quota_us: 150000,
                nr_throttled: 0,
                period_us: 100_000,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            },
            WctHost {
                logical: 16,
                now_ns: 0,
                quota_us: u64::MAX,
                period_us: 0,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            },
            WctHost {
                logical: 16,
                now_ns: u64::MAX,
                proc_cpu_ns: 0,
                steal_pm: u32::MAX,
                psi_bp: u32::MAX,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            },
            WctHost {
                logical: 0,
                now_ns: 1,
                quota_us: 1,
                period_us: u64::MAX,
                jobserver: u32::MAX,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                count_periods: true,
                cpu_cap_pm: 0,
            },
        ];
        for t in tapes.iter() {
            d = c.step(&wct_snap(t), obs);
            assert!(d.applied_target >= 1 && d.applied_target <= d.p_eff_int);
            assert!(d.next_epoch_ns >= 207_000_000 && d.next_epoch_ns <= 253_000_000);
        }
        Ok(())
    });
}

#[test]
fn wall_time_fallback_spreads_fractional_quota_throttle_while_genuine_excess_sheds() {
    rt::testing::check(|| {
        for k in 0u64..4 {
            let phase_1s = k * 250_000_000 + 3_000_000;
            let phase_100ms = k * 25_000_000 + 3_000_000;
            // Fractional 2.3 CPU at width 3: natural boundary throttle never sheds.
            assert_eq!(
                wct_quota_resizes_period(2300000, 1000000, 3, phase_1s, true, 0, 40),
                0
            );
            assert_eq!(
                wct_quota_resizes_period(2300000, 1000000, 3, phase_1s, false, 0, 40),
                0
            );
            assert_eq!(
                wct_quota_resizes_period(230000, 100000, 3, phase_100ms, true, 0, 40),
                0
            );
            assert_eq!(
                wct_quota_resizes_period(230000, 100000, 3, phase_100ms, false, 0, 40),
                0
            );
            // Excess demand: 4 CPUs on a 2.3-CPU quota and 3 CPUs on a 2.0-CPU quota.
            assert!(wct_quota_resizes_period(2300000, 1000000, 3, phase_1s, true, 1000, 40) > 0);
            assert!(wct_quota_resizes_period(2300000, 1000000, 3, phase_1s, false, 1000, 40) > 0);
            assert!(wct_quota_resizes_period(230000, 100000, 3, phase_100ms, true, 1000, 40) > 0);
            assert!(wct_quota_resizes_period(230000, 100000, 3, phase_100ms, false, 1000, 40) > 0);
            assert!(wct_quota_resizes_period(2000000, 1000000, 2, phase_1s, true, 1000, 40) > 0);
            assert!(wct_quota_resizes_period(2000000, 1000000, 2, phase_1s, false, 1000, 40) > 0);
            assert!(wct_quota_resizes_period(200000, 100000, 2, phase_100ms, true, 1000, 40) > 0);
            assert!(wct_quota_resizes_period(200000, 100000, 2, phase_100ms, false, 1000, 40) > 0);
        }
        Ok(())
    });
}

#[test]
fn honoring_returned_leases_never_ratchets_the_half_entitlement_floor() {
    rt::testing::check(|| {
        // Sustained PSI with the caller honoring unused_jobserver_leases every epoch.
        let mut c = WidthController::new(wct_active(), 107);
        let mut h = WctHost {
            logical: 16,
            jobserver: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(d.applied_target == 16 && d.unused_jobserver_leases == 0);
        let mut lowest_psi = d.applied_target;
        for _ in 0u32..60 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            h.jobserver -= d.unused_jobserver_leases;
            if d.applied_target < lowest_psi {
                lowest_psi = d.applied_target;
            }
        }
        assert!(d.applied_target == 8 && lowest_psi == 8 && d.unused_jobserver_leases == 0);
        // Sustained wake lag with the caller honoring returned leases.
        let mut w = WidthController::new(wct_active(), 109);
        let mut hw = WctHost {
            logical: 16,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let lag = CtlObs {
            has_any_backlog: true,
            codel_min_wake_lag_ns: 5_000_000,
            mutex_contended: false,
            tasks_completed: 0,
        };
        let mut dw = w.step(&wct_snap(&hw), lag);
        let mut lowest_lag = dw.applied_target;
        for _ in 0u32..60 {
            dw = wct_epoch(&mut w, &mut hw, lag, WctLoad::Fixed(4000), dw);
            hw.jobserver -= dw.unused_jobserver_leases;
            if dw.applied_target < lowest_lag {
                lowest_lag = dw.applied_target;
            }
        }
        assert!(dw.applied_target == 8 && lowest_lag == 8 && dw.unused_jobserver_leases == 0);
        // Sustained CFS throttle: 32 logical CPUs with a 16-CPU quota keep entitlement at 16.
        let mut f = WidthController::new(wct_active(), 111);
        let mut hf = WctHost {
            logical: 32,
            quota_us: 1600000,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut df = f.step(&wct_snap(&hf), obs);
        assert!(df.applied_target == 16 && df.p_eff_int == 16 && df.c_eff_pm == 16000);
        let mut lowest_cfs = df.applied_target;
        for _ in 0u32..60 {
            df = wct_epoch(&mut f, &mut hf, obs, WctLoad::Saturated(12000), df);
            hf.jobserver -= df.unused_jobserver_leases;
            if df.applied_target < lowest_cfs {
                lowest_cfs = df.applied_target;
            }
        }
        assert!(df.applied_target == 8 && lowest_cfs == 8 && df.unused_jobserver_leases == 0);
        Ok(())
    });
}

#[test]
fn a_caller_starting_with_4_leases_keeps_its_cap_and_floor_at_2() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 113);
        let mut h = WctHost {
            logical: 16,
            jobserver: 4,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(
            d.applied_target == 4 && d.recommended_target == 4 && d.unused_jobserver_leases == 0
        );
        let mut lowest = d.applied_target;
        for _ in 0u32..30 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            h.jobserver -= d.unused_jobserver_leases;
            if d.applied_target < lowest {
                lowest = d.applied_target;
            }
            assert!(d.applied_target <= 4 && d.recommended_target <= 4);
        }
        assert!(d.applied_target == 2 && lowest == 2 && d.unused_jobserver_leases == 0);
        Ok(())
    });
}

#[test]
fn steal_below_the_lease_cap_does_not_mask_psi_pressure() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 127);
        let mut h = WctHost {
            logical: 16,
            jobserver: 4,
            steal_pm: 250,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(d.applied_target == 4 && d.unused_jobserver_leases == 0);
        let mut saw_psi = false;
        let mut saw_below = false;
        for _ in 0u32..12 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.reason != CtlReason::VmSteal);
            if d.reason == CtlReason::PsiPressure {
                saw_psi = true;
            }
            if d.applied_target < 4 {
                saw_below = true;
            }
        }
        assert!(saw_psi && saw_below && d.applied_target == 2);
        Ok(())
    });
}

#[test]
fn a_fractional_quota_probes_back_through_persistent_steal_without_oscillation() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 131);
        let mut h = WctHost {
            logical: 16,
            quota_us: 140000,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(d.applied_target == 2 && d.c_eff_pm == 1400);
        for _ in 0u32..12 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.applied_target, 1);
        h.steal_pm = 250;
        let mut rejected: u32 = 0;
        let mut accepted: u32 = 0;
        for _ in 0u32..40 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            if d.reason == CtlReason::ProbeRejected {
                rejected += 1;
            }
            if d.reason == CtlReason::ProbeAccepted {
                accepted += 1;
            }
            assert!(d.applied_target <= 2);
        }
        assert!(rejected == 0 && accepted >= 1 && d.applied_target == 2);
        Ok(())
    });
}

#[test]
fn a_cfs_only_epoch_breaks_consecutive_non_cfs_strikes() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 137);
        let mut h = WctHost {
            logical: 16,
            quota_us: 400000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 4);
        h.psi_bp = 5000;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 4 && !d.resized);
        h.psi_bp = 0;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(2000), d);
        assert!(d.reason == CtlReason::CfsThrottle && d.applied_target == 4 && !d.resized);
        h.psi_bp = 5000;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 4 && !d.resized);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 3 && d.resized);
        Ok(())
    });
}

#[test]
fn two_consecutive_psi_epochs_shed() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 139);
        let mut h = WctHost {
            logical: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 16 && !d.resized);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 12 && d.resized);
        Ok(())
    });
}

#[test]
fn holding_at_the_steal_share_drains_cooldown_clears_strikes_and_does_not_mask_other_signals() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 149);
        let mut h = WctHost {
            logical: 16,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::VmSteal && d.applied_target == 16 && !d.resized);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(
            d.reason == CtlReason::VmSteal
                && d.applied_target == 12
                && d.resized
                && d.phase == CtlPhase::Drain
        );
        // Cooldown ticks down and leaves Drain while target stays at growth_cap under persistent steal.
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.applied_target == 12 && d.phase == CtlPhase::Drain);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.applied_target == 12 && d.phase == CtlPhase::Drain);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.applied_target == 12 && d.phase == CtlPhase::Cruise);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(
            d.applied_target == 12 && d.phase == CtlPhase::Cruise && d.reason == CtlReason::VmSteal
        );
        // Strikes were cleared, so a single PSI epoch after steal clears does not shed immediately.
        h.steal_pm = 0;
        h.psi_bp = 3000;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 12 && !d.resized);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 9 && d.resized);
        // PSI is not masked while held at growth_cap under persistent steal.
        let mut p = WidthController::new(wct_active(), 151);
        let mut hp = WctHost {
            logical: 16,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dp = p.step(&wct_snap(&hp), obs);
        for _ in 0u32..2 {
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        }
        assert_eq!(dp.applied_target, 12);
        hp.psi_bp = 3000;
        dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        assert!(dp.reason == CtlReason::PsiPressure && dp.applied_target == 12 && !dp.resized);
        dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        assert!(dp.reason == CtlReason::PsiPressure && dp.applied_target == 9 && dp.resized);
        // CFS throttle is not masked at growth_cap either (32 logical CPUs so extra_pm exceeds the 16-CPU quota).
        let mut t = WidthController::new(wct_active(), 157);
        let mut ht = WctHost {
            logical: 32,
            quota_us: 1_600_000,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dt = t.step(&wct_snap(&ht), obs);
        for _ in 0u32..2 {
            dt = wct_epoch(&mut t, &mut ht, obs, WctLoad::Saturated(0), dt);
        }
        assert_eq!(dt.applied_target, 12);
        dt = wct_epoch(&mut t, &mut ht, obs, WctLoad::Saturated(8000), dt);
        assert!(dt.reason == CtlReason::CfsThrottle && dt.applied_target == 12 && !dt.resized);
        dt = wct_epoch(&mut t, &mut ht, obs, WctLoad::Saturated(8000), dt);
        assert!(dt.reason == CtlReason::CfsThrottle && dt.applied_target == 9 && dt.resized);
        // Wake lag is not masked at growth_cap either.
        let mut w = WidthController::new(wct_active(), 161);
        let mut hw = WctHost {
            logical: 16,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let lag = CtlObs {
            has_any_backlog: true,
            codel_min_wake_lag_ns: 5_000_000,
            mutex_contended: false,
            tasks_completed: 0,
        };
        let mut dw = w.step(&wct_snap(&hw), obs);
        for _ in 0u32..2 {
            dw = wct_epoch(&mut w, &mut hw, obs, WctLoad::Saturated(0), dw);
        }
        assert_eq!(dw.applied_target, 12);
        dw = wct_epoch(&mut w, &mut hw, lag, WctLoad::Fixed(4000), dw);
        assert!(dw.reason == CtlReason::WakeLag && dw.applied_target == 12 && !dw.resized);
        dw = wct_epoch(&mut w, &mut hw, lag, WctLoad::Fixed(4000), dw);
        assert!(dw.reason == CtlReason::WakeLag && dw.applied_target == 9 && dw.resized);
        Ok(())
    });
}

#[test]
fn widthcontroller_derives_steal_pm_from_raw_cumulative_proc_stat_ticks() {
    rt::testing::check(|| {
        let mut c = WidthController::new(wct_active(), 163);
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut now: u64 = 1_000_000_000;
        let mut cpu: u64 = 0;
        // Non-zero initial steal ticks do not count as steal on Init or the next clean epoch.
        let mut d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 16,
                perf_cpus: 16,
                cpu_total_ticks: 1000,
                cpu_steal_ticks: 900,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            obs,
        );
        assert_eq!(d.applied_target, 16);
        now += 230_000_000;
        cpu += 16 * 230_000_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 16,
                perf_cpus: 16,
                proc_cpu_ns: cpu,
                cpu_total_ticks: 2000,
                cpu_steal_ticks: 900,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            obs,
        );
        assert!(d.applied_target == 16 && d.reason == CtlReason::Steady);
        // Two 40% steal epochs (400 / 1000 ticks) shed 16 -> 10 with cpu_steal_pm left at 0.
        now += 230_000_000;
        cpu += 9600 * 230_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 16,
                perf_cpus: 16,
                proc_cpu_ns: cpu,
                cpu_total_ticks: 3000,
                cpu_steal_ticks: 1300,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            obs,
        );
        assert!(d.reason == CtlReason::VmSteal && d.applied_target == 16 && !d.resized);
        now += 230_000_000;
        cpu += 9600 * 230_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 16,
                perf_cpus: 16,
                proc_cpu_ns: cpu,
                cpu_total_ticks: 4000,
                cpu_steal_ticks: 1700,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            obs,
        );
        assert!(d.reason == CtlReason::VmSteal && d.applied_target == 10 && d.resized);
        // Backwards / reset counters read as zero steal and update the baseline.
        now += 230_000_000;
        cpu += 10 * 230_000_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 16,
                perf_cpus: 16,
                proc_cpu_ns: cpu,
                cpu_total_ticks: 500,
                cpu_steal_ticks: 400,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            obs,
        );
        assert!(d.applied_target == 10 && !d.resized);
        // Entitlement changes cap growth by that epoch's steal and refresh the tick baseline so steal
        // during the change does not leak into the next epoch.
        let mut e = WidthController::new(wct_active(), 164);
        let mut enow: u64 = 1_000_000_000;
        let mut ecpu: u64 = 0;
        let mut de = e.step(
            &TelemetrySnapshot {
                now_ns: enow,
                logical_cpus: 16,
                perf_cpus: 16,
                cpu_total_ticks: 500,
                cpu_steal_ticks: 400,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            obs,
        );
        assert_eq!(de.applied_target, 16);
        enow += 230_000_000;
        ecpu += 16 * 230_000_000;
        de = e.step(
            &TelemetrySnapshot {
                now_ns: enow,
                logical_cpus: 20,
                perf_cpus: 20,
                proc_cpu_ns: ecpu,
                cpu_total_ticks: 1500,
                cpu_steal_ticks: 1000,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            obs,
        );
        assert!(
            de.reason == CtlReason::EntitlementChanged
                && de.applied_target == 16
                && de.p_eff_int == 20
        );
        enow += 230_000_000;
        ecpu += 16 * 230_000_000;
        de = e.step(
            &TelemetrySnapshot {
                now_ns: enow,
                logical_cpus: 20,
                perf_cpus: 20,
                proc_cpu_ns: ecpu,
                cpu_total_ticks: 2500,
                cpu_steal_ticks: 1000,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            obs,
        );
        assert!(de.reason == CtlReason::ProbeStart && de.applied_target == 17);
        Ok(())
    });
}

#[test]
fn a_saturated_pool_capped_by_jobserver_or_max_slots_is_not_misclassified_as_idle() {
    rt::testing::check(|| {
        let busy = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let quiet = CtlObs {
            has_any_backlog: false,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // Capped by jobserver_ceiling = 4 on a 64-CPU host.
        let mut c = WidthController::new(wct_active(), 167);
        let mut h = WctHost {
            logical: 64,
            jobserver: 4,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), busy);
        for _ in 0u32..2 {
            d = wct_epoch(&mut c, &mut h, busy, WctLoad::Saturated(0), d);
        }
        assert!(d.applied_target == 3 && d.reason == CtlReason::PsiPressure);
        h.psi_bp = 0;
        for _ in 0u32..8 {
            d = wct_epoch(&mut c, &mut h, quiet, WctLoad::Saturated(0), d);
            assert!(d.applied_target == 3 && d.reason != CtlReason::IdleHold);
        }
        d = wct_epoch(&mut c, &mut h, quiet, WctLoad::Fixed(500), d);
        assert!(d.applied_target == 4 && d.reason == CtlReason::IdleHold);
        // Capped by cfg.max_slots = 4 on a 64-CPU host.
        let mut m = WidthController::new(
            CtlConfig {
                mode: CtlMode::Active,
                max_slots: 4,
                epoch_base_ns: 230_000_000,
                epoch_jitter_ns: 23_000_000,
                wake_lag_codel_ns: 2_000_000,
                keep_warm_floor: true,
                steal_shrink_pm: 100,
                throttle_excess_pm: 100,
                psi_shrink_bp: 1500,
                probe_gain_num: 500,
                cooldown_epochs: 3,
            },
            167,
        );
        let mut hm = WctHost {
            logical: 64,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dm = m.step(&wct_snap(&hm), busy);
        for _ in 0u32..2 {
            dm = wct_epoch(&mut m, &mut hm, busy, WctLoad::Saturated(0), dm);
        }
        assert!(dm.applied_target == 3 && dm.reason == CtlReason::PsiPressure);
        hm.psi_bp = 0;
        for _ in 0u32..8 {
            dm = wct_epoch(&mut m, &mut hm, quiet, WctLoad::Saturated(0), dm);
            assert!(dm.applied_target == 3 && dm.reason != CtlReason::IdleHold);
        }
        dm = wct_epoch(&mut m, &mut hm, quiet, WctLoad::Fixed(500), dm);
        assert!(dm.applied_target == 4 && dm.reason == CtlReason::IdleHold);
        Ok(())
    });
}

#[test]
fn lease_baseline_drops_on_external_or_late_lease_caps_without_drifting_on_quota_wobble_or_partial_re_acquire()
 {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // External drop 16 -> 4 (no self-return) allows shedding down to 2 under PSI.
        let mut ext = WidthController::new(wct_active(), 173);
        let mut he = WctHost {
            logical: 16,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut de = ext.step(&wct_snap(&he), obs);
        assert!(de.applied_target == 16 && de.unused_jobserver_leases == 0);
        he.jobserver = 4;
        de = wct_epoch(&mut ext, &mut he, obs, WctLoad::Saturated(0), de);
        assert!(de.reason == CtlReason::EntitlementChanged && de.applied_target == 4);
        he.psi_bp = 3000;
        for _ in 0u32..20 {
            de = wct_epoch(&mut ext, &mut he, obs, WctLoad::Saturated(0), de);
            he.jobserver -= de.unused_jobserver_leases;
        }
        assert_eq!(de.applied_target, 2);
        // Late jobserver attach 0 -> 4 allows shedding down to 2 under PSI.
        let mut late = WidthController::new(wct_active(), 179);
        let mut hl = WctHost {
            logical: 16,
            jobserver: 0,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dl = late.step(&wct_snap(&hl), obs);
        assert_eq!(dl.applied_target, 16);
        hl.jobserver = 4;
        dl = wct_epoch(&mut late, &mut hl, obs, WctLoad::Saturated(0), dl);
        assert!(dl.reason == CtlReason::EntitlementChanged && dl.applied_target == 4);
        hl.psi_bp = 3000;
        for _ in 0u32..20 {
            dl = wct_epoch(&mut late, &mut hl, obs, WctLoad::Saturated(0), dl);
            hl.jobserver -= dl.unused_jobserver_leases;
        }
        assert_eq!(dl.applied_target, 2);
        // After returning leases down to 8, a 10-mCPU quota wobble does not drop the floor below 8.
        let mut wob = WidthController::new(wct_active(), 181);
        let mut hw = WctHost {
            logical: 16,
            jobserver: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dw = wob.step(&wct_snap(&hw), obs);
        for _ in 0u32..40 {
            dw = wct_epoch(&mut wob, &mut hw, obs, WctLoad::Saturated(0), dw);
            hw.jobserver -= dw.unused_jobserver_leases;
        }
        assert!(dw.applied_target == 8 && hw.jobserver == 8 && dw.unused_jobserver_leases == 0);
        hw.quota_us = 1_599_000;
        for _ in 0u32..20 {
            dw = wct_epoch(&mut wob, &mut hw, obs, WctLoad::Saturated(0), dw);
            hw.jobserver -= dw.unused_jobserver_leases;
        }
        assert!(dw.applied_target == 8 && dw.c_eff_pm == 15990);
        // A subsequent external drop 8 -> 4 (with unused == 0) re-anchors the baseline and sheds to 2.
        hw.jobserver = 4;
        dw = wct_epoch(&mut wob, &mut hw, obs, WctLoad::Saturated(0), dw);
        assert!(dw.reason == CtlReason::EntitlementChanged && dw.applied_target == 4);
        for _ in 0u32..20 {
            dw = wct_epoch(&mut wob, &mut hw, obs, WctLoad::Saturated(0), dw);
            hw.jobserver -= dw.unused_jobserver_leases;
        }
        assert_eq!(dw.applied_target, 2);
        // After steal shed + lease return (16 -> 4), bumping jobserver 4 -> 5 holds under PSI, probes
        // cleanly once PSI clears, and keeps the floor at 8 under subsequent PSI.
        let mut rise = WidthController::new(wct_active(), 191);
        let mut hr = WctHost {
            logical: 16,
            jobserver: 16,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dr = rise.step(&wct_snap(&hr), obs);
        for _ in 0u32..16 {
            dr = wct_epoch(&mut rise, &mut hr, obs, WctLoad::Saturated(0), dr);
            hr.jobserver -= dr.unused_jobserver_leases;
        }
        assert!(dr.applied_target == 4 && hr.jobserver == 4);
        hr.steal_pm = 0;
        hr.jobserver = 5;
        hr.psi_bp = 3000;
        dr = wct_epoch(&mut rise, &mut hr, obs, WctLoad::Saturated(0), dr);
        assert!(dr.reason == CtlReason::EntitlementChanged && dr.applied_target == 4);
        hr.psi_bp = 0;
        for _ in 0u32..2 {
            dr = wct_epoch(&mut rise, &mut hr, obs, WctLoad::Saturated(0), dr);
        }
        assert!(dr.applied_target == 5 && dr.phase == CtlPhase::Cruise);
        hr.psi_bp = 3000;
        for _ in 0u32..20 {
            dr = wct_epoch(&mut rise, &mut hr, obs, WctLoad::Saturated(0), dr);
            hr.jobserver -= dr.unused_jobserver_leases;
        }
        assert_eq!(dr.applied_target, 5);
        Ok(())
    });
}

#[test]
fn returning_and_reacquiring_leases_under_persistent_25_steal_does_not_oscillate() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut c = WidthController::new(wct_active(), 193);
        let mut h = WctHost {
            logical: 16,
            jobserver: 16,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert!(d.applied_target == 16 && d.unused_jobserver_leases == 0);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::VmSteal && d.applied_target == 16 && !d.resized);
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(
            d.reason == CtlReason::VmSteal
                && d.applied_target == 12
                && d.resized
                && d.unused_jobserver_leases == 4
        );
        for _ in 0u32..8 {
            h.jobserver = 12;
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(
                d.reason == CtlReason::EntitlementChanged
                    && d.p_eff_int == 12
                    && d.applied_target == 12
                    && !d.resized
                    && d.unused_jobserver_leases == 0
            );
            h.jobserver = 16;
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(
                d.reason == CtlReason::EntitlementChanged
                    && d.p_eff_int == 16
                    && d.applied_target == 12
                    && !d.resized
                    && d.unused_jobserver_leases == 4
            );
        }
        // Entitlement growth from below the steal cap stops at the steal cap rather than jumping to 16.
        let mut g = WidthController::new(wct_active(), 197);
        let mut hg = WctHost {
            logical: 16,
            jobserver: 4,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dg = g.step(&wct_snap(&hg), obs);
        assert_eq!(dg.applied_target, 4);
        hg.jobserver = 16;
        dg = wct_epoch(&mut g, &mut hg, obs, WctLoad::Saturated(0), dg);
        assert!(
            dg.reason == CtlReason::EntitlementChanged
                && dg.p_eff_int == 16
                && dg.applied_target == 12
                && dg.unused_jobserver_leases == 4
        );
        // Growth when already above the steal cap holds width until sustained steal strikes.
        let mut s = WidthController::new(wct_active(), 199);
        let mut hs = WctHost {
            logical: 16,
            jobserver: 8,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut ds = s.step(&wct_snap(&hs), obs);
        assert_eq!(ds.applied_target, 8);
        hs.jobserver = 16;
        ds = wct_epoch(&mut s, &mut hs, obs, WctLoad::Saturated(0), ds);
        assert!(
            ds.reason == CtlReason::EntitlementChanged
                && ds.p_eff_int == 16
                && ds.applied_target == 8
                && !ds.resized
        );
        // Same return/reacquire stability when 25% steal comes from raw /proc/stat ticks.
        let mut r = WidthController::new(wct_active(), 211);
        let mut now: u64 = 1_000_000_000;
        let mut cpu: u64 = 0;
        let mut tot: u64 = 1000;
        let mut stl: u64 = 0;
        let mut dr = r.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 16,
                perf_cpus: 16,
                jobserver_ceiling: 16,
                cpu_total_ticks: tot,
                cpu_steal_ticks: stl,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
            },
            obs,
        );
        assert_eq!(dr.applied_target, 16);
        for _ in 0u32..2 {
            now += 230_000_000;
            cpu += 12 * 230_000_000;
            tot += 1000;
            stl += 250;
            dr = r.step(
                &TelemetrySnapshot {
                    now_ns: now,
                    logical_cpus: 16,
                    perf_cpus: 16,
                    proc_cpu_ns: cpu,
                    jobserver_ceiling: 16,
                    cpu_total_ticks: tot,
                    cpu_steal_ticks: stl,
                    quota_us: 0,
                    period_us: 100_000,
                    nr_periods: 0,
                    nr_throttled: 0,
                    throttled_us: 0,
                    psi_some_avg10_bp: 0,
                    pids_max: 0,
                    pids_current: 0,
                    cpu_steal_pm: 0,
                    mem_pressure_high: false,
                },
                obs,
            );
        }
        assert!(dr.applied_target == 12 && dr.unused_jobserver_leases == 4);
        now += 230_000_000;
        cpu += 9 * 230_000_000;
        tot += 1000;
        stl += 250;
        dr = r.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 16,
                perf_cpus: 16,
                proc_cpu_ns: cpu,
                jobserver_ceiling: 12,
                cpu_total_ticks: tot,
                cpu_steal_ticks: stl,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
            },
            obs,
        );
        assert!(dr.applied_target == 12 && !dr.resized);
        now += 230_000_000;
        cpu += 9 * 230_000_000;
        tot += 1000;
        stl += 250;
        dr = r.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 16,
                perf_cpus: 16,
                proc_cpu_ns: cpu,
                jobserver_ceiling: 16,
                cpu_total_ticks: tot,
                cpu_steal_ticks: stl,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
            },
            obs,
        );
        assert!(
            dr.reason == CtlReason::EntitlementChanged
                && dr.p_eff_int == 16
                && dr.applied_target == 12
                && !dr.resized
                && dr.unused_jobserver_leases == 4
        );
        Ok(())
    });
}

#[test]
fn continuous_psi_sheds_even_when_cfs_periods_alternate_between_excess_and_clean() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // Excess CFS first, then clean CFS, while PSI stays active.
        let mut a = WidthController::new(wct_active(), 223);
        let mut ha = WctHost {
            logical: 16,
            quota_us: 400_000,
            psi_bp: 5000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut da = a.step(&wct_snap(&ha), obs);
        assert_eq!(da.applied_target, 4);
        da = wct_epoch(&mut a, &mut ha, obs, WctLoad::Saturated(2000), da);
        assert!(da.reason == CtlReason::CfsThrottle && da.applied_target == 4 && !da.resized);
        da = wct_epoch(&mut a, &mut ha, obs, WctLoad::Saturated(0), da);
        assert!(da.reason == CtlReason::PsiPressure && da.applied_target == 3 && da.resized);
        // Clean CFS first, then excess CFS, while PSI stays active: sheds as PsiPressure, not CfsThrottle.
        let mut b = WidthController::new(wct_active(), 227);
        let mut hb = WctHost {
            logical: 16,
            quota_us: 400_000,
            psi_bp: 5000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut db = b.step(&wct_snap(&hb), obs);
        assert_eq!(db.applied_target, 4);
        db = wct_epoch(&mut b, &mut hb, obs, WctLoad::Saturated(0), db);
        assert!(db.reason == CtlReason::PsiPressure && db.applied_target == 4 && !db.resized);
        db = wct_epoch(&mut b, &mut hb, obs, WctLoad::Saturated(2000), db);
        assert!(db.reason == CtlReason::PsiPressure && db.applied_target == 3 && db.resized);
        // Sustained CFS throttle across a single steal epoch sheds as CfsThrottle (1/4), not VmSteal (1/2).
        let mut s = WidthController::new(wct_active(), 229);
        let mut hs = WctHost {
            logical: 32,
            quota_us: 1_600_000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut ds = s.step(&wct_snap(&hs), obs);
        assert_eq!(ds.applied_target, 16);
        ds = wct_epoch(&mut s, &mut hs, obs, WctLoad::Saturated(8000), ds);
        assert!(ds.reason == CtlReason::CfsThrottle && ds.applied_target == 16 && !ds.resized);
        hs.steal_pm = 500;
        ds = wct_epoch(&mut s, &mut hs, obs, WctLoad::Saturated(8000), ds);
        assert!(ds.reason == CtlReason::CfsThrottle && ds.applied_target == 12 && ds.resized);
        // A probe rejected on simultaneous PSI and CFS throttle preserves the PSI strike for the next clean period.
        let mut p = WidthController::new(wct_active(), 233);
        let mut hp = WctHost {
            logical: 16,
            quota_us: 400_000,
            psi_bp: 5000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dp = p.step(&wct_snap(&hp), obs);
        for _ in 0u32..2 {
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        }
        assert_eq!(dp.applied_target, 3);
        hp.psi_bp = 0;
        for _ in 0u32..4 {
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        }
        assert!(dp.phase == CtlPhase::ProbeUp && dp.applied_target == 4);
        hp.psi_bp = 5000;
        dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(2000), dp);
        assert!(dp.reason == CtlReason::ProbeRejected && dp.applied_target == 3);
        dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        assert!(dp.reason == CtlReason::PsiPressure && dp.applied_target == 2 && dp.resized);
        Ok(())
    });
}

#[test]
fn persistent_psi_does_not_oscillate_across_lease_return_and_reacquisition() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut c = WidthController::new(wct_active(), 239);
        let mut h = WctHost {
            logical: 16,
            jobserver: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 16);
        for _ in 0u32..2 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert!(
            d.reason == CtlReason::PsiPressure
                && d.applied_target == 12
                && d.unused_jobserver_leases == 4
        );
        // Returning and immediately reacquiring leases never jumps back to 16; width descends to 8.
        let mut prev = d.applied_target;
        h.jobserver = 12;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::EntitlementChanged && d.applied_target == 12 && !d.resized);
        for _ in 0u32..6 {
            h.jobserver = 16;
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target <= prev && d.applied_target < 16);
            prev = d.applied_target;
            h.jobserver = d.applied_target;
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target <= prev);
            prev = d.applied_target;
        }
        assert_eq!(d.applied_target, 8);
        // Load-dependent PSI that vanishes at the shed width (8) still probes instead of snapping to 16
        // when leases are reacquired after cooldown.
        let mut l = WidthController::new(wct_active(), 241);
        let mut hl = WctHost {
            logical: 16,
            jobserver: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dl = l.step(&wct_snap(&hl), obs);
        for _ in 0u32..6 {
            dl = wct_epoch(&mut l, &mut hl, obs, WctLoad::Saturated(0), dl);
            hl.jobserver = dl.applied_target;
        }
        assert!(dl.applied_target == 8 && hl.jobserver == 8);
        hl.psi_bp = 0;
        for _ in 0u32..6 {
            dl = wct_epoch(&mut l, &mut hl, obs, WctLoad::Saturated(0), dl);
        }
        hl.jobserver = 16;
        dl = wct_epoch(&mut l, &mut hl, obs, WctLoad::Saturated(0), dl);
        assert!(dl.reason == CtlReason::ProbeStart && dl.applied_target == 9 && dl.resized);
        hl.psi_bp = 3000;
        dl = wct_epoch(&mut l, &mut hl, obs, WctLoad::Saturated(0), dl);
        assert!(dl.reason == CtlReason::ProbeRejected && dl.applied_target == 8);
        Ok(())
    });
}

#[test]
fn simultaneous_25_steal_and_persistent_psi_does_not_oscillate_on_lease_churn() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // Starting from 16: steal sheds to 12, then PSI sheds 12 -> 9 -> 8 across lease return/reacquire.
        let mut c = WidthController::new(wct_active(), 251);
        let mut h = WctHost {
            logical: 16,
            jobserver: 16,
            steal_pm: 250,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..2 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert_eq!(d.applied_target, 12);
        let mut prev = d.applied_target;
        for _ in 0u32..6 {
            h.jobserver = d.applied_target;
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target <= prev);
            prev = d.applied_target;
            h.jobserver = 16;
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target <= prev);
            prev = d.applied_target;
        }
        assert_eq!(d.applied_target, 8);
        // Starting from 12 leases: PSI sheds 12 -> 9, and alternating 9/12 descends to 6 instead of 9 <-> 12.
        let mut b = WidthController::new(wct_active(), 257);
        let mut hb = WctHost {
            logical: 16,
            jobserver: 12,
            steal_pm: 250,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut db = b.step(&wct_snap(&hb), obs);
        assert_eq!(db.applied_target, 12);
        for _ in 0u32..2 {
            db = wct_epoch(&mut b, &mut hb, obs, WctLoad::Saturated(0), db);
        }
        assert_eq!(db.applied_target, 9);
        let mut prev_b = db.applied_target;
        for _ in 0u32..6 {
            hb.jobserver = 9;
            db = wct_epoch(&mut b, &mut hb, obs, WctLoad::Saturated(0), db);
            assert!(db.applied_target <= prev_b && db.applied_target < 12);
            prev_b = db.applied_target;
            hb.jobserver = 12;
            db = wct_epoch(&mut b, &mut hb, obs, WctLoad::Saturated(0), db);
            assert!(db.applied_target <= prev_b && db.applied_target < 12);
            prev_b = db.applied_target;
        }
        assert_eq!(db.applied_target, 6);
        Ok(())
    });
}

#[test]
fn alternating_8_and_16_leases_do_not_starve_shedding_under_persistent_75_steal() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // After shedding 16 -> 8, alternating 8/16 still accumulates strikes and reaches steal share 4.
        let mut c = WidthController::new(wct_active(), 263);
        let mut h = WctHost {
            logical: 16,
            jobserver: 16,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..2 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert!(d.applied_target == 8 && d.reason == CtlReason::VmSteal);
        h.jobserver = 8;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.applied_target == 8 && d.reason == CtlReason::EntitlementChanged);
        h.jobserver = 16;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(
            d.applied_target == 4
                && d.reason == CtlReason::VmSteal
                && d.unused_jobserver_leases == 12
        );
        for _ in 0u32..6 {
            h.jobserver = 8;
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target == 4 && !d.resized);
            h.jobserver = 16;
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target == 4 && !d.resized);
        }
        // External drop 16 -> 8 followed by alternating 8/16 also converges to 4.
        let mut e = WidthController::new(wct_active(), 269);
        let mut he = WctHost {
            logical: 16,
            jobserver: 16,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut de = e.step(&wct_snap(&he), obs);
        for _ in 0u32..4 {
            he.jobserver = 8;
            de = wct_epoch(&mut e, &mut he, obs, WctLoad::Saturated(0), de);
            he.jobserver = 16;
            de = wct_epoch(&mut e, &mut he, obs, WctLoad::Saturated(0), de);
        }
        assert_eq!(de.applied_target, 4);
        Ok(())
    });
}

#[test]
fn alternating_leases_do_not_starve_shedding_under_persistent_psi_or_cfs_throttle() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // Alternating 8/16 leases on a 12-CPU quota under persistent PSI converges 12 -> 8 -> 6.
        let mut q = WidthController::new(wct_active(), 271);
        let mut hq = WctHost {
            logical: 16,
            quota_us: 1_200_000,
            jobserver: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dq = q.step(&wct_snap(&hq), obs);
        assert_eq!(dq.applied_target, 12);
        for _ in 0u32..4 {
            hq.jobserver = 8;
            dq = wct_epoch(&mut q, &mut hq, obs, WctLoad::Saturated(0), dq);
            hq.jobserver = 16;
            dq = wct_epoch(&mut q, &mut hq, obs, WctLoad::Saturated(0), dq);
        }
        assert_eq!(dq.applied_target, 6);
        // Alternating 12/16 leases on a 16-CPU host under persistent PSI converges 16 -> 12 -> 9 -> 8.
        let mut p = WidthController::new(wct_active(), 277);
        let mut hp = WctHost {
            logical: 16,
            jobserver: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dp = p.step(&wct_snap(&hp), obs);
        for _ in 0u32..4 {
            hp.jobserver = 12;
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
            hp.jobserver = 16;
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        }
        assert_eq!(dp.applied_target, 8);
        // Alternating 8/16 leases on a 16-CPU host under persistent PSI holds at 8 and never jumps to 16.
        let mut a = WidthController::new(wct_active(), 281);
        let mut ha = WctHost {
            logical: 16,
            jobserver: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut da = a.step(&wct_snap(&ha), obs);
        for _ in 0u32..4 {
            ha.jobserver = 8;
            da = wct_epoch(&mut a, &mut ha, obs, WctLoad::Saturated(0), da);
            assert_eq!(da.applied_target, 8);
            ha.jobserver = 16;
            da = wct_epoch(&mut a, &mut ha, obs, WctLoad::Saturated(0), da);
            assert_eq!(da.applied_target, 8);
        }
        // Alternating 12/16 leases under persistent CFS throttle converges 16 -> 12 -> 9 -> 8.
        let mut f = WidthController::new(wct_active(), 283);
        let mut hf = WctHost {
            logical: 32,
            quota_us: 1_600_000,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut df = f.step(&wct_snap(&hf), obs);
        for _ in 0u32..4 {
            hf.jobserver = 12;
            df = wct_epoch(&mut f, &mut hf, obs, WctLoad::Saturated(12000), df);
            hf.jobserver = 16;
            df = wct_epoch(&mut f, &mut hf, obs, WctLoad::Saturated(12000), df);
        }
        assert_eq!(df.applied_target, 8);
        // External lease drop below current width with active PSI clamps without double-shedding, then sheds.
        let mut x = WidthController::new(wct_active(), 293);
        let mut hx = WctHost {
            logical: 16,
            jobserver: 16,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dx = x.step(&wct_snap(&hx), obs);
        dx = wct_epoch(&mut x, &mut hx, obs, WctLoad::Saturated(0), dx);
        assert!(dx.applied_target == 16 && dx.reason == CtlReason::PsiPressure);
        hx.jobserver = 12;
        dx = wct_epoch(&mut x, &mut hx, obs, WctLoad::Saturated(0), dx);
        assert!(dx.reason == CtlReason::EntitlementChanged && dx.applied_target == 12);
        dx = wct_epoch(&mut x, &mut hx, obs, WctLoad::Saturated(0), dx);
        assert!(dx.applied_target == 12 && !dx.resized);
        dx = wct_epoch(&mut x, &mut hx, obs, WctLoad::Saturated(0), dx);
        assert!(dx.applied_target == 9 && dx.reason == CtlReason::PsiPressure);
        // Entitlement growth does not jump into active wake lag or unresolved pending CFS throttle.
        let mut w = WidthController::new(wct_active(), 307);
        let mut hw = WctHost {
            logical: 16,
            jobserver: 4,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let lag = CtlObs {
            has_any_backlog: true,
            codel_min_wake_lag_ns: 5_000_000,
            mutex_contended: false,
            tasks_completed: 0,
        };
        let mut dw = w.step(&wct_snap(&hw), lag);
        hw.jobserver = 16;
        dw = wct_epoch(&mut w, &mut hw, lag, WctLoad::Fixed(1000), dw);
        assert!(
            dw.reason == CtlReason::EntitlementChanged && dw.applied_target == 4 && !dw.resized
        );
        let mut u = WidthController::new(wct_active(), 311);
        let mut hu = WctHost {
            logical: 16,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            jobserver: 4,
            nr_periods: 1,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut du = u.step(&wct_snap(&hu), obs);
        assert_eq!(du.applied_target, 4);
        hu.now_ns += 230_000_000;
        hu.proc_cpu_ns += 4 * 230_000_000;
        hu.nr_periods += 1;
        hu.throttled_us += 2_000_000;
        du = u.step(&wct_snap(&hu), obs);
        assert!(du.reason == CtlReason::CfsThrottle && du.applied_target == 4);
        hu.now_ns += 230_000_000;
        hu.proc_cpu_ns += 4 * 230_000_000;
        hu.jobserver = 16;
        du = u.step(&wct_snap(&hu), obs);
        assert!(
            du.reason == CtlReason::EntitlementChanged && du.applied_target == 4 && !du.resized
        );
        Ok(())
    });
}

#[test]
fn clean_entitlement_shrink_and_grow_still_recovers_immediately_and_clears_stale_strikes() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut c = WidthController::new(wct_active(), 313);
        let mut h = WctHost {
            logical: 16,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 16);
        h.jobserver = 8;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::EntitlementChanged && d.applied_target == 8 && d.resized);
        h.jobserver = 16;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::EntitlementChanged && d.applied_target == 16 && d.resized);
        // A single PSI strike followed by a clean entitlement change does not shed on the next PSI epoch.
        h.psi_bp = 3000;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 16 && !d.resized);
        h.psi_bp = 0;
        h.logical = 20;
        h.jobserver = 20;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::EntitlementChanged && d.applied_target == 20);
        h.psi_bp = 3000;
        d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        assert!(d.reason == CtlReason::PsiPressure && d.applied_target == 20 && !d.resized);
        // After shedding and probing back to full width cleanly, a later clean shrink/grow snaps back.
        let mut r = WidthController::new(wct_active(), 317);
        let mut hr = WctHost {
            logical: 8,
            jobserver: 8,
            psi_bp: 3000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dr = r.step(&wct_snap(&hr), obs);
        for _ in 0u32..2 {
            dr = wct_epoch(&mut r, &mut hr, obs, WctLoad::Saturated(0), dr);
        }
        assert_eq!(dr.applied_target, 6);
        hr.jobserver = 6;
        hr.psi_bp = 0;
        dr = wct_epoch(&mut r, &mut hr, obs, WctLoad::Saturated(0), dr);
        hr.jobserver = 8;
        dr = wct_epoch(&mut r, &mut hr, obs, WctLoad::Saturated(0), dr);
        assert!(
            dr.reason == CtlReason::EntitlementChanged && dr.applied_target == 6 && !dr.resized
        );
        for _ in 0u32..10 {
            dr = wct_epoch(&mut r, &mut hr, obs, WctLoad::Saturated(0), dr);
        }
        assert!(dr.applied_target == 8 && dr.phase == CtlPhase::Cruise);
        hr.jobserver = 4;
        dr = wct_epoch(&mut r, &mut hr, obs, WctLoad::Saturated(0), dr);
        assert_eq!(dr.applied_target, 4);
        hr.jobserver = 8;
        dr = wct_epoch(&mut r, &mut hr, obs, WctLoad::Saturated(0), dr);
        assert!(dr.reason == CtlReason::EntitlementChanged && dr.applied_target == 8 && dr.resized);
        Ok(())
    });
}

#[test]
fn clean_recovery_climbs_to_full_entitlement_under_alternating_leases_after_steal_drain() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // 75% steal drains 16 -> 4; clearing steal and alternating 8/16, 16/8, or 1/16 recovers fully.
        let lows = [8u32, 16, 1];
        for &lo in lows.iter() {
            let mut c = WidthController::new(wct_active(), 331);
            let mut h = WctHost {
                logical: 16,
                jobserver: 16,
                steal_pm: 750,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                psi_bp: 0,
                mem_high: false,
                count_periods: true,
                cpu_cap_pm: 0,
            };
            let mut d = c.step(&wct_snap(&h), obs);
            for _ in 0u32..12 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            }
            assert_eq!(d.applied_target, 4);
            h.steal_pm = 0;
            for i in 0u32..60 {
                h.jobserver = if lo == 16 {
                    if i % 2 == 0 { 16 } else { 8 }
                } else if i % 2 == 0 {
                    lo
                } else {
                    16
                };
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
                if i >= 40 {
                    assert_eq!(d.applied_target, d.p_eff_int);
                }
            }
        }
        // Partial recovery when steal eases 75% -> 25% under alternating 8/16 stops at min(ent, 12).
        let mut p = WidthController::new(wct_active(), 337);
        let mut hp = WctHost {
            logical: 16,
            jobserver: 16,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dp = p.step(&wct_snap(&hp), obs);
        for _ in 0u32..12 {
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
        }
        assert_eq!(dp.applied_target, 4);
        hp.steal_pm = 250;
        for i in 0u32..60 {
            hp.jobserver = if i % 2 == 0 { 8 } else { 16 };
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
            let want: u32 = if dp.p_eff_int < 12 { dp.p_eff_int } else { 12 };
            assert!(dp.applied_target <= want);
            if i >= 35 {
                assert_eq!(dp.applied_target, want);
            }
        }
        // Idle recovery under alternating 8/16 restores to each live lease ceiling.
        let idle = CtlObs {
            has_any_backlog: false,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut q = WidthController::new(wct_active(), 347);
        let mut hq = WctHost {
            logical: 16,
            jobserver: 16,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dq = q.step(&wct_snap(&hq), obs);
        for _ in 0u32..12 {
            dq = wct_epoch(&mut q, &mut hq, obs, WctLoad::Saturated(0), dq);
        }
        assert_eq!(dq.applied_target, 4);
        hq.steal_pm = 0;
        for i in 0u32..20 {
            hq.jobserver = if i % 2 == 0 { 8 } else { 16 };
            dq = wct_epoch(&mut q, &mut hq, idle, WctLoad::Fixed(0), dq);
            if i >= 5 {
                assert_eq!(dq.applied_target, dq.p_eff_int);
            }
        }
        Ok(())
    });
}

#[test]
fn sustained_1_s_cfs_throttle_at_200_ms_zero_jitter_epochs_settles_to_floor_without_oscillating() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let cfg = CtlConfig {
            mode: CtlMode::Active,
            epoch_base_ns: 200_000_000,
            epoch_jitter_ns: 0,
            wake_lag_codel_ns: 2_000_000,
            keep_warm_floor: true,
            steal_shrink_pm: 100,
            throttle_excess_pm: 100,
            psi_shrink_bp: 1500,
            probe_gain_num: 500,
            cooldown_epochs: 3,
            max_slots: 256,
        };
        let modes = [true, false];
        for &count_periods in modes.iter() {
            let mut c = WidthController::new(cfg, 349);
            let mut h = WctHost {
                logical: 32,
                quota_us: 16_000_000,
                period_us: 1_000_000,
                count_periods,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                phase_ns: 0,
                steal_pm: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                cpu_cap_pm: 0,
            };
            let mut d = c.step(&wct_snap(&h), obs);
            assert_eq!(d.applied_target, 16);
            let mut prev = d.applied_target;
            let mut saw12 = false;
            for _ in 0u32..120 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(12_000), d);
                assert!(d.applied_target <= prev && d.phase != CtlPhase::ProbeUp);
                if d.applied_target == 12 {
                    saw12 = true;
                }
                prev = d.applied_target;
            }
            assert!(saw12 && d.applied_target == 8);
            // Clearing extra demand recovers cleanly to 16 once a clean period passes.
            for _ in 0u32..40 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            }
            assert!(d.applied_target == 16 && d.phase == CtlPhase::Cruise);
        }
        // Alternating 12/16 leases under the same 1 s CFS / 200 ms zero-jitter tape settles to 8 and recovers.
        let mut a = WidthController::new(cfg, 353);
        let mut ha = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut da = a.step(&wct_snap(&ha), obs);
        for i in 0u32..120 {
            ha.jobserver = if i % 2 == 0 { 12 } else { 16 };
            da = wct_epoch(&mut a, &mut ha, obs, WctLoad::Saturated(12_000), da);
            if i >= 40 {
                assert!(da.applied_target == 8 && da.phase != CtlPhase::ProbeUp);
            }
        }
        for i in 0u32..60 {
            ha.jobserver = if i % 2 == 0 { 8 } else { 16 };
            da = wct_epoch(&mut a, &mut ha, obs, WctLoad::Saturated(0), da);
            if i >= 45 {
                assert_eq!(da.applied_target, da.p_eff_int);
            }
        }
        // Zero configured cooldown still never probes while CFS throttle remains pending.
        let mut z = WidthController::new(
            CtlConfig {
                mode: CtlMode::Active,
                epoch_base_ns: 200_000_000,
                epoch_jitter_ns: 0,
                cooldown_epochs: 0,
                wake_lag_codel_ns: 2_000_000,
                keep_warm_floor: true,
                steal_shrink_pm: 100,
                throttle_excess_pm: 100,
                psi_shrink_bp: 1500,
                probe_gain_num: 500,
                max_slots: 256,
            },
            359,
        );
        let mut hz = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dz = z.step(&wct_snap(&hz), obs);
        let mut prev_z = dz.applied_target;
        for _ in 0u32..80 {
            dz = wct_epoch(&mut z, &mut hz, obs, WctLoad::Saturated(12_000), dz);
            assert!(dz.applied_target <= prev_z && dz.phase != CtlPhase::ProbeUp);
            prev_z = dz.applied_target;
        }
        assert_eq!(dz.applied_target, 8);
        // An idle epoch inside an unresolved throttled period holds until a clean period completes.
        let mut m = WidthController::new(cfg, 367);
        let mut hm = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dm = m.step(&wct_snap(&hm), obs);
        for _ in 0u32..10 {
            dm = wct_epoch(&mut m, &mut hm, obs, WctLoad::Saturated(12_000), dm);
        }
        assert_eq!(dm.applied_target, 12);
        let idle = CtlObs {
            has_any_backlog: false,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        for _ in 0u32..4 {
            dm = wct_epoch(&mut m, &mut hm, idle, WctLoad::Fixed(0), dm);
            assert_eq!(dm.applied_target, 12);
        }
        dm = wct_epoch(&mut m, &mut hm, idle, WctLoad::Fixed(0), dm);
        assert!(dm.applied_target == 16 && dm.reason == CtlReason::IdleHold);
        Ok(())
    });
}

#[test]
fn rejected_probes_block_pending_throttle_probes_preserve_strikes_and_back_off_cooldown() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let cfg = CtlConfig {
            mode: CtlMode::Active,
            epoch_base_ns: 200_000_000,
            epoch_jitter_ns: 0,
            wake_lag_codel_ns: 2_000_000,
            keep_warm_floor: true,
            steal_shrink_pm: 100,
            throttle_excess_pm: 100,
            psi_shrink_bp: 1500,
            probe_gain_num: 500,
            cooldown_epochs: 3,
            max_slots: 256,
        };
        let mut c = WidthController::new(cfg, 373);
        let mut h = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..10 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(12_000), d);
        }
        assert_eq!(d.applied_target, 12);
        for _ in 0u32..5 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert!(d.phase == CtlPhase::ProbeUp && d.applied_target == 13);
        // A throttled CFS boundary rejects 13 -> 12 and records the first strike; unresolved epochs
        // must not probe even after cooldown expires, and the next boundary sheds 12 -> 9.
        h.now_ns += 200_000_000;
        h.nr_periods += 1;
        h.throttled_us += 9_000_000;
        h.proc_cpu_ns += 16_000 * 200_000;
        d = c.step(&wct_snap(&h), obs);
        assert!(d.reason == CtlReason::ProbeRejected && d.applied_target == 12);
        for _ in 0u32..4 {
            h.now_ns += 200_000_000;
            h.proc_cpu_ns += 16_000 * 200_000;
            d = c.step(&wct_snap(&h), obs);
            assert!(d.applied_target == 12 && d.phase != CtlPhase::ProbeUp);
        }
        h.now_ns += 200_000_000;
        h.nr_periods += 1;
        h.throttled_us += 8_000_000;
        h.proc_cpu_ns += 16_000 * 200_000;
        d = c.step(&wct_snap(&h), obs);
        assert!(d.reason == CtlReason::CfsThrottle && d.applied_target == 9 && d.resized);
        // Repeated load-dependent PSI rejections (clean at <= 8, PSI at >= 9) back off exponentially
        // under alternating 8/16 leases, and repeated steal rejections do the same.
        let mut p = WidthController::new(wct_active(), 379);
        let mut hp = WctHost {
            logical: 16,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dp = p.step(&wct_snap(&hp), obs);
        let mut psi_probes: u32 = 0;
        for i in 0u32..140 {
            hp.psi_bp = if dp.applied_target >= 9 { 3000 } else { 0 };
            hp.jobserver = if i % 2 == 0 { 8 } else { 16 };
            dp = wct_epoch(&mut p, &mut hp, obs, WctLoad::Saturated(0), dp);
            assert!(dp.applied_target <= 9);
            if dp.phase == CtlPhase::ProbeUp {
                psi_probes += 1;
            }
        }
        assert!(psi_probes >= 2 && psi_probes <= 6);
        let mut s = WidthController::new(wct_active(), 383);
        let mut hs = WctHost {
            logical: 16,
            steal_pm: 250,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut ds = s.step(&wct_snap(&hs), obs);
        for _ in 0u32..2 {
            ds = wct_epoch(&mut s, &mut hs, obs, WctLoad::Saturated(0), ds);
        }
        assert_eq!(ds.applied_target, 12);
        let mut steal_rejects: u32 = 0;
        for _ in 0u32..140 {
            hs.steal_pm = if ds.phase == CtlPhase::ProbeUp {
                250
            } else {
                0
            };
            ds = wct_epoch(&mut s, &mut hs, obs, WctLoad::Saturated(0), ds);
            assert!(ds.applied_target <= 13);
            if ds.reason == CtlReason::ProbeRejected {
                steal_rejects += 1;
            }
        }
        assert!(steal_rejects >= 2 && steal_rejects <= 6);
        Ok(())
    });
}

#[test]
fn clean_recovery_climbs_under_alternating_cpu_and_quota_churn_after_steal_drain() {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // Alternating 15/16 logical CPUs (both phases) recovers cleanly instead of bouncing 5 -> 4.
        let starts: [u32; 2] = [15, 16];
        for &first in starts.iter() {
            let mut c = WidthController::new(wct_active(), 389);
            let mut h = WctHost {
                logical: 16,
                steal_pm: 750,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                quota_us: 0,
                period_us: 100_000,
                phase_ns: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                count_periods: true,
                cpu_cap_pm: 0,
            };
            let mut d = c.step(&wct_snap(&h), obs);
            for _ in 0u32..12 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            }
            assert_eq!(d.applied_target, 4);
            h.steal_pm = 0;
            for i in 0u32..60 {
                h.logical = if i % 2 == 0 {
                    first
                } else if first == 15 {
                    16
                } else {
                    15
                };
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
                assert!(d.reason != CtlReason::ProbeRejected);
                if i >= 20 {
                    assert_eq!(d.applied_target, d.p_eff_int);
                }
            }
            h.logical = 16;
            for _ in 0u32..4 {
                d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            }
            assert!(d.applied_target == 16 && d.phase == CtlPhase::Cruise);
        }
        // Alternating 15/16 cgroup quotas (with and without period counts) also recovers cleanly.
        let modes: [bool; 2] = [true, false];
        for &count_periods in modes.iter() {
            let mut q = WidthController::new(wct_active(), 397);
            let mut hq = WctHost {
                logical: 32,
                quota_us: 1_600_000,
                period_us: 100_000,
                count_periods,
                steal_pm: 750,
                now_ns: 1_000_000_000,
                proc_cpu_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                phase_ns: 0,
                psi_bp: 0,
                mem_high: false,
                jobserver: 0,
                cpu_cap_pm: 0,
            };
            let mut dq = q.step(&wct_snap(&hq), obs);
            for _ in 0u32..12 {
                dq = wct_epoch(&mut q, &mut hq, obs, WctLoad::Saturated(0), dq);
            }
            assert_eq!(dq.applied_target, 4);
            hq.steal_pm = 0;
            for i in 0u32..60 {
                hq.quota_us = if i % 2 == 0 { 1_500_000 } else { 1_600_000 };
                dq = wct_epoch(&mut q, &mut hq, obs, WctLoad::Saturated(0), dq);
                assert!(dq.reason != CtlReason::ProbeRejected);
                if i >= 20 {
                    assert_eq!(dq.applied_target, dq.p_eff_int);
                }
            }
        }
        // Deeper 8/16 logical CPU churn climbs to 8 without stalling at 4 and finishes cleanly at 16.
        let mut m = WidthController::new(wct_active(), 401);
        let mut hm = WctHost {
            logical: 16,
            steal_pm: 750,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            quota_us: 0,
            period_us: 100_000,
            phase_ns: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dm = m.step(&wct_snap(&hm), obs);
        for _ in 0u32..12 {
            dm = wct_epoch(&mut m, &mut hm, obs, WctLoad::Saturated(0), dm);
        }
        assert_eq!(dm.applied_target, 4);
        hm.steal_pm = 0;
        for i in 0u32..40 {
            hm.logical = if i % 2 == 0 { 8 } else { 16 };
            dm = wct_epoch(&mut m, &mut hm, obs, WctLoad::Saturated(0), dm);
            assert!(dm.reason != CtlReason::ProbeRejected);
            if i >= 20 {
                assert!(dm.applied_target >= 8);
            }
        }
        hm.logical = 16;
        for _ in 0u32..20 {
            dm = wct_epoch(&mut m, &mut hm, obs, WctLoad::Saturated(0), dm);
        }
        assert!(dm.applied_target == 16 && dm.phase == CtlPhase::Cruise);
        Ok(())
    });
}

#[test]
fn wall_time_fallback_never_false_sheds_fractional_quota_across_multi_boundary_windows() {
    rt::testing::check(|| {
        // Regression counterexamples: missing period counts, two boundaries per jittered epoch.
        assert_eq!(
            wct_quota_resizes_period(172_500, 138_000, 2, 39_000_000, false, 0, 2),
            0
        );
        assert_eq!(
            wct_quota_resizes_period(172_500, 138_000, 2, 39_000_000, false, 0, 40),
            0
        );
        assert_eq!(
            wct_quota_resizes_period(146_300, 133_000, 2, 77_000_000, false, 0, 2),
            0
        );
        assert_eq!(
            wct_quota_resizes_period(146_300, 133_000, 2, 77_000_000, false, 0, 40),
            0
        );
        // Sweep phases across the full 138 ms period: zero resizes naturally, real shed under excess.
        for k in 0u64..12 {
            let phase = k * 11_500_000;
            assert_eq!(
                wct_quota_resizes_period(172_500, 138_000, 2, phase, false, 0, 40),
                0
            );
            let excess = wct_quota_resizes_period(172_500, 138_000, 2, phase, false, 1000, 40);
            assert!(excess > 0 && excess < 999);
        }
        // A single genuine spike followed by natural fractional boundary crossings must not shed.
        let mut c = WidthController::new(wct_active(), 409);
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut h = WctHost {
            logical: 16,
            quota_us: 172_500,
            period_us: 138_000,
            count_periods: false,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 2);
        h.now_ns += 211_952_706;
        h.throttled_us += 600_000;
        h.proc_cpu_ns += 1250 * 211_952_706 / 1000;
        d = c.step(&wct_snap(&h), obs);
        assert!(d.reason == CtlReason::CfsThrottle && d.applied_target == 2 && !d.resized);
        h.now_ns += 212_497_088;
        h.throttled_us += 207_000;
        h.proc_cpu_ns += 1250 * 212_497_088 / 1000;
        d = c.step(&wct_snap(&h), obs);
        assert!(d.applied_target == 2 && !d.resized && d.reason != CtlReason::CfsThrottle);
        Ok(())
    });
}

#[test]
fn wall_time_fallback_sheds_sustained_excess_at_200_ms_fractional_period_and_recovers() {
    rt::testing::check(|| {
        // Exact round-5 counterexample: 250/200 ms (1.25 CPU) without period counts must shed 2 -> 1.
        assert_eq!(
            wct_quota_resizes_period(250_000, 200_000, 2, 0, false, 1000, 1000),
            1
        );
        // Sweep phases across 200 ms and 138 ms periods: zero false sheds naturally, real shed under excess.
        for k in 0u64..10 {
            let phase_200 = k * 20_000_000;
            let phase_138 = k * 13_800_000;
            assert_eq!(
                wct_quota_resizes_period(250_000, 200_000, 2, phase_200, false, 0, 60),
                0
            );
            assert_eq!(
                wct_quota_resizes_period(350_000, 200_000, 2, phase_200, false, 0, 60),
                0
            );
            assert_eq!(
                wct_quota_resizes_period(172_500, 138_000, 2, phase_138, false, 0, 60),
                0
            );
            // Exact threshold (475 per mille) never sheds; sustained excess (+1000 mCPU) always sheds.
            assert_eq!(
                wct_quota_resizes_period(250_000, 200_000, 2, phase_200, false, 200, 60),
                0
            );
            assert_eq!(
                wct_quota_resizes_period(250_000, 200_000, 2, phase_200, false, 1000, 40),
                1
            );
            let r350 = wct_quota_resizes_period(350_000, 200_000, 2, phase_200, false, 1000, 40);
            assert!(r350 > 0 && r350 < 999);
        }
        // Shed under excess demand, then recover cleanly to 2 and hold steady once extra stops.
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut c = WidthController::new(wct_active(), 0x5eed);
        let mut h = WctHost {
            logical: 16,
            quota_us: 250_000,
            period_us: 200_000,
            count_periods: false,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        assert_eq!(d.applied_target, 2);
        for _ in 0u32..12 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(1000), d);
        }
        assert_eq!(d.applied_target, 1);
        let mut recovered = false;
        for _ in 0u32..40 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            if d.applied_target == 2 && d.phase == CtlPhase::Cruise {
                recovered = true;
            }
        }
        assert!(recovered && d.applied_target == 2 && d.phase == CtlPhase::Cruise);
        for _ in 0u32..20 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
            assert!(d.applied_target == 2 && !d.resized);
        }
        // Small quota wobble across epochs preserves the normalized fallback window.
        let mut w = WidthController::new(wct_active(), 419);
        let mut hw = WctHost {
            logical: 16,
            quota_us: 250_000,
            period_us: 200_000,
            count_periods: false,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            cpu_cap_pm: 0,
        };
        let mut dw = w.step(&wct_snap(&hw), obs);
        for i in 0u32..20 {
            hw.quota_us = if i % 2 == 0 { 250_000 } else { 250_200 };
            dw = wct_epoch(&mut w, &mut hw, obs, WctLoad::Saturated(0), dw);
            assert!(dw.applied_target == 2 && !dw.resized);
        }
        let mut wobble_shed = false;
        for i in 0u32..20 {
            hw.quota_us = if i % 2 == 0 { 250_000 } else { 250_200 };
            dw = wct_epoch(&mut w, &mut hw, obs, WctLoad::Saturated(1000), dw);
            if dw.applied_target == 1 {
                wobble_shed = true;
            }
        }
        assert!(wobble_shed);
        // Clamping width or seeing nr_periods clears unconfirmed fallback windows, so natural crossings
        // afterward cannot combine with stale pre-clamp throttle into a spurious strike.
        let mut cl = WidthController::new(wct_active(), 421);
        let mut hcl = WctHost {
            logical: 16,
            quota_us: 250_000,
            period_us: 200_000,
            jobserver: 2,
            count_periods: false,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            cpu_cap_pm: 0,
        };
        let mut dcl = cl.step(&wct_snap(&hcl), obs);
        assert_eq!(dcl.applied_target, 2);
        hcl.now_ns += 230_000_000;
        hcl.throttled_us += 350_000;
        hcl.proc_cpu_ns += 1250 * 230_000_000 / 1000;
        hcl.jobserver = 1;
        dcl = cl.step(&wct_snap(&hcl), obs);
        assert_eq!(dcl.applied_target, 1);
        hcl.quota_us = 125_000;
        hcl.now_ns += 230_000_000;
        hcl.throttled_us += 150_000;
        hcl.proc_cpu_ns += 625 * 230_000_000 / 1000;
        dcl = cl.step(&wct_snap(&hcl), obs);
        assert!(dcl.applied_target == 1 && dcl.reason != CtlReason::CfsThrottle);
        Ok(())
    });
}

#[test]
fn pending_counted_cfs_throttle_clears_on_quota_removal_stalled_nr_periods_and_mode_drop_without_expiring_early()
 {
    rt::testing::check(|| {
        let obs = CtlObs {
            has_any_backlog: true,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let cfg = CtlConfig {
            mode: CtlMode::Active,
            epoch_base_ns: 200_000_000,
            epoch_jitter_ns: 0,
            wake_lag_codel_ns: 2_000_000,
            keep_warm_floor: true,
            steal_shrink_pm: 100,
            throttle_excess_pm: 100,
            psi_shrink_bp: 1500,
            probe_gain_num: 500,
            cooldown_epochs: 3,
            max_slots: 256,
        };
        // Exact round-6 counterexample: 1 s / 200 ms counted tape for 10 epochs reaches 12 with
        // nr_periods = 2; removing quota leaves nr_periods = 2 forever and must recover to full width.
        let mut c = WidthController::new(cfg, 431);
        let mut h = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut d = c.step(&wct_snap(&h), obs);
        for _ in 0u32..10 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(12_000), d);
        }
        assert!(d.applied_target == 12 && h.nr_periods == 2);
        h.quota_us = 0;
        for _ in 0u32..30 {
            d = wct_epoch(&mut c, &mut h, obs, WctLoad::Saturated(0), d);
        }
        assert!(
            d.applied_target == 32
                && d.p_eff_int == 32
                && d.phase == CtlPhase::Cruise
                && h.nr_periods == 2
        );
        // Same with a 16-slot entitlement: recovers to 16, and re-enabling quota causes no phantom burst.
        let mut cj = WidthController::new(cfg, 433);
        let mut hj = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dj = cj.step(&wct_snap(&hj), obs);
        for _ in 0u32..10 {
            dj = wct_epoch(&mut cj, &mut hj, obs, WctLoad::Saturated(12_000), dj);
        }
        assert!(dj.applied_target == 12 && hj.nr_periods == 2);
        hj.quota_us = 0;
        for _ in 0u32..10 {
            dj = wct_epoch(&mut cj, &mut hj, obs, WctLoad::Saturated(0), dj);
        }
        assert!(dj.applied_target == 16 && dj.phase == CtlPhase::Cruise && hj.nr_periods == 2);
        hj.quota_us = 16_000_000;
        for _ in 0u32..15 {
            dj = wct_epoch(&mut cj, &mut hj, obs, WctLoad::Saturated(0), dj);
            assert!(dj.applied_target == 16 && !dj.resized && dj.reason == CtlReason::Steady);
        }
        // Same-tick throttle flush on quota removal stays pending until the first zero-throttle tick.
        let mut cf = WidthController::new(
            CtlConfig {
                mode: CtlMode::Active,
                epoch_base_ns: 200_000_000,
                epoch_jitter_ns: 0,
                cooldown_epochs: 0,
                wake_lag_codel_ns: 2_000_000,
                keep_warm_floor: true,
                steal_shrink_pm: 100,
                throttle_excess_pm: 100,
                psi_shrink_bp: 1500,
                probe_gain_num: 500,
                max_slots: 256,
            },
            439,
        );
        let mut hf = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut df = cf.step(&wct_snap(&hf), obs);
        for _ in 0u32..10 {
            df = wct_epoch(&mut cf, &mut hf, obs, WctLoad::Saturated(12_000), df);
        }
        assert!(df.applied_target == 12 && hf.nr_periods == 2);
        hf.quota_us = 0;
        hf.now_ns += 200_000_000;
        hf.throttled_us += 12_000_000;
        hf.proc_cpu_ns += 12 * 200_000_000;
        df = cf.step(&wct_snap(&hf), obs);
        assert!(df.applied_target == 12 && df.phase != CtlPhase::ProbeUp);
        hf.now_ns += 200_000_000;
        hf.proc_cpu_ns += 12 * 200_000_000;
        df = cf.step(&wct_snap(&hf), obs);
        assert!(df.applied_target == 13 && df.phase == CtlPhase::ProbeUp);
        for _ in 0u32..10 {
            df = wct_epoch(&mut cf, &mut hf, obs, WctLoad::Saturated(0), df);
        }
        assert!(df.applied_target == 16 && df.phase == CtlPhase::Cruise);
        // Finite quota with nr_periods frozen at 2: waits two full periods (2 s) then recovers to 16.
        let mut cs = WidthController::new(cfg, 443);
        let mut hs = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut ds = cs.step(&wct_snap(&hs), obs);
        for _ in 0u32..10 {
            ds = wct_epoch(&mut cs, &mut hs, obs, WctLoad::Saturated(12_000), ds);
        }
        assert!(ds.applied_target == 12 && hs.nr_periods == 2);
        hs.count_periods = false;
        for _ in 0u32..9 {
            ds = wct_epoch(&mut cs, &mut hs, obs, WctLoad::Saturated(0), ds);
            assert!(ds.applied_target == 12 && ds.phase != CtlPhase::ProbeUp);
        }
        ds = wct_epoch(&mut cs, &mut hs, obs, WctLoad::Saturated(0), ds);
        assert!(ds.applied_target == 13 && ds.phase == CtlPhase::ProbeUp);
        for _ in 0u32..10 {
            ds = wct_epoch(&mut cs, &mut hs, obs, WctLoad::Saturated(0), ds);
        }
        assert!(ds.applied_target == 16 && ds.phase == CtlPhase::Cruise && hs.nr_periods == 2);
        // nr_periods rollback (2 -> 1) then stall also recovers to 16 once expiry elapses.
        let mut cr = WidthController::new(cfg, 449);
        let mut hr = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dr = cr.step(&wct_snap(&hr), obs);
        for _ in 0u32..10 {
            dr = wct_epoch(&mut cr, &mut hr, obs, WctLoad::Saturated(12_000), dr);
        }
        assert!(dr.applied_target == 12 && hr.nr_periods == 2);
        hr.nr_periods = 1;
        hr.count_periods = false;
        for _ in 0u32..20 {
            dr = wct_epoch(&mut cr, &mut hr, obs, WctLoad::Saturated(0), dr);
        }
        assert!(dr.applied_target == 16 && dr.phase == CtlPhase::Cruise && hr.nr_periods == 1);
        // Active 1 s throttle never expires early across 5 max-jitter 253 ms sub-period ticks.
        let mut ca = WidthController::new(
            CtlConfig {
                mode: CtlMode::Active,
                epoch_base_ns: 200_000_000,
                epoch_jitter_ns: 0,
                cooldown_epochs: 0,
                wake_lag_codel_ns: 2_000_000,
                keep_warm_floor: true,
                steal_shrink_pm: 100,
                throttle_excess_pm: 100,
                psi_shrink_bp: 1500,
                probe_gain_num: 500,
                max_slots: 256,
            },
            457,
        );
        let mut ha = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            nr_periods: 1,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut da = ca.step(&wct_snap(&ha), obs);
        ha.now_ns += 253_000_000;
        ha.nr_periods += 1;
        ha.throttled_us += 12_000_000;
        ha.proc_cpu_ns += 16 * 253_000_000;
        da = ca.step(&wct_snap(&ha), obs);
        assert!(da.reason == CtlReason::CfsThrottle && da.applied_target == 16 && !da.resized);
        for _ in 0u32..5 {
            ha.now_ns += 253_000_000;
            ha.proc_cpu_ns += 16 * 253_000_000;
            da = ca.step(&wct_snap(&ha), obs);
            assert!(da.applied_target == 16 && da.reason == CtlReason::Steady);
        }
        ha.now_ns += 253_000_000;
        ha.nr_periods += 1;
        ha.throttled_us += 12_000_000;
        ha.proc_cpu_ns += 16 * 253_000_000;
        da = ca.step(&wct_snap(&ha), obs);
        assert!(da.reason == CtlReason::CfsThrottle && da.applied_target == 12 && da.resized);
        for _ in 0u32..5 {
            ha.now_ns += 253_000_000;
            ha.proc_cpu_ns += 12 * 253_000_000;
            da = ca.step(&wct_snap(&ha), obs);
            assert!(da.applied_target == 12 && da.phase != CtlPhase::ProbeUp);
        }
        // Real jittered 207..253 ms epochs with zero cooldown on a live 1 s period never probe early.
        let mut cj2 = WidthController::new(
            CtlConfig {
                mode: CtlMode::Active,
                cooldown_epochs: 0,
                epoch_base_ns: 230_000_000,
                epoch_jitter_ns: 23_000_000,
                wake_lag_codel_ns: 2_000_000,
                keep_warm_floor: true,
                steal_shrink_pm: 100,
                throttle_excess_pm: 100,
                psi_shrink_bp: 1500,
                probe_gain_num: 500,
                max_slots: 256,
            },
            459,
        );
        let mut hj2 = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dj2 = cj2.step(&wct_snap(&hj2), obs);
        let mut prev_j2 = dj2.applied_target;
        for _ in 0u32..80 {
            dj2 = wct_epoch(&mut cj2, &mut hj2, obs, WctLoad::Saturated(12_000), dj2);
            assert!(dj2.applied_target <= prev_j2 && dj2.phase != CtlPhase::ProbeUp);
            prev_j2 = dj2.applied_target;
        }
        assert_eq!(dj2.applied_target, 8);
        // Counted -> uncounted (nr_periods disappears) after shedding to 12 recovers cleanly to 16.
        let mut cu = WidthController::new(cfg, 461);
        let mut hu = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            jobserver: 0,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut du = cu.step(&wct_snap(&hu), obs);
        for _ in 0u32..10 {
            du = wct_epoch(&mut cu, &mut hu, obs, WctLoad::Saturated(12_000), du);
        }
        assert!(du.applied_target == 12 && hu.nr_periods == 2);
        hu.nr_periods = 0;
        hu.count_periods = false;
        for _ in 0u32..20 {
            du = wct_epoch(&mut cu, &mut hu, obs, WctLoad::Saturated(0), du);
        }
        assert!(du.applied_target == 16 && du.phase == CtlPhase::Cruise);
        // Huge period_us saturates expiry without trapping, and removing quota clears it at once.
        let mut ch = WidthController::new(cfg, 463);
        let mut hh = WctHost {
            logical: 32,
            quota_us: 16_000_000,
            period_us: 1_000_000,
            jobserver: 16,
            now_ns: 1_000_000_000,
            proc_cpu_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            phase_ns: 0,
            steal_pm: 0,
            psi_bp: 0,
            mem_high: false,
            count_periods: true,
            cpu_cap_pm: 0,
        };
        let mut dh = ch.step(&wct_snap(&hh), obs);
        for _ in 0u32..10 {
            dh = wct_epoch(&mut ch, &mut hh, obs, WctLoad::Saturated(12_000), dh);
        }
        assert_eq!(dh.applied_target, 12);
        hh.period_us = u64::MAX;
        hh.now_ns += 200_000_000;
        hh.proc_cpu_ns += 12 * 200_000_000;
        dh = ch.step(&wct_snap(&hh), obs);
        assert!(dh.applied_target >= 1 && dh.applied_target <= dh.p_eff_int);
        hh.quota_us = 0;
        for _ in 0u32..25 {
            dh = wct_epoch(&mut ch, &mut hh, obs, WctLoad::Saturated(0), dh);
        }
        assert!(dh.applied_target == 16 && dh.phase == CtlPhase::Cruise);
        Ok(())
    });
}

#[test]
fn tasksstats_encodes_as_blood_tasks_stats_v1_json_with_every_field() {
    rt::testing::check(|| {
        let s = TasksStats {
            tasks_forked: 1,
            tasks_completed: 2,
            tasks_stolen: 3,
            steal_misses: 4,
            lifo_hits: 5,
            global_polls: 6,
            handoffs_explicit: 7,
            handoffs_aba_retries: 9,
            active_workers: 10,
            target_concurrency: 11,
            recommended_concurrency: 12,
            blocked_workers: 13,
            spawned_threads: 14,
            trimmed_threads: 15,
            throttle_events: 16,
            steal_shrink_events: 17,
            backpressure_waits: 18,
            backpressure_wait_ns: 19,
            queue_depth_peak: 20,
            coop_yields: 21,
            wake_lag_p99_ns: 18446744073709551615,
        };
        let cm = ClotmonSnapshot {
            handoffs_clotmon: 8,
            armed: false,
            backoff_ns: 0,
            next_sleep_ns: 0,
            starvation_wakes: 0,
            keepalive_ns: 0,
            ctl_mode: CtlMode::ObserveOnly,
            ctl_applied: 0,
            ctl_recommended: 0,
            ctl_p_eff: 0,
            ctl_c_eff_pm: 0,
            ctl_phase: CtlPhase::Cruise,
            ctl_reason: CtlReason::Init,
            ctl_steps: 0,
            next_ctl_ns: 0,
            ticks: 0,
        };
        let mut buf: [u8; 4096] = [0u8; 4096];
        let n = tasks_stats_write_json(
            &mut buf,
            &s,
            &TelemetrySnapshot {
                now_ns: 0,
                logical_cpus: 1,
                perf_cpus: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            &cm,
        );
        assert!(n > 0 && n < 4096);
        let j = rt::text::from_utf8_lossy(&buf[..n as usize]);
        assert_eq!(
            &*j,
            "{\"schema\":\"blood.tasks.stats.v1\",\"tasks_forked\":1,\"tasks_completed\":2,\"tasks_stolen\":3,\"steal_misses\":4,\"lifo_hits\":5,\"global_polls\":6,\"handoffs_explicit\":7,\"handoffs_clotmon\":8,\"handoffs_aba_retries\":9,\"active_workers\":10,\"target_concurrency\":11,\"recommended_concurrency\":12,\"blocked_workers\":13,\"spawned_threads\":14,\"trimmed_threads\":15,\"throttle_events\":16,\"steal_shrink_events\":17,\"backpressure_waits\":18,\"backpressure_wait_ns\":19,\"queue_depth_peak\":20,\"coop_yields\":21,\"wake_lag_p99_ns\":18446744073709551615,\"now_ns\":0,\"logical_cpus\":1,\"perf_cpus\":0,\"quota_us\":0,\"period_us\":100000,\"nr_periods\":0,\"nr_throttled\":0,\"throttled_us\":0,\"psi_some_avg10_bp\":0,\"pids_max\":0,\"pids_current\":0,\"proc_cpu_ns\":0,\"cpu_total_ticks\":0,\"cpu_steal_ticks\":0,\"cpu_steal_pm\":0,\"mem_pressure_high\":false,\"jobserver_ceiling\":0,\"clotmon_armed\":false,\"clotmon_backoff_ns\":0,\"clotmon_sleep_ns\":0,\"clotmon_retakes\":0,\"clotmon_starvation_wakes\":0,\"clotmon_keepalive_ns\":0,\"clotmon_ctl_mode\":\"observe_only\",\"clotmon_ctl_applied\":0,\"clotmon_ctl_recommended\":0,\"clotmon_ctl_p_eff\":0,\"clotmon_ctl_c_eff_pm\":0,\"clotmon_ctl_phase\":\"cruise\",\"clotmon_ctl_reason\":\"init\",\"clotmon_ctl_steps\":0,\"clotmon_next_ctl_ns\":0,\"clotmon_ticks\":0}\n"
        );
        let j_well_formed: bool = match 'try_164: {
            let _ = match rt::json::format_pretty(&j) {
                Ok(v) => v,
                Err(e) => break 'try_164 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(_) => false,
        };
        assert!(j_well_formed);
        let mut zbuf: [u8; 4096] = [0u8; 4096];
        let zn = tasks_stats_write_json(
            &mut zbuf,
            &TasksStats {
                tasks_forked: 0,
                tasks_completed: 0,
                tasks_stolen: 0,
                steal_misses: 0,
                lifo_hits: 0,
                global_polls: 0,
                handoffs_explicit: 0,
                handoffs_aba_retries: 0,
                active_workers: 0,
                target_concurrency: 0,
                recommended_concurrency: 0,
                blocked_workers: 0,
                spawned_threads: 0,
                trimmed_threads: 0,
                throttle_events: 0,
                steal_shrink_events: 0,
                backpressure_waits: 0,
                backpressure_wait_ns: 0,
                queue_depth_peak: 0,
                coop_yields: 0,
                wake_lag_p99_ns: 0,
            },
            &TelemetrySnapshot {
                now_ns: 0,
                logical_cpus: 1,
                perf_cpus: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            &ClotmonSnapshot {
                armed: false,
                backoff_ns: 0,
                next_sleep_ns: 0,
                starvation_wakes: 0,
                handoffs_clotmon: 0,
                keepalive_ns: 0,
                ctl_mode: CtlMode::ObserveOnly,
                ctl_applied: 0,
                ctl_recommended: 0,
                ctl_p_eff: 0,
                ctl_c_eff_pm: 0,
                ctl_phase: CtlPhase::Cruise,
                ctl_reason: CtlReason::Init,
                ctl_steps: 0,
                next_ctl_ns: 0,
                ticks: 0,
            },
        );
        assert!(zn > 0 && zn < 4096);
        let z = rt::text::from_utf8_lossy(&zbuf[..zn as usize]);
        assert!(
            z.contains("\"schema\":\"blood.tasks.stats.v1\"")
                && z.contains("\"handoffs_clotmon\":0,")
                && z.contains("\"wake_lag_p99_ns\":0,")
                && z.contains("\"clotmon_ticks\":0}\n")
        );
        let well_formed: bool = match 'try_165: {
            let _ = match rt::json::format_pretty(&z) {
                Ok(v) => v,
                Err(e) => break 'try_165 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(_) => false,
        };
        assert!(well_formed);
        Ok(())
    });
}

#[test]
fn entitlement_rise_blocked_by_residual_cfs_throttle_completes_on_first_clean_epoch_at_mid_utilization()
 {
    rt::testing::check(|| {
        let quiet = CtlObs {
            has_any_backlog: false,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        let mut c = WidthController::new(wct_active(), 307);
        let mut now: u64 = 1_000_000_000;
        let mut cpu: u64 = 0;
        // Start at 0.5 CPU (500_000 / 1_000_000, 1 s period so 230 ms does not expire throttle_pending) -> p_eff = 1, target = 1.
        let mut d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 500_000,
                period_us: 1_000_000,
                nr_periods: 10,
                throttled_us: 200_000,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(d.applied_target == 1 && d.p_eff_int == 1);
        // Transition epoch 0.5 -> 2.0 with residual throttling (600 ms across 1 period): holds at 1.
        now += 230_000_000;
        cpu += 161_000_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 2_000_000,
                period_us: 1_000_000,
                nr_periods: 11,
                throttled_us: 800_000,
                proc_cpu_ns: cpu,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(d.p_eff_int == 2 && d.applied_target == 1 && !d.resized);
        // Unresolved epoch (d_periods == 0, 230 ms < 2 s counted expiry): stays at 1 until a clean period completes.
        now += 230_000_000;
        cpu += 161_000_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 2_000_000,
                period_us: 1_000_000,
                nr_periods: 11,
                throttled_us: 800_000,
                proc_cpu_ns: cpu,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(d.applied_target == 1 && !d.resized);
        // Clean epoch at 70% serial utilization (used_pm = 700, in the 25%..84% dead zone): jumps to 2 in Cruise.
        now += 230_000_000;
        cpu += 161_000_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 2_000_000,
                period_us: 1_000_000,
                nr_periods: 12,
                throttled_us: 800_000,
                proc_cpu_ns: cpu,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(
            d.reason == CtlReason::EntitlementChanged
                && d.applied_target == 2
                && d.resized
                && d.phase == CtlPhase::Cruise
        );
        // Consecutive step-up 0.5 -> 2.0 (throttled) -> 4.0 (clean) at 70% utilization jumps straight to 4.
        let mut s = WidthController::new(wct_active(), 311);
        let mut sn: u64 = 1_000_000_000;
        let mut sc: u64 = 0;
        let mut ds = s.step(
            &TelemetrySnapshot {
                now_ns: sn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 50_000,
                period_us: 100_000,
                nr_periods: 10,
                throttled_us: 200_000,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert_eq!(ds.applied_target, 1);
        sn += 230_000_000;
        sc += 161_000_000;
        ds = s.step(
            &TelemetrySnapshot {
                now_ns: sn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 200_000,
                period_us: 100_000,
                nr_periods: 12,
                throttled_us: 320_000,
                proc_cpu_ns: sc,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert_eq!(ds.applied_target, 1);
        sn += 230_000_000;
        sc += 161_000_000;
        ds = s.step(
            &TelemetrySnapshot {
                now_ns: sn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 400_000,
                period_us: 100_000,
                nr_periods: 14,
                throttled_us: 320_000,
                proc_cpu_ns: sc,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(
            ds.reason == CtlReason::EntitlementChanged
                && ds.applied_target == 4
                && ds.resized
                && ds.phase == CtlPhase::Cruise
        );
        // Shrink back before resolution clears the deferred jump.
        let mut k = WidthController::new(wct_active(), 313);
        let mut kn: u64 = 1_000_000_000;
        let mut kc: u64 = 0;
        let mut dk = k.step(
            &TelemetrySnapshot {
                now_ns: kn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 50_000,
                period_us: 100_000,
                nr_periods: 10,
                throttled_us: 200_000,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        kn += 230_000_000;
        kc += 161_000_000;
        dk = k.step(
            &TelemetrySnapshot {
                now_ns: kn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 200_000,
                period_us: 100_000,
                nr_periods: 12,
                throttled_us: 320_000,
                proc_cpu_ns: kc,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert_eq!(dk.applied_target, 1);
        kn += 230_000_000;
        kc += 161_000_000;
        dk = k.step(
            &TelemetrySnapshot {
                now_ns: kn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 50_000,
                period_us: 100_000,
                nr_periods: 14,
                throttled_us: 320_000,
                proc_cpu_ns: kc,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(dk.applied_target == 1 && !k.ent_grow_pending);
        // Pre-existing PSI strike (7000 bp > 6500 bp adjusted threshold at 0.5 CPU) before 0.5 -> 2.0
        // still completes the deferred jump to 2 once PSI clears at 70% serial utilization.
        let mut p = WidthController::new(wct_active(), 317);
        let mut pn: u64 = 1_000_000_000;
        let mut pc: u64 = 0;
        let mut dp = p.step(
            &TelemetrySnapshot {
                now_ns: pn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 50_000,
                period_us: 100_000,
                psi_some_avg10_bp: 7000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert_eq!(dp.applied_target, 1);
        pn += 230_000_000;
        pc += 161_000_000;
        dp = p.step(
            &TelemetrySnapshot {
                now_ns: pn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 50_000,
                period_us: 100_000,
                psi_some_avg10_bp: 7000,
                proc_cpu_ns: pc,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert_eq!(dp.applied_target, 1);
        pn += 230_000_000;
        pc += 161_000_000;
        dp = p.step(
            &TelemetrySnapshot {
                now_ns: pn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 200_000,
                period_us: 100_000,
                psi_some_avg10_bp: 7000,
                proc_cpu_ns: pc,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(dp.p_eff_int == 2 && dp.applied_target == 1);
        pn += 230_000_000;
        pc += 161_000_000;
        dp = p.step(
            &TelemetrySnapshot {
                now_ns: pn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 200_000,
                period_us: 100_000,
                psi_some_avg10_bp: 0,
                proc_cpu_ns: pc,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(
            dp.reason == CtlReason::EntitlementChanged
                && dp.applied_target == 2
                && dp.resized
                && dp.phase == CtlPhase::Cruise
        );
        Ok(())
    });
}

#[test]
fn pressured_contraction_to_width_1_does_not_strand_recovery_at_1_when_entitlement_returns() {
    rt::testing::check(|| {
        let quiet = CtlObs {
            has_any_backlog: false,
            mutex_contended: false,
            codel_min_wake_lag_ns: 0,
            tasks_completed: 0,
        };
        // 2 -> 1 while pressured (residual CFS throttle), then 1 -> 2 clean at 70% serial utilization.
        let mut c = WidthController::new(wct_active(), 331);
        let mut now: u64 = 1_000_000_000;
        let mut cpu: u64 = 0;
        let mut d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 200_000,
                period_us: 100_000,
                nr_periods: 10,
                throttled_us: 0,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert_eq!(d.applied_target, 2);
        now += 230_000_000;
        cpu += 161_000_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 100_000,
                period_us: 100_000,
                nr_periods: 12,
                throttled_us: 260_000,
                proc_cpu_ns: cpu,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(d.p_eff_int == 1 && d.applied_target == 1 && c.pressure_cap != 1);
        // Return 1 -> 2 while still carrying residual throttle, then clean epoch at 70% utilization.
        now += 230_000_000;
        cpu += 161_000_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 200_000,
                period_us: 100_000,
                nr_periods: 14,
                throttled_us: 360_000,
                proc_cpu_ns: cpu,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(d.p_eff_int == 2 && d.applied_target == 1);
        now += 230_000_000;
        cpu += 161_000_000;
        d = c.step(
            &TelemetrySnapshot {
                now_ns: now,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 200_000,
                period_us: 100_000,
                nr_periods: 16,
                throttled_us: 360_000,
                proc_cpu_ns: cpu,
                nr_throttled: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(
            d.reason == CtlReason::EntitlementChanged
                && d.applied_target == 2
                && d.resized
                && d.phase == CtlPhase::Cruise
        );
        // 4 -> 1 while pressured (9500 bp > 1500 + 750*10 natural-adjusted threshold) floors pressure_cap
        // at 2 (not 1), and 2 further sustained PSI epochs at width 1 do not ratchet pressure_cap down to 1,
        // so 1 -> 4 exits serial width cleanly at 2 even when utilization skips IdleHold (used_pm = 1000).
        let mut q = WidthController::new(wct_active(), 337);
        let mut qn: u64 = 1_000_000_000;
        let mut qc: u64 = 0;
        let mut dq = q.step(
            &TelemetrySnapshot {
                now_ns: qn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 400_000,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert_eq!(dq.applied_target, 4);
        qn += 230_000_000;
        qc += 230_000_000;
        dq = q.step(
            &TelemetrySnapshot {
                now_ns: qn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 100_000,
                period_us: 100_000,
                psi_some_avg10_bp: 9500,
                proc_cpu_ns: qc,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(dq.applied_target == 1 && q.pressure_from == 4 && q.pressure_cap == 2);
        for _ in 0u32..2 {
            qn += 230_000_000;
            qc += 230_000_000;
            dq = q.step(
                &TelemetrySnapshot {
                    now_ns: qn,
                    logical_cpus: 4,
                    perf_cpus: 4,
                    quota_us: 100_000,
                    period_us: 100_000,
                    psi_some_avg10_bp: 5000,
                    proc_cpu_ns: qc,
                    nr_periods: 0,
                    nr_throttled: 0,
                    throttled_us: 0,
                    pids_max: 0,
                    pids_current: 0,
                    cpu_total_ticks: 0,
                    cpu_steal_ticks: 0,
                    cpu_steal_pm: 0,
                    mem_pressure_high: false,
                    jobserver_ceiling: 0,
                },
                quiet,
            );
            assert!(dq.applied_target == 1 && q.pressure_cap == 2);
        }
        qn += 230_000_000;
        qc += 230_000_000;
        dq = q.step(
            &TelemetrySnapshot {
                now_ns: qn,
                logical_cpus: 4,
                perf_cpus: 4,
                quota_us: 400_000,
                period_us: 100_000,
                psi_some_avg10_bp: 0,
                proc_cpu_ns: qc,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                pids_max: 0,
                pids_current: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0,
            },
            quiet,
        );
        assert!(
            dq.reason == CtlReason::EntitlementChanged
                && dq.applied_target == 2
                && dq.resized
                && dq.phase == CtlPhase::Cruise
        );
        Ok(())
    });
}
