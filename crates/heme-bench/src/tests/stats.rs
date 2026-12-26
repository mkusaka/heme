//! Statistics, verdicts, schedules and comparisons.
use super::*;
use crate::compare::{finish, row};
use crate::judge::{Reason, Verdict};
use crate::report::reason;
use crate::schedule::{Order, build, effective_max_runs, should_continue};
use crate::stats::{midpoint, summarize, summarize_hw};
use crate::suite::speedup;
use crate::welch::{median_ratio, median_ratio_ci, student_p, welch};

#[test]
fn odd_and_even_sample_statistics_compute_exact_median_mad_mean_sigma_and_bootstrap_ci() {
    // Deviations from 14 ms are [0, 1, 2, 4, 5] ms; the variance is 46 / 4 ms^2.
    let odd = [
        sample(0, 19_000_000, 2_097_152, 8_000_000, 2_000_000),
        sample(1, 10_000_000, 1_048_576, 5_000_000, 1_000_000),
        sample(2, 15_000_000, 4_194_304, 7_000_000, 2_000_000),
        sample(3, 12_000_000, 2_097_152, 6_000_000, 1_000_000),
        sample(4, 14_000_000, 2_097_152, 6_500_000, 1_500_000),
    ];
    let (t, r, _) = summarize(&odd, 3);
    assert_eq!(t, summarize(&odd, 3).0);
    assert_eq!(t.runs, 5);
    assert!(close(t.min_s, 0.010, 1e-12) && close(t.max_s, 0.019, 1e-12));
    assert!(close(t.median_s, 0.014, 1e-12) && close(t.mad_s, 0.002, 1e-12));
    assert!(close(t.mean_s, 0.014, 1e-12));
    assert!(close(t.stddev_s, 11.5e-6f64.sqrt(), 1e-15));
    assert!(t.ci95_low_s <= t.median_s && t.median_s <= t.ci95_high_s);
    assert!(t.ci95_low_s >= 0.010 && t.ci95_high_s <= 0.019);
    assert_eq!(r.peak_rss_median_bytes, 2_097_152);
    assert!(close(r.peak_rss_kib, 2048.0, 0.01) && close(r.peak_rss_mib, 2.0, 0.01));
    assert_eq!(
        (r.peak_rss_min_bytes, r.peak_rss_max_bytes),
        (1_048_576, 4_194_304)
    );
    assert!(close(r.user_median_ms, 6.5, 0.01) && close(r.sys_median_ms, 1.5, 0.01));
    assert_eq!(
        (r.minor_faults_median, r.page_faults_median),
        (Some(122), Some(122))
    );

    // Median 13.5 ns with deviations [0.5, 0.5, 3.5, 7.5].
    let (t, _, _) = summarize(&walls(&[21, 10, 14, 13]), 3);
    assert!(close(t.median_s, 13.5e-9, 1e-18));
    assert!(close(t.mad_s, 2.0e-9, 1e-18));
    assert!(close(t.mean_s, 14.5e-9, 1e-18));
}

#[test]
fn paired_speedup_ratios_and_their_95_percent_bootstrap_ci_reflect_faster_and_slower_candidates() {
    let ms = |v: &[u64]| walls(&v.iter().map(|x| x * 100_000).collect::<Vec<_>>());
    let base = ms(&[1000, 1020, 980, 1000, 1010]);
    let (r, lo, hi) = speedup(&base, &ms(&[250, 245, 255, 250, 250])).parts();
    assert!(close(r, 4.0, 0.01) && lo <= r && r <= hi);
    assert!(lo > 3.8 && hi < 4.2);
    let (r, _, _) = speedup(&base, &ms(&[2000, 2000, 2000])).parts();
    assert!(close(r, 0.5, 0.01));
}

#[test]
fn std_perf_stats_crowns_clean_pairs_and_names_the_gate_that_withheld_a_crown() {
    let crowned = speedup(&walls(&[100_000_000; 8]), &walls(&[50_000_000; 8]));
    assert!(matches!(crowned, Verdict::Faster { .. }));
    let (r, lo, hi) = crowned.parts();
    assert!(close(r, 2.0, 1e-4) && close(lo, 2.0, 1e-4) && close(hi, 2.0, 1e-4));

    // Four pairs at 1.0 and four at 2.0 are two populations, not one noisy winner.
    let base: Vec<u64> = (0..8).map(|i| if i < 4 { 100 } else { 200 }).collect();
    let base = walls(&base.iter().map(|x| x * 1_000_000).collect::<Vec<_>>());
    let Verdict::Inconclusive { reason: r, .. } = speedup(&base, &walls(&[100_000_000; 8])) else {
        panic!("crowned");
    };
    assert_eq!((r, reason(r)), (Reason::Bimodal, "bimodal pairs"));
}

