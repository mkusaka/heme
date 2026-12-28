use crate::threads::translated::*;

/// The CFS period Linux uses when `cpu.max` names none (100 ms).
pub const TELEMETRY_DEFAULT_PERIOD_US: u64 = 100_000;

/// The widest entitlement in CPUs a snapshot reports: one per scheduler slot.
pub const TELEMETRY_MAX_CPUS: u64 = 256;

/// `memory.pressure` `some avg10` at or above this (basis points) marks reclaim pressure.
pub const TELEMETRY_MEM_PRESSURE_BP: u32 = 1000;

/// The largest procfs, cgroupfs or PSI file the sampler reads.
pub const TELEMETRY_READ_MAX: u64 = 4096;

/// `CLOCK_PROCESS_CPUTIME_ID`: 2 on Linux, 12 on macOS.
pub const TELEMETRY_CLOCK_PROCESS_CPUTIME_LINUX: i32 = 2;

pub const TELEMETRY_CLOCK_PROCESS_CPUTIME_DARWIN: i32 = 12;

/// One reading of the host: CPU entitlement, quota throttling, pressure, steal and process CPU.
/// Every field defaults to "unlimited" or "no signal", so a scripted snapshot names only what it
/// sets. Not `Copy` (it is wider than a cache line): callers borrow it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelemetrySnapshot {
    /// Monotonic time of the reading.
    pub now_ns: u64,
    /// CPUs this process may run on.
    pub logical_cpus: u32,
    /// Performance-core CPUs (`hw.perflevel0.logicalcpu` on macOS). The live sampler sets it
    /// equal to `logical_cpus` on uniform hosts; `0` means unknown and counts every CPU.
    pub perf_cpus: u32,
    /// cgroup v2 `cpu.max` quota; `0` is unlimited (`max`).
    pub quota_us: u64,
    /// cgroup v2 `cpu.max` period.
    pub period_us: u64,
    /// `cpu.stat` `nr_periods`: CFS periods in which the group was runnable.
    pub nr_periods: u64,
    /// `cpu.stat` `nr_throttled`.
    pub nr_throttled: u64,
    /// `cpu.stat` `throttled_usec`, summed over the group's CPUs.
    pub throttled_us: u64,
    /// PSI `cpu.pressure` `some avg10` in basis points (`12.34%` is `1234`).
    pub psi_some_avg10_bp: u32,
    /// cgroup v2 `pids.max`; `0` is unlimited (`max`).
    pub pids_max: u64,
    /// cgroup v2 `pids.current` at the level whose `pids.max` binds (the leaf when none does).
    pub pids_current: u64,
    /// Cumulative user + system CPU of this process.
    pub proc_cpu_ns: u64,
    /// `/proc/stat` aggregate `cpu` ticks (user through steal) and its steal column; derive
    /// `cpu_steal_pm` from two readings with [[TelemetrySnapshot.set_steal_since]].
    pub cpu_total_ticks: u64,
    pub cpu_steal_ticks: u64,
    /// Hypervisor steal over the last sampling interval, per mille (`0..=1000`).
    pub cpu_steal_pm: u32,
    /// `memory.pressure` `some avg10` is at or above 10%.
    pub mem_pressure_high: bool,
    /// Job-server lease ceiling on runnable width; `0` is unset.
    pub jobserver_ceiling: u32,
}

/// Whether `a / b < c / d` exactly (by 128-bit cross products), for nonzero `b` and `d`.
pub fn telemetry_ratio_lt(a: u64, b: u64, c: u64, d: u64) -> bool {
    let lhs = rt::u64_::mul_wide(a, d);
    let rhs = rt::u64_::mul_wide(c, b);
    lhs.hi < rhs.hi || (lhs.hi == rhs.hi && lhs.lo < rhs.lo)
}

/// `floor(a * b / c)` exactly, through a 128-bit product: saturates at `std.u64.MAX` when the
/// quotient does not fit, and `c == 0` reads as `0`.
pub fn telemetry_mul_div(a: u64, b: u64, c: u64) -> u64 {
    if c == 0 {
        return 0;
    }
    let w = rt::u64_::mul_wide(a, b);
    os::divmod_u128(w.hi, w.lo, c).0
}

/// `a - b`, or `0` when `b > a` (a counter that reset or went backwards).
pub fn telemetry_sub_sat(a: u64, b: u64) -> u64 {
    if a > b { a - b } else { 0 }
}

