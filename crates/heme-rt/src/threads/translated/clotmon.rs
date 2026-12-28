use crate::threads::translated::*;

/// Base monitor sleep while work is queued: 20 us.
pub const CLOTMON_SLEEP_BASE_NS: u64 = 20_000;

/// Maximum idle monitor sleep: 10 ms (well below the 230 ms controller epoch).
pub const CLOTMON_SLEEP_MAX_NS: u64 = 10_000_000;

/// Queued work with no completion this long emits a starvation wake: 1 s.
pub const CLOTMON_STARVATION_NS: u64 = 1_000_000_000;

/// Baseline idle carrier trim at zero memory pressure: 5 s.
pub const CLOTMON_KEEPALIVE_BASE_NS: u64 = 5_000_000_000;

pub const CLOTMON_PRESSURE_FULL_BP: u64 = 10_000;

pub const CLOTMON_FD_MAX: u64 = 2_147_483_647;

/// Tuning for [[std.rt.ClotmonState]]; [[std.rt.ClotmonConfig.default]] is the shipped tuning.
#[derive(Debug, PartialEq, Eq)]
pub struct ClotmonConfig {
    pub sleep_base_ns: u64,
    pub sleep_max_ns: u64,
    pub starvation_ns: u64,
    pub keepalive_base_ns: u64,
    pub ctl: CtlConfig,
}

impl ClotmonConfig {
    /// The shipped Clotmon tuning.
    pub fn default() -> ClotmonConfig {
        ClotmonConfig {
            sleep_base_ns: CLOTMON_SLEEP_BASE_NS,
            sleep_max_ns: CLOTMON_SLEEP_MAX_NS,
            starvation_ns: CLOTMON_STARVATION_NS,
            keepalive_base_ns: CLOTMON_KEEPALIVE_BASE_NS,
            ctl: CtlConfig {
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
            },
        }
    }
}

/// What one tick asks the runtime to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClotmonEvent {
    None,
    /// Check for a wake / elastic carrier; never a trap or guaranteed spawn.
    StarvationWake,
}

/// One scheduler observation fed to [[std.rt.ClotmonState.tick]].
#[derive(Debug, PartialEq, Eq)]
pub struct ClotmonObs {
    pub runnable_ps: u32,
    pub blocked_ps: u32,
    pub queued_tasks: u64,
    pub tasks_completed: u64,
    /// Memory pressure in basis points (0..10000), e.g. PSI memory or cgroup high ratio.
    pub mem_pressure_bp: u32,
    /// Hard memory reclaim pressure: keep-alive becomes 0 and controller growth stops.
    pub mem_pressure_high: bool,
    /// A carrier just released without waking; suppress a same-window starvation wake.
    pub carrier_release_no_wake: bool,
    /// Last carrier spawn hit EAGAIN; do not re-wake/spawn again while set.
    pub eagain_no_rewake: bool,
    pub mutex_contended: bool,
    pub codel_min_wake_lag_ns: u64,
}

/// The monitor state; build with [[std.rt.ClotmonState.new]] and advance with
/// [[std.rt.ClotmonState.tick]] plus [[std.rt.ClotmonState.controller_step]] (or
/// [[std.rt.ClotmonState.tick_with_snapshot]]) when the controller epoch is due.
#[derive(Debug, PartialEq, Eq)]
pub struct ClotmonState {
    pub cfg: ClotmonConfig,
    pub ctl: WidthController,
    pub armed: bool,
    pub backoff_ns: u64,
    pub next_sleep_ns: u64,
    pub next_ctl_ns: u64,
    pub ctl_started: bool,
    pub ctl_steps: u64,
    pub ctl_mode: CtlMode,
    pub ctl_reason: CtlReason,
    pub ctl_phase: CtlPhase,
    pub ctl_applied: u32,
    pub ctl_recommended: u32,
    pub ctl_p_eff: u32,
    pub ctl_c_eff_pm: u32,
    pub ctl_resized: bool,
    pub ctl_saturated: bool,
    pub last_now_ns: u64,
    pub have_progress: bool,
    pub last_progress_ns: u64,
    pub last_completed: u64,
    pub queued_prev: bool,
    pub starve_started: bool,
    pub starve_woke: bool,
    pub last_starve_wake_ns: u64,
    pub starvation_wakes: u64,
    pub handoffs_clotmon: u64,
    pub keepalive_ns: u64,
    pub ticks: u64,
}