#[test]
fn outlier_detection_flags_latency_spikes_cold_cache_first_runs_and_sub_5ms_spawn_noise() {
    let mut spiked = [20_000_000; 8];
    spiked[0] = 500_000_000;
    let spiked = walls(&spiked);
    let (t, _, cold) = summarize(&spiked, 0);
    assert_eq!((t.outliers_high, t.outliers_low), (1, 0));
    assert_eq!(cold.len(), 3);
    assert!(cold[0].contains("outlier") && cold[1].contains("NOISY"));
    assert!(cold[2].contains("--warmup 0"));
    let (_, _, warm) = summarize(&spiked, 3);
    assert!(warm.len() == 2 && warm[1].contains("NOISY"));
    let (_, _, tiny) = summarize(&walls(&[900_000, 910_000, 905_000]), 3);
    assert!(tiny.len() == 1 && tiny[0].contains("under 5 ms"));
}

#[test]
fn abba_sequential_and_random_schedules_balance_thermal_drift_and_preserve_round_robin_fairness() {
    let order = |n, runs, o| -> Vec<usize> { build(n, runs, o, 1).iter().map(|s| s.1).collect() };
    let abba = order(2, 4, Order::Abba);
    assert_eq!(abba, [0, 1, 1, 0, 0, 1, 1, 0]);
    let positions = |c| -> usize { (0..abba.len()).filter(|i| abba[*i] == c).sum() };
    assert_eq!(positions(0), positions(1));
    assert_eq!(order(3, 2, Order::Abba), [0, 1, 2, 2, 1, 0]);
    assert_eq!(order(2, 3, Order::Sequential), [0, 0, 0, 1, 1, 1]);

    let r = build(4, 6, Order::Random, 42);
    assert_eq!(r, build(4, 6, Order::Random, 42));
    assert_ne!(r, build(4, 6, Order::Random, 9999));
    for (round, slots) in r.chunks(4).enumerate() {
        assert!(slots.iter().all(|s| s.0 == round as u64));
        let mut seen: Vec<usize> = slots.iter().map(|s| s.1).collect();
        seen.sort_unstable();
        assert_eq!(seen, [0, 1, 2, 3]);
    }
}

#[test]
fn descriptive_statistics_pin_textbook_median_mean_sigma_iqr_p95_min_max_and_cv() {
    let secs = |v: &[u64]| walls(&v.iter().map(|x| x * 1_000_000_000).collect::<Vec<_>>());
    let (t, _, warns) = summarize(&secs(&[2, 4, 4, 4, 5, 5, 7, 9]), 3);
    assert_eq!(t.runs, 8);
    let want = [
        (t.min_s, 2.0),
        (t.max_s, 9.0),
        (t.median_s, 4.5),
        (t.mean_s, 5.0),
        (t.stddev_s, (32.0f64 / 7.0).sqrt()),
        (t.p25_s, 4.0),
        (t.p75_s, 5.5),
        (t.iqr_s, 1.5),
        (t.p95_s, 8.3),
    ];
    for (got, want) in want {
        assert!(close(got, want, 1e-12), "{got} != {want}");
    }
    assert!(close(t.cv_pct, 42.761_798_705_987_89, 1e-9));
    assert_eq!((t.outliers_high, t.outliers_low), (1, 0));
    assert_eq!(warns.len(), 2);
    assert!(warns[0].contains("outlier") && warns[1].contains("NOISY"));

    // Beyond Q3 + 3 IQR is named as extreme, not just flagged.
    let ms = [10, 10, 10, 11, 11, 11, 100].map(|x| x * 1_000_000);
    let (t, _, warns) = summarize(&walls(&ms), 3);
    assert_eq!(t.outliers_high, 1);
    assert!(warns.iter().any(|w| w.contains("Q3 + 3")));
}

