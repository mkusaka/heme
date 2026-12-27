//! Translated from `std.perf.stats`.
pub use crate::made::types::*;
use crate::perf::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf/stats.blood
/// Judge paired samples. Order of reasons is deliberate: an invalid pair fails closed, too few
/// pairs ask for more data, a bimodal measurement (two separated populations) is checked before
/// dispersion, and either a bimodal or noisy measurement crowns only when its whole CI strictly
/// clears `1.0` past [[decisive_noisy_margin]] with median and mean agreeing on direction
/// (otherwise reporting `InconclusiveReason.Bimodal` or `InconclusiveReason.Noisy`). A quiet
/// measurement crowns once it clears the effect threshold.
pub fn analyze(samples: &[Sample], cfg: VerdictConfig) -> PerfVerdict {
    let (picked, invalid) = rt::perf::stats::collect_ratios(samples);
    if invalid {
        return rt::perf::stats::inconclusive(1.0, 1.0, 1.0, InconclusiveReason::InvalidSamples);
    }
    let mut ratios = picked;
    let n: u64 = ratios.len() as u64;
    if n == 0 {
        return rt::perf::stats::inconclusive(
            1.0,
            1.0,
            1.0,
            InconclusiveReason::InsufficientSamples,
        );
    }
    rt::perf::stats::sort_f64(&mut ratios);
    let med: f64 = rt::perf::stats::median_sorted(&ratios);
    let (ci_lo, ci_hi) = rt::perf::stats::bootstrap_median_ci(&ratios, cfg);
    if n < cfg.min_samples {
        return rt::perf::stats::inconclusive(
            med,
            ci_lo,
            ci_hi,
            InconclusiveReason::InsufficientSamples,
        );
    }
    if rt::perf::stats::bimodal_gap(&ratios, med, cfg.max_relative_gap) {
        return rt::perf::stats::classify_dispersed(
            &ratios,
            med,
            ci_lo,
            ci_hi,
            cfg,
            InconclusiveReason::Bimodal,
        );
    }
    if rt::perf::stats::relative_iqr(&ratios, med) > cfg.max_relative_iqr
        || rt::perf::stats::relative_mad(&ratios, med) > cfg.max_relative_mad
    {
        return rt::perf::stats::classify_dispersed(
            &ratios,
            med,
            ci_lo,
            ci_hi,
            cfg,
            InconclusiveReason::Noisy,
        );
    }
    rt::perf::stats::classify(med, ci_lo, ci_hi, cfg)
}

// std/perf/stats.blood
/// Builds a palindromic ABBA schedule (`num_cmds * rounds` slots): even rounds run `0..num_cmds`,
/// odd rounds run `(num_cmds - 1)..=0`, cancelling linear drift across rounds. Returns an empty
/// vector when either count is zero or `num_cmds * rounds` exceeds [[MAX_SCHEDULE_SLOTS]].
pub fn build_abba_schedule(num_cmds: u64, rounds: u64) -> Vec<AbbaSlot> {
    if num_cmds == 0 || rounds == 0 {
        return Vec::new();
    }
    if num_cmds > rt::perf::stats::MAX_SCHEDULE_SLOTS / rounds {
        return Vec::new();
    }
    let mut out: Vec<AbbaSlot> = Vec::with_capacity((num_cmds * rounds) as usize);
    for r in 0..rounds {
        if (r & 1) == 0 {
            for c in 0..num_cmds {
                out.push(AbbaSlot { round: r, index: c });
            }
        } else {
            for step in 0..num_cmds {
                out.push(AbbaSlot {
                    round: r,
                    index: num_cmds - 1 - step,
                });
            }
        }
    }
    out
}

// std/perf/stats.blood
/// Median of a non-empty sorted slice; `1.0` is the neutral ratio for an empty measurement.
pub fn median_sorted(xs: &[f64]) -> f64 {
    let n: u64 = xs.len() as u64;
    if n == 0 {
        1.0
    } else if (n & 1) == 1 {
        xs[(n / 2) as usize]
    } else {
        xs[(n / 2 - 1) as usize] * 0.5 + xs[(n / 2) as usize] * 0.5
    }
}

