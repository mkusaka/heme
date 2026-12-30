//! `apps/bbench/baseline.blood`.
use crate::*;

/// The subset of a saved row's `stats` object the comparison reads. Missing keys answer `0.0`.
#[derive(Clone, Copy, Debug)]
pub struct BaselineStats {
pub median_s: f64,
pub mean_s: f64,
pub stddev_s: f64,
pub iqr_s: f64,
pub p95_s: f64,
pub cv_pct: f64,
pub runs: u64,
}

/// One saved command row.
#[derive(Clone, Debug)]
pub struct BaselineRow {
pub index: u64,
pub name: Str,
pub is_baseline: bool,
pub disqualified: bool,
pub stats: BaselineStats,
pub samples_s: Vec<f64>,
}

/// The saved report's schema and rows; every other top-level key is skipped by the decoder.
#[derive(Debug)]
pub struct BaselineDoc {
pub schema: Str,
pub results: Vec<BaselineRow>,
}

/// Valid bounds for saved baseline durations in seconds: comfortably brackets every positive
/// `Sample.wall_ns: u64` duration/median (`0.5e-9` s to `~1.84e10` s) while preventing reciprocal,
/// percentage, or scaling overflow in `f64`.
pub(crate) const MIN_BASELINE_DURATION_S: f64 = 1.0e-12;

pub(crate) const MAX_BASELINE_DURATION_S: f64 = 1.0e12;

pub(crate) fn valid_baseline_sample_s(s: f64) -> bool {
s.is_finite() && s >= MIN_BASELINE_DURATION_S && s <= MAX_BASELINE_DURATION_S
}

/// Validates that `doc` is a genuine `bbench.v1` baseline report whose rows carry usable positive
/// finite medians and positive finite sample durations.
pub(crate) fn validate_baseline_doc(doc: &BaselineDoc, path: &str) -> Result<(), Str> {
if doc.schema.is_empty() {
return Err(rt::text(&[&"--compare '", &path, &"': missing \"schema\": \"", &SCHEMA_V1, &"\" (not a hbench JSON report)"]));
}
if doc.schema != SCHEMA_V1 {
return Err(rt::text(&[&"--compare '", &path, &"': unsupported baseline schema '", &doc.schema, &"' (expected '", &SCHEMA_V1, &"')"]));
}
if doc.results.is_empty() {
return Err(rt::text(&[&"--compare '", &path, &"': baseline report has no results"]));
}
for i in 0..doc.results.len() as u64 {
let row = &doc.results[i as usize];
if row.name.is_empty() {
return Err(rt::text(&[&"--compare '", &path, &"': baseline results[", &i, &"] is missing a command name"]));
}
if !row.stats.median_s.is_finite() || row.stats.median_s < 0.0 || row.stats.median_s > MAX_BASELINE_DURATION_S || !row.stats.mean_s.is_finite() || row.stats.mean_s < 0.0 || row.stats.mean_s > MAX_BASELINE_DURATION_S {
return Err(rt::text(&[&"--compare '", &path, &"': baseline results[", &i, &"] ('", &row.name, &"') has negative, non-finite, or out-of-range timing stats"]));
}
let med: f64 = row.stats.median_s;
if !valid_baseline_sample_s(med) {
return Err(rt::text(&[&"--compare '", &path, &"': baseline results[", &i, &"] ('", &row.name, &"') has unusable median duration (expected in [1e-12, 1e12] s)"]));
}
if row.samples_s.is_empty() {
return Err(rt::text(&[&"--compare '", &path, &"': baseline results[", &i, &"] ('", &row.name, &"') has no timing samples"]));
}
for &s in (&row.samples_s).iter() {
if !valid_baseline_sample_s(s) {
return Err(rt::text(&[&"--compare '", &path, &"': baseline results[", &i, &"] ('", &row.name, &"') has unusable non-positive, non-finite, or out-of-range duration in samples_s"]));
}
}
}
Ok(())
}