#[test]
fn welch_t_test_pins_a_textbook_t_df_p_and_zero_variance_never_divides_by_zero() {
    let a = [27.5, 21.0, 19.0, 23.6, 17.0, 17.9, 16.9, 15.3, 13.1, 24.2];
    let b = [27.1, 22.0, 20.8, 23.4, 23.4, 23.5, 25.8, 22.0, 25.6, 25.3];
    let w = welch(&a, &b);
    assert!(close(w.t_stat, -2.803_184_520_392_178_6, 1e-8));
    assert!(close(w.df, 12.486_430_428_891_717, 1e-8));
    assert!(close(w.p_value, 0.015_434_438_771_259_04, 1e-9));
    assert!(w.significant && (w.n_a, w.n_b) == (10, 10));

    assert!(close(student_p(2.0, 10.0), 0.073_388_034_770_739_36, 1e-12));
    assert!(close(student_p(1.0, 1.0), 0.5, 1e-12));

    let low = [10.0, 11.0, 12.0, 13.0, 14.0];
    let w = welch(&low, &[20.0, 21.0, 22.0, 23.0, 24.0]);
    assert!(close(w.t_stat, -10.0, 1e-12) && close(w.df, 8.0, 1e-12));
    assert!(w.p_value < 1e-5 && w.significant);
    let w = welch(&low, &low);
    assert_eq!((w.t_stat, w.p_value, w.significant), (0.0, 1.0, false));

    let (five, six) = ([5.0; 4], [6.0; 4]);
    let w = welch(&five, &five);
    assert_eq!((w.p_value, w.significant), (1.0, false));
    let w = welch(&five, &six);
    assert_eq!((w.p_value, w.significant), (0.0, true));
    let w = welch(&[1.0], &six);
    assert_eq!((w.p_value, w.significant, w.df), (1.0, false, 0.0));
}

#[test]
fn unpaired_median_ratio_bootstrap_interval_contains_its_point_and_separates_faster_from_slower() {
    let base = [0.048, 0.049, 0.05, 0.051, 0.052];
    let fast = [0.024, 0.0245, 0.025, 0.0255, 0.026];
    assert!(close(median_ratio(&fast, &base), 2.0, 0.05));
    let (lo, hi) = median_ratio_ci(&fast, &base);
    assert!(lo <= 2.0 && 2.0 <= hi && lo > 1.5 && hi < 2.6);
    assert_eq!(median_ratio_ci(&[0.05; 3], &[0.05; 3]), (1.0, 1.0));
}

#[test]
fn comparison_rows_detect_a_significant_regression_ignore_noise_and_never_fail_an_improvement() {
    let base = baseline("tool", 0.05, &[0.048, 0.049, 0.05, 0.051, 0.052]);
    let slow = [0.060, 0.061, 0.062, 0.063, 0.064];
    let r = row(0, "tool", false, 0.062, &slow, &base);
    assert_eq!(
        (r.status, r.direction),
        (ComparisonStatus::Compared, Direction::Slower)
    );
    assert!(r.significant && r.regression && r.ratio < 1.0 && r.delta_pct > 5.0);
    assert!(r.verdict.contains("slower"));
    let gate = finish(vec![r], "base.json", Some(5.0));
    assert!(gate.failed && gate.regressions == 1);

    let noise = [0.048, 0.052, 0.050, 0.049, 0.051];
    let r = row(0, "tool", false, 0.05, &noise, &base);
    assert!(r.direction == Direction::None && !r.significant && !r.regression);
    assert!(r.verdict.contains("no significant diff"));
    let gate = finish(vec![r], "base.json", Some(5.0));
    assert!(!gate.failed && gate.regressions == 0);

    // An improvement clears even a zero-percent gate.
    let fast = [0.020, 0.021, 0.022, 0.023, 0.024];
    let r = row(0, "tool", false, 0.022, &fast, &base);
    assert!(r.direction == Direction::Faster && r.significant && !r.regression);
    assert!(r.ratio > 1.0 && r.delta_pct < 0.0 && r.verdict.contains("faster"));
    let gate = finish(vec![r], "base.json", Some(0.0));
    assert!(!gate.failed && gate.regressions == 0);

    // Rows without a baseline or disqualified on either side are named, never scored.
    let r = row(9, "absent", false, 0.05, &noise, &base);
    assert_eq!(
        (r.status, r.direction),
        (ComparisonStatus::MissingBaseline, Direction::None)
    );
    let unscored = |r: &ComparisonRow, verdict: &str| {
        assert_eq!(
            (r.status, r.direction),
            (ComparisonStatus::Disqualified, Direction::None)
        );
        assert!(!r.significant && !r.regression);
        assert_eq!(r.verdict, verdict);
    };
    let r = row(0, "tool", true, 0.05, &noise, &base);
    unscored(&r, "parity DIFFER: not scored");
    let mut bad = baseline("tool", 0.05, &[0.048, 0.049, 0.05, 0.051, 0.052]);
    bad[0].disqualified = true;
    let r = row(0, "tool", false, 0.062, &slow, &bad);
    unscored(&r, "baseline parity DIFFER: not scored");
    let gate = finish(vec![r], "base.json", Some(0.0));
    assert!(!gate.failed && gate.regressions == 0);
    let r = row(0, "tool", true, 0.062, &slow, &bad);
    unscored(&r, "baseline and current parity DIFFER: not scored");
}