pub fn telemetry_is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\r' || b == b'\n'
}

/// The first index at or after `at` that is not a space or tab.
pub fn telemetry_skip_spaces(s: &str, at: u64) -> u64 {
    let n = s.len() as u64;
    let mut i = at;
    while i < n && (s.as_bytes()[i as usize] == b' ' || s.as_bytes()[i as usize] == b'\t') {
        i += 1;
    }
    i
}

/// The first index at or after `at` that is not ASCII whitespace.
pub fn telemetry_skip_blank(s: &str, at: u64) -> u64 {
    let n = s.len() as u64;
    let mut i = at;
    while i < n && telemetry_is_blank(s.as_bytes()[i as usize]) {
        i += 1;
    }
    i
}

/// Whether only ASCII whitespace follows `at`.
pub fn telemetry_rest_blank(s: &str, at: u64) -> bool {
    telemetry_skip_blank(s, at) == s.len() as u64
}

/// The index of the `\n` ending the line holding `at`, or `s.len()`.
pub fn telemetry_line_end(s: &str, at: u64) -> u64 {
    let n = s.len() as u64;
    let mut i = at;
    while i < n && s.as_bytes()[i as usize] != b'\n' {
        i += 1;
    }
    i
}

/// The index just past the line holding `at` (past its `\n`, or `s.len()`).
pub fn telemetry_next_line(s: &str, at: u64) -> u64 {
    let end = telemetry_line_end(s, at);
    if end < s.len() as u64 { end + 1 } else { end }
}

/// Whether `word` sits at `at`, followed by a space, tab, line end or the end of `s`.
pub fn telemetry_word_at(s: &str, at: u64, word: &str) -> bool {
    let n = s.len() as u64;
    let w = word.len() as u64;
    if at > n || n - at < w {
        return false;
    }
    for k in 0u64..w {
        if s.as_bytes()[(at + k) as usize] != word.as_bytes()[k as usize] {
            return false;
        }
    }
    at + w == n || telemetry_is_blank(s.as_bytes()[(at + w) as usize])
}

/// Whether `s` holds `key` at `at`, with anything after it.
pub fn telemetry_prefix_at(s: &str, at: u64, key: &str) -> bool {
    let n = s.len() as u64;
    let w = key.len() as u64;
    if at > n || n - at < w {
        return false;
    }
    for k in 0u64..w {
        if s.as_bytes()[(at + k) as usize] != key.as_bytes()[k as usize] {
            return false;
        }
    }
    true
}

/// The decimal digits at `at`: `(value, end, ok)`. `ok` is false when no digit starts at `at` or
/// the value overflows `u64`; `end` is past every digit either way.
pub fn telemetry_scan_u64(s: &str, at: u64) -> (u64, u64, bool) {
    let n = s.len() as u64;
    let mut i = at;
    let mut v: u64 = 0;
    let mut ok = true;
    while i < n && s.as_bytes()[i as usize] >= b'0' && s.as_bytes()[i as usize] <= b'9' {
        let d = (s.as_bytes()[i as usize] - b'0') as u64;
        if v > (u64::MAX - d) / 10 {
            ok = false;
        } else {
            v = v * 10 + d;
        }
        i += 1;
    }
    (v, i, ok && i > at)
}

/// Linux cgroup v2 `cpu.max` (`"<quota|max> [period]"`) as `(quota_us, period_us)`, with quota
/// `0` for unlimited. A missing period reads as 100 ms; malformed, zero-period or overflowing
/// input reads as unlimited.
pub fn parse_cgroup_cpu_max(s: &str) -> (u64, u64) {
    let mut i = telemetry_skip_blank(s, 0);
    let mut quota: u64 = 0;
    if telemetry_word_at(s, i, "max") {
        i += 3;
    } else {
        let (q, end, ok) = telemetry_scan_u64(s, i);
        if !ok || q == 0 {
            return (0, TELEMETRY_DEFAULT_PERIOD_US);
        }
        if end < s.len() as u64 && !telemetry_is_blank(s.as_bytes()[end as usize]) {
            return (0, TELEMETRY_DEFAULT_PERIOD_US);
        }
        quota = q;
        i = end;
    }
    let j = telemetry_skip_spaces(s, i);
    if j == s.len() as u64 || s.as_bytes()[j as usize] == b'\n' || s.as_bytes()[j as usize] == b'\r'
    {
        if !telemetry_rest_blank(s, j) {
            return (0, TELEMETRY_DEFAULT_PERIOD_US);
        }
        return (quota, TELEMETRY_DEFAULT_PERIOD_US);
    }
    let (period, end, ok) = telemetry_scan_u64(s, j);
    if !ok || period == 0 || !telemetry_rest_blank(s, end) {
        return (0, TELEMETRY_DEFAULT_PERIOD_US);
    }
    (quota, period)
}