/// One tick's verdict and current settings.
#[derive(Debug, PartialEq, Eq)]
pub struct ClotmonTick {
    /// Primary event: `StarvationWake` whenever `starvation_wake` is set, else `None`.
    pub event: ClotmonEvent,
    /// Whether the starvation hatch fired.
    pub starvation_wake: bool,
    pub armed: bool,
    /// Delay to the next tick, or 0 when disarmed (sleep until new work wakes the monitor).
    pub next_sleep_ns: u64,
    pub ctl_due: bool,
    pub controller_stepped: bool,
    pub keepalive_ns: u64,
    pub ctl_mode: CtlMode,
    pub ctl_applied: u32,
    pub ctl_recommended: u32,
    pub ctl_phase: CtlPhase,
    pub ctl_reason: CtlReason,
    pub ctl_resized: bool,
    pub next_ctl_ns: u64,
}

/// Compact Clotmon snapshot for the stats formatter.
#[derive(Debug, PartialEq, Eq)]
pub struct ClotmonSnapshot {
    pub armed: bool,
    pub backoff_ns: u64,
    pub next_sleep_ns: u64,
    pub starvation_wakes: u64,
    pub handoffs_clotmon: u64,
    pub keepalive_ns: u64,
    pub ctl_mode: CtlMode,
    pub ctl_applied: u32,
    pub ctl_recommended: u32,
    pub ctl_p_eff: u32,
    pub ctl_c_eff_pm: u32,
    pub ctl_phase: CtlPhase,
    pub ctl_reason: CtlReason,
    pub ctl_steps: u64,
    pub next_ctl_ns: u64,
    pub ticks: u64,
}

impl ClotmonState {
    /// The shipped monitor with default config and no seeded jitter.
    pub fn default() -> ClotmonState {
        ClotmonState::new(ClotmonConfig::default(), 0)
    }
}

impl ClotmonState {
    /// A monitor with `cfg`; `seed` seeds [[std.rt.WidthController]]'s epoch jitter (0 picks its
    /// fixed fallback seed).
    pub fn new(cfg: ClotmonConfig, seed: u64) -> ClotmonState {
        let ctl_cfg = cfg.ctl;
        let backoff_ns = cfg.sleep_base_ns;
        let keepalive_ns = cfg.keepalive_base_ns;
        let ctl_mode = ctl_cfg.mode;
        ClotmonState {
            cfg,
            ctl: WidthController::new(ctl_cfg, seed),
            backoff_ns,
            keepalive_ns,
            ctl_mode,
            armed: false,
            next_sleep_ns: 0,
            next_ctl_ns: 0,
            ctl_started: false,
            ctl_steps: 0,
            ctl_reason: CtlReason::Init,
            ctl_phase: CtlPhase::Cruise,
            ctl_applied: 0,
            ctl_recommended: 0,
            ctl_p_eff: 0,
            ctl_c_eff_pm: 0,
            ctl_resized: false,
            ctl_saturated: false,
            last_now_ns: 0,
            have_progress: false,
            last_progress_ns: 0,
            last_completed: 0,
            queued_prev: false,
            starve_started: false,
            starve_woke: false,
            last_starve_wake_ns: 0,
            starvation_wakes: 0,
            handoffs_clotmon: 0,
            ticks: 0,
        }
    }
}

impl ClotmonState {
    /// A read-only snapshot for telemetry and the stats formatter.
    pub fn snapshot(&self) -> ClotmonSnapshot {
        ClotmonSnapshot {
            armed: self.armed,
            backoff_ns: self.backoff_ns,
            next_sleep_ns: self.next_sleep_ns,
            starvation_wakes: self.starvation_wakes,
            handoffs_clotmon: self.handoffs_clotmon,
            keepalive_ns: self.keepalive_ns,
            ctl_mode: self.ctl_mode,
            ctl_applied: self.ctl_applied,
            ctl_recommended: self.ctl_recommended,
            ctl_p_eff: self.ctl_p_eff,
            ctl_c_eff_pm: self.ctl_c_eff_pm,
            ctl_phase: self.ctl_phase,
            ctl_reason: self.ctl_reason,
            ctl_steps: self.ctl_steps,
            next_ctl_ns: self.next_ctl_ns,
            ticks: self.ticks,
        }
    }
}

