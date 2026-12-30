//! `apps/bbench/stats.blood`.
use crate::*;

/// One decimal for a percentage, so `12.34` prints as `12.3`.
pub(crate) fn fmt_pct(x: f64) -> Str {
let mut s: Str = Str::new();
rt::text::push_f64(&mut s, x, 1);
s
}

/// Candidate/baseline duration pairs in run order. The ABBA schedule gives every command exactly
/// one slot per round, so index `i` on both sides is the same round's measurement and host drift
/// cancels inside the pair instead of widening the interval.
pub(crate) fn perf_pairs(base_samples: &Vec<Sample>, cand_samples: &Vec<Sample>) -> Vec<rt::perf::stats::Sample> {
let n: u64 = if cand_samples.len() < base_samples.len() {
cand_samples.len() as u64
} else {
base_samples.len() as u64
};
let mut pairs: Vec<rt::perf::stats::Sample> = Vec::with_capacity(n as usize);
for i in 0..n {
pairs.push(rt::perf::stats::Sample { candidate_ns: cand_samples[i as usize].wall_ns, baseline_ns: base_samples[i as usize].wall_ns });
}
pairs
}

/// Judges one candidate against the baseline with [[std.perf.stats.analyze]]: `ratio` is
/// `median(baseline / candidate)`, so `> 1.0` means the candidate won, and the interval, noise
/// gates, and inconclusive reason are the shared judge's, not bbench's.
pub(crate) fn compute_speedup(base_samples: &Vec<Sample>, cand_samples: &Vec<Sample>) -> PerfVerdict {
let pairs: Vec<rt::perf::stats::Sample> = perf_pairs(base_samples, cand_samples);
rt::perf::stats::analyze(&pairs, rt::VerdictConfig::default())
}

/// Overflow-safe floor average `floor((a + b) / 2)` for arbitrary `u64` values.
pub(crate) fn midpoint_u64_floor(a: u64, b: u64) -> u64 {
(a & b) + ((a ^ b) >> 1u64)
}

/// Exact `f64` value of a `(floor_median, half_bit)` pair returned by [[median2_sorted]].
pub(crate) fn median_parts_to_f64(parts: (u64, u8)) -> f64 {
parts.0 as f64 + (if parts.1 != 0 {
0.5
} else {
0.0
})
}

/// Overflow-safe floor median of non-empty sorted `xs` paired with its half-unit parity bit
/// (`0` when exact, `1` when the true median is `floor + 0.5`), valid across all `u64` values.
pub(crate) fn median2_sorted(sorted: &[u64]) -> (u64, u8) {
let n: u64 = sorted.len() as u64;
if n == 0 {
(0, 0)
} else if (n & 1) == 1 {
(sorted[(n / 2) as usize], 0)
} else {
let a: u64 = sorted[(n / 2 - 1) as usize];
let b: u64 = sorted[(n / 2) as usize];
(midpoint_u64_floor(a, b), ((a ^ b) & 1) as u8)
}
}

/// Floor median of an OS counter, `None` when `vals` is empty or any sample lacks the counter,
/// so an unmeasured counter never reads as a measured zero.
pub(crate) fn median_counter(vals: &[Option<u64>]) -> Option<u64> {
if vals.is_empty() {
return None;
}
let mut present: Vec<u64> = Vec::with_capacity(vals.len());
for &v in vals.iter() {
match v {
Some(x) => present.push(x),
None => return None,
}
}
Some(median_u64_floor(&mut present))
}

/// Floor median of unsorted `vals` for `rusage` counters, where a fractional median means nothing.
pub(crate) fn median_u64_floor(vals: &mut Vec<u64>) -> u64 {
let n: u64 = vals.len() as u64;
if n == 0 {
return 0;
}
rt::vec_::sort_u64(vals);
if (n & 1) == 1 {
vals[(n / 2) as usize]
} else {
midpoint_u64_floor(vals[(n / 2 - 1) as usize], vals[(n / 2) as usize])
}
}

/// Linear-interpolated quantile (`p` in `[0.0, 1.0]`) over sorted `u64` samples. Only the
/// display-only Tukey IQR fences in [[summarize_samples]] read it; no verdict does.
pub(crate) fn quantile_sorted(sorted: &[u64], p: f64) -> f64 {
let n: u64 = sorted.len() as u64;
if n == 0 {
return 0.0;
}
if n == 1 {
return sorted[0] as f64;
}
let pos: f64 = p * (n - 1) as f64;
let lo_idx: u64 = pos.floor() as u64;
let hi_idx: u64 = if lo_idx + 1 < n {
lo_idx + 1
} else {
lo_idx
};
let frac: f64 = pos - lo_idx as f64;
sorted[lo_idx as usize] as f64 * (1.0 - frac) + sorted[hi_idx as usize] as f64 * frac
}

