//! `apps/bbench/suite/report_ingest.blood`.
use crate::*;

/// Computes `(mib_per_sec, mb_per_sec)` when `bytes > 0` and `median_s > 0.0`.
pub fn compute_throughput(input_bytes: Option<u64>, median_s: f64) -> (Option<f64>, Option<f64>) {
let Some(nb) = input_bytes else {
return (None, None);
};
if nb == 0 || !median_s.is_finite() || median_s <= 0.0 {
return (None, None);
}
let nf: f64 = nb as f64;
let mib: f64 = nf / 1_048_576.0 / median_s;
let mb: f64 = nf / 1_000_000.0 / median_s;
(if mib.is_finite() {
Some(mib)
} else {
None
}, if mb.is_finite() {
Some(mb)
} else {
None
})
}

/// Computes `(ratio, size_delta_pct)` from optional raw bytes, command coded bytes, and baseline coded bytes.
pub fn compute_coded_metrics(input_bytes: Option<u64>, coded: Option<u64>, base_coded: Option<u64>, index: u64) -> (Option<f64>, Option<f64>) {
let Some(cb) = coded else {
return (None, None);
};
let ratio: Option<f64> = match input_bytes {
Some(nb) if nb > 0 => Some(cb as f64 / nb as f64),
_ => None,
};
let delta: Option<f64> = if index > 0 {
match base_coded {
Some(bc) if bc > 0 => Some((cb as f64 - bc as f64) / bc as f64 * 100.0),
_ => None,
}
} else {
None
};
(ratio, delta)
}

/// Per-arm execution or ingestion capture passed into [[build_suite_report]].
#[derive(Debug)]
pub(crate) struct ArmCapture {
pub(crate) name: Str,
pub(crate) raw_cmd: Str,
pub(crate) parity: ParityRecord,
pub(crate) disqualified: bool,
pub(crate) binary: Option<BinaryMeta>,
pub(crate) samples: Vec<Sample>,
pub(crate) rss_floor: Option<u64>,
pub(crate) rss_probe_count: Option<u64>,
pub(crate) rss_method: Option<Str>,
pub(crate) input_bytes: Option<u64>,
pub(crate) coded_bytes: Option<u64>,
}

/// Shared assembly metadata passed from both live execution and `--ingest-jsonl` into [[build_suite_report]].
#[derive(Debug)]
pub struct SuiteReportMeta {
pub host: HostInfo,
pub warmup: u64,
pub completed_runs: u64,
pub order_text: Str,
pub seed: Option<u64>,
pub shell_text: Str,
pub verify: VerifySwitch,
pub verify_sort: VerifyOrder,
pub verify_hash: ParityHash,
pub ignore_failure: bool,
pub locked: bool,
pub origin: RunOrigin,
pub hw_mux_min_pct: Option<f64>,
pub suite_notes: Vec<Str>,
pub(crate) arms: Vec<ArmCapture>,
pub baseline_path: Option<Str>,
pub baseline_rows: Vec<BaselineRow>,
}

/// Classifies a run as `"publishable"` iff `max_load <= 0.5`, `locked`, `runs >= 10`, and `pin` is set.
pub fn evaluate_publication_tier(max_load: Option<f64>, locked: bool, runs: u64, pin: Option<u64>) -> (Str, Vec<Str>) {
let mut reasons: Vec<Str> = Vec::new();
match max_load {
None => reasons.push(Str::lit("missing --max-load (requires <= 0.5)")),
Some(ml) => if !ml.is_finite() || ml > 0.5 {
reasons.push(rt::text(&[&"--max-load ", &fmt_load_threshold(ml), &" exceeds 0.5"]));
},
}
if !locked {
reasons.push(Str::lit("missing --lock"));
}
if runs < 10 {
reasons.push(rt::text(&[&"runs (", &runs, &") < 10"]));
}
if matches!(pin, None) {
reasons.push(Str::lit("missing --pin"));
}
if reasons.is_empty() {
(Str::lit("publishable"), reasons)
} else {
(Str::lit("exploratory"), reasons)
}
}

