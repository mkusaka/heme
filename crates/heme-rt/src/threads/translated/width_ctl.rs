use crate::threads::translated::*;

/// Consecutive contended epochs before the target sheds.
pub const CTL_SUSTAIN_EPOCHS: u32 = 2;

/// The CFS period used by the wall-time fallback when a snapshot names none (100 ms).
pub const CTL_FALLBACK_PERIOD_US: u64 = 100_000;

/// Normalized CFS fallback unit: one period throttled right at the excess threshold.
pub const CTL_CFS_UNIT: u64 = 1_000_000;

/// Microseconds-to-normalized-units multiplier (`1000 * CTL_CFS_UNIT`).
pub const CTL_CFS_SCALE: u64 = 1_000_000_000;

/// Per-slot CPU occupancy (per mille) a probe needs: the slots must be busy.
pub const CTL_PROBE_BUSY_PM: u64 = 850;

/// Per-slot CPU occupancy (per mille) under which wake lag reads as host contention.
pub const CTL_WAKE_LAG_IDLE_PM: u64 = 700;

/// The largest per-epoch CPU use (milli-CPUs) the controller reasons about; larger deltas
/// (a clock jump or a scripted overflow) saturate here so no product overflows.
pub const CTL_USED_PM_MAX: u64 = 1u64 << 32;

/// The xorshift seed used when the caller passes `0`.
pub const CTL_SEED_FALLBACK: u64 = 0x9e37_79b9_7f4a_7c15;

/// Maximum shift applied to `cooldown_epochs` on consecutive rejected probes (`1..=16x`).
pub const CTL_PROBE_BACKOFF_MAX: u32 = 4;

/// Whether the controller only recommends (`ObserveOnly`) or also applies its target (`Active`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtlMode {
    ObserveOnly,
    Active,
}

/// The controller's phase: holding, probing one extra slot, or cooling down after a shed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtlPhase {
    Cruise,
    ProbeUp,
    Drain,
}

/// Why a step decided what it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtlReason {
    Init,
    Steady,
    EntitlementChanged,
    CfsThrottle,
    VmSteal,
    PsiPressure,
    MemPressure,
    WakeLag,
    ProbeStart,
    ProbeAccepted,
    ProbeRejected,
    IdleHold,
    MutexContended,
}

/// Tuning for [[std.rt.WidthController]]. [[std.rt.CtlConfig.default]] is the shipped tuning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CtlConfig {
    /// Epoch length: 230 ms, non-harmonic with the 100 ms CFS period.
    pub epoch_base_ns: u64,
    /// Deterministic jitter, +- this around `epoch_base_ns` (10%).
    pub epoch_jitter_ns: u64,
    /// Minimum wake sojourn across an epoch that counts as lag (CoDel target).
    pub wake_lag_codel_ns: u64,
    pub mode: CtlMode,
    /// Restore the target to entitlement when idle and uncontended.
    pub keep_warm_floor: bool,
    /// Steal (per mille) above which the target sheds.
    pub steal_shrink_pm: u32,
    /// Per-slot throttle (per mille) above the quota's natural `1 - c_eff / target` that sheds.
    pub throttle_excess_pm: u32,
    /// PSI CPU `some avg10` (basis points) above the natural quota throttle that sheds.
    pub psi_shrink_bp: u32,
    /// Fraction (per mille) of the ideal `1/W` CPU gain a probe must show to keep its slot.
    pub probe_gain_num: u32,
    /// Epochs without probing after a shed or a rejected probe.
    pub cooldown_epochs: u32,
    /// Upper bound on the target.
    pub max_slots: u32,
}

impl CtlConfig {
    /// The shipped tuning: observe-only, 230 ms +- 10% epochs.
    pub fn default() -> CtlConfig {
        CtlConfig {
            epoch_base_ns: 230_000_000,
            epoch_jitter_ns: 23_000_000,
            wake_lag_codel_ns: 2_000_000,
            mode: CtlMode::ObserveOnly,
            keep_warm_floor: true,
            steal_shrink_pm: 100,
            throttle_excess_pm: 100,
            psi_shrink_bp: 1500,
            probe_gain_num: 500,
            cooldown_epochs: 3,
            max_slots: 256,
        }
    }
}

/// What the scheduler saw during the epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CtlObs {
    /// Work is queued on any local deque or the global spill queue.
    pub has_any_backlog: bool,
    /// Workers parked on a contended mutex during the epoch.
    pub mutex_contended: bool,
    /// The smallest wake-to-run sojourn seen during the epoch (CoDel minimum).
    pub codel_min_wake_lag_ns: u64,
    /// Cumulative completed tasks; recorded for telemetry only, never used to judge a probe.
    pub tasks_completed: u64,
}

/// One step's verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CtlDecision {
    /// The width the controller would run.
    pub recommended_target: u32,
    /// The width the scheduler should run: `recommended_target` when `Active`, else `p_eff_int`.
    pub applied_target: u32,
    /// Whole-CPU entitlement, `ceil(c_eff)`.
    pub p_eff_int: u32,
    /// Fractional entitlement in milli-CPUs.
    pub c_eff_pm: u32,
    /// Delay before the next step: `epoch_base_ns +- epoch_jitter_ns`.
    pub next_epoch_ns: u64,
    pub phase: CtlPhase,
    /// `applied_target` changed this step.
    pub resized: bool,
    /// Job-server leases held beyond `applied_target`, to hand back.
    pub unused_jobserver_leases: u32,
    pub reason: CtlReason,
}

