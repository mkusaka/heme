//! `apps/bbench/bbench_tests.blood`.
use crate::*;

pub(crate) fn mk_sample(round: u64, wall_ns: u64, rss_bytes: u64, user_ns: u64, sys_ns: u64) -> Sample {
Sample { round, seq: round, wall_ns, peak_rss_bytes: rss_bytes, user_ns, sys_ns, minor_faults: Some(120 + round), major_faults: Some(0), voluntary_csw: Some(2), involuntary_csw: Some(1), exit_code: 0, page_faults: Some(120 + round), predecessor: None, hw: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable }
}

pub(crate) fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
(a - b).abs() <= eps
}

#[test]
fn odd_and_even_sample_statistics_compute_exact_median_mad_mean_sigma_and_deterministic_bootstrap_ci() {
rt::testing::check(|| {
// Odd sample count: [10, 12, 14, 15, 19] ms
// median = 14 ms; |x - 14| = [4, 2, 0, 1, 5] -> sorted [0, 1, 2, 4, 5] -> MAD = 2 ms
// mean = 70 / 5 = 14 ms; sample variance = (16 + 4 + 0 + 1 + 25) / 4 = 46 / 4 = 11.5
let odd: Vec<Sample> = vec![mk_sample(0, 19_000_000, 2_097_152, 8_000_000, 2_000_000), mk_sample(1, 10_000_000, 1_048_576, 5_000_000, 1_000_000), mk_sample(2, 15_000_000, 4_194_304, 7_000_000, 2_000_000), mk_sample(3, 12_000_000, 2_097_152, 6_000_000, 1_000_000), mk_sample(4, 14_000_000, 2_097_152, 6_500_000, 1_500_000)];
let (ts1, rs1, _) = summarize_samples(&odd, 3, RunOrigin::Live);
let (ts1_repeat, _, _) = summarize_samples(&odd, 3, RunOrigin::Live);
assert!(ts1 == ts1_repeat);
assert_eq!(ts1.runs, 5);
assert!(approx_eq(ts1.min_s, 0.010, 1.0e-12));
assert!(approx_eq(ts1.max_s, 0.019, 1.0e-12));
assert!(approx_eq(ts1.median_s, 0.014, 1.0e-12));
assert!(approx_eq(ts1.mad_s, 0.002, 1.0e-12));
assert!(approx_eq(ts1.mean_s, 0.014, 1.0e-12));
let expected_var: f64 = 11.5e-6;
assert!(approx_eq(ts1.stddev_s, expected_var.sqrt(), 1.0e-15));
assert!(ts1.ci95_low_s <= ts1.median_s && ts1.median_s <= ts1.ci95_high_s);
assert!(ts1.ci95_low_s >= 0.010 && ts1.ci95_high_s <= 0.019);
assert_eq!(rs1.peak_rss_median_bytes, 2_097_152);
assert!(approx_eq(rs1.peak_rss_kib, 2048.0, 0.01));
assert!(approx_eq(rs1.peak_rss_mib, 2.0, 0.01));
assert_eq!(rs1.peak_rss_min_bytes, 1_048_576);
assert_eq!(rs1.peak_rss_max_bytes, 4_194_304);
assert!(approx_eq(rs1.user_median_ms, 6.5, 0.01));
assert!(approx_eq(rs1.sys_median_ms, 1.5, 0.01));
assert!(rs1.minor_faults_median == Some(122) && rs1.page_faults_median == Some(122));
// Even sample count with half-integer median and MAD: [10, 13, 14, 21] ns
// median = 13.5; |x - 13.5| = [3.5, 0.5, 0.5, 7.5] -> MAD = (0.5 + 3.5) / 2 = 2.0
let even: Vec<Sample> = vec![mk_sample(0, 21, 1024, 0, 0), mk_sample(1, 10, 1024, 0, 0), mk_sample(2, 14, 1024, 0, 0), mk_sample(3, 13, 1024, 0, 0)];
let (ts2, _, _) = summarize_samples(&even, 3, RunOrigin::Live);
assert!(approx_eq(ts2.median_s, 13.5e-9, 1.0e-18));
assert!(approx_eq(ts2.mad_s, 2.0e-9, 1.0e-18));
assert!(approx_eq(ts2.mean_s, 14.5e-9, 1.0e-18));
Ok(())
});
}

#[test]
fn paired_speedup_ratios_and_their_95_bootstrap_ci_reflect_faster_and_slower_candidates() {
rt::testing::check(|| {
let base: Vec<Sample> = vec![mk_sample(0, 100_000_000, 1024, 0, 0), mk_sample(1, 102_000_000, 1024, 0, 0), mk_sample(2, 98_000_000, 1024, 0, 0), mk_sample(3, 100_000_000, 1024, 0, 0), mk_sample(4, 101_000_000, 1024, 0, 0)];
let fast: Vec<Sample> = vec![mk_sample(0, 25_000_000, 1024, 0, 0), mk_sample(1, 24_500_000, 1024, 0, 0), mk_sample(2, 25_500_000, 1024, 0, 0), mk_sample(3, 25_000_000, 1024, 0, 0), mk_sample(4, 25_000_000, 1024, 0, 0)];
let sp_fast: PerfVerdict = compute_speedup(&base, &fast);
let (r_fast, lo_fast, hi_fast) = speedup_ci(sp_fast);
assert!(approx_eq(r_fast, 4.0, 0.01));
assert!(lo_fast <= r_fast && r_fast <= hi_fast);
assert!(lo_fast > 3.8 && hi_fast < 4.2);
let slow: Vec<Sample> = vec![mk_sample(0, 200_000_000, 1024, 0, 0), mk_sample(1, 200_000_000, 1024, 0, 0), mk_sample(2, 200_000_000, 1024, 0, 0)];
let sp_slow: PerfVerdict = compute_speedup(&base, &slow);
let (r_slow, _, _) = speedup_ci(sp_slow);
assert!(approx_eq(r_slow, 0.5, 0.01));
Ok(())
});
}

#[test]
fn std_perf_stats_crowns_clean_pairs_and_names_the_gate_that_withheld_a_crown() {
rt::testing::check(|| {
// Eight pairs of exactly 100 ms baseline against 50 ms candidate: ratio 2.0, no dispersion.
let mut base_even: Vec<Sample> = Vec::new();
let mut cand_even: Vec<Sample> = Vec::new();
for i in 0u64..8 {
base_even.push(mk_sample(i, 100_000_000, 1024, 0, 0));
cand_even.push(mk_sample(i, 50_000_000, 1024, 0, 0));
}
let crowned: PerfVerdict = compute_speedup(&base_even, &cand_even);
assert!(matches!(crowned, PerfVerdict::Faster { .. }));
let (r_crowned, lo_crowned, hi_crowned) = speedup_ci(crowned);
assert!(approx_eq(r_crowned, 2.0, 0.0001));
assert!(approx_eq(lo_crowned, 2.0, 0.0001) && approx_eq(hi_crowned, 2.0, 0.0001));
// Four pairs at 1.0 and four at 2.0 are two separated populations, not one noisy winner.
let mut base_split: Vec<Sample> = Vec::new();
let mut cand_split: Vec<Sample> = Vec::new();
for i in 0u64..8 {
base_split.push(mk_sample(i, if i < 4 {
100_000_000
} else {
200_000_000
}, 1024, 0, 0));
cand_split.push(mk_sample(i, 100_000_000, 1024, 0, 0));
}
let split: PerfVerdict = compute_speedup(&base_split, &cand_split);
let gate: Str = match split {
PerfVerdict::Inconclusive { reason, .. } => inconclusive_label(reason),
_ => Str::lit("crowned"),
};
assert_eq!(&*gate, "bimodal pairs");
Ok(())
});
}

#[test]
fn outlier_detection_flags_latency_spikes_cold_cache_first_runs_and_sub_5ms_spawn_noise() {
rt::testing::check(|| {
let spiked: Vec<Sample> = vec![mk_sample(0, 500_000_000, 1024, 0, 0), mk_sample(1, 20_000_000, 1024, 0, 0), mk_sample(2, 20_000_000, 1024, 0, 0), mk_sample(3, 20_000_000, 1024, 0, 0), mk_sample(4, 20_000_000, 1024, 0, 0), mk_sample(5, 20_000_000, 1024, 0, 0), mk_sample(6, 20_000_000, 1024, 0, 0), mk_sample(7, 20_000_000, 1024, 0, 0)];
let (ts, _, warns_cold) = summarize_samples(&spiked, 0, RunOrigin::Live);
assert_eq!(ts.outliers_high, 1);
assert_eq!(ts.outliers_low, 0);
assert_eq!(warns_cold.len() as u64, 3);
assert!(warns_cold[0].contains("outlier"));
assert!(warns_cold[1].contains("NOISY"));
assert!(warns_cold[2].contains("--warmup 0"));
let (_, _, warns_warm) = summarize_samples(&spiked, 3, RunOrigin::Live);
assert!(warns_warm.len() == 2 && warns_warm[1].contains("NOISY"));
let tiny: Vec<Sample> = vec![mk_sample(0, 900_000, 1024, 0, 0), mk_sample(1, 910_000, 1024, 0, 0), mk_sample(2, 905_000, 1024, 0, 0)];
let (_, _, warns_tiny) = summarize_samples(&tiny, 3, RunOrigin::Live);
assert!(warns_tiny.len() == 1 && warns_tiny[0].contains("under 5 ms"));
// Ingested samples omit live-only --warmup and spawn/wait4 warnings, keeping outlier/NOISY.
let (_, _, warns_ing_cold) = summarize_samples(&spiked, 0, RunOrigin::Ingested);
assert_eq!(warns_ing_cold.len() as u64, 2);
assert!(warns_ing_cold[0].contains("outlier"));
assert!(warns_ing_cold[1].contains("NOISY"));
let (_, _, warns_ing_tiny) = summarize_samples(&tiny, 0, RunOrigin::Ingested);
assert!(warns_ing_tiny.is_empty());
Ok(())
});
}

#[test]
fn rusage_to_reaped_maps_std_perf_wait4_rusage_results_and_parse_linux_cpu_model_extracts_cpu_name() {
rt::testing::check(|| {
// ABI normalization (Linux KiB vs macOS bytes, 32/64-bit tv_usec) lives in std.perf.wait4_rusage.
let ru_some: RusageDelta = RusageDelta { peak_rss_bytes: Some(2_097_152), minor_faults: 42, major_faults: 1, voluntary_csw: 5, involuntary_csw: 2, user_ns: 2_345_678_000, sys_ns: 123_000 };
let ok: ReapedUsage = rusage_to_reaped(Exit::Code(0), ru_some);
assert!(ok.exit_code == 0 && ok.peak_rss_bytes == 2_097_152);
assert!(ok.user_ns == 2_345_678_000 && ok.sys_ns == 123_000);
assert!(ok.minor_faults == Some(42) && ok.major_faults == Some(1));
assert!(ok.voluntary_csw == Some(5) && ok.involuntary_csw == Some(2));
assert!(ok.page_faults == Some(43));
let ru_none: RusageDelta = RusageDelta { peak_rss_bytes: None, minor_faults: 0, major_faults: 0, voluntary_csw: 0, involuntary_csw: 0, user_ns: 0, sys_ns: 0 };
let sig: ReapedUsage = rusage_to_reaped(Exit::Signal(9), ru_none);
assert!(sig.exit_code == -9 && sig.peak_rss_bytes == 0);
// A measured Unix zero stays `Some(0)`, distinct from an unavailable counter.
assert!(sig.minor_faults == Some(0) && sig.involuntary_csw == Some(0) && sig.page_faults == Some(0));
let unk: ReapedUsage = rusage_to_reaped(Exit::Unknown, ru_none);
assert_eq!(unk.exit_code, -1);
let cpuinfo: Str = Str::lit("processor\t: 0\nvendor_id\t: AuthenticAMD\nmodel name\t: AMD EPYC 9654 96-Core Processor\n");
assert_eq!(&*parse_linux_cpu_model(&cpuinfo), "AMD EPYC 9654 96-Core Processor");
Ok(())
});
}

pub(crate) fn win_like_sample(round: u64, total_faults: Option<u64>) -> Sample {
let u: ReapedUsage = win_reaped_usage(0, 4096, 1_000_000, 500_000, total_faults);
Sample { round, seq: round, wall_ns: 10_000_000 + round, peak_rss_bytes: u.peak_rss_bytes, user_ns: u.user_ns, sys_ns: u.sys_ns, minor_faults: u.minor_faults, major_faults: u.major_faults, voluntary_csw: u.voluntary_csw, involuntary_csw: u.involuntary_csw, exit_code: u.exit_code, page_faults: u.page_faults, predecessor: None, hw: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable }
}

#[test]
fn windows_usage_reports_total_page_faults_and_marks_the_minor_major_split_and_context_switches_unavailable() {
rt::testing::check(|| {
let u: ReapedUsage = win_reaped_usage(0, 4096, 1, 2, Some(77));
assert!(u.page_faults == Some(77));
assert!(matches!(u.minor_faults, None) && matches!(u.major_faults, None));
assert!(matches!(u.voluntary_csw, None) && matches!(u.involuntary_csw, None));
// Both job and process queries failing leaves the total unavailable too, not a fake 0.
assert!(matches!(win_reaped_usage(0, 0, 0, 0, None).page_faults, None));
assert!(matches!(empty_reaped_usage().minor_faults, None) && matches!(empty_reaped_usage().page_faults, None));
let samples: Vec<Sample> = vec![win_like_sample(0, Some(70)), win_like_sample(1, Some(90)), win_like_sample(2, Some(77))];
let (ts, rs, _) = summarize_samples(&samples, 0, RunOrigin::Live);
assert!(rs.page_faults_median == Some(77));
assert!(matches!(rs.minor_faults_median, None) && matches!(rs.major_faults_median, None));
assert!(matches!(rs.voluntary_csw_median, None) && matches!(rs.involuntary_csw_median, None));
// One sample without a total makes the median unavailable rather than skewing it.
let (_, rs_mixed, _) = summarize_samples(&vec![win_like_sample(0, Some(70)), win_like_sample(1, None)], 0, RunOrigin::Live);
assert!(matches!(rs_mixed.page_faults_median, None));
let (_, rs_empty, _) = summarize_samples(&Vec::new(), 0, RunOrigin::Live);
assert!(matches!(rs_empty.minor_faults_median, None) && matches!(rs_empty.page_faults_median, None));
let par: ParityRecord = ParityRecord { checked: false, status: Str::lit("SKIPPED"), matches_baseline: true, exit_code: 0, stdout_bytes: 0, stdout_blake3: Str::new(), sorted: false, reason: Str::new(), parity_hash: None, digest: None };
let rep: SuiteReport = SuiteReport { schema: Str::from(SCHEMA_V1), version: Str::from(VERSION), host: HostInfo { os: Str::lit("Windows"), kernel: Str::lit("10.0"), arch: Str::lit("x86_64"), cpu: Str::lit("Test"), cores: 4, load_1m: None, loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, cpu_governor: None, smt_active: None, thp: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) }, config: ConfigSummary { warmup: 0, runs: 3, order: Str::lit("ABBA"), seed: None, shell: Str::lit("none"), verify: false, verify_sort: false, ignore_failure: false, cwd: None, stdin_file: None, hw: false, max_load: None, locked: false, pinned_cpu: None, parity_hash: None, isa_mode: None, isa_deps: None, tier: None, cpu_target: None, bytes: None, strict_hw_mux: None, ingested_jsonl: None }, parity_checked: false, parity_ok: true, results: vec![CommandReport { index: 0, name: Str::lit("w"), command: Str::lit("w"), is_baseline: true, disqualified: false, parity: par, binary: None, stats: ts, resources: rs.clone(), speedup: None, welch: None, warnings: Vec::new(), samples, samples_s: vec![0.01, 0.01, 0.01], hw: None, bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None }], comparison: None, caveats: Vec::new(), hw_mux_min_pct: None, hw_mux_status: HwMuxStatus::Unavailable, publication_tier: Str::lit("exploratory"), tier_reasons: Vec::new(), notes: Vec::new() };
let term: Str = render_terminal(&rep, false, false);
assert!(term.contains("faults 77 total (min/maj n/a) · csw n/a"));
assert!(!term.contains(" maj ") && !term.contains("0 vol"));
let js: Str = render_json(&rep);
assert!(js.contains("\"minor_faults_median\": null") && js.contains("\"involuntary_csw_median\": null"));
assert!(js.contains("\"page_faults_median\": 77") && js.contains("\"page_faults\": 70"));
let decoded: SuiteReport = rt::json::decode::<SuiteReport>(&js)?;
assert!(decoded == rep);
let unix_rs: ResourceStats = ResourceStats { minor_faults_median: Some(5), major_faults_median: Some(0), voluntary_csw_median: Some(0), involuntary_csw_median: Some(3), page_faults_median: Some(5), ..rs.clone() };
assert_eq!(&*fmt_os_counters(&unix_rs), "faults 5 min / 0 maj · csw 0 vol / 3 invol");
let partial_min_total: ResourceStats = ResourceStats { minor_faults_median: Some(10), major_faults_median: None, page_faults_median: Some(12), ..rs.clone() };
assert_eq!(&*fmt_os_counters(&partial_min_total), "faults 12 total (10 min / n/a maj) · csw n/a");
let partial_maj_total: ResourceStats = ResourceStats { minor_faults_median: None, major_faults_median: Some(2), page_faults_median: Some(12), ..rs.clone() };
assert_eq!(&*fmt_os_counters(&partial_maj_total), "faults 12 total (n/a min / 2 maj) · csw n/a");
let partial_min_only: ResourceStats = ResourceStats { minor_faults_median: Some(10), major_faults_median: None, page_faults_median: None, ..rs.clone() };
assert_eq!(&*fmt_os_counters(&partial_min_only), "faults 10 min / n/a maj · csw n/a");
let partial_maj_only: ResourceStats = ResourceStats { minor_faults_median: None, major_faults_median: Some(2), page_faults_median: None, ..rs.clone() };
assert_eq!(&*fmt_os_counters(&partial_maj_only), "faults n/a min / 2 maj · csw n/a");
let csw_vol_only: ResourceStats = ResourceStats { page_faults_median: None, voluntary_csw_median: Some(4), involuntary_csw_median: None, ..rs.clone() };
assert_eq!(&*fmt_os_counters(&csw_vol_only), "faults n/a · csw 4 vol / n/a invol");
let csw_invol_only: ResourceStats = ResourceStats { page_faults_median: None, voluntary_csw_median: None, involuntary_csw_median: Some(6), ..rs.clone() };
assert_eq!(&*fmt_os_counters(&csw_invol_only), "faults n/a · csw n/a vol / 6 invol");
let none_rs: ResourceStats = ResourceStats { page_faults_median: None, ..rs };
assert_eq!(&*fmt_os_counters(&none_rs), "faults n/a · csw n/a");
Ok(())
});
}

#[test]
fn bbench_v1_samples_saved_before_page_faults_existed_still_decode_with_measured_counters() {
rt::testing::check(|| {
let legacy: Str = Str::lit("{\"round\":0,\"seq\":0,\"wall_ns\":5,\"peak_rss_bytes\":0,\"user_ns\":0,\"sys_ns\":0,\"minor_faults\":3,\"major_faults\":1,\"voluntary_csw\":2,\"involuntary_csw\":0,\"exit_code\":0}");
let s: Sample = rt::json::decode::<Sample>(&legacy)?;
assert!(s.minor_faults == Some(3) && s.major_faults == Some(1));
assert!(s.voluntary_csw == Some(2) && s.involuntary_csw == Some(0));
assert!(matches!(s.page_faults, None));
let jsonl: Str = Str::lit("{\"name\":\"a\",\"wall_ns\":100}\n");
let Ok(b) = parse_ingest_jsonl(&jsonl, "t.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
let ingested = &b.groups[0].samples[0];
assert!(matches!(ingested.minor_faults, None) && matches!(ingested.voluntary_csw, None) && matches!(ingested.page_faults, None));
let legacy_rs: Str = Str::lit("{\"peak_rss_median_bytes\":4096,\"peak_rss_kib\":4.0,\"peak_rss_mib\":0.0,\"peak_rss_min_bytes\":4096,\"peak_rss_max_bytes\":4096,\"max_rss_kb\":4.0,\"user_median_ms\":1.5,\"sys_median_ms\":0.5,\"minor_faults_median\":3,\"major_faults_median\":1,\"voluntary_csw_median\":2,\"involuntary_csw_median\":0}");
let r: ResourceStats = rt::json::decode::<ResourceStats>(&legacy_rs)?;
assert!(r.minor_faults_median == Some(3) && r.major_faults_median == Some(1));
assert!(r.voluntary_csw_median == Some(2) && r.involuntary_csw_median == Some(0));
assert!(matches!(r.page_faults_median, None));
assert_eq!(&*fmt_os_counters(&r), "faults 3 min / 1 maj · csw 2 vol / 0 invol");
Ok(())
});
}

/// 12-bit call count per probe so exact equality checks both which APIs ran and that none ran twice.
pub(crate) const WIN_USAGE_EXIT: u64 = 1;

pub(crate) const WIN_USAGE_ACCT: u64 = 1u64 << 12;

pub(crate) const WIN_USAGE_EXT: u64 = 1u64 << 24;

pub(crate) const WIN_USAGE_TIMES: u64 = 1u64 << 36;

pub(crate) const WIN_USAGE_MEM: u64 = 1u64 << 48;

#[derive(Clone, Debug)]
pub(crate) struct FakeWinUsageConfig {
pub exit_ok: bool,
pub exit_value: u32,
pub acct_ok: bool,
pub acct_faults: u32,
pub acct_user: i64,
pub acct_kernel: i64,
pub ext_ok: bool,
pub ext_job_peak: u64,
pub ext_proc_peak: u64,
pub times_ok: bool,
pub times_user: u32,
pub times_kernel: u32,
pub mem_ok: bool,
pub mem_peak: u64,
pub mem_faults: u32,
}

pub struct FakeWinUsage {
cfg: FakeWinUsageConfig,
expect_job: u64,
expect_proc: u64,
called: std::sync::Arc<Atomic<u64>>,
}
impl FakeWinUsage {
pub fn provide(cfg: FakeWinUsageConfig, expect_job: u64, expect_proc: u64, called: std::sync::Arc<Atomic<u64>>) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { cfg, expect_job, expect_proc, called });
WIN_USAGE_SYS.provide(layer)
}
}
impl WinUsageSys for FakeWinUsage {
fn get_exit_code_process(&self, h: u64, code: &mut WinU32Out) -> i32 {
assert_eq!(h, self.expect_proc);
let _ = rt::sync::with(&self.called, |a: &Atomic<u64>| {
let _ = a.fetch_add(WIN_USAGE_EXIT, rt::sync::Ordering::Relaxed);
});
if !self.cfg.exit_ok {
return 0;
}
code.value = self.cfg.exit_value;
1
}
fn query_job_accounting(&self, job: u64, info_class: u32, info: &mut WinJobBasicAccountingInfo, info_len: u32, ret_len: &mut WinU32Out) -> i32 {
assert_eq!(job, self.expect_job);
let _ = rt::sync::with(&self.called, |a: &Atomic<u64>| {
let _ = a.fetch_add(WIN_USAGE_ACCT, rt::sync::Ordering::Relaxed);
});
assert!(info_class == WIN_JOB_BASIC_ACCOUNTING_INFO_CLASS && info_len == 48);
if !self.cfg.acct_ok {
return 0;
}
info.total_user_time = self.cfg.acct_user;
info.total_kernel_time = self.cfg.acct_kernel;
info.total_page_fault_count = self.cfg.acct_faults;
ret_len.value = 48;
1
}
fn query_job_extended(&self, job: u64, info_class: u32, info: &mut WinJobExtendedLimitInfo, info_len: u32, ret_len: &mut WinU32Out) -> i32 {
assert_eq!(job, self.expect_job);
let _ = rt::sync::with(&self.called, |a: &Atomic<u64>| {
let _ = a.fetch_add(WIN_USAGE_EXT, rt::sync::Ordering::Relaxed);
});
assert!(info_class == WIN_JOB_EXTENDED_LIMIT_INFO_CLASS && info_len == 144);
if !self.cfg.ext_ok {
return 0;
}
info.words[16] = self.cfg.ext_proc_peak;
info.words[17] = self.cfg.ext_job_peak;
ret_len.value = 144;
1
}
fn get_process_times(&self, h: u64, creation: &mut WinFileTime, exit_ft: &mut WinFileTime, kernel: &mut WinFileTime, user: &mut WinFileTime) -> i32 {
assert_eq!(h, self.expect_proc);
let _ = rt::sync::with(&self.called, |a: &Atomic<u64>| {
let _ = a.fetch_add(WIN_USAGE_TIMES, rt::sync::Ordering::Relaxed);
});
if !self.cfg.times_ok {
return 0;
}
*creation = WinFileTime { low: 0, high: 0 };
*exit_ft = WinFileTime { low: 0, high: 0 };
*kernel = WinFileTime { low: self.cfg.times_kernel, high: 0 };
*user = WinFileTime { low: self.cfg.times_user, high: 0 };
1
}
fn get_process_memory_info(&self, h: u64, counters: &mut WinProcessMemoryCounters, cb: u32) -> i32 {
assert_eq!(h, self.expect_proc);
let _ = rt::sync::with(&self.called, |a: &Atomic<u64>| {
let _ = a.fetch_add(WIN_USAGE_MEM, rt::sync::Ordering::Relaxed);
});
assert!(cb == 72 && counters.cb == 72);
if !self.cfg.mem_ok {
return 0;
}
counters.peak_working_set_size = self.cfg.mem_peak;
counters.page_fault_count = self.cfg.mem_faults;
1
}
}

pub(crate) fn run_fake_win_usage(cfg: &FakeWinUsageConfig, job: u64, h_proc: u64) -> (ReapedUsage, u64) {
let called: std::sync::Arc<Atomic<u64>> = std::sync::Arc::new(rt::Atomic::new(0));
let mut called_scope = Scoped::new(called, drop);
let called = &mut *called_scope;
let u: ReapedUsage = {
let _layer_3 = FakeWinUsage::provide(cfg.clone(), job, h_proc, called.clone());

win_collect_usage_with(job, h_proc)
};
let mask: u64 = rt::sync::with(&called, |a: &Atomic<u64>| a.load(rt::sync::Ordering::Relaxed));
(u, mask)
}

#[test]
fn win_collect_usage_with_covers_job_accounting_zero_faults_and_process_fallbacks() {
rt::testing::check(|| {
let cfg1: FakeWinUsageConfig = FakeWinUsageConfig { exit_ok: true, exit_value: 7, acct_ok: true, acct_faults: 0, acct_user: 12, acct_kernel: 3, ext_ok: true, ext_job_peak: 8192, ext_proc_peak: 4096, times_ok: false, times_user: 0, times_kernel: 0, mem_ok: false, mem_peak: 0, mem_faults: 0 };
let (u1, mask1) = run_fake_win_usage(&cfg1, 123, 456);
assert_eq!(u1.exit_code, 7);
assert_eq!(u1.peak_rss_bytes, 8192);
assert!(u1.user_ns == 1200 && u1.sys_ns == 300);
assert!(u1.page_faults == Some(0));
assert_eq!(mask1, (WIN_USAGE_EXIT | WIN_USAGE_ACCT | WIN_USAGE_EXT));
let cfg2: FakeWinUsageConfig = FakeWinUsageConfig { acct_ok: true, ext_ok: true, ext_job_peak: 0, ext_proc_peak: 6144, exit_ok: false, exit_value: 0, acct_faults: 0, acct_user: 0, acct_kernel: 0, times_ok: false, times_user: 0, times_kernel: 0, mem_ok: false, mem_peak: 0, mem_faults: 0 };
let (u2, mask2) = run_fake_win_usage(&cfg2, 123, 456);
assert_eq!(u2.peak_rss_bytes, 6144);
assert_eq!(mask2, (WIN_USAGE_EXIT | WIN_USAGE_ACCT | WIN_USAGE_EXT));
let cfg3: FakeWinUsageConfig = FakeWinUsageConfig { acct_ok: true, acct_faults: 12, ext_ok: false, mem_ok: true, mem_peak: 9999, mem_faults: 555, exit_ok: false, exit_value: 0, acct_user: 0, acct_kernel: 0, ext_job_peak: 0, ext_proc_peak: 0, times_ok: false, times_user: 0, times_kernel: 0 };
let (u3, mask3) = run_fake_win_usage(&cfg3, 123, 456);
assert_eq!(mask3, (WIN_USAGE_EXIT | WIN_USAGE_ACCT | WIN_USAGE_EXT | WIN_USAGE_MEM));
assert_eq!(u3.peak_rss_bytes, 9999);
assert!(u3.page_faults == Some(12));
let cfg4: FakeWinUsageConfig = FakeWinUsageConfig { times_ok: true, times_user: 20, times_kernel: 5, mem_ok: true, mem_peak: 2048, mem_faults: 44, exit_ok: false, exit_value: 0, acct_ok: false, acct_faults: 0, acct_user: 0, acct_kernel: 0, ext_ok: false, ext_job_peak: 0, ext_proc_peak: 0 };
let (u4, mask4) = run_fake_win_usage(&cfg4, 0, 456);
assert_eq!(mask4, (WIN_USAGE_EXIT | WIN_USAGE_TIMES | WIN_USAGE_MEM));
assert!(u4.user_ns == 2000 && u4.sys_ns == 500);
assert_eq!(u4.peak_rss_bytes, 2048);
assert!(u4.page_faults == Some(44));
let cfg5: FakeWinUsageConfig = FakeWinUsageConfig { exit_ok: false, exit_value: 0, acct_ok: false, acct_faults: 0, acct_user: 0, acct_kernel: 0, ext_ok: false, ext_job_peak: 0, ext_proc_peak: 0, times_ok: false, times_user: 0, times_kernel: 0, mem_ok: false, mem_peak: 0, mem_faults: 0 };
let (u5, mask5) = run_fake_win_usage(&cfg5, 123, 456);
assert_eq!(u5.exit_code, -1);
assert!(u5.user_ns == 0 && u5.sys_ns == 0);
assert_eq!(u5.peak_rss_bytes, 0);
assert!(matches!(u5.page_faults, None));
assert!(matches!(u5.minor_faults, None) && matches!(u5.major_faults, None));
assert!(matches!(u5.voluntary_csw, None) && matches!(u5.involuntary_csw, None));
assert_eq!(mask5, (WIN_USAGE_EXIT | WIN_USAGE_ACCT | WIN_USAGE_EXT | WIN_USAGE_TIMES | WIN_USAGE_MEM));
let cfg6: FakeWinUsageConfig = FakeWinUsageConfig { acct_ok: true, acct_faults: 9, ext_ok: true, ext_job_peak: 0, ext_proc_peak: 0, mem_ok: true, mem_peak: 3072, mem_faults: 777, exit_ok: false, exit_value: 0, acct_user: 0, acct_kernel: 0, times_ok: false, times_user: 0, times_kernel: 0 };
let (u6, mask6) = run_fake_win_usage(&cfg6, 123, 456);
assert_eq!(u6.peak_rss_bytes, 3072);
assert!(u6.page_faults == Some(9));
assert_eq!(mask6, (WIN_USAGE_EXIT | WIN_USAGE_ACCT | WIN_USAGE_EXT | WIN_USAGE_MEM));
let cfg7: FakeWinUsageConfig = FakeWinUsageConfig { acct_ok: false, ext_ok: true, ext_job_peak: 8192, times_ok: true, times_user: 4, times_kernel: 1, mem_ok: true, mem_peak: 4096, mem_faults: 33, exit_ok: false, exit_value: 0, acct_faults: 0, acct_user: 0, acct_kernel: 0, ext_proc_peak: 0 };
let (u7, mask7) = run_fake_win_usage(&cfg7, 123, 456);
assert_eq!(mask7, (WIN_USAGE_EXIT | WIN_USAGE_ACCT | WIN_USAGE_EXT | WIN_USAGE_TIMES | WIN_USAGE_MEM));
assert_eq!(u7.peak_rss_bytes, 8192);
assert!(u7.page_faults == Some(33));
assert!(u7.user_ns == 400 && u7.sys_ns == 100);
Ok(())
});
}

#[test]
fn abba_sequential_and_random_schedules_balance_thermal_drift_and_preserve_round_robin_fairness() {
rt::testing::check(|| {
// 2 commands, 4 runs -> A, B, B, A, A, B, B, A
let abba2: Vec<ScheduleSlot> = build_schedule(2, 4, Order::Abba, 1);
let cmds2: Vec<u64> = abba2.iter().map(|&s| s.cmd_index).collect::<Vec<_>>();
assert!(cmds2 == vec![0, 1, 1, 0, 0, 1, 1, 0]);
let mut sum_pos0: u64 = 0;
let mut sum_pos1: u64 = 0;
for pos in 0..abba2.len() as u64 {
if abba2[pos as usize].cmd_index == 0 {
sum_pos0 += pos;
} else {
sum_pos1 += pos;
}
}
assert_eq!(sum_pos0, sum_pos1);
// 3 commands, 2 runs -> A, B, C, C, B, A (all mean positions equal!)
let abba3: Vec<ScheduleSlot> = build_schedule(3, 2, Order::Abba, 1);
assert!(abba3.iter().map(|&s| s.cmd_index).collect::<Vec<_>>() == vec![0, 1, 2, 2, 1, 0]);
// Sequential: A, A, A, B, B, B
let seq2: Vec<ScheduleSlot> = build_schedule(2, 3, Order::Sequential, 1);
assert!(seq2.iter().map(|&s| s.cmd_index).collect::<Vec<_>>() == vec![0, 0, 0, 1, 1, 1]);
// Random: every round of K slots contains every command 0..K exactly once, and seed replays
let r1: Vec<ScheduleSlot> = build_schedule(4, 6, Order::Random, 42);
let r2: Vec<ScheduleSlot> = build_schedule(4, 6, Order::Random, 42);
let r3: Vec<ScheduleSlot> = build_schedule(4, 6, Order::Random, 9999);
assert!(r1 == r2);
assert!(r1 != r3);
for round in 0u64..6 {
let mut seen: Vec<bool> = vec![false; 4];
for k in 0u64..4 {
let slot: ScheduleSlot = r1[(round * 4 + k) as usize];
assert_eq!(slot.round, round);
seen[slot.cmd_index as usize] = true;
}
assert!(seen == vec![true, true, true, true]);
}
Ok(())
});
}

#[test]
fn sorted_line_blake3_canonicalizer_matches_raw_blake3_when_sorted_and_catches_newline_or_content_drift() {
rt::testing::check(|| {
let hs = |raw| rt::enc::hex_32(hash_sorted_lines_with(raw, ParityHash::Blake3));
assert_eq!(&*hs(b""), &*rt::enc::hex_32(rt::hash::blake3(b"")));
assert_eq!(&*hs(b"\n"), &*rt::enc::hex_32(rt::hash::blake3(b"\n")));
assert_eq!(&*hs(b"\n\n"), &*rt::enc::hex_32(rt::hash::blake3(b"\n\n")));
assert_eq!(&*hs(b"alpha\nbeta\ngamma\n"), &*rt::enc::hex_32(rt::hash::blake3(b"alpha\nbeta\ngamma\n")));
assert_eq!(&*hs(b"gamma\nalpha\nbeta\n"), &*hs(b"beta\ngamma\nalpha\n"));
assert_eq!(&*hs(b"b\na"), &*hs(b"a\nb"));
assert!(hs(b"a\nb") != hs(b"a\nb\n"));
let base_cap: RawParityCapture = RawParityCapture { exit_code: 0, stdout_bytes: 6, digest: rt::hash::blake3(b"hello\n") };
let same_cap: RawParityCapture = RawParityCapture { exit_code: 0, stdout_bytes: 6, digest: rt::hash::blake3(b"hello\n") };
let diff_txt: RawParityCapture = RawParityCapture { exit_code: 0, stdout_bytes: 6, digest: rt::hash::blake3(b"world\n") };
let diff_len: RawParityCapture = RawParityCapture { exit_code: 0, stdout_bytes: 5, digest: rt::hash::blake3(b"hello") };
let diff_code: RawParityCapture = RawParityCapture { exit_code: 1, stdout_bytes: 6, digest: rt::hash::blake3(b"hello\n") };
let p_ok: ParityRecord = judge_candidate_parity_with(base_cap, same_cap, VerifyOrder::Raw, ParityHash::Blake3);
assert!(p_ok.matches_baseline && p_ok.status == "PASS" && p_ok.reason == "");
let p_txt: ParityRecord = judge_candidate_parity_with(base_cap, diff_txt, VerifyOrder::Raw, ParityHash::Blake3);
assert!(!p_txt.matches_baseline && p_txt.status == "DIFFER" && p_txt.reason.contains("BLAKE3"));
let p_len: ParityRecord = judge_candidate_parity_with(base_cap, diff_len, VerifyOrder::Raw, ParityHash::Blake3);
assert!(!p_len.matches_baseline && p_len.status == "DIFFER" && p_len.reason.contains("5 B != baseline 6 B"));
let p_code: ParityRecord = judge_candidate_parity_with(base_cap, diff_code, VerifyOrder::Raw, ParityHash::Blake3);
assert!(!p_code.matches_baseline && p_code.status == "DIFFER" && p_code.reason.contains("exit 1 != baseline 0"));
Ok(())
});
}

#[test]
fn pure_blood_binary_inspector_parses_elf64_dynamic_static_mach_o_64_and_shebang_scripts() {
rt::testing::check(|| {
// Build a synthetic 704-byte ELF64 x86_64 dynamic binary with PT_INTERP, SHT_DYNAMIC (DT_NEEDED),
// .text (128 B), .symtab (64 B), and .debug_info (96 B)
let mut elf: Bytes = vec![0; 704];
elf[0] = 0x7f;
elf[1] = b'E';
elf[2] = b'L';
elf[3] = b'F';
elf[4] = 2;
elf[5] = 1;
elf[6] = 1;
store_u16_le(&mut elf, 16, 3); // ET_DYN
store_u16_le(&mut elf, 18, 62); // EM_X86_64
store_u64_le(&mut elf, 32, 64); // e_phoff = 64
store_u64_le(&mut elf, 40, 256); // e_shoff = 256
store_u16_le(&mut elf, 54, 56); // e_phentsize = 56
store_u16_le(&mut elf, 56, 2); // e_phnum = 2 (PT_INTERP + PT_DYNAMIC)
store_u16_le(&mut elf, 58, 64); // e_shentsize = 64
store_u16_le(&mut elf, 60, 6); // e_shnum = 6
store_u16_le(&mut elf, 62, 1); // e_shstrndx = 1
// Program headers at 64 and 120
store_u32_le(&mut elf, 64, 3); // PT_INTERP
store_u32_le(&mut elf, 120, 2); // PT_DYNAMIC
// Strings table at 180..246: "\0.shstrtab\0.text\0.dynstr\0.dynamic\0.debug_info\0libc.so.6\0libm.so.6\0"
let strtab_raw: [u8; 66] = *b"\x00.shstrtab\x00.text\x00.dynstr\x00.dynamic\x00.debug_info\x00libc.so.6\x00libm.so.6\x00";
copy_bytes(&mut elf, 180, &strtab_raw, 0, 66);
// Section 1 (.shstrtab & .dynstr shared at 180, len 66): sh at 256 + 64 = 320
store_u32_le(&mut elf, 320, 1);
store_u32_le(&mut elf, 324, 3);
store_u64_le(&mut elf, 344, 180);
store_u64_le(&mut elf, 352, 66);
// Section 2 (.text, name off 11): SHT_PROGBITS=1, flags=6, size=128 -> sh at 256 + 128 = 384
store_u32_le(&mut elf, 384, 11);
store_u32_le(&mut elf, 388, 1);
store_u64_le(&mut elf, 392, 6);
store_u64_le(&mut elf, 416, 128);
// Section 3 (.symtab): SHT_SYMTAB=2, flags=0, size=64 -> sh at 256 + 192 = 448
store_u32_le(&mut elf, 452, 2);
store_u64_le(&mut elf, 480, 64);
// Section 4 (.debug_info, name off 34): SHT_PROGBITS=1, flags=0, size=96 -> sh at 256 + 256 = 512
store_u32_le(&mut elf, 512, 34);
store_u32_le(&mut elf, 516, 1);
store_u64_le(&mut elf, 544, 96);
// Section 5 (.dynamic, name off 25): SHT_DYNAMIC=6, off=640, size=48, link=1 -> sh at 256 + 320 = 576
// Dynamic entries at 640..688: DT_NEEDED ("libc.so.6"), DT_NEEDED ("libm.so.6"), DT_NULL
store_u64_le(&mut elf, 640, 1);
store_u64_le(&mut elf, 648, 46); // DT_NEEDED -> libc.so.6
store_u64_le(&mut elf, 656, 1);
store_u64_le(&mut elf, 664, 56); // DT_NEEDED -> libm.so.6
store_u64_le(&mut elf, 672, 0);
store_u64_le(&mut elf, 680, 0); // DT_NULL
store_u32_le(&mut elf, 576, 25);
store_u32_le(&mut elf, 580, 6);
store_u64_le(&mut elf, 584, 2);
store_u64_le(&mut elf, 600, 640);
store_u64_le(&mut elf, 608, 48);
store_u32_le(&mut elf, 616, 1);
let m_elf: BinaryMeta = inspect_binary_bytes("/usr/bin/demo", &elf);
assert_eq!(&*m_elf.format, "ELF64");
assert_eq!(&*m_elf.arch, "x86_64");
assert_eq!(&*m_elf.linkage, "dynamic");
assert!(m_elf.needed_libs == vec![Str::lit("libc.so.6"), Str::lit("libm.so.6")]);
assert_eq!(m_elf.text_bytes, 128);
assert_eq!(m_elf.debug_bytes, 96);
assert_eq!(m_elf.file_bytes, 704);
assert_eq!(m_elf.stripped_bytes, 704 - (64 + 96));
assert!(!m_elf.is_stripped);
// An SHT_SYMTAB section named .debug_info stays excluded from debug_bytes.
let mut elf_sym_dbg: Bytes = vec![0; 704];
copy_bytes(&mut elf_sym_dbg, 0, &elf, 0, 704);
store_u32_le(&mut elf_sym_dbg, 448, 34); // section 3 (SHT_SYMTAB) sh_name -> ".debug_info"
let m_elf_sym_dbg: BinaryMeta = inspect_binary_bytes("/usr/bin/demo_sym_dbg", &elf_sym_dbg);
assert!(!m_elf_sym_dbg.is_stripped);
assert_eq!(m_elf_sym_dbg.stripped_bytes, 704 - (64 + 96));
assert_eq!(m_elf_sym_dbg.debug_bytes, 96);
// SHT_DYNSYM (11) named .debug_info is also a symbol table and stays out of debug_bytes.
store_u32_le(&mut elf_sym_dbg, 452, 11);
let m_elf_dynsym_dbg: BinaryMeta = inspect_binary_bytes("/usr/bin/demo", &elf_sym_dbg);
assert!(m_elf_dynsym_dbg.debug_bytes == 96 && m_elf_dynsym_dbg.stripped_bytes == 704 - 96);
// Static stripped ELF64
let mut elf_st: Bytes = vec![0; 128];
elf_st[0] = 0x7f;
elf_st[1] = b'E';
elf_st[2] = b'L';
elf_st[3] = b'F';
elf_st[4] = 2;
elf_st[5] = 1;
elf_st[6] = 1;
store_u16_le(&mut elf_st, 16, 2);
store_u16_le(&mut elf_st, 18, 183);
let m_st: BinaryMeta = inspect_binary_bytes("./static_tool", &elf_st);
assert!(m_st.arch == "aarch64" && m_st.linkage == "static" && m_st.is_stripped && m_st.stripped_bytes == 128 && m_st.debug_bytes == 0);
// Synthetic Mach-O 64 arm64 with __TEXT,__text (256 B), LC_SYMTAB (2 syms * 16 + 48 str = 80 B), LC_LOAD_DYLIB
let mut mo: Bytes = vec![0; 320];
store_u32_le(&mut mo, 0, 0xfeed_facf);
store_u32_le(&mut mo, 4, 0x0100_000c); // CPU_TYPE_ARM64
store_u32_le(&mut mo, 16, 3); // ncmds = 3
store_u32_le(&mut mo, 20, 232); // sizeofcmds = 152 + 24 + 56
// Cmd 0 at 32: LC_SEGMENT_64 (0x19), size = 72 + 80 = 152 (32..184), nsects = 1
store_u32_le(&mut mo, 32, 0x19);
store_u32_le(&mut mo, 36, 152);
store_u32_le(&mut mo, 96, 1);
copy_bytes(&mut mo, 104, b"__text", 0, 6);
copy_bytes(&mut mo, 120, b"__TEXT", 0, 6);
store_u64_le(&mut mo, 144, 256); // sect size = 256
// Cmd 1 at 184: LC_SYMTAB (0x02), size = 24 (184..208), nsyms = 2, strsize = 48 -> drop 80
store_u32_le(&mut mo, 184, 0x02);
store_u32_le(&mut mo, 188, 24);
store_u32_le(&mut mo, 196, 2);
store_u32_le(&mut mo, 204, 48);
// Cmd 2 at 208: LC_LOAD_DYLIB (0x0c), size = 56 (208..264), name_off = 24 -> "/usr/lib/libSystem.B.dylib\0"
store_u32_le(&mut mo, 208, 0x0c);
store_u32_le(&mut mo, 212, 56);
store_u32_le(&mut mo, 216, 24);
copy_bytes(&mut mo, 232, b"/usr/lib/libSystem.B.dylib\x00", 0, 27);
let m_mo: BinaryMeta = inspect_binary_bytes("/bin/mac_tool", &mo);
assert!(m_mo.format == "Mach-O 64" && m_mo.arch == "aarch64" && m_mo.linkage == "dynamic");
assert!(m_mo.text_bytes == 256 && m_mo.debug_bytes == 0 && m_mo.stripped_bytes == 320 - 80 && !m_mo.is_stripped);
assert!(m_mo.needed_libs == vec![Str::lit("libSystem.B.dylib")]);
// Truncated ELF64 and malformed Mach-O 64 report "unknown" linkage rather than "static".
let elf_view = &elf[..];
let m_elf_trunc: BinaryMeta = inspect_binary_bytes("/usr/bin/trunc", &elf_view[..639]);
assert!(m_elf_trunc.format == "ELF64" && m_elf_trunc.arch == "x86_64" && m_elf_trunc.linkage == "unknown" && m_elf_trunc.text_bytes == 0);
store_u32_le(&mut mo, 96, 99); // overstated nsects inside LC_SEGMENT_64
let m_mo_bad: BinaryMeta = inspect_binary_bytes("/bin/bad_mac", &mo);
assert!(m_mo_bad.format == "Mach-O 64" && m_mo_bad.arch == "aarch64" && m_mo_bad.linkage == "unknown" && m_mo_bad.text_bytes == 0);
// Shebang script
let m_sh: BinaryMeta = inspect_binary_bytes("./run.sh", b"#!/bin/sh\necho ok\n");
assert!(m_sh.format == "script" && m_sh.linkage == "script" && m_sh.debug_bytes == 0 && m_sh.needed_libs == vec![Str::lit("/bin/sh")]);
// BinaryMeta JSON round-trip preserves debug_bytes; omitting it decodes to 0.
let elf_json: Str = rt::json::encode::<BinaryMeta>(&m_elf);
assert!(elf_json.contains("\"debug_bytes\":96"));
let elf_rt: BinaryMeta = rt::json::decode::<BinaryMeta>(&elf_json)?;
assert!(elf_rt == m_elf && elf_rt.debug_bytes == 96);
let legacy_bm: Str = Str::from(r#"{"path":"/x","format":"ELF64","arch":"x86_64","file_bytes":100,"stripped_bytes":100,"text_bytes":50,"is_stripped":true,"linkage":"static","needed_libs":[]}"#);
let decoded_bm: BinaryMeta = rt::json::decode::<BinaryMeta>(&legacy_bm)?;
assert_eq!(decoded_bm.debug_bytes, 0);
Ok(())
});
}

#[test]
fn cli_parser_argv_splitter_and_env_merger_handle_flags_negations_quotes_and_errors() {
rt::testing::check(|| {
// POSIX flavor regression tests
assert!(split_argv("./tool 'hello world' \"a\\\"b\" \"\" c\\ d", PathFlavor::Posix) == Ok(vec![Str::lit("./tool"), Str::lit("hello world"), Str::lit("a\"b"), Str::new(), Str::lit("c d")]));
assert!(split_argv("   ", PathFlavor::Posix).is_err());
assert!(split_argv("'unterminated", PathFlavor::Posix).is_err());
assert!(split_argv("trailing\\", PathFlavor::Posix).is_err());
// Host-flavor delegation on flavor-neutral inputs
assert!(split_argv("tool --flag \"hello world\"", rt::path::host_flavor()) == Ok(vec![Str::lit("tool"), Str::lit("--flag"), Str::lit("hello world")]));
assert!(split_argv("   ", rt::path::host_flavor()).is_err());
assert!(split_argv("\"unterminated", rt::path::host_flavor()).is_err());
assert!(has_unquoted_shell_meta("cat a | wc -l"));
assert!(!has_unquoted_shell_meta("./tool 'a | b' \"c > d\""));
// Default 2-command parse enables verify automatically + ABBA + direct shell
let o2: BenchOptions = parse_cli(&vec![Str::lit("-n"), Str::lit("base"), Str::lit("/bin/true"), Str::lit("-n"), Str::lit("cand"), Str::lit("/bin/echo hi")])?;
assert!(o2.warmup == 3 && effective_runs(&o2) == 10 && matches!(o2.order, Order::Abba) && matches!(o2.shell, ShellMode::Direct));
assert!(verify_active(o2.verify, o2.commands.len() as u64));
assert!(o2.commands[0].label == "base" && o2.commands[1].label == "cand");
assert!(o2.commands[1].argv == vec![Str::lit("/bin/echo"), Str::lit("hi")]);
// Single command defaults verify off unless --verify or --verify-sort is given
let o1: BenchOptions = parse_cli(&vec![Str::lit("/bin/true")])?;
assert!(!verify_active(o1.verify, o1.commands.len() as u64));
let o1v: BenchOptions = parse_cli(&vec![Str::lit("--verify-sort"), Str::lit("/bin/true")])?;
assert!(verify_active(o1v.verify, o1v.commands.len() as u64) && matches!(o1v.verify_order, VerifyOrder::SortedLines));
// --no-verify overrides default on 2 commands; --shell sh wraps sh -c; -N after --shell sh restores Direct
let onv: BenchOptions = parse_cli(&vec![Str::lit("--no-verify"), Str::lit("--shell"), Str::lit("sh"), Str::lit("--order"), Str::lit("random"), Str::lit("--seed"), Str::lit("77"), Str::lit("-w"), Str::lit("1"), Str::lit("-r"), Str::lit("4"), Str::lit("echo a | cat"), Str::lit("echo b | cat")])?;
assert!(!verify_active(onv.verify, 2) && matches!(onv.order, Order::Random) && onv.seed == Some(77));
assert!(onv.commands[0].argv == vec![Str::lit("sh"), Str::lit("-c"), Str::lit("echo a | cat")]);
let o_back_direct: BenchOptions = parse_cli(&vec![Str::lit("--shell"), Str::lit("sh"), Str::lit("-N"), Str::lit("/bin/true")])?;
assert!(matches!(o_back_direct.shell, ShellMode::Direct));
// Env overlay replaces existing and appends new
let merged: Vec<Str> = merge_env(&vec![Str::lit("PATH=/bin"), Str::lit("FOO=old")], &vec![Str::lit("FOO=new"), Str::lit("BAR=1")]);
assert!(merged == vec![Str::lit("PATH=/bin"), Str::lit("FOO=new"), Str::lit("BAR=1")]);
// Invalid invocations rejected cleanly
assert!((match 'try_7: {
let _ = match parse_cli(&Vec::new()) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_8: {
let _ = match parse_cli(&vec![Str::lit("--runs"), Str::lit("0"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_9: {
let _ = match parse_cli(&vec![Str::lit("--order"), Str::lit("bogus"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_10: {
let _ = match parse_cli(&vec![Str::lit("--env"), Str::lit("NO_EQUALS"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_11: {
let _ = match parse_cli(&vec![Str::lit("-n"), Str::lit("a"), Str::lit("-n"), Str::lit("b"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_12: {
let _ = match parse_cli(&vec![Str::lit("--help")]) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Help(..)) && u.message.contains("--verify"), }));
assert!((match 'try_13: {
let _ = match parse_cli(&vec![Str::lit("--version")]) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Version) && u.message.contains(concat!("hbench ", env!("CARGO_PKG_VERSION"))), }));
Ok(())
});
}

#[test]
fn markdown_and_pretty_json_renderers_include_parity_disqualification_badges_and_round_trip_suitereport() {
rt::testing::check(|| {
let s0: Sample = mk_sample(0, 10_000_000, 1_048_576, 4_000_000, 1_000_000);
let (ts, rs, _) = summarize_samples(&vec![s0.clone()], 1, RunOrigin::Live);
let rep: SuiteReport = SuiteReport { schema: Str::from(SCHEMA_V1), version: Str::from(VERSION), host: HostInfo { os: Str::lit("Linux"), kernel: Str::lit("6.12.0"), arch: Str::lit("x86_64"), cpu: Str::lit("Test Zen4"), cores: 16, load_1m: None, loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, cpu_governor: None, smt_active: None, thp: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) }, config: ConfigSummary { warmup: 1, runs: 3, order: Str::lit("ABBA"), seed: None, shell: Str::lit("none"), verify: true, verify_sort: false, ignore_failure: false, cwd: None, stdin_file: None, hw: false, max_load: None, locked: false, pinned_cpu: None, parity_hash: None, isa_mode: None, isa_deps: None, tier: None, cpu_target: None, bytes: None, strict_hw_mux: None, ingested_jsonl: None }, parity_checked: true, parity_ok: false, results: vec![CommandReport { index: 0, name: Str::lit("baseline"), command: Str::lit("/bin/echo ok"), is_baseline: true, disqualified: false, parity: ParityRecord { checked: true, status: Str::lit("BASELINE"), matches_baseline: true, exit_code: 0, stdout_bytes: 3, stdout_blake3: Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"), sorted: false, reason: Str::new(), parity_hash: None, digest: None }, binary: None, stats: ts, resources: rs.clone(), speedup: None, welch: None, warnings: Vec::new(), samples: vec![s0.clone()], samples_s: vec![0.01], hw: None, bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None }, CommandReport { index: 1, name: Str::lit("broken-fast"), command: Str::lit("/bin/true"), is_baseline: false, disqualified: true, parity: ParityRecord { checked: true, status: Str::lit("DIFFER"), matches_baseline: false, exit_code: 0, stdout_bytes: 0, stdout_blake3: Str::lit("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"), sorted: false, reason: Str::lit("stdout 0 B != baseline 3 B"), parity_hash: None, digest: None }, binary: None, stats: ts, resources: rs, speedup: None, welch: None, warnings: vec![Str::lit("DISQUALIFIED from speedup ratios: stdout 0 B != baseline 3 B")], samples: vec![s0], samples_s: vec![0.01], hw: None, bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None }], comparison: None, caveats: Vec::new(), hw_mux_min_pct: None, hw_mux_status: HwMuxStatus::Unavailable, publication_tier: Str::lit("exploratory"), tier_reasons: Vec::new(), notes: Vec::new() };
let md: Str = render_markdown(&rep);
assert!(md.contains("Test Zen4"));
assert!(md.contains("FAIL"));
assert!(md.contains("**DISQUALIFIED** (`DIFFER`)"));
let term: Str = render_terminal(&rep, false, false);
assert!(term.contains("DISQUALIFIED (DIFFER)"));
let js: Str = render_json(&rep);
assert!(js.contains("\n  \"schema\": \"bbench.v1\""));
assert!(js.ends_with("\n"));
let decoded: SuiteReport = rt::json::decode::<SuiteReport>(&js)?;
assert!(decoded == rep);
Ok(())
});
}

#[test]
fn e2e_subprocess_benchmark_verifies_parity_pass_abba_rusage_telemetry_binary_metadata_and_json_markdown_artifacts() {
rt::testing::check(|| {
{
let _layer_16 = rt::sys::SystemFs::provide();
let _layer_17 = rt::sys::SystemEnv::provide();
let _layer_18 = rt::sys::stdio::Null::provide();
let _layer_19 = rt::sys::SystemProcess::provide();
let _layer_20 = rt::sys::clock::Live::provide();
let _layer_21 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_e2e_ok")?;
let end_14__ = 'defer_14: {
let jpath: Str = rt::text(&[&dir, &"/out.json"]);
let mpath: Str = rt::text(&[&dir, &"/out.md"]);
let code: u8 = exec_words(&vec![Str::lit("--warmup"), Str::lit("1"), Str::lit("--runs"), Str::lit("4"), Str::lit("--order"), Str::lit("abba"), Str::lit("-n"), Str::lit("echo-a"), Str::lit("/bin/echo parity-payload-123"), Str::lit("-n"), Str::lit("echo-b"), Str::lit("sh -c 'printf \"parity-payload-123\\n\"'"), Str::lit("--json"), jpath.clone(), Str::lit("--markdown"), mpath.clone()]);
assert_eq!(code, 0);
let jtxt: Str = rt::sys::fs::read_text(&jpath).unwrap_or_default();
let mdtxt: Str = rt::sys::fs::read_text(&mpath).unwrap_or_default();
assert!(!jtxt.is_empty() && !mdtxt.is_empty());
assert!(mdtxt.contains("`PASS` (BLAKE3 stdout + exit verified)"));
let rep: SuiteReport = match rt::json::decode::<SuiteReport>(&jtxt) { Ok(v) => v, Err(e) => break 'defer_14 Err(e.into()) };
assert!(rep.parity_checked && rep.parity_ok);
assert_eq!(rep.results.len() as u64, 2);
assert_eq!(&*rep.results[0].parity.status, "BASELINE");
assert_eq!(&*rep.results[1].parity.status, "PASS");
assert_eq!(rep.results[0].parity.stdout_bytes, 19);
assert_eq!(&*rep.results[0].parity.stdout_blake3, &*rep.results[1].parity.stdout_blake3);
assert!(rep.results[0].stats.runs == 4 && rep.results[1].stats.runs == 4);
// Verify ABBA sequence indices: echo-a got seq [0, 3, 4, 7], echo-b got seq [1, 2, 5, 6]
assert!(rep.results[0].samples.iter().map(|s| s.seq).collect::<Vec<_>>() == vec![0, 3, 4, 7]);
assert!(rep.results[1].samples.iter().map(|s| s.seq).collect::<Vec<_>>() == vec![1, 2, 5, 6]);
assert!(rep.results[0].resources.minor_faults_median.is_some());
assert!(rep.results[0].resources.page_faults_median.is_some());
// Native rusage must report a real measured RSS or the documented Linux upper bound.
// Zero is not a measurement; validate the independent observations and rendered bound.
for row in &rep.results {
let rs = &row.resources;
let mut peaks: Vec<u64> = row.samples.iter().map(|sample| sample.peak_rss_bytes).collect();
peaks.sort_unstable();
assert_eq!(peaks.len(), 4);
assert_eq!(rs.peak_rss_min_bytes, peaks[0]);
assert_eq!(rs.peak_rss_max_bytes, peaks[3]);
let expected_median = if peaks[1] == 0 { 0 } else { peaks[1] + (peaks[2] - peaks[1]) / 2 };
assert_eq!(rs.peak_rss_median_bytes, expected_median);
let observed = peaks.iter().filter(|&&bytes| bytes != 0).count() as u64;
match &*rs.rss_method {
"wait4" => {
assert!(observed > 0);
assert_eq!(rs.rss_probe_samples, observed);
if observed < 4 {
assert!(cfg!(target_os = "linux") && rep.notes.iter().any(|n| n.starts_with("Peak RSS:")));
}
},
"ptrace_vmhwm" => {
assert!(cfg!(target_os = "linux"));
assert_eq!(observed, 4);
assert_eq!(rs.rss_probe_samples, 1);
assert_eq!(peaks[0], peaks[3]);
},
"mixed" => {
assert!(cfg!(target_os = "linux"));
assert_eq!(observed, 4);
assert!((2..=4).contains(&rs.rss_probe_samples));
},
"floored" => {
assert!(cfg!(target_os = "linux"));
assert_eq!(observed, 0);
assert_eq!(rs.rss_probe_samples, 0);
},
other => panic!("unexpected RSS method: {other}"),
}
if expected_median == 0 {
assert!(cfg!(target_os = "linux"));
assert!(matches!(rs.peak_rss_floor_bytes, Some(floor) if floor > 0));
assert!(rep.notes.iter().any(|n| n.starts_with("Peak RSS:")));
} else {
assert!(rs.peak_rss_floor_bytes.is_none());
}
let rss_cell = fmt_rss_cell(rs.peak_rss_median_bytes, rs.peak_rss_floor_bytes);
if expected_median == 0 {
assert!(rss_cell.starts_with("<= "));
}
let row_prefix = format!("| `{}` |", row.name);
let md_row = mdtxt.lines().find(|line| line.starts_with(&row_prefix)).expect("benchmark Markdown row");
assert!(md_row.contains(&format!("| {rss_cell} |")), "{md_row}");
}
assert!(rep.results[0].binary.is_some());
assert!(rep.results[1].speedup.is_some() && !rep.results[1].disqualified);
Ok(())
};
let _ = match 'try_15: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_14__
}
});
}

#[test]
fn e2e_subprocess_benchmark_flags_differ_disqualifies_mismatched_candidate_from_speedup_ratios_and_exits_1() {
rt::testing::check(|| {
{
let _layer_24 = rt::sys::SystemFs::provide();
let _layer_25 = rt::sys::SystemEnv::provide();
let _layer_26 = rt::sys::stdio::Null::provide();
let _layer_27 = rt::sys::SystemProcess::provide();
let _layer_28 = rt::sys::clock::Live::provide();
let _layer_29 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_e2e_diff")?;
let end_22__ = 'defer_22: {
let jpath: Str = rt::text(&[&dir, &"/diff.json"]);
let mpath: Str = rt::text(&[&dir, &"/diff.md"]);
let code: u8 = exec_words(&vec![Str::lit("--warmup"), Str::lit("0"), Str::lit("--runs"), Str::lit("2"), Str::lit("-n"), Str::lit("correct"), Str::lit("/bin/echo expected-answer"), Str::lit("-n"), Str::lit("cheater"), Str::lit("/bin/echo wrong-answer"), Str::lit("--json"), jpath.clone(), Str::lit("--markdown"), mpath.clone()]);
assert_eq!(code, 1);
let rep: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&jpath).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_22 Err(e.into()) };
assert!(rep.parity_checked && !rep.parity_ok);
// A baseline is its own reference: it carries no ratio, and the DIFFER candidate gets none either.
assert!(!rep.results[0].disqualified && matches!(rep.results[0].speedup, None));
assert!(rep.results[1].disqualified);
assert_eq!(&*rep.results[1].parity.status, "DIFFER");
assert!(matches!(rep.results[1].speedup, None));
let md: Str = rt::sys::fs::read_text(&mpath).unwrap_or_default();
assert!(md.contains("FAIL"));
assert!(md.contains("**DISQUALIFIED** (`DIFFER`)"));
Ok(())
};
let _ = match 'try_23: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_22__
}
});
}

#[test]
fn e2e_verify_sort_passes_unordered_multi_line_output_and_hooks_env_stdin_cwd_ignore_failure_work_end_to_end() {
rt::testing::check(|| {
{
let _layer_32 = rt::sys::SystemFs::provide();
let _layer_33 = rt::sys::SystemEnv::provide();
let _layer_34 = rt::sys::stdio::Null::provide();
let _layer_35 = rt::sys::SystemProcess::provide();
let _layer_36 = rt::sys::clock::Live::provide();
let _layer_37 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_e2e_hooks")?;
let end_30__ = 'defer_30: {
let in_file: Str = rt::text(&[&dir, &"/input.txt"]);
match rt::fs_ops::write_atomic(&in_file, b"from-stdin\n") { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) };
match rt::fs_ops::write_atomic(&rt::text(&[&dir, &"/seed.txt"]), b"from-prepare-cwd\n") { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) };
let jpath: Str = rt::text(&[&dir, &"/hooks.json"]);
let code: u8 = exec_words(&vec![Str::lit("--verify-sort"), Str::lit("--ignore-failure"), Str::lit("--warmup"), Str::lit("0"), Str::lit("--runs"), Str::lit("2"), Str::lit("--cwd"), dir.clone(), Str::lit("--stdin"), in_file.clone(), Str::lit("--env"), Str::lit("BBENCH_E2E_KEY=magic42"), Str::lit("--prepare"), Str::lit("cp seed.txt live.txt"), Str::lit("--cleanup"), Str::lit("rm -f live.txt"), Str::lit("--shell"), Str::lit("sh"), Str::lit("-n"), Str::lit("order-1"), Str::lit("cat; cat live.txt; echo zeta; printenv BBENCH_E2E_KEY; echo alpha; exit 7"), Str::lit("-n"), Str::lit("order-2"), Str::lit("echo alpha; printenv BBENCH_E2E_KEY; cat live.txt; echo zeta; cat; exit 7"), Str::lit("--json"), jpath.clone()]);
assert_eq!(code, 0);
assert!(!(match rt::os::exists(&rt::text(&[&dir, &"/live.txt"])) { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) }));
let rep: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&jpath).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_30 Err(e.into()) };
assert!(rep.parity_ok);
assert_eq!(rep.results[0].parity.exit_code, 7);
assert_eq!(rep.results[1].parity.exit_code, 7);
assert_eq!(&*rep.results[0].parity.stdout_blake3, &*rep.results[1].parity.stdout_blake3);
Ok(())
};
let _ = match 'try_31: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_31 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_30__
}
});
}

#[test]
fn e2e_exit_code_mismatch_disqualifies_candidate_min_runs_sets_floor_and_bad_paths_exit_2() {
rt::testing::check(|| {
{
let _layer_40 = rt::sys::SystemFs::provide();
let _layer_41 = rt::sys::SystemEnv::provide();
let _layer_42 = rt::sys::stdio::Null::provide();
let _layer_43 = rt::sys::SystemProcess::provide();
let _layer_44 = rt::sys::clock::Live::provide();
let _layer_45 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_e2e_edges")?;
let end_38__ = 'defer_38: {
let jpath: Str = rt::text(&[&dir, &"/exit_diff.json"]);
let code: u8 = exec_words(&vec![Str::lit("--warmup"), Str::lit("0"), Str::lit("--min-runs"), Str::lit("3"), Str::lit("--min-time"), Str::lit("0"), Str::lit("--bin"), Str::lit("/bin/sh"), Str::lit("--shell"), Str::lit("sh"), Str::lit("-n"), Str::lit("ok-base"), Str::lit("printf 'same-bytes\n'; exit 0"), Str::lit("-n"), Str::lit("bad-exit"), Str::lit("printf 'same-bytes\n'; exit 2"), Str::lit("--json"), jpath.clone()]);
assert_eq!(code, 1);
let rep: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&jpath).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_38 Err(e.into()) };
assert!(!rep.parity_ok);
assert_eq!(rep.config.runs, 3);
assert!(matches!(&rep.results[0].binary, Some(bm) if bm.path == "/bin/sh"));
assert!(rep.results[1].disqualified);
assert_eq!(&*rep.results[1].parity.status, "DIFFER");
assert!(rep.results[1].parity.reason.contains("exit 2 != baseline 0"));
assert!(matches!(rep.results[1].speedup, None));
// Nonexistent --cwd, --stdin, and --bin return exit code 2
assert_eq!(exec_words(&vec![Str::lit("--cwd"), rt::text(&[&dir, &"/does-not-exist"]), Str::lit("/bin/true")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--stdin"), rt::text(&[&dir, &"/does-not-exist"]), Str::lit("/bin/true")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--bin"), rt::text(&[&dir, &"/does-not-exist"]), Str::lit("/bin/true")]), 2);
Ok(())
};
let _ = match 'try_39: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_39 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_38__
}
});
}

#[test]
fn pe32_binary_inspector_parses_x86_64_arm64_sections_textbss_skip_idata_imports_and_win32_helpers() {
rt::testing::check(|| {
// 1. Dynamic x86_64 PE32+ with .text (512 B), .textbss (uninit 4096 B, raw_sz=0 — MUST be skipped!),
//    .idata (3 DLLs), and .debug_i (128 B).
let mut pe: Bytes = vec![0; 1536];
pe[0] = b'M';
pe[1] = b'Z';
store_u32_le(&mut pe, 0x3c, 128); // e_lfanew = 128
// PE\0\0 + COFF header at 128..152
pe[128] = b'P';
pe[129] = b'E';
pe[130] = 0;
pe[131] = 0;
store_u16_le(&mut pe, 132, 0x8664); // IMAGE_FILE_MACHINE_AMD64
store_u16_le(&mut pe, 134, 4); // NumberOfSections = 4
store_u16_le(&mut pe, 148, 240); // SizeOfOptionalHeader = 240
// PE32+ Optional Header at 152..392
store_u16_le(&mut pe, 152, 0x020b); // PE32+ magic
store_u32_le(&mut pe, 260, 16); // NumberOfRvaAndSizes = 16
store_u32_le(&mut pe, 272, 0x2000); // Import Directory RVA
store_u32_le(&mut pe, 276, 80); // Import Directory Size (4 * 20)
// Section 0 at 392: .text (vsize=512, va=0x1000, raw_sz=512, raw_ptr=640, CODE|EXEC|READ)
copy_bytes(&mut pe, 392, b".text", 0, 5);
store_u32_le(&mut pe, 400, 512);
store_u32_le(&mut pe, 404, 0x1000);
store_u32_le(&mut pe, 408, 512);
store_u32_le(&mut pe, 412, 640);
store_u32_le(&mut pe, 428, 0x6000_0020);
// Section 1 at 432: .idata (vsize=256, va=0x2000, raw_sz=256, raw_ptr=1152)
copy_bytes(&mut pe, 432, b".idata", 0, 6);
store_u32_le(&mut pe, 440, 256);
store_u32_le(&mut pe, 444, 0x2000);
store_u32_le(&mut pe, 448, 256);
store_u32_le(&mut pe, 452, 1152);
store_u32_le(&mut pe, 468, 0xc000_0040);
// Section 2 at 472: .debug_i (vsize=128, va=0x3000, raw_sz=128, raw_ptr=1408)
copy_bytes(&mut pe, 472, b".debug_i", 0, 8);
store_u32_le(&mut pe, 480, 128);
store_u32_le(&mut pe, 484, 0x3000);
store_u32_le(&mut pe, 488, 128);
store_u32_le(&mut pe, 492, 1408);
store_u32_le(&mut pe, 508, 0x4200_0040);
// Section 3 at 512: .textbss (MSVC uninitialized incremental-link section: CNT_UNINITIALIZED_DATA 0x80, raw_sz=0)
copy_bytes(&mut pe, 512, b".textbss", 0, 8);
store_u32_le(&mut pe, 520, 4096);
store_u32_le(&mut pe, 524, 0x4000);
store_u32_le(&mut pe, 528, 0);
store_u32_le(&mut pe, 532, 0);
store_u32_le(&mut pe, 548, 0xe000_00a0); // EXEC|READ|WRITE|CNT_CODE|CNT_UNINITIALIZED_DATA
// Import descriptors at 1152 (RVA 0x2000): KERNEL32.dll, WS2_32.dll, bcrypt.dll, + null terminator
store_u32_le(&mut pe, 1152, 0x2060);
store_u32_le(&mut pe, 1164, 0x2080);
store_u32_le(&mut pe, 1168, 0x2070);
store_u32_le(&mut pe, 1172, 0x2060);
store_u32_le(&mut pe, 1184, 0x2090);
store_u32_le(&mut pe, 1188, 0x2070);
store_u32_le(&mut pe, 1192, 0x2060);
store_u32_le(&mut pe, 1204, 0x20a0);
store_u32_le(&mut pe, 1208, 0x2070);
copy_bytes(&mut pe, 1280, b"KERNEL32.dll\x00", 0, 13);
copy_bytes(&mut pe, 1296, b"WS2_32.dll\x00", 0, 11);
copy_bytes(&mut pe, 1312, b"bcrypt.dll\x00", 0, 11);
let m_pe: BinaryMeta = inspect_binary_bytes("C:\\Tools\\demo.exe", &pe);
assert_eq!(&*m_pe.format, "PE32+");
assert_eq!(&*m_pe.arch, "x86_64");
assert_eq!(&*m_pe.linkage, "dynamic");
assert!(m_pe.needed_libs == vec![Str::lit("KERNEL32.dll"), Str::lit("WS2_32.dll"), Str::lit("bcrypt.dll")]);
assert_eq!(m_pe.text_bytes, 512);
assert_eq!(m_pe.debug_bytes, 128);
assert_eq!(m_pe.file_bytes, 1536);
assert_eq!(m_pe.stripped_bytes, 1536 - 128);
assert!(!m_pe.is_stripped);
// 2. Stripped arm64 PE32+ (0xAA64) with no imports and no debug sections.
let mut pe_arm: Bytes = vec![0; 768];
pe_arm[0] = b'M';
pe_arm[1] = b'Z';
store_u32_le(&mut pe_arm, 0x3c, 64);
pe_arm[64] = b'P';
pe_arm[65] = b'E';
pe_arm[66] = 0;
pe_arm[67] = 0;
store_u16_le(&mut pe_arm, 68, 0xaa64); // IMAGE_FILE_MACHINE_ARM64
store_u16_le(&mut pe_arm, 70, 1);
store_u16_le(&mut pe_arm, 84, 112);
store_u16_le(&mut pe_arm, 88, 0x020b);
copy_bytes(&mut pe_arm, 200, b".text", 0, 5);
store_u32_le(&mut pe_arm, 208, 300);
store_u32_le(&mut pe_arm, 212, 0x1000);
store_u32_le(&mut pe_arm, 216, 512);
store_u32_le(&mut pe_arm, 220, 256);
store_u32_le(&mut pe_arm, 236, 0x6000_0020);
let m_arm: BinaryMeta = inspect_binary_bytes("C:\\Tools\\arm.exe", &pe_arm);
assert!(m_arm.format == "PE32+" && m_arm.arch == "aarch64" && m_arm.linkage == "static");
assert!(m_arm.is_stripped && m_arm.text_bytes == 300 && m_arm.debug_bytes == 0 && m_arm.stripped_bytes == 768 && m_arm.needed_libs.is_empty());
// 3. Truncated / PE32 (32-bit 0x010B) headers safely fall back to "other" without trapping.
let mut pe32: Bytes = vec![0; 128];
pe32[0] = b'M';
pe32[1] = b'Z';
store_u32_le(&mut pe32, 0x3c, 64);
pe32[64] = b'P';
pe32[65] = b'E';
store_u16_le(&mut pe32, 84, 16);
store_u16_le(&mut pe32, 88, 0x010b);
assert_eq!(&*inspect_binary_bytes("old32.exe", &pe32).format, "other");
let pe_arm_view = &pe_arm[..];
let m_pe_trunc: BinaryMeta = inspect_binary_bytes("C:\\Tools\\trunc.exe", &pe_arm_view[..220]);
assert!(m_pe_trunc.format == "PE32+" && m_pe_trunc.arch == "aarch64" && m_pe_trunc.linkage == "unknown" && m_pe_trunc.text_bytes == 0);
// 4. Win32 command-line quoting, 32,767 cap, FILETIME/job-tick conversion, env sort, and OS-gated path helpers.
assert_eq!(&*win_quote_arg("plain.exe"), "plain.exe");
assert_eq!(&*win_quote_arg(""), "\"\"");
assert_eq!(&*win_quote_arg("a b"), "\"a b\"");
assert_eq!(&*win_quote_arg("a\\\"b\\"), "\"a\\\\\\\"b\\\\\"");
assert_eq!(&*win_build_cmdline_for(&vec![Str::lit("tool.exe"), Str::lit("hi there")], "tool.exe 'hi there'", &ShellMode::Direct), "tool.exe \"hi there\"");
assert_eq!(&*win_build_cmdline_for(&vec![Str::lit("cmd.exe"), Str::lit("-c"), Str::lit("echo \"hi\" | findstr hi")], "echo \"hi\" | findstr hi", &ShellMode::Shell(Str::lit("C:\\Windows\\System32\\cmd.exe"))), "C:\\Windows\\System32\\cmd.exe /d /s /c \"echo \"hi\" | findstr hi\"");
assert!(win_encode_cmdline_u16(&rt::text::repeat("a", 32766)).is_ok());
assert!(win_encode_cmdline_u16(&rt::text::repeat("a", 32767)).is_err());
assert_eq!(win_filetime_to_ns(WinFileTime { low: 15_000, high: 0 }), 1_500_000);
assert_eq!(win_ticks_i64_to_ns(25_000), 2_500_000);
assert_eq!(win_ticks_i64_to_ns(-5), 0);
assert!(has_exe_suffix("tool.exe") && has_exe_suffix("tool.ExE") && !has_exe_suffix("tool.bin"));
assert!(is_win_batch_ext("run.bat") && is_win_batch_ext("run.CMD.. ") && !is_win_batch_ext("cmd.exe"));
// OS-gated path helpers: Unix never splits `\` or treats `C:\...` as absolute; Windows excludes drive-relative `C:foo`.
assert_eq!(&*basename_of_for("C:\\Windows\\System32\\cmd.exe", 2), "cmd.exe");
assert_eq!(&*basename_of_for("a\\b", 0), "a\\b");
assert_eq!(&*basename_of_for("/a/b/", 1), "b");
assert_eq!(&*basename_of_for("C:\\a\\b\\", 2), "b");
assert_eq!(&*basename_of_for("/", 1), "/");
assert!(is_abs_path_for("D:\\abs\\tool.exe", 2) && !is_abs_path_for("C:rel.exe", 2) && !is_abs_path_for("D:\\abs\\tool.exe", 0));
assert_eq!(&*join_cwd_for(&Some(Str::lit("C:\\work")), "bin\\tool.exe", 2), "C:\\work/bin\\tool.exe");
assert_eq!(&*join_cwd_for(&Some(Str::lit("C:\\work")), "D:\\abs\\tool.exe", 2), "D:\\abs\\tool.exe");
assert_eq!(&*join_cwd_for(&Some(Str::lit("C:\\work")), "C:rel.exe", 2), "C:\\work/C:rel.exe");
// Windows merge_env deduplicates case-insensitively and sorts keys for CREATE_UNICODE_ENVIRONMENT.
let merged_win: Vec<Str> = merge_env_for(&vec![Str::lit("Path=C:\\old"), Str::lit("ZETA=1"), Str::lit("alpha=2")], &vec![Str::lit("PATH=C:\\new"), Str::lit("BETA=3")], 2);
assert!(merged_win == vec![Str::lit("alpha=2"), Str::lit("BETA=3"), Str::lit("PATH=C:\\new"), Str::lit("ZETA=1")]);
Ok(())
});
}

#[test]
fn pe32_import_directory_smaller_than_one_descriptor_returns_no_dlls() {
rt::testing::check(|| {
let mut pe: Bytes = vec![0; 1024];
pe[0] = b'M';
pe[1] = b'Z';
store_u32_le(&mut pe, 0x3c, 128);
pe[128] = b'P';
pe[129] = b'E';
store_u16_le(&mut pe, 132, 0x8664);
store_u16_le(&mut pe, 134, 1);
store_u16_le(&mut pe, 148, 240);
store_u16_le(&mut pe, 152, 0x020b);
store_u32_le(&mut pe, 260, 16);
store_u32_le(&mut pe, 272, 0x1000); // Import Directory RVA
store_u32_le(&mut pe, 276, 40); // 2 descriptors (entry + terminator)
// Delay-import directory (index 13) sits at 264 + 13 * 8 = 368.
store_u32_le(&mut pe, 368, 0x1040);
store_u32_le(&mut pe, 372, 0);
copy_bytes(&mut pe, 392, b".rdata", 0, 6);
store_u32_le(&mut pe, 400, 256);
store_u32_le(&mut pe, 404, 0x1000);
store_u32_le(&mut pe, 408, 256);
store_u32_le(&mut pe, 412, 512);
store_u32_le(&mut pe, 428, 0x4000_0040);
// Standard import descriptor at 512 (RVA 0x1000) -> KERNEL32.dll at 640 (RVA 0x1080).
store_u32_le(&mut pe, 512, 0x1060);
store_u32_le(&mut pe, 524, 0x1080);
store_u32_le(&mut pe, 528, 0x1070);
// Delay-import descriptor at 576 (RVA 0x1040, stride 32, name at +4) -> DELAY.dll at 656 (RVA 0x1090).
store_u32_le(&mut pe, 580, 0x1090);
copy_bytes(&mut pe, 640, b"KERNEL32.dll\x00", 0, 13);
copy_bytes(&mut pe, 656, b"DELAY.dll\x00", 0, 10);
assert!(inspect_binary_bytes("ok.exe", &pe).needed_libs == vec![Str::lit("KERNEL32.dll")]);
store_u32_le(&mut pe, 276, 0);
assert!(inspect_binary_bytes("zero.exe", &pe).needed_libs.is_empty());
store_u32_le(&mut pe, 276, 19);
assert!(inspect_binary_bytes("short.exe", &pe).needed_libs.is_empty());
// Delay-import directory smaller than its 32-byte descriptor stride is skipped too.
store_u32_le(&mut pe, 372, 31);
assert!(inspect_binary_bytes("delay_short.exe", &pe).needed_libs.is_empty());
store_u32_le(&mut pe, 372, 32);
assert!(inspect_binary_bytes("delay_ok.exe", &pe).needed_libs == vec![Str::lit("DELAY.dll")]);
Ok(())
});
}

#[test]
fn windows_split_argv_preserves_backslashes_and_follows_commandlinetoargvw_quote_rules() {
rt::testing::check(|| {
let win: PathFlavor = PathFlavor::Windows;
// Relative and absolute Windows paths preserve every backslash verbatim
assert!(split_argv(".\\bfzf.exe --help", win) == Ok(vec![Str::lit(".\\bfzf.exe"), Str::lit("--help")]));
assert!(split_argv("C:\\blood-work\\sweep4\\bfzf.exe --help", win) == Ok(vec![Str::lit("C:\\blood-work\\sweep4\\bfzf.exe"), Str::lit("--help")]));
assert!(split_argv("C:\\blood-work\\sweep4\\bfzf.exe", win) == Ok(vec![Str::lit("C:\\blood-work\\sweep4\\bfzf.exe")]));
assert!(split_argv("C:\\Program\\Files\\App\\foo.exe", win) == Ok(vec![Str::lit("C:\\Program\\Files\\App\\foo.exe")]));
// Quoted paths with spaces and 2n backslashes before closing quote
assert!(split_argv("\"C:\\a b\\tool.exe\" --flag", win) == Ok(vec![Str::lit("C:\\a b\\tool.exe"), Str::lit("--flag")]));
assert!(split_argv("\"C:\\Program Files\\bin\\\\\" --flag", win) == Ok(vec![Str::lit("C:\\Program Files\\bin\\"), Str::lit("--flag")]));
// Single backslash immediately before `"` escapes the quote (2n+1 rule), leaving the quote open
assert!(split_argv("\"C:\\Program Files\\bin\\\"", win).is_err());
// Escaped quotes `\"`, odd/even backslash runs before `"`, and non-quote backslash runs
assert!(split_argv("\"a\\\"b\" \"c\\\\\\\"d\" \"e\\\\\\\\\" f\\\\g", win) == Ok(vec![Str::lit("a\"b"), Str::lit("c\\\"d"), Str::lit("e\\\\"), Str::lit("f\\\\g")]));
// Empty quoted arg, unquoted trailing backslash, literal single quotes, and error cases
assert!(split_argv("\"\" C:\\dir\\ C:\\Users\\O'Brien\\tool.exe", win) == Ok(vec![Str::new(), Str::lit("C:\\dir\\"), Str::lit("C:\\Users\\O'Brien\\tool.exe")]));
assert!(split_argv("   ", win).is_err());
assert!(split_argv("\"unterminated", win).is_err());
// Round-trip parity with win_quote_arg
let rt: Str = win_quote_arg("a\\\"b\\");
assert!(split_argv(&rt, win) == Ok(vec![Str::lit("a\\\"b\\")]));
Ok(())
});
}

#[test]
fn descriptive_statistics_pin_textbook_median_mean_sigma_iqr_p95_min_max_and_cv() {
rt::testing::check(|| {
// [2, 4, 4, 4, 5, 5, 7, 9] seconds: mean 5, sample sigma sqrt(32/7), median 4.5,
// p25 4, p75 5.5 (IQR 1.5), p95 8.3, CV 42.76%, one Tukey high outlier (9 > 7.75).
let xs: Vec<Sample> = vec![mk_sample(0, 2_000_000_000, 1024, 0, 0), mk_sample(1, 4_000_000_000, 1024, 0, 0), mk_sample(2, 4_000_000_000, 1024, 0, 0), mk_sample(3, 4_000_000_000, 1024, 0, 0), mk_sample(4, 5_000_000_000, 1024, 0, 0), mk_sample(5, 5_000_000_000, 1024, 0, 0), mk_sample(6, 7_000_000_000, 1024, 0, 0), mk_sample(7, 9_000_000_000, 1024, 0, 0)];
let expected_sigma: f64 = (32.0f64 / 7.0f64).sqrt();
let (ts, _, warns) = summarize_samples(&xs, 3, RunOrigin::Live);
assert_eq!(ts.runs, 8);
assert!(approx_eq(ts.min_s, 2.0, 1.0e-12));
assert!(approx_eq(ts.max_s, 9.0, 1.0e-12));
assert!(approx_eq(ts.median_s, 4.5, 1.0e-12));
assert!(approx_eq(ts.mean_s, 5.0, 1.0e-12));
assert!(approx_eq(ts.stddev_s, expected_sigma, 1.0e-12));
assert!(approx_eq(ts.p25_s, 4.0, 1.0e-12));
assert!(approx_eq(ts.p75_s, 5.5, 1.0e-12));
assert!(approx_eq(ts.iqr_s, 1.5, 1.0e-12));
assert!(approx_eq(ts.p95_s, 8.3, 1.0e-12));
assert!(approx_eq(ts.cv_pct, 42.761_798_705_987_89, 1.0e-9));
assert!(ts.outliers_high == 1 && ts.outliers_low == 0);
assert_eq!(warns.len() as u64, 2);
assert!(warns[0].contains("outlier"));
assert!(warns[1].contains("NOISY"));
// A single sample beyond Q3 + 3*IQR is named as an extreme outlier, not just a Tukey flag.
let extreme: Vec<Sample> = vec![mk_sample(0, 10_000_000, 1024, 0, 0), mk_sample(1, 10_000_000, 1024, 0, 0), mk_sample(2, 10_000_000, 1024, 0, 0), mk_sample(3, 11_000_000, 1024, 0, 0), mk_sample(4, 11_000_000, 1024, 0, 0), mk_sample(5, 11_000_000, 1024, 0, 0), mk_sample(6, 100_000_000, 1024, 0, 0)];
let (ts_x, _, warns_x) = summarize_samples(&extreme, 3, RunOrigin::Live);
assert_eq!(ts_x.outliers_high, 1);
let mut extreme_warned: bool = false;
for w in warns_x.iter() {
if w.contains("Q3 + 3") {
extreme_warned = true;
}
}
assert!(extreme_warned);
Ok(())
});
}

#[test]
fn welch_t_test_pins_a_textbook_t_df_p_identical_samples_give_p_1_and_zero_variance_never_divides_by_zero() {
rt::testing::check(|| {
// Independent-samples data set: a mean 19.55, b mean 23.89; t = -2.80318452, df = 12.48643043.
let a: Vec<f64> = vec![27.5, 21.0, 19.0, 23.6, 17.0, 17.9, 16.9, 15.3, 13.1, 24.2];
let b: Vec<f64> = vec![27.1, 22.0, 20.8, 23.4, 23.4, 23.5, 25.8, 22.0, 25.6, 25.3];
let w: WelchTest = welch_test(&a, &b);
assert!(approx_eq(w.t_stat, -2.803_184_520_392_178_6, 1.0e-8));
assert!(approx_eq(w.df, 12.486_430_428_891_717, 1.0e-8));
assert!(approx_eq(w.p_value, 0.015_434_438_771_259_04, 1.0e-9));
assert!(w.significant && w.n_a == 10 && w.n_b == 10);
// The Student-t tail itself: t=2, df=10 is the classic p = 0.073388; t=1, df=1 is 0.5.
assert!(approx_eq(student_t_two_sided_p(2.0, 10.0), 0.073_388_034_770_739_36, 1.0e-12));
assert!(approx_eq(student_t_two_sided_p(1.0, 1.0), 0.5, 1.0e-12));
// Separated samples: t = -10 exactly, df = 8, p = 8.488e-6.
let low: Vec<f64> = vec![10.0, 11.0, 12.0, 13.0, 14.0];
let high: Vec<f64> = vec![20.0, 21.0, 22.0, 23.0, 24.0];
let sep: WelchTest = welch_test(&low, &high);
assert!(approx_eq(sep.t_stat, -10.0, 1.0e-12));
assert!(approx_eq(sep.df, 8.0, 1.0e-12));
assert!(sep.p_value < 1.0e-5 && sep.significant);
// Identical samples: t = 0 and p = 1 exactly, not NaN.
let same: WelchTest = welch_test(&low, &low);
assert!(same.t_stat == 0.0);
assert!(same.p_value == 1.0);
assert!(!same.significant);
// Zero variance, equal means: p = 1, finite, no division by zero.
let flat_a: Vec<f64> = vec![5.0, 5.0, 5.0, 5.0];
let flat_b: Vec<f64> = vec![5.0, 5.0, 5.0, 5.0];
let flat_same: WelchTest = welch_test(&flat_a, &flat_b);
assert!(flat_same.p_value == 1.0 && flat_same.p_value.is_finite() && !flat_same.significant);
// Zero variance, different means: p = 0 (maximally significant), still finite.
let flat_c: Vec<f64> = vec![6.0, 6.0, 6.0, 6.0];
let flat_diff: WelchTest = welch_test(&flat_a, &flat_c);
assert!(flat_diff.p_value == 0.0 && flat_diff.p_value.is_finite() && flat_diff.significant);
// One sample on either side is unjudgeable: p = 1, never significant.
let one: Vec<f64> = vec![1.0];
let lone: WelchTest = welch_test(&one, &flat_c);
assert!(lone.p_value == 1.0 && !lone.significant && lone.df == 0.0);
Ok(())
});
}

#[test]
fn unpaired_median_ratio_bootstrap_interval_contains_its_point_and_separates_faster_from_slower() {
rt::testing::check(|| {
let base_s: Vec<f64> = vec![0.048, 0.049, 0.05, 0.051, 0.052];
let fast_s: Vec<f64> = vec![0.024, 0.0245, 0.025, 0.0255, 0.026];
assert!(approx_eq(median_ratio(&fast_s, &base_s), 2.0, 0.05));
let (lo, hi) = median_ratio_ci95(&fast_s, &base_s);
assert!(lo <= 2.0 && 2.0 <= hi);
assert!(lo > 1.5 && hi < 2.6);
// A constant pair answers its exact ratio in both bounds (no distribution to resample).
let flat: Vec<f64> = vec![0.05, 0.05, 0.05];
let (lo_flat, hi_flat) = median_ratio_ci95(&flat, &flat);
assert!(lo_flat == 1.0 && hi_flat == 1.0);
Ok(())
});
}

pub(crate) fn cmp_baseline_row(name: &str, median_s: f64, samples_s: &Vec<f64>) -> BaselineRow {
BaselineRow { index: 0, name: rt::owned(&name), is_baseline: true, disqualified: false, stats: BaselineStats { median_s, mean_s: median_s, stddev_s: 0.0, iqr_s: 0.0, p95_s: median_s, cv_pct: 0.0, runs: samples_s.len() as u64 }, samples_s: rt::clone_vec(samples_s) }
}

#[test]
fn comparison_rows_detect_a_significant_regression_ignore_noise_and_never_fail_an_improvement() {
rt::testing::check(|| {
let base_s: Vec<f64> = vec![0.048, 0.049, 0.05, 0.051, 0.052];
let rows: Vec<BaselineRow> = vec![cmp_baseline_row("tool", 0.05, &base_s)];
let base_rows = &rows[..];
// 62 ms against a 50 ms baseline: significant slowdown, a regression, and a "slower" verdict.
let slow_s: Vec<f64> = vec![0.060, 0.061, 0.062, 0.063, 0.064];
let slow = compare_row(0, "tool", false, 0.062, &slow_s, base_rows, Some(0));
assert!(slow.status == ComparisonStatus::Compared && slow.direction == ComparisonDirection::Slower);
assert!(slow.significant && slow.regression);
assert!(slow.ratio < 1.0 && slow.delta_pct > 5.0);
assert!(slow.verdict.contains("slower"));
let gate = finalize_comparison(vec![slow], Str::lit("base.json"), Some(5.0));
assert!(gate.failed && gate.regressions == 1);
// Noise only: same median, wide overlapping samples -> no significant difference, no regression.
let noise_s: Vec<f64> = vec![0.048, 0.052, 0.050, 0.049, 0.051];
let noise = compare_row(0, "tool", false, 0.05, &noise_s, base_rows, Some(0));
assert!(noise.direction == ComparisonDirection::None && !noise.significant && !noise.regression);
assert!(noise.verdict.contains("no significant diff"));
let noise_gate = finalize_comparison(vec![noise], Str::lit("base.json"), Some(5.0));
assert!(!noise_gate.failed && noise_gate.regressions == 0);
// An improvement clears even a zero-percent gate: only slowdowns can regress.
let fast_s: Vec<f64> = vec![0.020, 0.021, 0.022, 0.023, 0.024];
let fast = compare_row(0, "tool", false, 0.022, &fast_s, base_rows, Some(0));
assert!(fast.direction == ComparisonDirection::Faster && fast.significant && !fast.regression && fast.ratio > 1.0 && fast.delta_pct < 0.0);
assert!(fast.verdict.contains("faster"));
let fast_gate = finalize_comparison(vec![fast], Str::lit("base.json"), Some(0.0));
assert!(!fast_gate.failed && fast_gate.regressions == 0);
// A row with no baseline and a row disqualified on either side are named, never scored.
let missing = compare_row(9, "absent", false, 0.05, &noise_s, base_rows, None);
assert!(missing.status == ComparisonStatus::MissingBaseline && missing.direction == ComparisonDirection::None);
let dq = compare_row(0, "tool", true, 0.05, &noise_s, base_rows, Some(0));
assert!(dq.status == ComparisonStatus::Disqualified && dq.direction == ComparisonDirection::None && !dq.significant);
assert!(!dq.regression && dq.verdict == "parity DIFFER: not scored");
let dq_base_rows: Vec<BaselineRow> = vec![BaselineRow { index: 0, name: Str::lit("tool"), is_baseline: false, disqualified: true, stats: BaselineStats { median_s: 0.05, mean_s: 0.05, stddev_s: 0.0, iqr_s: 0.0, p95_s: 0.05, cv_pct: 0.0, runs: base_s.len() as u64 }, samples_s: rt::clone_vec(&base_s) }];
let dq_base = compare_row(0, "tool", false, 0.062, &slow_s, &dq_base_rows, Some(0));
assert!(dq_base.status == ComparisonStatus::Disqualified && dq_base.direction == ComparisonDirection::None);
assert!(!dq_base.significant && !dq_base.regression && dq_base.verdict == "baseline parity DIFFER: not scored");
let dq_base_gate = finalize_comparison(vec![dq_base], Str::lit("base.json"), Some(0.0));
assert!(!dq_base_gate.failed && dq_base_gate.regressions == 0);
let dq_both = compare_row(0, "tool", true, 0.062, &slow_s, &dq_base_rows, Some(0));
assert!(dq_both.status == ComparisonStatus::Disqualified && !dq_both.significant && !dq_both.regression);
assert_eq!(&*dq_both.verdict, "baseline and current parity DIFFER: not scored");
Ok(())
});
}

#[test]
fn e2e_compare_judges_a_saved_baseline_and_fail_on_regression_exits_1_only_on_a_crossed_significant_regression() {
rt::testing::check(|| {
{
let _layer_52 = rt::sys::SystemFs::provide();
let _layer_53 = rt::sys::SystemEnv::provide();
let _layer_54 = rt::sys::stdio::Null::provide();
let _layer_55 = rt::sys::SystemProcess::provide();
let _layer_56 = rt::sys::clock::Live::provide();
let _layer_57 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_cmp_e2e")?;
let end_47__ = 'defer_47: {
// Five runs of 100 ms against a baseline of about 1 us. The runs come from a file, because real
// ones can spread so far apart on a busy machine that the difference stops being significant.
let slow_runs: Str = rt::text(&[&dir, &"/slow.jsonl"]);
match rt::fs_ops::write_atomic(&slow_runs, &rt::text::repeat("{\"name\":\"tool\",\"wall_ns\":100000000}\n", 5).as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let slow_base: Str = rt::text(&[&dir, &"/slow_base.json"]);
match rt::fs_ops::write_atomic(&slow_base, b"{\"schema\":\"bbench.v1\",\"results\":[{\"index\":0,\"name\":\"tool\",\"stats\":{\"median_s\":0.000001},\"samples_s\":[0.000001,0.0000011,0.0000012,0.0000013,0.0000014]}]}") { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
// The gate only decides the exit code: without it, the regression is still reported.
for &gated in [true, false].iter() {
let path: Str = rt::text(&[&dir, &"/slow_", &gated, &".json"]);
let mut words: Vec<Str> = vec![Str::lit("--ingest-jsonl"), slow_runs.clone(), Str::lit("--compare"), slow_base.clone(), Str::lit("--json"), path.clone()];
if gated {
words.push(Str::lit("--fail-on-regression"));
words.push(Str::lit("5"));
}
assert_eq!(exec_words(&words), if gated {
1
} else {
0
});
let report: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&path).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
match &report.comparison {
Some(cmp) => {
assert!(cmp.failed == gated && cmp.regressions == 1);
assert!(cmp.fail_on_regression_pct == (if gated {
Some(5.0)
} else {
None
}));
assert!(cmp.rows[0].regression && cmp.rows[0].delta_pct > 5.0);
assert!(cmp.rows[0].verdict.contains("slower"));
let Some(pv) = cmp.rows[0].p_value else {
assert!(false);
break 'defer_47 Ok(());
};
assert!(pv < 0.05);
},
None => { assert!(false); },
}
}
// Against a 100 s baseline, a real /usr/bin/true spawn is a significant improvement however busy
// the machine is: exit 0 even with a zero-percent regression gate.
let fast_base: Str = rt::text(&[&dir, &"/fast_base.json"]);
match rt::fs_ops::write_atomic(&fast_base, b"{\"schema\":\"bbench.v1\",\"results\":[{\"index\":0,\"name\":\"/usr/bin/true\",\"stats\":{\"median_s\":100.0},\"samples_s\":[99.0,100.0,101.0,100.0,100.0]}]}") { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
let win_path: Str = rt::text(&[&dir, &"/win.json"]);
let win_code: u8 = exec_words(&vec![Str::lit("--warmup"), Str::lit("0"), Str::lit("--runs"), Str::lit("3"), Str::lit("--compare"), fast_base.clone(), Str::lit("--fail-on-regression"), Str::lit("0"), Str::lit("--json"), win_path.clone(), Str::lit("/usr/bin/true")]);
assert_eq!(win_code, 0);
let win_rep: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&win_path).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
match &win_rep.comparison {
Some(wcmp) => {
assert!(!wcmp.failed && wcmp.regressions == 0);
assert!(wcmp.rows[0].ratio > 1.0 && wcmp.rows[0].verdict.contains("faster"));
},
None => { assert!(false); },
}
// Missing or malformed baselines and a gate without --compare are usage errors (exit 2).
assert_eq!(exec_words(&vec![Str::lit("--compare"), rt::text(&[&dir, &"/nope.json"]), Str::lit("/usr/bin/true")]), 2);
let junk: Str = rt::text(&[&dir, &"/junk.json"]);
match rt::fs_ops::write_atomic(&junk, b"not json at all") { Ok(v) => v, Err(e) => break 'defer_47 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("--compare"), junk.clone(), Str::lit("/usr/bin/true")]), 2);
assert!((match 'try_49: {
let _ = match parse_cli(&vec![Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_49 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_50: {
let _ = match parse_cli(&vec![Str::lit("--compare"), Str::lit("x.json"), Str::lit("--fail-on-regression"), Str::lit("-1"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_50 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
Ok(())
};
let _ = match 'try_51: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_51 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_47__
}
});
}

#[test]
fn e2e_compare_leaves_a_saved_differ_row_unscored_so_a_passing_rerun_cannot_trip_fail_on_regression() {
rt::testing::check(|| {
{
let _layer_60 = rt::sys::SystemFs::provide();
let _layer_61 = rt::sys::SystemEnv::provide();
let _layer_62 = rt::sys::stdio::Null::provide();
let _layer_63 = rt::sys::SystemProcess::provide();
let _layer_64 = rt::sys::clock::Live::provide();
let _layer_65 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_cmp_dq")?;
let end_58__ = 'defer_58: {
// Save a real DIFFER report: `correct` sets parity, `cheater` mismatches and is disqualified.
let diff_path: Str = rt::text(&[&dir, &"/diff.json"]);
let diff_code: u8 = exec_words(&vec![Str::lit("--warmup"), Str::lit("0"), Str::lit("--runs"), Str::lit("3"), Str::lit("-n"), Str::lit("correct"), Str::lit("/bin/echo expected-answer"), Str::lit("-n"), Str::lit("cheater"), Str::lit("/bin/echo wrong-answer"), Str::lit("--json"), diff_path.clone()]);
assert_eq!(diff_code, 1);
let diff_rep: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&diff_path.clone()).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_58 Err(e.into()) };
assert!(diff_rep.parity_checked && !diff_rep.parity_ok);
assert!(!diff_rep.results[0].disqualified && diff_rep.results[1].disqualified);
assert_eq!(&*diff_rep.results[1].parity.status, "DIFFER");
// Against the untouched saved report, a far slower passing timing on `cheater` stays
// unscored and clears a 0% gate, while `correct` still scores as a real regression.
let doc: BaselineDoc = match load_baseline(&diff_path.clone()) {
Ok(d) => d,
Err(_) => {
assert!(false);
BaselineDoc { results: Vec::new(), schema: Str::new() }
},
};
assert!(doc.results.len() == 2 && !doc.results[0].disqualified && doc.results[1].disqualified);
let slow_cur: Vec<f64> = vec![100.0, 100.01, 100.02, 100.03, 100.04];
let rej_row = compare_row(0, "cheater", false, 100.02, &slow_cur, &doc.results, Some(1));
assert!(rej_row.status == ComparisonStatus::Disqualified);
assert!(rej_row.direction == ComparisonDirection::None);
assert!(!rej_row.significant && !rej_row.regression);
assert!(rej_row.ratio == 1.0);
assert!(rej_row.delta_pct == 0.0);
assert!(matches!(rej_row.p_value, None));
assert_eq!(&*rej_row.verdict, "baseline parity DIFFER: not scored");
let rej_gate: ComparisonReport = finalize_comparison(vec![rej_row], diff_path.clone(), Some(0.0));
assert!(!rej_gate.failed && rej_gate.regressions == 0);
let ok_row = compare_row(0, "correct", false, 100.02, &slow_cur, &doc.results, Some(0));
assert!(ok_row.status == ComparisonStatus::Compared && ok_row.direction == ComparisonDirection::Slower);
assert!(ok_row.significant && ok_row.regression);
let ok_gate: ComparisonReport = finalize_comparison(vec![ok_row], diff_path.clone(), Some(5.0));
assert!(ok_gate.failed && ok_gate.regressions == 1);
// Comparing a passing rerun of `cheater` directly against `diff.json` with a 0% gate exits 0.
let rerun_path: Str = rt::text(&[&dir, &"/rerun.json"]);
let rerun_code: u8 = exec_words(&vec![Str::lit("--warmup"), Str::lit("0"), Str::lit("--runs"), Str::lit("3"), Str::lit("--compare"), diff_path, Str::lit("--fail-on-regression"), Str::lit("0"), Str::lit("--json"), rerun_path.clone(), Str::lit("-n"), Str::lit("cheater"), Str::lit("/bin/echo expected-answer")]);
assert_eq!(rerun_code, 0);
let rerun_rep: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&rerun_path).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_58 Err(e.into()) };
assert!(rerun_rep.parity_ok && !rerun_rep.results[0].disqualified);
match &rerun_rep.comparison {
Some(cmp) => {
assert!(!cmp.failed && cmp.regressions == 0);
assert_eq!(cmp.rows.len() as u64, 1);
assert!(cmp.rows[0].status == ComparisonStatus::Disqualified);
assert!(cmp.rows[0].direction == ComparisonDirection::None);
assert!(!cmp.rows[0].significant && !cmp.rows[0].regression);
assert_eq!(&*cmp.rows[0].verdict, "baseline parity DIFFER: not scored");
},
None => { assert!(false); },
}
// Even with a 1 us disqualified baseline (strictly faster than any real spawn), a full
// two-command passing rerun under `--fail-on-regression 0` exits 0 and only scores `correct`.
let fast_diff: Str = rt::text(&[&dir, &"/fast_diff.json"]);
match rt::fs_ops::write_atomic(&fast_diff, b"{\"schema\":\"bbench.v1\",\"results\":[{\"index\":0,\"name\":\"correct\",\"is_baseline\":true,\"disqualified\":false,\"stats\":{\"median_s\":10.0},\"samples_s\":[9.9,10.0,10.0,10.0,10.1]},{\"index\":1,\"name\":\"cheater\",\"is_baseline\":false,\"disqualified\":true,\"stats\":{\"median_s\":0.000001},\"samples_s\":[0.000001,0.0000011,0.0000012,0.0000013,0.0000014]}]}") { Ok(v) => v, Err(e) => break 'defer_58 Err(e.into()) };
let pass_path: Str = rt::text(&[&dir, &"/pass.json"]);
let pass_code: u8 = exec_words(&vec![Str::lit("--warmup"), Str::lit("0"), Str::lit("--runs"), Str::lit("3"), Str::lit("--compare"), fast_diff, Str::lit("--fail-on-regression"), Str::lit("0"), Str::lit("--json"), pass_path.clone(), Str::lit("-n"), Str::lit("correct"), Str::lit("/bin/echo expected-answer"), Str::lit("-n"), Str::lit("cheater"), Str::lit("/bin/echo expected-answer")]);
assert_eq!(pass_code, 0);
let pass_rep: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&pass_path).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_58 Err(e.into()) };
assert!(pass_rep.parity_checked && pass_rep.parity_ok);
assert!(!pass_rep.results[0].disqualified && !pass_rep.results[1].disqualified);
match &pass_rep.comparison {
Some(cmp) => {
assert!(!cmp.failed && cmp.regressions == 0);
assert_eq!(cmp.rows.len() as u64, 2);
assert!(cmp.rows[0].status == ComparisonStatus::Compared && !cmp.rows[0].regression);
assert!(cmp.rows[1].status == ComparisonStatus::Disqualified);
assert!(cmp.rows[1].direction == ComparisonDirection::None);
assert!(!cmp.rows[1].significant && !cmp.rows[1].regression);
Ok(())
},
None => { { assert!(false); }; Ok(()) },
}
};
let _ = match 'try_59: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_59 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_58__
}
});
}

#[test]
fn a_one_run_baseline_never_doubles_its_single_sample_into_a_fake_pair() {
rt::testing::check(|| {
{
let _layer_68 = rt::sys::SystemFs::provide();
let _layer_69 = rt::sys::SystemEnv::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_one_run_cmp")?;
let end_66__ = 'defer_66: {
// A --runs 1 report still emits raw `samples` alongside `samples_s`; `--compare` ignores
// `samples`, so a single-sample baseline stays length 1 instead of fabricating a pair.
let path: Str = rt::text(&[&dir, &"/one_run.json"]);
match rt::fs_ops::write_atomic(&path, b"{\"schema\":\"bbench.v1\",\"results\":[{\"index\":0,\"name\":\"tool\",\"is_baseline\":true,\"stats\":{\"median_s\":0.01},\"samples_s\":[0.01],\"samples\":[{\"round\":0,\"seq\":0,\"wall_ns\":10000000}]}]}") { Ok(v) => v, Err(e) => break 'defer_66 Err(e.into()) };
let doc: BaselineDoc = match load_baseline(&path) {
Ok(d) => d,
Err(_) => {
assert!(false);
BaselineDoc { results: Vec::new(), schema: Str::new() }
},
};
let cur_s: Vec<f64> = vec![0.019, 0.020, 0.021];
let row = compare_row(0, "tool", false, 0.020, &cur_s, &doc.results, Some(0));
assert!(row.ratio != 1.0);
assert!(row.status == ComparisonStatus::NoBaselineSamples);
assert!(!row.significant);
assert!(matches!(row.p_value, None));
assert!(row.direction == ComparisonDirection::None);
assert_eq!(&*row.verdict, "fewer than 2 baseline samples: not judged");
assert!(!rt::json::encode::<ComparisonRow>(&row).contains("\"p_value\""));
assert!(row.ci_lo == row.ratio && row.ci_hi == row.ratio);
Ok(())
};
let _ = match 'try_67: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_67 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_66__
}
});
}

pub(crate) fn comparison_arm(name: &str, wall_ns: u64, runs: u64) -> ArmCapture {
let mut samples: Vec<Sample> = Vec::with_capacity(runs as usize);
for i in 0..runs {
samples.push(mk_sample(i, wall_ns, 1024, 0, 0));
}
let arm = mk_mux_arm(name, &mk_sample(0, wall_ns, 1024, 0, 0));
ArmCapture { samples, ..arm }
}

pub(crate) fn comparison_report_for(arms: Vec<ArmCapture>, baseline_rows: Vec<BaselineRow>) -> Result<SuiteReport, heme_cli::Usage> {
let opts = parse_cli(&vec![Str::lit("/bin/true")])?;
let runs = if !arms.is_empty() {
arms[0].samples.len() as u64
} else {
0
};
let meta = SuiteReportMeta { completed_runs: runs, arms, baseline_path: Some(Str::lit("base.json")), baseline_rows, ..mk_r2_meta(ParityHash::Blake3, "", false) };
let (rep, _) = build_suite_report(&opts, &meta);
Ok(rep)
}

pub(crate) fn assert_matched_baseline(row: &ComparisonRow, want_median_s: f64) {
assert!(row.status == ComparisonStatus::Compared);
assert!(row.baseline_median_s == want_median_s);
assert!(row.ratio == 1.0);
assert!(!row.regression);
assert!(row.p_value == Some(1.0));
}

#[test]
fn duplicate_baseline_labels_match_by_occurrence_without_stealing_or_double_matching() {
rt::testing::check(|| {
let fast_base = cmp_baseline_row("a", 0.001, &vec![0.001, 0.001, 0.001]);
let slow_base = cmp_baseline_row("a", 0.014, &vec![0.014, 0.014, 0.014]);
let mid_base = cmp_baseline_row("b", 0.005, &vec![0.005, 0.005, 0.005]);
let pair: Vec<BaselineRow> = vec![fast_base.clone(), slow_base.clone()];
// Unchanged duplicate-label suite must not compare the 14 ms row against the 1 ms row.
let same = comparison_report_for(vec![comparison_arm("a", 1_000_000, 3), comparison_arm("a", 14_000_000, 3)], rt::clone_vec(&pair))?;
let same_md = render_markdown(&same);
let want_row = "| `a` | 1.00x | 1.00..1.00x | = 1.00 | 0.0% | no significant diff (p = 1.00) |";
assert!(same_md.contains(&*rt::text(&[&want_row, &"\n", &want_row, &"\n"])));
let Some(same_cmp) = &same.comparison else {
assert!(false);
return Ok(());
};
assert_eq!(same_cmp.regressions, 0);
assert_matched_baseline(&same_cmp.rows[0], 0.001);
assert_matched_baseline(&same_cmp.rows[1], 0.014);
// Inserted row between or before duplicates stays unmatched and cannot steal a labeled slot.
let inserted = comparison_report_for(vec![comparison_arm("a", 1_000_000, 3), comparison_arm("b", 5_000_000, 3), comparison_arm("a", 14_000_000, 3)], rt::clone_vec(&pair))?;
let Some(ins_cmp) = &inserted.comparison else {
assert!(false);
return Ok(());
};
assert_matched_baseline(&ins_cmp.rows[0], 0.001);
assert!(ins_cmp.rows[1].status == ComparisonStatus::MissingBaseline);
assert!(matches!(ins_cmp.rows[1].p_value, None));
assert_matched_baseline(&ins_cmp.rows[2], 0.014);
let prepended = comparison_report_for(vec![comparison_arm("b", 5_000_000, 3), comparison_arm("a", 1_000_000, 3), comparison_arm("a", 14_000_000, 3)], rt::clone_vec(&pair))?;
let Some(pre_cmp) = &prepended.comparison else {
assert!(false);
return Ok(());
};
assert!(pre_cmp.rows[0].status == ComparisonStatus::MissingBaseline);
assert!(matches!(pre_cmp.rows[0].p_value, None));
assert_matched_baseline(&pre_cmp.rows[1], 0.001);
assert_matched_baseline(&pre_cmp.rows[2], 0.014);
// Removed middle row still pairs [a, a] against the two "a" rows in [a, b, a].
let removed = comparison_report_for(vec![comparison_arm("a", 1_000_000, 3), comparison_arm("a", 14_000_000, 3)], vec![fast_base.clone(), mid_base.clone(), slow_base.clone()])?;
let Some(rem_cmp) = &removed.comparison else {
assert!(false);
return Ok(());
};
assert_matched_baseline(&rem_cmp.rows[0], 0.001);
assert_matched_baseline(&rem_cmp.rows[1], 0.014);
// Extra duplicate is missing; renamed row still falls back to an unused slot at its position.
let extra = comparison_report_for(vec![comparison_arm("a", 1_000_000, 3), comparison_arm("a", 14_000_000, 3), comparison_arm("a", 20_000_000, 3)], pair)?;
let Some(ext_cmp) = &extra.comparison else {
assert!(false);
return Ok(());
};
assert_matched_baseline(&ext_cmp.rows[0], 0.001);
assert_matched_baseline(&ext_cmp.rows[1], 0.014);
assert!(ext_cmp.rows[2].status == ComparisonStatus::MissingBaseline);
assert!(matches!(ext_cmp.rows[2].p_value, None));
let renamed = comparison_report_for(vec![comparison_arm("a", 1_000_000, 3), comparison_arm("renamed", 5_000_000, 3)], vec![fast_base, mid_base])?;
let Some(ren_cmp) = &renamed.comparison else {
assert!(false);
return Ok(());
};
assert_matched_baseline(&ren_cmp.rows[0], 0.001);
assert_matched_baseline(&ren_cmp.rows[1], 0.005);
Ok(())
});
}

#[test]
fn a_one_run_candidate_reports_no_samples_and_omits_p_value_across_json_markdown_and_text() {
rt::testing::check(|| {
let base = cmp_baseline_row("tool", 0.01, &vec![0.009, 0.01, 0.01, 0.01, 0.011]);
let rep = comparison_report_for(vec![comparison_arm("tool", 20_000_000, 1)], vec![base])?;
let json = render_json(&rep);
assert!(json.contains("\"status\": \"no samples\""));
assert!(!json.contains("\"p_value\""));
let decoded = rt::json::decode::<SuiteReport>(&json)?;
let Some(dec_cmp) = &decoded.comparison else {
assert!(false);
return Ok(());
};
assert!(matches!(dec_cmp.rows[0].p_value, None));
let md = render_markdown(&rep);
let want_md = "| 0.50x | 0.50..0.50x | n/a | +100.0% | ";
assert!(md.contains(&*rt::text(&[&want_md, &"fewer than 2 current samples: not judged |"])));
assert!(!md.contains("= 1.00"));
let term = render_terminal(&rep, false, false);
assert!(term.contains("fewer than 2 current samples: not judged"));
assert!(!term.contains("p ="));
let Some(cmp) = &rep.comparison else {
assert!(false);
return Ok(());
};
let row = &cmp.rows[0];
assert!(row.status == ComparisonStatus::NoSamples);
assert!(matches!(row.p_value, None));
assert!(!row.significant);
assert!(!row.regression);
assert!(row.direction == ComparisonDirection::None);
assert!(row.ci_lo == row.ratio);
assert!(row.ci_hi == row.ratio);
assert_eq!(&*row.verdict, "fewer than 2 current samples: not judged");
// Both sides with one sample report both in the verdict and still omit p_value.
let one_base = cmp_baseline_row("tool", 0.01, &vec![0.01]);
let both = comparison_report_for(vec![comparison_arm("tool", 20_000_000, 1)], vec![one_base])?;
let Some(both_cmp) = &both.comparison else {
assert!(false);
return Ok(());
};
assert!(both_cmp.rows[0].status == ComparisonStatus::NoBaselineSamples);
assert!(matches!(both_cmp.rows[0].p_value, None));
assert_eq!(&*both_cmp.rows[0].verdict, "fewer than 2 baseline and current samples: not judged");
Ok(())
});
}

#[test]
fn a_skewed_series_whose_mean_and_median_disagree_is_mixed_never_a_false_fail_on_regression() {
rt::testing::check(|| {
let base_s: Vec<f64> = vec![0.099, 0.1, 0.1, 0.1, 0.101];
let rows: Vec<BaselineRow> = vec![cmp_baseline_row("tool", 0.1, &base_s)];
let base_rows = &rows[..];
// Eleven 110 ms runs over nine cold 5 ms runs: the median (110 ms) says slower while the mean
// (62.75 ms) says faster, and Welch is significant. The signs disagree, so this is mixed, and
// no --fail-on-regression gate may fire on it.
let mut cur_s: Vec<f64> = Vec::with_capacity(20);
for _ in 0..11u64 {
cur_s.push(0.110);
}
for _ in 0..9u64 {
cur_s.push(0.005);
}
let row = compare_row(0, "tool", false, 0.110, &cur_s, base_rows, Some(0));
assert!(row.status == ComparisonStatus::Compared && row.direction == ComparisonDirection::Mixed);
assert!(row.significant);
let Some(pv) = row.p_value else {
assert!(false);
return Ok(());
};
assert!(pv < 0.05);
assert!(row.delta_pct > 0.0);
assert!(!row.regression);
assert!(row.verdict.contains("mixed"));
let gate: ComparisonReport = finalize_comparison(vec![row], Str::lit("base.json"), Some(0.0));
assert!(!gate.failed && gate.regressions == 0);
Ok(())
});
}

#[test]
fn compare_rejects_empty_hyperfine_json_wrong_schema_versions_and_malformed_result_rows_with_exit_2() {
rt::testing::check(|| {
{
let _layer_73 = rt::sys::SystemFs::provide();
let _layer_74 = rt::sys::SystemEnv::provide();
let _layer_75 = rt::sys::stdio::Null::provide();
let _layer_76 = rt::sys::SystemProcess::provide();
let _layer_77 = rt::sys::clock::Live::provide();
let _layer_78 = rt::sys::random::Fixed::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_bad_base")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let empty_obj: Str = rt::path::join(&dir, "empty.json");
rt::fs_ops::write_atomic(&empty_obj, b"{}\n")?;
assert!(matches!(load_baseline(&empty_obj.clone()), Err(m) if m.contains("schema")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), empty_obj, Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("true")]), 2);
let hf_json: Str = rt::path::join(&dir, "hyperfine.json");
rt::fs_ops::write_atomic(&hf_json, b"{\"results\":[{\"command\":\"true\",\"mean\":0.001,\"median\":0.001,\"times\":[0.001,0.001]}]}\n")?;
assert!(matches!(load_baseline(&hf_json.clone()), Err(m) if m.contains("schema")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), hf_json, Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("true")]), 2);
let v0_json: Str = rt::path::join(&dir, "v0.json");
rt::fs_ops::write_atomic(&v0_json, b"{\"schema\":\"bbench.v0\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":0.001}}]}\n")?;
assert!(matches!(load_baseline(&v0_json.clone()), Err(m) if m.contains("bbench.v0")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), v0_json, Str::lit("true")]), 2);
let no_rows: Str = rt::path::join(&dir, "no_rows.json");
rt::fs_ops::write_atomic(&no_rows, b"{\"schema\":\"bbench.v1\",\"results\":[]}\n")?;
assert!(matches!(load_baseline(&no_rows.clone()), Err(m) if m.contains("no results")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), no_rows, Str::lit("true")]), 2);
let bad_row: Str = rt::path::join(&dir, "bad_row.json");
rt::fs_ops::write_atomic(&bad_row, b"{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\"}]}\n")?;
assert!(matches!(load_baseline(&bad_row.clone()), Err(m) if m.contains("unusable median")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), bad_row, Str::lit("true")]), 2);
// Negative samples_s without stats (and with stats) must fail closed with exit 2.
let neg_only: Str = rt::path::join(&dir, "neg_only.json");
rt::fs_ops::write_atomic(&neg_only, b"{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"samples_s\":[-1,-1,-1]}]}\n")?;
assert!(matches!(load_baseline(&neg_only.clone()), Err(_)));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("3"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), neg_only, Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("true")]), 2);
let neg_with_med: Str = rt::path::join(&dir, "neg_with_med.json");
rt::fs_ops::write_atomic(&neg_with_med, b"{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":0.01},\"samples_s\":[-1,-1,-1]}]}\n")?;
assert!(matches!(load_baseline(&neg_with_med.clone()), Err(m) if m.contains("samples_s")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("3"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), neg_with_med, Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("true")]), 2);
// Rows carrying only raw `samples` (without `median_s` / `samples_s`) must fail closed with exit 2.
let empty_samples: Str = rt::path::join(&dir, "empty_samples.json");
rt::fs_ops::write_atomic(&empty_samples, b"{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"samples\":[{},{}]}]}\n")?;
assert!(matches!(load_baseline(&empty_samples.clone()), Err(_)));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("3"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), empty_samples, Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("true")]), 2);
// Zero or negative median_s, or missing sample arrays, must fail closed with exit 2.
let zero_med: Str = rt::path::join(&dir, "zero_med.json");
rt::fs_ops::write_atomic(&zero_med, b"{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":0.0},\"samples_s\":[0.01,0.01]}]}\n")?;
assert!(matches!(load_baseline(&zero_med.clone()), Err(m) if m.contains("median")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("3"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), zero_med, Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("true")]), 2);
let neg_med: Str = rt::path::join(&dir, "neg_med.json");
rt::fs_ops::write_atomic(&neg_med, b"{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":-0.01},\"samples_s\":[0.01,0.01]}]}\n")?;
assert!(matches!(load_baseline(&neg_med.clone()), Err(m) if m.contains("negative")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("3"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), neg_med, Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("true")]), 2);
let no_samples: Str = rt::path::join(&dir, "no_samples.json");
rt::fs_ops::write_atomic(&no_samples, b"{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":0.01}}]}\n")?;
assert!(matches!(load_baseline(&no_samples.clone()), Err(m) if m.contains("no timing samples")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("3"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), no_samples, Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("true")]), 2);
// Valid bbench --json export round-trips cleanly into --compare on Unix.
{
let live_base: Str = rt::path::join(&dir, "live_base.json");
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("3"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--json"), live_base.clone(), Str::lit("/usr/bin/true")]), 0);
assert!(load_baseline(&live_base.clone()).is_ok());
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("3"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), live_base, Str::lit("--fail-on-regression"), Str::lit("1000"), Str::lit("/usr/bin/true")]), 0);
Ok(())
}
}
});
}

#[test]
fn spawn_failures_report_real_os_errors_instead_of_bogus_wait4_echild() {
rt::testing::check(|| {
{
let _layer_79 = rt::sys::SystemFs::provide();
let _layer_80 = rt::sys::SystemEnv::provide();
let _layer_81 = rt::sys::stdio::Null::provide();
let _layer_82 = rt::sys::SystemProcess::provide();
let _layer_83 = rt::sys::clock::Live::provide();
let _layer_84 = rt::sys::random::Fixed::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_spawn_err")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
// Missing binary in timed mode.
let o_miss: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("no_such_binary_xyz_123")])?;
assert!(matches!(execute_suite(&o_miss), Err(SuiteError::Process(message)) if message.contains("no_such_binary_xyz_123") && message.contains("failed to spawn") && !message.contains("wait4 failed")));
// Missing shell via -S.
let o_sh: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("-S"), Str::lit("no_such_shell_xyz_123"), Str::lit("true")])?;
assert!(matches!(execute_suite(&o_sh), Err(SuiteError::Process(message)) if message.contains("no_such_shell_xyz_123") && message.contains("failed to spawn") && !message.contains("wait4 failed")));
// Missing --prepare hook.
let o_prep: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--prepare"), Str::lit("no_such_prep_xyz_123"), Str::lit("true")])?;
assert!(matches!(execute_suite(&o_prep), Err(SuiteError::Process(message)) if message.contains("--prepare") && message.contains("no_such_prep_xyz_123") && !message.contains("wait4 failed")));
{
// Non-executable file as command.
let noexec: Str = rt::path::join(&dir, "noexec.sh");
rt::fs_ops::write_atomic(&noexec, b"#!/bin/sh\necho hi\n")?;
let o_noexec: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), noexec.clone()])?;
assert!(matches!(execute_suite(&o_noexec), Err(SuiteError::Process(message)) if message.contains("failed to spawn") && !message.contains("wait4 failed")));
// Directory as command.
let o_dir: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), dir.clone()])?;
assert!(matches!(execute_suite(&o_dir), Err(SuiteError::Process(message)) if message.contains("failed to spawn") && !message.contains("wait4 failed")));
// Missing binary in parity preflight (2-command mode).
let o_par: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("/usr/bin/true"), Str::lit("no_such_binary_xyz_123")])?;
assert!(matches!(execute_suite(&o_par), Err(SuiteError::Process(message)) if message.contains("no_such_binary_xyz_123") && message.contains("failed to spawn") && !message.contains("wait4 failed")));
Ok(())
}
}
});
}

#[test]
fn render_terminal_inverts_ratio_and_ci_bounds_when_paired_verdict_is_slower() {
rt::testing::check(|| {
// Unpaired medians pick `win` (100 ms < 101 ms), while paired ratios `other / win` are
// [0.92 x5, 0.94 x2, 0.96 x7, 1.01 x1] (median 0.96, clean/unimodal, CI [0.92, 0.96]).
let mut win_samples: Vec<Sample> = Vec::new();
let mut other_samples: Vec<Sample> = Vec::new();
for i in 0u64..15 {
let (w_ns, o_ns): (u64, u64) = if i < 5 {
(100_000_000, 92_000_000)
} else if i < 7 {
(100_000_000, 94_000_000)
} else if i == 7 {
(100_000_000, 101_000_000)
} else {
(200_000_000, 192_000_000)
};
win_samples.push(mk_sample(i, w_ns, 1024, 0, 0));
other_samples.push(mk_sample(i, o_ns, 1024, 0, 0));
}
let v: PerfVerdict = compute_speedup(&other_samples, &win_samples);
assert!(matches!(v, PerfVerdict::Slower { .. }));
let (ts_w, rs_w, _) = summarize_samples(&win_samples, 0, RunOrigin::Live);
let (ts_o, rs_o, _) = summarize_samples(&other_samples, 0, RunOrigin::Live);
assert!(ts_w.median_s < ts_o.median_s);
let par_ok: ParityRecord = ParityRecord { checked: false, status: Str::lit("SKIPPED"), matches_baseline: true, exit_code: 0, stdout_bytes: 0, stdout_blake3: Str::new(), sorted: false, reason: Str::new(), parity_hash: None, digest: None };
let rep: SuiteReport = SuiteReport { schema: Str::from(SCHEMA_V1), version: Str::from(VERSION), host: HostInfo { os: Str::lit("Linux"), kernel: Str::lit("6.12.0"), arch: Str::lit("x86_64"), cpu: Str::lit("Test"), cores: 4, load_1m: None, loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, cpu_governor: None, smt_active: None, thp: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) }, config: ConfigSummary { warmup: 0, runs: 15, order: Str::lit("ABBA"), seed: None, shell: Str::lit("none"), verify: false, verify_sort: false, ignore_failure: false, cwd: None, stdin_file: None, hw: false, max_load: None, locked: false, pinned_cpu: None, parity_hash: None, isa_mode: None, isa_deps: None, tier: None, cpu_target: None, bytes: None, strict_hw_mux: None, ingested_jsonl: None }, parity_checked: false, parity_ok: true, results: vec![{ let item_86__ = par_ok.clone(); let item_87__ = Vec::new(); let item_88__ = samples_seconds(&win_samples); CommandReport { index: 0, name: Str::lit("win"), command: Str::lit("win"), is_baseline: true, disqualified: false, parity: item_86__, binary: None, stats: ts_w, resources: rs_w, speedup: None, welch: None, warnings: item_87__, samples: win_samples, samples_s: item_88__, hw: None, bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None } }, { let item_89__ = Vec::new(); let item_90__ = samples_seconds(&other_samples); CommandReport { index: 1, name: Str::lit("other"), command: Str::lit("other"), is_baseline: false, disqualified: false, parity: par_ok, binary: None, stats: ts_o, resources: rs_o, speedup: None, welch: None, warnings: item_89__, samples: other_samples, samples_s: item_90__, hw: None, bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None } }], comparison: None, caveats: Vec::new(), hw_mux_min_pct: None, hw_mux_status: HwMuxStatus::Unavailable, publication_tier: Str::lit("exploratory"), tier_reasons: Vec::new(), notes: Vec::new() };
let term: Str = render_terminal(&rep, false, false);
assert!(term.contains("1.04x slower than other"));
assert!(term.contains("95% CI: 1.04x .. 1.09x"));
assert!(!term.contains("0.96x slower than"));
Ok(())
});
}

#[test]
fn is_regular_file_rejects_special_files_while_following_symlinks_to_regular_files() {
rt::testing::check(|| {
{
let _layer_91 = rt::sys::SystemFs::provide();
let _layer_92 = rt::sys::SystemEnv::provide();
let _layer_93 = rt::sys::stdio::Null::provide();
let _layer_94 = rt::sys::SystemProcess::provide();
let _layer_95 = rt::sys::clock::Live::provide();
let _layer_96 = rt::sys::random::Fixed::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_reg_file")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let reg: Str = rt::path::join(&dir, "reg.bin");
let missing: Str = rt::path::join(&dir, "missing");
rt::fs_ops::write_atomic(&reg.clone(), b"ok")?;
assert!(!is_regular_file(&dir));
assert!(is_regular_file(&reg.clone()));
assert!(!is_regular_file(&missing));
{
assert!(!is_regular_file("/dev/zero"));
assert!(!is_regular_file("/dev/null"));
assert!(is_regular_file("/bin/sh"));
let dfd: DirFd = rt::DirFd::open_dir(&dir)?;
let mut dfd_scope = Scoped::new(dfd, rt::DirFd::close_quiet);
let dfd = &mut *dfd_scope;
rt::os::symlinkat("/dev/zero", dfd, "link_zero")?;
rt::os::symlinkat(&reg.clone(), dfd, "link_reg")?;
rt::os::symlinkat(&missing, dfd, "link_dangling")?;
assert!(!is_regular_file(&rt::path::join(&dir, "link_zero")));
assert!(is_regular_file(&rt::path::join(&dir, "link_reg")));
assert!(!is_regular_file(&rt::path::join(&dir, "link_dangling")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--bin"), Str::lit("/dev/zero"), Str::lit("/usr/bin/true")]), 2);
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--bin"), Str::lit("/dev/null"), Str::lit("/usr/bin/true")]), 2);
Ok(())
}
}
});
}

#[test]
fn has_exe_suffix_and_is_win_batch_ext_never_slice_mid_utf_8_on_non_ascii_paths() {
rt::testing::check(|| {
assert!(!has_exe_suffix("C:\\d\\éaaa"));
assert!(!has_exe_suffix("éexe"));
assert!(!has_exe_suffix("€exe"));
assert!(!has_exe_suffix("😀exe"));
assert!(has_exe_suffix("C:\\d\\é.EXE"));
assert!(!is_win_batch_ext("éaaa..."));
assert!(!is_win_batch_ext("ébat.. "));
assert!(!is_win_batch_ext("€cmd."));
assert!(!is_win_batch_ext("😀bat"));
assert!(is_win_batch_ext("é.BAT.. "));
assert!(is_win_batch_ext("é.cmd"));
Ok(())
});
}

#[test]
fn baseline_validation_and_welch_test_reject_out_of_range_or_non_finite_samples_without_bogus_significance() {
rt::testing::check(|| {
let inf: f64 = 1.0 / 0.0;
let nan: f64 = f64::NAN;
let ok: Vec<f64> = vec![0.05, 0.05];
let v_inf: Vec<f64> = vec![inf, inf];
let v_nan: Vec<f64> = vec![nan, 1.0];
let v_var_ovf: Vec<f64> = vec![1.0e200, 2.0e200];
let v_mean_ovf: Vec<f64> = vec![0.0, 1.0e308, 1.0e308];
let w_inf: WelchTest = welch_test(&v_inf, &ok);
assert!(w_inf.p_value == 1.0 && !w_inf.significant && w_inf.t_stat == 0.0);
let w_nan: WelchTest = welch_test(&v_nan, &ok);
assert!(w_nan.p_value == 1.0 && !w_nan.significant && w_nan.t_stat == 0.0);
let w_var_ovf: WelchTest = welch_test(&v_var_ovf, &ok);
assert!(w_var_ovf.p_value == 1.0 && !w_var_ovf.significant && w_var_ovf.t_stat == 0.0);
let w_mean_ovf: WelchTest = welch_test(&v_mean_ovf, &ok);
assert!(w_mean_ovf.p_value == 1.0 && !w_mean_ovf.significant && w_mean_ovf.t_stat == 0.0);
// Scaled Welch-Satterthwaite df avoids overflow/underflow to NaN, and overflowing t fails closed.
let v_df_ovf: Vec<f64> = vec![1.0e100, 1.0e100 + 1.0e90];
let v_zero: Vec<f64> = vec![0.0, 0.0];
let w_df_ovf: WelchTest = welch_test(&v_df_ovf, &v_zero);
assert!(approx_eq(w_df_ovf.df, 1.0, 1.0e-12) && w_df_ovf.t_stat.is_finite() && w_df_ovf.p_value < 0.001 && w_df_ovf.significant);
let v_df_udf: Vec<f64> = vec![1.0e-85, 2.0e-85];
let w_df_udf: WelchTest = welch_test(&v_df_udf, &ok);
assert!(approx_eq(w_df_udf.df, 1.0, 1.0e-12) && w_df_udf.t_stat.is_finite() && w_df_udf.p_value < 0.001 && w_df_udf.significant);
let v_t_hi: Vec<f64> = vec![0.8e308, 0.8e308];
let v_t_lo: Vec<f64> = vec![0.0, 0.1];
let w_t_ovf: WelchTest = welch_test(&v_t_hi, &v_t_lo);
assert!(w_t_ovf.t_stat == 0.0 && w_t_ovf.df == 0.0 && w_t_ovf.p_value == 1.0 && !w_t_ovf.significant);
// Unequal counts of identical 50 ms samples stay non-significant (p = 1) with no rounding drift.
let const_rows: Vec<BaselineRow> = vec![cmp_baseline_row("tool", 0.05, &vec![0.05, 0.05])];
let mut cur10_samples: Vec<Sample> = Vec::new();
for i in 0u64..10 {
cur10_samples.push(mk_sample(i, 50_000_000, 1024, 0, 0));
}
let cur10_s: Vec<f64> = samples_seconds(&cur10_samples);
let const_row = compare_row(0, "tool", false, 0.05, &cur10_s, &const_rows, Some(0));
assert!(const_row.p_value == Some(1.0));
assert!(!const_row.significant);
assert!(const_row.direction == ComparisonDirection::None);
let huge_rows: Vec<BaselineRow> = vec![cmp_baseline_row("tool", 0.05, &vec![1.0e300, 1.0e300])];
let cur_s: Vec<f64> = vec![0.06, 0.06];
let row = compare_row(0, "tool", false, 0.06, &cur_s, &huge_rows, Some(0));
assert!(row.status == ComparisonStatus::NoBaselineSamples);
assert!(!row.significant);
assert!(matches!(row.p_value, None));
assert!(row.direction == ComparisonDirection::None);
assert!(!row.regression);
assert_eq!(&*row.verdict, "invalid baseline samples: not judged");
let tiny_rows: Vec<BaselineRow> = vec![cmp_baseline_row("tool", 1.0e-310, &vec![1.0e-310, 1.0e-310])];
let tiny_row = compare_row(0, "tool", false, 0.05, &cur_s, &tiny_rows, Some(0));
assert!(tiny_row.ratio.is_finite() && tiny_row.delta_pct.is_finite() && !tiny_row.significant && !tiny_row.regression);
{
let _layer_98 = rt::sys::SystemFs::provide();
let _layer_99 = rt::sys::SystemEnv::provide();
let _layer_100 = rt::sys::stdio::Null::provide();
let _layer_101 = rt::sys::SystemProcess::provide();
let _layer_102 = rt::sys::clock::Live::provide();
let _layer_103 = rt::sys::random::Fixed::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_huge_base")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let path: Str = rt::path::join(&dir, "huge.json");
rt::fs_ops::write_atomic(&path, b"{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":0.05},\"samples_s\":[1e300,1e300]}]}\n")?;
assert!(matches!(load_baseline(&path.clone()), Err(m) if m.contains("samples_s")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("2"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), path, Str::lit("/usr/bin/true")]), 2);
let tiny_path: Str = rt::path::join(&dir, "tiny.json");
rt::fs_ops::write_atomic(&tiny_path, b"{\"schema\":\"bbench.v1\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":1e-310},\"samples_s\":[1e-310,1e-310]}]}\n")?;
assert!(matches!(load_baseline(&tiny_path.clone()), Err(m) if m.contains("unusable median")));
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("2"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--compare"), tiny_path, Str::lit("--fail-on-regression"), Str::lit("5"), Str::lit("/usr/bin/true")]), 2);
Ok(())
}
});
}

#[test]
fn build_schedule_and_parse_cli_reject_overflowing_and_oversized_schedules() {
rt::testing::check(|| {
let huge: u64 = 4_611_686_018_427_387_904;
assert_eq!(build_schedule(4, huge, Order::Abba, 1).len() as u64, 0);
assert_eq!(build_schedule(4, huge, Order::Sequential, 1).len() as u64, 0);
assert_eq!(build_schedule(4, huge, Order::Random, 1).len() as u64, 0);
assert!((match 'try_104: {
let _ = match parse_cli(&vec![Str::lit("--runs"), Str::lit("4611686018427387904"), Str::lit("a"), Str::lit("b"), Str::lit("c"), Str::lit("d")]) { Ok(v) => v, Err(e) => break 'try_104 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_105: {
let _ = match parse_cli(&vec![Str::lit("--min-runs"), Str::lit("4611686018427387904"), Str::lit("a"), Str::lit("b"), Str::lit("c"), Str::lit("d")]) { Ok(v) => v, Err(e) => break 'try_105 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_106: {
let _ = match parse_cli(&vec![Str::lit("--runs"), Str::lit("250001"), Str::lit("a"), Str::lit("b"), Str::lit("c"), Str::lit("d")]) { Ok(v) => v, Err(e) => break 'try_106 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
let _ = parse_cli(&vec![Str::lit("--runs"), Str::lit("250000"), Str::lit("a"), Str::lit("b"), Str::lit("c"), Str::lit("d")])?;
Ok(())
});
}

#[test]
fn comparisonstatus_and_comparisondirection_preserve_exact_bbench_v1_wire_strings_and_reject_invalid_values() {
rt::testing::check(|| {
let statuses: Vec<(ComparisonStatus, Str)> = vec![(ComparisonStatus::Compared, Str::lit("\"compared\"")), (ComparisonStatus::MissingBaseline, Str::lit("\"missing baseline\"")), (ComparisonStatus::Disqualified, Str::lit("\"disqualified\"")), (ComparisonStatus::NoSamples, Str::lit("\"no samples\"")), (ComparisonStatus::NoBaselineSamples, Str::lit("\"no baseline samples\""))];
for (st, wire) in statuses.iter() {
assert_eq!(&*rt::json::encode::<ComparisonStatus>(st), AsRef::<str>::as_ref(&wire));
assert!(rt::json::decode::<ComparisonStatus>(wire)? == *st);
}
assert!((match 'try_108: {
let _ = match rt::json::decode::<ComparisonStatus>("\"Compared\"") { Ok(v) => v, Err(e) => break 'try_108 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Bad { .. }) => true, }));
assert!((match 'try_109: {
let _ = match rt::json::decode::<ComparisonStatus>("\"unknown\"") { Ok(v) => v, Err(e) => break 'try_109 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Bad { .. }) => true, }));
assert!((match 'try_110: {
let _ = match rt::json::decode::<ComparisonStatus>("42") { Ok(v) => v, Err(e) => break 'try_110 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Bad { .. }) => true, }));
let dirs: Vec<(ComparisonDirection, Str)> = vec![(ComparisonDirection::Slower, Str::lit("\"slower\"")), (ComparisonDirection::Faster, Str::lit("\"faster\"")), (ComparisonDirection::Mixed, Str::lit("\"mixed\"")), (ComparisonDirection::None, Str::lit("\"none\""))];
for (d, wire) in dirs.iter() {
assert_eq!(&*rt::json::encode::<ComparisonDirection>(d), AsRef::<str>::as_ref(&wire));
assert!(rt::json::decode::<ComparisonDirection>(wire)? == *d);
}
assert!((match 'try_112: {
let _ = match rt::json::decode::<ComparisonDirection>("\"Slower\"") { Ok(v) => v, Err(e) => break 'try_112 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Bad { .. }) => true, }));
assert!((match 'try_113: {
let _ = match rt::json::decode::<ComparisonDirection>("\"sideways\"") { Ok(v) => v, Err(e) => break 'try_113 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Bad { .. }) => true, }));
assert!((match 'try_114: {
let _ = match rt::json::decode::<ComparisonDirection>("null") { Ok(v) => v, Err(e) => break 'try_114 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Bad { .. }) => true, }));
// Zero-duration current median emits "no samples" and round-trips cleanly inside ComparisonRow.
let base_rows: Vec<BaselineRow> = vec![cmp_baseline_row("tool", 0.05, &vec![0.049, 0.051])];
let cur_zero: Vec<f64> = vec![0.0, 0.0];
let row = compare_row(0, "tool", false, 0.0, &cur_zero, &base_rows, Some(0));
assert!(row.status == ComparisonStatus::NoSamples && row.direction == ComparisonDirection::None);
let encoded: Str = rt::json::encode::<ComparisonRow>(&row);
assert!(encoded.contains("\"status\":\"no samples\""));
assert!(encoded.contains("\"direction\":\"none\""));
assert!(rt::json::decode::<ComparisonRow>(&encoded)? == row);
Ok(())
});
}

#[test]
fn suiteerror_routes_cli_input_failures_to_exit_2_and_runtime_failures_to_exit_1() {
rt::testing::check(|| {
let e_path: SuiteError = SuiteError::InvalidPath(Str::lit("--cwd '/nope': missing"));
let e_base: SuiteError = SuiteError::InvalidBaseline(Str::lit("--compare '/nope': missing"));
let e_bin: SuiteError = SuiteError::InvalidBinary(Str::lit("--bin '/nope': missing"));
let e_proc: SuiteError = SuiteError::Process(Str::lit("failed to spawn 'x'"));
let e_cmd: SuiteError = SuiteError::CommandFailed(Str::lit("command 'x' failed"));
assert!(e_path.exit_code() == 2 && e_path.message() == "--cwd '/nope': missing");
assert!(e_base.exit_code() == 2 && e_base.message() == "--compare '/nope': missing");
assert!(e_bin.exit_code() == 2 && e_bin.message() == "--bin '/nope': missing");
assert!(e_proc.exit_code() == 1 && e_proc.message() == "failed to spawn 'x'");
assert!(e_cmd.exit_code() == 1 && e_cmd.message() == "command 'x' failed");
{
let _layer_115 = rt::sys::SystemFs::provide();
let _layer_116 = rt::sys::SystemEnv::provide();
let _layer_117 = rt::sys::stdio::Null::provide();
let _layer_118 = rt::sys::SystemProcess::provide();
let _layer_119 = rt::sys::clock::Live::provide();
let _layer_120 = rt::sys::random::Fixed::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_suite_err")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let o_cwd: BenchOptions = parse_cli(&vec![Str::lit("--cwd"), rt::text(&[&dir, &"/nope"]), Str::lit("/bin/true")])?;
assert!(matches!(execute_suite(&o_cwd), Err(SuiteError::InvalidPath(message)) if message.contains("--cwd")));
let o_stdin: BenchOptions = parse_cli(&vec![Str::lit("--stdin"), rt::text(&[&dir, &"/nope"]), Str::lit("/bin/true")])?;
assert!(matches!(execute_suite(&o_stdin), Err(SuiteError::InvalidPath(message)) if message.contains("--stdin")));
let o_cmp: BenchOptions = parse_cli(&vec![Str::lit("--compare"), rt::text(&[&dir, &"/nope.json"]), Str::lit("/bin/true")])?;
assert!(matches!(execute_suite(&o_cmp), Err(SuiteError::InvalidBaseline(message)) if message.contains("--compare")));
let o_bin: BenchOptions = parse_cli(&vec![Str::lit("--bin"), rt::text(&[&dir, &"/nope"]), Str::lit("/bin/true")])?;
assert!(matches!(execute_suite(&o_bin), Err(SuiteError::InvalidBinary(message)) if message.contains("--bin")));
{
let o_fail: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("-S"), Str::lit("sh"), Str::lit("exit 3")])?;
assert!(matches!(execute_suite(&o_fail), Err(SuiteError::CommandFailed(message)) if message.contains("exit 3")));
Ok(())
}
}
});
}

#[test]
fn cleanup_hook_still_runs_when_parity_or_timed_spawn_fails_and_stays_skipped_when_prepare_fails() {
rt::testing::check(|| {
{
let _layer_121 = rt::sys::SystemFs::provide();
let _layer_122 = rt::sys::SystemEnv::provide();
let _layer_123 = rt::sys::stdio::Null::provide();
let _layer_124 = rt::sys::SystemProcess::provide();
let _layer_125 = rt::sys::clock::Live::provide();
let _layer_126 = rt::sys::random::Fixed::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_cleanup_fail")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let marker: Str = rt::path::join(&dir, "marker");
// Parity capture spawn failure: prepare creates marker, spawn fails, cleanup must remove marker.
let o_par: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--prepare"), rt::text(&[&"touch ", &marker]), Str::lit("--cleanup"), rt::text(&[&"rm -f ", &marker]), Str::lit("no_such_binary_xyz_123"), Str::lit("/bin/true")])?;
assert!(matches!(execute_suite(&o_par), Err(SuiteError::Process(message)) if message.contains("failed to spawn")));
assert!(!rt::os::exists(&marker)?);
// Timed spawn failure with --no-verify: cleanup removes marker and primary spawn error survives.
let o_timed: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--prepare"), rt::text(&[&"touch ", &marker]), Str::lit("--cleanup"), rt::text(&[&"rm -f ", &marker]), Str::lit("no_such_binary_xyz_123")])?;
assert!(matches!(execute_suite(&o_timed), Err(SuiteError::Process(message)) if message.contains("failed to spawn")));
assert!(!rt::os::exists(&marker)?);
// Prepare failure: cleanup must NOT run.
let o_prep: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--prepare"), Str::lit("no_such_prep_xyz_123"), Str::lit("--cleanup"), rt::text(&[&"touch ", &marker]), Str::lit("/bin/true")])?;
assert!(matches!(execute_suite(&o_prep), Err(SuiteError::Process(message)) if message.contains("--prepare")));
assert!(!rt::os::exists(&marker)?);
Ok(())
}
});
}

#[test]
fn resolve_unix_exec_path_finds_executable_in_path_skips_non_exec_dirs_and_preserves_slash_paths() {
rt::testing::check(|| {
{
let _layer_129 = rt::sys::SystemFs::provide();
let _layer_130 = rt::sys::SystemEnv::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_path_res")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let d_noexec: Str = rt::path::join(&dir, "noexec");
let d_subdir: Str = rt::path::join(&dir, "subdir");
let d_exec: Str = rt::path::join(&dir, "exec");
rt::sys::fs::create_dir(&d_noexec)?;
rt::sys::fs::create_dir(&d_subdir)?;
rt::sys::fs::create_dir(&d_exec)?;
rt::sys::fs::create_dir(&rt::path::join(&d_subdir, "tool"))?;
let noexec_tool: Str = rt::path::join(&d_noexec, "tool");
rt::fs_ops::write_atomic(&noexec_tool.clone(), b"#!/bin/sh\n")?;
let ne_fd: Fd = rt::sys::fs::open(&noexec_tool, OpenHow::Read)?;
let ne_ok: bool = match 'try_127: {
match rt::os::fchmod(ne_fd.raw, 420) { Ok(v) => v, Err(e) => break 'try_127 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
rt::sys::fs::close(ne_fd)?;
assert!(ne_ok);
let exec_tool: Str = rt::path::join(&d_exec, "tool");
rt::fs_ops::write_atomic(&exec_tool.clone(), b"#!/bin/sh\n")?;
let ex_fd: Fd = rt::sys::fs::open(&exec_tool, OpenHow::Read)?;
let ex_ok: bool = match 'try_128: {
match rt::os::fchmod(ex_fd.raw, 493) { Ok(v) => v, Err(e) => break 'try_128 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
rt::sys::fs::close(ex_fd)?;
assert!(ex_ok);
let path_env: Str = rt::text(&[&":", &d_noexec, &":", &d_subdir, &":", &d_exec]);
assert!(resolve_unix_exec_path("tool", &path_env) == Ok(exec_tool));
assert!(resolve_unix_exec_path("tool", &d_noexec) == Ok(Str::lit("tool")));
assert!(resolve_unix_exec_path("missing_tool", &path_env) == Ok(Str::lit("missing_tool")));
assert!(resolve_unix_exec_path("tool", "") == Ok(Str::lit("tool")));
assert!(resolve_unix_exec_path("./tool", &path_env) == Ok(Str::lit("./tool")));
assert!(resolve_unix_exec_path("/abs/tool", &path_env) == Ok(Str::lit("/abs/tool")));
Ok(())
}
});
}

#[test]
fn parse_cli_and_round_helpers_validate_output_min_time_min_runs_and_max_runs() {
rt::testing::check(|| {
let o_def: BenchOptions = parse_cli(&vec![Str::lit("/bin/true")])?;
assert!(matches!(o_def.output, OutputMode::Null) && o_def.min_time_s == Some(3.0) && o_def.min_runs == 10 && matches!(o_def.max_runs, None));
let o_exact: BenchOptions = parse_cli(&vec![Str::lit("-r"), Str::lit("5"), Str::lit("--output"), Str::lit("pipe"), Str::lit("/bin/true")])?;
assert!(matches!(o_exact.output, OutputMode::Pipe) && matches!(o_exact.min_time_s, None) && effective_runs(&o_exact) == 5);
let o_eq: BenchOptions = parse_cli(&vec![Str::lit("--output=pipe"), Str::lit("--min-time"), Str::lit("0.25"), Str::lit("--min-runs"), Str::lit("4"), Str::lit("--max-runs"), Str::lit("50"), Str::lit("/bin/true")])?;
assert!(matches!(o_eq.output, OutputMode::Pipe) && o_eq.min_time_s == Some(0.25) && o_eq.min_runs == 4 && o_eq.max_runs == Some(50));
// --max-runs below default min-runs (10) lowers the floor when --min-runs is omitted.
let o_cap: BenchOptions = parse_cli(&vec![Str::lit("--max-runs"), Str::lit("4"), Str::lit("/bin/true")])?;
assert!(o_cap.min_runs == 4 && o_cap.max_runs == Some(4));
// Invalid flag values and conflicting combinations are rejected.
assert!((match 'try_131: {
let _ = match parse_cli(&vec![Str::lit("--output"), Str::lit("bogus"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_131 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_132: {
let _ = match parse_cli(&vec![Str::lit("--min-time"), Str::lit("-0.1"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_132 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_133: {
let _ = match parse_cli(&vec![Str::lit("--min-time"), Str::lit("nan"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_133 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_134: {
let _ = match parse_cli(&vec![Str::lit("--min-time"), Str::lit("inf"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_134 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_135: {
let _ = match parse_cli(&vec![Str::lit("-r"), Str::lit("3"), Str::lit("--min-time"), Str::lit("1"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_135 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_136: {
let _ = match parse_cli(&vec![Str::lit("--max-runs"), Str::lit("0"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_136 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_137: {
let _ = match parse_cli(&vec![Str::lit("--min-runs"), Str::lit("6"), Str::lit("--max-runs"), Str::lit("4"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_137 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_138: {
let _ = match parse_cli(&vec![Str::lit("-r"), Str::lit("6"), Str::lit("--max-runs"), Str::lit("4"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_138 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
// Stopping condition respects min_runs floor, min_time budget, and max_runs cap.
assert_eq!(min_time_to_ns(None), 0);
assert_eq!(min_time_to_ns(Some(0.0)), 0);
assert_eq!(min_time_to_ns(Some(0.5)), 500_000_000);
assert_eq!(effective_max_runs(2, 10, None), 10_000);
assert_eq!(effective_max_runs(2, 10, Some(50)), 50);
assert!(should_continue_rounds(2, 5, 100, 9_999, 100));
assert!(should_continue_rounds(5, 5, 100, 50, 100));
assert!(!should_continue_rounds(5, 5, 100, 100, 100));
assert!(!should_continue_rounds(10, 5, 10, 10, 1_000_000));
assert!(!should_continue_rounds(5, 5, 100, 0, 0));
Ok(())
});
}

#[test]
fn e2e_output_pipe_drains_64_kib_stdout_without_deadlock_and_min_time_respects_min_runs_and_max_runs() {
rt::testing::check(|| {
{
let _layer_139 = rt::sys::SystemFs::provide();
let _layer_140 = rt::sys::SystemEnv::provide();
let _layer_141 = rt::sys::stdio::Null::provide();
let _layer_142 = rt::sys::SystemProcess::provide();
let _layer_143 = rt::sys::clock::Live::provide();
let _layer_144 = rt::sys::random::Fixed::provide();

let o_pipe: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("1"), Str::lit("-r"), Str::lit("2"), Str::lit("-q"), Str::lit("--output"), Str::lit("pipe"), Str::lit("--shell"), Str::lit("sh"), Str::lit("dd if=/dev/zero bs=65536 count=4 2>/dev/null")])?;
let Ok((rep_pipe, code_pipe)) = execute_suite(&o_pipe) else {
assert!(false);
return Ok(());
};
assert!(code_pipe == 0 && rep_pipe.config.runs == 2 && rep_pipe.results[0].samples.len() == 2);
let o_null: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("2"), Str::lit("-q"), Str::lit("--output"), Str::lit("null"), Str::lit("--shell"), Str::lit("sh"), Str::lit("dd if=/dev/zero bs=65536 count=4 2>/dev/null")])?;
assert!(matches!(execute_suite(&o_null), Ok((_, 0))));
// Budget stops cleanly at --max-runs when --min-time would otherwise run longer.
let o_capped: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--min-runs"), Str::lit("2"), Str::lit("--min-time"), Str::lit("10"), Str::lit("--max-runs"), Str::lit("4"), Str::lit("/usr/bin/true"), Str::lit("/usr/bin/true")])?;
let Ok((rep_cap, code_cap)) = execute_suite(&o_capped) else {
assert!(false);
return Ok(());
};
assert!(code_cap == 0 && rep_cap.config.runs == 4);
assert!(rep_cap.results[0].samples.len() == 4 && rep_cap.results[1].samples.len() == 4);
// ABBA round ordering preserved across dynamic rounds: [0, 3, 4, 7] and [1, 2, 5, 6].
assert!(rep_cap.results[0].samples.iter().map(|s| s.seq).collect::<Vec<_>>() == vec![0, 3, 4, 7]);
assert!(rep_cap.results[1].samples.iter().map(|s| s.seq).collect::<Vec<_>>() == vec![1, 2, 5, 6]);
// --min-time runs past --min-runs for fast commands and honors the floor.
let o_budget: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-q"), Str::lit("--min-runs"), Str::lit("2"), Str::lit("--min-time"), Str::lit("0.05"), Str::lit("--max-runs"), Str::lit("500"), Str::lit("/usr/bin/true")])?;
let Ok((rep_bud, code_bud)) = execute_suite(&o_budget) else {
assert!(false);
return Ok(());
};
assert!(code_bud == 0 && rep_bud.config.runs >= 2 && rep_bud.config.runs <= 500);
Ok(())
}
});
}

#[test]
fn order_sequential_stays_blocked_without_runs_and_rejects_explicit_min_time_0() {
rt::testing::check(|| {
assert!((match 'try_145: {
let _ = match parse_cli(&vec![Str::lit("--order"), Str::lit("sequential"), Str::lit("--min-time"), Str::lit("1"), Str::lit("/usr/bin/true"), Str::lit("/usr/bin/true")]) { Ok(v) => v, Err(e) => break 'try_145 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
let o_zero: BenchOptions = parse_cli(&vec![Str::lit("--order"), Str::lit("sequential"), Str::lit("--min-time"), Str::lit("0"), Str::lit("--min-runs"), Str::lit("2"), Str::lit("/usr/bin/true")])?;
assert!(o_zero.min_time_s == Some(0.0));
let o_neg_zero: BenchOptions = parse_cli(&vec![Str::lit("--order"), Str::lit("sequential"), Str::lit("--min-time"), Str::lit("-0.0"), Str::lit("--min-runs"), Str::lit("2"), Str::lit("/usr/bin/true")])?;
assert!(o_neg_zero.min_time_s == Some(0.0));
{
let _layer_146 = rt::sys::SystemFs::provide();
let _layer_147 = rt::sys::SystemEnv::provide();
let _layer_148 = rt::sys::stdio::Null::provide();
let _layer_149 = rt::sys::SystemProcess::provide();
let _layer_150 = rt::sys::clock::Live::provide();
let _layer_151 = rt::sys::random::Fixed::provide();

let o_seq: BenchOptions = parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--order"), Str::lit("sequential"), Str::lit("--min-runs"), Str::lit("3"), Str::lit("/usr/bin/true"), Str::lit("/usr/bin/true")])?;
assert!(o_seq.min_time_s == Some(0.0));
let Ok((rep, code)) = execute_suite(&o_seq) else {
assert!(false);
return Ok(());
};
assert!(code == 0 && rep.config.runs == 3);
assert!(rep.results[0].samples.iter().map(|s| s.seq).collect::<Vec<_>>() == vec![0, 1, 2]);
assert!(rep.results[1].samples.iter().map(|s| s.seq).collect::<Vec<_>>() == vec![3, 4, 5]);
Ok(())
}
});
}

#[test]
fn parse_cli_validates_hw_max_load_and_lock_flags() {
rt::testing::check(|| {
let o_def: BenchOptions = parse_cli(&vec![Str::lit("/bin/true")])?;
assert!(!o_def.hw && matches!(o_def.max_load, None) && matches!(o_def.lock, LockMode::Off));
let o_bare: BenchOptions = parse_cli(&vec![Str::lit("--hw"), Str::lit("--lock"), Str::lit("--max-load"), Str::lit("0.5"), Str::lit("/bin/true")])?;
assert!(o_bare.hw && o_bare.max_load == Some(0.5) && matches!(o_bare.lock, LockMode::Default));
assert!(o_bare.commands.len() == 1 && o_bare.commands[0].raw == "/bin/true");
// Bare --lock immediately before positional commands preserves every command.
let o_two: BenchOptions = parse_cli(&vec![Str::lit("--lock"), Str::lit("./a"), Str::lit("./b")])?;
assert!(matches!(o_two.lock, LockMode::Default) && o_two.commands.len() == 2 && o_two.commands[0].raw == "./a" && o_two.commands[1].raw == "./b");
let o_dir: BenchOptions = parse_cli(&vec![Str::lit("--lock=/tmp/custom-lock"), Str::lit("--max-load"), Str::lit("-0.0"), Str::lit("/bin/true")])?;
assert!(o_dir.max_load == Some(0.0) && o_dir.lock == LockMode::Dir(Str::lit("/tmp/custom-lock")));
// Last flag wins for --lock and --max-load.
let o_last: BenchOptions = parse_cli(&vec![Str::lit("--lock=/tmp/first"), Str::lit("--lock"), Str::lit("--max-load"), Str::lit("1.0"), Str::lit("--max-load"), Str::lit("2.5"), Str::lit("/bin/true")])?;
assert!(matches!(o_last.lock, LockMode::Default) && o_last.max_load == Some(2.5));
// Invalid --max-load and --lock inputs are rejected as usage errors.
assert!((match 'try_152: {
let _ = match parse_cli(&vec![Str::lit("--max-load"), Str::lit("-0.5"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_152 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_153: {
let _ = match parse_cli(&vec![Str::lit("--max-load=-0.5"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_153 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_154: {
let _ = match parse_cli(&vec![Str::lit("--max-load"), Str::lit("nan"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_154 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_155: {
let _ = match parse_cli(&vec![Str::lit("--max-load"), Str::lit("inf"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_155 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_156: {
let _ = match parse_cli(&vec![Str::lit("--max-load"), Str::lit("-inf"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_156 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_157: {
let _ = match parse_cli(&vec![Str::lit("--max-load"), Str::lit("nope"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_157 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_158: {
let _ = match parse_cli(&vec![Str::lit("--lock="), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_158 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert!((match 'try_159: {
let _ = match parse_cli(&vec![Str::lit("--lock=bad\x00dir"), Str::lit("/bin/true")]) { Ok(v) => v, Err(e) => break 'try_159 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), }));
assert_eq!(SuiteError::LoadTooHigh(Str::lit("busy")).exit_code(), 2);
assert_eq!(SuiteError::LockFailed(Str::lit("held")).exit_code(), 2);
assert!(check_max_load_phase(Some(0.5), None, "").is_ok());
assert!(check_max_load_phase(Some(0.5), Some(0.5), "").is_ok());
assert!(matches!(check_max_load_phase(Some(0.51), Some(0.5), ""), Err(SuiteError::LoadTooHigh(message)) if message.contains("0.51") && message.contains("0.50")));
assert!(matches!(check_max_load_phase(None, Some(0.5), ""), Err(SuiteError::LoadTooHigh(message)) if message.contains("unable to read")));
Ok(())
});
}

#[test]
fn summarize_hw_and_renderers_format_hw_counter_medians_ipc_ratios_and_load_warnings() {
rt::testing::check(|| {
let plain: Sample = mk_sample(0, 1_000_000, 4096, 500_000, 100_000);
assert!(matches!(summarize_hw(&[plain.clone()]), None));
let s1: Sample = Sample { hw: Some(HwSample { instructions: Some(2_000_000), cycles: Some(1_000_000), branch_misses: Some(1_200), cache_misses: None, time_enabled: None, time_running: None }), ..plain.clone() };
let s2: Sample = Sample { hw: Some(HwSample { instructions: Some(4_000_000), cycles: Some(2_000_000), branch_misses: Some(2_400), cache_misses: None, time_enabled: None, time_running: None }), ..plain.clone() };
let s3: Sample = Sample { hw: Some(HwSample { instructions: Some(1_000_000), cycles: Some(500_000), branch_misses: Some(600), cache_misses: None, time_enabled: None, time_running: None }), ..plain.clone() };
let Some(hs_base) = summarize_hw(&[s1.clone(), s2, s3.clone()]) else {
assert!(false);
return Ok(());
};
assert!(hs_base.instructions_median == Some(2_000_000));
assert!(hs_base.cycles_median == Some(1_000_000));
assert!(hs_base.branch_misses_median == Some(1_200));
assert!(matches!(hs_base.ipc, Some(v) if approx_eq(v, 2.0, 1e-9)));
let s_zero: Sample = Sample { hw: Some(HwSample { instructions: Some(100), cycles: Some(0), branch_misses: None, cache_misses: None, time_enabled: None, time_running: None }), ..plain.clone() };
let Some(hs_zero) = summarize_hw(&[s_zero]) else {
assert!(false);
return Ok(());
};
assert!(matches!(hs_zero.ipc, None) && matches!(hs_zero.branch_misses_median, None));
assert!(matches!(compute_instructions_ratio(Some(2_000_000), Some(1_000_000)), Some(r) if approx_eq(r, 2.0, 1e-9)));
assert!(matches!(compute_instructions_ratio(Some(2_000_000), Some(0)), None));
assert!(matches!(compute_instructions_ratio(Some(0), Some(1_000_000)), Some(r0) if approx_eq(r0, 0.0, 1e-9)));
assert!(matches!(compute_instructions_ratio(None, Some(1_000_000)), None));
assert!(matches!(compute_instructions_ratio(Some(2_000_000), None), None));
let hs_cand: HwStats = HwStats { instructions_median: Some(1_000_000), cycles_median: Some(500_000), branch_misses_median: Some(600), ipc: Some(2.0), instructions_ratio: Some(2.0) };
let (ts, rs, _) = summarize_samples(&vec![plain], 0, RunOrigin::Live);
let par: ParityRecord = ParityRecord { checked: false, status: Str::lit("SKIPPED"), matches_baseline: true, exit_code: 0, stdout_bytes: 0, stdout_blake3: Str::new(), sorted: false, reason: Str::new(), parity_hash: None, digest: None };
let rep: SuiteReport = SuiteReport { schema: Str::from(SCHEMA_V1), version: Str::from(VERSION), host: HostInfo { os: Str::lit("Linux"), kernel: Str::lit("6.12.0"), arch: Str::lit("x86_64"), cpu: Str::lit("Test Zen4"), cores: 8, load_1m: Some(2.35), loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, cpu_governor: None, smt_active: None, thp: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) }, config: ConfigSummary { warmup: 0, runs: 1, order: Str::lit("ABBA"), seed: None, shell: Str::lit("none"), verify: false, verify_sort: false, ignore_failure: false, cwd: None, stdin_file: None, hw: true, max_load: Some(4.0), locked: true, pinned_cpu: None, parity_hash: None, isa_mode: None, isa_deps: None, tier: None, cpu_target: None, bytes: None, strict_hw_mux: None, ingested_jsonl: None }, parity_checked: false, parity_ok: true, results: vec![CommandReport { index: 0, name: Str::lit("base"), command: Str::lit("base"), is_baseline: true, disqualified: false, parity: par.clone(), binary: None, stats: ts, resources: rs.clone(), hw: Some(hs_base), speedup: None, welch: None, warnings: Vec::new(), samples: vec![s1], samples_s: vec![0.001], bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None }, CommandReport { index: 1, name: Str::lit("cand"), command: Str::lit("cand"), is_baseline: false, disqualified: false, parity: par, binary: None, stats: ts, resources: rs, hw: Some(hs_cand), speedup: None, welch: None, warnings: Vec::new(), samples: vec![s3], samples_s: vec![0.001], bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None }], comparison: None, notes: vec![Str::lit("high host load: 1-minute load average is 2.35 (> 1.0); timings may be noisy")], caveats: Vec::new(), hw_mux_min_pct: None, hw_mux_status: HwMuxStatus::Unavailable, publication_tier: Str::lit("exploratory"), tier_reasons: Vec::new() };
let term: Str = render_terminal(&rep, false, false);
assert!(term.contains("load 2.35 (> 1.0)") && term.contains("Hardware counters") && term.contains("1.00M (2.00x)") && term.contains("2.00"));
let md: Str = render_markdown(&rep);
assert!(md.contains("**2.35** (> 1.0)") && md.contains("### Hardware counters") && md.contains("1.00M (2.00x)") && md.contains("**Note:**"));
let decoded: SuiteReport = rt::json::decode::<SuiteReport>(&render_json(&rep))?;
assert!(decoded == rep);
Ok(())
});
}

#[test]
fn e2e_max_load_lock_and_hw_integrate_with_std_perf() {
rt::testing::check(|| {
{
let _layer_163 = rt::sys::SystemFs::provide();
let _layer_164 = rt::sys::SystemEnv::provide();
let _layer_165 = rt::sys::stdio::Null::provide();
let _layer_166 = rt::sys::SystemProcess::provide();
let _layer_167 = rt::sys::clock::Live::provide();
let _layer_168 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_perf_wire")?;
let end_160__ = 'defer_160: {
let lock_dir: Str = rt::text(&[&dir, &"/epoch-lock"]);
// High --max-load passes, acquires and releases --lock, and records host.load_1m.
let o_ok: BenchOptions = match parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("2"), Str::lit("-q"), Str::lit("--max-load"), Str::lit("9999.0"), rt::text(&[&"--lock=", &lock_dir]), Str::lit("/usr/bin/true")]) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) };
let Ok((rep_ok, code_ok)) = execute_suite(&o_ok) else {
assert!(false);
break 'defer_160 Ok(());
};
assert!(code_ok == 0 && rep_ok.host.load_1m.is_some() && rep_ok.config.locked && rep_ok.config.max_load == Some(9999.0));
assert!(matches!(match rt::EpochLock::peek(&lock_dir.clone()) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) }, Some(rec) if matches!(rec.state, EpochState::Released)));
// When host 1-minute load is positive, --max-load 0.0 refuses to run with exit 2 and releases --lock.
if let Some(cur_load) = rep_ok.host.load_1m && cur_load > 0.0 {
let o_busy: BenchOptions = match parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--max-load"), Str::lit("0.0"), rt::text(&[&"--lock=", &lock_dir]), Str::lit("/usr/bin/true")]) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) };
assert!(matches!(execute_suite(&o_busy), Err(SuiteError::LoadTooHigh(message)) if message.contains("exceeds --max-load")));
assert!(matches!(match rt::EpochLock::peek(&lock_dir.clone()) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) }, Some(rec2) if matches!(rec2.state, EpochState::Released)));
}
// Contended --lock fails cleanly with exit 2 naming the live holder.
{
let held: EpochLock = match rt::EpochLock::try_acquire(&lock_dir.clone(), "other-agent", EpochLockConfig { stale_after_ns: 600_000_000_000 }) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) };
let mut held_scope = Scoped::new(held, rt::EpochLock::release_quiet);
let held = &mut *held_scope;
let o_contend: BenchOptions = match parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), rt::text(&[&"--lock=", &lock_dir]), Str::lit("/usr/bin/true")]) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) };
assert!(matches!(execute_suite(&o_contend), Err(SuiteError::LockFailed(message)) if message.contains("other-agent")));
}
// A failing command still releases --lock without masking the command error.
let o_fail: BenchOptions = match parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), rt::text(&[&"--lock=", &lock_dir]), Str::lit("-S"), Str::lit("sh"), Str::lit("exit 3")]) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) };
assert!(matches!(execute_suite(&o_fail), Err(SuiteError::CommandFailed(..))));
assert!(matches!(match rt::EpochLock::peek(&lock_dir.clone()) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) }, Some(rec3) if matches!(rec3.state, EpochState::Released)));
// Losing the lock during a run is reported as LockFailed (exit 2) instead of returning locked=true.
let o_lost: BenchOptions = match parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), rt::text(&[&"--lock=", &lock_dir]), Str::lit("-S"), Str::lit("sh"), rt::text(&[&"rm -f '", &lock_dir, &"'/*.lock"])]) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) };
assert!(matches!(execute_suite(&o_lost), Err(SuiteError::LockFailed(message)) if message.contains("lock lost")));
// --hw succeeds either with counter readings or a clear fallback note when PMU is refused/unsupported.
let o_hw: BenchOptions = match parse_cli(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("3"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--hw"), Str::lit("/usr/bin/true"), Str::lit("/usr/bin/true")]) { Ok(v) => v, Err(e) => break 'defer_160 Err(e.into()) };
let Ok((rep_hw, code_hw)) = execute_suite(&o_hw) else {
assert!(false);
break 'defer_160 Ok(());
};
assert!(code_hw == 0 && rep_hw.config.hw);
match &rep_hw.results[0].hw {
Some(hs) => {
assert!((hs.instructions_median.is_some() || hs.cycles_median.is_some() || hs.branch_misses_median.is_some()));
assert!(render_markdown(&rep_hw).contains("### Hardware counters"));
Ok(())
},
None => {
let mut has_note: bool = false;
for n in rep_hw.notes.iter() {
if n.starts_with("--hw:") {
has_note = true;
}
}
assert!(has_note);
Ok(())
},
}
};
let _ = match 'try_162: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_162 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_160__
}
});
}

#[test]
fn suitelock_renews_at_stale_after_ns_4_and_reports_locklost_on_renew_and_release() {
rt::testing::check(|| {
{
let _layer_170 = rt::sys::MemFs::provide();
let _layer_171 = rt::sys::clock::Test::provide();

let cfg: EpochLockConfig = EpochLockConfig { stale_after_ns: 1_000 };
{
let lease: SuiteLock = match acquire_suite_lock(Some(Str::lit("/bench-lock")), cfg) {
Ok(v) => v,
Err(_) => {
assert!(false);
return Ok(());
},
};
let mut lease_scope = Scoped::new(lease, release_suite_lock_quiet);
let lease = &mut *lease_scope;
assert!(matches!(rt::EpochLock::peek("/bench-lock")?, Some(r1) if r1.epoch == 1 && matches!(r1.state, EpochState::Held)));
// Before stale_after_ns / 4 (250 ns), renew is a no-op.
rt::sys::clock::Test::advance(rt::time::nanos(200));
assert!(suite_lock_renew_if_due(lease).is_ok());
assert!(matches!(rt::EpochLock::peek("/bench-lock")?, Some(r1b) if r1b.epoch == 1));
// At/past 250 ns, renew publishes epoch 2 and resets the timer.
rt::sys::clock::Test::advance(rt::time::nanos(100));
assert!(suite_lock_renew_if_due(lease).is_ok());
assert!(matches!(rt::EpochLock::peek("/bench-lock")?, Some(r2) if r2.epoch == 2 && matches!(r2.state, EpochState::Held)));
// After going stale and being reclaimed by another owner, renew reports LockFailed without overwriting the new holder.
rt::sys::clock::Test::advance(rt::time::nanos(1_000));
let thief: EpochLock = rt::EpochLock::try_acquire("/bench-lock", "thief", cfg)?;
let mut thief_scope = Scoped::new(thief, rt::EpochLock::release_quiet);
let thief = &mut *thief_scope;
let renew_err: Result<(), SuiteError> = suite_lock_renew_if_due(lease);
assert!(matches!(&renew_err, Err(SuiteError::LockFailed(message)) if message.contains("lock lost") && message.contains("epoch 3")));
assert!(matches!(rt::EpochLock::peek("/bench-lock")?, Some(rt) if rt.epoch == 3 && rt.owner == "thief" && matches!(rt.state, EpochState::Held)));
}
// Releasing a reclaimed lease on the success path also reports LockFailed.
{
let lease2: SuiteLock = match acquire_suite_lock(Some(Str::lit("/bench-lock-2")), cfg) {
Ok(v) => v,
Err(_) => {
assert!(false);
return Ok(());
},
};
let thief2: EpochLock = {
let end_169__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_169: {
rt::Flow::Value({
rt::sys::clock::Test::advance(rt::time::nanos(1_000));
match rt::EpochLock::try_acquire("/bench-lock-2", "thief-2", cfg) { Ok(v) => v, Err(e) => break 'defer_169 rt::Flow::Return(Err(e.into())) }
})
};

match end_169__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(left_169__) => {
if left_169__.is_err() {
release_suite_lock_quiet(lease2);
}
return left_169__
},
}
};
let mut thief2_scope = Scoped::new(thief2, rt::EpochLock::release_quiet);
let thief2 = &mut *thief2_scope;
let rel_err: Result<(), SuiteError> = release_suite_lock(lease2);
assert!(matches!(&rel_err, Err(SuiteError::LockFailed(message)) if message.contains("lock lost") && message.contains("epoch 2")));
Ok(())
}
}
});
}

#[test]
fn hook_shell_mode_for_and_parse_cli_run_prepare_cleanup_through_a_shell_even_in_direct_mode() {
rt::testing::check(|| {
assert!(matches!(hook_shell_mode_for(&ShellMode::Direct, 0), ShellMode::Shell(program) if program == "sh"));
assert!(matches!(hook_shell_mode_for(&ShellMode::Direct, 1), ShellMode::Shell(program) if program == "sh"));
let win_hook: ShellMode = hook_shell_mode_for(&ShellMode::Direct, 2);
assert!(matches!(&win_hook, ShellMode::Shell(program) if program == "cmd.exe"));
assert_eq!(&*win_build_cmdline_for(&vec![Str::lit("cmd.exe"), Str::lit("-c"), Str::lit("a && b")], "a && b", &win_hook), "cmd.exe /d /s /c \"a && b\"");
assert!(matches!(hook_shell_mode_for(&ShellMode::Shell(Str::lit("/bin/bash")), 0), ShellMode::Shell(program) if program == "/bin/bash"));
let want_sh: Str = {
Str::lit("sh")
};
let o_def: BenchOptions = parse_cli(&vec![Str::lit("--prepare"), Str::lit("a && b"), Str::lit("--cleanup"), Str::lit("c || d"), Str::lit("/bin/true")])?;
assert!(matches!(o_def.shell, ShellMode::Direct));
assert!(o_def.commands[0].argv == vec![Str::lit("/bin/true")]);
assert!(o_def.commands[0].prepare == Some(vec![want_sh.clone(), Str::lit("-c"), Str::lit("a && b")]));
assert!(o_def.commands[0].cleanup == Some(vec![want_sh.clone(), Str::lit("-c"), Str::lit("c || d")]));
let o_n: BenchOptions = parse_cli(&vec![Str::lit("-N"), Str::lit("--prepare"), Str::lit("echo x >> f"), Str::lit("/bin/true")])?;
assert!(matches!(o_n.shell, ShellMode::Direct));
assert!(o_n.commands[0].argv == vec![Str::lit("/bin/true")]);
assert!(o_n.commands[0].prepare == Some(vec![want_sh.clone(), Str::lit("-c"), Str::lit("echo x >> f")]));
let o_none: BenchOptions = parse_cli(&vec![Str::lit("--shell"), Str::lit("none"), Str::lit("--prepare"), Str::lit("a && b"), Str::lit("--prepare"), Str::lit("c && d"), Str::lit("/bin/true"), Str::lit("/bin/false")])?;
assert!(matches!(o_none.shell, ShellMode::Direct));
assert!(o_none.commands[0].prepare == Some(vec![want_sh.clone(), Str::lit("-c"), Str::lit("a && b")]));
assert!(o_none.commands[1].prepare == Some(vec![want_sh, Str::lit("-c"), Str::lit("c && d")]));
let o_bash: BenchOptions = parse_cli(&vec![Str::lit("--shell"), Str::lit("/bin/bash"), Str::lit("--prepare"), Str::lit("a && b"), Str::lit("true")])?;
assert!(matches!(&o_bash.shell, ShellMode::Shell(program) if program == "/bin/bash"));
assert!(o_bash.commands[0].prepare == Some(vec![Str::lit("/bin/bash"), Str::lit("-c"), Str::lit("a && b")]));
Ok(())
});
}

#[test]
fn e2e_prepare_and_cleanup_interpret_shell_operators_in_parity_and_timed_runs_while_commands_stay_direct() {
rt::testing::check(|| {
{
let _layer_172 = rt::sys::SystemFs::provide();
let _layer_173 = rt::sys::SystemEnv::provide();
let _layer_174 = rt::sys::stdio::Null::provide();
let _layer_175 = rt::sys::SystemProcess::provide();
let _layer_176 = rt::sys::clock::Live::provide();
let _layer_177 = rt::sys::random::Fixed::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_hook_shell")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let jpath: Str = rt::path::join(&dir, "stateful.json");
// Each candidate requires fresh state created by `&&` and `>` in --prepare, then deletes it,
// proving --prepare runs via `sh -c` before every candidate in both parity and timed rounds.
let code: u8 = exec_words(&vec![Str::lit("--warmup"), Str::lit("0"), Str::lit("--runs"), Str::lit("1"), Str::lit("--order"), Str::lit("abba"), Str::lit("--cwd"), dir.clone(), Str::lit("--prepare"), Str::lit("rm -rf work && mkdir -p work && printf 'fresh\\n' > work/state && printf 'P' >> trace"), Str::lit("--cleanup"), Str::lit("test ! -e work && printf 'C' >> trace"), Str::lit("-n"), Str::lit("cand-a"), Str::lit("sh -c 'printf \"A\" >> trace && cat work/state && rm -rf work'"), Str::lit("-n"), Str::lit("cand-b"), Str::lit("sh -c 'printf \"B\" >> trace && cat work/state && rm -rf work'"), Str::lit("--json"), jpath.clone()]);
assert_eq!(code, 0);
let rep: SuiteReport = rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&jpath).unwrap_or_default())?;
assert_eq!(&*rep.config.shell, "none");
assert!(rep.parity_checked && rep.parity_ok);
assert_eq!(rep.results.len() as u64, 2);
let trace: Str = rt::sys::fs::read_text(&rt::path::join(&dir, "trace")).unwrap_or_default();
let any_unprobed_floor: bool = rep.results[0].resources.peak_rss_floor_bytes.is_some() || rep.results[1].resources.peak_rss_floor_bytes.is_some();
// On Linux, `run_linux_rss_probe` runs each RSS-floored candidate once untimed under ptrace
// wrapped in `--prepare`/`--cleanup`, appending an extra `PAC`/`PBC` pass (or stopping
// after `--prepare` leaves `work` behind when ptrace is denied/unavailable before `exec`).
if cfg!(target_os = "linux") {
if any_unprobed_floor {
assert!((trace == "PACPBCPACPBCP" || trace == "PACPBCPACPBCPP" || trace == "PACPBCPACPBCPAC" || trace == "PACPBCPACPBCPBC" || trace == "PACPBCPACPBCPACP" || trace == "PACPBCPACPBCPPBC" || trace == "PACPBCPACPBCPACPBC"));
} else {
assert!(!rt::os::exists(&rt::path::join(&dir, "work"))?);
assert!((trace == "PACPBCPACPBC" || trace == "PACPBCPACPBCPAC" || trace == "PACPBCPACPBCPBC" || trace == "PACPBCPACPBCPACPBC"));
}
} else {
assert!(!rt::os::exists(&rt::path::join(&dir, "work"))?);
assert_eq!(&*trace, "PACPBCPACPBC");
}
// Benchmarked commands themselves stay direct (no shell interprets `&&` in `echo a && b`),
// while `--prepare` still appends via `>>` on every parity and timed invocation (plus up to
// one untimed Linux RSS probe per floored command).
let jdirect: Str = rt::path::join(&dir, "direct.json");
let code2: u8 = exec_words(&vec![Str::lit("--warmup"), Str::lit("0"), Str::lit("--runs"), Str::lit("1"), Str::lit("--cwd"), dir.clone(), Str::lit("--prepare"), Str::lit("printf 'x' >> ticks"), Str::lit("/bin/echo a && b"), Str::lit("/bin/echo a && b"), Str::lit("--json"), jdirect.clone()]);
assert_eq!(code2, 0);
let ticks: Str = rt::sys::fs::read_text(&rt::path::join(&dir, "ticks")).unwrap_or_default();
if cfg!(target_os = "linux") {
assert!((ticks == "xxxx" || ticks == "xxxxx" || ticks == "xxxxxx"));
} else {
assert_eq!(&*ticks, "xxxx");
}
let rep2: SuiteReport = rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&jdirect).unwrap_or_default())?;
assert_eq!(&*rep2.config.shell, "none");
assert!(rep2.parity_ok);
assert_eq!(rep2.results[0].parity.stdout_bytes, 7);
Ok(())
}
});
}

#[test]
fn rss_is_floored_parse_proc_vmhwm_bytes_fmt_rss_cell_and_floored_rss_medians() {
rt::testing::check(|| {
// Only Linux inherits the parent's pre-exec mm->hiwater_rss floor via wait4/posix_spawnp.
assert!(!rss_is_floored(false, 7_864_320, 7_864_320));
assert!(!rss_is_floored(false, 1_048_576, 7_864_320));
assert!(rss_is_floored(true, 7_864_320, 7_864_320));
assert!(rss_is_floored(true, 4_194_304, 7_864_320));
assert!(!rss_is_floored(true, 7_864_321, 7_864_320));
assert!(!rss_is_floored(true, 0, 7_864_320));
assert!(!rss_is_floored(true, 7_864_320, 0));
// /proc/<pid>/status VmHWM parsing (KiB -> bytes).
let status_ok: Str = Str::lit("Name:\ttrue\nVmPeak:\t   5120 kB\nVmHWM:\t   1408 kB\nVmRSS:\t   1280 kB\n");
assert!(parse_proc_vmhwm_bytes(&status_ok) == Some(1_441_792));
assert!(matches!(parse_proc_vmhwm_bytes("VmPeak:\t   5120 kB\nVmRSS:\t   1280 kB\n"), None));
assert!(matches!(parse_proc_vmhwm_bytes("VmHWM:\t      0 kB\n"), None));
assert!(matches!(parse_proc_vmhwm_bytes("VmHWM:\t    abc kB\n"), None));
assert!(matches!(parse_proc_vmhwm_bytes("VmHWM:\t   1408 MB\n"), None));
assert!(matches!(parse_proc_vmhwm_bytes("VmHWM:\t99999999999999999999 kB\n"), None));
assert!(matches!(parse_proc_vmhwm_bytes("VmHWM:\t18014398509481984 kB\n"), None));
// Table cell formatting with optional Linux RSS floor fallback.
assert_eq!(&*fmt_rss_cell(1_572_864, None), "1.50 MiB");
assert_eq!(&*fmt_rss_cell(1_572_864, Some(7_864_320)), "1.50 MiB");
assert_eq!(&*fmt_rss_cell(0, None), "n/a");
assert_eq!(&*fmt_rss_cell(0, Some(0)), "n/a");
assert_eq!(&*fmt_rss_cell(0, Some(7_864_320)), "<= 7.50 MiB");
// Even sample count spanning a 0 (floored/unavailable) sample keeps median 0 instead of halving.
let (_, rs_even, _) = summarize_samples(&vec![mk_sample(0, 1_000_000, 0, 0, 0), mk_sample(1, 1_000_000, 20_971_520, 0, 0)], 0, RunOrigin::Live);
assert_eq!(rs_even.peak_rss_median_bytes, 0);
assert_eq!(rs_even.peak_rss_max_bytes, 20_971_520);
// Majority measured samples still yield the true median.
let (_, rs_odd, _) = summarize_samples(&vec![mk_sample(0, 1_000_000, 0, 0, 0), mk_sample(1, 1_000_000, 20_971_520, 0, 0), mk_sample(2, 1_000_000, 23_068_672, 0, 0)], 0, RunOrigin::Live);
assert_eq!(rs_odd.peak_rss_median_bytes, 20_971_520);
// fill_floored_rss replaces only 0-byte samples and preserves above-floor measurements.
let mut samples: Vec<Sample> = vec![mk_sample(0, 1_000_000, 0, 0, 0), mk_sample(1, 1_000_000, 20_971_520, 0, 0)];
fill_floored_rss(&mut samples, 1_441_792);
assert_eq!(samples[0].peak_rss_bytes, 1_441_792);
assert_eq!(samples[1].peak_rss_bytes, 20_971_520);
// JSON round-trip preserves optional peak_rss_floor_bytes.
let rs_floor: ResourceStats = ResourceStats { peak_rss_floor_bytes: Some(7_864_320), ..rs_even };
let decoded_rs: ResourceStats = rt::json::decode::<ResourceStats>(&rt::json::encode::<ResourceStats>(&rs_floor))?;
assert!(decoded_rs == rs_floor);
Ok(())
});
}

#[test]
fn e2e_per_child_peak_rss_is_not_polluted_by_larger_prior_child_or_parent_rss() {
rt::testing::check(|| {
{
let _layer_179 = rt::sys::SystemFs::provide();
let _layer_180 = rt::sys::SystemEnv::provide();
let _layer_181 = rt::sys::stdio::Null::provide();
let _layer_182 = rt::sys::SystemProcess::provide();
let _layer_183 = rt::sys::clock::Live::provide();
let _layer_184 = rt::sys::random::Fixed::provide();

// Touch a 12 MiB buffer in this process so its ru_maxrss sits far above /usr/bin/true's ~1.5 MiB.
let bloat: Vec<u8> = vec![1; 12_582_912];
assert!(bloat[0] == 1 && bloat[12_582_911] == 1);
let parent_peak: u64 = rt::perf::peak_rss_bytes().unwrap_or(0);
assert!(parent_peak >= 12_582_912);
// A failed exec inside the Linux probe must never leak the parent's VmHWM.
if cfg!(target_os = "linux") {
let envp: Vec<Str> = rt::sys::inherited_env();
let miss: RssProbeResult = linux_probe_peak_rss("/nonexistent_bbench_probe_xyz", &vec![Str::lit("/nonexistent_bbench_probe_xyz")], &envp, "/dev/null", &None);
assert!(!matches!(miss, RssProbeResult::Measured(..)));
}
// Run a ~20 MiB child first (sequential), then /usr/bin/true and `sh -c true`.
let opts: BenchOptions = parse_cli(&vec![Str::lit("--warmup"), Str::lit("0"), Str::lit("--runs"), Str::lit("2"), Str::lit("--order"), Str::lit("sequential"), Str::lit("--no-verify"), Str::lit("-q"), Str::lit("-n"), Str::lit("big"), Str::lit("/bin/sh -c 'dd if=/dev/zero bs=20971520 count=1 of=/dev/null'"), Str::lit("-n"), Str::lit("tiny"), Str::lit("/usr/bin/true"), Str::lit("-n"), Str::lit("sh-true"), Str::lit("/bin/sh -c true")])?;
let Ok((rep, code)) = execute_suite(&opts) else {
assert!(false);
return Ok(());
};
assert!(code == 0 && rep.results.len() == 3);
let big_res = &rep.results[0].resources;
if big_res.peak_rss_median_bytes == 0 {
// Only possible on Linux when ptrace probing is blocked AND parent_peak >= child RSS.
assert!(cfg!(target_os = "linux") && big_res.peak_rss_floor_bytes.is_some());
} else {
assert!(big_res.peak_rss_median_bytes >= 12_582_912);
}
let tiny_res = &rep.results[1].resources;
let sh_res = &rep.results[2].resources;
if tiny_res.peak_rss_median_bytes == 0 {
assert!(cfg!(target_os = "linux"));
assert!(matches!(tiny_res.peak_rss_floor_bytes, Some(f) if f >= 12_582_912));
let mut has_note: bool = false;
for n in rep.notes.iter() {
if n.starts_with("Peak RSS:") {
has_note = true;
}
}
assert!(has_note);
assert!(render_terminal(&rep, false, true).contains("<= "));
Ok(())
} else {
assert!(tiny_res.peak_rss_median_bytes < 8_388_608);
assert!(tiny_res.peak_rss_median_bytes < parent_peak);
assert!(matches!(tiny_res.peak_rss_floor_bytes, None));
assert!(sh_res.peak_rss_median_bytes > 0 && sh_res.peak_rss_median_bytes < parent_peak);
if big_res.peak_rss_median_bytes >= 12_582_912 {
assert!(tiny_res.peak_rss_median_bytes < big_res.peak_rss_median_bytes);
};
Ok(())
}
}
});
}

#[test]
fn parse_cli_accepts_fairness_upgrade_flags_and_rejects_invalid_combinations() {
rt::testing::check(|| {
let ok: BenchOptions = parse_cli(&vec![Str::lit("--pin"), Str::lit("2"), Str::lit("--verify-hash"), Str::lit("sha256"), Str::lit("--check-isa"), Str::lit("--tier"), Str::lit("idiomatic-safe"), Str::lit("--cpu-target"), Str::lit("x86-64-v3"), Str::lit("--caveat"), Str::lit("caveat one"), Str::lit("--caveat"), Str::lit("caveat two"), Str::lit("--bytes"), Str::lit("1048576"), Str::lit("--coded-bytes"), Str::lit("500000"), Str::lit("--coded-bytes"), Str::lit("400000"), Str::lit("/bin/true"), Str::lit("/bin/true")])?;
assert!(ok.pin_cpu == Some(2));
assert!(matches!(ok.verify_hash, ParityHash::Sha256));
assert!(matches!(ok.isa_mode, IsaMode::Check));
assert!(ok.tier == Some(BenchTier::IdiomaticSafe));
assert!(ok.cpu_target == Some(Str::lit("x86-64-v3")));
assert!(ok.caveats.len() == 2 && ok.caveats[0] == "caveat one" && ok.caveats[1] == "caveat two");
assert!(ok.input_bytes == Some(1_048_576));
assert!(ok.coded_bytes.len() == 2 && ok.coded_bytes[0] == 500_000 && ok.coded_bytes[1] == 400_000);
let forbid: BenchOptions = parse_cli(&vec![Str::lit("--forbid-avx512"), Str::lit("--tier"), Str::lit("strict-1to1"), Str::lit("/bin/true")])?;
assert!(matches!(forbid.isa_mode, IsaMode::ForbidAvx512) && forbid.tier == Some(BenchTier::Strict1To1));
let ing: BenchOptions = parse_cli(&vec![Str::lit("--ingest-jsonl"), Str::lit("samples.jsonl"), Str::lit("--strict-hw-mux"), Str::lit("--tier"), Str::lit("unchecked"), Str::lit("-n"), Str::lit("b"), Str::lit("-n"), Str::lit("a"), Str::lit("--bin"), Str::lit("/bin/true"), Str::lit("--coded-bytes"), Str::lit("10"), Str::lit("--coded-bytes"), Str::lit("20")])?;
assert!(ing.ingest_jsonl == Some(Str::lit("samples.jsonl")));
assert!(matches!(ing.hw_mux, HwMuxMode::Strict));
assert!(ing.tier == Some(BenchTier::Unchecked));
assert!(ing.ingest_names.len() == 2 && ing.ingest_bins.len() == 1 && ing.commands.is_empty());
let bad_cases: Vec<Vec<Str>> = vec![vec![Str::lit("--pin"), Str::lit("1024"), Str::lit("/bin/true")], vec![Str::lit("--pin"), Str::lit("9999"), Str::lit("/bin/true")], vec![Str::lit("--pin"), Str::lit("0"), Str::lit("--ingest-jsonl"), Str::lit("samples.jsonl")], vec![Str::lit("--verify-hash"), Str::lit("md5"), Str::lit("/bin/true")], vec![Str::lit("--tier"), Str::lit("unknown-tier"), Str::lit("/bin/true")], vec![Str::lit("--cpu-target"), Str::lit("   "), Str::lit("/bin/true")], vec![Str::lit("--caveat"), Str::new(), Str::lit("/bin/true")], vec![Str::lit("--bytes"), Str::lit("0"), Str::lit("/bin/true")], vec![Str::lit("--coded-bytes"), Str::lit("10"), Str::lit("--coded-bytes"), Str::lit("20"), Str::lit("/bin/true")], vec![Str::lit("--ingest-jsonl"), Str::lit("samples.jsonl"), Str::lit("/bin/true")], vec![Str::lit("--ingest-jsonl"), Str::new(), Str::lit("/bin/true")]];
for args in bad_cases.iter() {
let rejected: bool = match 'try_186: {
let _ = match parse_cli(args) { Ok(v) => v, Err(e) => break 'try_186 Err(e) };
Ok(false)
} { Ok(v) => v, Err(u) => matches!(u.kind, heme_cli::UsageKind::Error(..)), };
assert!(rejected);
}
Ok(())
});
}

pub fn first_set_cpu(mask: &LinuxCpuSet) -> Option<u64> {
for w in 0..16u64 {
let word: u64 = mask.bits[w as usize];
if word != 0 {
for b in 0..64u64 {
if ((word >> b) & 1) != 0 {
return Some(w * 64 + b);
}
}
}
}
None
}

#[test]
fn cpu_affinity_mask_helpers_linux_pin_restore_and_invalid_cpu_rejection() {
rt::testing::check(|| {
assert!(matches!(linux_cpu_set_single(1024), None));
let Some(m0) = linux_cpu_set_single(0) else {
assert!(false);
return Ok(());
};
assert!(m0.bits[0] == 1 && m0.bits[1] == 0 && first_set_cpu(&m0) == Some(0));
let Some(m65) = linux_cpu_set_single(65) else {
assert!(false);
return Ok(());
};
assert!(m65.bits[1] == 2 && m65.bits[0] == 0 && first_set_cpu(&m65) == Some(65));
let Some(m1023) = linux_cpu_set_single(1023) else {
assert!(false);
return Ok(());
};
assert!(m1023.bits[15] == (1u64 << 63u64) && m1023.bits[14] == 0 && first_set_cpu(&m1023) == Some(1023));
assert!(matches!(first_set_cpu(&LinuxCpuSet { bits: [0u64; 16] }), None));
assert!(linux_sched_affinity_nr_for(Some(CpuArch::X86_64), AffinityOp::Get) == Some(204));
assert!(linux_sched_affinity_nr_for(Some(CpuArch::X86_64), AffinityOp::Set) == Some(203));
assert!(linux_sched_affinity_nr_for(Some(CpuArch::Aarch64), AffinityOp::Get) == Some(123));
assert!(linux_sched_affinity_nr_for(Some(CpuArch::Aarch64), AffinityOp::Set) == Some(122));
assert!(matches!(linux_sched_affinity_nr_for(None, AffinityOp::Get), None));
assert!(matches!(linux_sched_affinity_nr_for(None, AffinityOp::Set), None));
{
if !cfg!(target_os = "linux") {
match acquire_cpu_pin(Some(0)) {
Ok(g) => {
release_cpu_pin(g);
assert!(false);
},
Err(e) => { assert!(matches!(e, SuiteError::Unsupported(..))); },
}
return Ok(());
}
let Ok(orig) = linux_current_affinity() else {
assert!(false);
return Ok(());
};
let Some(target_cpu) = first_set_cpu(&orig) else {
assert!(false);
return Ok(());
};
let Some(want_mask) = linux_cpu_set_single(target_cpu) else {
assert!(false);
return Ok(());
};
match acquire_cpu_pin(Some(target_cpu)) {
Ok(g) => {
let mut g_scope = Scoped::new(g, release_cpu_pin);
let g = &mut *g_scope;
let mut probe: LinuxCpuSet = LinuxCpuSet { bits: [0u64; 16] };
assert!(matches!(linux_sched_getaffinity_128(0, &mut probe), Ok(())));
assert!(probe == want_mask);
},
Err(_) => {
assert!(false);
return Ok(());
},
}
let Ok(after) = linux_current_affinity() else {
assert!(false);
return Ok(());
};
assert!(after == orig);
// 1024 exceeds the 128-byte cpu_set_t (1024 bits), so acquire_cpu_pin rejects it unconditionally.
match acquire_cpu_pin(Some(1024)) {
Ok(g) => {
release_cpu_pin(g);
assert!(false);
},
Err(e) => { assert!(matches!(e, SuiteError::Unsupported(..))); },
}
let Ok(unchanged) = linux_current_affinity() else {
assert!(false);
return Ok(());
};
assert!(unchanged == orig);
// Wrapper guards reject out-of-range PIDs (EINVAL) and zero mask.bits before getaffinity.
let mut dirty: LinuxCpuSet = LinuxCpuSet { bits: [u64::MAX; 16] };
assert!(matches!(linux_sched_getaffinity_128(-1, &mut dirty), Err(c1) if c1 == libc::EINVAL));
assert!(matches!(linux_sched_getaffinity_128(2_147_483_648, &mut dirty), Err(c2) if c2 == libc::EINVAL));
assert!(matches!(linux_sched_setaffinity_128(-1, &mut dirty), Err(c3) if c3 == libc::EINVAL));
assert!(matches!(linux_sched_setaffinity_128(2_147_483_648, &mut dirty), Err(c4) if c4 == libc::EINVAL));
assert!(matches!(linux_sched_getaffinity_128(0, &mut dirty), Ok(())));
assert!(dirty == orig);
Ok(())
}
});
}

#[test]
fn loadtracker_tracks_before_peak_after_and_check_max_load_phase_rejects_over_limit_and_unreadable_samples() {
rt::testing::check(|| {
let mut tr: LoadTracker = load_tracker_new(Some(0.4));
load_tracker_record(&mut tr, Some(1.8));
load_tracker_record(&mut tr, Some(0.7));
load_tracker_record(&mut tr, Some(-2.0));
load_tracker_record(&mut tr, None);
assert!(tr.before == Some(0.4) && tr.peak == Some(1.8) && tr.after == Some(0.7));
assert!(matches!(check_max_load_phase(Some(0.5), Some(1.0), "after round 1"), Ok(())));
assert!(matches!(check_max_load_phase(Some(1.5), Some(1.0), "after round 2"), Err(SuiteError::LoadTooHigh(message)) if message.contains("after round 2") && message.contains("1.50") && message.contains("1.00")));
assert!(matches!(check_max_load_phase(Some(0.05), Some(0.0001), "before run"), Err(SuiteError::LoadTooHigh(message)) if message.contains("0.0500") && message.contains("0.0001")));
// Values just above the limit widen precision together so the message shows distinct values.
assert!(matches!(check_max_load_phase(Some(0.504), Some(0.5), "after round 16"), Err(SuiteError::LoadTooHigh(message)) if message == "host 1-minute load average 0.504 exceeds --max-load 0.500 (after round 16)"));
assert!(matches!(check_max_load_phase(Some(0.5), Some(0.5), "after round 16"), Ok(())));
assert!(matches!(check_max_load_phase(Some(0.504), Some(0.501), "after round 16"), Err(SuiteError::LoadTooHigh(message)) if message.contains("0.504 exceeds --max-load 0.501")));
assert!(matches!(check_max_load_phase(Some(0.5), Some(0.499), "after round 16"), Err(SuiteError::LoadTooHigh(message)) if message.contains("0.500 exceeds --max-load 0.499")));
assert!(matches!(check_max_load_phase(Some(0.004), Some(0.0001), "before run"), Err(SuiteError::LoadTooHigh(message)) if message.contains("0.0040 exceeds --max-load 0.0001")));
assert!(matches!(check_max_load_phase(Some(0.00014), Some(0.0001), "before run"), Err(SuiteError::LoadTooHigh(message)) if message.contains("0.00014 exceeds --max-load 0.00010")));
assert!(matches!(check_max_load_phase(Some(0.5000000000000001), Some(0.5), "after round 1"), Err(SuiteError::LoadTooHigh(message)) if message.contains("0.5000000000000001 exceeds --max-load 0.5000000000000000")));
assert!(matches!(check_max_load_phase(Some(1.0e-20), Some(0.0), "before run"), Err(SuiteError::LoadTooHigh(message)) if message.contains("1e-20 exceeds --max-load 0.0")));
assert!(matches!(check_max_load_phase(Some(0.001), Some(-0.0), "before run"), Err(SuiteError::LoadTooHigh(message)) if message.contains("0.001 exceeds --max-load 0.000")));
assert!(matches!(check_max_load_phase(None, Some(1.0), "after run"), Err(SuiteError::LoadTooHigh(message)) if message.contains("after run")));
let nan_v: f64 = f64::NAN;
let inf_v: f64 = 1.0 / 0.0;
assert!(matches!(check_max_load_phase(Some(0.1), Some(nan_v), "direct"), Err(SuiteError::LoadTooHigh(..))));
assert!(matches!(check_max_load_phase(Some(0.1), Some(inf_v), "direct"), Err(SuiteError::LoadTooHigh(..))));
assert!(matches!(check_max_load_phase(Some(0.1), Some(-inf_v), "direct"), Err(SuiteError::LoadTooHigh(..))));
assert!(matches!(check_max_load_phase(Some(0.1), Some(-0.1), "direct"), Err(SuiteError::LoadTooHigh(..))));
assert!(matches!(check_max_load_phase(Some(nan_v), Some(1.0), "direct"), Err(SuiteError::LoadTooHigh(message)) if message.contains("NaN exceeds --max-load 1.00")));
assert!(matches!(check_max_load_phase(Some(inf_v), Some(1.0), "direct"), Err(SuiteError::LoadTooHigh(message)) if message.contains("inf exceeds --max-load 1.00")));
let mut nan_tr: LoadTracker = LoadTracker { before: Some(nan_v), peak: Some(nan_v), after: Some(nan_v) };
load_tracker_record(&mut nan_tr, Some(0.35));
assert!(nan_tr.before == Some(0.35) && nan_tr.peak == Some(0.35) && nan_tr.after == Some(0.35));
let plain: Sample = Sample { round: 0, seq: 0, wall_ns: 1_000_000, peak_rss_bytes: 0, user_ns: 0, sys_ns: 0, minor_faults: Some(0), major_faults: Some(0), voluntary_csw: Some(0), involuntary_csw: Some(0), exit_code: 0, predecessor: None, hw: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable, page_faults: None };
let (ts, rs, _) = summarize_samples(&vec![plain.clone()], 0, RunOrigin::Live);
let par: ParityRecord = ParityRecord { checked: false, status: Str::lit("SKIPPED"), matches_baseline: true, exit_code: 0, stdout_bytes: 0, stdout_blake3: Str::new(), sorted: false, reason: Str::new(), parity_hash: None, digest: None };
let rep: SuiteReport = SuiteReport { schema: Str::from(SCHEMA_V1), version: Str::from(VERSION), host: HostInfo { os: Str::lit("Linux"), kernel: Str::lit("6.12"), arch: Str::lit("x86_64"), cpu: Str::lit("Test"), cores: 4, load_1m: Some(0.4), loadavg_before_1m: Some(0.4), loadavg_peak_1m: Some(1.8), loadavg_after_1m: Some(0.7), steal_pct: None, cpu_governor: None, smt_active: None, thp: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) }, config: ConfigSummary { warmup: 0, runs: 1, order: Str::lit("ABBA"), seed: None, shell: Str::lit("none"), verify: false, verify_sort: false, ignore_failure: false, cwd: None, stdin_file: None, pinned_cpu: Some(2), hw: false, max_load: None, locked: false, parity_hash: None, isa_mode: None, isa_deps: None, tier: None, cpu_target: None, bytes: None, strict_hw_mux: None, ingested_jsonl: None }, parity_checked: false, parity_ok: true, results: vec![CommandReport { index: 0, name: Str::lit("a"), command: Str::lit("a"), is_baseline: true, disqualified: false, parity: par, binary: None, stats: ts, resources: rs, speedup: None, welch: None, warnings: Vec::new(), samples: vec![plain], samples_s: vec![0.001], hw: None, bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None }], comparison: None, caveats: Vec::new(), hw_mux_min_pct: None, hw_mux_status: HwMuxStatus::Unavailable, publication_tier: Str::lit("exploratory"), tier_reasons: Vec::new(), notes: Vec::new() };
let term: Str = render_terminal(&rep, false, false);
assert!(term.contains("load before/peak/after 0.40/1.80/0.70 NOISY") && term.contains("Pin: CPU 2"));
let md: Str = render_markdown(&rep);
assert!(md.contains("0.40/1.80/0.70") && md.contains("NOISY") && md.contains("CPU 2"));
let decoded: SuiteReport = rt::json::decode::<SuiteReport>(&render_json(&rep))?;
assert!(decoded == rep);
Ok(())
});
}

#[test]
fn parityhasher_streaming_sha_256_matches_one_shot_supports_sorted_lines_and_formats_full_64_hex_digest() {
rt::testing::check(|| {
let payload: &[u8] = b"hello world\nsecond line\n";
let mut h: ParityHasher = parity_hasher_new(ParityHash::Sha256);
parity_hasher_update(&mut h, &payload[..5]);
parity_hasher_update(&mut h, &payload[5..12]);
parity_hasher_update(&mut h, &payload[12..payload.len()]);
let streamed: [u8; 32] = parity_hasher_finish(&mut h);
let expected: [u8; 32] = rt::crypto::sha256(payload);
assert_eq!(&*rt::enc::hex_32(streamed), &*rt::enc::hex_32(expected));
assert_eq!(rt::enc::hex_32(streamed).len() as u64, 64);
// Second finish returns zeroed digest instead of trapping.
assert_eq!(&*rt::enc::hex_32(parity_hasher_finish(&mut h)), "0000000000000000000000000000000000000000000000000000000000000000");
assert_eq!(&*rt::enc::hex_32(hash_sorted_lines_with(b"b\na\n", ParityHash::Sha256)), &*rt::enc::hex_32(rt::crypto::sha256(b"a\nb\n")));
assert!(rt::enc::hex_32(hash_sorted_lines_with(b"b\na", ParityHash::Sha256)) != rt::enc::hex_32(rt::crypto::sha256(b"a\nb\n")));
let upper64: Str = Str::lit("0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF");
let lower64: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef");
assert!(normalize_hex_digest(&upper64) == Some(lower64));
assert!(matches!(normalize_hex_digest(""), None));
assert!(matches!(normalize_hex_digest("aa"), None));
assert!(matches!(normalize_hex_digest("abc"), None));
assert!(matches!(normalize_hex_digest("deadbeef"), None));
assert!(matches!(normalize_hex_digest("zz00"), None));
assert!(matches!(normalize_hex_digest(&rt::text::repeat("a", 63)), None));
assert!(matches!(normalize_hex_digest(&rt::text::repeat("a", 65)), None));
assert!(matches!(normalize_hex_digest(&rt::text(&[&rt::text::repeat("a", 63), &"g"])), None));
let base_cap: RawParityCapture = RawParityCapture { exit_code: 0, stdout_bytes: 4, digest: rt::crypto::sha256(b"abc\n") };
let same_cap: RawParityCapture = RawParityCapture { exit_code: 0, stdout_bytes: 4, digest: rt::crypto::sha256(b"abc\n") };
let diff_cap: RawParityCapture = RawParityCapture { exit_code: 0, stdout_bytes: 4, digest: rt::crypto::sha256(b"xyz\n") };
let rec_ok: ParityRecord = judge_candidate_parity_with(base_cap, same_cap, VerifyOrder::Raw, ParityHash::Sha256);
assert!(rec_ok.matches_baseline && rec_ok.parity_hash == Some(Str::lit("sha256")) && rec_ok.stdout_blake3 == "");
assert!(rec_ok.digest == Some(rt::enc::hex_32(rt::crypto::sha256(b"abc\n"))));
let rec_diff: ParityRecord = judge_candidate_parity_with(base_cap, diff_cap, VerifyOrder::Raw, ParityHash::Sha256);
assert!(!rec_diff.matches_baseline && rec_diff.reason.contains("SHA-256") && rec_diff.reason.contains(&*rt::enc::hex_32(rt::crypto::sha256(b"xyz\n"))));
Ok(())
});
}

#[test]
fn isascanner_counts_zmm_and_ymm_instructions_in_constant_space_across_1_byte_chunks() {
rt::testing::check(|| {
let sample: &[u8] = b"/tmp/a: file format elf64-x86-64\nDisassembly of section .text:\n0000000000001000 <foo%zmm0>:\n   1000:\tendbr64\n   1004:\tvpaddd %zmm0,%zmm1,%zmm2\n   100a:\tvmovdqu (%ZMM31){%k1},%YMM31 # comment %zmm9 %ymm8\n   1010:\tlea 0x0(%rip),%rax # 2000 <%zmm7>\n   1017:\tmov foo%zmm0,%rax\n   101e:\tvxorps %ymm0,%ymm0,%ymm0\n   1024:\tcallq 0x2000 <%zmm0>\n   1029:\tcallq 0x2000 <foo::bar<int, %zmm3>>\n   102e:\tcallq 0x2000 <foo::%ymm5>\n   1033:\tnop %zmm32,%ymm32\n   1038:\tnop %zmm999,%ymm100";
let mut sc: IsaScanner = isa_scanner_new();
for i in 0..sample.len() as u64 {
isa_scanner_feed(&mut sc, &sample[i as usize..(i + 1) as usize]);
}
let counts: IsaCounts = isa_scanner_finish(&mut sc);
assert_eq!(counts.disasm_lines, 11);
assert_eq!(counts.zmm_insns, 2);
assert_eq!(counts.ymm_insns, 2);
assert_eq!(&*safe_objdump_input_path("-flag"), "./-flag");
assert_eq!(&*safe_objdump_input_path("@resp"), "./@resp");
assert_eq!(&*safe_objdump_input_path("plain"), "plain");
assert_eq!(&*safe_objdump_input_path("/tmp/@resp"), "/tmp/@resp");
let bm_z: BinaryMeta = BinaryMeta { path: Str::lit("x"), format: Str::lit("ELF64"), arch: Str::lit("x86_64"), file_bytes: 100, stripped_bytes: 100, text_bytes: 50, is_stripped: true, linkage: Str::lit("static"), needed_libs: Vec::new(), zmm_insns: Some(76), debug_bytes: 0, isa_tool: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() };
assert!(fmt_bin_cell(&Some(bm_z)).contains("zmm=76"));
let bm_arm: BinaryMeta = BinaryMeta { path: Str::lit("a"), format: Str::lit("Mach-O 64"), arch: Str::lit("aarch64"), file_bytes: 100, stripped_bytes: 100, text_bytes: 50, is_stripped: true, linkage: Str::lit("dynamic"), needed_libs: Vec::new(), isa_note: Some(Str::lit("not x86-64")), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() };
assert!(fmt_bin_cell(&Some(bm_arm)).contains("not x86-64"));
{
let _layer_194 = rt::sys::SystemFs::provide();
let _layer_195 = rt::sys::SystemProcess::provide();

let mut non_x64: Vec<Option<BinaryMeta>> = vec![Some(BinaryMeta { path: Str::lit("a"), format: Str::lit("Mach-O 64"), arch: Str::lit("aarch64"), file_bytes: 100, stripped_bytes: 100, text_bytes: 50, is_stripped: true, linkage: Str::lit("dynamic"), needed_libs: Vec::new(), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() }), Some(BinaryMeta { path: Str::lit("r"), format: Str::lit("ELF64"), arch: Str::lit("riscv64"), file_bytes: 100, stripped_bytes: 100, text_bytes: 50, is_stripped: true, linkage: Str::lit("static"), needed_libs: Vec::new(), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() })];
let no_tgts: Vec<Option<BinaryTarget>> = Vec::new();
assert!(matches!(apply_isa_scan(&mut non_x64, &no_tgts, IsaMode::ForbidAvx512, true, "", &None, &None), Ok(nx_notes) if nx_notes.is_empty()));
assert!(matches!(&non_x64[0], Some(m0) if m0.isa_note == Some(Str::lit("not x86-64")) && matches!(m0.zmm_insns, None)));
assert!(matches!(&non_x64[1], Some(m1) if m1.isa_note == Some(Str::lit("not x86-64")) && matches!(m1.zmm_insns, None)));
// Fail closed under --forbid-avx512 and emit explicit unverified notes under --check-isa.
let mut none_bin: Vec<Option<BinaryMeta>> = vec![None];
assert!(matches!(apply_isa_scan(&mut none_bin, &no_tgts, IsaMode::ForbidAvx512, true, "", &None, &None), Err(SuiteError::IsaScanFailed(..))));
assert!(matches!(apply_isa_scan(&mut none_bin, &no_tgts, IsaMode::Check, true, "", &None, &None), Ok(n0) if n0.len() == 1 && n0[0].contains("unverified")));
let mut script_bin: Vec<Option<BinaryMeta>> = vec![Some(BinaryMeta { path: Str::lit("s.sh"), format: Str::lit("script"), arch: Str::lit("noarch"), file_bytes: 10, stripped_bytes: 10, text_bytes: 10, is_stripped: true, linkage: Str::lit("script"), needed_libs: Vec::new(), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() })];
assert!(matches!(apply_isa_scan(&mut script_bin, &no_tgts, IsaMode::ForbidAvx512, true, "", &None, &None), Err(SuiteError::IsaScanFailed(..))));
assert!((if let Ok(n1) = apply_isa_scan(&mut script_bin, &no_tgts, IsaMode::Check, true, "", &None, &None) && n1.len() == 1 && let Some(sm) = &script_bin[0] && let Some(sn) = &sm.isa_note && sn.contains("unverified") { true } else { false }));
let mut big_bin: Vec<Option<BinaryMeta>> = vec![Some(BinaryMeta { path: Str::lit("big"), format: Str::lit("large-file"), arch: Str::lit("unknown"), file_bytes: 300_000_000, stripped_bytes: 300_000_000, text_bytes: 0, is_stripped: true, linkage: Str::lit("unknown"), needed_libs: Vec::new(), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() })];
assert!(matches!(apply_isa_scan(&mut big_bin, &no_tgts, IsaMode::ForbidAvx512, true, "", &None, &None), Err(SuiteError::IsaScanFailed(..))));
assert!((if let Ok(n2) = apply_isa_scan(&mut big_bin, &no_tgts, IsaMode::Check, true, "", &None, &None) && n2.len() == 1 && let Some(lm) = &big_bin[0] && let Some(ln) = &lm.isa_note && ln.contains("unverified") { true } else { false }));
let mut unk_bin: Vec<Option<BinaryMeta>> = vec![Some(BinaryMeta { path: Str::lit("u"), format: Str::lit("ELF64"), arch: Str::lit("unknown"), file_bytes: 64, stripped_bytes: 64, text_bytes: 0, is_stripped: true, linkage: Str::lit("unknown"), needed_libs: Vec::new(), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() })];
assert!(matches!(apply_isa_scan(&mut unk_bin, &no_tgts, IsaMode::ForbidAvx512, true, "", &None, &None), Err(SuiteError::IsaScanFailed(..))));
assert!((if let Ok(n3) = apply_isa_scan(&mut unk_bin, &no_tgts, IsaMode::Check, true, "", &None, &None) && n3.len() == 1 && let Some(um) = &unk_bin[0] && let Some(un) = &um.isa_note && un.contains("unverified") { true } else { false }));
let mut x64_missing: Vec<Option<BinaryMeta>> = vec![Some(BinaryMeta { path: Str::lit("x"), format: Str::lit("ELF64"), arch: Str::lit("x86_64"), file_bytes: 100, stripped_bytes: 100, text_bytes: 50, is_stripped: true, linkage: Str::lit("static"), needed_libs: Vec::new(), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() })];
assert!(matches!(apply_isa_scan(&mut x64_missing, &no_tgts, IsaMode::Check, true, "", &None, &None), Err(SuiteError::IsaScanFailed(..))));
// find_objdump_tool skips a non-executable regular file earlier in PATH on POSIX.
{
let tdir: Str = rt::os::temp_dir("/tmp", "bbench_isa_path")?;
let end_190__ = 'defer_190: {
let d1: Str = rt::text(&[&tdir, &"/d1"]);
let d2: Str = rt::text(&[&tdir, &"/d2"]);
match rt::sys::fs::create_dir(&d1) { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
match rt::sys::fs::create_dir(&d2) { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
let fake_noexec: Str = rt::text(&[&d1, &"/llvm-objdump"]);
match rt::fs_ops::write_atomic(&fake_noexec, &"#!/bin/sh\nexit 0\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
let ne_fd: Fd = match rt::sys::fs::open(&fake_noexec, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
let ne_ok: bool = match 'try_191: {
match rt::os::fchmod(ne_fd.raw, 420) { Ok(v) => v, Err(e) => break 'try_191 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
match rt::sys::fs::close(ne_fd) { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
assert!(ne_ok);
let real_exec: Str = rt::text(&[&d2, &"/objdump"]);
match rt::fs_ops::write_atomic(&real_exec, &"#!/bin/sh\nexit 0\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
let ex_fd: Fd = match rt::sys::fs::open(&real_exec, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
let ex_ok: bool = match 'try_192: {
match rt::os::fchmod(ex_fd.raw, 493) { Ok(v) => v, Err(e) => break 'try_192 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
match rt::sys::fs::close(ex_fd) { Ok(v) => v, Err(e) => break 'defer_190 Err(e.into()) };
assert!(ex_ok);
let penv: Str = rt::text(&[&d1, &":", &d2]);
let Some((_, kind)) = find_objdump_tool(&penv) else {
assert!(false);
break 'defer_190 Ok(());
};
assert!(kind == ObjdumpKind::Objdump);
Ok(())
};
let _ = match 'try_193: {
match rt::os::remove_all(&tdir) { Ok(v) => v, Err(e) => break 'try_193 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_190__
}
}
});
}

#[test]
fn parse_ingest_jsonl_and_throughput_coded_bytes_pipeline_validate_reorder_and_round_trip() {
rt::testing::check(|| {
let (mib, mb) = compute_throughput(Some(1_048_576), 0.5);
assert!(matches!(mib, Some(v) if (v - 2.0).abs() < 1.0e-9));
assert!(matches!(mb, Some(v2) if (v2 - 2.097152).abs() < 1.0e-9));
assert!(matches!(compute_throughput(Some(0), 1.0).0, None));
assert!(matches!(compute_throughput(Some(100), 0.0).0, None));
let (inf_mib, inf_mb) = compute_throughput(Some(u64::MAX), 1.0e-308);
assert!(matches!(inf_mib, None) && matches!(inf_mb, None));
let (rat0, d0) = compute_coded_metrics(Some(1_000), Some(500), Some(500), 0);
assert!(rat0 == Some(0.5) && matches!(d0, None));
let (rat1, d1) = compute_coded_metrics(Some(1_000), Some(400), Some(500), 1);
assert!(rat1 == Some(0.4) && matches!(d1, Some(dv) if (dv + 20.0).abs() < 1.0e-9));
let dig: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef");
let dig_up: Str = Str::lit("0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF");
let good_jsonl: Str = rt::text(&[&"{\"name\":\"first\",\"wall_ns\":1000000,\"digest\":\"", &dig, &"\",\"hw_time_enabled\":100,\"hw_time_running\":100,\"instructions\":5000,\"cycles\":2500}\n{\"name\":\"second\",\"wall_ns\":500000,\"digest\":\"", &dig_up, &"\",\"hw_time_enabled\":100,\"hw_time_running\":100,\"instructions\":2500,\"cycles\":1250}\n"]);
let Ok(b1) = parse_ingest_jsonl(&good_jsonl, "t.jsonl", HwMuxMode::Strict, &[]) else {
assert!(false);
return Ok(());
};
assert!(b1.groups.len() == 2 && b1.groups[0].name == "first" && b1.groups[1].name == "second");
assert!(b1.hw_mux_min_pct == Some(100.0));
assert!(b1.groups[1].first_digest == Some(dig.clone()));
let Ok(b_reord) = parse_ingest_jsonl(&good_jsonl, "t.jsonl", HwMuxMode::Relaxed, &[Str::lit("second"), Str::lit("first")]) else {
assert!(false);
return Ok(());
};
assert!(b_reord.groups[0].name == "second" && b_reord.groups[1].name == "first");
assert!(matches!(parse_ingest_jsonl("   \n\n", "e.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{not-json}\n", "m.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{\"wall_ns\":100}\n", "m.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\"}\n", "m.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":100,\"bytes\":0}\n", "m.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":100,\"digest\":\"xyz\"}\n", "m.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":100}\n", "m.jsonl", HwMuxMode::Relaxed, &[Str::lit("missing")]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":100,\"hw_time_enabled\":100,\"hw_time_running\":50}\n", "m.jsonl", HwMuxMode::Strict, &[]), Err(msg) if msg.contains("50.0%")));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":100,\"hw_time_enabled\":0,\"hw_time_running\":0}\n", "m.jsonl", HwMuxMode::Strict, &[]), Err(msg) if msg.contains("0.0%")));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":100,\"hw_time_enabled\":50,\"hw_time_running\":100}\n", "m.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
let Ok(b_rel) = parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":100,\"hw_time_enabled\":100,\"hw_time_running\":75}\n", "m.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
assert!(b_rel.hw_mux_min_pct == Some(75.0));
// Inconsistent exit codes inside one group trigger DIFFER during parity check.
let bad_exit_jsonl: Str = Str::lit("{\"name\":\"a\",\"wall_ns\":100,\"exit_code\":0}\n{\"name\":\"a\",\"wall_ns\":100,\"exit_code\":1}\n");
let Ok(be) = parse_ingest_jsonl(&bad_exit_jsonl, "be.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
let Ok((pars, disq)) = evaluate_ingest_parity(&be.groups, VerifySwitch::On, VerifyOrder::Raw, ParityHash::Sha256, true) else {
assert!(false);
return Ok(());
};
assert!(disq[0] && pars[0].status == "DIFFER" && pars[0].reason.contains("inconsistent sample exit code"));
{
let _layer_198 = rt::sys::SystemFs::provide();
let _layer_199 = rt::sys::SystemEnv::provide();
let _layer_200 = rt::sys::stdio::Null::provide();
let _layer_201 = rt::sys::SystemProcess::provide();
let _layer_202 = rt::sys::clock::Live::provide();
let _layer_203 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_ingest_e2e")?;
let end_196__ = 'defer_196: {
let jf: Str = rt::text(&[&dir, &"/in.jsonl"]);
let d_a: Str = rt::text::repeat("a", 64);
let d_b: Str = rt::text::repeat("b", 64);
let lines: Str = rt::text(&[&"{\"name\":\"base\",\"wall_ns\":10000000,\"stdout_bytes\":4,\"digest\":\"", &dig, &"\",\"hw_time_enabled\":1000,\"hw_time_running\":1000}\n{\"name\":\"base\",\"wall_ns\":10000000,\"stdout_bytes\":4,\"digest\":\"", &dig, &"\",\"hw_time_enabled\":1000,\"hw_time_running\":1000}\n{\"name\":\"cand\",\"wall_ns\":5000000,\"stdout_bytes\":4,\"digest\":\"", &dig, &"\",\"hw_time_enabled\":1000,\"hw_time_running\":1000}\n{\"name\":\"cand\",\"wall_ns\":5000000,\"stdout_bytes\":4,\"digest\":\"", &dig, &"\",\"hw_time_enabled\":1000,\"hw_time_running\":1000}\n"]);
match rt::fs_ops::write_atomic(&jf, &lines.as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
let out_j: Str = rt::text(&[&dir, &"/out.json"]);
let out_m: Str = rt::text(&[&dir, &"/out.md"]);
// Offline ingestion ignores --max-load and omits live host loadavg fields.
let code: u8 = exec_words(&vec![Str::lit("--ingest-jsonl"), jf.clone(), Str::lit("--max-load"), Str::lit("0.0001"), Str::lit("--tier"), Str::lit("idiomatic-safe"), Str::lit("--cpu-target"), Str::lit("x86-64-v3"), Str::lit("--caveat"), Str::lit("demo caveat"), Str::lit("--bytes"), Str::lit("1048576"), Str::lit("--coded-bytes"), Str::lit("500000"), Str::lit("--coded-bytes"), Str::lit("400000"), Str::lit("--strict-hw-mux"), Str::lit("--json"), out_j.clone(), Str::lit("--markdown"), out_m.clone()]);
assert_eq!(code, 0);
let jtxt: Str = rt::sys::fs::read_text(&out_j).unwrap_or_default();
let rep: SuiteReport = match rt::json::decode::<SuiteReport>(&jtxt) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
assert!(rep.config.tier == Some(Str::lit("idiomatic-safe")) && rep.config.cpu_target == Some(Str::lit("x86-64-v3")));
assert!(!jtxt.contains("\"page_faults\"") && !jtxt.contains("\"page_faults_median\""));
assert!(jtxt.contains("\"minor_faults_median\": null") && jtxt.contains("\"voluntary_csw_median\": null"));
assert!(rep.config.ingested_jsonl == Some(true) && rep.config.strict_hw_mux == Some(true));
assert!(matches!(rep.config.max_load, None));
assert!(matches!(rep.host.load_1m, None) && matches!(rep.host.loadavg_before_1m, None) && matches!(rep.host.loadavg_peak_1m, None) && matches!(rep.host.loadavg_after_1m, None));
assert!(rep.caveats.len() == 1 && rep.caveats[0] == "demo caveat");
assert!(rep.hw_mux_min_pct == Some(100.0));
assert!(matches!(rep.results[1].size_delta_pct, Some(dp) if (dp + 20.0).abs() < 1.0e-9));
let md: Str = rt::sys::fs::read_text(&out_m).unwrap_or_default();
assert!(md.contains("Caveats:") && md.contains("demo caveat") && md.contains("Throughput & size") && !md.contains("NOISY"));
// Mismatched 64-hex digest exits 1 unless --no-verify is passed; short hex exits 2.
let jf_diff: Str = rt::text(&[&dir, &"/diff.jsonl"]);
match rt::fs_ops::write_atomic(&jf_diff, &rt::text(&[&"{\"name\":\"a\",\"wall_ns\":100,\"digest\":\"", &d_a, &"\"}\n{\"name\":\"b\",\"wall_ns\":100,\"digest\":\"", &d_b, &"\"}\n"]).as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_diff.clone()]), 1);
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_diff, Str::lit("--no-verify")]), 0);
let jf_short: Str = rt::text(&[&dir, &"/short.jsonl"]);
match rt::fs_ops::write_atomic(&jf_short, &"{\"name\":\"a\",\"wall_ns\":100,\"digest\":\"aa\"}\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_short]), 2);
// Live --pin smoke using the first allowed CPU from the current affinity mask.
if cfg!(target_os = "linux") {
let Ok(orig_m) = linux_current_affinity() else {
assert!(false);
break 'defer_196 Ok(());
};
let Some(cpu_id) = first_set_cpu(&orig_m) else {
assert!(false);
break 'defer_196 Ok(());
};
let pin_j: Str = rt::text(&[&dir, &"/pin.json"]);
assert_eq!(exec_words(&vec![Str::lit("--pin"), rt::text(&[&cpu_id]), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("--json"), pin_j.clone(), Str::lit("/bin/true")]), 0);
let prep: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&pin_j).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_196 Err(e.into()) };
assert!(prep.config.pinned_cpu == Some(cpu_id));
};
Ok(())
};
let _ = match 'try_197: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_197 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_196__
}
});
}

#[test]
fn overflow_safe_stats_i32_min_exit_code_and_build_suite_report_bounds_baseline_checks() {
rt::testing::check(|| {
// u64::MAX midpoint, median, MAD, peak RSS, and HW counters never trap.
assert_eq!(midpoint_u64_floor(u64::MAX, u64::MAX), u64::MAX);
assert_eq!(midpoint_u64_floor(0, u64::MAX), 9_223_372_036_854_775_807);
let max_hw: HwSample = HwSample { instructions: Some(u64::MAX), cycles: Some(u64::MAX), branch_misses: Some(u64::MAX), cache_misses: None, time_enabled: None, time_running: None };
let s_max: Sample = Sample { round: 0, seq: 0, wall_ns: u64::MAX, peak_rss_bytes: u64::MAX, user_ns: u64::MAX, sys_ns: 0, minor_faults: Some(0), major_faults: Some(0), voluntary_csw: Some(0), involuntary_csw: Some(0), exit_code: 0, hw: Some(max_hw), predecessor: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable, page_faults: None };
let (ts_max, rs_max, _) = summarize_samples(&vec![s_max.clone(), s_max.clone()], 0, RunOrigin::Live);
assert!(ts_max.median_s.is_finite() && ts_max.mad_s == 0.0);
assert_eq!(rs_max.peak_rss_median_bytes, u64::MAX);
let Some(hw_max) = summarize_hw(&[s_max.clone(), s_max.clone()]) else {
assert!(false);
return Ok(());
};
assert!(hw_max.instructions_median == Some(u64::MAX) && hw_max.cycles_median == Some(u64::MAX));
let s_zero: Sample = Sample { wall_ns: 0, ..s_max.clone() };
let (ts_span, _, _) = summarize_samples(&vec![s_zero.clone(), s_max], 0, RunOrigin::Live);
assert!(ts_span.median_s.is_finite() && ts_span.mad_s.is_finite());
// Exact half-unit MAD algebra: [0, 1, 2, 10] -> median 1.5, MAD 1.0 (in ns).
let mk_ns: Vec<Sample> = vec![Sample { wall_ns: 0, ..s_zero.clone() }, Sample { wall_ns: 1, ..s_zero.clone() }, Sample { wall_ns: 2, ..s_zero.clone() }, Sample { wall_ns: 10, ..s_zero }];
let (ts_half, _, _) = summarize_samples(&mk_ns, 0, RunOrigin::Live);
assert!((ts_half.median_s * 1_000_000_000.0 - 1.5).abs() < 1.0e-12);
assert!((ts_half.mad_s * 1_000_000_000.0 - 1.0).abs() < 1.0e-12);
// i32::MIN exit code widens to i64 before negation.
assert_eq!(&*fmt_exit_code(-2147483648), "signal 2147483648");
// parse_ingest_jsonl rejects wall_ns >= 2^62 (incl. u64::MAX), accepts u64::MAX RSS/HW and i32::MIN exit_code.
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":18446744073709551615}\n", "u.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
let ok_big: Str = Str::lit("{\"name\":\"a\",\"wall_ns\":1000,\"peak_rss_bytes\":18446744073709551615,\"instructions\":18446744073709551615,\"exit_code\":0}\n{\"name\":\"a\",\"wall_ns\":1000,\"peak_rss_bytes\":18446744073709551615,\"instructions\":18446744073709551615,\"exit_code\":-2147483648}\n");
let Ok(b_big) = parse_ingest_jsonl(&ok_big, "b.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
assert!(b_big.groups[0].internal_error.contains("signal 2147483648"));
// record_hw_mux replaces pre-seeded NaN in min_pct.
let mut nan_pct: Option<f64> = Some(f64::NAN);
let mux_row: IngestLine = IngestLine { name: Str::lit("a"), wall_ns: Some(100), hw_time_enabled: Some(100), hw_time_running: Some(80), round: None, seq: None, predecessor: None, exit_code: None, stdout_bytes: None, digest: None, peak_rss_bytes: None, instructions: None, cycles: None, branch_misses: None, bytes: None, coded_bytes: None };
assert!(matches!(record_hw_mux(&mux_row, "m.jsonl", 1, HwMuxMode::Relaxed, &mut nan_pct), Ok(())));
assert!(nan_pct == Some(80.0));
// Ingest sorting by (round, seq), conflicting bytes/coded_bytes, and stdout_bytes presence checks.
let unsorted: Str = Str::lit("{\"name\":\"a\",\"round\":2,\"wall_ns\":300}\n{\"name\":\"a\",\"round\":0,\"wall_ns\":100}\n{\"name\":\"a\",\"round\":1,\"wall_ns\":200}\n");
let Ok(bsort) = parse_ingest_jsonl(&unsorted, "s.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
assert!(bsort.groups[0].samples[0].wall_ns == 100 && bsort.groups[0].samples[1].wall_ns == 200 && bsort.groups[0].samples[2].wall_ns == 300);
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":10,\"bytes\":100}\n{\"name\":\"a\",\"wall_ns\":10,\"bytes\":200}\n", "c.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":10,\"bytes\":100}\n{\"name\":\"b\",\"wall_ns\":10,\"bytes\":200}\n", "c.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":10,\"coded_bytes\":50}\n{\"name\":\"a\",\"wall_ns\":10,\"coded_bytes\":60}\n", "c.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
assert!(matches!(parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":10,\"coded_bytes\":50}\n{\"name\":\"b\",\"wall_ns\":10,\"coded_bytes\":60}\n", "c.jsonl", HwMuxMode::Relaxed, &[]), Ok(_)));
let Ok(b_sb_in) = parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":10,\"stdout_bytes\":4}\n{\"name\":\"a\",\"wall_ns\":10}\n", "sb.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
assert!(b_sb_in.groups[0].internal_error.contains("stdout_bytes presence"));
let Ok(b_sb_x) = parse_ingest_jsonl("{\"name\":\"a\",\"wall_ns\":10,\"stdout_bytes\":4}\n{\"name\":\"b\",\"wall_ns\":10}\n", "sbx.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
let Ok((sb_pars, sb_disq)) = evaluate_ingest_parity(&b_sb_x.groups, VerifySwitch::On, VerifyOrder::Raw, ParityHash::Blake3, false) else {
assert!(false);
return Ok(());
};
assert!(sb_disq[1] && sb_pars[1].reason.contains("stdout_bytes"));
// Disqualified baseline does not mark candidate PASS or compute speedup/Welch/instructions_ratio.
let bad_base_jsonl: Str = Str::lit("{\"name\":\"base\",\"wall_ns\":1000,\"exit_code\":0,\"instructions\":100}\n{\"name\":\"base\",\"wall_ns\":1000,\"exit_code\":1,\"instructions\":100}\n{\"name\":\"cand\",\"wall_ns\":500,\"exit_code\":0,\"instructions\":50}\n{\"name\":\"cand\",\"wall_ns\":500,\"exit_code\":0,\"instructions\":50}\n");
let Ok(bbb) = parse_ingest_jsonl(&bad_base_jsonl, "bb.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
let Ok((bb_pars, bb_disq)) = evaluate_ingest_parity(&bbb.groups, VerifySwitch::On, VerifyOrder::Raw, ParityHash::Blake3, true) else {
assert!(false);
return Ok(());
};
assert!(bb_disq[0] && bb_disq[1] && bb_pars[1].status == "BASELINE_DISQUALIFIED" && !bb_pars[1].matches_baseline);
let opts: BenchOptions = parse_cli(&vec![Str::lit("/bin/true")])?;
let (bd_rep, bd_code) = build_suite_report(&opts, &mk_r2_meta(ParityHash::Sha256, "", true));
assert!(bd_code == 1 && !bd_rep.parity_ok);
assert!(matches!(bd_rep.results[1].speedup, None) && matches!(bd_rep.results[1].welch, None));
assert!(matches!(&bd_rep.results[1].hw, Some(chw) if matches!(chw.instructions_ratio, None)));
// Empty arms produces an empty passing report without panicking; per-arm lengths match by construction.
let (empty_rep, empty_code) = build_suite_report(&opts, &SuiteReportMeta { arms: Vec::new(), ..mk_r2_meta(ParityHash::Sha256, "", false) });
assert!(empty_code == 0 && empty_rep.parity_ok && empty_rep.results.is_empty());
assert_eq!(bd_rep.results.len() as u64, 2);
// Empty SHA-256 baseline digest and <=16 / non-ASCII digest truncation in terminal & Markdown.
let (nodig_rep, _) = build_suite_report(&opts, &mk_r2_meta(ParityHash::Sha256, "", false));
let nodig_md: Str = render_markdown(&nodig_rep);
let nodig_term: Str = render_terminal(&nodig_rep, false, false);
assert!(nodig_md.contains("exit only") && nodig_md.contains("no digest") && !nodig_md.contains("BLAKE3") && !nodig_md.contains("SHA-256 stdout + exit"));
assert!(nodig_term.contains("PASS (exit only)") && !nodig_term.contains("SHA-256 stdout + exit"));
let (short_rep, _) = build_suite_report(&opts, &mk_r2_meta(ParityHash::Blake3, "deadbeef", false));
assert!(short_rep.results[0].warnings.is_empty());
assert!(short_rep.results[1].warnings.is_empty());
let short_md: Str = render_markdown(&short_rep);
assert!(short_md.contains("BLAKE3 `deadbeef`") && !short_md.contains("deadbeef…"));
let utf8_dig: Str = Str::lit("éééééééééé");
assert_eq!(&*prefix_utf8_16(&utf8_dig), "éééééééé");
let utf8_odd: Str = Str::lit("aééééééééé");
assert_eq!(&*prefix_utf8_16(&utf8_odd), "aééééééé");
let (u_rep, _) = build_suite_report(&opts, &mk_r2_meta(ParityHash::Blake3, &utf8_odd, false));
assert!(render_terminal(&u_rep, false, false).contains("aééééééé"));
assert!(render_markdown(&u_rep).contains("aééééééé…"));
Ok(())
});
}

pub fn mk_r2_meta(hash: ParityHash, dig: &str, base_disq: bool) -> SuiteReportMeta {
let host: HostInfo = HostInfo { os: Str::lit("Linux"), kernel: Str::lit("6.12"), arch: Str::lit("x86_64"), cpu: Str::lit("Test"), cores: 2, load_1m: None, loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, cpu_governor: None, smt_active: None, thp: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) };
let d_opt: Option<Str> = if !dig.is_empty() {
Some(rt::owned(&dig))
} else {
None
};
let p0: ParityRecord = ParityRecord { checked: true, status: Str::lit("PASS"), matches_baseline: true, exit_code: 0, stdout_bytes: 0, stdout_blake3: rt::owned(&dig), sorted: false, reason: Str::new(), digest: d_opt.clone(), parity_hash: None };
let p1: ParityRecord = ParityRecord { checked: true, status: Str::lit("PASS"), matches_baseline: true, exit_code: 0, stdout_bytes: 0, stdout_blake3: rt::owned(&dig), sorted: false, reason: Str::new(), digest: d_opt, parity_hash: None };
let s1: Sample = Sample { round: 0, seq: 0, wall_ns: 1000, peak_rss_bytes: 0, user_ns: 0, sys_ns: 0, minor_faults: Some(0), major_faults: Some(0), voluntary_csw: Some(0), involuntary_csw: Some(0), exit_code: 0, hw: Some(HwSample { instructions: Some(100), cycles: Some(100), branch_misses: None, cache_misses: None, time_enabled: None, time_running: None }), predecessor: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable, page_faults: None };
SuiteReportMeta { host, warmup: 0, completed_runs: 1, order_text: Str::lit("ingested"), seed: None, shell_text: Str::lit("none"), verify: VerifySwitch::On, verify_sort: VerifyOrder::Raw, verify_hash: hash, ignore_failure: true, locked: false, origin: RunOrigin::Ingested, hw_mux_min_pct: None, suite_notes: Vec::new(), arms: vec![ArmCapture { name: Str::lit("base"), raw_cmd: Str::lit("base"), parity: p0, disqualified: base_disq, binary: None, samples: vec![s1.clone()], rss_floor: None, rss_probe_count: None, rss_method: None, input_bytes: None, coded_bytes: None }, ArmCapture { name: Str::lit("cand"), raw_cmd: Str::lit("cand"), parity: p1, disqualified: false, binary: None, samples: vec![s1], rss_floor: None, rss_probe_count: None, rss_method: None, input_bytes: None, coded_bytes: None }], baseline_path: None, baseline_rows: Vec::new() }
}

#[test]
fn r3_path_exec_alignment_empty_disasm_ingest_rounds_exits_target_identity_and_direct_call_guards() {
rt::testing::check(|| {
// Non-blocking direct-call guards: register digit overflow and decimal clamping.
assert_eq!(isa_push_reg_digit(0, 10), 255);
assert_eq!(isa_push_reg_digit(19, 255), 255);
assert_eq!(isa_push_reg_digit(20, 0), 255);
assert_eq!(isa_push_reg_digit(19, 9), 199);
assert_eq!(isa_push_reg_digit(3, 1), 31);
assert_eq!(&*fmt_opt_f64(Some(1.5), 18), &*fmt_opt_f64(Some(1.5), 255));
assert_eq!(&*fmt_opt_f64(None, 255), "n/a");
// record_hw_mux contract: one-sided, en==0, run>en, and (None, None).
let mut mp: Option<f64> = Some(100.0);
let r_none: IngestLine = IngestLine { name: Str::lit("a"), wall_ns: Some(10), round: None, seq: None, predecessor: None, exit_code: None, stdout_bytes: None, digest: None, peak_rss_bytes: None, instructions: None, cycles: None, branch_misses: None, hw_time_enabled: None, hw_time_running: None, bytes: None, coded_bytes: None };
assert!(matches!(record_hw_mux(&r_none, "x", 1, HwMuxMode::Strict, &mut mp), Ok(())) && mp == Some(100.0));
let r_one: IngestLine = IngestLine { name: Str::lit("a"), wall_ns: Some(10), hw_time_enabled: Some(100), round: None, seq: None, predecessor: None, exit_code: None, stdout_bytes: None, digest: None, peak_rss_bytes: None, instructions: None, cycles: None, branch_misses: None, hw_time_running: None, bytes: None, coded_bytes: None };
assert!(matches!(record_hw_mux(&r_one, "x", 1, HwMuxMode::Relaxed, &mut mp), Ok(())) && mp == Some(100.0));
assert!(matches!(record_hw_mux(&r_one, "x", 1, HwMuxMode::Strict, &mut mp), Err(_)));
let r_zero: IngestLine = IngestLine { name: Str::lit("a"), wall_ns: Some(10), hw_time_enabled: Some(0), hw_time_running: Some(0), round: None, seq: None, predecessor: None, exit_code: None, stdout_bytes: None, digest: None, peak_rss_bytes: None, instructions: None, cycles: None, branch_misses: None, bytes: None, coded_bytes: None };
assert!(matches!(record_hw_mux(&r_zero, "x", 1, HwMuxMode::Relaxed, &mut mp), Ok(())) && mp == Some(0.0));
assert!(matches!(record_hw_mux(&r_zero, "x", 1, HwMuxMode::Strict, &mut mp), Err(_)));
// Both live and ingested runs record config.strict_hw_mux when --strict-hw-mux is requested.
let opts_strict: BenchOptions = BenchOptions { hw_mux: HwMuxMode::Strict, ..parse_cli(&vec![Str::lit("/bin/true")])? };
let (live_rep, _) = build_suite_report(&opts_strict, &SuiteReportMeta { origin: RunOrigin::Live, ..mk_r2_meta(ParityHash::Blake3, "", false) });
assert!(live_rep.config.strict_hw_mux == Some(true));
let (ing_rep, _) = build_suite_report(&opts_strict, &SuiteReportMeta { origin: RunOrigin::Ingested, ..mk_r2_meta(ParityHash::Blake3, "", false) });
assert!(ing_rep.config.strict_hw_mux == Some(true));
// Blocking #3: ingest round correspondence validation (missing, duplicate, disjoint, mixed).
let ok_seq_diff: Str = Str::lit("{\"name\":\"a\",\"round\":1,\"seq\":2,\"wall_ns\":100}\n{\"name\":\"a\",\"round\":0,\"seq\":0,\"wall_ns\":100}\n{\"name\":\"b\",\"round\":0,\"seq\":1,\"wall_ns\":50}\n{\"name\":\"b\",\"round\":1,\"seq\":3,\"wall_ns\":50}\n");
assert!(matches!(parse_ingest_jsonl(&ok_seq_diff, "ok.jsonl", HwMuxMode::Relaxed, &[]), Ok(_)));
let miss_round: Str = Str::lit("{\"name\":\"a\",\"round\":0,\"wall_ns\":100}\n{\"name\":\"a\",\"round\":1,\"wall_ns\":100}\n{\"name\":\"b\",\"round\":0,\"wall_ns\":50}\n");
assert!(matches!(parse_ingest_jsonl(&miss_round, "m.jsonl", HwMuxMode::Relaxed, &[]), Err(em) if em.contains("expected 2")));
let dup_round: Str = Str::lit("{\"name\":\"a\",\"round\":0,\"wall_ns\":100}\n{\"name\":\"a\",\"round\":0,\"wall_ns\":100}\n{\"name\":\"b\",\"round\":0,\"wall_ns\":50}\n{\"name\":\"b\",\"round\":1,\"wall_ns\":50}\n");
assert!(matches!(parse_ingest_jsonl(&dup_round, "d.jsonl", HwMuxMode::Relaxed, &[]), Err(ed) if ed.contains("duplicate round")));
let dup_both: Str = Str::lit("{\"name\":\"a\",\"round\":0,\"seq\":0,\"wall_ns\":100}\n{\"name\":\"a\",\"round\":0,\"seq\":0,\"wall_ns\":100}\n{\"name\":\"b\",\"round\":0,\"seq\":0,\"wall_ns\":50}\n{\"name\":\"b\",\"round\":0,\"seq\":0,\"wall_ns\":50}\n");
assert!(matches!(parse_ingest_jsonl(&dup_both, "db.jsonl", HwMuxMode::Relaxed, &[]), Err(edb) if edb.contains("duplicate round")));
let disj_round: Str = Str::lit("{\"name\":\"a\",\"round\":0,\"wall_ns\":100}\n{\"name\":\"b\",\"round\":1,\"wall_ns\":50}\n");
assert!(matches!(parse_ingest_jsonl(&disj_round, "dj.jsonl", HwMuxMode::Relaxed, &[]), Err(edj) if edj.contains("round mismatch")));
let mix_round: Str = Str::lit("{\"name\":\"a\",\"round\":0,\"wall_ns\":100}\n{\"name\":\"b\",\"wall_ns\":50}\n");
assert!(matches!(parse_ingest_jsonl(&mix_round, "mx.jsonl", HwMuxMode::Relaxed, &[]), Err(emx) if emx.contains("mix")));
let uneq_imp: Str = Str::lit("{\"name\":\"a\",\"wall_ns\":100}\n{\"name\":\"a\",\"wall_ns\":100}\n{\"name\":\"b\",\"wall_ns\":50}\n");
assert!(matches!(parse_ingest_jsonl(&uneq_imp, "ui.jsonl", HwMuxMode::Relaxed, &[]), Err(_)));
{
let _layer_209 = rt::sys::SystemFs::provide();
let _layer_210 = rt::sys::SystemEnv::provide();
let _layer_211 = rt::sys::stdio::Null::provide();
let _layer_212 = rt::sys::SystemProcess::provide();
let _layer_213 = rt::sys::clock::Live::provide();
let _layer_214 = rt::sys::random::Fixed::provide();

let tdir: Str = rt::os::temp_dir("/tmp", "bbench_r3_fixes")?;
let end_204__ = 'defer_204: {
// Blocking #1: resolve_program_path_for skips non-executable file on PATH and matches resolve_unix_exec_path.
let p1: Str = rt::text(&[&tdir, &"/p1"]);
let p2: Str = rt::text(&[&tdir, &"/p2"]);
match rt::sys::fs::create_dir(&p1) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
match rt::sys::fs::create_dir(&p2) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
let f_noexec: Str = rt::text(&[&p1, &"/mytool"]);
let f_exec: Str = rt::text(&[&p2, &"/mytool"]);
match rt::fs_ops::write_atomic(&f_noexec, &"#!/bin/sh\necho bad\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
let fd1: Fd = match rt::sys::fs::open(&f_noexec, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!((match 'try_205: {
match rt::os::fchmod(fd1.raw, 420) { Ok(v) => v, Err(e) => break 'try_205 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
match rt::sys::fs::close(fd1) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
match rt::fs_ops::write_atomic(&f_exec, &"#!/bin/sh\necho ok\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
let fd2: Fd = match rt::sys::fs::open(&f_exec, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!((match 'try_206: {
match rt::os::fchmod(fd2.raw, 493) { Ok(v) => v, Err(e) => break 'try_206 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
match rt::sys::fs::close(fd2) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
let penv: Str = rt::text(&[&p1, &":", &p2]);
let os_tag: u8 = target_os() as u8;
let Some(prog_res) = resolve_program_path_for("mytool", &None, &penv, os_tag) else {
assert!(false);
break 'defer_204 Ok(());
};
assert_eq!(&*prog_res, &*canonicalize_existing_path(&f_exec));
assert!(matches!(resolve_program_path_for("mytool", &None, &p1, os_tag), None));
// Unresolved bare direct-mode exec_path does not re-walk PATH.
let spec_bare: CommandSpec = CommandSpec { label: Str::lit("mytool"), raw: Str::lit("mytool"), argv: vec![Str::lit("mytool")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(inspect_command_binary(&spec_bare, &Some(Str::lit("mytool")), &None, &penv), Ok(None)));
// Blocking #2 & #5: empty disassembly (disasm_lines == 0) and stale BinaryTarget identity rejection.
let mut elf_hdr: Vec<u8> = vec![0; 64];
elf_hdr[0] = 0x7f;
elf_hdr[1] = 0x45;
elf_hdr[2] = 0x4c;
elf_hdr[3] = 0x46;
elf_hdr[4] = 2;
elf_hdr[5] = 1;
elf_hdr[6] = 1;
elf_hdr[18] = 62;
let elf_path: Str = rt::text(&[&tdir, &"/empty.elf"]);
match rt::fs_ops::write_atomic(&elf_path, &elf_hdr) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
let mock_dir: Str = rt::text(&[&tdir, &"/mock"]);
match rt::sys::fs::create_dir(&mock_dir) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
let mock_od: Str = rt::text(&[&mock_dir, &"/objdump"]);
match rt::fs_ops::write_atomic(&mock_od, &"#!/bin/sh\nexit 0\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
let fd3: Fd = match rt::sys::fs::open(&mock_od, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert!((match 'try_207: {
match rt::os::fchmod(fd3.raw, 493) { Ok(v) => v, Err(e) => break 'try_207 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
match rt::sys::fs::close(fd3) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
let spec_elf: CommandSpec = CommandSpec { label: Str::lit("e"), raw: Str::new(), argv: Vec::new(), bin_override: Some(elf_path.clone()), prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
let Ok(Some(insp_elf)) = inspect_command_binary(&spec_elf, &None, &None, "") else {
assert!(false);
break 'defer_204 Ok(());
};
assert!(insp_elf.meta.format == "ELF64" && insp_elf.meta.arch == "x86_64");
let mut b_forbid: Vec<Option<BinaryMeta>> = vec![Some(insp_elf.meta.clone())];
let t_ok: Vec<Option<BinaryTarget>> = vec![Some(BinaryTarget { scan_path: insp_elf.target.scan_path.clone(), ..insp_elf.target })];
assert!(matches!(apply_isa_scan(&mut b_forbid, &t_ok, IsaMode::ForbidAvx512, true, &mock_dir, &None, &None), Err(SuiteError::IsaScanFailed(message)) if message.contains("no disassembled instructions")));
let mut b_adv: Vec<Option<BinaryMeta>> = vec![Some(insp_elf.meta.clone())];
let Ok(adv_notes) = apply_isa_scan(&mut b_adv, &t_ok, IsaMode::Check, true, &mock_dir, &None, &None) else {
assert!(false);
break 'defer_204 Ok(());
};
assert!(adv_notes.len() == 1 && adv_notes[0].contains("unverified"));
assert!(matches!(&b_adv[0], Some(am) if am.isa_note == Some(Str::lit("unverified: no instructions disassembled")) && matches!(am.zmm_insns, None) && matches!(am.disasm_lines, None)));
// Stale BinaryTarget (changed file_len) fails closed before disassembly.
let mut b_stale: Vec<Option<BinaryMeta>> = vec![Some(insp_elf.meta.clone())];
let t_stale: Vec<Option<BinaryTarget>> = vec![Some(BinaryTarget { scan_path: insp_elf.target.scan_path.clone(), file_len: 999, ..insp_elf.target })];
assert!(matches!(apply_isa_scan(&mut b_stale, &t_stale, IsaMode::Check, true, &mock_dir, &None, &None), Err(SuiteError::IsaScanFailed(message)) if message.contains("changed")));
// Blocking #4: failed single-command offline run fails without --ignore-failure (no --verify).
let jf_fail: Str = rt::text(&[&tdir, &"/fail1.jsonl"]);
match rt::fs_ops::write_atomic(&jf_fail, &"{\"name\":\"solo\",\"wall_ns\":1000,\"exit_code\":1}\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_fail.clone()]), 1);
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_fail, Str::lit("--ignore-failure")]), 0);
let jf_fail2: Str = rt::text(&[&tdir, &"/fail2.jsonl"]);
match rt::fs_ops::write_atomic(&jf_fail2, &"{\"name\":\"a\",\"wall_ns\":1000,\"exit_code\":0}\n{\"name\":\"b\",\"wall_ns\":1000,\"exit_code\":2}\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_204 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_fail2.clone(), Str::lit("--no-verify")]), 1);
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_fail2, Str::lit("--no-verify"), Str::lit("--ignore-failure")]), 0);
Ok(())
};
let _ = match 'try_208: {
match rt::os::remove_all(&tdir) { Ok(v) => v, Err(e) => break 'try_208 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_204__
}
});
}

#[test]
fn r4_cwd_resolution_shell_path_and_dynamic_guard_file_id_none_and_post_prepare_recheck() {
rt::testing::check(|| {
// Polish: validate_ingest_rounds rejects unsorted direct inputs as well as duplicates.
let s0: Sample = Sample { round: 2, seq: 0, wall_ns: 100, peak_rss_bytes: 0, user_ns: 0, sys_ns: 0, minor_faults: Some(0), major_faults: Some(0), voluntary_csw: Some(0), involuntary_csw: Some(0), exit_code: 0, predecessor: None, hw: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable, page_faults: None };
let s1: Sample = Sample { round: 1, seq: 1, wall_ns: 100, peak_rss_bytes: 0, user_ns: 0, sys_ns: 0, minor_faults: Some(0), major_faults: Some(0), voluntary_csw: Some(0), involuntary_csw: Some(0), exit_code: 0, predecessor: None, hw: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable, page_faults: None };
let g_unsorted: Vec<IngestGroup> = vec![IngestGroup { name: Str::lit("a"), samples: vec![s0.clone(), s1.clone()], first_exit: 0, first_stdout_bytes: None, first_digest: None, has_digest: false, internal_error: Str::new(), input_bytes: None, coded_bytes: None }, IngestGroup { name: Str::lit("b"), samples: vec![s1, s0], first_exit: 0, first_stdout_bytes: None, first_digest: None, has_digest: false, internal_error: Str::new(), input_bytes: None, coded_bytes: None }];
assert!(matches!(validate_ingest_rounds(&g_unsorted, "direct.jsonl"), Err(eu) if eu.contains("unsorted round")));
// Blocking #3: absent file IDs (Option.None) never compare equal.
let fid1: FileId = FileId { dev: 1, low: 42, high: 0 };
let fid2: FileId = FileId { dev: 1, low: 43, high: 0 };
assert!(!file_ids_match(None, None));
assert!(!file_ids_match(Some(fid1), None));
assert!(!file_ids_match(None, Some(fid1)));
assert!(file_ids_match(Some(fid1), Some(fid1)));
assert!(!file_ids_match(Some(fid1), Some(fid2)));
let t_none: BinaryTarget = BinaryTarget { scan_path: Str::lit("/x"), file_id: None, file_len: 10, modified_ns: 1, changed_ns: 1 };
assert!(!binary_targets_equal(&t_none, &t_none));
let st_zero: Stat = Stat { kind: FileKind::File, len: 10, modified: Timestamp { ns: 1 }, changed: Timestamp { ns: 1 }, inode: 0, inode_hi: 0, mode: 0, dev: 0, nlink: 0 };
assert!(!stat_matches_binary_target(st_zero, &t_none));
// Blocking #2: env_path_from_for honors overrides, empty PATH=, fallback, and platform casing.
assert_eq!(&*env_path_from_for(&[Str::lit("FOO=1"), Str::lit("PATH=/alt")], "/fb", 0), "/alt");
assert_eq!(&*env_path_from_for(&[Str::lit("PATH=")], "/fb", 0), "");
assert_eq!(&*env_path_from_for(&[Str::lit("Path=/ignored")], "/fb", 0), "/fb");
assert_eq!(&*env_path_from_for(&[Str::lit("Path=C:\\alt")], "C:\\fb", 2), "C:\\alt");
assert_eq!(&*env_path_from_for(&[Str::lit("Path=")], "C:\\fb", 2), "");
assert_eq!(&*env_path_from_for(&[Str::lit("FOO=1")], "C:\\fb", 2), "C:\\fb");
// Blocking #2: simple shell commands resolve; dynamic/compound/wrapper commands return None.
assert!(first_shell_program("mytool") == Some(Str::lit("mytool")));
assert!(first_shell_program("mytool --flag 'a | b' > out") == Some(Str::lit("mytool")));
assert!(matches!(first_shell_program("mytool 2>&1"), None));
assert!(matches!(first_shell_program("'mytool' arg"), None));
assert!(matches!(first_shell_program("PATH=/alt mytool"), None));
assert!(matches!(first_shell_program("FOO=1 mytool"), None));
assert!(matches!(first_shell_program("env PATH=/alt mytool"), None));
assert!(matches!(first_shell_program("/usr/bin/env mytool"), None));
assert!(matches!(first_shell_program("time mytool"), None));
assert!(matches!(first_shell_program("exec mytool"), None));
assert!(matches!(first_shell_program("$CMD arg"), None));
assert!(matches!(first_shell_program("\"$CMD\" arg"), None));
assert!(matches!(first_shell_program("~/tool"), None));
assert!(matches!(first_shell_program("./tool*"), None));
assert!(matches!(first_shell_program("(mytool)"), None));
assert!(matches!(first_shell_program("{ mytool; }"), None));
assert!(matches!(first_shell_program("mytool | other"), None));
assert!(matches!(first_shell_program("mytool && other"), None));
assert!(matches!(first_shell_program("mytool; other"), None));
assert!(matches!(first_shell_program("mytool $(other)"), None));
assert!(matches!(first_shell_program("mytool \"$(other)\""), None));
assert!(matches!(first_shell_program("mytool <(other)"), None));
assert!(matches!(first_shell_program("<in mytool"), None));
assert!(matches!(first_shell_program("2>&1 mytool"), None));
assert!(matches!(first_shell_program("# comment"), None));
assert!(matches!(first_shell_program(""), None));
let sh_dyn: CommandSpec = CommandSpec { label: Str::lit("d"), raw: Str::lit("PATH=/alt mytool"), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("PATH=/alt mytool")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(candidate_program_token(&sh_dyn), None));
let sh_ok: CommandSpec = CommandSpec { label: Str::lit("s"), raw: Str::lit("mytool -v"), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("mytool -v")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(candidate_program_token(&sh_ok) == Some(Str::lit("mytool")));
let cmd_dyn: CommandSpec = CommandSpec { label: Str::lit("c"), raw: Str::lit("%CMD%"), argv: vec![Str::lit("cmd.exe"), Str::lit("-c"), Str::lit("%CMD%")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(candidate_program_token(&cmd_dyn), None));
{
let _layer_222 = rt::sys::SystemFs::provide();
let _layer_223 = rt::sys::SystemEnv::provide();
let _layer_224 = rt::sys::stdio::Null::provide();
let _layer_225 = rt::sys::SystemProcess::provide();
let _layer_226 = rt::sys::clock::Live::provide();
let _layer_227 = rt::sys::random::Fixed::provide();

let tdir: Str = rt::os::temp_dir("/tmp", "bbench_r4_fixes")?;
let end_215__ = 'defer_215: {
let os_tag: u8 = target_os() as u8;
let sub_miss: Str = rt::text(&[&tdir, &"/sub_miss"]);
let sub_noexec: Str = rt::text(&[&tdir, &"/sub_noexec"]);
let sub_ok: Str = rt::text(&[&tdir, &"/sub_ok"]);
let alt_dir: Str = rt::text(&[&tdir, &"/alt"]);
match rt::sys::fs::create_dir(&sub_miss) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
match rt::sys::fs::create_dir(&sub_noexec) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
match rt::sys::fs::create_dir(&sub_ok) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
match rt::sys::fs::create_dir(&alt_dir) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
let p_tool: Str = rt::text(&[&tdir, &"/tool"]);
let ne_tool: Str = rt::text(&[&sub_noexec, &"/tool"]);
let ok_tool: Str = rt::text(&[&sub_ok, &"/tool"]);
let alt_tool: Str = rt::text(&[&alt_dir, &"/mytool"]);
let ok_mytool: Str = rt::text(&[&sub_ok, &"/mytool"]);
match rt::fs_ops::write_atomic(&p_tool, &"#!/bin/sh\necho parent\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
match rt::fs_ops::write_atomic(&ne_tool, &"#!/bin/sh\necho noexec\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
match rt::fs_ops::write_atomic(&ok_tool, &"#!/bin/sh\necho ok\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
match rt::fs_ops::write_atomic(&alt_tool, &"#!/bin/sh\necho alt\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
match rt::fs_ops::write_atomic(&ok_mytool, &"#!/bin/sh\necho ok_mytool\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
for ep in [p_tool.clone(), ok_tool.clone(), alt_tool.clone(), ok_mytool.clone()].iter() {
let fd: Fd = match rt::sys::fs::open(ep, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
assert!((match 'try_217: {
match rt::os::fchmod(fd.raw, 493) { Ok(v) => v, Err(e) => break 'try_217 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
match rt::sys::fs::close(fd) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
}
let fd_ne: Fd = match rt::sys::fs::open(&ne_tool, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
assert!((match 'try_218: {
match rt::os::fchmod(fd_ne.raw, 420) { Ok(v) => v, Err(e) => break 'try_218 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
match rt::sys::fs::close(fd_ne) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
// Blocking #1: relative executable with --cwd does not fall back to parent dir when missing or non-executable.
// Confirm `tdir/tool` itself is resolvable when `cwd` is `tdir`. Note `std.os` omits process-global
// `chdir` so tests cannot mutate shared runner cwd; populated-parent process-cwd fallback is
// verified by launching the compiled `bbench` CLI directly inside `cwd_parent`.
let spec_rel: CommandSpec = CommandSpec { label: Str::lit("t"), raw: Str::lit("./tool"), argv: vec![Str::lit("./tool")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(resolve_command_binary(&spec_rel, &Some(Str::lit("./tool")), &Some(tdir.clone()), ""), Ok(Some((_, par_p))) if par_p == canonicalize_existing_path(&p_tool)));
assert!(matches!(resolve_command_binary(&spec_rel, &Some(Str::lit("./tool")), &Some(sub_miss.clone()), ""), Ok(None)));
assert!(matches!(resolve_command_binary(&spec_rel, &Some(Str::lit("./tool")), &Some(sub_noexec.clone()), ""), Ok(None)));
assert!(matches!(resolve_program_path_for("./tool", &Some(sub_miss.clone()), "", os_tag), None));
assert!(matches!(resolve_program_path_for("./tool", &Some(sub_noexec.clone()), "", os_tag), None));
assert!(matches!(resolve_command_binary(&spec_rel, &Some(Str::lit("./tool")), &Some(sub_ok.clone()), ""), Ok(Some((_, ok_p))) if ok_p == canonicalize_existing_path(&ok_tool)));
assert_eq!(exec_words(&vec![Str::lit("--cwd"), sub_miss.clone(), Str::lit("--forbid-avx512"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("./tool")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--cwd"), sub_noexec.clone(), Str::lit("--forbid-avx512"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("./tool")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--cwd"), sub_miss, Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("./tool")]), 1);
assert_eq!(exec_words(&vec![Str::lit("--cwd"), sub_noexec, Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("./tool")]), 1);
// Blocking #2: relative PATH entries and leading empty segment resolve against cwd; empty PATH stays None.
assert!(matches!(inspect_command_binary(&sh_ok, &None, &Some(tdir.clone()), "alt"), Ok(Some(ia)) if ia.target.scan_path == canonicalize_existing_path(&alt_tool)));
assert!(matches!(inspect_command_binary(&sh_ok, &None, &Some(sub_ok.clone()), &rt::text(&[&":", &alt_dir])), Ok(Some(isub)) if isub.target.scan_path == canonicalize_existing_path(&ok_mytool)));
assert!(matches!(inspect_command_binary(&sh_ok, &None, &Some(tdir.clone()), ""), Ok(None)));
assert!(matches!(inspect_command_binary(&sh_dyn, &None, &Some(tdir.clone()), &alt_dir), Ok(None)));
// Blocking #3: verify_checked_target accepts unchanged file and rejects replacement, deletion, and shell PATH shadowing.
let Ok(Some(insp_alt)) = inspect_command_binary(&sh_ok, &None, &None, &alt_dir) else {
assert!(false);
break 'defer_215 Ok(());
};
let rc_ok: IsaRecheck = IsaRecheck { isa_mode: IsaMode::ForbidAvx512, target: BinaryTarget { scan_path: insp_alt.target.scan_path.clone(), ..insp_alt.target }, display_path: Str::lit("mytool"), resolved_exec: None, inspect_path: alt_dir.clone() };
assert!(matches!(verify_checked_target(&sh_ok, &None, &rc_ok), Ok(())));
let rc_shadow: IsaRecheck = IsaRecheck { isa_mode: IsaMode::ForbidAvx512, target: BinaryTarget { scan_path: insp_alt.target.scan_path.clone(), ..insp_alt.target }, display_path: Str::lit("mytool"), resolved_exec: None, inspect_path: rt::text(&[&sub_ok, &":", &alt_dir]) };
assert!(matches!(verify_checked_target(&sh_ok, &None, &rc_shadow), Err(SuiteError::IsaScanFailed(..))));
match rt::fs_ops::write_atomic(&alt_tool, &"#!/bin/sh\necho replaced-binary\n".as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
let fd_r: Fd = match rt::sys::fs::open(&alt_tool, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
assert!((match 'try_219: {
match rt::os::fchmod(fd_r.raw, 493) { Ok(v) => v, Err(e) => break 'try_219 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
match rt::sys::fs::close(fd_r) { Ok(v) => v, Err(e) => break 'defer_215 Err(e.into()) };
assert!(matches!(verify_checked_target(&sh_ok, &None, &rc_ok), Err(SuiteError::IsaScanFailed(message)) if message.contains("before execution")));
assert!((match 'try_220: {
match rt::os::remove_all(&alt_tool) { Ok(v) => v, Err(e) => break 'try_220 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
assert!(matches!(verify_checked_target(&sh_ok, &None, &rc_ok), Err(SuiteError::IsaScanFailed(message)) if message.contains("before execution")));
Ok(())
};
let _ = match 'try_221: {
match rt::os::remove_all(&tdir) { Ok(v) => v, Err(e) => break 'try_221 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_215__
}
});
}

#[test]
fn r5_strict_shell_allowlist_effective_x_ok_direct_symlink_recheck_and_cleanup_only_recheck() {
rt::testing::check(|| {
// Plain single commands with optional <, >, >>, 1>, 2> redirections and --flag=val args are accepted.
assert!(first_shell_program("mytool --flag=val > redir.out") == Some(Str::lit("mytool")));
assert!(first_shell_program("mytool --flag=val >redir.out") == Some(Str::lit("mytool")));
assert!(first_shell_program("mytool 1> out 2> err < in") == Some(Str::lit("mytool")));
assert!(first_shell_program("mytool >> log.txt") == Some(Str::lit("mytool")));
assert!(first_shell_program("mytool \"a | b\" 'c$d'") == Some(Str::lit("mytool")));
assert!(first_shell_program("mytool ''") == Some(Str::lit("mytool")));
assert!(first_shell_program("  ./tool --k=v  ") == Some(Str::lit("./tool")));
// Reject &>, >&, <&, <>, >|, <<, <<<, <( , >(, &, ||, ;, quotes/= in token 0, escapes/expansions, and bad redirs.
let bad_cmds: Vec<Str> = vec![Str::lit("/bin/true &>/dev/null ./other"), Str::lit("mytool &>/dev/null"), Str::lit("mytool &"), Str::lit("mytool || other"), Str::lit("mytool >&2"), Str::lit("mytool <&0"), Str::lit("mytool <>out"), Str::lit("mytool >|out"), Str::lit("mytool <<EOF"), Str::lit("mytool <<<hi"), Str::lit("mytool >(other)"), Str::lit("mytool 1>>out"), Str::lit("mytool 2>>out"), Str::lit("mytool 3>out"), Str::lit("mytool >>>out"), Str::lit("mytool>"), Str::lit("mytool >"), Str::lit("mytool >   "), Str::lit("mytool > >out"), Str::lit("mytool > 'out'"), Str::lit("mytool > \"out\""), Str::lit("mytool \"a$b\""), Str::lit("mytool \"a`b\""), Str::lit("mytool \"a\\\\b\""), Str::lit("mytool 'a\nb'"), Str::lit("mytool 'a\rb'"), Str::lit("mytool \nother"), Str::lit("mytool \rother"), Str::lit("mytool \\arg"), Str::lit("mytool $HOME"), Str::lit("mytool `other`"), Str::lit("mytool *"), Str::lit("mytool ?"), Str::lit("mytool [a]"), Str::lit("mytool ~"), Str::lit("mytool #comment"), Str::lit("mytool 'unterminated"), Str::lit("mytool \"unterminated"), Str::lit("\"mytool\" arg"), Str::lit("s'h' -c x"), Str::lit("'sh' -c ./other"), Str::lit("\"bash\" -c ./other"), Str::lit("=ls"), Str::lit("./a=b"), Str::lit("sh -c ./other"), Str::lit("/bin/sh -c ./other"), Str::lit("bash -c ./other"), Str::lit("dash -c ./other"), Str::lit("zsh -c ./other"), Str::lit("ksh -c ./other"), Str::lit("ash -c ./other"), Str::lit("fish -c ./other"), Str::lit("csh -c ./other"), Str::lit("tcsh -c ./other"), Str::lit("mksh -c ./other"), Str::lit("pdksh -c ./other"), Str::lit("yash -c ./other"), Str::lit("oksh -c ./other"), Str::lit("busybox sh"), Str::lit("toybox sh"), Str::lit("cmd.exe /c x"), Str::lit("pwsh -c x"), Str::lit("powershell.exe -c x"), Str::lit("eval ./other"), Str::lit("command ./other"), Str::lit("builtin echo hi"), Str::lit("nohup ./other"), Str::lit("nice ./other"), Str::lit("ionice ./other"), Str::lit("timeout 1 ./other"), Str::lit("stdbuf -o0 ./other"), Str::lit("taskset -c 0 ./other"), Str::lit("numactl --localalloc ./other"), Str::lit("setsid ./other"), Str::lit("strace ./other"), Str::lit("ltrace ./other"), Str::lit("xargs ./other"), Str::lit("sudo ./other"), Str::lit("su -c x"), Str::lit("doas ./other"), Str::lit("chroot / x"), Str::lit("source ./other"), Str::lit(". ./other"), Str::lit("then"), Str::lit("do"), Str::lit("typeset x=1"), Str::lit("declare x=1"), Str::lit("local x=1"), Str::lit("alias a=b"), Str::lit("unalias a"), Str::lit("pushd ."), Str::lit("popd"), Str::lit("set -e"), Str::lit("shopt -s nullglob"), Str::lit("trap x EXIT"), Str::lit("! ./other")];
for bc in bad_cmds.iter() {
assert!(matches!(first_shell_program(bc), None));
}
let cmd_sq: CommandSpec = CommandSpec { label: Str::lit("c"), raw: Str::lit("mytool 'a | b'"), argv: vec![Str::lit("cmd.exe"), Str::lit("-c"), Str::lit("mytool 'a | b'")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(candidate_program_token(&cmd_sq), None));
// Cleanup-only (no --prepare): build_isa_recheck activates whenever ISA checking is enabled and a target exists.
let fid_stub: FileId = FileId { dev: 1, low: 7, high: 0 };
let tgt_stub: BinaryTarget = BinaryTarget { scan_path: Str::lit("/x"), file_id: Some(fid_stub), file_len: 4, modified_ns: 1, changed_ns: 1 };
assert!(matches!(build_isa_recheck(IsaMode::Off, &None, &Some(tgt_stub), true, "./x", ""), None));
assert!(matches!(build_isa_recheck(IsaMode::Check, &None, &None, true, "./x", ""), None));
assert!(matches!(build_isa_recheck(IsaMode::Check, &None, &Some(BinaryTarget { scan_path: Str::lit("/x"), file_id: Some(fid_stub), file_len: 4, modified_ns: 1, changed_ns: 1 }), true, "./x", ""), Some(_)));
assert!(matches!(build_isa_recheck(IsaMode::ForbidAvx512, &None, &Some(BinaryTarget { scan_path: Str::lit("/x"), file_id: Some(fid_stub), file_len: 4, modified_ns: 1, changed_ns: 1 }), false, "/bin/sh", ""), Some(_)));
{
let _layer_236 = rt::sys::SystemFs::provide();
let _layer_237 = rt::sys::SystemEnv::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_r5_fixes")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let d_641: Str = rt::path::join(&dir, "d641");
let d_755: Str = rt::path::join(&dir, "d755");
let d_700: Str = rt::path::join(&dir, "d700");
let d_sub: Str = rt::path::join(&dir, "sub");
rt::sys::fs::create_dir(&d_641)?;
rt::sys::fs::create_dir(&d_755)?;
rt::sys::fs::create_dir(&d_700)?;
rt::sys::fs::create_dir(&d_sub)?;
let f_641: Str = rt::path::join(&d_641, "mytool");
let f_755: Str = rt::path::join(&d_755, "mytool");
let f_700: Str = rt::path::join(&d_700, "mytool");
let f_clean: Str = rt::path::join(&dir, "clean");
let f_repl: Str = rt::path::join(&dir, "repl");
rt::fs_ops::write_atomic(&f_641, b"#!/bin/sh\nexit 0\n")?;
rt::fs_ops::write_atomic(&f_755, b"#!/bin/sh\nexit 0\n")?;
rt::fs_ops::write_atomic(&f_700, b"#!/bin/sh\nexit 0\n")?;
rt::fs_ops::write_atomic(&f_clean, b"#!/bin/sh\necho clean\n")?;
rt::fs_ops::write_atomic(&f_repl, b"#!/bin/sh\necho repl\n")?;
let fd_641: Fd = rt::sys::fs::open(&f_641, OpenHow::Read)?;
assert!((match 'try_229: {
match rt::os::fchmod(fd_641.raw, 417) { Ok(v) => v, Err(e) => break 'try_229 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
rt::sys::fs::close(fd_641)?;
let fd_700: Fd = rt::sys::fs::open(&f_700, OpenHow::Read)?;
assert!((match 'try_230: {
match rt::os::fchmod(fd_700.raw, 448) { Ok(v) => v, Err(e) => break 'try_230 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
rt::sys::fs::close(fd_700)?;
for ep in [f_755.clone(), f_clean.clone(), f_repl.clone()].iter() {
let fd: Fd = rt::sys::fs::open(ep, OpenHow::Read)?;
assert!((match 'try_232: {
match rt::os::fchmod(fd.raw, 493) { Ok(v) => v, Err(e) => break 'try_232 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
rt::sys::fs::close(fd)?;
}
assert!(is_executable_file(&f_700));
assert!(is_executable_file(&f_755));
assert!(!is_executable_file(&d_755));
let at_cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
let end_233__ = 'defer_233: {
let owner_uid: u32 = match 'try_234: {
Ok(rt::sys::stat_uid(match at_cwd.fstatat_bytes(f_641.as_bytes(), 0) { Ok(v) => v, Err(e) => break 'try_234 Err(e) }))
} { Ok(v) => v, Err(Errno { .. }) => 0, };
if owner_uid != 0 {
assert!(!is_executable_file(&f_641));
let penv: Str = rt::text(&[&d_641, &":", &d_755]);
assert!(resolve_unix_exec_path("mytool", &penv) == Ok(f_755.clone()));
assert!(resolve_program_path_for("mytool", &None, &penv, target_os() as u8) == Some(canonicalize_existing_path(&f_755)));
}
// Direct-mode symlink retargeting under --cwd and bare-name PATH shadowing are detected by verify_checked_target.
let sub_dfd: DirFd = match rt::DirFd::open_dir(&d_sub) { Ok(v) => v, Err(e) => break 'defer_233 Err(e.into()) };
let mut sub_dfd_scope = Scoped::new(sub_dfd, rt::DirFd::close_quiet);
let sub_dfd = &mut *sub_dfd_scope;
match rt::os::symlinkat(&f_clean, sub_dfd, "tool") { Ok(v) => v, Err(e) => break 'defer_233 Err(e.into()) };
let spec_dir: CommandSpec = CommandSpec { label: Str::lit("t"), raw: Str::lit("./tool"), argv: vec![Str::lit("./tool")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
let Ok(Some(insp_dir)) = inspect_command_binary(&spec_dir, &Some(Str::lit("./tool")), &Some(d_sub.clone()), "") else {
assert!(false);
break 'defer_233 Ok(());
};
let rc_dir: IsaRecheck = IsaRecheck { isa_mode: IsaMode::ForbidAvx512, target: insp_dir.target, display_path: Str::lit("./tool"), resolved_exec: Some(Str::lit("./tool")), inspect_path: Str::new() };
assert!(matches!(verify_checked_target(&spec_dir, &Some(d_sub.clone()), &rc_dir), Ok(())));
let sub_link: Str = rt::path::join(&d_sub, "tool");
assert!((match 'try_235: {
match rt::os::remove_all(&sub_link) { Ok(v) => v, Err(e) => break 'try_235 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
match rt::os::symlinkat(&f_repl, sub_dfd, "tool") { Ok(v) => v, Err(e) => break 'defer_233 Err(e.into()) };
assert!(matches!(verify_checked_target(&spec_dir, &Some(d_sub), &rc_dir), Err(SuiteError::IsaScanFailed(..))));
let spec_bare: CommandSpec = CommandSpec { label: Str::lit("b"), raw: Str::lit("mytool"), argv: vec![Str::lit("mytool")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
let Ok(Some(insp_bare)) = inspect_command_binary(&spec_bare, &Some(f_755.clone()), &None, &d_755) else {
assert!(false);
break 'defer_233 Ok(());
};
let rc_bare_shadow: IsaRecheck = IsaRecheck { isa_mode: IsaMode::ForbidAvx512, target: insp_bare.target, display_path: Str::lit("mytool"), resolved_exec: Some(f_755), inspect_path: rt::text(&[&d_700, &":", &d_755]) };
assert!(matches!(verify_checked_target(&spec_bare, &None, &rc_bare_shadow), Err(SuiteError::IsaScanFailed(..))));
Ok(())
};
let _ = rt::DirFd::into_raw(at_cwd);
end_233__
}
});
}

#[test]
fn r6_shell_bare_builtins_resolved_symlink_target_and_unchanged_oversized_advisory_binary() {
rt::testing::check(|| {
let bare_builtins: Vec<Str> = vec![Str::lit("echo hi"), Str::lit("printf hello"), Str::lit("true"), Str::lit("false"), Str::lit("pwd"), Str::lit("test 1"), Str::lit("[ 1 ]"), Str::lit(":"), Str::lit(": arg"), Str::lit("kill -0 1"), Str::lit("read x"), Str::lit("wait"), Str::lit("umask"), Str::lit("ulimit"), Str::lit("getopts a x"), Str::lit("hash"), Str::lit("jobs"), Str::lit("fg"), Str::lit("bg"), Str::lit("disown"), Str::lit("times"), Str::lit("type ls"), Str::lit("which ls"), Str::lit("print hi"), Str::lit("let x"), Str::lit("fc -l"), Str::lit("history"), Str::lit("help"), Str::lit("enable"), Str::lit("mapfile"), Str::lit("readarray"), Str::lit("compgen"), Str::lit("complete"), Str::lit("compopt"), Str::lit("bind"), Str::lit("caller"), Str::lit("dirs"), Str::lit("logout"), Str::lit("suspend"), Str::lit("emulate"), Str::lit("autoload"), Str::lit("unfunction"), Str::lit("rehash"), Str::lit("whence ls"), Str::lit("limit"), Str::lit("unlimit"), Str::lit("sched"), Str::lit("vared x"), Str::lit("zmodload"), Str::lit("noglob mytool"), Str::lit("nocorrect mytool"), Str::lit("repeat 1 mytool"), Str::lit("foreach x"), Str::lit("break"), Str::lit("continue"), Str::lit("exit 0"), Str::lit("return 0"), Str::lit("shift"), Str::lit("chdir .")];
for bc in bare_builtins.iter() {
assert!(matches!(first_shell_program(bc), None));
}
assert!(is_shell_bare_builtin("["));
assert!(is_shell_bare_builtin(":"));
// Explicit paths to external binaries that share builtin names are accepted by the allowlist.
assert!(first_shell_program("/usr/bin/printf hello") == Some(Str::lit("/usr/bin/printf")));
assert!(first_shell_program("/usr/bin/true") == Some(Str::lit("/usr/bin/true")));
assert!(first_shell_program("/bin/echo hi") == Some(Str::lit("/bin/echo")));
assert!(first_shell_program("./true") == Some(Str::lit("./true")));
// cmd.exe bare builtins are rejected case-insensitively under cmd/cmd.exe, while POSIX keeps external paths.
let cmd_builtins: Vec<Str> = vec![Str::lit("cls"), Str::lit("DIR"), Str::lit("copy a b"), Str::lit("del a"), Str::lit("erase a"), Str::lit("move a b"), Str::lit("ren a b"), Str::lit("rename a b"), Str::lit("md d"), Str::lit("mkdir d"), Str::lit("rd d"), Str::lit("rmdir d"), Str::lit("ver"), Str::lit("vol"), Str::lit("PATH"), Str::lit("prompt"), Str::lit("title t"), Str::lit("color 07"), Str::lit("assoc"), Str::lit("ftype"), Str::lit("mklink a b"), Str::lit("call f"), Str::lit("goto end"), Str::lit("start x"), Str::lit("pause"), Str::lit("rem hi"), Str::lit("setlocal"), Str::lit("endlocal"), Str::lit("verify"), Str::lit("DATE"), Str::lit("TIME"), Str::lit("chdir ."), Str::lit("pushd ."), Str::lit("popd"), Str::lit("ECHO hi"), Str::lit("TYPE f")];
for cb in cmd_builtins.iter() {
let cs: CommandSpec = CommandSpec { label: Str::lit("c"), raw: rt::owned(&cb), argv: vec![Str::lit("cmd.exe"), Str::lit("-c"), rt::owned(&cb)], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(candidate_program_token(&cs), None));
}
let cmd_ext: CommandSpec = CommandSpec { label: Str::lit("c"), raw: Str::lit("C:/bin/mytool"), argv: vec![Str::lit("cmd.exe"), Str::lit("-c"), Str::lit("C:/bin/mytool")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(candidate_program_token(&cmd_ext) == Some(Str::lit("C:/bin/mytool")));
// Already-unverified advisory notes suppress rechecks; verified and not-x86-64 targets stay rechecked.
let fid_stub: FileId = FileId { dev: 1, low: 9, high: 0 };
let tgt_ok: BinaryTarget = BinaryTarget { scan_path: Str::lit("/x"), file_id: Some(fid_stub), file_len: 16, modified_ns: 1, changed_ns: 1 };
for &note in ["unverified: > 256 MiB", "unverified: script", "unverified: unknown format/arch", "unverified: no instructions disassembled", "unverified: binary changed before execution"].iter() {
let bm_u: BinaryMeta = BinaryMeta { path: Str::lit("/x"), format: Str::lit("large-file"), arch: Str::lit("unknown"), file_bytes: 283_115_520, stripped_bytes: 283_115_520, text_bytes: 0, is_stripped: true, linkage: Str::lit("unknown"), needed_libs: Vec::new(), isa_note: Some(rt::owned(&note)), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() };
assert!(matches!(build_isa_recheck(IsaMode::Check, &Some(bm_u), &Some(BinaryTarget { scan_path: Str::lit("/x"), ..tgt_ok }), true, "/x", ""), None));
}
let bm_arm: BinaryMeta = BinaryMeta { path: Str::lit("/x"), format: Str::lit("ELF64"), arch: Str::lit("aarch64"), file_bytes: 64, stripped_bytes: 64, text_bytes: 16, is_stripped: true, linkage: Str::lit("static"), needed_libs: Vec::new(), isa_note: Some(Str::lit("not x86-64")), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() };
assert!(matches!(build_isa_recheck(IsaMode::ForbidAvx512, &Some(bm_arm), &Some(tgt_ok), true, "/x", ""), Some(_)));
{
let _layer_246 = rt::sys::SystemFs::provide();
let _layer_247 = rt::sys::SystemEnv::provide();
let _layer_248 = rt::sys::stdio::Null::provide();
let _layer_249 = rt::sys::SystemProcess::provide();
let _layer_250 = rt::sys::clock::Live::provide();
let _layer_251 = rt::sys::random::Fixed::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_r6_fixes")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let d_bin: Str = rt::path::join(&dir, "bin");
rt::sys::fs::create_dir(&d_bin)?;
if is_executable_file("/usr/bin/printf") {
let sp_pf: CommandSpec = CommandSpec { label: Str::lit("pf"), raw: Str::lit("/usr/bin/printf hello"), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("/usr/bin/printf hello")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(resolve_command_binary(&sp_pf, &None, &None, ""), Ok(Some(_))));
}
// Symlink to /bin/sh (and /usr/bin/env when present) is rejected by canonical resolved basename in shell mode.
let bin_dfd: DirFd = rt::DirFd::open_dir(&d_bin)?;
let mut bin_dfd_scope = Scoped::new(bin_dfd, rt::DirFd::close_quiet);
let bin_dfd = &mut *bin_dfd_scope;
rt::os::symlinkat("/bin/sh", bin_dfd, "mytool")?;
let link_sh: Str = rt::path::join(&d_bin, "mytool");
let sp_bare_sh: CommandSpec = CommandSpec { label: Str::lit("ms"), raw: Str::lit("mytool -c true"), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("mytool -c true")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
let sp_path_sh: CommandSpec = CommandSpec { label: Str::lit("ms"), raw: rt::text(&[&link_sh, &" -c true"]), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), rt::text(&[&link_sh, &" -c true"])], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
let sp_ov_sh: CommandSpec = CommandSpec { label: Str::lit("ms"), raw: Str::lit("mytool -c true"), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("mytool -c true")], bin_override: Some(Str::lit("/usr/bin/true")), prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(resolve_command_binary(&sp_bare_sh, &None, &None, &d_bin), Ok(None)));
assert!(matches!(resolve_command_binary(&sp_path_sh, &None, &None, ""), Ok(None)));
assert!(matches!(resolve_command_binary(&sp_ov_sh, &None, &None, &d_bin), Ok(Some(_))));
if is_executable_file("/usr/bin/env") {
rt::os::symlinkat("/usr/bin/env", bin_dfd, "envtool")?;
let sp_env: CommandSpec = CommandSpec { label: Str::lit("me"), raw: Str::lit("envtool /usr/bin/true"), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("envtool /usr/bin/true")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(resolve_command_binary(&sp_env, &None, &None, &d_bin), Ok(None)));
}
// Strict exit 2 and advisory unverified note for bare builtin and symlink-to-shell.
assert_eq!(exec_words(&vec![Str::lit("--shell"), Str::lit("/bin/sh"), Str::lit("--forbid-avx512"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("printf hello")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--shell"), Str::lit("/bin/sh"), Str::lit("--forbid-avx512"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit(":")]), 2);
assert_eq!(exec_words(&vec![Str::lit("--shell"), Str::lit("/bin/sh"), Str::lit("--env"), rt::text(&[&"PATH=", &d_bin]), Str::lit("--forbid-avx512"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("mytool -c true")]), 2);
let j_sym: Str = rt::path::join(&dir, "sym.json");
assert_eq!(exec_words(&vec![Str::lit("--shell"), Str::lit("/bin/sh"), Str::lit("--env"), rt::text(&[&"PATH=", &d_bin]), Str::lit("--check-isa"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("--json"), j_sym.clone(), Str::lit("mytool -c true")]), 0);
let rep_sym: SuiteReport = rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&j_sym).unwrap_or_default())?;
assert!(matches!(rep_sym.results[0].binary, None));
let mut sym_unv: bool = false;
for n in rep_sym.notes.iter() {
if n.contains("unverified") {
sym_unv = true;
}
}
assert!(sym_unv);
// Retargeting a shell-mode symlink to /bin/sh before execution fails verify_checked_target.
let clean_sh: Str = rt::path::join(&dir, "clean");
rt::fs_ops::write_atomic(&clean_sh, b"#!/bin/sh\nexit 0\n")?;
let cfd: Fd = rt::sys::fs::open(&clean_sh, OpenHow::Read)?;
assert!((match 'try_242: {
match rt::os::fchmod(cfd.raw, 493) { Ok(v) => v, Err(e) => break 'try_242 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
rt::sys::fs::close(cfd)?;
rt::os::symlinkat(&clean_sh, bin_dfd, "relink")?;
let sp_rl: CommandSpec = CommandSpec { label: Str::lit("rl"), raw: Str::lit("relink"), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("relink")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
let Ok(Some(insp_rl)) = inspect_command_binary(&sp_rl, &None, &None, &d_bin) else {
assert!(false);
return Ok(());
};
let rc_rl: IsaRecheck = IsaRecheck { isa_mode: IsaMode::ForbidAvx512, target: insp_rl.target, display_path: Str::lit("relink"), resolved_exec: None, inspect_path: d_bin.clone() };
assert!(matches!(verify_checked_target(&sp_rl, &None, &rc_rl), Ok(())));
let rl_path: Str = rt::path::join(&d_bin, "relink");
assert!((match 'try_243: {
match rt::os::remove_all(&rl_path) { Ok(v) => v, Err(e) => break 'try_243 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
rt::os::symlinkat("/bin/sh", bin_dfd, "relink")?;
assert!(matches!(verify_checked_target(&sp_rl, &None, &rc_rl), Err(SuiteError::IsaScanFailed(..))));
// Unchanged > 256 MiB sparse binary retains "unverified: > 256 MiB" with 0 drift warnings.
let big_path: Str = rt::path::join(&dir, "big.bin");
let big_fd: Fd = rt::sys::fs::open(&big_path, OpenHow::Truncate)?;
assert!((match 'try_244: {
match rt::sys::fs::truncate(big_fd, 283_115_520) { Ok(v) => v, Err(e) => break 'try_244 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, }));
rt::sys::fs::close(big_fd)?;
let big_canon: Str = canonicalize_existing_path(&big_path);
let st_big: Stat = rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&big_canon))?;
let tgt_big: BinaryTarget = binary_target_from_stat(&big_canon, st_big);
assert!(stat_matches_binary_target(st_big, &tgt_big));
assert!(!stat_matches_binary_target(st_big, &BinaryTarget { file_len: 16, scan_path: tgt_big.scan_path.clone(), ..tgt_big }));
assert!(matches!(verify_target_identity("big.bin", &tgt_big, "before execution"), Ok(())));
assert!(matches!(verify_scan_target("big.bin", &tgt_big, "before"), Err(SuiteError::IsaScanFailed(..))));
let j_big: Str = rt::path::join(&dir, "big.json");
assert_eq!(exec_words(&vec![Str::lit("--bin"), big_path.clone(), Str::lit("--check-isa"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("2"), Str::lit("--json"), j_big.clone(), Str::lit("/usr/bin/true")]), 0);
let big_raw: Str = rt::sys::fs::read_text(&j_big).unwrap_or_default();
assert!(!big_raw.contains("changed before execution"));
assert!(!big_raw.contains("zmm_insns"));
let rep_big: SuiteReport = rt::json::decode::<SuiteReport>(&big_raw)?;
assert!(matches!(&rep_big.results[0].binary, Some(bm_big) if bm_big.isa_note == Some(Str::lit("unverified: > 256 MiB")) && matches!(bm_big.zmm_insns, None) && matches!(bm_big.ymm_insns, None) && matches!(bm_big.disasm_lines, None)));
for n in rep_big.notes.iter() {
assert!(!n.contains("changed before execution"));
}
assert_eq!(exec_words(&vec![Str::lit("--bin"), big_path, Str::lit("--forbid-avx512"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("/usr/bin/true")]), 2);
Ok(())
}
});
}

pub(crate) fn raw_run_ok(words: &Vec<Bytes>) -> bool {
let cmd: RawCommand = rt::RawCommand::new(rt::clone_vec(words));
let opts: SpawnOptions = SpawnOptions { stdin: StdinMode::Null, stdout: Stream::Inherit, stderr: Stream::Null, own_group: false, reset_sigpipe: true, detached: false };
let ch: ReadPipeChild = match rt::sys::spawn_stdout_raw(&cmd, &opts) { Ok(v) => v, Err(IoError { .. }) => return false, };
let ex: Exit = match rt::ReadPipeChild::close(ch) { Ok(v) => v, Err(IoError { .. }) => return false, };
exit_to_code(ex) == 0
}

pub(crate) fn bytes_str(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s.as_bytes());
b
}

pub(crate) fn mk_mux_arm(name: &str, sample: &Sample) -> ArmCapture {
let parity: ParityRecord = ParityRecord { checked: false, status: Str::lit("SKIPPED"), matches_baseline: true, exit_code: 0, stdout_bytes: 0, stdout_blake3: Str::new(), sorted: false, reason: Str::new(), parity_hash: None, digest: None };
ArmCapture { name: rt::owned(&name), raw_cmd: rt::owned(&name), parity, disqualified: false, binary: None, samples: vec![sample.clone()], rss_floor: None, rss_probe_count: None, rss_method: None, input_bytes: None, coded_bytes: None }
}

#[test]
fn pr3_hw_mux_residency_strict_live_offline_checks_and_hwextended_conversion() {
rt::testing::check(|| {
assert_eq!(&*rt::json::encode::<HwMuxStatus>(&HwMuxStatus::Unavailable), "\"unavailable\"");
assert_eq!(&*rt::json::encode::<HwMuxStatus>(&HwMuxStatus::Resident), "\"resident\"");
assert_eq!(&*rt::json::encode::<HwMuxStatus>(&HwMuxStatus::Scaled), "\"scaled\"");
assert!(rt::json::decode::<HwMuxStatus>("\"resident\"")? == HwMuxStatus::Resident);
assert!((match 'try_252: {
let _ = match rt::json::decode::<HwMuxStatus>("\"bogus\"") { Ok(v) => v, Err(e) => break 'try_252 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Bad { .. }) => true, }));
assert!(hw_mux_status_of(None, None) == HwMuxStatus::Unavailable);
assert!(hw_mux_status_of(Some(100), None) == HwMuxStatus::Unavailable);
assert!(hw_mux_status_of(Some(100), Some(100)) == HwMuxStatus::Resident);
assert!(hw_mux_status_of(Some(100), Some(50)) == HwMuxStatus::Scaled);
assert!(hw_mux_status_of(Some(0), Some(0)) == HwMuxStatus::Scaled);
// Offline --strict-hw-mux rejects rows carrying HW counters without residency fields.
let mut mp: Option<f64> = None;
let hw_no_res: IngestLine = IngestLine { name: Str::lit("a"), wall_ns: Some(10), instructions: Some(500), round: None, seq: None, predecessor: None, exit_code: None, stdout_bytes: None, digest: None, peak_rss_bytes: None, cycles: None, branch_misses: None, hw_time_enabled: None, hw_time_running: None, bytes: None, coded_bytes: None };
assert!(matches!(record_hw_mux(&hw_no_res, "x.jsonl", 1, HwMuxMode::Strict, &mut mp), Err(m) if m.contains("missing hw_time_enabled")));
assert!(matches!(record_hw_mux(&hw_no_res, "x.jsonl", 1, HwMuxMode::Relaxed, &mut mp), Ok(())));
let no_hw: IngestLine = IngestLine { name: Str::lit("a"), wall_ns: Some(10), round: None, seq: None, predecessor: None, exit_code: None, stdout_bytes: None, digest: None, peak_rss_bytes: None, instructions: None, cycles: None, branch_misses: None, hw_time_enabled: None, hw_time_running: None, bytes: None, coded_bytes: None };
assert!(matches!(record_hw_mux(&no_hw, "x.jsonl", 2, HwMuxMode::Strict, &mut mp), Ok(())));
let cyc_no_res: IngestLine = IngestLine { name: Str::lit("a"), wall_ns: Some(10), cycles: Some(100), round: None, seq: None, predecessor: None, exit_code: None, stdout_bytes: None, digest: None, peak_rss_bytes: None, instructions: None, branch_misses: None, hw_time_enabled: None, hw_time_running: None, bytes: None, coded_bytes: None };
assert!(matches!(record_hw_mux(&cyc_no_res, "x.jsonl", 3, HwMuxMode::Strict, &mut mp), Err(_)));
// HwExtended.time_enabled/time_running survive conversion even when unscheduled (all counters None).
let ext_unsched: HwExtended = HwExtended { time_enabled: Some(200), time_running: Some(0), instructions: None, cycles: None, branch_misses: None, cache_misses: None, l1d_misses: None, dtlb_misses: None, llc_misses: None, fe_stalls: None, be_stall_slots: None, stlf_stalls: None, be_dispatch_width: 0 };
let Some(hs_u) = hw_extended_to_sample(ext_unsched) else {
assert!(false);
return Ok(());
};
assert!(hs_u.time_enabled == Some(200) && hs_u.time_running == Some(0));
// Live check_live_hw_sample enforces strict residency on missing, zero, and scaled samples.
let mut live_mp: Option<f64> = None;
let base_s: Sample = Sample { round: 0, seq: 0, wall_ns: 100, peak_rss_bytes: 0, user_ns: 0, sys_ns: 0, minor_faults: Some(0), major_faults: Some(0), voluntary_csw: Some(0), involuntary_csw: Some(0), exit_code: 0, predecessor: None, hw: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable, page_faults: None };
let res_s: Sample = Sample { hw_time_enabled: Some(1000), hw_time_running: Some(1000), hw_mux_status: HwMuxStatus::Resident, ..base_s.clone() };
let scl_s: Sample = Sample { hw_time_enabled: Some(1000), hw_time_running: Some(600), hw_mux_status: HwMuxStatus::Scaled, ..base_s.clone() };
assert!(matches!(check_live_hw_sample("a", 0, 0, true, &res_s, HwMuxMode::Strict, &mut live_mp), Ok(())));
assert!(live_mp == Some(100.0));
assert!(matches!(check_live_hw_sample("a", 0, 1, true, &base_s, HwMuxMode::Strict, &mut live_mp), Err(SuiteError::HwMuxFailed(..))));
assert!(matches!(check_live_hw_sample("a", 0, 2, true, &scl_s, HwMuxMode::Strict, &mut live_mp), Err(SuiteError::HwMuxFailed(..))));
assert_eq!(SuiteError::HwMuxFailed(Str::lit("mux")).exit_code(), 2);
assert!(matches!(check_live_hw_sample("a", 0, 2, true, &scl_s, HwMuxMode::Relaxed, &mut live_mp), Ok(())));
assert!(live_mp == Some(60.0));
assert!(aggregate_hw_mux_status(&[mk_mux_arm("a", &res_s), mk_mux_arm("b", &res_s)]) == HwMuxStatus::Resident);
assert!(aggregate_hw_mux_status(&[mk_mux_arm("a", &res_s), mk_mux_arm("b", &scl_s)]) == HwMuxStatus::Scaled);
assert!(aggregate_hw_mux_status(&[mk_mux_arm("a", &base_s)]) == HwMuxStatus::Unavailable);
Ok(())
});
}

#[test]
fn pr3_ordering_auto_balanced_predecessor_hostinfo_parsers_publication_tier_and_ldd_parser() {
rt::testing::check(|| {
let o2: BenchOptions = parse_cli(&vec![Str::lit("/bin/true"), Str::lit("/bin/true")])?;
assert!(matches!(o2.order, Order::Abba));
let o3: BenchOptions = parse_cli(&vec![Str::lit("/bin/true"), Str::lit("/bin/true"), Str::lit("/bin/true")])?;
assert!(matches!(o3.order, Order::Random));
assert!(choose_random_seed(&o3) == Some(DEFAULT_RANDOM_SEED));
let o3_abba: BenchOptions = parse_cli(&vec![Str::lit("--order"), Str::lit("abba"), Str::lit("/bin/true"), Str::lit("/bin/true"), Str::lit("/bin/true")])?;
assert!(matches!(o3_abba.order, Order::Abba));
let o3_bal: BenchOptions = parse_cli(&vec![Str::lit("--order"), Str::lit("balanced"), Str::lit("--no-isa-deps"), Str::lit("/bin/true"), Str::lit("/bin/true"), Str::lit("/bin/true")])?;
assert!(matches!(o3_bal.order, Order::Balanced) && !o3_bal.isa_deps);
// Balanced 3 commands x 6 rounds covers every position (0,1,2) exactly twice per command.
let bal: Vec<ScheduleSlot> = build_schedule(3, 6, Order::Balanced, 0);
assert_eq!(bal.len() as u64, 18);
let mut pos_counts: Vec<u64> = vec![0; 9];
for idx in 0..18u64 {
let pos: u64 = idx % 3;
pos_counts[(bal[idx as usize].cmd_index * 3 + pos) as usize] += 1;
}
for k in 0..9u64 {
assert_eq!(pos_counts[k as usize], 2);
}
// HostInfo parsers.
let Some(st0) = parse_proc_stat_cpu("cpu  100 0 50 800 0 0 0 50 10 0\ncpu0 1 2 3 4 5 6 7 8 0 0\n") else {
assert!(false);
return Ok(());
};
assert!(st0.total == 1000 && st0.steal == 50);
let Some(st1) = parse_proc_stat_cpu("cpu  120 0 60 890 0 0 0 130 10 0\n") else {
assert!(false);
return Ok(());
};
assert!(st1.total == 1200 && st1.steal == 130);
assert!(matches!(compute_steal_pct(Some(st0), Some(st1)), Some(sp) if (sp - 40.0).abs() < 1.0e-9));
assert!(matches!(compute_steal_pct(Some(st0), Some(st0)), None));
assert!(matches!(parse_proc_stat_cpu("cpu 1 2 3\n"), None));
assert!(parse_smt_active("1\n") == Some(true) && parse_smt_active("0\n") == Some(false) && matches!(parse_smt_active("x"), None));
assert!(parse_thp_enabled("always [madvise] never\n") == Some(Str::lit("madvise")));
assert!(parse_thp_enabled("never\n") == Some(Str::lit("never")));
assert!(matches!(parse_thp_enabled("   "), None));
// publication_tier gate classification.
let (t_ok, r_ok) = evaluate_publication_tier(Some(0.5), true, 10, Some(0));
assert!(t_ok == "publishable" && r_ok.is_empty());
let (t_ld, r_ld) = evaluate_publication_tier(Some(0.6), true, 10, Some(0));
assert!(t_ld == "exploratory" && r_ld.len() == 1);
let (t_nl, _) = evaluate_publication_tier(None, true, 10, Some(0));
assert_eq!(&*t_nl, "exploratory");
let (t_lk, _) = evaluate_publication_tier(Some(0.5), false, 10, Some(0));
assert_eq!(&*t_lk, "exploratory");
let (t_rn, _) = evaluate_publication_tier(Some(0.5), true, 9, Some(0));
assert_eq!(&*t_rn, "exploratory");
let (t_pn, r_pn) = evaluate_publication_tier(Some(0.5), true, 10, None);
assert!(t_pn == "exploratory" && r_pn.len() == 1);
// ldd & readelf output parsing.
let ldd_txt: Str = Str::lit("\tlinux-vdso.so.1 (0x00007fff)\n\tlibcrypto.so.3 => /lib/x86_64-linux-gnu/libcrypto.so.3 (0x00007f01)\n\tlibmiss.so.1 => not found\n\t/lib64/ld-linux-x86-64.so.2 (0x00007f02)\n");
let lr: LddResult = {
let _layer_255 = rt::sys::MemFs::provide();

resolve_ldd_output(&ldd_txt, &None, &[])
};
assert!(lr.paths == vec![Str::lit("/lib/x86_64-linux-gnu/libcrypto.so.3")]);
assert!(lr.unresolved == vec![Str::lit("libmiss.so.1")]);
let re_txt: Str = Str::lit(" 0x0000000000000001 (NEEDED) Shared library: [libc.so.6]\n 0x0000000000000001 (NEEDED) Shared library: [libm.so.6]\n");
assert!(parse_readelf_needed(&re_txt) == vec![Str::lit("libc.so.6"), Str::lit("libm.so.6")]);
Ok(())
});
}

#[test]
fn pr3_ingest_missing_both_digests_predecessor_logging_and_non_utf_8_symlink_canonicalization() {
rt::testing::check(|| {
{
let _layer_262 = rt::sys::SystemFs::provide();
let _layer_263 = rt::sys::SystemEnv::provide();
let _layer_264 = rt::sys::stdio::Null::provide();
let _layer_265 = rt::sys::SystemProcess::provide();
let _layer_266 = rt::sys::clock::Live::provide();
let _layer_267 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_pr3")?;
let end_256__ = 'defer_256: {
// Missing digests on both sides must never yield parity_checked=true or PASS.
let jf_nodig: Str = rt::text(&[&dir, &"/nodig.jsonl"]);
match rt::fs_ops::write_atomic(&jf_nodig, b"{\"name\":\"a\",\"wall_ns\":1000}\n{\"name\":\"b\",\"wall_ns\":2000}\n") { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
let out_nd: Str = rt::text(&[&dir, &"/nodig.json"]);
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_nodig.clone(), Str::lit("--json"), out_nd.clone()]), 1);
let rep_nd: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&out_nd).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
assert!(!rep_nd.parity_checked && !rep_nd.parity_ok);
assert!(rep_nd.results[0].parity.status == "UNVERIFIED" && !rep_nd.results[0].parity.checked);
assert!(rep_nd.results[1].parity.status == "UNVERIFIED" && !rep_nd.results[1].parity.checked);
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_nodig, Str::lit("--no-verify")]), 0);
// Offline strict-hw-mux rejects HW counters with missing residency (exit 2).
let jf_nores: Str = rt::text(&[&dir, &"/nores.jsonl"]);
match rt::fs_ops::write_atomic(&jf_nores, b"{\"name\":\"a\",\"wall_ns\":1000,\"instructions\":500}\n") { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf_nores, Str::lit("--strict-hw-mux"), Str::lit("--no-verify")]), 2);
// 3-command live run uses random by default and logs predecessor indices across seq.
let out_3: Str = rt::text(&[&dir, &"/three.json"]);
assert_eq!(exec_words(&vec![Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("2"), Str::lit("--no-verify"), Str::lit("--json"), out_3.clone(), Str::lit("/usr/bin/true"), Str::lit("/usr/bin/true"), Str::lit("/usr/bin/true")]), 0);
let rep3: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&out_3).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
assert!(rep3.config.order == "random" && rep3.config.seed == Some(DEFAULT_RANDOM_SEED));
assert_eq!(&*rep3.host.runner_policy_version, RUNNER_POLICY_VERSION);
assert!(rep3.publication_tier == "exploratory" && rep3.tier_reasons.len() == 4);
let mut by_seq_cmd: Vec<u64> = vec![99; 6];
let mut by_seq_pred: Vec<Option<u64>> = vec![None; 6];
for ci in 0..3u64 {
for s in rep3.results[ci as usize].samples.iter() {
by_seq_cmd[s.seq as usize] = ci;
by_seq_pred[s.seq as usize] = s.predecessor;
}
}
assert!(matches!(by_seq_pred[0], None));
for sq in 1..6u64 {
assert!(by_seq_pred[sq as usize] == Some(by_seq_cmd[(sq - 1) as usize]));
}
// Linux-only: non-UTF-8 intermediate symlink mytool -> bad\xff -> /bin/sh fails closed.
if cfg!(target_os = "linux") {
let d1: Str = rt::text(&[&dir, &"/d_bad"]);
let d2: Str = rt::text(&[&dir, &"/d_good"]);
match rt::sys::fs::create_dir(&d1) { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
match rt::sys::fs::create_dir(&d2) { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
let good_bin: Str = rt::text(&[&d2, &"/mytool"]);
match rt::fs_ops::write_atomic(&good_bin, b"#!/bin/sh\nexit 0\n") { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
let gfd: Fd = match rt::sys::fs::open(&good_bin, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
assert!((match 'try_260: {
match rt::os::fchmod(gfd.raw, 493) { Ok(v) => v, Err(e) => break 'try_260 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
match rt::sys::fs::close(gfd) { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
let mut bad_link: Bytes = bytes_str(&rt::text(&[&d1, &"/bad"]));
rt::push_byte(&mut bad_link, 0xff);
let ok1: bool = raw_run_ok(&vec![bytes_str("/bin/ln"), bytes_str("-s"), bytes_str("/bin/sh"), rt::clone_vec(&bad_link)]);
let ok2: bool = raw_run_ok(&vec![bytes_str("/bin/ln"), bytes_str("-s"), rt::clone_vec(&bad_link), bytes_str(&rt::text(&[&d1, &"/mytool"]))]);
assert!(ok1 && ok2);
let sp_bare: CommandSpec = CommandSpec { label: Str::lit("b"), raw: Str::lit("mytool -c true"), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("mytool -c true")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
let sp_path: CommandSpec = CommandSpec { label: Str::lit("p"), raw: rt::text(&[&d1, &"/mytool -c true"]), argv: vec![Str::lit("/bin/sh"), Str::lit("-c"), rt::text(&[&d1, &"/mytool -c true"])], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
assert!(matches!(resolve_command_binary(&sp_bare, &None, &None, &rt::text(&[&d1, &":", &d2])), Ok(None)));
assert!(matches!(resolve_command_binary(&sp_path, &None, &None, ""), Ok(None)));
assert_eq!(exec_words(&vec![Str::lit("--shell"), Str::lit("/bin/sh"), Str::lit("--env"), rt::text(&[&"PATH=", &d1, &":", &d2]), Str::lit("--forbid-avx512"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("mytool -c true")]), 2);
let j_adv: Str = rt::text(&[&dir, &"/adv.json"]);
assert_eq!(exec_words(&vec![Str::lit("--shell"), Str::lit("/bin/sh"), Str::lit("--env"), rt::text(&[&"PATH=", &d1]), Str::lit("--check-isa"), Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("--json"), j_adv.clone(), Str::lit("mytool -c true")]), 0);
let rep_adv: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&j_adv).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_256 Err(e.into()) };
assert!(matches!(rep_adv.results[0].binary, None));
let _ = raw_run_ok(&vec![bytes_str("/bin/rm"), bytes_str("-f"), bad_link]);
};
Ok(())
};
let _ = match 'try_261: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_261 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_256__
}
});
}

#[test]
fn resolve_ldd_output_pathname_relative_lines_dt_needed_reconcile_and_build_ldd_env() {
rt::testing::check(|| {
let txt: Str = Str::lit("\tlinux-vdso.so.1 =>  (0x00007fff)\n\tlinux-gate.so.1 (0x00007ffe)\n\tstatically linked\n\t/opt/libfoo.so (0x00007f01)\n\t/opt/linux-vdso-fake/libevil.so (0x00007f09)\n\t./libbar.so (0x00007f02)\n\t../libup.so (0x00007f03)\n\tlibbaz.so => ./libbaz.so (0x00007f04)\n\tlibweird.so => cannot load (0x0)\n\t/lib64/ld-linux-x86-64.so.2 (0x00007f05)\n\t/lib/ld-musl-x86_64.so.1 (0x00007f06)\n");
let mut lr: LddResult = {
let _layer_268 = rt::sys::MemFs::provide();

resolve_ldd_output(&txt, &None, &[])
};
assert!(lr.paths == vec![Str::lit("/opt/libfoo.so"), Str::lit("/opt/linux-vdso-fake/libevil.so")]);
assert!(lr.unresolved == vec![Str::lit("libweird.so"), Str::lit("./libbar.so"), Str::lit("../libup.so"), Str::lit("libbaz.so")]);
// DT_NEEDED reconciliation catches missing deps, rejects wrong-dir absolute paths, and skips loaders.
reconcile_ldd_needed_with(&mut lr, &[Str::lit("libfoo.so")], &[Str::lit("/opt/libfoo.so"), Str::lit("/opt/other/libfoo.so"), Str::lit("libghost.so"), Str::lit("libweird.so"), Str::lit("ld-linux-x86-64.so.2"), Str::lit("linux-vdso.so.1")]);
assert!(lr.unresolved == vec![Str::lit("libweird.so"), Str::lit("./libbar.so"), Str::lit("../libup.so"), Str::lit("libbaz.so"), Str::lit("/opt/other/libfoo.so"), Str::lit("libghost.so")]);
// Loader env construction: preserves non-loader parent PATH, applies overrides, clears omitted, strips LD_AUDIT.
let inh: Vec<Str> = vec![Str::lit("PATH=/usr/bin"), Str::lit("LD_LIBRARY_PATH=/parent"), Str::lit("HOME=/h")];
let ov: Vec<Str> = vec![Str::lit("PATH=/empty"), Str::lit("LD_LIBRARY_PATH=/child"), Str::lit("LD_PRELOAD=/p.so"), Str::lit("LD_AUDIT=/a.so")];
let le: LddEnv = build_ldd_env(&inh, Some(&ov));
assert!(le.library_path == "/child" && le.preload == "/p.so" && le.audit == "/a.so");
let Some(env_v) = &le.env else {
assert!(false);
return Ok(());
};
assert!(env_value_of(env_v, "PATH") == Some(Str::lit("/usr/bin")));
assert!(env_value_of(env_v, "LD_LIBRARY_PATH") == Some(Str::lit("/child")));
assert!(env_value_of(env_v, "LD_PRELOAD") == Some(Str::lit("/p.so")));
assert!(matches!(env_value_of(env_v, "LD_AUDIT"), None));
let cleared: Vec<Str> = vec![Str::lit("PATH=/x")];
let lc: LddEnv = build_ldd_env(&inh, Some(&cleared));
assert_eq!(&*lc.library_path, "");
let Some(cv) = &lc.env else {
assert!(false);
return Ok(());
};
assert!(matches!(env_value_of(cv, "LD_LIBRARY_PATH"), None));
let empty_lp: Vec<Str> = vec![Str::lit("LD_LIBRARY_PATH=")];
let lce: LddEnv = build_ldd_env(&inh, Some(&empty_lp));
assert!(lce.library_path == "" && !lce.has_loader_env);
assert!(le.has_loader_env && !lc.has_loader_env);
for &extra in ["LD_DYNAMIC_WEAK=1", "LD_HWCAP_MASK=0x1", "LD_ORIGIN_PATH=/opt", "GLIBC_TUNABLES=glibc.malloc.mmap_threshold=1"].iter() {
let ex: Vec<Str> = vec![rt::owned(&extra)];
assert!(build_ldd_env(&[], Some(&ex)).has_loader_env);
assert!(build_ldd_env(&ex, None).has_loader_env);
}
Ok(())
});
}

#[test]
fn pr3_r2_ingest_later_missing_digest_and_predecessor_remap_on_name_reorder() {
rt::testing::check(|| {
let d: Str = Str::lit("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef");
// Round 0 has digests on both A and B; round 1 omits digest on B.
let late_miss: Str = rt::text(&[&"{\"name\":\"A\",\"round\":0,\"wall_ns\":1000,\"digest\":\"", &d, &"\"}\n{\"name\":\"B\",\"round\":0,\"wall_ns\":1000,\"digest\":\"", &d, &"\"}\n{\"name\":\"A\",\"round\":1,\"wall_ns\":1000,\"digest\":\"", &d, &"\"}\n{\"name\":\"B\",\"round\":1,\"wall_ns\":1000}\n"]);
let Ok(blm) = parse_ingest_jsonl(&late_miss, "lm.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
assert!(blm.groups[0].has_digest && !blm.groups[1].has_digest);
let Ok((plm, dlm)) = evaluate_ingest_parity(&blm.groups, VerifySwitch::On, VerifyOrder::Raw, ParityHash::Sha256, true) else {
assert!(false);
return Ok(());
};
assert!(!dlm[0] && dlm[1] && !plm[1].checked && plm[1].reason.contains("digest presence"));
// Earlier exit_code error must not mask a later missing digest.
let mask_miss: Str = rt::text(&[&"{\"name\":\"A\",\"round\":0,\"wall_ns\":1000,\"exit_code\":0,\"digest\":\"", &d, &"\"}\n{\"name\":\"A\",\"round\":1,\"wall_ns\":1000,\"exit_code\":1,\"digest\":\"", &d, &"\"}\n{\"name\":\"A\",\"round\":2,\"wall_ns\":1000,\"exit_code\":0}\n"]);
let Ok(bmm) = parse_ingest_jsonl(&mask_miss, "mm.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
assert!(!bmm.groups[0].has_digest);
// Reordering [A, B] -> [B, A] remaps predecessor (B: 0->1, 7->None; A: None->None, 1->0).
let reord_jsonl: Str = rt::text(&[&"{\"name\":\"A\",\"round\":0,\"seq\":0,\"wall_ns\":1000,\"digest\":\"", &d, &"\"}\n{\"name\":\"B\",\"round\":0,\"seq\":1,\"predecessor\":0,\"wall_ns\":1000,\"digest\":\"", &d, &"\"}\n{\"name\":\"A\",\"round\":1,\"seq\":2,\"predecessor\":1,\"wall_ns\":1000,\"digest\":\"", &d, &"\"}\n{\"name\":\"B\",\"round\":1,\"seq\":3,\"predecessor\":7,\"wall_ns\":1000,\"digest\":\"", &d, &"\"}\n"]);
let Ok(br) = parse_ingest_jsonl(&reord_jsonl, "r.jsonl", HwMuxMode::Relaxed, &[Str::lit("B"), Str::lit("A")]) else {
assert!(false);
return Ok(());
};
assert!(br.groups[0].name == "B" && br.groups[1].name == "A");
assert!(br.groups[0].samples[0].predecessor == Some(1));
assert!(matches!(br.groups[0].samples[1].predecessor, None));
assert!(matches!(br.groups[1].samples[0].predecessor, None));
assert!(br.groups[1].samples[1].predecessor == Some(0));
// Partial --name C reorders [A, B, C] -> [C, A, B] (0->1, 1->2, 2->0, 99->None).
let three: Str = Str::lit("{\"name\":\"A\",\"round\":0,\"predecessor\":2,\"wall_ns\":10}\n{\"name\":\"B\",\"round\":0,\"predecessor\":0,\"wall_ns\":10}\n{\"name\":\"C\",\"round\":0,\"predecessor\":1,\"wall_ns\":10}\n{\"name\":\"C\",\"round\":1,\"predecessor\":99,\"wall_ns\":10}\n{\"name\":\"A\",\"round\":1,\"wall_ns\":10}\n{\"name\":\"B\",\"round\":1,\"wall_ns\":10}\n");
let Ok(b3) = parse_ingest_jsonl(&three, "t3.jsonl", HwMuxMode::Relaxed, &[Str::lit("C")]) else {
assert!(false);
return Ok(());
};
assert!(b3.groups[0].name == "C" && b3.groups[1].name == "A" && b3.groups[2].name == "B");
assert!(b3.groups[0].samples[0].predecessor == Some(2));
assert!(matches!(b3.groups[0].samples[1].predecessor, None));
assert!(b3.groups[1].samples[0].predecessor == Some(0));
assert!(b3.groups[2].samples[0].predecessor == Some(1));
// Without --name, out-of-range predecessor is still cleared to None.
let Ok(bno) = parse_ingest_jsonl(&three, "t3.jsonl", HwMuxMode::Relaxed, &[]) else {
assert!(false);
return Ok(());
};
assert!(matches!(bno.groups[2].samples[1].predecessor, None));
{
let _layer_273 = rt::sys::SystemFs::provide();
let _layer_274 = rt::sys::SystemEnv::provide();
let _layer_275 = rt::sys::stdio::Null::provide();
let _layer_276 = rt::sys::SystemProcess::provide();
let _layer_277 = rt::sys::clock::Live::provide();
let _layer_278 = rt::sys::random::Fixed::provide();

let dir: Str = rt::os::temp_dir("/tmp", "bbench_r2_ing")?;
let end_270__ = 'defer_270: {
let jf: Str = rt::text(&[&dir, &"/late.jsonl"]);
let out_j: Str = rt::text(&[&dir, &"/late.json"]);
let out_nv: Str = rt::text(&[&dir, &"/late_nv.json"]);
match rt::fs_ops::write_atomic(&jf, &late_miss.as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf.clone(), Str::lit("--json"), out_j.clone()]), 1);
let rep: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&out_j).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
assert!(!rep.parity_checked && !rep.parity_ok);
assert_eq!(exec_words(&vec![Str::lit("--ingest-jsonl"), jf, Str::lit("--no-verify"), Str::lit("--json"), out_nv.clone()]), 0);
let rep_nv: SuiteReport = match rt::json::decode::<SuiteReport>(&rt::sys::fs::read_text(&out_nv).unwrap_or_default()) { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
assert!(!rep_nv.parity_checked && rep_nv.parity_ok);
// Relative ldd resolution against cwd and fake ldd child env/cwd forwarding + fail-closed checks.
let work: Str = rt::text(&[&dir, &"/work"]);
let bin_d: Str = rt::text(&[&dir, &"/bin"]);
let empty_d: Str = rt::text(&[&dir, &"/empty"]);
match rt::sys::fs::create_dir(&work) { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
match rt::sys::fs::create_dir(&bin_d) { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
match rt::sys::fs::create_dir(&empty_d) { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
let rel_so: Str = rt::text(&[&work, &"/librel.so"]);
let target: Str = rt::text(&[&dir, &"/app"]);
match rt::fs_ops::write_atomic(&rel_so, b"fake") { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
match rt::fs_ops::write_atomic(&target, b"fake") { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
let resolved: LddResult = resolve_ldd_output("\t./librel.so (0x1)\n\tlibmiss.so => ./nope.so (0x2)\n", &Some(work.clone()), &[Str::lit("./librel.so"), Str::lit("libabsent.so")]);
assert!(resolved.paths == vec![canonicalize_existing_path(&rel_so)]);
assert!(resolved.unresolved == vec![Str::lit("libmiss.so"), Str::lit("libabsent.so")]);
let mock_ldd: Str = rt::text(&[&bin_d, &"/ldd"]);
let script: Str = rt::text(&[&"#!/bin/sh\necho \"\tlibenv.so => $LD_LIBRARY_PATH/libenv.so (0x1)\"\necho \"\t./librel.so (0x2)\"\necho \"\tlibaud.so => $LD_AUDIT (0x3)\"\nif [ \"$(pwd -P)\" != \"$(cd '", &work, &"' && pwd -P)\" ]; then exit 9; fi\n"]);
match rt::fs_ops::write_atomic(&mock_ldd, &script.as_bytes().to_vec()) { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
let fd: Fd = match rt::sys::fs::open(&mock_ldd, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
assert!((match 'try_271: {
match rt::os::fchmod(fd.raw, 493) { Ok(v) => v, Err(e) => break 'try_271 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, }));
match rt::sys::fs::close(fd) { Ok(v) => v, Err(e) => break 'defer_270 Err(e.into()) };
let cenv: Vec<Str> = vec![Str::lit("LD_LIBRARY_PATH=/opt/custom"), Str::lit("LD_PRELOAD=/opt/miss_pre.so"), Str::lit("LD_AUDIT=/opt/aud.so")];
let Ok(deps) = resolve_elf_deps(&target, &[Str::lit("libenv.so"), Str::lit("./librel.so")], &bin_d, &Some(work), &Some(cenv)) else {
assert!(false);
break 'defer_270 Ok(());
};
assert!(deps.paths == vec![Str::lit("/opt/custom/libenv.so"), canonicalize_existing_path(&rel_so)]);
assert!(deps.unresolved == vec![Str::lit("libaud.so"), Str::lit("/opt/miss_pre.so"), Str::lit("LD_AUDIT:/opt/aud.so")]);
// Missing ldd with active LD_LIBRARY_PATH fails closed instead of probing std dirs.
assert!(matches!(resolve_elf_deps(&target, &[Str::lit("libc.so.6")], &empty_d, &None, &Some(vec![Str::lit("LD_LIBRARY_PATH=/opt/custom")])), Err(_)));
// Missing child cwd with ldd present fails closed.
assert!(matches!(resolve_elf_deps(&target, &[], &bin_d, &Some(rt::text(&[&dir, &"/no_such_dir"])), &None), Err(_)));
Ok(())
};
let _ = match 'try_272: {
match rt::os::remove_all(&dir) { Ok(v) => v, Err(e) => break 'try_272 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
end_270__
}
});
}

#[test]
fn macho64_meta_adds_bounded_dwarf_filesize_to_strip_drop_capped_at_file_bytes() {
rt::testing::check(|| {
let mut mo: Bytes = vec![0; 500];
store_u32_le(&mut mo, 0, 0xfeed_facf);
store_u32_le(&mut mo, 4, 0x0100_000c); // CPU_TYPE_ARM64
store_u32_le(&mut mo, 16, 2); // ncmds = 2
store_u32_le(&mut mo, 20, 96); // sizeofcmds = 72 + 24
// Cmd 0 at 32: LC_SEGMENT_64 (0x19), size = 72, segname = "__DWARF", filesize = 120 (at +48 = 80)
store_u32_le(&mut mo, 32, 0x19);
store_u32_le(&mut mo, 36, 72);
copy_bytes(&mut mo, 40, b"__DWARF", 0, 7);
store_u64_le(&mut mo, 80, 120);
// Cmd 1 at 104: LC_SYMTAB (0x02), size = 24, nsyms = 2 (32 B), strsize = 18 B -> 50 B
store_u32_le(&mut mo, 104, 0x02);
store_u32_le(&mut mo, 108, 24);
store_u32_le(&mut mo, 116, 2);
store_u32_le(&mut mo, 124, 18);
let meta: BinaryMeta = inspect_binary_bytes("/bin/mac_dwarf", &mo);
assert!(!meta.is_stripped);
// 120 (__DWARF) + 50 (symtab) = 170 -> stripped_bytes = 500 - 170 = 330
assert_eq!(meta.stripped_bytes, 330);
assert_eq!(meta.debug_bytes, 120);
// Capped at file_bytes when __DWARF + symtab exceed file_bytes (150 B)
let mut mo_cap: Bytes = vec![0; 150];
copy_bytes(&mut mo_cap, 0, &mo, 0, 150);
let meta_cap: BinaryMeta = inspect_binary_bytes("/bin/mac_dwarf_cap", &mo_cap);
// strip_drop is capped at file_bytes (150); stripped_size(150, 150) returns file_bytes (150)
assert!(!meta_cap.is_stripped && meta_cap.stripped_bytes == 150 && meta_cap.debug_bytes == 120);
// Multiple __DWARF segments exceeding file_bytes cap debug_bytes at file_bytes (200 B)
// The copied fixture header already has ncmds = 2.
let mut mo_two: Bytes = vec![0; 200];
copy_bytes(&mut mo_two, 0, &mo, 0, 104);
store_u32_le(&mut mo_two, 20, 144); // sizeofcmds = 72 + 72
copy_bytes(&mut mo_two, 104, &mo, 32, 72);
let meta_two: BinaryMeta = inspect_binary_bytes("/bin/mac_dwarf_two", &mo_two);
assert!(!meta_two.is_stripped && meta_two.debug_bytes == 200);
Ok(())
});
}

#[test]
fn parse_ldd_lines_records_empty_rhs_non_ignored_deps_as_unresolved() {
rt::testing::check(|| {
let p: ParsedLdd = parse_ldd_lines("\tlibfoo.so => (0x00007f)\n\tlinux-vdso.so.1 => (0x00007f)\n");
assert!(p.unresolved == vec![Str::lit("libfoo.so")]);
Ok(())
});
}

pub struct FailResolveSuffixFs {
suffix: Str,
}
impl FailResolveSuffixFs {
pub fn provide(suffix: Str) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { suffix });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for FailResolveSuffixFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
/// Appends the whole file at `path` to `into`, so a caller reading many files reuses one
/// buffer. A failure leaves the bytes and length of `into` as they were; its capacity may
/// have grown.
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
/// Replaces `path` with `bytes`. Under [[std.sys.SystemFs]], delegates to
/// [[std.os.save_atomic]]: writes a sibling temporary file, flushes file data to stable
/// storage (`fsync` or its platform equivalent), atomically renames it over `path`, and syncs
/// the parent directory. On POSIX, replacing an existing regular file preserves its `0777`
/// mode bits; creating a new file uses mode `0600` masked by `umask`.
///
/// [[std.sys.Fs.write_atomic]] also uses a sibling temporary file and atomic rename, but omits
/// `fsync`, so use it for fast atomic replacement when power-loss durability is not required.
/// [[std.sys.Fs.open]] (or [[std.sys.Fs.open_mode_os]]) with [[std.sys.Fs.write_all]] streams
/// directly without temporary files or `fsync`. Use [[std.sys.Fs.write_durable]] for explicit
/// [[std.os.SyncMode]] control.
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
/// What `dir` holds, without `.`, `..` or names that aren't UTF-8. [[std.sys.SystemFs]] sorts it
/// by name.
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
/// Lists `dir` as [[std.sys.Fs.list]] does, plus the raw bytes of any entry name that is not
/// valid UTF-8 (`invalid`). UTF-8-only virtual layers inherit empty `invalid` via `list`.
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
/// Metadata for `path` itself, the entry a symbolic link is rather than its target (`lstat`):
/// a link answers `kind = FileKind.Symlink`, so a caller tells the two apart. [[std.sys.Fs.lstat]]
/// spells the same guarantee for code where the `lstat` answer is the point.
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::sys::fs::stat(path)
}
/// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
/// A caller can compare its file_id with the path's without closing the descriptor.
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
rt::sys::fs::stat_fd(fd)
}
/// Initial byte reservation hint (at most `READ_BACKED_PREALLOC_CAP`) for
/// [[std.sys.Fs.read_regular_bounded_fd]] on regular files larger than `READ_PREALLOC_CAP`.
/// Defaults to `READ_PREALLOC_CAP` (and `priv` keeps it out of the public surface and implicit
/// `..` forwarding); [[std.sys.SystemFs]] answers the block-backed `fstat` hint.
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
/// Creates `path` atomically with permission bits `mode` (masked by umask; e.g. `0o700` = `448`
/// for private scratch directories). In-memory/simulated layers ignore POSIX mode bits.
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
if path.ends_with(&*self.suffix) {
return Err(rt::sys::io(IoKind::Invalid, path));
}
rt::sys::fs::resolve(path)
}
/// Whether anything stands at `path` (`lstat`, so a dangling symlink counts). A missing
/// entry, or a parent that is no directory, answers `false`; any other failure fails.
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
/// Makes the directory `path` and every missing one above it, like `mkdir -p`. A directory
/// or symlink already standing at a step is fine; anything else in the way fails `Exists`.
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
/// Removes the file, link or whole directory tree at `path`, like `rm -r`, unlinking a
/// symlink and never following it. A `path` that is already gone is done, not a failure.
/// When removing an entry inside a directory fails, `IoError.path` names that entry.
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
/// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
/// descriptor is close-on-exec, and `close` is the only way to give it back.
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
/// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
/// bytes landed, `0` at end of file.
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
/// Writes all of `bytes` to `fd`.
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
/// Flushes `fd`'s written bytes as `how` asks (`std.os.sync_as`).
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
/// Takes the advisory lock `how` names on `fd`, or releases it (`Unlock`). A whole-file lock
/// request replaces the previous whole-file mode for the same open file description; repeating
/// a held mode does not stack another lock. Conversion between shared and exclusive need not be
/// atomic: on Linux and Windows the previous lock may be released before the new mode is
/// acquired, and if acquiring the new mode then fails, the previous lock is not restored. All
/// byte-range modes (`Range*`, including `RangeTestExclusive` and `RangeUnlock`) require
/// `len > 0` and `start + len <= std.sys.MAX_FILE_LEN`; `len == 0` or a range past
/// `std.sys.MAX_FILE_LEN` fails with `IoKind.Invalid` (`EINVAL`). On Windows, byte-range modes
/// overlapping the reserved sentinel byte `0x7FFF_FFFF_0000_0000` also fail with
/// `IoKind.Invalid` (`EINVAL`). To test a whole-file lock without waiting, open the file again
/// and lock that descriptor with `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone
/// holds it.
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
/// The size in bytes of the file open as `fd` (`fstat`).
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
/// Appends up to `len` bytes of the file open as `fd`, from file offset `at`, to `into`
/// (`pread`, so the descriptor's own offset is neither read nor moved): how many landed,
/// fewer than `len` only at end of file. A failure leaves `into` as it was.
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
/// Writes all of `bytes` to the file open as `fd` starting at file offset `at` (`pwrite`, so
/// the descriptor's own offset is neither read nor moved), returning `bytes.len` once all bytes
/// have landed. Rejects `at > MAX_FILE_LEN`, `at + bytes.len > MAX_FILE_LEN`, `OpenHow.Append`
/// (`Invalid` / `EINVAL`), and read-only descriptors (`io_of(EBADF)`).
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
/// Cuts or extends the file open as `fd` to exactly `len` bytes (`ftruncate`); an
/// extension reads back as zeros.
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
/// Returns `(pid, nonce)` to seed exclusive sibling temp filenames beside `leaf` in
/// [[std.sys.Fs.write_atomic]]: real `(getpid, temp_nonce)` on host filesystems and
/// deterministic `(0, 0)` on virtual or simulated filesystems.
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
/// Copies the regular file at `from` to `to` under `opts`, answering the bytes copied.
/// Never follows symlinks at either end, rejects self-copy/hardlinks, and publishes atomically.
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
/// Opaque [[std.sys.NativeFileFd]] witness carrying a non-owning borrow of `fd` when it names
/// a real OS descriptor handled by [[std.sys.SystemFs]] (`Some`), or `None` for virtual,
/// in-memory or simulated layers whose descriptors are not kernel file descriptors.
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
/// Whether the caller may create, write, rename and remove entries directly beneath
/// this directory and its pinned subdirectories using native descriptor-relative calls.
/// A reopened directory must match the still-open `dir` by file identity. Forwarding
/// [[std.sys.Fs.native_fd]] alone leaves these mutations under layer control.
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
/// Sealed token gating the file-watcher helpers (`std.sys.pal_watch_*`), which call the system
/// directly with paths and descriptor numbers of the caller's choosing. Defaults to `None` (and
/// `priv` prevents external calls and implicit `..` forwarding), so a layer that narrows
/// `std.sys.Fs` turns them off; only [[std.sys.SystemFs]] returns `Some`.
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
/// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
/// when creating a new file (ignored on virtual/in-memory layers).
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
/// Appends the whole file at lossless `OsPath` `path` to `into`.
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
/// Durably writes `bytes` to lossless `OsPath` `path` (`save_atomic`).
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
/// Metadata for lossless `OsPath` `path` itself without following a final symbolic link (`lstat`).
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
/// Metadata for lossless `OsPath` `path` following symbolic links (`stat`).
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_follow_os(path)
}
/// Whether anything stands at lossless `OsPath` `path` (`lstat`, so a dangling symlink counts).
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
/// Removes the file, symlink, or empty directory at lossless `OsPath` `path`.
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
/// Atomically renames lossless `OsPath` `from` over `to`.
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
/// Hard-links lossless `OsPath` `from` to `to`, failing `Exists` if `to` already exists.
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
/// Creates a symbolic link at `link` pointing to `target` (`symlinkat(2)` on POSIX). Fails
/// `ENOSYS` on Windows, WASM, and virtual layers unless overridden (implemented by
/// [[std.sys.MemFs]] and [[std.sys.SimFs]]).
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
/// Creates directory at lossless `OsPath` `path` with permission bits `mode`.
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
/// Flushes directory metadata at lossless `OsPath` `dir` (`""` means working directory `"."`).
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
/// Maps regular file at lossless `OsPath` `path` read-only as a linear `std.ReadMap`.
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
/// Maps the regular file already open as `fd` read-only over that descriptor, without
/// re-resolving any path (no TOCTOU): `SystemFs` maps it directly with one `fstat`, while
/// `MemFs`/`SimFs` answer an owned point-in-time snapshot of the open descriptor's bytes.
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
/// Maps the shared-memory regular file already open as `fd` read-only as an aliasing-safe
/// `std.SharedReadMap`: another process may write the pages concurrently, so reads go only
/// through bounds-checked atomic loads (`load_u32_le`, `load_u64_le`, `copy_out`).
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
/// Reads once from `fd` onto the end of `into`, appending at most `max_bytes` bytes even when
/// `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately without
/// reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap from
/// EOF). On [[std.sys.SystemFs]], the single read requests
/// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
/// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
/// stream), reusing existing spare capacity without allocating when it already covers the
/// request, retrying `EINTR`, and leaving `into`'s length and existing bytes unchanged on EOF
/// or error (capacity may have grown). [[std.sys.SimFs]] and [[std.sys.MemFs]] read at most
/// `min(max_bytes, std.sys.READ_SPARE)` bytes and advance the descriptor cursor by the exact
/// count returned. Layers that do not override this op fail `std.os.ENOTSUP` (even when
/// `max_bytes == 0`) rather than calling [[std.sys.Fs.read_some]] and truncating, which would
/// discard unread bytes from a non-seekable stream.
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
/// Atomically exchanges the directory entries at `from` and `to` without following a trailing
/// symbolic link on either path (`renameat2(RENAME_EXCHANGE)` on Linux,
/// `renameatx_np(RENAME_SWAP)` on macOS). Both paths must already exist on the same filesystem
/// and may differ in kind (for example a regular file and a directory, or a file and a
/// symbolic link). Exchanging an existing path with itself is a no-op; a missing path leaves
/// the other untouched and fails `NotFound`. Never simulates exchange with a non-atomic
/// multi-step rename: [[std.sys.SystemFs]] fails `std.os.ENOTSUP` on Windows, `std.os.ENOSYS`
/// on WASM, and propagates unsupported-filesystem errors unchanged. Layers that do not
/// override this op fail `std.os.ENOTSUP`.
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
/// Sets access and modification timestamps on `path`, following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, 0)` on POSIX; `SetFileInformationByHandle(FileBasicInfo)`
/// on Windows). Because [[std.sys.Stat]] exposes only `modified`, [[std.sys.MemFs]] and
/// [[std.sys.SimFs]] accept `atime` and store only `mtime`. Both virtual layers use a
/// deterministic counter updated only by `set_times*`, not wall-clock writes or truncates.
/// Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
/// Sets access and modification timestamps on `path` without following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, AT_SYMLINK_NOFOLLOW)` on POSIX; `FILE_FLAG_OPEN_REPARSE_POINT`
/// on Windows), so dangling symbolic links succeed. Fails `ENOSYS` on WASM and on layers that
/// do not override this op.
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
/// Sets access and modification timestamps on open descriptor `fd` (`futimens(2)` on POSIX;
/// `SetFileInformationByHandle(FileBasicInfo)` with a `ReOpenFile` fallback on Windows). Works
/// on read-only and directory descriptors on POSIX, Windows, [[std.sys.MemFs]], and
/// [[std.sys.SimFs]]. Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

pub struct FailResolveAllFs;
impl FailResolveAllFs {
pub fn provide() -> rt::service::Provided {
rt::sys::FS.provide_fixed(&(&Self as &dyn rt::sys::Fs))
}
}
impl rt::sys::Fs for FailResolveAllFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::sys::fs::stat(path)
}
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
rt::sys::fs::stat_fd(fd)
}
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
Err(rt::sys::io(IoKind::Denied, path))
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_follow_os(path)
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

pub(crate) fn make_relative_from_abs(cwd: &str, abs_target: &str) -> Str {
let mut rel: Str = Str::new();
for seg in rt::text::split(cwd, "/").iter() {
if !seg.is_empty() {
rel.push_str("../");
}
}
let tail: Str = if abs_target.starts_with("/") {
Str::from(&abs_target[1..abs_target.len()])
} else {
rt::owned(&abs_target)
};
rel.push_str(&tail);
rel
}

#[test]
fn resolve_unix_exec_path_absolutizes_relative_path_fallback_and_propagates_unresolvable_cwd() {
rt::testing::check(|| {
{
let _layer_283 = rt::sys::SystemFs::provide();
let _layer_284 = rt::sys::SystemEnv::provide();

let td: TempDir = rt::TempDir::with_prefix("bbench_rel_res")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let bin: Str = rt::path::join(&dir, "bin");
rt::sys::fs::create_dir(&bin)?;
let tool: Str = rt::path::join(&bin, "tool");
rt::fs_ops::write_atomic(&tool, b"#!/bin/sh\n")?;
let fd: Fd = rt::sys::fs::open(&tool, OpenHow::Read)?;
let chmod_ok: bool = match 'try_280: {
match rt::os::fchmod(fd.raw, 493) { Ok(v) => v, Err(e) => break 'try_280 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
rt::sys::fs::close(fd)?;
assert!(chmod_ok);
let cwd: Str = rt::sys::fs::resolve(".")?;
let abs_bin: Str = rt::sys::fs::resolve(&bin)?;
let abs_tool: Str = rt::sys::fs::resolve(&tool)?;
let rel_bin: Str = make_relative_from_abs(&cwd, &abs_bin);
assert!(!rel_bin.starts_with("/"));
assert!(resolve_unix_exec_path("tool", &rel_bin) == Ok(abs_tool.clone()));
// When Fs.resolve fails on the match itself (e.g. non-UTF-8 symlink target), fall back to
// cwd-joined absolute path so the result never resolves against a different --cwd.
{
let _layer_281 = FailResolveSuffixFs::provide(Str::lit("/tool"));

let want_abs: Str = join_cwd_for(&Some(cwd), &rt::text(&[&rel_bin, &"/tool"]), 0);
assert!(want_abs.starts_with("/"));
assert!(resolve_unix_exec_path("tool", &rel_bin) == Ok(want_abs.clone()));
assert!(is_executable_file(&want_abs));
}
// When neither the match nor cwd resolves, propagate the IoError instead of returning a
// relative path; absolute PATH entries and explicit slash paths stay unaffected.
{
let _layer_282 = FailResolveAllFs::provide();

match resolve_unix_exec_path("tool", &rel_bin) {
Err(e) => { assert!(matches!(e.kind, IoKind::Denied)); },
Ok(_) => { assert!(false); },
}
assert!(resolve_unix_exec_path("tool", &abs_bin) == Ok(abs_tool.clone()));
assert!(resolve_unix_exec_path("./tool", &rel_bin) == Ok(Str::lit("./tool")));
let st: Stat = rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&abs_tool))?;
let spec: CommandSpec = CommandSpec { label: Str::lit("t"), raw: Str::lit("tool"), argv: vec![Str::lit("tool")], bin_override: None, prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
let rc: IsaRecheck = IsaRecheck { isa_mode: IsaMode::ForbidAvx512, target: binary_target_from_stat(&abs_tool, st), display_path: Str::lit("tool"), resolved_exec: Some(abs_tool.clone()), inspect_path: rel_bin.clone() };
assert!(matches!(verify_checked_target(&spec, &None, &rc), Err(SuiteError::IsaScanFailed(..))));
Ok(())
}
}
});
}

pub struct ScopedSigpipeProbeStdio;
impl ScopedSigpipeProbeStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for ScopedSigpipeProbeStdio {
fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
Ok(0)
}
fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
let held: WatchedSpawn = rt::WatchedSpawn::hold();
let pipe_bit: u64 = 1u64 << (rt::sys::SIGPIPE - 1) as u64;
let owned: bool = (held.sigdef & pipe_bit) != 0;
rt::WatchedSpawn::release(held);
let code: i32 = if owned {
libc::EPIPE
} else {
libc::EIO
};
Err(rt::sys::io_of(code, "<stdout>"))
}
fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn eprintln(&self, _s: &str) {
}
fn is_tty(&self, _fd: i32) -> bool {
false
}
}

pub(crate) fn raw_args_from_words(words: &[Str]) -> Vec<Bytes> {
let mut out: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
let mut b: Bytes = Bytes::new();
rt::push_bytes(&mut b, w.as_bytes());
out.push(b);
}
out
}

/// Returns `true` when `linux_probe_peak_rss` returned `.Denied` (e.g. restricted `ptrace`) so the
/// caller can invoke `std.r#test.skip` after all `defer` blocks unwind.
pub(crate) fn assert_linux_probe_signal(dir: &str, tag: &str, sig_name: &str, expect_survive: bool, envp: &Vec<Str>) -> Result<bool, rt::OneOf2<IoError, Malformed>> {
let started: Str = rt::path::join(dir, &rt::text(&[&tag, &".started"]));
let survived: Str = rt::path::join(dir, &rt::text(&[&tag, &".survived"]));
let script: Str = rt::text(&[&"printf 1 > \"$1\"; kill -", &sig_name, &" $$; printf 1 > \"$2\""]);
let probe: RssProbeResult = linux_probe_peak_rss("/bin/sh", &vec![Str::lit("/bin/sh"), Str::lit("-c"), script, Str::lit("sh"), started.clone(), survived.clone()], envp, "/dev/null", &None);
match probe {
RssProbeResult::Measured(..) => {
assert_eq!(&*rt::sys::fs::read_text(&started)?, "1");
if expect_survive {
assert_eq!(&*rt::sys::fs::read_text(&survived)?, "1");
} else {
assert!(matches!(rt::sys::fs::read(&survived), Err(IoError { kind: IoKind::NotFound, .. })));
}
Ok(false)
},
RssProbeResult::Denied => Ok(true),
RssProbeResult::Unavailable => {
assert!(false, "{}", rt::text(&[&"linux_probe_peak_rss unexpectedly returned Unavailable for ", &tag]));
Ok(false)
},
}
}

#[derive(Debug)]
pub(crate) struct SavedSigState {
pub(crate) pipe: u64,
pub(crate) usr1: u64,
pub(crate) usr2: u64,
pub(crate) mask: SigSet,
}

/// Resets `SIGPIPE`/`SIGUSR1`/`SIGUSR2` to `SIG_DFL`, unblocks `SIGPIPE`/`SIGUSR1`, and blocks
/// `SIGUSR2`, returning the prior dispositions and mask for [[restore_sig_probe_state]].
pub(crate) fn enter_sig_probe_state() -> SavedSigState {
let usr1: i32 = rt::Signal::number(Signal::Usr1);
let usr2: i32 = rt::Signal::number(Signal::Usr2);
let pipe: u64 = rt::host::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_DFL);
let prev_usr1: u64 = rt::host::sys::proc_sys::signal(usr1, rt::os::SIG_DFL);
let prev_usr2: u64 = rt::host::sys::proc_sys::signal(usr2, rt::os::SIG_DFL);
let mut unblock_set: SigSet = SigSet { words: [0u64; 16] };
unblock_set.words[0] = (1u64 << (rt::sys::SIGPIPE - 1) as u64) | (1u64 << (usr1 - 1) as u64);
let mut mask: SigSet = SigSet { words: [0u64; 16] };
assert_eq!(rt::host::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut unblock_set, &mut mask), 0);
let mut block_usr2: SigSet = SigSet { words: [0u64; 16] };
block_usr2.words[0] = 1u64 << (usr2 - 1) as u64;
let mut ignored_mask: SigSet = SigSet { words: [0u64; 16] };
assert_eq!(rt::host::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut block_usr2, &mut ignored_mask), 0);
SavedSigState { pipe, usr1: prev_usr1, usr2: prev_usr2, mask }
}

pub(crate) fn restore_sig_probe_state(saved: &SavedSigState) {
let usr1: i32 = rt::Signal::number(Signal::Usr1);
let usr2: i32 = rt::Signal::number(Signal::Usr2);
let mut restore_mask: SigSet = saved.mask;
let mut dummy: SigSet = SigSet { words: [0u64; 16] };
let _ = rt::host::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut restore_mask, &mut dummy);
let _ = rt::host::sys::proc_sys::signal(usr2, saved.usr2);
let _ = rt::host::sys::proc_sys::signal(usr1, saved.usr1);
let _ = rt::host::sys::proc_sys::signal(rt::sys::SIGPIPE, saved.pipe);
}

#[test]
fn unix_spawns_and_scoped_entry_restore_owned_sigpipe_and_watcher_signals_while_preserving_inherited_sig_ign() {
rt::testing::check(|| {
let usr1: i32 = rt::Signal::number(Signal::Usr1);
let saved: SavedSigState = enter_sig_probe_state();
let end_286__ = 'defer_286: {
let kill_pipe_args: Vec<Bytes> = raw_args_from_words(&[Str::lit("-w"), Str::lit("0"), Str::lit("-r"), Str::lit("1"), Str::lit("-q"), Str::lit("--no-verify"), Str::lit("--shell"), Str::lit("/bin/sh"), Str::lit("kill -PIPE $$; exit 0")]);
let help_args: Vec<Bytes> = raw_args_from_words(&[Str::lit("--help")]);
// Entry seam holds an owning SigpipeGuard during stdout writes (returning 0 on EPIPE, 2 on EIO
// if missing or permanent) and restores SIG_DFL afterward.
{
let _layer_287 = rt::sys::SystemFs::provide();
let _layer_288 = rt::sys::SystemEnv::provide();
let _layer_289 = ScopedSigpipeProbeStdio::provide();
let _layer_290 = rt::sys::SystemProcess::provide();
let _layer_291 = rt::sys::clock::Live::provide();

assert_eq!(exec_raw_scoped(&help_args), 0);
}
let after_help: u64 = rt::host::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_DFL);
assert_eq!(after_help, rt::os::SIG_DFL);
{
let _layer_295 = rt::sys::SystemFs::provide();
let _layer_296 = rt::sys::SystemEnv::provide();
let _layer_297 = rt::sys::stdio::Null::provide();
let _layer_298 = rt::sys::SystemProcess::provide();
let _layer_299 = rt::sys::signals::Live::provide();
let _layer_300 = rt::sys::clock::Live::provide();

// Benchmarked child dies of SIGPIPE (exit 1 from bbench) instead of inheriting SIG_IGN.
assert_eq!(exec_raw_scoped(&kill_pipe_args), 1);
let after_run: u64 = rt::host::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_DFL);
assert_eq!(after_run, rt::os::SIG_DFL);
let envp: Vec<Str> = rt::sys::inherited_env();
{
let guard: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() { Ok(v) => v, Err(e) => break 'defer_286 Err(e.into()) };
let end_292__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_292: {
rt::Flow::Value({
assert!(guard.owned());
let watcher: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Usr1]) { Ok(v) => v, Err(e) => break 'defer_292 rt::Flow::Return(Err(e.into())) };
let end_293__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_293: {
rt::Flow::Value({
let modes: [StdoutMode; 3] = [StdoutMode::DevNull, StdoutMode::Pipe, StdoutMode::Capture { order: VerifyOrder::Raw, hash: ParityHash::Blake3 }];
for &mode in modes.iter() {
let Ok(out) = unix_run_child_no_hw("/bin/sh", &vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("kill -PIPE $$; exit 0")], &envp, "/dev/null", mode, &None, false) else {
assert!(false, "{}", "expected /bin/sh SIGPIPE spawn to succeed");
break 'defer_293 rt::Flow::Return(Ok(()));
};
assert_eq!(out.usage.exit_code, -rt::sys::SIGPIPE);
}
// Watcher-held SIGUSR1 is restored/unblocked, while caller-blocked SIGUSR2 stays blocked.
let Ok(usr1_out) = unix_run_child_no_hw("/bin/sh", &vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("kill -USR1 $$; exit 0")], &envp, "/dev/null", StdoutMode::DevNull, &None, false) else {
assert!(false, "{}", "expected /bin/sh SIGUSR1 spawn to succeed");
break 'defer_293 rt::Flow::Return(Ok(()));
};
assert_eq!(usr1_out.usage.exit_code, -usr1);
let Ok(usr2_out) = unix_run_child_no_hw("/bin/sh", &vec![Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("kill -USR2 $$; exit 0")], &envp, "/dev/null", StdoutMode::DevNull, &None, false) else {
assert!(false, "{}", "expected /bin/sh SIGUSR2 spawn to succeed");
break 'defer_293 rt::Flow::Return(Ok(()));
};
assert_eq!(usr2_out.usage.exit_code, 0);
// Failed Pipe spawn still tears down initialized SpawnAttrs and SpawnActions cleanly.
let missing = unix_run_child_no_hw("/nonexistent_bbench_sig_xyz", &vec![Str::lit("/nonexistent_bbench_sig_xyz")], &envp, "/dev/null", StdoutMode::Pipe, &None, false);
assert!(matches!(missing, Err(UnixRunError::Spawn(..))));
})
};
rt::sys::signals::close(watcher).unwrap_or_else(|_| ());
match end_293__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_292 rt::Flow::Return(v),
}
})
};
guard.restore();
match end_292__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_286 v,
}
}
// An already-ignored SIGPIPE (e.g. `trap '' PIPE`) stays ignored in children and parent.
let _ = rt::host::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_IGN);
assert_eq!(exec_raw_scoped(&kill_pipe_args), 0);
let after_ign: u64 = rt::host::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_IGN);
assert_eq!(after_ign, rt::os::SIG_IGN);
Ok(())
}
};
restore_sig_probe_state(&saved);
end_286__
});
}

#[test]
fn linux_ptrace_rss_probe_restores_owned_sigpipe_and_watcher_signals_while_preserving_inherited_sig_ign() {
rt::testing::check(|| {
if !cfg!(target_os = "linux") {
return Ok(());
}
// Return `denied` out of the block so signal dispositions, mask, guards, watcher, and `TempDir`
// all unwind before `std.r#test.skip` (which does not run `defer`).
let denied: bool = {
let saved: SavedSigState = enter_sig_probe_state();
let end_301__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_301: {
rt::Flow::Value({
{
let _layer_305 = rt::sys::SystemFs::provide();
let _layer_306 = rt::sys::SystemEnv::provide();
let _layer_307 = rt::sys::SystemProcess::provide();
let _layer_308 = rt::sys::signals::Live::provide();

let envp: Vec<Str> = rt::sys::inherited_env();
let td: TempDir = match rt::TempDir::with_prefix("bbench_sigpipe_rss") { Ok(v) => v, Err(e) => break 'defer_301 rt::Flow::Return(Err(e.into())) };
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let dir: Str = rt::TempDir::path(td);
let mut any_denied: bool = false;
{
let guard: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() { Ok(v) => v, Err(e) => break 'defer_301 rt::Flow::Return(Err(e.into())) };
let end_302__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_302: {
rt::Flow::Value({
assert!(guard.owned());
let watcher: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Usr1]) { Ok(v) => v, Err(e) => break 'defer_302 rt::Flow::Return(Err(e.into())) };
let end_303__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_303: {
rt::Flow::Value({
if match assert_linux_probe_signal(&dir, "pipe", "PIPE", false, &envp) { Ok(v) => v, Err(e) => break 'defer_303 rt::Flow::Return(Err(e.into())) } {
any_denied = true;
}
if match assert_linux_probe_signal(&dir, "usr1", "USR1", false, &envp) { Ok(v) => v, Err(e) => break 'defer_303 rt::Flow::Return(Err(e.into())) } {
any_denied = true;
}
if match assert_linux_probe_signal(&dir, "usr2", "USR2", true, &envp) { Ok(v) => v, Err(e) => break 'defer_303 rt::Flow::Return(Err(e.into())) } {
any_denied = true;
}
})
};
rt::sys::signals::close(watcher).unwrap_or_else(|_| ());
match end_303__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_302 rt::Flow::Return(v),
}
})
};
guard.restore();
match end_302__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_301 rt::Flow::Return(v),
}
}
let _ = rt::host::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_IGN);
let ign_guard: SigpipeGuard = match rt::sys::ignore_sigpipe_scoped() { Ok(v) => v, Err(e) => break 'defer_301 rt::Flow::Return(Err(e.into())) };
let end_304__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_304: {
rt::Flow::Value({
assert!(!ign_guard.owned());
if match assert_linux_probe_signal(&dir, "pipe_ign", "PIPE", true, &envp) { Ok(v) => v, Err(e) => break 'defer_304 rt::Flow::Return(Err(e.into())) } {
any_denied = true;
}
any_denied
})
};
ign_guard.restore();
match end_304__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => break 'defer_301 rt::Flow::Return(v),
}
}
})
};
restore_sig_probe_state(&saved);
match end_301__ {
rt::Flow::Value(v) => v,
rt::Flow::Return(v) => return v,
}
};
if denied {
eprintln!("skipped: linux_probe_peak_rss returned Denied (ptrace unavailable or restricted)");
};
Ok(())
});
}

#[test]
fn regression_gate_passes_at_exact_threshold_and_fails_strictly_above_it() {
rt::testing::check(|| {
let next_105: f64 = f64::from_bits(105.0f64.to_bits() + 1);
let next_007: f64 = f64::from_bits(0.007f64.to_bits() + 1);
let next_014: f64 = f64::from_bits(0.014f64.to_bits() + 1);
// Exact decimal boundaries and below-threshold cases (must not fail).
// Just below threshold (1e26 - 100%).
// Strictly above threshold (must fail).
let cases: [(f64, f64, f64, bool); 34] = [(100.0, 105.0, 5.0, false), (20.0, 21.0, 5.0, false), (1.0, 1.05, 5.0, false), (0.1, 0.105, 5.0, false), (0.001, 0.00105, 5.0, false), (0.18, 0.189, 5.0, false), (0.09, 0.0945, 5.0, false), (180.0 / 1.0e9, 189.0 / 1.0e9, 5.0, false), (0.018, 0.027, 50.0, false), (0.063, 0.0945, 50.0, false), (1.0e-6, 1.5e-6, 50.0, false), (7.0e-4, 1.4e-3, 100.0, false), (0.0039, 0.0078, 100.0, false), (0.013, 0.0156, 20.0, false), (0.022, 0.0264, 20.0, false), (0.01, 0.01025, 2.5, false), (0.01, 0.01001, 0.1, false), (1.0, 1.1, 10.0, false), (0.21, 0.231, 10.0, false), (1.0e-6, 1.1e-6, 10.0, false), (0.043, 0.04386, 2.0, false), (0.007, 0.007, 0.0, false), (1.0e-12, 1.0e12, 1.0e26, false), (100.0, 105.0, 1.0e300, false), (100.0, 105.0001, 5.0, true), (100.0, next_105, 5.0, true), (0.007, next_007, 0.0, true), (0.007, next_014, 100.0, true), (8.999999999999999e-7, 1.8e-6, 100.0, true), (0.0012999999999999997, 0.001365, 5.0, true), (0.9999999999999999, 1.0, 1.0e-14, true), (8.0e15 / 1.0e9, 8_000_000_000_000_001.0 / 1.0e9, 1.0e-14, true), (100.0, 105.0, 1.0e-300, true), (1.0e-12, 1.0e12, 1.0e-300, true)];
for &(base, cur, pct, want_fail) in cases.iter() {
let base_rows: Vec<BaselineRow> = vec![cmp_baseline_row("tool", base, &vec![base, base])];
let cur_s: Vec<f64> = vec![cur, cur];
let row = compare_row(0, "tool", false, cur, &cur_s, &base_rows, Some(0));
if cur > base {
assert!(row.regression);
}
if base == 100.0 && cur == 105.0 {
assert!(row.delta_pct == 5.0);
}
if base == 7.0e-4 && cur == 1.4e-3 {
assert!(row.delta_pct == 100.0);
}
let gate = finalize_comparison(vec![row], Str::lit("base.json"), Some(pct));
assert!(gate.failed == want_fail);
}
let wide = ComparisonRow { delta_pct: 1.0e102, regression: true, ..unscored_comparison_row(0, "tool", ComparisonStatus::Compared, 1.0, 1.0e100, "slower") };
assert!(finalize_comparison(vec![wide], Str::lit("base.json"), Some(5.0)).failed);
let huge = ComparisonRow { delta_pct: 20.0, regression: true, ..unscored_comparison_row(0, "tool", ComparisonStatus::Compared, 1.0e308, 1.2e308, "slower") };
assert!(finalize_comparison(vec![huge.clone()], Str::lit("base.json"), Some(5.0)).failed);
assert!(!finalize_comparison(vec![huge.clone()], Str::lit("base.json"), Some(20.0)).failed);
assert!(!finalize_comparison(vec![huge.clone()], Str::lit("base.json"), Some(f64::INFINITY)).failed);
assert!(!finalize_comparison(vec![huge], Str::lit("base.json"), Some(f64::NAN)).failed);
Ok(())
});
}