pub(crate) fn aggregate_hw_mux_status(arms: &[ArmCapture]) -> HwMuxStatus {
let mut saw_resident: bool = false;
for arm in arms.iter() {
for s in arm.samples.iter() {
match s.hw_mux_status {
HwMuxStatus::Scaled => return HwMuxStatus::Scaled,
HwMuxStatus::Resident => { saw_resident = true; },
HwMuxStatus::Unavailable => {},
}
}
}
if saw_resident {
HwMuxStatus::Resident
} else {
HwMuxStatus::Unavailable
}
}

pub(crate) fn count_nonzero_rss(samples: &[Sample]) -> u64 {
let mut nz: u64 = 0;
for s in samples.iter() {
if s.peak_rss_bytes > 0 {
nz += 1;
}
}
nz
}

pub fn check_live_hw_sample(label: &str, round: u64, seq: u64, hw_active: bool, samp: &Sample, mux_mode: HwMuxMode, min_pct: &mut Option<f64>) -> Result<(), SuiteError> {
if !hw_active {
return Ok(());
}
let src: Str = rt::text(&[&"live sample '", &label, &"' (round ", &round, &", seq ", &seq, &")"]);
match update_hw_mux(&src, true, samp.hw_time_enabled, samp.hw_time_running, mux_mode, min_pct) {
Ok(()) => Ok(()),
Err(message) => Err(SuiteError::HwMuxFailed(message)),
}
}

pub(crate) fn build_suite_report(opts: &BenchOptions, meta: &SuiteReportMeta) -> (SuiteReport, u8) {
let num_cmds: u64 = meta.arms.len() as u64;
let do_verify: bool = matches!(meta.verify, VerifySwitch::On);
let parity_ok: bool = 'find_4: { for arm in meta.arms.iter() {
if arm.disqualified {
break 'find_4 false;
}
}
true
 };