/// The controller's state. Build with [[std.rt.WidthController.new]] and advance with
/// [[std.rt.WidthController.step]].
#[derive(Debug, PartialEq, Eq)]
pub struct WidthController {
    pub cfg: CtlConfig,
    pub started: bool,
    pub target: u32,
    pub p_eff: u32,
    pub c_eff_pm: u32,
    /// Job-server lease ceiling before self-returned leases (`0` when no lease cap is active).
    pub lease_baseline: u32,
    /// `unused_jobserver_leases` reported by the previous step, to recognize self-returns.
    pub last_unused_leases: u32,
    /// Widest width we have shed from under pressure (`0` once recovered or never shed).
    pub pressure_from: u32,
    /// Highest width proven clean during recovery from `pressure_from` (`0` when `pressure_from == 0`).
    pub pressure_cap: u32,
    pub phase: CtlPhase,
    pub cooldown: u32,
    /// Consecutive rejected probes since the last shed, accepted probe, or idle restore.
    pub probe_rejects: u32,
    /// Consecutive steal, PSI and wake-lag strikes; clean epochs clear them at once.
    pub strikes: u32,
    /// Consecutive CFS throttle strikes, kept while the current period is unresolved.
    pub throttle_strikes: u32,
    /// Earlier CFS throttle evidence waits for a full clean period before clearing.
    pub throttle_pending: bool,
    /// An upward entitlement jump from `target == old_p_eff` was deferred by transient pressure
    /// (e.g. residual CFS throttle during a quota rise) and completes once pressure clears cleanly.
    pub ent_grow_pending: bool,
    /// Quiet wall time (`d_periods == 0`, `d_thr_us == 0`) while counted throttle stays pending.
    pub throttle_age_ns: u64,
    /// CFS period (µs) of the active uncounted fallback windows (`0` when unset or counted).
    pub cfs_win_period_us: u64,
    /// Lower-bound normalized throttle units and span accumulated for an uncounted excess window.
    pub cfs_dirty_units: u64,
    pub cfs_dirty_dt_ns: u64,
    /// Upper-bound normalized throttle units and span accumulated for an uncounted clean window.
    pub cfs_clean_units: u64,
    pub cfs_clean_dt_ns: u64,
    pub prev_now_ns: u64,
    pub prev_proc_cpu_ns: u64,
    pub prev_throttled_us: u64,
    pub prev_nr_periods: u64,
    pub prev_cpu_total_ticks: u64,
    pub prev_cpu_steal_ticks: u64,
    pub prev_tasks_completed: u64,
    /// CPU use (milli-CPUs) in the epoch before the running probe.
    pub probe_base_used_pm: u64,
    /// Tasks completed during the last epoch (telemetry only).
    pub completed_delta: u64,
    pub jobserver_ceiling: u32,
    pub rng: u64,
}

impl WidthController {
    /// A controller with `cfg`, its epoch jitter seeded by `seed` (`0` picks a fixed seed).
    pub fn new(cfg: CtlConfig, seed: u64) -> WidthController {
        WidthController {
            cfg,
            rng: if seed == 0 { CTL_SEED_FALLBACK } else { seed },
            started: false,
            target: 1,
            p_eff: 1,
            c_eff_pm: 1000,
            lease_baseline: 0,
            last_unused_leases: 0,
            pressure_from: 0,
            pressure_cap: 0,
            phase: CtlPhase::Cruise,
            cooldown: 0,
            probe_rejects: 0,
            strikes: 0,
            throttle_strikes: 0,
            throttle_pending: false,
            ent_grow_pending: false,
            throttle_age_ns: 0,
            cfs_win_period_us: 0,
            cfs_dirty_units: 0,
            cfs_dirty_dt_ns: 0,
            cfs_clean_units: 0,
            cfs_clean_dt_ns: 0,
            prev_now_ns: 0,
            prev_proc_cpu_ns: 0,
            prev_throttled_us: 0,
            prev_nr_periods: 0,
            prev_cpu_total_ticks: 0,
            prev_cpu_steal_ticks: 0,
            prev_tasks_completed: 0,
            probe_base_used_pm: 0,
            completed_delta: 0,
            jobserver_ceiling: 0,
        }
    }
}

impl WidthController {
    /// Tasks completed during the last stepped epoch (telemetry only).
    pub fn completed_delta(&self) -> u64 {
        self.completed_delta
    }
}

pub fn ctl_min_u64(a: u64, b: u64) -> u64 {
    if a < b { a } else { b }
}

pub fn ctl_max_u64(a: u64, b: u64) -> u64 {
    if a > b { a } else { b }
}

pub fn ctl_sat_add(a: u64, b: u64) -> u64 {
    if a > u64::MAX - b { u64::MAX } else { a + b }
}

/// The CFS period in microseconds, defaulting a zero period to 100 ms.
pub fn ctl_period_us(period_us: u64) -> u64 {
    if period_us == 0 {
        CTL_FALLBACK_PERIOD_US
    } else {
        period_us
    }
}

/// Wall-time expiry (ns) for a pending counted CFS throttle when `nr_periods` stalls: two full
/// CFS periods (saturating at `u64::MAX`), so a live period cannot expire early under jitter.
pub fn ctl_counted_expiry_ns(period_us: u64) -> u64 {
    let p_us = ctl_period_us(period_us);
    if p_us > u64::MAX / 2000 {
        u64::MAX
    } else {
        p_us * 2000
    }
}