/// Reads, decodes, and validates a `--export-json` baseline, naming the flag and path in every
/// refusal so the failure reads as a command-line problem (exit `2`), not a benchmark verdict.
pub(crate) fn load_baseline(path: &str) -> Result<BaselineDoc, Str> {
let body: Result<Str, Str> = match 'try_3: {
Ok(Ok(match rt::sys::fs::read_text(path) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. })) => Err(rt::text(&[&"--compare '", &path, &"': cannot read baseline report"])), Err(rt::OneOf2::B(Malformed { .. })) => Err(rt::text(&[&"--compare '", &path, &"': baseline is not valid UTF-8"])), };
let text: Str = match body {
Ok(t) => t,
Err(e) => return Err(e),
};
let doc: BaselineDoc = match rt::json::decode::<BaselineDoc>(&text) { Ok(v) => v, Err(Bad { .. }) => return Err(rt::text(&[&"--compare '", &path, &"': baseline is not a hbench JSON report"])), };
match validate_baseline_doc(&doc, path) {
Ok(_) => Ok(doc),
Err(e) => Err(e),
}
}

/// Matches each current arm to at most one baseline row: first in order by label so duplicate
/// labels pair by occurrence instead of collapsing onto the first row, then by position for
/// remaining unmatched arms whose baseline slot is still unused.
pub(crate) fn match_baseline_rows(arms: &[ArmCapture], rows: &[BaselineRow]) -> Vec<Option<u64>> {
let mut matched: Vec<Option<u64>> = vec![None; arms.len()];
let mut used: Vec<bool> = vec![false; rows.len()];
for i in 0..arms.len() as u64 {
for j in 0..rows.len() as u64 {
if !used[j as usize] && rows[j as usize].name == arms[i as usize].name {
matched[i as usize] = Some(j);
used[j as usize] = true;
break;
}
}
}
for i in 0..arms.len() as u64 {
if matches!(matched[i as usize], None) && i < rows.len() as u64 && !used[i as usize] {
matched[i as usize] = Some(i);
used[i as usize] = true;
}
}
matched
}

/// Raw wall nanoseconds of the current row's samples.
pub(crate) fn current_ns(samples: &[Sample]) -> Vec<f64> {
let mut out: Vec<f64> = Vec::with_capacity(samples.len());
for s in samples.iter() {
out.push(s.wall_ns as f64);
}
out
}

pub(crate) fn unscored_comparison_row(index: u64, name: &str, status: ComparisonStatus, baseline_median_s: f64, current_median_s: f64, verdict: &str) -> ComparisonRow {
ComparisonRow { index, name: rt::owned(&name), status, baseline_median_s, current_median_s, ratio: 1.0, ci_lo: 1.0, ci_hi: 1.0, p_value: None, significant: false, delta_pct: 0.0, direction: ComparisonDirection::None, regression: false, verdict: rt::owned(&verdict) }
}