pub fn clotmon_ctl_due(c: &ClotmonState, now_ns: u64) -> bool {
    if !c.ctl_started || now_ns < c.last_now_ns {
        return true;
    }
    if c.ctl_saturated {
        return false;
    }
    now_ns >= c.next_ctl_ns
}

impl ClotmonState {
    /// True when the next tick should sample host telemetry and step the width controller.
    pub fn controller_due(&self, now_ns: u64) -> bool {
        clotmon_ctl_due(self, now_ns)
    }
}

impl ClotmonState {
    pub fn armed(&self) -> bool {
        self.armed
    }
}

impl ClotmonState {
    pub fn next_sleep_ns(&self) -> u64 {
        self.next_sleep_ns
    }
}

impl ClotmonState {
    pub fn keepalive_ns(&self) -> u64 {
        self.keepalive_ns
    }
}

impl ClotmonState {
    /// Folds one cheap observation at `now_ns` into `c`. No telemetry sampling happens here; when
    /// `t.ctl_due` is true, call [[std.rt.ClotmonState.controller_step]] with a fresh snapshot (or
    /// call [[std.rt.ClotmonState.tick_with_snapshot]]).
    pub fn tick(&mut self, now_ns: u64, obs: &ClotmonObs) -> ClotmonTick {
        self.ticks = self.ticks.saturating_add(1);
        // A backward clock jump must not suppress controller epochs until an old far-future deadline.
        if self.ctl_started && now_ns < self.last_now_ns {
            self.next_ctl_ns = self.next_ctl_ns.min(now_ns);
            self.ctl_saturated = false;
        }
        self.last_now_ns = now_ns;
        // Progress/starvation bookkeeping: completion, empty queue or a clock reset clears the
        // episode; otherwise the episode starts at the last progress timestamp, and an
        // empty-to-nonempty arrival starts a fresh interval at the arrival tick.
        if !self.have_progress {
            self.have_progress = true;
            self.last_progress_ns = now_ns;
            self.last_completed = obs.tasks_completed;
        }
        let queue_arrival = obs.queued_tasks > 0 && !self.queued_prev;
        if obs.tasks_completed != self.last_completed
            || obs.queued_tasks == 0
            || now_ns < self.last_progress_ns
        {
            self.last_completed = obs.tasks_completed;
            self.last_progress_ns = now_ns;
            self.starve_started = false;
            self.starve_woke = false;
        } else if queue_arrival {
            self.last_progress_ns = now_ns;
            self.starve_started = true;
            self.starve_woke = false;
        } else if !self.starve_started {
            self.starve_started = true;
        }
        self.queued_prev = obs.queued_tasks > 0;
        let mut starvation_wake = false;
        if obs.queued_tasks > 0 && self.starve_started {
            if now_ns.saturating_sub(self.last_progress_ns) >= self.cfg.starvation_ns {
                let due = if !self.starve_woke {
                    true
                } else {
                    now_ns.saturating_sub(self.last_starve_wake_ns) >= self.cfg.starvation_ns
                };
                if due && !obs.carrier_release_no_wake && !obs.eagain_no_rewake {
                    starvation_wake = true;
                    self.starve_woke = true;
                    self.last_starve_wake_ns = now_ns;
                    self.starvation_wakes = self.starvation_wakes.saturating_add(1);
                    self.handoffs_clotmon = self.handoffs_clotmon.saturating_add(1);
                }
            }
        }
        // Lazy cadence: hot base while work is queued, backoff when idle, full disarm when empty.
        let base = if self.cfg.sleep_base_ns == 0 {
            1
        } else {
            self.cfg.sleep_base_ns
        };
        let max_sleep = if self.cfg.sleep_max_ns < base {
            base
        } else {
            self.cfg.sleep_max_ns
        };
        if obs.queued_tasks == 0 && obs.runnable_ps == 0 && obs.blocked_ps == 0 {
            self.armed = false;
            self.next_sleep_ns = 0;
            self.backoff_ns = base;
        } else if obs.queued_tasks > 0 {
            self.armed = true;
            self.backoff_ns = base;
            self.next_sleep_ns = base;
        } else {
            self.armed = true;
            let cur = if self.backoff_ns == 0 || self.backoff_ns < base {
                base
            } else if self.backoff_ns > max_sleep {
                max_sleep
            } else {
                self.backoff_ns
            };
            self.next_sleep_ns = cur;
            self.backoff_ns = if cur >= max_sleep || cur > max_sleep / 2 {
                max_sleep
            } else {
                cur * 2
            };
        }
        self.keepalive_ns = clotmon_keepalive_ns(
            self.cfg.keepalive_base_ns,
            obs.mem_pressure_bp,
            obs.mem_pressure_high,
        );
        self.ctl_resized = false;
        let ctl_due = clotmon_ctl_due(self, now_ns);
        let primary_event = if starvation_wake {
            ClotmonEvent::StarvationWake
        } else {
            ClotmonEvent::None
        };
        ClotmonTick {
            event: primary_event,
            starvation_wake,
            armed: self.armed,
            next_sleep_ns: self.next_sleep_ns,
            ctl_due,
            controller_stepped: false,
            keepalive_ns: self.keepalive_ns,
            ctl_mode: self.ctl_mode,
            ctl_applied: self.ctl_applied,
            ctl_recommended: self.ctl_recommended,
            ctl_phase: self.ctl_phase,
            ctl_reason: self.ctl_reason,
            ctl_resized: self.ctl_resized,
            next_ctl_ns: self.next_ctl_ns,
        }
    }
}