/// The value of `key` in a flat `"<key> <u64>\n"` file such as cgroup v2 `cpu.stat`: the line
/// must hold exactly the key, blanks, and one decimal integer. Absent, malformed or overflowing
/// values read as `0`.
pub fn parse_cgroup_stat_field(s: &str, key: &str) -> u64 {
    let n = s.len() as u64;
    if key.is_empty() {
        return 0;
    }
    let mut at: u64 = 0;
    while at < n {
        let end = telemetry_line_end(s, at);
        if telemetry_word_at(s, at, key) && (at + key.len() as u64) < end {
            let v = telemetry_skip_spaces(s, at + key.len() as u64);
            let (val, stop, ok) = telemetry_scan_u64(s, v);
            let tail = telemetry_skip_spaces(s, stop);
            let clean = tail == end || (tail + 1 == end && s.as_bytes()[tail as usize] == b'\r');
            return if ok && clean { val } else { 0 };
        }
        at = telemetry_next_line(s, at);
    }
    0
}

/// cgroup v2 `cpu.stat` as `(nr_throttled, throttled_usec)`; absent or malformed fields read
/// as `0`.
pub fn parse_cgroup_cpu_stat(s: &str) -> (u64, u64) {
    (
        parse_cgroup_stat_field(s, "nr_throttled"),
        parse_cgroup_stat_field(s, "throttled_usec"),
    )
}

/// A single-number cgroup v2 file such as `pids.current`; `max`, malformed and overflowing
/// input read as `0`.
pub fn parse_cgroup_u64(s: &str) -> u64 {
    let i = telemetry_skip_blank(s, 0);
    let (v, end, ok) = telemetry_scan_u64(s, i);
    if ok && telemetry_rest_blank(s, end) {
        v
    } else {
        0
    }
}

/// cgroup v2 `pids.max` (`"max"` or a count); `0` is unlimited, and malformed input reads as
/// unlimited. A numeric `0` (no new tasks at all) reads as `1`, the tightest limit this
/// encoding carries.
pub fn parse_cgroup_pids_max(s: &str) -> u64 {
    let i = telemetry_skip_blank(s, 0);
    if telemetry_word_at(s, i, "max") {
        return 0;
    }
    let (v, end, ok) = telemetry_scan_u64(s, i);
    if !ok || !telemetry_rest_blank(s, end) {
        return 0;
    }
    if v == 0 { 1 } else { v }
}

/// PSI `avg10=<pct>` at `at` in basis points (clamped to `10000`), or `0` when malformed.
pub fn telemetry_psi_value_bp(s: &str, at: u64, end: u64) -> u32 {
    let (whole, stop, ok) = telemetry_scan_u64(s, at);
    if !ok {
        return 0;
    }
    let mut frac: u64 = 0;
    let mut j = stop;
    if j < end && s.as_bytes()[j as usize] == b'.' {
        j += 1;
        let mut digits: u64 = 0;
        while j < end && s.as_bytes()[j as usize] >= b'0' && s.as_bytes()[j as usize] <= b'9' {
            if digits < 2 {
                frac = frac * 10 + (s.as_bytes()[j as usize] - b'0') as u64;
            }
            digits += 1;
            j += 1;
        }
        if digits == 1 {
            frac *= 10;
        }
    }
    if j < end && !telemetry_is_blank(s.as_bytes()[j as usize]) {
        return 0;
    }
    if whole >= 100 {
        return 10000;
    }
    (whole * 100 + frac) as u32
}

/// PSI `some avg10=<pct>` (`cpu.pressure`, `memory.pressure`, `/proc/pressure/*`) in basis
/// points, clamped to `10000`. Reads the integer part and up to two decimals; an absent `some`
/// line, a malformed value or an overflowing one reads as `0`.
pub fn parse_psi_some_avg10_bp(s: &str) -> u32 {
    let n = s.len() as u64;
    let mut at: u64 = 0;
    while at < n {
        let end = telemetry_line_end(s, at);
        if telemetry_word_at(s, at, "some") {
            let mut i = at + 4;
            while i < end {
                while i < end && telemetry_is_blank(s.as_bytes()[i as usize]) {
                    i += 1;
                }
                if telemetry_prefix_at(s, i, "avg10=") {
                    return telemetry_psi_value_bp(s, i + 6, end);
                }
                while i < end && !telemetry_is_blank(s.as_bytes()[i as usize]) {
                    i += 1;
                }
            }
            return 0;
        }
        at = telemetry_next_line(s, at);
    }
    0
}