/// One row's comparison against its matched baseline row, or a named reason it was not judged.
pub(crate) fn compare_row(index: u64, name: &str, disqualified: bool, current_median_s: f64, cur_s: &[f64], rows: &[BaselineRow], base_idx: Option<u64>) -> ComparisonRow {
let cur_med = current_median_s;
let base_row: &BaselineRow = match base_idx {
Some(i) if i < rows.len() as u64 => &rows[i as usize],
Some(_) | None => return unscored_comparison_row(index, name, ComparisonStatus::MissingBaseline, 0.0, cur_med, "no baseline row with this name or position"),
};
let base_med: f64 = base_row.stats.median_s;
if disqualified || base_row.disqualified {
let verdict: &str = if disqualified && base_row.disqualified {
"baseline and current parity DIFFER: not scored"
} else if base_row.disqualified {
"baseline parity DIFFER: not scored"
} else {
"parity DIFFER: not scored"
};
return unscored_comparison_row(index, name, ComparisonStatus::Disqualified, base_med, cur_med, verdict);
}
if !valid_baseline_sample_s(cur_med) || !valid_baseline_sample_s(base_med) {
return unscored_comparison_row(index, name, ComparisonStatus::NoSamples, base_med, cur_med, "zero-duration run: no honest ratio");
}
let ratio: f64 = base_med / cur_med;
// Display/report delta; `finalize_comparison` gates with exact shortest-decimal math.
let delta_pct: f64 = (cur_med - base_med) / base_med * 100.0;
let base_s = &base_row.samples_s[..];
let mut samples_valid: bool = true;
for &s in base_s.iter() {
if !valid_baseline_sample_s(s) {
samples_valid = false;
break;
}
}
let base_ready = samples_valid && base_s.len() >= 2;
let cur_ready = cur_s.len() >= 2;
if !base_ready || !cur_ready {
let status: ComparisonStatus = if !base_ready {
ComparisonStatus::NoBaselineSamples
} else {
ComparisonStatus::NoSamples
};
let verdict: &str = if !samples_valid {
"invalid baseline samples: not judged"
} else if !base_ready && !cur_ready {
"fewer than 2 baseline and current samples: not judged"
} else if !base_ready {
"fewer than 2 baseline samples: not judged"
} else {
"fewer than 2 current samples: not judged"
};
return ComparisonRow { index, name: rt::owned(&name), status, baseline_median_s: base_med, current_median_s: cur_med, ratio, ci_lo: ratio, ci_hi: ratio, p_value: None, significant: false, delta_pct, direction: ComparisonDirection::None, regression: false, verdict: rt::owned(&verdict) };
}
let (raw_lo, raw_hi) = median_ratio_ci95(cur_s, base_s);
// The interval always brackets the reported ratio, so no printed row can say
// `1.2x [0.9..1.1]` when there were too few samples to resample.
let lo = if raw_lo < ratio {
raw_lo
} else {
ratio
};
let hi = if raw_hi > ratio {
raw_hi
} else {
ratio
};
let w = welch_test(base_s, cur_s);
let direction = compare_direction(w, delta_pct);
let regression = matches!(direction, ComparisonDirection::Slower);
ComparisonRow { index, name: rt::owned(&name), status: ComparisonStatus::Compared, baseline_median_s: base_med, current_median_s: cur_med, ratio, ci_lo: lo, ci_hi: hi, p_value: Some(w.p_value), significant: w.significant, delta_pct, direction, regression, verdict: verdict_phrase(ratio, delta_pct, w) }
}

pub(crate) fn shortest_rational(x: f64) -> Result<Rational, rt::OneOf2<DivByZero, Malformed>> {
let mut s: Str = Str::new();
rt::text::push_f64_shortest_compact(&mut s, x);
Rational::parse(&s)
}

/// True when `row`'s median slowdown strictly exceeds `pct` percent. Compares
/// `cur * 100 > base * (100 + pct)` exactly over each value's shortest round-trip decimal
/// spelling via `pkg/rational`, avoiding `f64` rounding drift at exact boundaries.
pub(crate) fn exceeds_regression_pct(row: &ComparisonRow, pct: f64) -> bool {
let base: f64 = row.baseline_median_s;
let cur: f64 = row.current_median_s;
if !base.is_finite() || base <= 0.0 || !cur.is_finite() || !pct.is_finite() || pct < 0.0 {
return row.delta_pct > pct;
}
if cur <= base {
return false;
}
if pct == 0.0 {
return true;
}
match 'try_9: {
let b = match shortest_rational(base) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
let c = match shortest_rational(cur) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
let p = match shortest_rational(pct) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(c.mul_i64(100).gt(b.mul(p.add_i64(100))))
} { Ok(v) => v, Err(rt::OneOf2::B(Malformed { .. }) | rt::OneOf2::A(DivByZero {  })) => row.delta_pct > pct, }
}

/// Counts significant regressions and decides the `--fail-on-regression` gate. The threshold is
/// "slower by more than this percent", so an improvement can never fail a gate even at `0`.
pub(crate) fn finalize_comparison(rows: Vec<ComparisonRow>, path: Str, threshold: Option<f64>) -> ComparisonReport {
let mut regressions: u64 = 0;
let mut failed: bool = false;
for i in 0..rows.len() as u64 {
let row = &rows[i as usize];
if row.regression {
regressions += 1;
match threshold {
Some(pct) => if exceeds_regression_pct(row, pct) {
failed = true;
},
None => {},
}
}
}
ComparisonReport { baseline: path, fail_on_regression_pct: threshold, regressions, failed, rows }
}

