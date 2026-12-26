//! Paired judge shared with `blood profile` upstream (`std.perf.stats`): baseline/candidate ratios,
//! a seeded percentile bootstrap, dispersion and bimodality gates, and a minimum practical effect.
use crate::rng::Rng;
use serde::Serialize;

const SEED: u64 = 0xb100_d000_5eed_7777;
pub const RESAMPLES: usize = 2000;
const MIN_EFFECT: f64 = 20.0 / 1000.0;
const MIN_PAIRS: usize = 6;
const MAX_IQR: f64 = 0.10;
const MAX_MAD: f64 = 0.08;
const MAX_GAP: f64 = 0.10;
/// How far a noisy measurement's interval must clear 1.0 before it is crowned anyway.
const NOISY_MARGIN: f64 = 0.10;

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub enum Reason {
    InsufficientSamples,
    InvalidSamples,
    OverlappingCi,
    BelowThreshold,
    Noisy,
    Bimodal,
}

/// `ratio` is `median(baseline / candidate)`, so above 1.0 the candidate is faster.
#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub enum Verdict {
    Faster {
        ratio: f64,
        ci_lo: f64,
        ci_hi: f64,
    },
    Slower {
        ratio: f64,
        ci_lo: f64,
        ci_hi: f64,
    },
    Inconclusive {
        ratio: f64,
        ci_lo: f64,
        ci_hi: f64,
        reason: Reason,
    },
}

impl Verdict {
    pub fn parts(self) -> (f64, f64, f64) {
        match self {
            Verdict::Faster {
                ratio,
                ci_lo,
                ci_hi,
            }
            | Verdict::Slower {
                ratio,
                ci_lo,
                ci_hi,
            }
            | Verdict::Inconclusive {
                ratio,
                ci_lo,
                ci_hi,
                ..
            } => (ratio, ci_lo, ci_hi),
        }
    }
}

/// Median of a sorted slice; 1.0 is the neutral ratio for an empty one.
pub fn median(xs: &[f64]) -> f64 {
    match xs.len() {
        0 => 1.0,
        n if n % 2 == 1 => xs[n / 2],
        n => xs[n / 2 - 1] * 0.5 + xs[n / 2] * 0.5,
    }
}