/// `/proc/stat`'s aggregate `cpu` line as `(total_ticks, steal_ticks)`, where total sums user,
/// nice, system, idle, iowait, irq, softirq and steal (guest time is already inside user and
/// nice). Kernels without a steal column report `0` steal; a missing, malformed or overflowing
/// line reads as `(0, 0)`.
pub fn parse_proc_stat_cpu_totals(s: &str) -> (u64, u64) {
    let n = s.len() as u64;
    let mut at: u64 = 0;
    while at < n {
        let end = telemetry_line_end(s, at);
        if telemetry_word_at(s, at, "cpu") {
            let mut i = at + 3;
            let mut total: u64 = 0;
            let mut steal: u64 = 0;
            let mut col: u64 = 0;
            while col < 8 {
                let j = telemetry_skip_spaces(s, i);
                if j >= end || s.as_bytes()[j as usize] == b'\r' {
                    break;
                }
                let (v, stop, ok) = telemetry_scan_u64(s, j);
                if !ok || (stop < end && !telemetry_is_blank(s.as_bytes()[stop as usize])) {
                    return (0, 0);
                }
                if total > u64::MAX - v {
                    return (0, 0);
                }
                total += v;
                if col == 7 {
                    steal = v;
                }
                col += 1;
                i = stop;
            }
            return if col == 0 { (0, 0) } else { (total, steal) };
        }
        at = telemetry_next_line(s, at);
    }
    (0, 0)
}

/// Steal over the interval between two `/proc/stat` readings, per mille (`0..=1000`). A counter
/// that did not advance or went backwards reads as `0`.
pub fn steal_permille(prev_total: u64, prev_steal: u64, total: u64, steal: u64) -> u32 {
    let dt = telemetry_sub_sat(total, prev_total);
    let ds = telemetry_sub_sat(steal, prev_steal);
    if dt == 0 {
        return 0;
    }
    let pm = telemetry_mul_div(ds, 1000, dt);
    if pm > 1000 { 1000 } else { pm as u32 }
}

impl TelemetrySnapshot {
    /// Sets `cur.cpu_steal_pm` from the `/proc/stat` ticks of `prev` and `cur`.
    pub fn set_steal_since(&mut self, prev: &TelemetrySnapshot) {
        self.cpu_steal_pm = steal_permille(
            prev.cpu_total_ticks,
            prev.cpu_steal_ticks,
            self.cpu_total_ticks,
            self.cpu_steal_ticks,
        );
    }
}

/// The CPU entitlement in `snap` as `(p_eff_int, c_eff_pm)`: `c_eff_pm` is the fractional
/// entitlement in milli-CPUs (`min(perf or logical CPUs, quota / period)`, so `1.5` CPUs is
/// `1500`), and `p_eff_int = ceil(c_eff)` clamped to `1..=256` and capped by a nonzero
/// `jobserver_ceiling`.
pub fn effective_entitlement(snap: &TelemetrySnapshot) -> (u32, u32) {
    let mut cpus = snap.logical_cpus as u64;
    if snap.perf_cpus > 0 && snap.perf_cpus < snap.logical_cpus {
        cpus = snap.perf_cpus as u64;
    }
    if cpus == 0 {
        cpus = 1;
    }
    if cpus > TELEMETRY_MAX_CPUS {
        cpus = TELEMETRY_MAX_CPUS;
    }
    let mut c_pm = cpus * 1000;
    let mut p = cpus;
    if snap.quota_us > 0 {
        let period = if snap.period_us == 0 {
            TELEMETRY_DEFAULT_PERIOD_US
        } else {
            snap.period_us
        };
        let q_pm = telemetry_mul_div(snap.quota_us, 1000, period);
        if q_pm < c_pm {
            c_pm = q_pm;
        }
        // The whole-CPU ceiling comes from the quota itself, so `100001 100000` is 2, not 1.
        let q_cpus = snap.quota_us / period + (if snap.quota_us % period != 0 { 1 } else { 0 });
        if q_cpus < p {
            p = q_cpus;
        }
    }
    if c_pm == 0 {
        c_pm = 1;
    }
    if p == 0 {
        p = 1;
    }
    if snap.jobserver_ceiling > 0 && (snap.jobserver_ceiling as u64) < p {
        p = snap.jobserver_ceiling as u64;
    }
    (p as u32, c_pm as u32)
}