/// One JSONL record consumed by `--ingest-jsonl <FILE>`.
#[derive(Debug)]
pub struct IngestLine {
pub name: Str,
pub wall_ns: Option<u64>,
pub round: Option<u64>,
pub seq: Option<u64>,
pub predecessor: Option<u64>,
pub exit_code: Option<i32>,
pub stdout_bytes: Option<u64>,
pub digest: Option<Str>,
pub peak_rss_bytes: Option<u64>,
pub instructions: Option<u64>,
pub cycles: Option<u64>,
pub branch_misses: Option<u64>,
pub hw_time_enabled: Option<u64>,
pub hw_time_running: Option<u64>,
pub bytes: Option<u64>,
pub coded_bytes: Option<u64>,
}

/// One grouped command series produced from `--ingest-jsonl`.
#[derive(Clone, Debug)]
pub struct IngestGroup {
pub name: Str,
pub samples: Vec<Sample>,
pub first_exit: i32,
pub first_stdout_bytes: Option<u64>,
pub first_digest: Option<Str>,
/// True iff every ingested sample in this group supplied a non-empty digest.
pub has_digest: bool,
pub internal_error: Str,
pub input_bytes: Option<u64>,
pub coded_bytes: Option<u64>,
}

/// Validated, ordered result of parsing a `--ingest-jsonl` file.
#[derive(Debug)]
pub struct IngestBundle {
pub groups: Vec<IngestGroup>,
pub hw_mux_min_pct: Option<f64>,
}

pub fn find_group_index(groups: &[IngestGroup], name: &str) -> Option<u64> {
for i in 0..groups.len() as u64 {
if groups[i as usize].name == *name {
return Some(i);
}
}
None
}

/// Validates and records PMU residency into `min_pct` for both live `--hw` and ingested samples.
/// - `(.None, .None)`: rejected in `Strict` mode when `has_hw` is true; accepted otherwise.
/// - One-sided: rejected in `Strict` mode; accepted in `Relaxed` mode with `min_pct` unchanged.
/// - `run > en`: rejected in both modes.
/// - `en == 0`: records `0.0%` in `min_pct`; rejected in `Strict` mode, accepted in `Relaxed`.
/// - `en > 0`: updates `min_pct` (replacing any non-finite value) via `std.perf.mux_residency_pct`;
///   `!std.perf.is_full_mux` rejected in `Strict` mode.
pub fn update_hw_mux(source: &str, has_hw: bool, enabled: Option<u64>, running: Option<u64>, mux_mode: HwMuxMode, min_pct: &mut Option<f64>) -> Result<(), Str> {
let strict: bool = matches!(mux_mode, HwMuxMode::Strict);
match (enabled, running) {
(None, None) => {
if strict && has_hw {
Err(rt::text(&[&"--strict-hw-mux: ", &source, &" is missing hw_time_enabled and hw_time_running"]))
} else {
Ok(())
}
},
(Some(_), None) | (None, Some(_)) => {
if strict {
Err(rt::text(&[&"--strict-hw-mux: ", &source, &" must set both hw_time_enabled and hw_time_running"]))
} else {
Ok(())
}
},
(Some(en), Some(run)) => {
if run > en {
return Err(rt::text(&[&source, &": hw_time_running (", &run, &") exceeds hw_time_enabled (", &en, &")"]));
}
if en == 0 {
*min_pct = Some(0.0);
if strict {
return Err(rt::text(&[&"--strict-hw-mux: ", &source, &" has hw_time_enabled=0 (residency 0.0%)"]));
}
return Ok(());
}
let pct: f64 = rt::perf::mux_residency_pct(Some(en), Some(run)).unwrap_or(0.0);
match *min_pct {
None => { *min_pct = Some(pct); },
Some(prev) => if !prev.is_finite() || pct < prev {
*min_pct = Some(pct);
},
}
if strict && !rt::perf::is_full_mux(Some(en), Some(run)) {
return Err(rt::text(&[&"--strict-hw-mux: ", &source, &" was multiplexed (", &run, &" / ", &en, &", residency ", &fmt_f64(pct, 1), &"%)"]));
}
Ok(())
},
}
}

