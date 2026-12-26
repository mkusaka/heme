//! The tests of Blood's `std/perf/stats_tests.blood` that use the default policy, the only one
//! `bbench` has. Pairs are `(candidate, baseline)` in ns, so a ratio above 1.0 is a speedup.
use crate::judge::{Reason, Verdict, analyze, bimodal, classify_dispersed, median, quantile};

type Pairs = Vec<(u64, u64)>;

fn judge(p: &Pairs) -> Verdict {
    analyze(p.iter().copied())
}
fn faster(v: Verdict) -> bool {
    matches!(v, Verdict::Faster { .. })
}
fn slower(v: Verdict) -> bool {
    matches!(v, Verdict::Slower { .. })
}
fn reason(v: Verdict) -> Option<Reason> {
    match v {
        Verdict::Inconclusive { reason, .. } => Some(reason),
        _ => None,
    }
}
fn ci(v: Verdict) -> (f64, f64) {
    let (_, lo, hi) = v.parts();
    (lo, hi)
}
fn ratio(v: Verdict) -> f64 {
    v.parts().0
}
fn swap(p: &Pairs) -> Pairs {
    p.iter().map(|(c, b)| (*b, *c)).collect()
}
/// Baselines against a candidate of 1000 ns.
fn against(bases: &[u64]) -> Pairs {
    bases.iter().map(|b| (1000, *b)).collect()
}
/// `n` baselines that cycle through `values` steps from `lo`.
fn jittered(n: u64, lo: u64, step: u64, values: u64) -> Pairs {
    (0..n).map(|i| (1000, lo + (i % values) * step)).collect()
}
fn clusters(n: usize, a: u64, b: u64) -> Pairs {
    against(&[vec![a; n], vec![b; n]].concat())
}
fn ratios(p: &Pairs) -> Vec<f64> {
    let mut r: Vec<f64> = p.iter().map(|(c, b)| *b as f64 / *c as f64).collect();
    r.sort_by(f64::total_cmp);
    r
}
fn is_bimodal(p: &Pairs) -> bool {
    let r = ratios(p);
    bimodal(&r, median(&r))
}

#[test]
fn a_clear_paired_win_is_faster_and_its_whole_ci_clears_the_2_percent_effect_band() {
    let v = judge(&jittered(16, 1180, 10, 5));
    let (lo, hi) = ci(v);
    assert!(faster(v) && lo > 1.02 && hi >= lo);
    assert!(ratio(v) > 1.15 && ratio(v) < 1.25);
}

#[test]
fn a_clear_paired_regression_is_slower_and_its_whole_ci_stays_under_the_band() {
    let v = judge(&jittered(16, 780, 10, 5));
    assert!(slower(v) && ci(v).1 < 0.98);
    assert!(ratio(v) < 0.85 && ratio(v) > 0.75);
}

#[test]
fn an_interval_that_contains_1_is_inconclusive_never_a_crown() {
    let v = judge(&against(&[950, 950, 990, 990, 1010, 1010, 1050, 1050]));
    assert_eq!(reason(v), Some(Reason::OverlappingCi));
    assert!(ci(v).0 < 1.0 && ci(v).1 > 1.0);
}

#[test]
fn two_separated_populations_are_inconclusive_as_bimodal_not_averaged_into_a_winner() {
    let p = against(&[800, 1300].repeat(8));
    assert!(is_bimodal(&p));
    assert_eq!(reason(judge(&p)), Some(Reason::Bimodal));
}

#[test]
fn an_evenly_smeared_distribution_is_inconclusive_as_noisy_never_crowned() {
    assert_eq!(reason(judge(&jittered(9, 800, 50, 9))), Some(Reason::Noisy));
}

#[test]
fn zero_variance_and_exact_equality_answer_below_threshold_with_a_point_interval() {
    let v = judge(&against(&[1000; 16]));
    assert_eq!(reason(v), Some(Reason::BelowThreshold));
    assert_eq!(ci(v), (1.0, 1.0));
}

#[test]
fn zero_variance_at_a_real_effect_is_still_crowned_from_its_degenerate_interval() {
    let v = judge(&against(&[1200; 16]));
    assert!(faster(v));
    assert_eq!(v.parts(), (1.2, 1.2, 1.2));
    let v = judge(&vec![(1250, 1000); 16]);
    assert!(slower(v) && ratio(v) == 0.8);
}

#[test]
fn a_1_percent_win_is_below_threshold_by_default() {
    let v = judge(&against(&[1010; 16]));
    assert_eq!(reason(v), Some(Reason::BelowThreshold));
}

#[test]
fn too_few_pairs_ask_for_more_data_and_a_zero_duration_fails_closed() {
    let v = judge(&jittered(3, 1200, 1, 3));
    assert_eq!(reason(v), Some(Reason::InsufficientSamples));
    let mut p = against(&[1200; 16]);
    p.push((0, 1000));
    assert_eq!(reason(judge(&p)), Some(Reason::InvalidSamples));
}

#[test]
fn the_bootstrap_is_replayable() {
    let p = jittered(16, 1180, 10, 5);
    assert_eq!(judge(&p), judge(&p));
}