let base_disq: bool = num_cmds > 0 && meta.arms[0].disqualified;
let mut base_hw_inst: Option<u64> = None;
let base_coded: Option<u64> = if num_cmds > 0 {
meta.arms[0].coded_bytes
} else {
None
};
let mut results: Vec<CommandReport> = Vec::with_capacity(num_cmds as usize);
let mut cmp_rows: Vec<ComparisonRow> = Vec::with_capacity(num_cmds as usize);
let base_matches: Vec<Option<u64>> = if meta.baseline_path.is_some() {
match_baseline_rows(&meta.arms, &meta.baseline_rows)
} else {
Vec::new()
};
for i in 0..num_cmds {
let arm = &meta.arms[i as usize];
let (tstats, rstats, mut warnings) = summarize_samples(&arm.samples, meta.warmup, meta.origin);
if arm.disqualified {
warnings.push(rt::text(&[&"DISQUALIFIED from speedup ratios: ", &arm.parity.reason]));
}
let hw_stats: Option<HwStats> = match summarize_hw(&arm.samples) {
None => None,
Some(hs) => {
if i == 0 && !base_disq {
base_hw_inst = hs.instructions_median;
}
let ratio: Option<f64> = if base_disq || arm.disqualified || i == 0 {
None
} else {
compute_instructions_ratio(base_hw_inst, hs.instructions_median)
};
Some(HwStats { instructions_ratio: ratio, ..hs })
},
};
let speedup: Option<PerfVerdict> = if base_disq || arm.disqualified || i == 0 {
None
} else {
Some(compute_speedup(&meta.arms[0].samples, &arm.samples))
};
let welch: Option<WelchTest> = if base_disq || arm.disqualified || i == 0 {
None
} else {
let base_ns: Vec<f64> = current_ns(&meta.arms[0].samples);
let cand_ns: Vec<f64> = current_ns(&arm.samples);
Some(welch_test(&base_ns, &cand_ns))
};
let samples_s: Vec<f64> = samples_seconds(&arm.samples);
let rb: Option<u64> = arm.input_bytes;
let rc: Option<u64> = arm.coded_bytes;
let (mib_s, mb_s) = compute_throughput(rb, tstats.median_s);
let (size_ratio, size_delta) = compute_coded_metrics(rb, rc, base_coded, i);
if meta.baseline_path.is_some() {
let cmp = compare_row(i, &arm.name, arm.disqualified, tstats.median_s, &samples_s, &meta.baseline_rows, base_matches[i as usize]);
cmp_rows.push(cmp);
}
results.push(CommandReport { index: i, name: arm.name.clone(), command: arm.raw_cmd.clone(), is_baseline: i == 0, disqualified: arm.disqualified, parity: arm.parity.clone(), binary: arm.binary.clone(), stats: tstats, resources: ResourceStats { peak_rss_floor_bytes: if rstats.peak_rss_median_bytes == 0 && arm.rss_floor.is_some() {
arm.rss_floor
} else {
rstats.peak_rss_floor_bytes
}, rss_probe_samples: arm.rss_probe_count.unwrap_or(rstats.rss_probe_samples), rss_method: match &arm.rss_method {
Some(m) => rt::owned(&m),
None => rstats.rss_method.clone(),
}, ..rstats }, hw: hw_stats, speedup, welch, warnings, samples: rt::clone_vec(&arm.samples), bytes: rb, mib_per_sec: mib_s, mb_per_sec: mb_s, coded_bytes: rc, ratio: size_ratio, size_delta_pct: size_delta, samples_s });
}
let comparison: Option<ComparisonReport> = match meta.baseline_path.clone() {
None => None,
Some(path) => Some(finalize_comparison(cmp_rows, path, opts.fail_on_regression)),
};
let tier_wire: Option<Str> = match opts.tier {
Some(t) => Some(bench_tier_name(t)),
None => None,
};
let strict_mux_opt: Option<bool> = match opts.hw_mux {
HwMuxMode::Strict => Some(true),
HwMuxMode::Relaxed => None,
};
let ingested_opt: Option<bool> = match meta.origin {
RunOrigin::Ingested => Some(true),
RunOrigin::Live => None,
};
let cfg_max_load: Option<f64> = match meta.origin {
RunOrigin::Live => opts.max_load,
RunOrigin::Ingested => None,
};
let (pub_tier, tier_reasons) = evaluate_publication_tier(cfg_max_load, meta.locked, meta.completed_runs, opts.pin_cpu);
let mux_status: HwMuxStatus = aggregate_hw_mux_status(&meta.arms);
let isa_deps_opt: Option<bool> = match opts.isa_mode {
IsaMode::Off => None,
IsaMode::Check | IsaMode::ForbidAvx512 => Some(opts.isa_deps),
};
let report: SuiteReport = SuiteReport { schema: Str::from(SCHEMA_V1), version: Str::from(VERSION), host: meta.host.clone(), config: ConfigSummary { warmup: meta.warmup, runs: meta.completed_runs, order: meta.order_text.clone(), seed: meta.seed, shell: meta.shell_text.clone(), verify: do_verify, verify_sort: matches!(meta.verify_sort, VerifyOrder::SortedLines), ignore_failure: meta.ignore_failure, cwd: opts.cwd.clone(), stdin_file: opts.stdin_file.clone(), hw: opts.hw, max_load: cfg_max_load, locked: meta.locked, pinned_cpu: opts.pin_cpu, parity_hash: if do_verify {
Some(parity_hash_name(meta.verify_hash))
} else {
None
}, isa_mode: isa_mode_wire(opts.isa_mode), isa_deps: isa_deps_opt, tier: tier_wire, cpu_target: opts.cpu_target.clone(), bytes: opts.input_bytes, strict_hw_mux: strict_mux_opt, ingested_jsonl: ingested_opt }, parity_checked: do_verify, parity_ok, results, comparison, caveats: rt::clone_vec(&opts.caveats), hw_mux_min_pct: meta.hw_mux_min_pct, hw_mux_status: mux_status, publication_tier: pub_tier, tier_reasons, notes: rt::clone_vec(&meta.suite_notes) };
let failed_gate: bool = match &report.comparison {
Some(c) => c.failed,
None => false,
};
let exit_code: u8 = if parity_ok && !failed_gate {
0
} else {
1
};
(report, exit_code)
}