pub fn record_hw_mux(row: &IngestLine, path: &str, line_no: u64, mux_mode: HwMuxMode, min_pct: &mut Option<f64>) -> Result<(), Str> {
let has_hw: bool = row.instructions.is_some() || row.cycles.is_some() || row.branch_misses.is_some();
let src: Str = rt::text(&[&"sample '", &row.name, &"' at '", &path, &"':", &line_no]);
update_hw_mux(&src, has_hw, row.hw_time_enabled, row.hw_time_running, mux_mode, min_pct)
}

pub fn ingest_row_hw(row: &IngestLine) -> Option<HwSample> {
if matches!(row.instructions, None) && matches!(row.cycles, None) && matches!(row.branch_misses, None) {
return None;
}
Some(HwSample { instructions: row.instructions, cycles: row.cycles, branch_misses: row.branch_misses, cache_misses: None, time_enabled: row.hw_time_enabled, time_running: row.hw_time_running })
}

/// Reorders ingested command groups so `requested_names` come first (keeping unlisted groups in
/// their input order) and remaps every sample's `predecessor` via `old_idx -> new_idx`
/// (out-of-range or unmapped indices become `None`).
pub fn reorder_ingest_groups(raw: &Vec<IngestGroup>, requested_names: &[Str]) -> Result<Vec<IngestGroup>, Str> {
let n: u64 = raw.len() as u64;
let mut used: Vec<bool> = vec![false; n as usize];
let mut old_to_new: Vec<Option<u64>> = vec![None; n as usize];
let mut out: Vec<IngestGroup> = Vec::with_capacity(n as usize);
for nm in requested_names.iter() {
let Some(idx) = find_group_index(raw, nm) else {
return Err(rt::text(&[&"--ingest-jsonl: --name '", &nm, &"' does not match any command in the JSONL file"]));
};
if used[idx as usize] {
return Err(rt::text(&[&"--ingest-jsonl: duplicate --name '", &nm, &"'"]));
}
used[idx as usize] = true;
old_to_new[idx as usize] = Some(out.len() as u64);
out.push(raw[idx as usize].clone());
}
for i in 0..n {
if !used[i as usize] {
old_to_new[i as usize] = Some(out.len() as u64);
out.push(raw[i as usize].clone());
}
}
for gi in 0..out.len() as u64 {
for si in 0..out[gi as usize].samples.len() as u64 {
if let Some(old_p) = out[gi as usize].samples[si as usize].predecessor {
out[gi as usize].samples[si as usize].predecessor = if old_p < old_to_new.len() as u64 {
old_to_new[old_p as usize]
} else {
None
};
}
}
}
Ok(out)
}

/// Exclusive upper bound on ingested `wall_ns` (`2^62` ns, ~146 years), rejecting absurd values.
pub const MAX_INGEST_WALL_NS: u64 = 4_611_686_018_427_387_904;