/// Linear-interpolated quantile (R type 7) of a non-empty sorted slice.
pub fn quantile(xs: &[f64], p: f64) -> f64 {
    let pos = p * (xs.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(xs.len() - 1);
    let frac = pos - lo as f64;
    xs[lo] * (1.0 - frac) + xs[hi] * frac
}

/// Median of one bootstrap resample, found by a rank scan over draw counts instead of a sort.
pub fn resample_median(sorted: &[f64], counts: &mut [u64], rng: &mut Rng) -> f64 {
    let n = sorted.len();
    counts.fill(0);
    for _ in 0..n {
        counts[rng.below(n as u64) as usize] += 1;
    }
    let rank = |target: u64| {
        let mut acc = 0;
        let i = counts.iter().position(|c| {
            acc += c;
            acc > target
        });
        sorted[i.unwrap_or(n - 1)]
    };
    let mid = n as u64 / 2;
    if n % 2 == 1 {
        rank(mid)
    } else {
        rank(mid - 1) * 0.5 + rank(mid) * 0.5
    }
}

fn bootstrap_ci(sorted: &[f64]) -> (f64, f64) {
    let med = median(sorted);
    if sorted.len() < 2 {
        return (med, med);
    }
    let mut rng = Rng::seeded(SEED);
    let mut counts = vec![0; sorted.len()];
    let mut boot: Vec<f64> = (0..RESAMPLES)
        .map(|_| resample_median(sorted, &mut counts, &mut rng))
        .collect();
    boot.sort_by(f64::total_cmp);
    let tail = (1000.0 - 950.0) / 2000.0;
    (
        quantile(&boot, tail).min(med),
        quantile(&boot, 1.0 - tail).max(med),
    )
}

pub fn bimodal(sorted: &[f64], med: f64) -> bool {
    let n = sorted.len();
    // Only splits leaving at least three pairs on each side count, so one outlier is no population.
    n >= 6 && med > 0.0 && (2..n - 3).any(|i| (sorted[i + 1] - sorted[i]) / med > MAX_GAP)
}

fn classify(ratio: f64, ci_lo: f64, ci_hi: f64) -> Verdict {
    let floor = 1.0 + MIN_EFFECT;
    if ci_lo > 1.0 && ci_lo >= floor {
        return Verdict::Faster {
            ratio,
            ci_lo,
            ci_hi,
        };
    }
    // Reciprocal of the win floor, so swapping the two sides mirrors the verdict.
    if ci_hi < 1.0 && ci_hi <= 1.0 / floor {
        return Verdict::Slower {
            ratio,
            ci_lo,
            ci_hi,
        };
    }
    let reason = if ci_lo == ci_hi || ci_hi < 1.0 || ci_lo > 1.0 {
        Reason::BelowThreshold
    } else {
        Reason::OverlappingCi
    };
    Verdict::Inconclusive {
        ratio,
        ci_lo,
        ci_hi,
        reason,
    }
}

/// Crowns a dispersed measurement only when the whole interval is decisive and the mean agrees.
pub fn classify_dispersed(
    ratios: &[f64],
    ratio: f64,
    ci_lo: f64,
    ci_hi: f64,
    reason: Reason,
) -> Verdict {
    let floor = 1.0 + NOISY_MARGIN;
    let n = ratios.len() as f64;
    if ratio > 1.0 && ci_lo > floor && ratios.iter().map(|r| 1.0 / r).sum::<f64>() < n {
        return Verdict::Faster {
            ratio,
            ci_lo,
            ci_hi,
        };
    }
    if ratio < 1.0 && ci_hi < 1.0 / floor && ratios.iter().sum::<f64>() < n {
        return Verdict::Slower {
            ratio,
            ci_lo,
            ci_hi,
        };
    }
    Verdict::Inconclusive {
        ratio,
        ci_lo,
        ci_hi,
        reason,
    }
}

/// Judges `(candidate_ns, baseline_ns)` pairs.
pub fn analyze(pairs: impl Iterator<Item = (u64, u64)>) -> Verdict {
    let neutral = |reason| Verdict::Inconclusive {
        ratio: 1.0,
        ci_lo: 1.0,
        ci_hi: 1.0,
        reason,
    };
    let mut ratios = vec![];
    for (cand, base) in pairs {
        if cand == 0 || base == 0 {
            return neutral(Reason::InvalidSamples);
        }
        ratios.push(base as f64 / cand as f64);
    }
    if ratios.is_empty() {
        return neutral(Reason::InsufficientSamples);
    }
    ratios.sort_by(f64::total_cmp);
    let med = median(&ratios);
    let (lo, hi) = bootstrap_ci(&ratios);
    if ratios.len() < MIN_PAIRS {
        return Verdict::Inconclusive {
            ratio: med,
            ci_lo: lo,
            ci_hi: hi,
            reason: Reason::InsufficientSamples,
        };
    }
    if bimodal(&ratios, med) {
        return classify_dispersed(&ratios, med, lo, hi, Reason::Bimodal);
    }
    let iqr = (quantile(&ratios, 0.75) - quantile(&ratios, 0.25)) / med;
    let mut devs: Vec<f64> = ratios.iter().map(|x| (x - med).abs()).collect();
    devs.sort_by(f64::total_cmp);
    if iqr > MAX_IQR || median(&devs) / med > MAX_MAD {
        return classify_dispersed(&ratios, med, lo, hi, Reason::Noisy);
    }
    classify(med, lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn judge(cand: &[u64], base: &[u64]) -> Verdict {
        analyze(cand.iter().copied().zip(base.iter().copied()))
    }
    fn reason(v: Verdict) -> Option<Reason> {
        match v {
            Verdict::Inconclusive { reason, .. } => Some(reason),
            _ => None,
        }
    }

    #[test]
    fn constant_series_is_crowned_with_an_exact_interval() {
        let v = judge(&[50; 8], &[100; 8]);
        assert_eq!(
            v,
            Verdict::Faster {
                ratio: 2.0,
                ci_lo: 2.0,
                ci_hi: 2.0
            }
        );
        let v = judge(&[100; 8], &[50; 8]);
        assert_eq!(
            v,
            Verdict::Slower {
                ratio: 0.5,
                ci_lo: 0.5,
                ci_hi: 0.5
            }
        );
    }

    #[test]
    fn every_gate_names_its_reason() {
        assert_eq!(reason(judge(&[], &[])), Some(Reason::InsufficientSamples));
        assert_eq!(
            reason(judge(&[1; 5], &[2; 5])),
            Some(Reason::InsufficientSamples)
        );
        assert_eq!(reason(judge(&[0], &[2])), Some(Reason::InvalidSamples));
        assert_eq!(
            reason(judge(&[100; 8], &[101; 8])),
            Some(Reason::BelowThreshold)
        );
        let base = [980, 990, 1000, 1010, 1020, 995, 1005, 1000];
        assert_eq!(
            reason(judge(&[1000; 8], &base)),
            Some(Reason::OverlappingCi)
        );
        let split = [800, 801, 802, 803, 1200, 1201, 1202, 1203];
        assert_eq!(reason(judge(&[1000; 8], &split)), Some(Reason::Bimodal));
        let noisy = [700, 790, 870, 950, 1040, 1120, 1210, 1300];
        assert_eq!(reason(judge(&[1000; 8], &noisy)), Some(Reason::Noisy));
    }

    #[test]
    fn dispersed_but_decisive_pairs_are_still_crowned() {
        let base = [2000, 2300, 2600, 2900, 3200, 3500, 3800, 4100];
        assert!(matches!(judge(&[1000; 8], &base), Verdict::Faster { .. }));
    }

    #[test]
    fn interval_always_contains_the_median() {
        let mut rng = Rng::seeded(3);
        for n in 1..40usize {
            let c: Vec<u64> = (0..n).map(|_| 900 + rng.below(300)).collect();
            let b: Vec<u64> = (0..n).map(|_| 900 + rng.below(300)).collect();
            let (r, lo, hi) = judge(&c, &b).parts();
            assert!(lo <= r && r <= hi, "{lo} {r} {hi}");
        }
    }
}