// std/perf/stats.blood
/// Linear-interpolated quantile (`p` in `[0, 1]`, R type 7) over a non-empty sorted slice.
pub fn quantile_sorted(xs: &[f64], p: f64) -> f64 {
    assert!(xs.len() >= 1 && p >= 0.0 && p <= 1.0);
    let n: u64 = xs.len() as u64;
    if n == 1 {
        return xs[0];
    }
    let pos: f64 = p * (n - 1) as f64;
    let lo: u64 = pos.floor() as u64;
    let hi: u64 = if lo + 1 < n { lo + 1 } else { lo };
    let frac: f64 = pos - lo as f64;
    xs[lo as usize] * (1.0 - frac) + xs[hi as usize] * frac
}

// std/perf/stats.blood
/// One bootstrap resample's median via an O(n) cumulative-count rank scan over `sorted`,
/// reusing caller-supplied `counts` (at least `sorted.len` elements, overwritten in place) so
/// no inner sort or allocation happens per resample.
pub fn resample_median(sorted: &[f64], counts: &mut Vec<u64>, rng: &mut Rng) -> f64 {
    assert!(sorted.len() >= 1 && counts.len() >= sorted.len());
    let n: u64 = sorted.len() as u64;
    for i in 0..n {
        counts[i as usize] = 0;
    }
    for _ in 0..n {
        let at: u64 = rng.below(n);
        counts[at as usize] = counts[at as usize] + 1;
    }
    if (n & 1) == 1 {
        let target: u64 = n / 2;
        let mut acc: u64 = 0;
        for i in 0..n {
            acc += counts[i as usize];
            if acc > target {
                return sorted[i as usize];
            }
        }
        sorted[(n - 1) as usize]
    } else {
        let t0: u64 = n / 2 - 1;
        let t1: u64 = n / 2;
        let mut acc: u64 = 0;
        let mut v0: f64 = 0.0;
        let mut got0: bool = false;
        for i in 0..n {
            acc += counts[i as usize];
            if !got0 && acc > t0 {
                v0 = sorted[i as usize];
                got0 = true;
            }
            if acc > t1 {
                return v0 * 0.5 + sorted[i as usize] * 0.5;
            }
        }
        v0 * 0.5 + sorted[(n - 1) as usize] * 0.5
    }
}

// std/perf/stats.blood
/// Sorts `xs` in ascending order in place. Comparisons involving `NaN` return `Ordering.Equal`
/// (treating `NaN` as equal to non-`NaN`), so callers must pass non-`NaN` values for a total order.
pub fn sort_f64(xs: &mut Vec<f64>) {
    rt::sure(rt::vec_::sort_by(
        xs,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            if a < b {
                Ok(Ordering::Less)
            } else if a > b {
                Ok(Ordering::Greater)
            } else {
                Ok(Ordering::Equal)
            }
        },
    ));
}

// std/perf/stats.blood
/// Whether the sorted ratios split into two clusters separated by more than
/// `max_relative_gap`. Only interior splits with at least three pairs on each side are examined,
/// so a distant tail outlier (which cannot form a population) can never hide a real interior gap.
pub(crate) fn bimodal_gap(sorted: &[f64], med: f64, max_relative_gap: f64) -> bool {
    let n: u64 = sorted.len() as u64;
    if n < 6 || !(med > 0.0) {
        return false;
    }
    // A split after index `i` has `i + 1` items on the left and `n - i - 1` on the right;
    // both must reach 3, so `i` runs from 2 through n - 4 inclusive.
    // A split after index `i` has `i + 1` items on the left and `n - i - 1` on the right;
    // both must reach 3, so `i` runs from 2 through n - 4 inclusive.
    let mut best: f64 = 0.0;
    for i in 2u64..(n - 3) {
        let gap: f64 = (sorted[(i + 1) as usize] - sorted[i as usize]) / med;
        if gap > best {
            best = gap;
        }
    }
    best > max_relative_gap
}

