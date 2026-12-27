//! Translated from `std.tests.perf_stats`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf/stats_tests.blood
#[test]
#[cfg(test)]
fn a_zero_resample_count_names_the_default_interval_instead_of_one_degenerate_draw() {
    rt::testing::check(|| {
        let samples: Vec<Sample> = rt::perf::stats::jittered_pair(16, 1000, 1180, 10, 5);
        let unnamed: VerdictConfig = VerdictConfig {
            bootstrap_resamples: 0,
            confidence_permille: 950,
            min_effect_permille: 20,
            min_samples: 6,
            max_relative_iqr: 0.10,
            max_relative_mad: 0.08,
            max_relative_gap: 0.10,
        };
        let unnamed_verdict: PerfVerdict = rt::perf::stats::analyze(&samples, unnamed);
        let default_verdict: PerfVerdict =
            rt::perf::stats::analyze(&samples, rt::VerdictConfig::default());
        let (ulo, uhi) = unnamed_verdict.ci();
        let (dlo, dhi) = default_verdict.ci();
        assert!(ulo == dlo && uhi == dhi);
        Ok(())
    });
}

// std/perf/stats_tests.blood
#[test]
#[cfg(test)]
fn bootstrap_resamples_and_confidence_clamp_to_the_documented_bounds() {
    rt::testing::check(|| {
        assert_eq!(
            rt::perf::stats::bootstrap_iterations(VerdictConfig {
                bootstrap_resamples: 0,
                confidence_permille: 950,
                min_effect_permille: 20,
                min_samples: 6,
                max_relative_iqr: 0.10,
                max_relative_mad: 0.08,
                max_relative_gap: 0.10
            }),
            rt::VerdictConfig::default().bootstrap_resamples
        );
        assert_eq!(
            rt::perf::stats::bootstrap_iterations(VerdictConfig {
                bootstrap_resamples: 7,
                confidence_permille: 950,
                min_effect_permille: 20,
                min_samples: 6,
                max_relative_iqr: 0.10,
                max_relative_mad: 0.08,
                max_relative_gap: 0.10
            }),
            7
        );
        assert_eq!(
            rt::perf::stats::bootstrap_iterations(VerdictConfig {
                bootstrap_resamples: rt::perf::stats::MAX_BOOTSTRAP_RESAMPLES,
                confidence_permille: 950,
                min_effect_permille: 20,
                min_samples: 6,
                max_relative_iqr: 0.10,
                max_relative_mad: 0.08,
                max_relative_gap: 0.10
            }),
            rt::perf::stats::MAX_BOOTSTRAP_RESAMPLES
        );
        assert_eq!(
            rt::perf::stats::bootstrap_iterations(VerdictConfig {
                bootstrap_resamples: u64::MAX,
                confidence_permille: 950,
                min_effect_permille: 20,
                min_samples: 6,
                max_relative_iqr: 0.10,
                max_relative_mad: 0.08,
                max_relative_gap: 0.10
            }),
            rt::perf::stats::MAX_BOOTSTRAP_RESAMPLES
        );
        assert_eq!(
            rt::perf::stats::confidence_permille_of(VerdictConfig {
                confidence_permille: 0,
                bootstrap_resamples: 2000,
                min_effect_permille: 20,
                min_samples: 6,
                max_relative_iqr: 0.10,
                max_relative_mad: 0.08,
                max_relative_gap: 0.10
            }),
            rt::VerdictConfig::default().confidence_permille
        );
        assert_eq!(
            rt::perf::stats::confidence_permille_of(VerdictConfig {
                confidence_permille: 900,
                bootstrap_resamples: 2000,
                min_effect_permille: 20,
                min_samples: 6,
                max_relative_iqr: 0.10,
                max_relative_mad: 0.08,
                max_relative_gap: 0.10
            }),
            900
        );
        assert_eq!(
            rt::perf::stats::confidence_permille_of(VerdictConfig {
                confidence_permille: 1000,
                bootstrap_resamples: 2000,
                min_effect_permille: 20,
                min_samples: 6,
                max_relative_iqr: 0.10,
                max_relative_mad: 0.08,
                max_relative_gap: 0.10
            }),
            rt::perf::stats::MAX_CONFIDENCE_PERMILLE
        );
        assert_eq!(
            rt::perf::stats::confidence_permille_of(VerdictConfig {
                confidence_permille: u32::MAX,
                bootstrap_resamples: 2000,
                min_effect_permille: 20,
                min_samples: 6,
                max_relative_iqr: 0.10,
                max_relative_mad: 0.08,
                max_relative_gap: 0.10
            }),
            rt::perf::stats::MAX_CONFIDENCE_PERMILLE
        );
        Ok(())
    });
}