pub fn evaluate_ingest_parity(groups: &[IngestGroup], verify: VerifySwitch, verify_order: VerifyOrder, verify_hash: ParityHash, ignore_failure: bool) -> Result<(Vec<ParityRecord>, Vec<bool>), SuiteError> {
let n: u64 = groups.len() as u64;
let is_sorted: bool = matches!(verify_order, VerifyOrder::SortedLines);
let mut parities: Vec<ParityRecord> = Vec::with_capacity(n as usize);
let mut disqualified: Vec<bool> = vec![false; n as usize];
if matches!(verify, VerifySwitch::Off) {
for _ in 0..n {
parities.push(ParityRecord { checked: false, status: Str::lit("SKIPPED"), matches_baseline: true, exit_code: 0, stdout_bytes: 0, stdout_blake3: Str::new(), sorted: is_sorted, reason: Str::new(), parity_hash: None, digest: None });
}
return Ok((parities, disqualified));
}
if n == 0 {
return Ok((parities, disqualified));
}
let base = &groups[0];
let base_self_bad: bool = !base.internal_error.is_empty();
let base_has_dig: bool = base.has_digest && (match &base.first_digest {
Some(d) => !d.is_empty(),
None => false,
});
if base_self_bad {
disqualified[0] = true;
parities.push(ParityRecord { checked: base_has_dig, status: Str::lit("DIFFER"), matches_baseline: false, exit_code: base.first_exit, stdout_bytes: base.first_stdout_bytes.unwrap_or(0), stdout_blake3: match &base.first_digest {
Some(d) => parity_blake3_field(verify_hash, d),
None => Str::new(),
}, sorted: is_sorted, reason: base.internal_error.clone(), parity_hash: if base_has_dig {
Some(parity_hash_name(verify_hash))
} else {
None
}, digest: base.first_digest.clone() });
} else if base.first_exit != 0 && !ignore_failure {
return Err(SuiteError::CommandFailed(rt::text(&[&"baseline command '", &base.name, &"' failed with exit ", &fmt_exit_code(base.first_exit), &" (pass -i/--ignore-failure if non-zero exit is expected)"])));
} else if !base_has_dig {
disqualified[0] = true;
parities.push(ParityRecord { checked: false, status: Str::lit("UNVERIFIED"), matches_baseline: false, exit_code: base.first_exit, stdout_bytes: base.first_stdout_bytes.unwrap_or(0), stdout_blake3: Str::new(), sorted: is_sorted, reason: Str::lit("missing digest (pass --no-verify to skip parity)"), parity_hash: None, digest: None });
} else {
parities.push(ParityRecord { checked: true, status: if n >= 2 {
Str::lit("BASELINE")
} else {
Str::lit("PASS")
}, matches_baseline: true, exit_code: base.first_exit, stdout_bytes: base.first_stdout_bytes.unwrap_or(0), stdout_blake3: match &base.first_digest {
Some(d) => parity_blake3_field(verify_hash, d),
None => Str::new(),
}, sorted: is_sorted, reason: Str::new(), parity_hash: Some(parity_hash_name(verify_hash)), digest: base.first_digest.clone() });
}
for i in 1..n {
let g = &groups[i as usize];
let g_has_dig: bool = g.has_digest && (match &g.first_digest {
Some(d) => !d.is_empty(),
None => false,
});
let mut reasons: Vec<Str> = Vec::new();
let self_bad: bool = !g.internal_error.is_empty();
let mut missing_both_dig: bool = false;
if self_bad {
reasons.push(g.internal_error.clone());
}
if base_self_bad {
reasons.push(rt::text(&[&"baseline '", &base.name, &"' was disqualified"]));
} else {
if g.first_exit != base.first_exit {
reasons.push(rt::text(&[&"exit ", &fmt_exit_code(g.first_exit), &" != baseline ", &fmt_exit_code(base.first_exit)]));
}
match (base.first_stdout_bytes, g.first_stdout_bytes) {
(Some(bb), Some(cb)) => if cb != bb {
reasons.push(rt::text(&[&"stdout ", &cb, &" B != baseline ", &bb, &" B"]));
},
(Some(_), None) => reasons.push(Str::lit("missing stdout_bytes while baseline provided one")),
(None, Some(_)) => reasons.push(Str::lit("provided stdout_bytes while baseline omitted one")),
(None, None) => {},
}
match (base.first_digest.clone(), g.first_digest.clone()) {
(Some(bd), Some(cd)) => if cd != bd {
reasons.push(rt::text(&[&"stdout ", &parity_hash_label(verify_hash), &" ", &cd, &" != baseline ", &bd]));
},
(Some(_), None) => reasons.push(Str::lit("missing digest while baseline provided one")),
(None, Some(_)) => reasons.push(Str::lit("provided digest while baseline omitted one")),
(None, None) => {
missing_both_dig = true;
reasons.push(Str::lit("missing digest on both sides (pass --no-verify to skip parity)"));
},
}
}
let ok: bool = reasons.is_empty() && base_has_dig && g_has_dig;
if !ok {
disqualified[i as usize] = true;
}
let status: &str = if ok {
"PASS"
} else if base_self_bad && !self_bad {
"BASELINE_DISQUALIFIED"
} else if missing_both_dig && reasons.len() == 1 && !self_bad {
"UNVERIFIED"
} else {
"DIFFER"
};
parities.push(ParityRecord { checked: base_has_dig && g_has_dig, status: rt::owned(&status), matches_baseline: ok, exit_code: g.first_exit, stdout_bytes: g.first_stdout_bytes.unwrap_or(0), stdout_blake3: match &g.first_digest {
Some(d) => parity_blake3_field(verify_hash, d),
None => Str::new(),
}, sorted: is_sorted, reason: rt::text::join(&reasons, "; "), parity_hash: if g_has_dig {
Some(parity_hash_name(verify_hash))
} else {
None
}, digest: g.first_digest.clone() });
}
Ok((parities, disqualified))
}