#[test]
fn a_one_run_baseline_never_doubles_its_single_sample_into_a_fake_pair() {
    let d = Dir::new();
    let p = d.file("one_run.json", r#"{"schema":"bbench.v1","results":[{"index":0,"name":"tool","is_baseline":true,"stats":{"median_s":0.01},"samples_s":[0.01],"samples":[{"round":0,"seq":0,"wall_ns":10000000}]}]}"#);
    let doc = compare::load(&p).ok().unwrap();
    let r = row(
        0,
        "tool",
        false,
        0.020,
        &[0.019, 0.020, 0.021],
        &doc.results,
    );
    assert_ne!(r.ratio, 1.0);
    assert_eq!(r.status, ComparisonStatus::NoBaselineSamples);
    assert!(!r.significant && r.p_value == 1.0 && r.direction == Direction::None);
    assert_eq!((r.ci_lo, r.ci_hi), (r.ratio, r.ratio));
}

#[test]
fn a_skewed_series_whose_mean_and_median_disagree_is_mixed_never_a_false_fail_on_regression() {
    let base = baseline("tool", 0.1, &[0.099, 0.1, 0.1, 0.1, 0.101]);
    // Median 110 ms says slower, mean 62.75 ms says faster, and Welch is significant.
    let mut cur = vec![0.110; 11];
    cur.extend([0.005; 9]);
    let r = row(0, "tool", false, 0.110, &cur, &base);
    assert_eq!(
        (r.status, r.direction),
        (ComparisonStatus::Compared, Direction::Mixed)
    );
    assert!(r.significant && r.p_value < 0.05 && r.delta_pct > 0.0);
    assert!(!r.regression && r.verdict.contains("mixed"));
    let gate = finish(vec![r], "base.json", Some(0.0));
    assert!(!gate.failed && gate.regressions == 0);
}

#[test]
fn baseline_validation_and_welch_test_reject_out_of_range_or_non_finite_samples() {
    let ok = [0.05, 0.05];
    for bad in [
        &[f64::INFINITY, f64::INFINITY][..],
        &[f64::NAN, 1.0],
        &[1.0e200, 2.0e200],
        &[0.0, 1.0e308, 1.0e308],
    ] {
        let w = welch(bad, &ok);
        assert_eq!((w.p_value, w.significant, w.t_stat), (1.0, false, 0.0));
    }
    // Scaled degrees of freedom neither overflow nor underflow; an overflowing t fails closed.
    for (a, b) in [
        ([1.0e100, 1.0e100 + 1.0e90], [0.0, 0.0]),
        ([1.0e-85, 2.0e-85], ok),
    ] {
        let w = welch(&a, &b);
        assert!(close(w.df, 1.0, 1e-12) && w.t_stat.is_finite());
        assert!(w.p_value < 0.001 && w.significant);
    }
    let w = welch(&[0.8e308, 0.8e308], &[0.0, 0.1]);
    assert_eq!(
        (w.t_stat, w.df, w.p_value, w.significant),
        (0.0, 0.0, 1.0, false)
    );

    // Unequal counts of one value stay at p = 1 without rounding drift.
    let r = row(
        0,
        "tool",
        false,
        0.05,
        &seconds(&walls(&[50_000_000; 10])),
        &baseline("tool", 0.05, &ok),
    );
    assert!(r.p_value == 1.0 && !r.significant && r.direction == Direction::None);
    let cur = [0.06, 0.06];
    let r = row(
        0,
        "tool",
        false,
        0.06,
        &cur,
        &baseline("tool", 0.05, &[1.0e300; 2]),
    );
    assert!(!r.significant && r.p_value == 1.0 && r.direction == Direction::None);
    assert!(!r.regression);
    let r = row(
        0,
        "tool",
        false,
        0.05,
        &cur,
        &baseline("tool", 1.0e-310, &[1.0e-310; 2]),
    );
    assert!(r.ratio.is_finite() && r.delta_pct.is_finite());
    assert!(!r.significant && !r.regression);

    let d = Dir::new();
    let p = d.file("huge.json", "{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":0.05},\"samples_s\":[1e300,1e300]}]}\n");
    assert!(load_error(&p).contains("samples_s"));
    let base = ["-w", "0", "-r", "2", "-q", "--no-verify", "--compare"];
    let run = |rest: &[&str]| exec(&[&base[..], rest].concat());
    assert_eq!(run(&[&p, "/usr/bin/true"]), 2);
    let p = d.file("tiny.json", "{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":1e-310},\"samples_s\":[1e-310,1e-310]}]}\n");
    assert!(load_error(&p).contains("unusable median"));
    assert_eq!(run(&[&p, "--fail-on-regression", "5", "/usr/bin/true"]), 2);
}