/// 95% confidence interval of one duration series' median, answered by [[std.perf.stats.analyze]].
/// The judge compares paired durations by ratio, and a series paired against a `1 ns` reference has
/// ratios equal to the series itself, so its percentile-bootstrap median interval is this median's
/// interval — one bootstrap implementation, not two. A zero-duration run has no honest ratio (the
/// judge refuses it), so it cancels the interval and the observed median answers alone.
pub(crate) fn median_ci95(walls: &[u64]) -> (f64, f64) {
let n: u64 = walls.len() as u64;
let med: f64 = median_parts_to_f64(median2_sorted(walls));
if n <= 1 {
return (med, med);
}
let mut pairs: Vec<rt::perf::stats::Sample> = Vec::with_capacity(n as usize);
for &w in walls.iter() {
if w == 0 {
return (med, med);
}
pairs.push(rt::perf::stats::Sample { candidate_ns: 1, baseline_ns: w });
}
let verdict: PerfVerdict = rt::perf::stats::analyze(&pairs, rt::VerdictConfig::default());
verdict.ci()
}

pub(crate) fn opt_median_u64(vals: &mut Vec<u64>) -> Option<u64> {
if vals.is_empty() {
None
} else {
Some(median_u64_floor(vals))
}
}

/// Summarizes per-sample user-space hardware PMU counter medians and derived IPC.
/// Returns `None` when no sample carried any counter reading.
pub(crate) fn summarize_hw(samples: &[Sample]) -> Option<HwStats> {
let mut insts: Vec<u64> = Vec::new();
let mut cycs: Vec<u64> = Vec::new();
let mut bmiss: Vec<u64> = Vec::new();
for s in samples.iter() {
if let Some(h) = s.hw {
if let Some(v) = h.instructions {
insts.push(v);
}
if let Some(v) = h.cycles {
cycs.push(v);
}
if let Some(v) = h.branch_misses {
bmiss.push(v);
}
}
}
let instructions_median: Option<u64> = opt_median_u64(&mut insts);
let cycles_median: Option<u64> = opt_median_u64(&mut cycs);
let branch_misses_median: Option<u64> = opt_median_u64(&mut bmiss);
if matches!(instructions_median, None) && matches!(cycles_median, None) && matches!(branch_misses_median, None) {
return None;
}
let ipc: Option<f64> = match (instructions_median, cycles_median) {
(Some(ins), Some(cyc)) if cyc > 0 => Some(ins as f64 / cyc as f64),
_ => None,
};
Some(HwStats { instructions_median, cycles_median, branch_misses_median, ipc, instructions_ratio: None })
}

/// `baseline / candidate` median instruction ratio (`> 1.0` means fewer instructions, matching `speedup.ratio`).
pub(crate) fn compute_instructions_ratio(base_ins: Option<u64>, cand_ins: Option<u64>) -> Option<f64> {
match (base_ins, cand_ins) {
(Some(b), Some(c)) if c > 0 => Some(b as f64 / c as f64),
_ => None,
}
}

/// Every sample's wall time in seconds, the report's one unit.
pub(crate) fn samples_seconds(samples: &[Sample]) -> Vec<f64> {
let mut out: Vec<f64> = Vec::with_capacity(samples.len());
for s in samples.iter() {
out.push(s.wall_ns as f64 / 1_000_000_000.0);
}
out
}