/// The same snapshot with `mem_pressure_high` forced on, preserving every other reading.
pub fn clotmon_snap_pressure_high(snap: &TelemetrySnapshot) -> TelemetrySnapshot {
    TelemetrySnapshot {
        now_ns: snap.now_ns,
        logical_cpus: snap.logical_cpus,
        perf_cpus: snap.perf_cpus,
        quota_us: snap.quota_us,
        period_us: snap.period_us,
        nr_periods: snap.nr_periods,
        nr_throttled: snap.nr_throttled,
        throttled_us: snap.throttled_us,
        psi_some_avg10_bp: snap.psi_some_avg10_bp,
        pids_max: snap.pids_max,
        pids_current: snap.pids_current,
        proc_cpu_ns: snap.proc_cpu_ns,
        cpu_total_ticks: snap.cpu_total_ticks,
        cpu_steal_ticks: snap.cpu_steal_ticks,
        cpu_steal_pm: snap.cpu_steal_pm,
        mem_pressure_high: true,
        jobserver_ceiling: snap.jobserver_ceiling,
    }
}

impl ClotmonState {
    /// Steps the delegated [[std.rt.WidthController]] with a fresh telemetry snapshot. `snap.now_ns`
    /// should be sampled at `now_ns`; the next epoch comes from `decision.next_epoch_ns`. The default
    /// config stays `ObserveOnly`, so only the recommendation changes until Active is selected.
    pub fn controller_step(
        &mut self,
        now_ns: u64,
        snap: &TelemetrySnapshot,
        obs: &ClotmonObs,
    ) -> CtlDecision {
        let ctl_obs = CtlObs {
            has_any_backlog: obs.queued_tasks > 0,
            mutex_contended: obs.mutex_contended,
            codel_min_wake_lag_ns: obs.codel_min_wake_lag_ns,
            tasks_completed: obs.tasks_completed,
        };
        // TelemetrySnapshot carries only the hard flag today; the observation's flag can only raise it.
        let decision = if obs.mem_pressure_high && !snap.mem_pressure_high {
            self.ctl.step(&clotmon_snap_pressure_high(snap), ctl_obs)
        } else {
            self.ctl.step(snap, ctl_obs)
        };
        self.ctl_started = true;
        self.ctl_steps = self.ctl_steps.saturating_add(1);
        self.ctl_mode = self.cfg.ctl.mode;
        self.ctl_reason = decision.reason;
        self.ctl_phase = decision.phase;
        self.ctl_applied = decision.applied_target;
        self.ctl_recommended = decision.recommended_target;
        self.ctl_p_eff = decision.p_eff_int;
        self.ctl_c_eff_pm = decision.c_eff_pm;
        self.ctl_resized = decision.resized;
        let next = now_ns.saturating_add(decision.next_epoch_ns);
        self.next_ctl_ns = next;
        self.ctl_saturated = next == u64::MAX;
        self.last_now_ns = now_ns;
        decision
    }
}