#[test]
fn build_schedule_and_parse_cli_reject_overflowing_and_oversized_schedules() {
    for o in [Order::Abba, Order::Sequential, Order::Random] {
        assert!(build(4, 4_611_686_018_427_387_904, o, 1).is_empty());
    }
    let four = ["a", "b", "c", "d"];
    let with = |f, n| [&[f, n][..], &four].concat();
    assert!(rejected(&with("--runs", "4611686018427387904")));
    assert!(rejected(&with("--min-runs", "4611686018427387904")));
    assert!(rejected(&with("--runs", "250001")));
    options(&with("--runs", "250000"));
}

#[test]
fn comparison_status_and_direction_preserve_exact_wire_strings_and_reject_invalid_values() {
    fn exact<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug>(
        all: &[(T, &str)],
        bad: &[&str],
    ) {
        for (v, wire) in all {
            assert_eq!(serde_json::to_string(v).unwrap(), *wire);
            assert_eq!(serde_json::from_str::<T>(wire).unwrap(), *v);
        }
        assert!(bad.iter().all(|t| serde_json::from_str::<T>(t).is_err()));
    }
    exact(
        &[
            (ComparisonStatus::Compared, "\"compared\""),
            (ComparisonStatus::MissingBaseline, "\"missing baseline\""),
            (ComparisonStatus::Disqualified, "\"disqualified\""),
            (ComparisonStatus::NoSamples, "\"no samples\""),
            (
                ComparisonStatus::NoBaselineSamples,
                "\"no baseline samples\"",
            ),
        ],
        &["\"Compared\"", "\"unknown\"", "42"],
    );
    exact(
        &[
            (Direction::Slower, "\"slower\""),
            (Direction::Faster, "\"faster\""),
            (Direction::Mixed, "\"mixed\""),
            (Direction::None, "\"none\""),
        ],
        &["\"Slower\"", "\"sideways\"", "null"],
    );
    let r = row(
        0,
        "tool",
        false,
        0.0,
        &[0.0, 0.0],
        &baseline("tool", 0.05, &[0.049, 0.051]),
    );
    assert_eq!(
        (r.status, r.direction),
        (ComparisonStatus::NoSamples, Direction::None)
    );
    let text = serde_json::to_string(&r).unwrap();
    assert!(text.contains("\"status\":\"no samples\"") && text.contains("\"direction\":\"none\""));
    assert_eq!(serde_json::from_str::<ComparisonRow>(&text).unwrap(), r);
}

#[test]
fn parse_cli_and_round_helpers_validate_output_min_time_min_runs_and_max_runs() {
    let ns = |s: f64| (s * 1e9) as u64;
    let o = options(&["/bin/true"]);
    assert!(!o.pipe && o.min_time_ns == ns(3.0) && o.min_runs == 10 && o.max_runs.is_none());
    let o = options(&["-r", "5", "--output", "pipe", "/bin/true"]);
    assert!(o.pipe && o.min_time_ns == 0 && o.runs == Some(5));
    let o = options(&[
        "--output=pipe",
        "--min-time",
        "0.25",
        "--min-runs",
        "4",
        "--max-runs",
        "50",
        "/bin/true",
    ]);
    assert!(o.pipe && o.min_time_ns == ns(0.25) && o.min_runs == 4 && o.max_runs == Some(50));
    // A cap below the default floor lowers the floor.
    let o = options(&["--max-runs", "4", "/bin/true"]);
    assert_eq!((o.min_runs, o.max_runs), (4, Some(4)));

    for bad in [
        &["--output", "bogus"][..],
        &["--min-time", "-0.1"],
        &["--min-time", "nan"],
        &["--min-time", "inf"],
        &["-r", "3", "--min-time", "1"],
        &["--max-runs", "0"],
        &["--min-runs", "6", "--max-runs", "4"],
        &["-r", "6", "--max-runs", "4"],
    ] {
        assert!(rejected(&[bad, &["/bin/true"]].concat()), "{bad:?}");
    }

    let budget = |s| options(&["--min-time", s, "/bin/true"]).min_time_ns;
    assert_eq!((budget("0"), budget("0.5")), (0, 500_000_000));
    assert_eq!(effective_max_runs(2, 10, None), 10_000);
    assert_eq!(effective_max_runs(2, 10, Some(50)), 50);
    assert!(should_continue(2, 5, 100, 9_999, 100));
    assert!(should_continue(5, 5, 100, 50, 100));
    assert!(!should_continue(5, 5, 100, 100, 100));
    assert!(!should_continue(10, 5, 10, 10, 1_000_000));
    assert!(!should_continue(5, 5, 100, 0, 0));
}

