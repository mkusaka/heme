//! Descriptive statistics of one command's samples. Verdicts live in `judge` and `welch`.
use crate::fmt::fixed;
use crate::judge::analyze;
use crate::types::{HwStats, ResourceStats, Sample, TimeStats};

pub fn midpoint(a: u64, b: u64) -> u64 {
    (a & b) + ((a ^ b) >> 1)
}

/// Median as `(floor, half)`, exact over the whole `u64` range.
fn median_parts(sorted: &[u64]) -> (u64, bool) {
    match sorted.len() {
        0 => (0, false),
        n if n % 2 == 1 => (sorted[n / 2], false),
        n => {
            let (a, b) = (sorted[n / 2 - 1], sorted[n / 2]);
            (midpoint(a, b), (a ^ b) & 1 == 1)
        }
    }
}

fn to_f64(p: (u64, bool)) -> f64 {
    p.0 as f64 + if p.1 { 0.5 } else { 0.0 }
}

fn median_floor(mut v: Vec<u64>) -> u64 {
    v.sort_unstable();
    median_parts(&v).0
}

fn quantile(sorted: &[u64], p: f64) -> f64 {
    let v: Vec<f64> = sorted.iter().map(|x| *x as f64).collect();
    crate::judge::quantile(&v, p)
}

/// `None` unless every sample measured the counter, so a missing one never reads as zero.
fn median_counter(samples: &[Sample], f: impl Fn(&Sample) -> Option<u64>) -> Option<u64> {
    samples
        .iter()
        .map(f)
        .collect::<Option<Vec<u64>>>()
        .map(median_floor)
}

/// Bootstrap interval of the median: pairing every sample with 1 ns makes ratios of the values.
fn median_ci(sorted: &[u64]) -> (f64, f64) {
    let med = to_f64(median_parts(sorted));
    if sorted.len() < 2 || sorted[0] == 0 {
        return (med, med);
    }
    let (_, lo, hi) = analyze(sorted.iter().map(|w| (1, *w))).parts();
    (lo, hi)
}

pub fn summarize_hw(samples: &[Sample]) -> Option<HwStats> {
    let med = |f: fn(&crate::types::HwSample) -> Option<u64>| {
        let v: Vec<u64> = samples
            .iter()
            .filter_map(|s| s.hw.as_ref().and_then(f))
            .collect();
        (!v.is_empty()).then(|| median_floor(v))
    };
    let (ins, cyc, br) = (
        med(|h| h.instructions),
        med(|h| h.cycles),
        med(|h| h.branch_misses),
    );
    if ins.is_none() && cyc.is_none() && br.is_none() {
        return None;
    }
    let ipc = match (ins, cyc) {
        (Some(i), Some(c)) if c > 0 => Some(i as f64 / c as f64),
        _ => None,
    };
    Some(HwStats {
        instructions_median: ins,
        cycles_median: cyc,
        branch_misses_median: br,
        ipc,
        instructions_ratio: None,
    })
}