impl ClotmonState {
    /// One tick plus the controller step in the same call when its epoch is due. `snap` must be
    /// sampled at `now_ns` on due ticks; other ticks read only its `mem_pressure_high` flag.
    pub fn tick_with_snapshot(
        &mut self,
        now_ns: u64,
        obs: &ClotmonObs,
        snap: &TelemetrySnapshot,
    ) -> ClotmonTick {
        let mut t = self.tick(now_ns, obs);
        if snap.mem_pressure_high && self.keepalive_ns != 0 {
            self.keepalive_ns = 0;
            t.keepalive_ns = 0;
        }
        if t.ctl_due {
            let d = self.controller_step(now_ns, snap, obs);
            t.controller_stepped = true;
            t.ctl_mode = self.ctl_mode;
            t.ctl_applied = d.applied_target;
            t.ctl_recommended = d.recommended_target;
            t.ctl_phase = d.phase;
            t.ctl_reason = d.reason;
            t.ctl_resized = d.resized;
            t.next_ctl_ns = self.next_ctl_ns;
        }
        t
    }
}

/// PSI-scaled idle carrier keep-alive: `base_ns * (10000 - pressure_bp) / 10000` in exact
/// integer math, clamped to `[0, base_ns]`; `mem_pressure_high` returns 0 (immediate reap).
pub fn clotmon_keepalive_ns(base_ns: u64, mem_pressure_bp: u32, mem_pressure_high: bool) -> u64 {
    if base_ns == 0 || mem_pressure_high {
        return 0;
    }
    let bp = (mem_pressure_bp as u64).min(CLOTMON_PRESSURE_FULL_BP);
    telemetry_mul_div(
        base_ns,
        CLOTMON_PRESSURE_FULL_BP - bp,
        CLOTMON_PRESSURE_FULL_BP,
    )
}

/// Where `blood.tasks.stats.v1` should be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TasksStatsSink {
    Off,
    StdErr,
    Fd(i32),
}

/// Parsed `BLOOD_TASKS_STATS` / `BLOOD_TASKS_STATS_FD` configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TasksStatsConfig {
    pub sink: TasksStatsSink,
}

impl TasksStatsConfig {
    pub fn off() -> TasksStatsConfig {
        TasksStatsConfig {
            sink: TasksStatsSink::Off,
        }
    }
}

impl TasksStatsConfig {
    /// Whether stats emission is enabled.
    pub fn enabled(self) -> bool {
        match self.sink {
            TasksStatsSink::Off => false,
            _ => true,
        }
    }
}

impl TasksStatsConfig {
    /// The OS file descriptor to write stats to, or -1 when disabled.
    pub fn sink_fd(self) -> i32 {
        match self.sink {
            TasksStatsSink::Off => -1,
            TasksStatsSink::StdErr => 2,
            TasksStatsSink::Fd(fd) => fd,
        }
    }
}

pub fn clotmon_is_space(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\r' || b == b'\n'
}

pub fn clotmon_trim_span(s: &str) -> (u64, u64) {
    let n = s.len() as u64;
    let mut start: u64 = 0;
    while start < n && clotmon_is_space(s.as_bytes()[start as usize]) {
        start += 1;
    }
    let mut end = n;
    while end > start && clotmon_is_space(s.as_bytes()[(end - 1) as usize]) {
        end -= 1;
    }
    (start, end)
}

pub fn clotmon_token_eq(s: &str, start: u64, end: u64, word: &str) -> bool {
    if end - start != word.len() as u64 {
        return false;
    }
    for i in 0..word.len() as u64 {
        if s.as_bytes()[(start + i) as usize] != word.as_bytes()[i as usize] {
            return false;
        }
    }
    true
}