// std/perf/stats_tests.blood
#[test]
#[cfg(test)]
fn quantile_sorted_accepts_0_1_and_traps_requires_violation_outside_0_1_or_on_nan() {
    rt::testing::check(|| {
        let xs: Vec<f64> = vec![10.0, 20.0, 30.0, 40.0];
        assert!(rt::perf::stats::quantile_sorted(&xs, 0.0) == 10.0);
        assert!(rt::perf::stats::quantile_sorted(&xs, -0.0) == 10.0);
        assert!(rt::perf::stats::approx(
            rt::perf::stats::quantile_sorted(&xs, 0.5),
            25.0
        ));
        assert!(rt::perf::stats::quantile_sorted(&xs, 1.0) == 40.0);
        let solo: Vec<f64> = vec![42.0];
        assert!(rt::perf::stats::quantile_sorted(&solo, 0.0) == 42.0);
        assert!(rt::perf::stats::quantile_sorted(&solo, 1.0) == 42.0);
        {
            rt::testing::expect_trap_msg("requires_violation", || {
                let v: Vec<f64> = vec![0.0, 1.0];
                let _ = rt::perf::stats::quantile_sorted(&v, 2.0);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let v: Vec<f64> = vec![0.0, 1.0];
                let _ = rt::perf::stats::quantile_sorted(&v, 1.0001);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let v: Vec<f64> = vec![0.0, 1.0];
                let _ = rt::perf::stats::quantile_sorted(&v, -0.01);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let v: Vec<f64> = vec![0.0, 1.0];
                let _ = rt::perf::stats::quantile_sorted(&v, f64::INFINITY);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let v: Vec<f64> = vec![0.0, 1.0];
                let _ = rt::perf::stats::quantile_sorted(&v, f64::NEG_INFINITY);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let v: Vec<f64> = vec![0.0, 1.0];
                let _ = rt::perf::stats::quantile_sorted(&v, f64::NAN);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let one: Vec<f64> = vec![42.0];
                let _ = rt::perf::stats::quantile_sorted(&one, f64::NAN);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let one: Vec<f64> = vec![42.0];
                let _ = rt::perf::stats::quantile_sorted(&one, -0.5);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let one: Vec<f64> = vec![42.0];
                let _ = rt::perf::stats::quantile_sorted(&one, 1.5);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let empty: Vec<f64> = Vec::new();
                let _ = rt::perf::stats::quantile_sorted(&empty, 0.5);
            });
            Ok(())
        }
    });
}

// std/perf/stats_tests.blood
#[test]
#[cfg(test)]
fn resample_median_enforces_counts_len_sorted_len_and_preserves_extra_tail_slots() {
    rt::testing::check(|| {
        let sorted: Vec<f64> = vec![1.0, 3.0, 9.0];
        let mut counts: Vec<u64> = vec![7, 7, 7, 99];
        let mut rng: Rng = rt::rand::seeded(42);
        let m: f64 = rt::perf::stats::resample_median(&sorted, &mut counts, &mut rng);
        assert!(m >= 1.0 && m <= 9.0);
        assert_eq!(counts[0] + counts[1] + counts[2], 3);
        assert_eq!(counts[3], 99);
        {
            rt::testing::expect_trap_msg("requires_violation", || {
                let s: Vec<f64> = vec![1.0, 2.0];
                let mut c: Vec<u64> = Vec::new();
                let mut r: Rng = rt::rand::seeded(1);
                let _ = rt::perf::stats::resample_median(&s, &mut c, &mut r);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let s: Vec<f64> = vec![1.0, 2.0];
                let mut c: Vec<u64> = vec![0];
                let mut r: Rng = rt::rand::seeded(1);
                let _ = rt::perf::stats::resample_median(&s, &mut c, &mut r);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let s: Vec<f64> = vec![1.0, 2.0];
                let mut c: Vec<u64> = Vec::with_capacity(8);
                let mut r: Rng = rt::rand::seeded(1);
                let _ = rt::perf::stats::resample_median(&s, &mut c, &mut r);
            });
            rt::testing::expect_trap_msg("requires_violation", || {
                let s: Vec<f64> = Vec::new();
                let mut c: Vec<u64> = vec![0];
                let mut r: Rng = rt::rand::seeded(1);
                let _ = rt::perf::stats::resample_median(&s, &mut c, &mut r);
            });
            Ok(())
        }
    });
}

// std/perf/stats_tests.blood
#[test]
#[cfg(test)]
fn build_abba_schedule_rejects_products_above_max_schedule_slots_without_allocating() {
    rt::testing::check(|| {
        rt::perf::stats::check_abba_schedule_overflow_zero_alloc();
        let full: Vec<AbbaSlot> = rt::perf::stats::build_abba_schedule(1_000, 1_000);
        assert_eq!(full.len() as u64, rt::perf::stats::MAX_SCHEDULE_SLOTS);
        assert!(full[0] == (AbbaSlot { round: 0, index: 0 }));
        assert!(
            full[(rt::perf::stats::MAX_SCHEDULE_SLOTS - 1) as usize]
                == (AbbaSlot {
                    round: 999,
                    index: 0
                })
        );
        Ok(())
    });
}