pub fn summarize(samples: &[Sample], warmup: u64) -> (TimeStats, ResourceStats, Vec<String>) {
    let n = samples.len();
    let mut warnings = vec![];
    if n == 0 {
        let r = ResourceStats {
            rss_method: "none".into(),
            ..Default::default()
        };
        return (TimeStats::default(), r, warnings);
    }
    let mut walls: Vec<u64> = samples.iter().map(|s| s.wall_ns).collect();
    // Summed in run order: floating-point addition is order sensitive.
    let mut sum = 0.0;
    for w in &walls {
        sum += *w as f64;
    }
    walls.sort_unstable();
    let (floor, half) = median_parts(&walls);
    let median = to_f64((floor, half));
    // Deviations stay integral: with a half-unit median each one is `d + 0.5`.
    let mut devs: Vec<u64> = walls
        .iter()
        .map(|w| {
            if *w > floor {
                w - floor - u64::from(half)
            } else {
                floor - w
            }
        })
        .collect();
    devs.sort_unstable();
    let mad = to_f64(median_parts(&devs)) + if half { 0.5 } else { 0.0 };
    let (ci_lo, ci_hi) = median_ci(&walls);
    let mean = sum / n as f64;
    let stddev = if n >= 2 {
        let mut sq = 0.0;
        for w in &walls {
            sq += (*w as f64 - mean) * (*w as f64 - mean);
        }
        (sq / (n - 1) as f64).sqrt()
    } else {
        0.0
    };
    let (q1, q3) = (quantile(&walls, 0.25), quantile(&walls, 0.75));
    let iqr = if q3 > q1 { q3 - q1 } else { 0.0 };
    let cv = if mean > 0.0 {
        stddev / mean * 100.0
    } else {
        0.0
    };
    let (lo_fence, hi_fence) = if iqr > 0.0 {
        (q1 - 1.5 * iqr, q3 + 1.5 * iqr)
    } else if mad > 0.0 {
        let band = 3.5 * 1.4826 * mad;
        (median - band, median + band)
    } else {
        (median * 0.95, median * 1.05)
    };
    let (mut low, mut high, mut extreme) = (0, 0, 0);
    if n >= 4 && median > 0.0 {
        for w in walls.iter().map(|w| *w as f64) {
            low += u64::from(w < lo_fence);
            high += u64::from(w > hi_fence);
            extreme += u64::from(iqr > 0.0 && w > q3 + 3.0 * iqr);
        }
    }
    if low + high > 0 {
        warnings.push(format!(
            "detected {} statistical outlier(s) ({high} slow, {low} fast) across {n} runs",
            low + high
        ));
    }
    if extreme > 0 {
        warnings.push(format!(
            "NOISY: {extreme} run(s) beyond Q3 + 3×IQR ({}% CV); results may not be reproducible",
            fixed(cv, 1)
        ));
    } else if n >= 3 && cv > 10.0 {
        warnings.push(format!(
            "NOISY: coefficient of variation is {}% (> 10%); rerun on a quieter host or add --runs",
            fixed(cv, 1)
        ));
    }
    if warmup == 0 && n >= 3 && samples[0].wall_ns as f64 > median * 1.5 {
        warnings.push("first run was >1.5x slower than median with --warmup 0 (cold cache likely; consider --warmup 3)".into());
    }
    if median > 0.0 && median < 5_000_000.0 {
        warnings.push(
            "median runtime is under 5 ms; process spawn/wait4 overhead contributes to wall time"
                .into(),
        );
    }

    let mut rss: Vec<u64> = samples.iter().map(|s| s.peak_rss_bytes).collect();
    rss.sort_unstable();
    let nonzero = rss.iter().filter(|b| **b > 0).count() as u64;
    // Zero means "not measured": half of the samples missing leaves no honest median.
    let rss_med = if rss[(n - 1) / 2] == 0 {
        0
    } else {
        median_parts(&rss).0
    };
    let time = TimeStats {
        runs: n as u64,
        median_s: median / 1e9,
        mad_s: mad / 1e9,
        ci95_low_s: ci_lo / 1e9,
        ci95_high_s: ci_hi / 1e9,
        mean_s: mean / 1e9,
        stddev_s: stddev / 1e9,
        min_s: walls[0] as f64 / 1e9,
        max_s: walls[n - 1] as f64 / 1e9,
        iqr_s: iqr / 1e9,
        p25_s: q1 / 1e9,
        p75_s: q3 / 1e9,
        p95_s: quantile(&walls, 0.95) / 1e9,
        cv_pct: cv,
        outliers_low: low,
        outliers_high: high,
    };
    let ms = |f: fn(&Sample) -> u64| median_floor(samples.iter().map(f).collect()) as f64 / 1e6;
    let res = ResourceStats {
        peak_rss_median_bytes: rss_med,
        peak_rss_kib: rss_med as f64 / 1024.0,
        peak_rss_mib: rss_med as f64 / 1_048_576.0,
        peak_rss_min_bytes: rss[0],
        peak_rss_max_bytes: rss[n - 1],
        max_rss_kb: rss[n - 1] as f64 / 1024.0,
        user_median_ms: ms(|s| s.user_ns),
        sys_median_ms: ms(|s| s.sys_ns),
        minor_faults_median: median_counter(samples, |s| s.minor_faults),
        major_faults_median: median_counter(samples, |s| s.major_faults),
        voluntary_csw_median: median_counter(samples, |s| s.voluntary_csw),
        involuntary_csw_median: median_counter(samples, |s| s.involuntary_csw),
        page_faults_median: median_counter(samples, |s| s.page_faults),
        peak_rss_floor_bytes: None,
        rss_probe_samples: nonzero,
        rss_method: if nonzero > 0 { "wait4" } else { "none" }.into(),
    };
    (time, res, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(ns: &[u64]) -> Vec<Sample> {
        ns.iter()
            .map(|w| Sample {
                wall_ns: *w,
                peak_rss_bytes: 1024,
                minor_faults: Some(3),
                ..Default::default()
            })
            .collect()
    }
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-12 * b.abs().max(1.0), "{a} != {b}");
    }

    #[test]
    fn odd_series_matches_hand_computed_statistics() {
        let (t, ..) = summarize(
            &series(&[19_000_000, 10_000_000, 15_000_000, 12_000_000, 14_000_000]),
            3,
        );
        close(t.median_s, 0.014);
        close(t.mad_s, 0.002);
        close(t.mean_s, 0.014);
        close(t.stddev_s, 11.5e-6f64.sqrt());
        assert!(t.ci95_low_s <= t.median_s && t.median_s <= t.ci95_high_s);
    }

    #[test]
    fn half_unit_median_and_mad_are_exact() {
        let (t, ..) = summarize(&series(&[21, 10, 14, 13]), 3);
        assert_eq!(t.median_s, 13.5e-9);
        assert_eq!(t.mad_s, 2.0e-9);
    }

    #[test]
    fn textbook_quantiles_and_outliers() {
        let s: Vec<u64> = [2, 4, 4, 4, 5, 5, 7, 9].map(|x| x * 1_000_000_000).into();
        let (t, _, w) = summarize(&series(&s), 3);
        close(t.median_s, 4.5);
        close(t.stddev_s, (32.0f64 / 7.0).sqrt());
        close(t.iqr_s, 1.5);
        close(t.p95_s, 8.3);
        close(t.cv_pct, 42.761_798_705_987_89);
        assert_eq!((t.outliers_low, t.outliers_high, w.len()), (0, 1, 2));
        assert!(w[0].contains("outlier") && w[1].contains("coefficient of variation"));
    }

    #[test]
    fn cold_first_run_and_spawn_floor_are_reported() {
        let mut s = vec![500_000_000];
        s.extend([20_000_000; 7]);
        let (_, _, cold) = summarize(&series(&s), 0);
        assert_eq!(cold.len(), 3);
        assert!(cold[2].contains("--warmup 0"));
        assert_eq!(summarize(&series(&s), 3).2.len(), 2);
        assert!(summarize(&series(&[900_000; 3]), 3).2[0].contains("under 5 ms"));
    }

    #[test]
    fn extreme_values_do_not_overflow() {
        let (t, ..) = summarize(&series(&[u64::MAX, u64::MAX - 1]), 3);
        assert!(t.median_s > 1.8e10 && t.mad_s >= 0.0);
    }

    #[test]
    fn missing_measurements_never_read_as_zero() {
        let mut s = series(&[10, 11, 12]);
        assert_eq!(summarize(&s, 3).1.minor_faults_median, Some(3));
        s[1].minor_faults = None;
        s[0].peak_rss_bytes = 0;
        s[1].peak_rss_bytes = 0;
        let r = summarize(&s, 3).1;
        assert_eq!((r.minor_faults_median, r.peak_rss_median_bytes), (None, 0));
        assert_eq!(r.rss_probe_samples, 1);
    }
}