/// Parses a positive decimal fd in `s[start..end]`; `(0, false)` on empty, non-digit, zero or
/// overflow beyond the i32 fd range.
pub fn clotmon_parse_fd(s: &str, start: u64, end: u64) -> (i32, bool) {
    if start >= end {
        return (0, false);
    }
    let mut v: u64 = 0;
    let mut i = start;
    while i < end {
        let b = s.as_bytes()[i as usize];
        if b < b'0' || b > b'9' {
            return (0, false);
        }
        let d = (b - b'0') as u64;
        if v > (CLOTMON_FD_MAX - d) / 10 {
            return (0, false);
        }
        v = v * 10 + d;
        i += 1;
    }
    if v == 0 {
        return (0, false);
    }
    (v as i32, true)
}

/// Pure parser for `BLOOD_TASKS_STATS` and `BLOOD_TASKS_STATS_FD`: `BLOOD_TASKS_STATS="1"` or
/// `"stderr"` enables to stderr; a decimal fd in `BLOOD_TASKS_STATS_FD` (or in
/// `BLOOD_TASKS_STATS` other than 1) enables to that descriptor; unset, empty, `"0"`, `"off"`
/// and malformed values are disabled. An explicitly set but invalid FD disables.
pub fn parse_tasks_stats_env(raw: &Option<Str>, fd_raw: &Option<Str>) -> TasksStatsConfig {
    if let Some(v) = fd_raw {
        let (a, b) = clotmon_trim_span(v);
        if b > a {
            let (fd, ok) = clotmon_parse_fd(v, a, b);
            if !ok {
                return TasksStatsConfig {
                    sink: TasksStatsSink::Off,
                };
            }
            return TasksStatsConfig {
                sink: TasksStatsSink::Fd(fd),
            };
        }
    }
    if let Some(v) = raw {
        let (a, b) = clotmon_trim_span(v);
        if b == a {
            return TasksStatsConfig {
                sink: TasksStatsSink::Off,
            };
        }
        if clotmon_token_eq(v, a, b, "1") || clotmon_token_eq(v, a, b, "stderr") {
            return TasksStatsConfig {
                sink: TasksStatsSink::StdErr,
            };
        }
        if clotmon_token_eq(v, a, b, "0")
            || clotmon_token_eq(v, a, b, "off")
            || clotmon_token_eq(v, a, b, "false")
        {
            return TasksStatsConfig {
                sink: TasksStatsSink::Off,
            };
        }
        let (fd, ok) = clotmon_parse_fd(v, a, b);
        if ok {
            return TasksStatsConfig {
                sink: TasksStatsSink::Fd(fd),
            };
        }
    }
    TasksStatsConfig {
        sink: TasksStatsSink::Off,
    }
}

/// Writes `s` as one quoted RFC 8259 JSON string into `out` at `at`, escaping quotes,
/// backslashes and control bytes; returns the new cursor (may exceed `out.len()` when short).
pub fn clotmon_json_put_str(out: &mut [u8], at: u64, s: &str) -> u64 {
    let mut cur = at;
    rt::json::put_str(out, &mut cur, s);
    cur
}

pub fn clotmon_json_key_u64(out: &mut [u8], at: u64, key: &str, value: u64) -> u64 {
    let mut cur = at;
    rt::json::put(out, &mut cur, ",");
    cur = clotmon_json_put_str(out, cur, key);
    rt::json::put(out, &mut cur, ":");
    rt::text::write_decimal(out, cur, value)
}

pub fn clotmon_json_key_bool(out: &mut [u8], at: u64, key: &str, value: bool) -> u64 {
    let mut cur = at;
    rt::json::put(out, &mut cur, ",");
    cur = clotmon_json_put_str(out, cur, key);
    rt::json::put(out, &mut cur, if value { ":true" } else { ":false" });
    cur
}

pub fn clotmon_json_key_str(out: &mut [u8], at: u64, key: &str, value: &str) -> u64 {
    let mut cur = at;
    rt::json::put(out, &mut cur, ",");
    cur = clotmon_json_put_str(out, cur, key);
    rt::json::put(out, &mut cur, ":");
    clotmon_json_put_str(out, cur, value)
}