#[test]
fn pr3_ordering_auto_balanced_predecessor_host_info_parsers_publication_tier_and_ldd_parser() {
    use crate::host::{active_thp, parse_stat, smt_active, steal_pct};
    let t = "/bin/true";
    assert_eq!(options(&[t, t]).order, Order::Abba);
    let o = options(&[t, t, t]);
    assert!(o.order == Order::Random && o.seed.is_none());
    let real = "/usr/bin/true";
    let (r, _) = run(&["-w0", "-r1", "--no-verify", real, real, real]).unwrap();
    assert_eq!(r.config.seed, Some(suite::DEFAULT_SEED));
    assert_eq!(options(&["--order", "abba", t, t, t]).order, Order::Abba);
    let o = options(&["--order", "balanced", "--no-isa-deps", t, t, t]);
    assert!(o.order == Order::Balanced && !o.isa_deps);

    // Three commands over six rounds visit every position twice.
    let slots = build(3, 6, Order::Balanced, 0);
    assert_eq!(slots.len(), 18);
    let mut seen = [0; 9];
    for (i, (_, c)) in slots.iter().enumerate() {
        seen[c * 3 + i % 3] += 1;
    }
    assert_eq!(seen, [2; 9]);

    let a = parse_stat("cpu  100 0 50 800 0 0 0 50 10 0\ncpu0 1 2 3 4 5 6 7 8 0 0\n");
    assert_eq!(a, Some((1000, 50)));
    let b = parse_stat("cpu  120 0 60 890 0 0 0 130 10 0\n");
    assert_eq!(b, Some((1200, 130)));
    assert!(close(steal_pct(a, b).unwrap(), 40.0, 1e-9));
    assert_eq!(steal_pct(a, a), None);
    assert_eq!(parse_stat("cpu 1 2 3\n"), None);
    assert_eq!(
        ["1\n", "0\n", "x"].map(smt_active),
        [Some(true), Some(false), None]
    );
    assert_eq!(
        active_thp("always [madvise] never\n").as_deref(),
        Some("madvise")
    );
    assert_eq!(active_thp("never\n").as_deref(), Some("never"));
    assert_eq!(active_thp("   "), None);

    let reasons = |max_load, locked, runs, pinned_cpu| {
        suite::tier_reasons(&ConfigSummary {
            max_load,
            locked,
            runs,
            pinned_cpu,
            ..Default::default()
        })
        .len()
    };
    assert_eq!(reasons(Some(0.5), true, 10, Some(0)), 0);
    assert_eq!(reasons(Some(0.6), true, 10, Some(0)), 1);
    assert!(reasons(None, true, 10, Some(0)) > 0);
    assert!(reasons(Some(0.5), false, 10, Some(0)) > 0);
    assert!(reasons(Some(0.5), true, 9, Some(0)) > 0);
    assert_eq!(reasons(Some(0.5), true, 10, None), 1);

    let d = crate::ldd::reconcile(
        "\tlinux-vdso.so.1 (0x00007fff)\n\tlibcrypto.so.3 => /lib/x86_64-linux-gnu/libcrypto.so.3 (0x00007f01)\n\tlibmiss.so.1 => not found\n\t/lib64/ld-linux-x86-64.so.2 (0x00007f02)\n",
        None,
        &[],
    );
    assert_eq!(d.paths, ["/lib/x86_64-linux-gnu/libcrypto.so.3"]);
    assert_eq!(d.unresolved, ["libmiss.so.1"]);
    let text = " 0x0000000000000001 (NEEDED) Shared library: [libc.so.6]\n 0x0000000000000001 (NEEDED) Shared library: [libm.so.6]\n";
    assert_eq!(crate::ldd::parse_readelf(text), ["libc.so.6", "libm.so.6"]);
}