pub fn execute_suite_ingest_locked(opts: &BenchOptions, mut bundle: IngestBundle, baseline_path: Option<Str>, baseline_rows: &Vec<BaselineRow>, lease: &mut SuiteLock) -> Result<(SuiteReport, u8), SuiteError> {
let locked: bool = !matches!(lease.lock, None);
let num_cmds: u64 = bundle.groups.len() as u64;
let is_win: bool = false;
let path_env: Str = {
rt::sys::env::var("PATH").unwrap_or_else(|| Str::lit("/usr/local/bin:/usr/bin:/bin"))
};
let base_host: HostInfo = detect_host_info();
let mut suite_notes: Vec<Str> = Vec::new();
if opts.max_load.is_some() {
suite_notes.push(Str::lit("--max-load ignored for offline --ingest-jsonl input (analysis host load is not sampled)"));
}
let ingest_label = opts.ingest_jsonl.as_deref().unwrap_or("<ingest>");
if let Err(message) = validate_ingest_rounds(&bundle.groups, ingest_label) {
return Err(SuiteError::InvalidIngest(message));
}
let mut binaries: Vec<Option<BinaryMeta>> = Vec::with_capacity(num_cmds as usize);
let mut bin_targets: Vec<Option<BinaryTarget>> = Vec::with_capacity(num_cmds as usize);
for i in 0..num_cmds {
if i < opts.ingest_bins.len() as u64 {
let dummy: CommandSpec = CommandSpec { label: bundle.groups[i as usize].name.clone(), raw: Str::new(), argv: Vec::new(), bin_override: Some(opts.ingest_bins[i as usize].clone()), prepare: None, prepare_raw: None, cleanup: None, cleanup_raw: None };
match inspect_command_binary(&dummy, &None, &opts.cwd, &path_env) {
Ok(Some(insp)) => {
binaries.push(Some(insp.meta));
bin_targets.push(Some(insp.target));
},
Ok(None) => {
binaries.push(None);
bin_targets.push(None);
},
Err(message) => return Err(SuiteError::InvalidBinary(message.clone())),
}
} else {
binaries.push(None);
bin_targets.push(None);
}
}
let scan_env: Option<Vec<Str>> = if !opts.env_vars.is_empty() {
let inherited: Vec<Str> = rt::sys::inherited_env();
Some(merge_env(&inherited, &opts.env_vars))
} else {
None
};
match apply_isa_scan(&mut binaries, &bin_targets, opts.isa_mode, opts.isa_deps, &path_env, &opts.cwd, &scan_env) {
Ok(isa_notes) => { for note in isa_notes.iter() {
suite_notes.push(rt::owned(&note));
} },
Err(e) => return Err(e),
}
if let Err(e) = suite_lock_renew_if_due(lease) {
return Err(e);
}
let do_verify: bool = verify_active(opts.verify, num_cmds);
let all_have_digest: bool = 'find_11: { for g in bundle.groups.iter() {
let has_d: bool = match &g.first_digest {
Some(d) => !d.is_empty(),
None => false,
};
if !has_d || !g.has_digest {
break 'find_11 false;
}
}
true
 };