/// Fewest `period_us` CFS boundaries that can cross an unaligned `(t, t + dt_ns]` window.
pub fn ctl_floor_periods(dt_ns: u64, period_us: u64) -> u64 {
    if period_us == 0 || period_us > u64::MAX / 1000 {
        return 0;
    }
    dt_ns / (period_us * 1000)
}

/// Most `period_us` CFS boundaries that can cross an unaligned `(t, t + dt_ns]` window.
pub fn ctl_ceil_periods(dt_ns: u64, period_us: u64) -> u64 {
    if dt_ns == 0 || period_us == 0 || period_us > u64::MAX / 1000 {
        return 1;
    }
    let p_ns = period_us * 1000;
    (dt_ns - 1) / p_ns + 1
}

/// Lower and upper bounds on `d_thr_us` in normalized `CTL_CFS_UNIT` threshold periods for
/// `running` slots at `allow_pm` (= `excess_pm + 1`, matching integer `rate > excess_pm`).
pub fn ctl_cfs_period_units(
    d_thr_us: u64,
    period_us: u64,
    running: u64,
    allow_pm: u64,
) -> (u64, u64) {
    if d_thr_us == 0 {
        return (0, 0);
    }
    if allow_pm == 0 || running > u64::MAX / allow_pm {
        return (0, 1);
    }
    let ra = running * allow_pm;
    if period_us <= u64::MAX / ra {
        let q = telemetry_mul_div(d_thr_us, CTL_CFS_SCALE, period_us * ra);
        return (q, ctl_sat_add(q, 1));
    }
    let q = telemetry_mul_div(d_thr_us, CTL_CFS_SCALE, period_us);
    if q == u64::MAX {
        (q / ra, u64::MAX)
    } else {
        let v = q / ra;
        (v, ctl_sat_add(v, 1))
    }
}

/// Whether `units >= periods * CTL_CFS_UNIT` without overflow.
pub fn ctl_cfs_units_at_least(units: u64, periods: u64) -> bool {
    if periods > u64::MAX / CTL_CFS_UNIT {
        return false;
    }
    units >= periods * CTL_CFS_UNIT
}

/// Whether `units < periods * CTL_CFS_UNIT` without overflow (saturated `units` never qualify).
pub fn ctl_cfs_units_below(units: u64, periods: u64) -> bool {
    if periods > u64::MAX / CTL_CFS_UNIT {
        return units < u64::MAX;
    }
    units < periods * CTL_CFS_UNIT
}

/// Resets the uncounted CFS excess-accumulation window.
pub fn ctl_reset_cfs_dirty(c: &mut WidthController) {
    c.cfs_dirty_units = 0;
    c.cfs_dirty_dt_ns = 0;
}

/// Resets both uncounted CFS fallback windows.
pub fn ctl_reset_cfs_windows(c: &mut WidthController) {
    ctl_reset_cfs_dirty(c);
    c.cfs_clean_units = 0;
    c.cfs_clean_dt_ns = 0;
}

/// The next delay in `[base - jitter, base + jitter]` from xorshift64 state `rng`.
pub fn ctl_next_epoch(c: &mut WidthController) -> u64 {
    let mut x = c.rng;
    x = x ^ (x << 13);
    x = x ^ (x >> 7);
    x = x ^ (x << 17);
    c.rng = x;
    let base = c.cfg.epoch_base_ns;
    let jitter = ctl_min_u64(c.cfg.epoch_jitter_ns, base);
    if jitter == 0 {
        return base;
    }
    if jitter > u64::MAX.wrapping_sub(base) / 2 {
        return base;
    }
    base.wrapping_sub(jitter)
        .wrapping_add(x % 2u64.wrapping_mul(jitter).wrapping_add(1))
}

/// Clears accumulated non-CFS and CFS throttle strike counts and any unconfirmed fallback
/// excess window while preserving `throttle_pending` until a clean CFS period resolves it.
pub fn ctl_clear_strikes(c: &mut WidthController) {
    c.strikes = 0;
    c.throttle_strikes = 0;
    ctl_reset_cfs_dirty(c);
}

/// Records `c.target` as proven clean during recovery, clearing `pressure_from` once reached.
pub fn ctl_mark_recovered(c: &mut WidthController) {
    if c.pressure_from > 0 {
        if c.target > c.pressure_cap {
            c.pressure_cap = c.target;
        }
        if c.pressure_cap >= c.pressure_from {
            c.pressure_from = 0;
            c.pressure_cap = 0;
        }
    }
}

/// Applies exponentially backed-off probe cooldown and counts a consecutive rejected probe.
pub fn ctl_reject_cooldown(c: &mut WidthController) {
    let shift = if c.probe_rejects < CTL_PROBE_BACKOFF_MAX {
        c.probe_rejects
    } else {
        CTL_PROBE_BACKOFF_MAX
    };
    let base = c.cfg.cooldown_epochs as u64;
    let cd = ctl_min_u64(base << shift as u64, u32::MAX as u64) as u32;
    c.cooldown = cd;
    c.phase = if cd > 0 {
        CtlPhase::Drain
    } else {
        CtlPhase::Cruise
    };
    if c.probe_rejects < CTL_PROBE_BACKOFF_MAX {
        c.probe_rejects += 1;
    }
}