/// The carriers a cgroup PID budget leaves: `min((pids_max - pids_current) / 2, pids_max / 4)`,
/// at least `1` when `pids_max` is small or the budget is spent, and `u64::MAX` when `pids_max`
/// is `0` (unlimited).
pub fn pids_carrier_bound(pids_max: u64, pids_current: u64) -> u64 {
    if pids_max == 0 {
        return u64::MAX;
    }
    let headroom = telemetry_sub_sat(pids_max, pids_current) / 2;
    let quarter = pids_max / 4;
    let bound = if quarter < headroom {
        quarter
    } else {
        headroom
    };
    if bound == 0 { 1 } else { bound }
}

/// The hard ceiling on OS carrier threads: `min(max(256, 16 * cpus), rlimit_nproc / 4,
/// (pids_max - pids_current) / 2, pids_max / 4)`, where `0` limits are unlimited, at least `1`
/// and at most `u32::MAX`.
pub fn hard_carrier_cap(
    logical_cpus: u32,
    rlimit_nproc: u64,
    pids_max: u64,
    pids_current: u64,
) -> u32 {
    let per_cpu = logical_cpus as u64 * 16;
    let mut cap: u64 = if per_cpu > 256 { per_cpu } else { 256 };
    if rlimit_nproc > 0 && rlimit_nproc / 4 < cap {
        cap = rlimit_nproc / 4;
    }
    let pids = pids_carrier_bound(pids_max, pids_current);
    if pids < cap {
        cap = pids;
    }
    if cap == 0 {
        cap = 1;
    }
    if cap > u32::MAX as u64 {
        u32::MAX
    } else {
        cap as u32
    }
}

/// This process's cgroup v2 directory under `/sys/fs/cgroup` (from `/proc/self/cgroup`'s `0::`
/// line), or the root when it is absent or names `..` or NUL.
pub fn telemetry_cgroup_dir() -> Str {
    let text = os::telemetry_read_small("/proc/self/cgroup");
    let n = text.len() as u64;
    let mut at: u64 = 0;
    while at < n {
        let end = telemetry_line_end(&text, at);
        if end - at > 3
            && text.as_bytes()[at as usize] == b'0'
            && text.as_bytes()[(at + 1) as usize] == b':'
            && text.as_bytes()[(at + 2) as usize] == b':'
        {
            let mut stop = end;
            if text.as_bytes()[(stop - 1) as usize] == b'\r' {
                stop -= 1;
            }
            while stop > at + 4 && text.as_bytes()[(stop - 1) as usize] == b'/' {
                stop -= 1;
            }
            if stop <= at + 4 || text.as_bytes()[(at + 3) as usize] != b'/' {
                return Str::lit("/sys/fs/cgroup");
            }
            let rel = Str::from(&text[(at + 3) as usize..stop as usize]);
            let probe = rt::text(&[&rel, &"/"]);
            if probe.contains("/../") || rel.contains("\u{0}") {
                return Str::lit("/sys/fs/cgroup");
            }
            return rt::text(&[&"/sys/fs/cgroup", &rel]);
        }
        at = telemetry_next_line(&text, at);
    }
    Str::lit("/sys/fs/cgroup")
}

/// The index of the last `/` in `s` before `end`, or `0`.
pub fn telemetry_last_slash(s: &str, end: u64) -> u64 {
    let mut i = end;
    while i > 0 {
        i -= 1;
        if s.as_bytes()[i as usize] == b'/' {
            return i;
        }
    }
    0
}