/// The arms of `mk_r2_meta`: two passing commands with one counted sample each.
fn arms(digest: &str, base_bad: bool) -> Vec<suite::Arm> {
    let arm = |name: &str, disqualified| suite::Arm {
        name: name.into(),
        raw: name.into(),
        parity: Parity {
            checked: true,
            status: "PASS".into(),
            matches_baseline: true,
            stdout_blake3: digest.into(),
            digest: Some(digest.to_string()).filter(|d| !d.is_empty()),
            ..Default::default()
        },
        disqualified,
        binary: None,
        samples: vec![Sample {
            wall_ns: 1000,
            hw: Some(HwSample {
                instructions: Some(100),
                cycles: Some(100),
                ..Default::default()
            }),
            ..sample(0, 0, 0, 0, 0)
        }],
        rss: suite::RssSource {
            floor: None,
            probes: 0,
            method: "none",
        },
        bytes: None,
        coded_bytes: None,
    };
    vec![arm("base", base_bad), arm("cand", false)]
}

fn built(flags: &[&str], arms: Vec<suite::Arm>) -> (Report, u8) {
    let o = options(&[flags, &["/bin/true"]].concat());
    let c = ConfigSummary {
        order: "ingested".into(),
        verify: true,
        ignore_failure: true,
        strict_hw_mux: o.strict_mux.then_some(true),
        ..config(1)
    };
    let r = suite::assemble(&o, host(), c, arms, None, vec![], &[]);
    let code = suite::exit_status(&r);
    (r, code)
}

const SHA: &[&str] = &["--verify-hash", "sha256"];