/// Clamps `c.target` to `p_eff` when an entitlement shrinks below it, recording an active
/// pressure boundary (floored at 2 when clamping to 1, since width 1 forces `par_map`/`par_for`
/// onto their serial path without backlog and would strand mid-utilization recovery once the
/// entitlement returns; an actual sustained shed to 1 still records `pressure_cap = 1`) while
/// keeping pending CFS resolution and probe backoff intact.
pub fn ctl_clamp_target(c: &mut WidthController, p_eff: u32, pressured: bool) {
    if c.target > p_eff {
        if pressured {
            let cap_floor: u32 = if p_eff < 2 { 2 } else { p_eff };
            if c.target > cap_floor || c.pressure_from > cap_floor {
                if c.target > c.pressure_from {
                    c.pressure_from = c.target;
                }
                if c.pressure_cap == 0 || cap_floor < c.pressure_cap {
                    c.pressure_cap = cap_floor;
                }
            }
        }
        c.target = p_eff;
        c.ent_grow_pending = false;
        ctl_clear_strikes(c);
    }
}

/// The width the scheduler runs under `c`'s mode.
pub fn ctl_applied(c: &WidthController) -> u32 {
    if matches!(c.cfg.mode, CtlMode::Active) {
        c.target
    } else {
        c.p_eff
    }
}

/// Closes a step: draws the next epoch and reports `reason`.
pub fn ctl_decide(c: &mut WidthController, before: u32, reason: CtlReason) -> CtlDecision {
    let held = c.jobserver_ceiling as u64;
    if held > 0 {
        let cpu_ent = (c.c_eff_pm as u64 + 999) / 1000;
        if held < cpu_ent && c.target as u64 > held {
            c.target = held as u32;
        }
    }
    let applied = ctl_applied(c);
    let unused = if matches!(c.cfg.mode, CtlMode::Active) && c.jobserver_ceiling > applied {
        c.jobserver_ceiling - applied
    } else {
        0
    };
    c.last_unused_leases = unused;
    CtlDecision {
        recommended_target: c.target,
        applied_target: applied,
        p_eff_int: c.p_eff,
        c_eff_pm: c.c_eff_pm,
        next_epoch_ns: ctl_next_epoch(c),
        phase: c.phase,
        resized: applied != before,
        unused_jobserver_leases: unused,
        reason,
    }
}

/// Clamps an entitlement to `cfg.max_slots` (at least 1).
pub fn ctl_cap_slots(c: &WidthController, p: u32) -> u32 {
    let cap = if c.cfg.max_slots == 0 {
        1
    } else {
        c.cfg.max_slots
    };
    if p > cap {
        cap
    } else if p == 0 {
        1
    } else {
        p
    }
}

/// Slot ceiling before self-returned leases, used to anchor the half-entitlement floor.
pub fn ctl_floor_cap(c: &WidthController) -> u32 {
    let cap = if c.cfg.max_slots == 0 {
        1
    } else {
        c.cfg.max_slots
    };
    if c.lease_baseline > 0 && c.lease_baseline < cap {
        c.lease_baseline
    } else {
        cap
    }
}

/// Half the CPU entitlement, capped by half the non-returned lease/slot baseline when lower.
pub fn ctl_floor_slots(c_eff_pm: u32, p: u32) -> u32 {
    let cpu_half = (c_eff_pm as u64 + 1999) / 2000;
    let held_half = (p as u64 + 1) / 2;
    let f = if cpu_half < held_half {
        cpu_half
    } else {
        held_half
    };
    if f == 0 { 1 } else { f as u32 }
}

/// The per-slot throttle a fractional quota causes on its own at `target`: `1 - c_eff / target`
/// per mille, or `0` when the entitlement covers every slot.
pub fn ctl_natural_throttle_pm(c_eff_pm: u32, target: u32) -> u64 {
    let t = ctl_max_u64(target as u64, 1);
    let per_slot = c_eff_pm as u64 / t;
    if per_slot >= 1000 { 0 } else { 1000 - per_slot }
}