// std/perf/stats.blood
/// Deterministic percentile-bootstrap confidence interval for the median paired ratio. The
/// interval always contains the observed median, and a zero-variance measurement answers that
/// exact value in both bounds.
pub(crate) fn bootstrap_median_ci(sorted: &[f64], cfg: VerdictConfig) -> (f64, f64) {
    let n: u64 = sorted.len() as u64;
    if n == 0 {
        return (1.0, 1.0);
    }
    let med: f64 = rt::perf::stats::median_sorted(sorted);
    if n == 1 {
        return (med, med);
    }
    let iters: u64 = rt::perf::stats::bootstrap_iterations(cfg);
    let conf: f64 = rt::perf::stats::confidence_permille_of(cfg) as f64;
    // Symmetric tail in probability space: an odd permille is never truncated by integer
    // division, no `iters * permille` product can overflow, and `p_hi` is exactly `1 - p_lo`.
    // Symmetric tail in probability space: an odd permille is never truncated by integer
    // division, no `iters * permille` product can overflow, and `p_hi` is exactly `1 - p_lo`.
    let tail: f64 = (1000.0 - conf) / 2000.0;
    let mut boot: Vec<f64> = Vec::with_capacity(iters as usize);
    let mut counts: Vec<u64> = vec![0; n as usize];
    let mut rng: Rng = rt::rand::seeded(rt::perf::stats::BOOTSTRAP_SEED);
    for _ in 0..iters {
        boot.push(rt::perf::stats::resample_median(
            sorted,
            &mut counts,
            &mut rng,
        ));
    }
    rt::perf::stats::sort_f64(&mut boot);
    let raw_lo: f64 = rt::perf::stats::quantile_sorted(&boot, tail);
    let raw_hi: f64 = rt::perf::stats::quantile_sorted(&boot, 1.0 - tail);
    (
        if raw_lo < med { raw_lo } else { med },
        if raw_hi > med { raw_hi } else { med },
    )
}

// std/perf/stats.blood
/// Classify a measured median and interval. Kept apart from [[analyze]] so the boundary rules
/// (strict sides at `1.0`, reciprocal slower ceiling) are testable with synthetic intervals.
pub(crate) fn classify(med: f64, ci_lo: f64, ci_hi: f64, cfg: VerdictConfig) -> PerfVerdict {
    let effect: f64 = cfg.min_effect_permille as f64 / 1000.0;
    let faster_floor: f64 = 1.0 + effect;
    // A crown needs the interval strictly on one side of 1.0 and wholly outside the effect band,
    // so an effect-free tie (or an interval that merely touches 1.0) is never a win.
    // A crown needs the interval strictly on one side of 1.0 and wholly outside the effect band,
    // so an effect-free tie (or an interval that merely touches 1.0) is never a win.
    if ci_lo > 1.0 && ci_lo >= faster_floor {
        return PerfVerdict::Faster {
            ratio: med,
            ci_lo,
            ci_hi,
        };
    }
    // The loss ceiling is the exact reciprocal of the win floor, so a 2% win and a 2% loss
    // mirror each other when candidate and baseline swap.
    // The loss ceiling is the exact reciprocal of the win floor, so a 2% win and a 2% loss
    // mirror each other when candidate and baseline swap.
    let slower_ceiling: f64 = 1.0 / faster_floor;
    if ci_hi < 1.0 && ci_hi <= slower_ceiling {
        return PerfVerdict::Slower {
            ratio: med,
            ci_lo,
            ci_hi,
        };
    }
    if ci_lo == ci_hi || ci_hi < 1.0 || ci_lo > 1.0 {
        return rt::perf::stats::inconclusive(
            med,
            ci_lo,
            ci_hi,
            InconclusiveReason::BelowThreshold,
        );
    }
    rt::perf::stats::inconclusive(med, ci_lo, ci_hi, InconclusiveReason::OverlappingCi)
}

// std/perf/stats.blood
/// Crown a noisy or bimodal measurement only when its whole CI strictly clears `1.0` past
/// [[decisive_noisy_margin]] (with the same reciprocal loss ceiling as [[classify]]) and median
/// and mean agree on direction; otherwise return `Inconclusive` carrying `reason`.
pub(crate) fn classify_dispersed(
    ratios: &[f64],
    med: f64,
    ci_lo: f64,
    ci_hi: f64,
    cfg: VerdictConfig,
    reason: InconclusiveReason,
) -> PerfVerdict {
    let faster_floor: f64 = 1.0 + rt::perf::stats::decisive_noisy_margin(cfg);
    if med > 1.0 && ci_lo > faster_floor && rt::perf::stats::mean_agrees(ratios, true) {
        return PerfVerdict::Faster {
            ratio: med,
            ci_lo,
            ci_hi,
        };
    }
    let slower_ceiling: f64 = 1.0 / faster_floor;
    if med < 1.0 && ci_hi < slower_ceiling && rt::perf::stats::mean_agrees(ratios, false) {
        return PerfVerdict::Slower {
            ratio: med,
            ci_lo,
            ci_hi,
        };
    }
    rt::perf::stats::inconclusive(med, ci_lo, ci_hi, reason)
}