#[test]
fn overflow_safe_stats_i32_min_exit_code_and_build_suite_report_bounds_and_baseline_checks() {
    use crate::ingest::{parse, record_mux};
    assert_eq!(midpoint(u64::MAX, u64::MAX), u64::MAX);
    assert_eq!(midpoint(0, u64::MAX), 9_223_372_036_854_775_807);
    let max = Sample {
        wall_ns: u64::MAX,
        peak_rss_bytes: u64::MAX,
        user_ns: u64::MAX,
        hw: Some(HwSample {
            instructions: Some(u64::MAX),
            cycles: Some(u64::MAX),
            branch_misses: Some(u64::MAX),
            ..Default::default()
        }),
        ..sample(0, 0, 0, 0, 0)
    };
    let two = [max.clone(), max.clone()];
    let (t, r, _) = summarize(&two, 0);
    assert!(t.median_s.is_finite() && t.mad_s == 0.0);
    assert_eq!(r.peak_rss_median_bytes, u64::MAX);
    let h = summarize_hw(&two).unwrap();
    assert_eq!(
        (h.instructions_median, h.cycles_median),
        (Some(u64::MAX), Some(u64::MAX))
    );
    let with = |wall_ns| Sample {
        wall_ns,
        ..max.clone()
    };
    let (t, _, _) = summarize(&[with(0), max.clone()], 0);
    assert!(t.median_s.is_finite() && t.mad_s.is_finite());
    // Median 1.5 and MAD 1.0, in ns.
    let (t, _, _) = summarize(&[with(0), with(1), with(2), with(10)], 0);
    assert!(close(t.median_s * 1e9, 1.5, 1e-12) && close(t.mad_s * 1e9, 1.0, 1e-12));
    assert_eq!(crate::fmt::exit_code(i32::MIN), "signal 2147483648");

    let groups = |text: &str| parse(text, "f.jsonl", false, &[]).map(|g| g.0);
    let bad = |text: &str| groups(text).is_err();
    assert!(bad("{\"name\":\"a\",\"wall_ns\":18446744073709551615}\n"));
    let g = groups("{\"name\":\"a\",\"wall_ns\":1000,\"peak_rss_bytes\":18446744073709551615,\"instructions\":18446744073709551615,\"exit_code\":0}\n{\"name\":\"a\",\"wall_ns\":1000,\"peak_rss_bytes\":18446744073709551615,\"instructions\":18446744073709551615,\"exit_code\":-2147483648}\n").unwrap();
    assert!(g[0].conflict.contains("signal 2147483648"));

    // A NaN already in place is replaced.
    let mut pct = Some(f64::NAN);
    let line = IngestLine {
        name: "a".into(),
        wall_ns: Some(100),
        hw_time_enabled: Some(100),
        hw_time_running: Some(80),
        ..Default::default()
    };
    assert!(record_mux(&line, "m.jsonl", 1, false, &mut pct).is_ok());
    assert_eq!(pct, Some(80.0));

    let g = groups("{\"name\":\"a\",\"round\":2,\"wall_ns\":300}\n{\"name\":\"a\",\"round\":0,\"wall_ns\":100}\n{\"name\":\"a\",\"round\":1,\"wall_ns\":200}\n").unwrap();
    let ns: Vec<u64> = g[0].samples.iter().map(|s| s.wall_ns).collect();
    assert_eq!(ns, [100, 200, 300]);
    let pair = |a: &str, b: &str| format!("{{\"name\":\"a\",\"wall_ns\":10{a}}}\n{b}\n");
    let row = |n: &str, f: &str| format!("{{\"name\":\"{n}\",\"wall_ns\":10{f}}}");
    for other in ["a", "b"] {
        assert!(bad(&pair(",\"bytes\":100", &row(other, ",\"bytes\":200"))));
    }
    let coded = |n: &str| pair(",\"coded_bytes\":50", &row(n, ",\"coded_bytes\":60"));
    assert!(bad(&coded("a")) && !bad(&coded("b")));
    let g = groups(&pair(",\"stdout_bytes\":4", &row("a", ""))).unwrap();
    assert!(g[0].conflict.contains("stdout_bytes presence"));
    let g = groups(&pair(",\"stdout_bytes\":4", &row("b", ""))).unwrap();
    let ing = |flags: &[&str]| options(&[&["--ingest-jsonl", "x"], flags].concat());
    let p = suite::ingested_parity(&ing(&[]), &g).unwrap();
    assert!(!p[1].matches_baseline && p[1].reason.contains("stdout_bytes"));

    // A disqualified baseline scores nothing.
    let g = groups("{\"name\":\"base\",\"wall_ns\":1000,\"exit_code\":0,\"instructions\":100}\n{\"name\":\"base\",\"wall_ns\":1000,\"exit_code\":1,\"instructions\":100}\n{\"name\":\"cand\",\"wall_ns\":500,\"exit_code\":0,\"instructions\":50}\n{\"name\":\"cand\",\"wall_ns\":500,\"exit_code\":0,\"instructions\":50}\n").unwrap();
    let p = suite::ingested_parity(&ing(&["-i"]), &g).unwrap();
    assert!(!p[0].matches_baseline && !p[1].matches_baseline);
    assert_eq!(p[1].status, "BASELINE_DISQUALIFIED");
    let (r, code) = built(SHA, arms("", true));
    assert!(code == 1 && !r.parity_ok && r.results.len() == 2);
    let cand = &r.results[1];
    assert!(cand.speedup.is_none() && cand.welch.is_none());
    assert_eq!(cand.hw.as_ref().unwrap().instructions_ratio, None);

    let (r, code) = built(SHA, vec![]);
    assert!(code == 0 && r.parity_ok && r.results.is_empty());

    let (r, _) = built(SHA, arms("", false));
    let (md, term) = (crate::report::markdown(&r), terminal(&r));
    assert!(md.contains("exit only") && md.contains("no digest"));
    assert!(!md.contains("BLAKE3") && !md.contains("SHA-256 stdout + exit"));
    assert!(term.contains("PASS (exit only)") && !term.contains("SHA-256 stdout + exit"));
    let (r, _) = built(&[], arms("deadbeef", false));
    let md = crate::report::markdown(&r);
    assert!(md.contains("BLAKE3 `deadbeef`") && !md.contains("deadbeef…"));

    // Digests are cut at 16 bytes, but never inside a character.
    use crate::report::short_digest;
    assert_eq!(short_digest(&"é".repeat(10)), "é".repeat(8));
    let odd = format!("a{}", "é".repeat(9));
    let cut = format!("a{}", "é".repeat(7));
    assert_eq!(short_digest(&odd), cut);
    let (r, _) = built(&[], arms(&odd, false));
    assert!(terminal(&r).contains(&cut));
    assert!(crate::report::markdown(&r).contains(&format!("{cut}…")));
}

/// Part of the upstream test "R3: PATH exec alignment, ..."; the rest is in `isa.rs`.
pub fn strict_mux_is_recorded() {
    let (r, _) = built(&["--strict-hw-mux"], arms("", false));
    assert_eq!(r.config.strict_hw_mux, Some(true));
}