impl WidthController {
    /// Folds one epoch into `c` and answers the width to run next.
    pub fn step(&mut self, snap: &TelemetrySnapshot, obs: CtlObs) -> CtlDecision {
        let before = ctl_applied(self);
        let (p_raw, c_eff_pm) = effective_entitlement(snap);
        let p_eff = ctl_cap_slots(self, p_raw);
        let prev_held = self.jobserver_ceiling;
        let held = snap.jobserver_ceiling;
        self.jobserver_ceiling = held;
        if !self.started {
            self.started = true;
            self.p_eff = p_eff;
            self.c_eff_pm = c_eff_pm;
            self.lease_baseline = held;
            self.target = p_eff;
            self.phase = CtlPhase::Cruise;
            self.prev_now_ns = snap.now_ns;
            self.prev_proc_cpu_ns = snap.proc_cpu_ns;
            self.prev_throttled_us = snap.throttled_us;
            self.prev_nr_periods = snap.nr_periods;
            self.prev_cpu_total_ticks = snap.cpu_total_ticks;
            self.prev_cpu_steal_ticks = snap.cpu_steal_ticks;
            self.prev_tasks_completed = obs.tasks_completed;
            let initial = ctl_applied(self);
            return ctl_decide(self, initial, CtlReason::Init);
        }
        // Track the non-returned lease baseline: drops within `last_unused_leases` are our own
        // returns, while late attaches, larger external drops, detaches and rises past the baseline
        // update it.
        if held == 0 {
            self.lease_baseline = 0;
        } else if prev_held == 0 {
            self.lease_baseline = held;
        } else if held < prev_held {
            if prev_held - held > self.last_unused_leases {
                self.lease_baseline = held;
            }
        } else if held > self.lease_baseline {
            self.lease_baseline = held;
        }
        // Deltas over the epoch; counters that reset or run backwards read as zero.
        let dt = ctl_max_u64(telemetry_sub_sat(snap.now_ns, self.prev_now_ns), 1);
        let d_cpu = telemetry_sub_sat(snap.proc_cpu_ns, self.prev_proc_cpu_ns);
        let d_thr_us = telemetry_sub_sat(snap.throttled_us, self.prev_throttled_us);
        let d_periods = telemetry_sub_sat(snap.nr_periods, self.prev_nr_periods);
        let steal_pm = if snap.cpu_steal_pm > 0 {
            snap.cpu_steal_pm
        } else {
            steal_permille(
                self.prev_cpu_total_ticks,
                self.prev_cpu_steal_ticks,
                snap.cpu_total_ticks,
                snap.cpu_steal_ticks,
            )
        };
        self.completed_delta = telemetry_sub_sat(obs.tasks_completed, self.prev_tasks_completed);
        self.prev_now_ns = snap.now_ns;
        self.prev_proc_cpu_ns = snap.proc_cpu_ns;
        self.prev_throttled_us = snap.throttled_us;
        self.prev_nr_periods = snap.nr_periods;
        self.prev_cpu_total_ticks = snap.cpu_total_ticks;
        self.prev_cpu_steal_ticks = snap.cpu_steal_ticks;
        self.prev_tasks_completed = obs.tasks_completed;
        // Steal caps growth at the share the hypervisor leaves, ceil(c_eff * (1 - steal)), computed
        // from CPU entitlement alone and then intersected with the lease ceiling. A lease handed back
        // after an earlier shed must not discount the CPU share a second time.
        let steal_keep_pm = if steal_pm >= 1000 {
            0
        } else {
            1000 - steal_pm as u64
        };
        let mut growth_cap = p_eff;
        let mut steal_capped = false;
        if steal_pm > self.cfg.steal_shrink_pm {
            let share = ctl_max_u64((c_eff_pm as u64 * steal_keep_pm + 999_999) / 1_000_000, 1);
            if share < growth_cap as u64 {
                growth_cap = share as u32;
                steal_capped = true;
            }
        }
        // Evaluate the elapsed epoch's utilization and contention signals before handling entitlement
        // changes so growth never jumps across active pressure and alternating leases cannot starve
        // shedding by resetting strikes.
        let running = ctl_max_u64(before as u64, 1);
        let used_pm = ctl_min_u64(telemetry_mul_div(d_cpu, 1000, dt), CTL_USED_PM_MAX);
        let slot_busy_pm = used_pm / running;
        let natural_pm = ctl_natural_throttle_pm(c_eff_pm, before);
        let excess_pm = natural_pm + self.cfg.throttle_excess_pm as u64;
        // Per-slot throttle. Where the kernel counts CFS periods, throttled CPU time over the periods
        // that completed is phase-exact, and an epoch that completed none says nothing (a 1 s period
        // spans several epochs). Without `nr_periods`, an unaligned span `W` crosses between
        // `floor(W / P)` and `ceil(W / P)` boundaries: accumulate normalized threshold-period units
        // across disjoint multi-epoch windows so phase slack is paid once per window rather than once
        // per epoch, firing only when even `ceil(W / P)` cannot explain the throttle and clearing only
        // when at least one `floor(W / P)` period is proven below threshold.
        let period_counted = snap.nr_periods > 0 && snap.period_us > 0;
        let mut throttle = false;
        let mut resolved = false;
        if snap.quota_us == 0 && d_thr_us == 0 {
            ctl_reset_cfs_windows(self);
            self.cfs_win_period_us = 0;
            resolved = true;
        } else if period_counted {
            ctl_reset_cfs_windows(self);
            self.cfs_win_period_us = 0;
            throttle = d_periods > 0
                && telemetry_mul_div(
                    d_thr_us,
                    1000,
                    telemetry_mul_div(d_periods, snap.period_us, 1),
                ) / running
                    > excess_pm;
            if d_periods > 0 {
                resolved = !throttle;
            } else if d_thr_us > 0 {
                self.throttle_age_ns = 0;
            } else if self.throttle_pending {
                self.throttle_age_ns = ctl_sat_add(self.throttle_age_ns, dt);
                resolved = self.throttle_age_ns >= ctl_counted_expiry_ns(snap.period_us);
            }
        } else {
            if d_thr_us > 0 {
                self.throttle_age_ns = 0;
            }
            let p_us = ctl_period_us(snap.period_us);
            if self.cfs_win_period_us != p_us {
                ctl_reset_cfs_dirty(self);
                if self.cfs_clean_units > 0 || d_thr_us > 0 {
                    self.cfs_clean_units = 0;
                    self.cfs_clean_dt_ns = 0;
                }
                self.cfs_win_period_us = p_us;
            }
            let (u_lo, u_hi) = ctl_cfs_period_units(d_thr_us, p_us, running, excess_pm + 1);
            if self.cfs_dirty_dt_ns > 0 && self.cfs_dirty_dt_ns < u64::MAX - dt {
                self.cfs_dirty_units = ctl_sat_add(self.cfs_dirty_units, u_lo);
                self.cfs_dirty_dt_ns += dt;
            } else if u_lo > 0 {
                self.cfs_dirty_units = u_lo;
                self.cfs_dirty_dt_ns = dt;
            } else {
                ctl_reset_cfs_dirty(self);
            }
            let own_dirty = ctl_cfs_units_at_least(u_lo, ctl_ceil_periods(dt, p_us));
            let win_dirty = self.cfs_dirty_dt_ns > 0
                && self.cfs_dirty_dt_ns < u64::MAX
                && ctl_cfs_units_at_least(
                    self.cfs_dirty_units,
                    ctl_ceil_periods(self.cfs_dirty_dt_ns, p_us),
                );
            if own_dirty || win_dirty {
                throttle = true;
                ctl_reset_cfs_windows(self);
            } else {
                if self.cfs_clean_units == u64::MAX {
                    self.cfs_clean_units = u_hi;
                    self.cfs_clean_dt_ns = dt;
                } else {
                    self.cfs_clean_units = ctl_sat_add(self.cfs_clean_units, u_hi);
                    self.cfs_clean_dt_ns = ctl_sat_add(self.cfs_clean_dt_ns, dt);
                }
                let own_k_min = ctl_floor_periods(dt, p_us);
                let win_k_min = ctl_floor_periods(self.cfs_clean_dt_ns, p_us);
                let own_clean = own_k_min >= 1 && ctl_cfs_units_below(u_hi, own_k_min);
                let win_clean =
                    win_k_min >= 1 && ctl_cfs_units_below(self.cfs_clean_units, win_k_min);
                if own_clean || win_clean {
                    resolved = true;
                    ctl_reset_cfs_windows(self);
                }
            }
        }
        // Only CFS throttle evidence survives an epoch its period cannot judge: keep it pending until
        // a completed period, a proven-clean fallback period, quota removal, or two quiet counted
        // periods (if `nr_periods` stalls) clears it. Resolve this before checking entitlement growth
        // so a clean completed period unblocks growth at once.
        if throttle {
            self.throttle_pending = true;
            self.throttle_age_ns = 0;
        } else if resolved {
            self.throttle_pending = false;
            self.throttle_strikes = 0;
            self.throttle_age_ns = 0;
        }
        let psi = snap.psi_some_avg10_bp as u64 > self.cfg.psi_shrink_bp as u64 + natural_pm * 10;
        let lag = !obs.mutex_contended
            && obs.codel_min_wake_lag_ns > self.cfg.wake_lag_codel_ns
            && slot_busy_pm < CTL_WAKE_LAG_IDLE_PM;
        if !psi && !lag && !(steal_capped && self.target > growth_cap) {
            self.strikes = 0;
        }
        // A shrinking entitlement clamps `target` at once and clears strike counts earned at the wider
        // width (while keeping `throttle_pending` until a clean period resolves). Growth jumps at once
        // up to `growth_cap` — capped at `pressure_cap` while recovering from an earlier shed — only
        // when `target` sat at the old entitlement, nothing blocks growing, and no strikes or cooldown
        // remain. When `target <= p_eff`, execution falls through to normal contention, cooldown, and
        // probe evaluation so fluctuating CPUs, quotas, or leases cannot starve recovery.
        let ent_changed = p_eff != self.p_eff;
        let old_c_eff_pm = self.c_eff_pm;
        let pressured = throttle || self.throttle_pending || psi || lag;
        let mut deferred_ent_jumped = false;
        let may_grow = !obs.mutex_contended
            && !snap.mem_pressure_high
            && !pressured
            && self.cooldown == 0
            && self.strikes == 0
            && self.throttle_strikes == 0;
        let jump_cap = if self.pressure_from > 0 && self.pressure_cap < growth_cap {
            self.pressure_cap
        } else {
            growth_cap
        };
        let blocked_by_hard_cap =
            obs.mutex_contended || snap.mem_pressure_high || steal_capped || self.cooldown > 0;
        if ent_changed {
            let old = self.p_eff;
            self.p_eff = p_eff;
            self.c_eff_pm = c_eff_pm;
            // Keep an in-flight probe alive across entitlement changes so it is judged on the elapsed
            // epoch's contention and gain first; only pressure or a shrink below `target` reverts it.
            if !matches!(self.phase, CtlPhase::ProbeUp) {
                if self.target > p_eff {
                    ctl_clamp_target(self, p_eff, pressured);
                    if !pressured
                        && !(steal_capped && self.target > growth_cap)
                        && self.cooldown > 0
                    {
                        self.cooldown -= 1;
                        if self.cooldown == 0 {
                            self.phase = CtlPhase::Cruise;
                        }
                    } else if self.cooldown == 0 {
                        self.phase = CtlPhase::Cruise;
                    }
                    return ctl_decide(self, before, CtlReason::EntitlementChanged);
                }
                if (self.target == old || self.ent_grow_pending) && self.target < jump_cap {
                    if may_grow {
                        self.target = jump_cap;
                        self.ent_grow_pending = false;
                    } else if pressured && !blocked_by_hard_cap {
                        self.ent_grow_pending = true;
                    } else {
                        self.ent_grow_pending = false;
                    }
                } else {
                    self.ent_grow_pending = false;
                }
            } else {
                self.ent_grow_pending = false;
            }
        } else {
            self.c_eff_pm = c_eff_pm;
            if self.ent_grow_pending {
                if matches!(self.phase, CtlPhase::ProbeUp)
                    || self.target >= jump_cap
                    || blocked_by_hard_cap
                {
                    self.ent_grow_pending = false;
                } else if may_grow {
                    self.target = jump_cap;
                    self.ent_grow_pending = false;
                    deferred_ent_jumped = true;
                }
            }
        }
        let steal = steal_capped && self.target > growth_cap;
        let non_cfs = steal || psi || lag;
        let signal: Option<CtlReason> = if steal {
            Some(CtlReason::VmSteal)
        } else if throttle {
            Some(CtlReason::CfsThrottle)
        } else if psi {
            Some(CtlReason::PsiPressure)
        } else if lag {
            Some(CtlReason::WakeLag)
        } else {
            None
        };
        // Steal, PSI and wake-lag strikes advance independently of CFS throttle so a simultaneous
        // throttle epoch does not clear them, and clear on any epoch where none of those three fire.
        if let Some(why) = signal {
            // A probe that met contention gives its slot back and cools down with exponential backoff
            // without shedding an extra step or resetting accumulated strikes down to one.
            if matches!(self.phase, CtlPhase::ProbeUp) {
                if self.target > 1 {
                    self.target -= 1;
                }
                ctl_reset_cfs_dirty(self);
                ctl_reject_cooldown(self);
                if throttle && self.throttle_strikes < CTL_SUSTAIN_EPOCHS {
                    self.throttle_strikes += 1;
                }
                if non_cfs {
                    if self.strikes < CTL_SUSTAIN_EPOCHS {
                        self.strikes += 1;
                    }
                } else {
                    self.strikes = 0;
                }
                if self.target > p_eff {
                    ctl_clamp_target(self, p_eff, pressured);
                }
                let out = if ent_changed {
                    CtlReason::EntitlementChanged
                } else {
                    CtlReason::ProbeRejected
                };
                return ctl_decide(self, before, out);
            }
            if throttle && self.throttle_strikes < CTL_SUSTAIN_EPOCHS {
                self.throttle_strikes += 1;
            }
            if non_cfs {
                if self.strikes < CTL_SUSTAIN_EPOCHS {
                    self.strikes += 1;
                }
            } else {
                self.strikes = 0;
            }
            let cfs_ready = throttle && self.throttle_strikes >= CTL_SUSTAIN_EPOCHS;
            let non_cfs_ready = non_cfs && self.strikes >= CTL_SUSTAIN_EPOCHS;
            if !cfs_ready && !non_cfs_ready {
                let out = if ent_changed {
                    CtlReason::EntitlementChanged
                } else {
                    why
                };
                return ctl_decide(self, before, out);
            }
            let shed_reason: CtlReason = if steal && non_cfs_ready {
                CtlReason::VmSteal
            } else if cfs_ready {
                CtlReason::CfsThrottle
            } else if psi {
                CtlReason::PsiPressure
            } else {
                CtlReason::WakeLag
            };
            // At most halve per shed. Steal sheds toward its share; the rest shed a quarter but stay
            // at or above half the (slot- and lease-capped) entitlement, so a steady outside load
            // cannot ratchet the width to 1.
            let t = self.target as u64;
            let half = ctl_max_u64((t + 1) / 2, 1);
            let next: u64 = if matches!(shed_reason, CtlReason::VmSteal) {
                ctl_max_u64(growth_cap as u64, half)
            } else {
                let floor = ctl_floor_slots(self.c_eff_pm, ctl_floor_cap(self)) as u64;
                ctl_max_u64(ctl_max_u64(t * 3 / 4, floor), half)
            };
            if next < t {
                if self.target > self.pressure_from {
                    self.pressure_from = self.target;
                }
                self.target = next as u32;
                self.ent_grow_pending = false;
                self.pressure_cap = self.target;
                self.phase = if self.cfg.cooldown_epochs > 0 {
                    CtlPhase::Drain
                } else {
                    CtlPhase::Cruise
                };
                self.cooldown = self.cfg.cooldown_epochs;
                self.probe_rejects = 0;
                ctl_clear_strikes(self);
                return ctl_decide(self, before, shed_reason);
            }
            let t_floor: u32 = if self.target < 2 { 2 } else { self.target };
            if self.pressure_from > t_floor && t_floor < self.pressure_cap {
                self.pressure_cap = t_floor;
            }
            let out = if ent_changed {
                CtlReason::EntitlementChanged
            } else {
                shed_reason
            };
            return ctl_decide(self, before, out);
        }
        self.strikes = 0;
        let mut reason = if ent_changed || deferred_ent_jumped {
            CtlReason::EntitlementChanged
        } else {
            CtlReason::Steady
        };
        if matches!(self.phase, CtlPhase::ProbeUp) {
            self.phase = CtlPhase::Cruise;
            // Keep the slot when CPU over wall rose by at least `probe_gain_num / 1000` of the ideal
            // `1/W` from the `W`-slot epoch before the probe. Observing only, the probe never ran, so
            // an uncontended epoch accepts it.
            let w = ctl_max_u64(telemetry_sub_sat(self.target as u64, 1), 1);
            let base = self.probe_base_used_pm;
            let gain = telemetry_sub_sat(used_pm, base);
            let steal_ent_pm = if steal_keep_pm == 0 {
                0
            } else {
                telemetry_mul_div(c_eff_pm as u64, steal_keep_pm, 1000)
            };
            let headroom = telemetry_sub_sat(steal_ent_pm, base);
            let ideal_need = telemetry_mul_div(self.cfg.probe_gain_num as u64, base, 1);
            // `used_pm` truncates, so gaining the whole headroom can measure one milli-CPU short;
            // keep that slack while still rejecting zero gain when no headroom remains.
            let usable = if headroom > 0 { headroom - 1 } else { 0 };
            let headroom_need = telemetry_mul_div(usable, w * 1000, 1);
            let need = ctl_min_u64(ideal_need, headroom_need);
            let gained = !matches!(self.cfg.mode, CtlMode::Active)
                || (gain > 0 && telemetry_mul_div(gain, w * 1000, 1) >= need);
            if !gained || obs.mutex_contended || snap.mem_pressure_high {
                // A CPU or quota shrink below the probed width caps utilization itself; clamp cleanly
                // without penalizing probe backoff when no contention signal fired.
                let cpu_clamped =
                    c_eff_pm < old_c_eff_pm && self.target as u64 > (c_eff_pm as u64 + 999) / 1000;
                if !gained
                    && self.target > p_eff
                    && cpu_clamped
                    && !obs.mutex_contended
                    && !snap.mem_pressure_high
                {
                    ctl_clamp_target(self, p_eff, pressured);
                    return ctl_decide(self, before, CtlReason::EntitlementChanged);
                }
                self.target = if self.target > 1 { self.target - 1 } else { 1 };
                ctl_reset_cfs_dirty(self);
                ctl_reject_cooldown(self);
                if self.target > p_eff {
                    ctl_clamp_target(self, p_eff, pressured);
                    return ctl_decide(self, before, CtlReason::EntitlementChanged);
                }
                return ctl_decide(self, before, CtlReason::ProbeRejected);
            }
            self.probe_rejects = 0;
            ctl_mark_recovered(self);
            if self.target > p_eff {
                ctl_clamp_target(self, p_eff, pressured);
                return ctl_decide(self, before, CtlReason::EntitlementChanged);
            }
            reason = CtlReason::ProbeAccepted;
        } else if self.cooldown > 0 {
            self.cooldown -= 1;
            if self.cooldown == 0 {
                self.phase = CtlPhase::Cruise;
            }
            return ctl_decide(self, before, reason);
        }
        ctl_mark_recovered(self);
        let can_probe = self.strikes == 0 && self.throttle_strikes == 0 && !self.throttle_pending;
        if self.target < growth_cap {
            let cap_pm = ctl_min_u64(c_eff_pm as u64, self.p_eff as u64 * 1000);
            let idle = !obs.has_any_backlog && used_pm * 4 < cap_pm;
            if idle {
                if self.cfg.keep_warm_floor
                    && !snap.mem_pressure_high
                    && !obs.mutex_contended
                    && can_probe
                {
                    self.target = growth_cap;
                    self.probe_rejects = 0;
                    ctl_mark_recovered(self);
                    return ctl_decide(self, before, CtlReason::IdleHold);
                }
                return ctl_decide(self, before, reason);
            }
            if obs.has_any_backlog {
                if obs.mutex_contended {
                    return ctl_decide(
                        self,
                        before,
                        if ent_changed {
                            CtlReason::EntitlementChanged
                        } else {
                            CtlReason::MutexContended
                        },
                    );
                }
                if snap.mem_pressure_high {
                    return ctl_decide(
                        self,
                        before,
                        if ent_changed {
                            CtlReason::EntitlementChanged
                        } else {
                            CtlReason::MemPressure
                        },
                    );
                }
                if can_probe
                    && steal_keep_pm > 0
                    && slot_busy_pm * 1000 >= CTL_PROBE_BUSY_PM * steal_keep_pm
                {
                    let mut base_used = used_pm;
                    if self.target > before {
                        let per = ctl_min_u64(slot_busy_pm, steal_keep_pm);
                        base_used = ctl_min_u64(
                            ctl_sat_add(used_pm, (self.target as u64 - before as u64) * per),
                            CTL_USED_PM_MAX,
                        );
                    }
                    self.probe_base_used_pm = base_used;
                    self.target += 1;
                    self.phase = CtlPhase::ProbeUp;
                    let why = if matches!(reason, CtlReason::ProbeAccepted) {
                        reason
                    } else {
                        CtlReason::ProbeStart
                    };
                    return ctl_decide(self, before, why);
                }
            }
        } else if steal_capped && !matches!(reason, CtlReason::ProbeAccepted) && !ent_changed {
            reason = CtlReason::VmSteal;
        } else if obs.mutex_contended && !matches!(reason, CtlReason::ProbeAccepted) && !ent_changed
        {
            reason = CtlReason::MutexContended;
        }
        ctl_decide(self, before, reason)
    }
}

/// Scheduler counters, published as `blood.tasks.stats.v1` by [[std.rt.tasks_stats_write_json]]
/// and [[std.rt.tasks_stats_emit]]. `handoffs_clotmon` is owned by [[std.rt.ClotmonState]] and
/// supplied via [[std.rt.ClotmonSnapshot]]. Not `Copy` (21 words): callers borrow it.
#[derive(Debug, PartialEq, Eq)]
pub struct TasksStats {
    pub tasks_forked: u64,
    pub tasks_completed: u64,
    pub tasks_stolen: u64,
    pub steal_misses: u64,
    pub lifo_hits: u64,
    pub global_polls: u64,
    pub handoffs_explicit: u64,
    pub handoffs_aba_retries: u64,
    pub active_workers: u64,
    pub target_concurrency: u64,
    pub recommended_concurrency: u64,
    pub blocked_workers: u64,
    pub spawned_threads: u64,
    pub trimmed_threads: u64,
    pub throttle_events: u64,
    pub steal_shrink_events: u64,
    pub backpressure_waits: u64,
    pub backpressure_wait_ns: u64,
    pub queue_depth_peak: u64,
    pub coop_yields: u64,
    pub wake_lag_p99_ns: u64,
}