pub fn clotmon_ctl_mode_name(m: CtlMode) -> Str {
    match m {
        CtlMode::ObserveOnly => Str::lit("observe_only"),
        CtlMode::Active => Str::lit("active"),
    }
}

pub fn clotmon_ctl_phase_name(p: CtlPhase) -> Str {
    match p {
        CtlPhase::Cruise => Str::lit("cruise"),
        CtlPhase::ProbeUp => Str::lit("probe_up"),
        CtlPhase::Drain => Str::lit("drain"),
    }
}

pub fn clotmon_ctl_reason_name(r: CtlReason) -> Str {
    match r {
        CtlReason::Init => Str::lit("init"),
        CtlReason::Steady => Str::lit("steady"),
        CtlReason::EntitlementChanged => Str::lit("entitlement_changed"),
        CtlReason::CfsThrottle => Str::lit("cfs_throttle"),
        CtlReason::VmSteal => Str::lit("vm_steal"),
        CtlReason::PsiPressure => Str::lit("psi_pressure"),
        CtlReason::MemPressure => Str::lit("mem_pressure"),
        CtlReason::WakeLag => Str::lit("wake_lag"),
        CtlReason::ProbeStart => Str::lit("probe_start"),
        CtlReason::ProbeAccepted => Str::lit("probe_accepted"),
        CtlReason::ProbeRejected => Str::lit("probe_rejected"),
        CtlReason::IdleHold => Str::lit("idle_hold"),
        CtlReason::MutexContended => Str::lit("mutex_contended"),
    }
}