/// Summarizes timed `samples` into wall-clock statistics, `rusage` resource medians, and warnings.
/// The median interval comes from [[median_ci95]]; everything here describes the table, and any
/// claim about whether a candidate actually won is the shared judge's.
pub(crate) fn summarize_samples(samples: &Vec<Sample>, warmup: u64, origin: RunOrigin) -> (TimeStats, ResourceStats, Vec<Str>) {
let n: u64 = samples.len() as u64;
if n == 0 {
let empty_t: TimeStats = TimeStats { runs: 0, median_s: 0.0, mad_s: 0.0, ci95_low_s: 0.0, ci95_high_s: 0.0, mean_s: 0.0, stddev_s: 0.0, min_s: 0.0, max_s: 0.0, iqr_s: 0.0, p25_s: 0.0, p75_s: 0.0, p95_s: 0.0, cv_pct: 0.0, outliers_low: 0, outliers_high: 0 };
let empty_r: ResourceStats = ResourceStats { peak_rss_median_bytes: 0, peak_rss_kib: 0.0, peak_rss_mib: 0.0, peak_rss_min_bytes: 0, peak_rss_max_bytes: 0, max_rss_kb: 0.0, user_median_ms: 0.0, sys_median_ms: 0.0, minor_faults_median: None, major_faults_median: None, voluntary_csw_median: None, involuntary_csw_median: None, page_faults_median: None, peak_rss_floor_bytes: None, rss_probe_samples: 0, rss_method: Str::lit("none") };
return (empty_t, empty_r, Vec::new());
}
let first_wall_ns: u64 = samples[0].wall_ns;
let mut walls: Vec<u64> = Vec::with_capacity(n as usize);
let mut rsss: Vec<u64> = Vec::with_capacity(n as usize);
let mut users: Vec<u64> = Vec::with_capacity(n as usize);
let mut syss: Vec<u64> = Vec::with_capacity(n as usize);
let mut minfs: Vec<Option<u64>> = Vec::with_capacity(n as usize);
let mut majfs: Vec<Option<u64>> = Vec::with_capacity(n as usize);
let mut vcsws: Vec<Option<u64>> = Vec::with_capacity(n as usize);
let mut icsws: Vec<Option<u64>> = Vec::with_capacity(n as usize);
let mut totfs: Vec<Option<u64>> = Vec::with_capacity(n as usize);
let mut sum_ns: f64 = 0.0;
let mut rss_nonzero: u64 = 0;
for s in samples.iter() {
walls.push(s.wall_ns);
rsss.push(s.peak_rss_bytes);
if s.peak_rss_bytes > 0 {
rss_nonzero += 1;
}
users.push(s.user_ns);
syss.push(s.sys_ns);
minfs.push(s.minor_faults);
majfs.push(s.major_faults);
vcsws.push(s.voluntary_csw);
icsws.push(s.involuntary_csw);
totfs.push(s.page_faults);
sum_ns += s.wall_ns as f64;
}
rt::vec_::sort_u64(&mut walls);
let (med_floor, med_half): (u64, u8) = median2_sorted(&walls);
let median_ns: f64 = median_parts_to_f64((med_floor, med_half));
// When med_half == 1, |w - (med_floor + 0.5)| = d + 0.5 where d = (w - med_floor - 1) for
// w > med_floor and d = (med_floor - w) for w <= med_floor, keeping every step in u64.
let mut devs: Vec<u64> = Vec::with_capacity(n as usize);
if med_half == 0 {
for &w in walls.iter() {
devs.push(if w >= med_floor {
w - med_floor
} else {
med_floor - w
});
}
} else {
for &w in walls.iter() {
devs.push(if w > med_floor {
w - med_floor - 1
} else {
med_floor - w
});
}
}
rt::vec_::sort_u64(&mut devs);
let mad_ns: f64 = median_parts_to_f64(median2_sorted(&devs)) + (if med_half != 0 {
0.5
} else {
0.0
});
let (ci95_low_ns, ci95_high_ns) = median_ci95(&walls);
let mean_ns: f64 = sum_ns / n as f64;
let stddev_ns: f64 = if n >= 2 {
let mut sq: f64 = 0.0;
for &w in walls.iter() {
let d: f64 = w as f64 - mean_ns;
sq += d * d;
}
(sq / (n - 1) as f64).sqrt()
} else {
0.0
};
let q1: f64 = quantile_sorted(&walls, 0.25);
let q3: f64 = quantile_sorted(&walls, 0.75);
let p95_ns: f64 = quantile_sorted(&walls, 0.95);
let iqr_ns: f64 = if q3 > q1 {
q3 - q1
} else {
0.0
};
let cv_pct: f64 = if mean_ns > 0.0 {
stddev_ns / mean_ns * 100.0
} else {
0.0
};
let (lo_fence, hi_fence) = if iqr_ns > 0.0 {
(q1 - 1.5 * iqr_ns, q3 + 1.5 * iqr_ns)
} else if mad_ns > 0.0 {
let band: f64 = 3.5 * 1.4826 * mad_ns;
(median_ns - band, median_ns + band)
} else {
(median_ns * 0.95, median_ns * 1.05)
};
// Far-out fence: the "> Q3 + 3*IQR" tail that no host noise explains, reported separately
// from the Tukey 1.5*IQR flags so a single cold run is never mistaken for a noisy host.
let extreme_fence: f64 = q3 + 3.0 * iqr_ns;
let mut outliers_low: u64 = 0;
let mut outliers_high: u64 = 0;
let mut outliers_extreme: u64 = 0;
if n >= 4 && median_ns > 0.0 {
for &w in walls.iter() {
let wf: f64 = w as f64;
if wf < lo_fence {
outliers_low += 1;
} else if wf > hi_fence {
outliers_high += 1;
}
if iqr_ns > 0.0 && wf > extreme_fence {
outliers_extreme += 1;
}
}
}
let mut warnings: Vec<Str> = Vec::new();
if outliers_low + outliers_high > 0 {
warnings.push(rt::text(&[&"detected ", &(outliers_low + outliers_high), &" statistical outlier(s) (", &outliers_high, &" slow, ", &outliers_low, &" fast) across ", &n, &" runs"]));
}
if outliers_extreme > 0 {
warnings.push(rt::text(&[&"NOISY: ", &outliers_extreme, &" run(s) beyond Q3 + 3×IQR (", &fmt_pct(cv_pct), &"% CV); results may not be reproducible"]));
} else if n >= 3 && cv_pct > 10.0 {
warnings.push(rt::text(&[&"NOISY: coefficient of variation is ", &fmt_pct(cv_pct), &"% (> 10%); rerun on a quieter host or add --runs"]));
}
if matches!(origin, RunOrigin::Live) {
if warmup == 0 && n >= 3 && first_wall_ns as f64 > median_ns * 1.5 {
let mut msg = Str::lit("first run was >1.5x slower than median with --warmup 0");
msg.push_str(" (cold cache likely; consider --warmup 3)");
warnings.push(msg);
}
if median_ns > 0.0 && median_ns < 5_000_000.0 {
let mut msg = Str::lit("median runtime is under 5 ms; ");
msg.push_str("process spawn/wait4 overhead contributes to wall time");
warnings.push(msg);
}
}
rt::vec_::sort_u64(&mut rsss);
let rss_min: u64 = rsss[0];
let rss_max: u64 = rsss[(n - 1) as usize];
let rss_med: u64 = if rsss[((n - 1) / 2) as usize] == 0 {
0
} else if (n & 1) == 1 {
rsss[(n / 2) as usize]
} else {
midpoint_u64_floor(rsss[(n / 2 - 1) as usize], rsss[(n / 2) as usize])
};
let user_med_ns: u64 = median_u64_floor(&mut users);
let sys_med_ns: u64 = median_u64_floor(&mut syss);
let minf_med: Option<u64> = median_counter(&minfs);
let majf_med: Option<u64> = median_counter(&majfs);
let vcsw_med: Option<u64> = median_counter(&vcsws);
let icsw_med: Option<u64> = median_counter(&icsws);
let totf_med: Option<u64> = median_counter(&totfs);
let tstats: TimeStats = TimeStats { runs: n, median_s: median_ns / 1_000_000_000.0, mad_s: mad_ns / 1_000_000_000.0, ci95_low_s: ci95_low_ns / 1_000_000_000.0, ci95_high_s: ci95_high_ns / 1_000_000_000.0, mean_s: mean_ns / 1_000_000_000.0, stddev_s: stddev_ns / 1_000_000_000.0, min_s: walls[0] as f64 / 1_000_000_000.0, max_s: walls[(n - 1) as usize] as f64 / 1_000_000_000.0, iqr_s: iqr_ns / 1_000_000_000.0, p25_s: q1 / 1_000_000_000.0, p75_s: q3 / 1_000_000_000.0, p95_s: p95_ns / 1_000_000_000.0, cv_pct, outliers_low, outliers_high };
let rstats: ResourceStats = ResourceStats { peak_rss_median_bytes: rss_med, peak_rss_kib: rss_med as f64 / 1024.0, peak_rss_mib: rss_med as f64 / 1_048_576.0, peak_rss_min_bytes: rss_min, peak_rss_max_bytes: rss_max, max_rss_kb: rss_max as f64 / 1024.0, user_median_ms: user_med_ns as f64 / 1_000_000.0, sys_median_ms: sys_med_ns as f64 / 1_000_000.0, minor_faults_median: minf_med, major_faults_median: majf_med, voluntary_csw_median: vcsw_med, involuntary_csw_median: icsw_med, page_faults_median: totf_med, rss_probe_samples: rss_nonzero, rss_method: if rss_nonzero > 0 {
Str::lit("wait4")
} else {
Str::lit("none")
}, peak_rss_floor_bytes: None };
(tstats, rstats, warnings)
}