#[test]
fn a_tail_outlier_cannot_hide_the_interior_split_between_two_populations() {
    let split = |a, b, tail| against(&[&[a; 3][..], &[b; 12], &[tail]].concat());
    // The tail gap is larger than the real split, and the interval is not decisive.
    let p = split(950, 1080, 1250);
    assert!(is_bimodal(&p));
    assert_eq!(reason(judge(&p)), Some(Reason::Bimodal));
    let p = split(1050, 1180, 1350);
    assert!(is_bimodal(&p) && faster(judge(&p)));
}

#[test]
fn an_empty_run_asks_for_more_data_instead_of_calling_every_sample_invalid() {
    assert_eq!(reason(judge(&vec![])), Some(Reason::InsufficientSamples));
}

#[test]
fn a_noisy_measurement_whose_ci_decisively_clears_1_is_slower_or_faster_not_noisy() {
    // About 20 times slower, with an IQR of 35% and a MAD of 18%.
    let slow: Pairs = (0..20).map(|i| (100_000, 3200 + i * 180)).collect();
    let r = ratios(&slow);
    let med = median(&r);
    let mut dev: Vec<f64> = r.iter().map(|x| (x - med).abs()).collect();
    dev.sort_by(f64::total_cmp);
    assert!((quantile(&r, 0.75) - quantile(&r, 0.25)) / med > 0.10);
    assert!(median(&dev) / med > 0.08);
    let v = judge(&slow);
    assert!(slower(v) && ci(v).0 > 0.03 && ci(v).1 < 0.07);
    let v = judge(&swap(&slow));
    assert!(faster(v) && ci(v).0 > 15.0);
    let v = judge(&jittered(12, 18_000, 1000, 12));
    assert!(faster(v) && ratio(v) > 20.0);
}

#[test]
fn a_noisy_measurement_whose_ci_stays_within_the_noisy_margin_of_1_stays_noisy() {
    let v = judge(&jittered(20, 940, 15, 20));
    assert_eq!(reason(v), Some(Reason::Noisy));
    assert!(ci(v).0 > 1.0 && ci(v).0 <= 1.10);
    let v = judge(&jittered(21, 800, 12, 21));
    assert_eq!(reason(v), Some(Reason::Noisy));
    assert!(ci(v).1 < 1.0 && ci(v).1 >= 1.0 / 1.10);
    // The margin itself is not enough.
    for r in [Reason::Noisy, Reason::Bimodal] {
        let v = classify_dispersed(&[1.10, 1.15, 1.20], 1.15, 1.10, 1.20, r);
        assert_eq!(reason(v), Some(r));
        let v = classify_dispersed(&[0.80, 0.85, 0.90], 0.85, 0.80, 1.0 / 1.10, r);
        assert_eq!(reason(v), Some(r));
    }
}

const SLOW: [u64; 11] = [700, 720, 740, 760, 780, 800, 820, 840, 860, 880, 900];

#[test]
fn a_noisy_measurement_where_median_and_mean_disagree_stays_noisy_in_both_orientations() {
    // Two huge outliers, too few for a second population, pull the mean above 1.5.
    let p = against(&[&SLOW[..], &[5000, 6000]].concat());
    let v = judge(&p);
    assert_eq!(reason(v), Some(Reason::Noisy));
    assert!(ci(v).1 < 1.0 / 1.10);
    let v = judge(&swap(&p));
    assert_eq!(reason(v), Some(Reason::Noisy));
    assert!(ci(v).0 > 1.10);
}

#[test]
fn a_bimodal_measurement_whose_ci_decisively_clears_1_is_crowned_and_flagged_bimodal() {
    let p = clusters(6, 1400, 2200);
    let v = judge(&p);
    assert!(is_bimodal(&p) && faster(v) && ci(v).0 > 1.10);
    let p = clusters(5, 14_100, 20_500);
    let v = judge(&p);
    assert!(is_bimodal(&p) && faster(v) && ci(v).0 > 14.0);
    let p = clusters(5, 232, 267);
    let v = judge(&p);
    assert!(is_bimodal(&p) && slower(v) && ci(v).1 < 0.27);
}

#[test]
fn a_bimodal_measurement_spanning_1_or_inside_the_noisy_margin_stays_bimodal() {
    let check = |a, b| {
        let p = clusters(6, a, b);
        let v = judge(&p);
        assert!(is_bimodal(&p));
        assert_eq!(reason(v), Some(Reason::Bimodal));
        ci(v)
    };
    let (lo, hi) = check(850, 1200);
    assert!(lo < 1.0 && hi > 1.0);
    let (lo, _) = check(1050, 1300);
    assert!(lo > 1.0 && lo <= 1.10);
    let (_, hi) = check(770, 950);
    assert!((1.0 / 1.10..1.0).contains(&hi));
}

#[test]
fn a_bimodal_measurement_where_median_and_mean_disagree_stays_bimodal_in_both_orientations() {
    let p = against(&[&SLOW[..], &[3000, 3100, 3200]].concat());
    let v = judge(&p);
    assert!(is_bimodal(&p) && ci(v).1 < 1.0 / 1.10);
    assert_eq!(reason(v), Some(Reason::Bimodal));
    let p = swap(&p);
    let v = judge(&p);
    assert!(is_bimodal(&p) && ci(v).0 > 1.10);
    assert_eq!(reason(v), Some(Reason::Bimodal));
}