if do_verify && !all_have_digest {
suite_notes.push(Str::lit("--ingest-jsonl: parity not checked because one or more samples lack a digest (pass --no-verify to skip parity)"));
}
let vsw: VerifySwitch = if do_verify {
VerifySwitch::On
} else {
VerifySwitch::Off
};
let (mut parities, disqualified) = match evaluate_ingest_parity(&bundle.groups, vsw, opts.verify_order, opts.verify_hash, opts.ignore_failure) {
Ok(pair) => pair,
Err(e) => return Err(e),
};
// Guard vectors returned by or passed mutably to helpers before indexing or draining.
if parities.len() as u64 != num_cmds || binaries.len() as u64 != num_cmds || disqualified.len() as u64 != num_cmds {
return Err(SuiteError::InvalidIngest(rt::text(&[&"internal invariant: ingest arm metadata length mismatch (expected ", &num_cmds, &": parities=", &(parities.len() as u64), &", binaries=", &(binaries.len() as u64), &", disqualified=", &(disqualified.len() as u64), &")"])));
}
if !opts.ignore_failure {
for i in 0..num_cmds {
if disqualified[i as usize] {
continue;
}
let g = &bundle.groups[i as usize];
for k in 0..g.samples.len() as u64 {
let s = &g.samples[k as usize];
if s.exit_code != 0 {
return Err(SuiteError::CommandFailed(rt::text(&[&"command '", &g.name, &"' failed in round ", &s.round, &" with exit ", &fmt_exit_code(s.exit_code), &" (pass -i/--ignore-failure to ignore)"])));
}
}
}
}
let min_runs_seen: u64 = if num_cmds > 0 {
bundle.groups[0].samples.len() as u64
} else {
0
};
let hw_mux_min_pct: Option<f64> = bundle.hw_mux_min_pct;
let mut arms: Vec<ArmCapture> = Vec::with_capacity(num_cmds as usize);
for step in 0..num_cmds {
let i: u64 = num_cmds - 1 - step;
let (Some(g), Some(parity), Some(binary)) = (bundle.groups.pop(), parities.pop(), binaries.pop()) else {
return Err(SuiteError::InvalidIngest(rt::text(&[&"internal invariant: ingest arm metadata truncated at index ", &i])));
};
let nz: u64 = count_nonzero_rss(&g.samples);
let cb: Option<u64> = if i < opts.coded_bytes.len() as u64 {
Some(opts.coded_bytes[i as usize])
} else {
g.coded_bytes
};
let input_bytes: Option<u64> = match opts.input_bytes {
Some(b) => Some(b),
None => g.input_bytes,
};
let raw_cmd: Str = g.name.clone();
arms.push(ArmCapture { name: g.name, raw_cmd, parity, disqualified: disqualified[i as usize], binary, samples: g.samples, rss_floor: None, rss_probe_count: Some(nz), rss_method: Some(if nz > 0 {
Str::lit("ingested")
} else {
Str::lit("none")
}), input_bytes, coded_bytes: cb });
}
arms.reverse();
// Offline ingestion does not sample the analysis host's load average or host telemetry.
let host: HostInfo = HostInfo { load_1m: None, loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, cpu_governor: None, smt_active: None, thp: None, ..base_host };
let report_vsw: VerifySwitch = if do_verify && all_have_digest {
VerifySwitch::On
} else {
VerifySwitch::Off
};
let meta: SuiteReportMeta = SuiteReportMeta { host, warmup: 0, completed_runs: min_runs_seen, order_text: Str::lit("ingested"), seed: None, shell_text: Str::lit("none"), verify: report_vsw, verify_sort: opts.verify_order, verify_hash: opts.verify_hash, ignore_failure: opts.ignore_failure, locked, origin: RunOrigin::Ingested, hw_mux_min_pct, suite_notes, arms, baseline_path, baseline_rows: rt::clone_vec(baseline_rows) };
Ok(build_suite_report(opts, &meta))
}

/// Linear holder for an optional `std.perf.EpochLock` lease renewed every `stale_after_ns / 4`.
#[derive(Debug)]
pub(crate) struct SuiteLock {
pub lock: Option<EpochLock>,
pub dir: Str,
pub last_renew_ns: u64,
pub renew_every_ns: u64,
}