/// Parses and validates JSONL sample text (one JSON object per non-blank line).
pub fn parse_ingest_jsonl(text: &str, path: &str, mux_mode: HwMuxMode, requested_names: &[Str]) -> Result<IngestBundle, Str> {
let mut groups: Vec<IngestGroup> = Vec::new();
let mut min_pct: Option<f64> = None;
let mut suite_input_bytes: Option<u64> = None;
let mut line_no: u64 = 0;
let mut global_seq: u64 = 0;
let mut saw_explicit_round: bool = false;
let mut saw_omitted_round: bool = false;
for raw_line in rt::text::split(text, "\n").iter() {
line_no += 1;
let trimmed = raw_line.trim_ascii();
if trimmed.is_empty() {
continue;
}
let row: IngestLine = match rt::json::decode::<IngestLine>(trimmed) { Ok(v) => v, Err(Bad { .. }) => return Err(rt::text(&[&"--ingest-jsonl '", &path, &"':", &line_no, &": malformed JSON"])), };
if row.name.is_empty() {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"':", &line_no, &": missing or empty 'name'"]));
}
let Some(wall_ns) = row.wall_ns else {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"':", &line_no, &": missing 'wall_ns'"]));
};
if wall_ns >= MAX_INGEST_WALL_NS {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"':", &line_no, &": 'wall_ns' (", &wall_ns, &") exceeds maximum supported duration"]));
}
if let Some(b) = row.bytes {
if b == 0 {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"':", &line_no, &": 'bytes' must be greater than 0"]));
}
if let Some(sb) = suite_input_bytes && sb != b {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"':", &line_no, &": conflicting 'bytes' (", &b, &" != ", &sb, &")"]));
}
suite_input_bytes = Some(b);
}
let norm_digest: Option<Str> = match &row.digest {
None => None,
Some(d) => match normalize_hex_digest(d) {
Some(hex) => Some(hex),
None => return Err(rt::text(&[&"--ingest-jsonl '", &path, &"':", &line_no, &": 'digest' must be a 64-character hexadecimal string"])),
},
};
if let Err(e) = record_hw_mux(&row, path, line_no, mux_mode, &mut min_pct) {
return Err(e);
}
let exit_code: i32 = row.exit_code.unwrap_or(0);
let hw: Option<HwSample> = ingest_row_hw(&row);
let g_idx: u64 = match find_group_index(&groups, &row.name) {
Some(idx) => idx,
None => {
let idx: u64 = groups.len() as u64;
groups.push(IngestGroup { name: row.name.clone(), samples: Vec::new(), first_exit: exit_code, first_stdout_bytes: row.stdout_bytes, first_digest: norm_digest.clone(), has_digest: norm_digest.is_some(), internal_error: Str::new(), input_bytes: row.bytes, coded_bytes: row.coded_bytes });
idx
},
};
if row.round.is_some() {
saw_explicit_round = true;
} else {
saw_omitted_round = true;
}
let local_idx: u64 = groups[g_idx as usize].samples.len() as u64;
let sample: Sample = Sample { round: row.round.unwrap_or(local_idx), seq: row.seq.unwrap_or(global_seq), wall_ns, peak_rss_bytes: row.peak_rss_bytes.unwrap_or(0), user_ns: 0, sys_ns: 0, minor_faults: None, major_faults: None, voluntary_csw: None, involuntary_csw: None, exit_code, predecessor: row.predecessor, hw, hw_time_enabled: row.hw_time_enabled, hw_time_running: row.hw_time_running, hw_mux_status: hw_mux_status_of(row.hw_time_enabled, row.hw_time_running), page_faults: None };
if local_idx > 0 {
let mut new_err: Str = Str::new();
let mut conflict_err: Str = Str::new();
let mut fill_bytes: bool = false;
let mut fill_coded: bool = false;
{
let g = &groups[g_idx as usize];
if g.internal_error.is_empty() {
if exit_code != g.first_exit {
new_err = rt::text(&[&"inconsistent sample exit code ", &fmt_exit_code(exit_code), &" != ", &fmt_exit_code(g.first_exit)]);
} else if g.first_digest.is_some() != norm_digest.is_some() {
new_err = Str::lit("inconsistent sample digest presence");
} else if let Some(fd) = &g.first_digest && let Some(nd) = &norm_digest && fd != nd {
new_err = rt::text(&[&"inconsistent sample digest ", &nd, &" != ", &fd]);
} else if g.first_stdout_bytes.is_some() != row.stdout_bytes.is_some() {
new_err = Str::lit("inconsistent sample stdout_bytes presence");
} else if let Some(fb) = g.first_stdout_bytes && let Some(nb) = row.stdout_bytes && fb != nb {
new_err = rt::text(&[&"inconsistent sample stdout_bytes ", &nb, &" != ", &fb]);
}
}
if let Some(prev_b) = g.input_bytes && let Some(cur_b) = row.bytes && prev_b != cur_b {
conflict_err = rt::text(&[&"--ingest-jsonl '", &path, &"':", &line_no, &": conflicting 'bytes' (", &cur_b, &" != ", &prev_b, &") for '", &row.name, &"'"]);
} else if let Some(prev_cb) = g.coded_bytes && let Some(cur_cb) = row.coded_bytes && prev_cb != cur_cb {
conflict_err = rt::text(&[&"--ingest-jsonl '", &path, &"':", &line_no, &": conflicting 'coded_bytes' (", &cur_cb, &" != ", &prev_cb, &") for '", &row.name, &"'"]);
}
fill_bytes = matches!(g.input_bytes, None);
fill_coded = matches!(g.coded_bytes, None);
}
if !conflict_err.is_empty() {
return Err(conflict_err);
}
if !new_err.is_empty() {
groups[g_idx as usize].internal_error = new_err;
}
if fill_bytes && let Some(b) = row.bytes {
groups[g_idx as usize].input_bytes = Some(b);
}
if fill_coded && let Some(cb) = row.coded_bytes {
groups[g_idx as usize].coded_bytes = Some(cb);
}
}
if matches!(norm_digest, None) {
groups[g_idx as usize].has_digest = false;
}
groups[g_idx as usize].samples.push(sample);
global_seq += 1;
}
if groups.is_empty() {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"': file contains no samples"]));
}
for gi in 0..groups.len() as u64 {
if groups[gi as usize].samples.len() > 1 {
rt::sure(rt::vec_::sort_by(&mut groups[gi as usize].samples, |a: &Sample, b: &Sample| -> Result<_, std::convert::Infallible> { if a.round < b.round {
Ok(Ordering::Less)
} else if a.round > b.round {
Ok(Ordering::Greater)
} else if a.seq < b.seq {
Ok(Ordering::Less)
} else if a.seq > b.seq {
Ok(Ordering::Greater)
} else {
Ok(Ordering::Equal)
} }));
}
}
let ordered: Vec<IngestGroup> = match reorder_ingest_groups(&groups, requested_names) {
Ok(v) => v,
Err(e) => return Err(e),
};
if ordered.len() >= 2 && saw_explicit_round && saw_omitted_round {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"': cannot mix rows with and without 'round' when comparing multiple commands"]));
}
if let Err(e) = validate_ingest_rounds(&ordered, path) {
return Err(e);
}
Ok(IngestBundle { groups: ordered, hw_mux_min_pct: min_pct })
}