// std/perf/stats.blood
/// Paired ratios with zero durations removed, plus whether any pair was unusable.
pub(crate) fn collect_ratios(samples: &[Sample]) -> (Vec<f64>, bool) {
    let mut ratios: Vec<f64> = Vec::with_capacity(samples.len());
    let mut invalid: bool = false;
    for &s in samples.iter() {
        if s.candidate_ns == 0 || s.baseline_ns == 0 {
            invalid = true;
        } else {
            ratios.push(rt::perf::stats::pair_ratio(s));
        }
    }
    (ratios, invalid)
}

// std/perf/stats.blood
pub(crate) fn inconclusive(
    ratio: f64,
    ci_lo: f64,
    ci_hi: f64,
    reason: InconclusiveReason,
) -> PerfVerdict {
    PerfVerdict::Inconclusive {
        ratio,
        ci_lo,
        ci_hi,
        reason,
    }
}

// std/perf/stats.blood
/// `IQR / median`: how wide the middle half of the paired ratios is.
pub fn relative_iqr(sorted: &[f64], med: f64) -> f64 {
    if sorted.is_empty() || !(med > 0.0) {
        return 0.0;
    }
    let q1: f64 = rt::perf::stats::quantile_sorted(sorted, 0.25);
    let q3: f64 = rt::perf::stats::quantile_sorted(sorted, 0.75);
    (q3 - q1) / med
}

// std/perf/stats.blood
/// `MAD / median`: robust dispersion that one slow pair cannot inflate.
pub fn relative_mad(sorted: &[f64], med: f64) -> f64 {
    let n: u64 = sorted.len() as u64;
    if n == 0 || !(med > 0.0) {
        return 0.0;
    }
    let mut devs: Vec<f64> = Vec::with_capacity(n as usize);
    for &x in sorted.iter() {
        devs.push((x - med).abs());
    }
    rt::perf::stats::sort_f64(&mut devs);
    rt::perf::stats::median_sorted(&devs) / med
}

// std/perf/stats.blood
/// Most slots (`num_cmds * rounds`) [[build_abba_schedule]] allocates for one schedule
/// (1,000,000 `AbbaSlot` values is 16 MB); larger products return an empty vector.
pub const MAX_SCHEDULE_SLOTS: u64 = 1_000_000;

// std/perf/stats.blood
/// SplitMix64 seed for the percentile bootstrap. Fixed so the same samples answer the same
/// interval on every run, in the interpreter and natively.
pub const BOOTSTRAP_SEED: u64 = 0xb100_d000_5eed_7777;

// std/perf/stats.blood
/// Resamples one interval draws: `0` names the `VerdictConfig.default` count instead of one
/// degenerate draw, and a count past [[MAX_BOOTSTRAP_RESAMPLES]] clamps to it.
pub(crate) fn bootstrap_iterations(cfg: VerdictConfig) -> u64 {
    let named: u64 = if cfg.bootstrap_resamples == 0 {
        rt::VerdictConfig::default().bootstrap_resamples
    } else {
        cfg.bootstrap_resamples
    };
    if named > rt::perf::stats::MAX_BOOTSTRAP_RESAMPLES {
        rt::perf::stats::MAX_BOOTSTRAP_RESAMPLES
    } else {
        named
    }
}

// std/perf/stats.blood
/// Two-sided confidence in thousandths: `0` names the `VerdictConfig.default` value and anything
/// past [[MAX_CONFIDENCE_PERMILLE]] clamps to it, so both tails keep at least one thousandth.
pub(crate) fn confidence_permille_of(cfg: VerdictConfig) -> u32 {
    let named: u32 = if cfg.confidence_permille == 0 {
        rt::VerdictConfig::default().confidence_permille
    } else {
        cfg.confidence_permille
    };
    if named > rt::perf::stats::MAX_CONFIDENCE_PERMILLE {
        rt::perf::stats::MAX_CONFIDENCE_PERMILLE
    } else {
        named
    }
}