/// Linux: the tightest `cpu.max` along the cgroup ancestry (by quota / period) and that level's
/// `cpu.stat`, the tightest `pids.max` level with its own `pids.current`, the leaf's PSI, and
/// `/proc/stat` ticks.
pub fn telemetry_sample_linux(snap: &mut TelemetrySnapshot) {
    let root_len: u64 = 14;
    let leaf = telemetry_cgroup_dir();
    let mut bind_len = leaf.len() as u64;
    let mut pids_bound = false;
    let mut best_pids: u64 = 0;
    let mut cur_len = leaf.len() as u64;
    loop {
        let cur = Str::from(&leaf[..cur_len as usize]);
        let (q, p) =
            parse_cgroup_cpu_max(&os::telemetry_read_small(rt::text(&[&cur, &"/cpu.max"])));
        if q > 0 {
            if snap.quota_us == 0 || telemetry_ratio_lt(q, p, snap.quota_us, snap.period_us) {
                snap.quota_us = q;
                snap.period_us = p;
                bind_len = cur_len;
            }
        }
        // Keep the level whose PID budget leaves the fewest carriers: its own usage, not the
        // leaf's, bounds the headroom when siblings share it.
        let pmax =
            parse_cgroup_pids_max(&os::telemetry_read_small(rt::text(&[&cur, &"/pids.max"])));
        if pmax > 0 {
            let pcur = parse_cgroup_u64(&os::telemetry_read_small(rt::text(&[
                &cur,
                &"/pids.current",
            ])));
            let bound = pids_carrier_bound(pmax, pcur);
            let tighter = !pids_bound
                || bound < best_pids
                || (bound == best_pids
                    && telemetry_sub_sat(pmax, pcur)
                        < telemetry_sub_sat(snap.pids_max, snap.pids_current));
            if tighter {
                pids_bound = true;
                best_pids = bound;
                snap.pids_max = pmax;
                snap.pids_current = pcur;
            }
        }
        if cur_len <= root_len {
            break;
        }
        let slash = telemetry_last_slash(&leaf, cur_len);
        cur_len = if slash <= root_len { root_len } else { slash };
    }
    let bind = Str::from(&leaf[..bind_len as usize]);
    let stat = os::telemetry_read_small(rt::text(&[&bind, &"/cpu.stat"]));
    let (thr_n, thr_us) = parse_cgroup_cpu_stat(&stat);
    snap.nr_throttled = thr_n;
    snap.throttled_us = thr_us;
    snap.nr_periods = parse_cgroup_stat_field(&stat, "nr_periods");
    if !pids_bound {
        snap.pids_current = parse_cgroup_u64(&os::telemetry_read_small(rt::text(&[
            &leaf,
            &"/pids.current",
        ])));
    }
    let mut cpu_psi = os::telemetry_read_small(rt::text(&[&leaf, &"/cpu.pressure"]));
    if cpu_psi == "" {
        cpu_psi = os::telemetry_read_small("/proc/pressure/cpu");
    }
    snap.psi_some_avg10_bp = parse_psi_some_avg10_bp(&cpu_psi);
    let mut mem_psi = os::telemetry_read_small(rt::text(&[&leaf, &"/memory.pressure"]));
    if mem_psi == "" {
        mem_psi = os::telemetry_read_small("/proc/pressure/memory");
    }
    snap.mem_pressure_high = parse_psi_some_avg10_bp(&mem_psi) >= TELEMETRY_MEM_PRESSURE_BP;
    let (total, steal) = parse_proc_stat_cpu_totals(&os::telemetry_read_small("/proc/stat"));
    snap.cpu_total_ticks = total;
    snap.cpu_steal_ticks = steal;
}

/// macOS performance-core count (`hw.perflevel0.logicalcpu`), or `0` where absent.
pub(crate) fn telemetry_darwin_perf_cpus() -> u32 {
    if !cfg!(target_os = "macos") {
        return 0;
    }
    let v: i32 = os::perf_cpus();
    if v <= 0 { 0 } else { v as u32 }
}

/// One live reading of this host.
pub fn telemetry_sample_host() -> TelemetrySnapshot {
    // A fresh affinity read on Linux, so a shrunk cpuset shows; the cached count elsewhere.
    let fresh = os::affinity_cpus();
    let cpus = if fresh > 0 { fresh } else { cpu_count() };
    let logical: u32 = if cpus > u32::MAX as u64 {
        u32::MAX
    } else if cpus == 0 {
        1
    } else {
        cpus as u32
    };
    let mut snap = TelemetrySnapshot {
        now_ns: rt::monotonic_ns(),
        logical_cpus: logical,
        perf_cpus: logical,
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
    };
    snap.proc_cpu_ns = os::proc_cpu_ns();
    if cfg!(target_os = "linux") {
        telemetry_sample_linux(&mut snap);
    } else {
        let perf = telemetry_darwin_perf_cpus();
        if perf > 0 && perf < logical {
            snap.perf_cpus = perf;
        }
    }
    snap
}