/// Validates that multi-command ingested groups share identical, duplicate-free sorted `round`
/// sequences before paired speedup analysis (preventing unrelated-index pairing or truncation).
pub fn validate_ingest_rounds(groups: &[IngestGroup], path: &str) -> Result<(), Str> {
if groups.len() < 2 {
return Ok(());
}
for gi in 0..groups.len() as u64 {
let g = &groups[gi as usize];
if g.samples.len() > 1 {
for k in 1..g.samples.len() as u64 {
if g.samples[k as usize].round <= g.samples[(k - 1) as usize].round {
if g.samples[k as usize].round == g.samples[(k - 1) as usize].round {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"': duplicate round ", &g.samples[k as usize].round, &" for command '", &g.name, &"'"]));
}
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"': unsorted round ", &g.samples[k as usize].round, &" after ", &g.samples[(k - 1) as usize].round, &" for command '", &g.name, &"'"]));
}
}
}
}
let base = &groups[0];
let want_len: u64 = base.samples.len() as u64;
for gi in 1..groups.len() as u64 {
let g = &groups[gi as usize];
if g.samples.len() as u64 != want_len {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"': command '", &g.name, &"' has ", &(g.samples.len() as u64), &" sample(s), expected ", &want_len, &" to match baseline '", &base.name, &"'"]));
}
for k in 0..want_len {
if g.samples[k as usize].round != base.samples[k as usize].round {
return Err(rt::text(&[&"--ingest-jsonl '", &path, &"': round mismatch for command '", &g.name, &"' (got ", &g.samples[k as usize].round, &", baseline '", &base.name, &"' has ", &base.samples[k as usize].round, &")"]));
}
}
}
Ok(())
}

/// Reads and parses a `--ingest-jsonl <FILE>` input file from disk.
pub fn load_ingest_jsonl(path: &str, mux_mode: HwMuxMode, requested_names: &[Str]) -> Result<IngestBundle, Str> {
if path.is_empty() {
return Err(Str::lit("--ingest-jsonl: path cannot be empty"));
}
let text: Str = match rt::sys::fs::read_text(path) { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. })) => return Err(rt::text(&[&"--ingest-jsonl '", &path, &"': cannot read file"])), Err(rt::OneOf2::B(Malformed { .. })) => return Err(rt::text(&[&"--ingest-jsonl '", &path, &"': file is not valid UTF-8"])), };
parse_ingest_jsonl(&text, path, mux_mode, requested_names)
}