/// Formats one compact NDJSON line (`blood.tasks.stats.v1`, ending in `\n`) into `out` from a
/// caller buffer with no heap allocation. Returns bytes written, or 0 when `out` is too small.
/// Fields are TasksStats in declaration order (with `handoffs_clotmon` from `cm` between
/// `handoffs_explicit` and `handoffs_aba_retries`), then host telemetry, then Clotmon fields.
/// The v1 key `clotmon_retakes` is always 0: Clotmon never takes `P` from a running carrier.
pub fn tasks_stats_write_json(
    out: &mut [u8],
    stats: &TasksStats,
    snap: &TelemetrySnapshot,
    cm: &ClotmonSnapshot,
) -> u64 {
    let mut at: u64 = 0;
    rt::json::put(out, &mut at, "{\"schema\":");
    at = clotmon_json_put_str(out, at, "blood.tasks.stats.v1");
    let task_keys = [
        "tasks_forked",
        "tasks_completed",
        "tasks_stolen",
        "steal_misses",
        "lifo_hits",
        "global_polls",
        "handoffs_explicit",
        "handoffs_clotmon",
        "handoffs_aba_retries",
        "active_workers",
        "target_concurrency",
        "recommended_concurrency",
        "blocked_workers",
        "spawned_threads",
        "trimmed_threads",
        "throttle_events",
        "steal_shrink_events",
        "backpressure_waits",
        "backpressure_wait_ns",
        "queue_depth_peak",
        "coop_yields",
        "wake_lag_p99_ns",
    ];
    let task_vals: [u64; 22] = [
        stats.tasks_forked,
        stats.tasks_completed,
        stats.tasks_stolen,
        stats.steal_misses,
        stats.lifo_hits,
        stats.global_polls,
        stats.handoffs_explicit,
        cm.handoffs_clotmon,
        stats.handoffs_aba_retries,
        stats.active_workers,
        stats.target_concurrency,
        stats.recommended_concurrency,
        stats.blocked_workers,
        stats.spawned_threads,
        stats.trimmed_threads,
        stats.throttle_events,
        stats.steal_shrink_events,
        stats.backpressure_waits,
        stats.backpressure_wait_ns,
        stats.queue_depth_peak,
        stats.coop_yields,
        stats.wake_lag_p99_ns,
    ];
    for i in 0..task_keys.len() as u64 {
        at = clotmon_json_key_u64(out, at, task_keys[i as usize], task_vals[i as usize]);
    }
    let tel_keys = [
        "now_ns",
        "logical_cpus",
        "perf_cpus",
        "quota_us",
        "period_us",
        "nr_periods",
        "nr_throttled",
        "throttled_us",
        "psi_some_avg10_bp",
        "pids_max",
        "pids_current",
        "proc_cpu_ns",
        "cpu_total_ticks",
        "cpu_steal_ticks",
        "cpu_steal_pm",
    ];
    let tel_vals: [u64; 15] = [
        snap.now_ns,
        snap.logical_cpus as u64,
        snap.perf_cpus as u64,
        snap.quota_us,
        snap.period_us,
        snap.nr_periods,
        snap.nr_throttled,
        snap.throttled_us,
        snap.psi_some_avg10_bp as u64,
        snap.pids_max,
        snap.pids_current,
        snap.proc_cpu_ns,
        snap.cpu_total_ticks,
        snap.cpu_steal_ticks,
        snap.cpu_steal_pm as u64,
    ];
    for i in 0..tel_keys.len() as u64 {
        at = clotmon_json_key_u64(out, at, tel_keys[i as usize], tel_vals[i as usize]);
    }
    at = clotmon_json_key_bool(out, at, "mem_pressure_high", snap.mem_pressure_high);
    at = clotmon_json_key_u64(out, at, "jobserver_ceiling", snap.jobserver_ceiling as u64);
    at = clotmon_json_key_bool(out, at, "clotmon_armed", cm.armed);
    let cm_keys = [
        "clotmon_backoff_ns",
        "clotmon_sleep_ns",
        "clotmon_retakes",
        "clotmon_starvation_wakes",
        "clotmon_keepalive_ns",
    ];
    let cm_vals: [u64; 5] = [
        cm.backoff_ns,
        cm.next_sleep_ns,
        0,
        cm.starvation_wakes,
        cm.keepalive_ns,
    ];
    for i in 0..cm_keys.len() as u64 {
        at = clotmon_json_key_u64(out, at, cm_keys[i as usize], cm_vals[i as usize]);
    }
    at = clotmon_json_key_str(
        out,
        at,
        "clotmon_ctl_mode",
        &clotmon_ctl_mode_name(cm.ctl_mode),
    );
    let ctl_keys = [
        "clotmon_ctl_applied",
        "clotmon_ctl_recommended",
        "clotmon_ctl_p_eff",
        "clotmon_ctl_c_eff_pm",
    ];
    let ctl_vals: [u64; 4] = [
        cm.ctl_applied as u64,
        cm.ctl_recommended as u64,
        cm.ctl_p_eff as u64,
        cm.ctl_c_eff_pm as u64,
    ];
    for i in 0..ctl_keys.len() as u64 {
        at = clotmon_json_key_u64(out, at, ctl_keys[i as usize], ctl_vals[i as usize]);
    }
    at = clotmon_json_key_str(
        out,
        at,
        "clotmon_ctl_phase",
        &clotmon_ctl_phase_name(cm.ctl_phase),
    );
    at = clotmon_json_key_str(
        out,
        at,
        "clotmon_ctl_reason",
        &clotmon_ctl_reason_name(cm.ctl_reason),
    );
    let tail_keys = ["clotmon_ctl_steps", "clotmon_next_ctl_ns", "clotmon_ticks"];
    let tail_vals: [u64; 3] = [cm.ctl_steps, cm.next_ctl_ns, cm.ticks];
    for i in 0..tail_keys.len() as u64 {
        at = clotmon_json_key_u64(out, at, tail_keys[i as usize], tail_vals[i as usize]);
    }
    rt::json::put(out, &mut at, "}\n");
    if at <= out.len() as u64 { at } else { 0 }
}

/// Writes one stats line when `cfg` is enabled; the disabled path returns 0 without touching
/// `out` or allocating.
pub fn tasks_stats_emit(
    out: &mut [u8],
    cfg: TasksStatsConfig,
    stats: &TasksStats,
    snap: &TelemetrySnapshot,
    cm: &ClotmonSnapshot,
) -> u64 {
    if !TasksStatsConfig::enabled(cfg) {
        return 0;
    }
    tasks_stats_write_json(out, stats, snap, cm)
}