// std/perf/stats.blood
/// Minimum relative margin a noisy or bimodal measurement's CI must clear past `1.0`: at least
/// [[MIN_DECISIVE_NOISY_MARGIN]], the configured practical effect, and both noise gates.
pub(crate) fn decisive_noisy_margin(cfg: VerdictConfig) -> f64 {
    let mut margin: f64 = rt::perf::stats::MIN_DECISIVE_NOISY_MARGIN;
    let effect: f64 = cfg.min_effect_permille as f64 / 1000.0;
    if effect > margin {
        margin = effect;
    }
    if cfg.max_relative_iqr > margin {
        margin = cfg.max_relative_iqr;
    }
    if cfg.max_relative_mad > margin {
        margin = cfg.max_relative_mad;
    }
    margin
}

// std/perf/stats.blood
/// Whether the arithmetic mean of paired ratios agrees with `faster` in both orientations (`r`
/// and `1 / r`), keeping candidate/baseline swaps symmetric. By AM-HM, `mean(1 / r) < 1.0`
/// implies both `mean(r) > 1.0` and `gmean(r) > 1.0` (and dually for `mean(r) < 1.0`).
pub(crate) fn mean_agrees(ratios: &[f64], faster: bool) -> bool {
    let mut sum: f64 = 0.0;
    for &r in ratios.iter() {
        sum += if faster { 1.0 / r } else { r };
    }
    sum < ratios.len() as u64 as f64
}

// std/perf/stats.blood
/// The ratio's single definition: baseline over candidate, so `> 1.0` means the candidate won.
pub(crate) fn pair_ratio(s: Sample) -> f64 {
    s.baseline_ns as f64 / s.candidate_ns as f64
}

// std/perf/stats.blood
/// Most resamples one bootstrap interval draws: a config asking for more is clamped, so a bogus
/// count cannot allocate and sort without bound (100,000 resamples is 800 KB of `f64`).
pub const MAX_BOOTSTRAP_RESAMPLES: u64 = 100_000;

// std/perf/stats.blood
/// The highest two-sided confidence an interval may name, in thousandths: `1000` would leave both
/// tails empty, so the top permille is `999`.
pub const MAX_CONFIDENCE_PERMILLE: u32 = 999;

// std/perf/stats.blood
/// Minimum relative margin a noisy or bimodal measurement's confidence interval must clear past
/// `1.0` before crowning instead of reporting `InconclusiveReason.Noisy` or
/// `InconclusiveReason.Bimodal` (matches default `max_relative_iqr`).
pub const MIN_DECISIVE_NOISY_MARGIN: f64 = 0.10;

// std/perf/stats_tests.blood
#[cfg(test)]
/// `n` pairs whose ratio cycles through `base_lo, base_lo + step, ...` against a fixed candidate.
#[cfg(test)]
pub(crate) fn jittered_pair(
    n: u64,
    candidate: u64,
    base_lo: u64,
    step: u64,
    values: u64,
) -> Vec<Sample> {
    let mut out: Vec<Sample> = Vec::with_capacity(n as usize);
    for i in 0..n {
        out.push(Sample {
            candidate_ns: candidate,
            baseline_ns: base_lo + (i % values) * step,
        });
    }
    out
}

// std/perf/stats_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

// std/perf/stats_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_abba_schedule_overflow_zero_alloc() {
    let _budget = AllocBudget::new(0);
    assert_eq!(
        rt::perf::stats::build_abba_schedule(1, u64::MAX).len() as u64,
        0
    );
    assert_eq!(
        rt::perf::stats::build_abba_schedule(u64::MAX, 1).len() as u64,
        0
    );
    assert_eq!(
        rt::perf::stats::build_abba_schedule(1, rt::perf::stats::MAX_SCHEDULE_SLOTS + 1).len()
            as u64,
        0
    );
    assert_eq!(
        rt::perf::stats::build_abba_schedule(rt::perf::stats::MAX_SCHEDULE_SLOTS + 1, 1).len()
            as u64,
        0
    );
    assert_eq!(
        rt::perf::stats::build_abba_schedule(1_000, 1_001).len() as u64,
        0
    );
    assert_eq!(
        rt::perf::stats::build_abba_schedule(1_001, 1_000).len() as u64,
        0
    );
}
