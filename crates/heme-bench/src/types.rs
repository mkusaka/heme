//! `apps/bbench/types.blood`.
use crate::*;

/// The release triple on its own: `--version` prints `bbench ` before it and the report
/// carries it, so the version is one fact.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub const VERSION: &str = concat!("hbench ", env!("CARGO_PKG_VERSION"));

pub const SCHEMA_V1: &str = "bbench.v1";

pub const RUNNER_POLICY_VERSION: &str = "2026-12-20";

/// How timed rounds are ordered across candidate commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
/// Palindromic round pairs (`A, B, B, A` / `0..K` then `(K-1)..=0`) cancelling linear drift.
Abba,
/// Counterbalanced cyclic rotations paired with their reversals (covers all positions and neighbors for >= 3 commands).
Balanced,
/// All runs of command 0, then all runs of command 1, etc.
Sequential,
/// Per-round Fisher-Yates shuffle so every round runs every command once in random order.
Random,
}
rt::shown_piece!(Order);
impl std::fmt::Display for Order {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Order::Abba => f.write_str("Order.Abba"),
Order::Balanced => f.write_str("Order.Balanced"),
Order::Sequential => f.write_str("Order.Sequential"),
Order::Random => f.write_str("Order.Random"),
}
}
}

pub(crate) fn order_label(o: Order) -> Str {
match o {
Order::Abba => Str::lit("ABBA"),
Order::Balanced => Str::lit("balanced"),
Order::Sequential => Str::lit("sequential"),
Order::Random => Str::lit("random"),
}
}

/// How command strings are launched: direct `posix_spawnp` argv (`--shell none` / `-N`, default)
/// or via `<program> -c <raw>` (`--shell sh` or custom shell binary).
#[derive(Debug, PartialEq, Eq)]
pub enum ShellMode {
Direct,
Shell(Str),
}
rt::shown_piece!(ShellMode);
impl std::fmt::Display for ShellMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ShellMode::Direct => f.write_str("ShellMode.Direct"),
ShellMode::Shell(v0) => write!(f, "ShellMode.Shell {{ program: {} }}", v0),
}
}
}

pub(crate) fn shell_label(s: &ShellMode) -> Str {
match s {
ShellMode::Direct => Str::lit("none"),
ShellMode::Shell(program) => rt::owned(&program),
}
}

/// Whether the untimed output parity preflight runs before warmup and timed rounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifyPolicy {
/// Enabled automatically when `commands.len() >= 2`, off for single-command runs.
Auto,
/// Explicitly requested via `--verify` (or `--verify-sort`).
Enabled,
/// Explicitly disabled via `--no-verify`.
Disabled,
}
rt::shown_piece!(VerifyPolicy);
impl std::fmt::Display for VerifyPolicy {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
VerifyPolicy::Auto => f.write_str("VerifyPolicy.Auto"),
VerifyPolicy::Enabled => f.write_str("VerifyPolicy.Enabled"),
VerifyPolicy::Disabled => f.write_str("VerifyPolicy.Disabled"),
}
}
}

pub(crate) fn verify_active(policy: VerifyPolicy, num_commands: u64) -> bool {
match policy {
VerifyPolicy::Auto => num_commands >= 2,
VerifyPolicy::Enabled => true,
VerifyPolicy::Disabled => false,
}
}

/// Default minimum total benchmarking time in seconds when `--runs` is omitted.
pub(crate) const DEFAULT_MIN_TIME_S: f64 = 3.0;

/// Default safety cap on rounds per command when running under a `--min-time` budget.
pub(crate) const DEFAULT_MIN_TIME_MAX_RUNS: u64 = 10_000;

/// How timed child stdout is handled: `/dev/null` (`null`, default) or drained through a pipe
/// in 64 KiB chunks (`pipe`, preventing `/dev/null` short-circuits and matching `--verify`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputMode {
Null,
Pipe,
}
rt::shown_piece!(OutputMode);
impl std::fmt::Display for OutputMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
OutputMode::Null => f.write_str("OutputMode.Null"),
OutputMode::Pipe => f.write_str("OutputMode.Pipe"),
}
}
}

/// How stdout is canonicalized before hashing during the parity preflight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifyOrder {
Raw,
SortedLines,
}
rt::shown_piece!(VerifyOrder);
impl std::fmt::Display for VerifyOrder {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
VerifyOrder::Raw => f.write_str("VerifyOrder.Raw"),
VerifyOrder::SortedLines => f.write_str("VerifyOrder.SortedLines"),
}
}
}

/// Hash algorithm used for the untimed output parity gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParityHash {
Blake3,
Sha256,
}
rt::shown_piece!(ParityHash);
impl std::fmt::Display for ParityHash {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ParityHash::Blake3 => f.write_str("ParityHash.Blake3"),
ParityHash::Sha256 => f.write_str("ParityHash.Sha256"),
}
}
}

/// Lowercase wire identifier for a [[ParityHash]].
pub(crate) fn parity_hash_name(h: ParityHash) -> Str {
match h {
ParityHash::Blake3 => Str::lit("blake3"),
ParityHash::Sha256 => Str::lit("sha256"),
}
}

/// Display label for a [[ParityHash]].
pub(crate) fn parity_hash_label(h: ParityHash) -> Str {
match h {
ParityHash::Blake3 => Str::lit("BLAKE3"),
ParityHash::Sha256 => Str::lit("SHA-256"),
}
}

/// Disassembly ISA inspection mode for x86-64 binaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsaMode {
Off,
Check,
ForbidAvx512,
}
rt::shown_piece!(IsaMode);
impl std::fmt::Display for IsaMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
IsaMode::Off => f.write_str("IsaMode.Off"),
IsaMode::Check => f.write_str("IsaMode.Check"),
IsaMode::ForbidAvx512 => f.write_str("IsaMode.ForbidAvx512"),
}
}
}

/// Wire string for an active [[IsaMode]], or `None` when disabled.
pub(crate) fn isa_mode_wire(m: IsaMode) -> Option<Str> {
match m {
IsaMode::Off => None,
IsaMode::Check => Some(Str::lit("check")),
IsaMode::ForbidAvx512 => Some(Str::lit("forbid-avx512")),
}
}

/// Fairness tier recorded in benchmark receipts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchTier {
Strict1To1,
IdiomaticSafe,
Unchecked,
}
rt::shown_piece!(BenchTier);
impl std::fmt::Display for BenchTier {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
BenchTier::Strict1To1 => f.write_str("BenchTier.Strict1To1"),
BenchTier::IdiomaticSafe => f.write_str("BenchTier.IdiomaticSafe"),
BenchTier::Unchecked => f.write_str("BenchTier.Unchecked"),
}
}
}

/// Wire string for a [[BenchTier]].
pub(crate) fn bench_tier_name(t: BenchTier) -> Str {
match t {
BenchTier::Strict1To1 => Str::lit("strict-1to1"),
BenchTier::IdiomaticSafe => Str::lit("idiomatic-safe"),
BenchTier::Unchecked => Str::lit("unchecked"),
}
}

/// Policy for multiplexed hardware PMU counters on live `--hw` and ingested samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HwMuxMode {
Relaxed,
Strict,
}
rt::shown_piece!(HwMuxMode);
impl std::fmt::Display for HwMuxMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
HwMuxMode::Relaxed => f.write_str("HwMuxMode.Relaxed"),
HwMuxMode::Strict => f.write_str("HwMuxMode.Strict"),
}
}
}

/// Hardware PMU residency status for a sample or suite; serializes as `"unavailable"`, `"resident"`, or `"scaled"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HwMuxStatus {
Unavailable,
Resident,
Scaled,
}
rt::shown_piece!(HwMuxStatus);
impl std::fmt::Display for HwMuxStatus {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
HwMuxStatus::Unavailable => f.write_str("HwMuxStatus.Unavailable"),
HwMuxStatus::Resident => f.write_str("HwMuxStatus.Resident"),
HwMuxStatus::Scaled => f.write_str("HwMuxStatus.Scaled"),
}
}
}

impl HwMuxStatus {
pub fn as_str(self) -> Str {
match self {
HwMuxStatus::Unavailable => Str::lit("unavailable"),
HwMuxStatus::Resident => Str::lit("resident"),
HwMuxStatus::Scaled => Str::lit("scaled"),
}
}
}

impl HwMuxStatus {
pub fn parse(s: &str) -> Option<HwMuxStatus> {
if s == "unavailable" {
Some(HwMuxStatus::Unavailable)
} else if s == "resident" {
Some(HwMuxStatus::Resident)
} else if s == "scaled" {
Some(HwMuxStatus::Scaled)
} else {
None
}
}
}

impl rt::Json for HwMuxStatus {
fn to_json(&self, out: &mut [u8], at: &mut u64) {
rt::json::put_str(out, at, &self.as_str());
}
fn from_json(bytes: &[u8], at: &mut u64) -> Result<HwMuxStatus, Bad> {
let start: u64 = rt::json::skip_ws(bytes, *at);
let raw: Str = rt::json::get_str(bytes, at)?;
match HwMuxStatus::parse(&raw) {
Some(v) => Ok(v),
None => Err(Bad { at: start, field: None, expected: Str::lit("hw mux status"), found: rt::json::Token::Str }),
}
}
fn from_json_at(bytes: &[u8], at: &mut u64, _depth: u64) -> Result<HwMuxStatus, Bad> {
<HwMuxStatus as rt::Json>::from_json(bytes, at)
}
fn absent() -> Result<HwMuxStatus, Bad> {
Err(Bad { at: 0, field: None, expected: Str::lit("hw mux status"), found: rt::json::Token::Missing })
}
}

/// Classifies optional PMU residency fields using `std.perf.is_full_mux`.
pub fn hw_mux_status_of(enabled: Option<u64>, running: Option<u64>) -> HwMuxStatus {
match (enabled, running) {
(Some(e), Some(r)) => if rt::perf::is_full_mux(Some(e), Some(r)) {
HwMuxStatus::Resident
} else {
HwMuxStatus::Scaled
},
_ => HwMuxStatus::Unavailable,
}
}

/// Shared epoch lock mode backed by `std.perf.EpochLock`.
#[derive(Debug, PartialEq, Eq)]
pub enum LockMode {
Off,
Default,
Dir(Str),
}
rt::shown_piece!(LockMode);
impl std::fmt::Display for LockMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
LockMode::Off => f.write_str("LockMode.Off"),
LockMode::Default => f.write_str("LockMode.Default"),
LockMode::Dir(v0) => write!(f, "LockMode.Dir {{ path: {} }}", v0),
}
}
}

/// One candidate command after CLI resolution.
#[derive(Debug, PartialEq, Eq)]
pub struct CommandSpec {
pub label: Str,
pub raw: Str,
pub argv: Vec<Str>,
pub bin_override: Option<Str>,
pub prepare: Option<Vec<Str>>,
pub prepare_raw: Option<Str>,
pub cleanup: Option<Vec<Str>>,
pub cleanup_raw: Option<Str>,
}
rt::shown_piece!(CommandSpec);
impl std::fmt::Display for CommandSpec {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CommandSpec {{ label: {}, raw: {}, argv: {}, bin_override: {}, prepare: {}, prepare_raw: {}, cleanup: {}, cleanup_raw: {} }}", self.label, self.raw, rt::Shown(&self.argv), rt::Shown(&self.bin_override), rt::Shown(&self.prepare), rt::Shown(&self.prepare_raw), rt::Shown(&self.cleanup), rt::Shown(&self.cleanup_raw))
}
}

/// Validated runtime options for one `bbench` invocation.
#[derive(Debug)]
pub struct BenchOptions {
pub warmup: u64,
pub runs: Option<u64>,
pub min_runs: u64,
pub max_runs: Option<u64>,
pub min_time_s: Option<f64>,
pub output: OutputMode,
pub order: Order,
pub seed: Option<u64>,
pub shell: ShellMode,
pub verify: VerifyPolicy,
pub verify_order: VerifyOrder,
pub verify_hash: ParityHash,
pub ignore_failure: bool,
pub env_vars: Vec<Str>,
pub stdin_file: Option<Str>,
pub cwd: Option<Str>,
pub json_out: Option<Str>,
pub markdown_out: Option<Str>,
/// A saved `--export-json` report this run is compared against ([[ComparisonReport]]).
pub compare: Option<Str>,
/// Exit `1` when a significant regression exceeds this many percent (requires `--compare`).
pub fail_on_regression: Option<f64>,
pub hw: bool,
pub hw_mux: HwMuxMode,
pub pin_cpu: Option<u64>,
pub isa_mode: IsaMode,
pub isa_deps: bool,
pub tier: Option<BenchTier>,
pub cpu_target: Option<Str>,
pub caveats: Vec<Str>,
pub input_bytes: Option<u64>,
pub coded_bytes: Vec<u64>,
pub ingest_jsonl: Option<Str>,
pub ingest_names: Vec<Str>,
pub ingest_bins: Vec<Str>,
pub max_load: Option<f64>,
pub lock: LockMode,
pub color: ColorMode,
pub quiet: bool,
pub commands: Vec<CommandSpec>,
}

pub(crate) fn effective_runs(opts: &BenchOptions) -> u64 {
match opts.runs {
Some(r) => r,
None => opts.min_runs,
}
}

pub(crate) fn min_time_to_ns(min_time_s: Option<f64>) -> u64 {
let Some(secs) = min_time_s else {
return 0;
};
if secs.is_nan() || secs <= 0.0 {
return 0;
}
if secs >= 1.8e10 {
return u64::MAX;
}
(secs * 1_000_000_000.0) as u64
}

pub(crate) fn effective_max_runs(num_cmds: u64, min_runs: u64, max_runs: Option<u64>) -> u64 {
let slot_cap: u64 = if num_cmds == 0 {
0
} else {
MAX_SCHEDULE_SLOTS / num_cmds
};
match max_runs {
Some(mr) => if mr < slot_cap {
mr
} else {
slot_cap
},
None => {
let base_cap: u64 = if min_runs > DEFAULT_MIN_TIME_MAX_RUNS {
min_runs
} else {
DEFAULT_MIN_TIME_MAX_RUNS
};
if base_cap < slot_cap {
base_cap
} else {
slot_cap
}
},
}
}

pub(crate) fn should_continue_rounds(completed: u64, min_runs: u64, max_runs: u64, elapsed_ns: u64, min_time_ns: u64) -> bool {
if completed < min_runs {
return true;
}
if completed >= max_runs {
return false;
}
elapsed_ns < min_time_ns
}

/// One scheduled execution slot in the timed phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduleSlot {
pub round: u64,
pub cmd_index: u64,
}
rt::shown_piece!(ScheduleSlot);
impl std::fmt::Display for ScheduleSlot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ScheduleSlot {{ round: {}, cmd_index: {} }}", self.round, self.cmd_index)
}
}

/// Per-invocation telemetry captured directly from `monotonic_ns` + `wait4(2)` `struct rusage`
/// (Unix) or job-object accounting (Windows). Unmeasured splits and context switches serialize
/// as `null`; the total `page_faults` field is omitted when unmeasured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
pub round: u64,
pub seq: u64,
pub wall_ns: u64,
pub peak_rss_bytes: u64,
pub user_ns: u64,
pub sys_ns: u64,
/// `None` on Windows and for ingested JSONL.
pub minor_faults: Option<u64>,
/// `None` on Windows and for ingested JSONL.
pub major_faults: Option<u64>,
/// `None` on Windows and for ingested JSONL.
pub voluntary_csw: Option<u64>,
/// `None` on Windows and for ingested JSONL.
pub involuntary_csw: Option<u64>,
pub exit_code: i32,
/// Zero-based command index of the immediately preceding timed invocation (`None` for `seq == 0`).
pub predecessor: Option<u64>,
pub hw: Option<HwSample>,
/// Worst-case PMU `time_enabled` delta recorded on this sample (when `--hw` or JSONL provides it).
pub hw_time_enabled: Option<u64>,
/// Worst-case PMU `time_running` delta recorded on this sample (when `--hw` or JSONL provides it).
pub hw_time_running: Option<u64>,
/// PMU residency state for this sample (`"unavailable"`, `"resident"`, or `"scaled"`).
pub hw_mux_status: HwMuxStatus,
/// Total page faults (minor + major on Unix, the job's total page-fault count on Windows).
pub page_faults: Option<u64>,
}
rt::shown_piece!(Sample);
impl std::fmt::Display for Sample {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Sample {{ round: {}, seq: {}, wall_ns: {}, peak_rss_bytes: {}, user_ns: {}, sys_ns: {}, minor_faults: {}, major_faults: {}, voluntary_csw: {}, involuntary_csw: {}, exit_code: {}, predecessor: {}, hw: {}, hw_time_enabled: {}, hw_time_running: {}, hw_mux_status: {}, page_faults: {} }}", self.round, self.seq, self.wall_ns, self.peak_rss_bytes, self.user_ns, self.sys_ns, rt::Shown(&self.minor_faults), rt::Shown(&self.major_faults), rt::Shown(&self.voluntary_csw), rt::Shown(&self.involuntary_csw), self.exit_code, rt::Shown(&self.predecessor), rt::Shown(&self.hw), rt::Shown(&self.hw_time_enabled), rt::Shown(&self.hw_time_running), self.hw_mux_status, rt::Shown(&self.page_faults))
}
}

/// Per-command user-space hardware PMU counter medians collected via `std.perf.HwCounters`
/// when `--hw` is enabled. Unavailable counters stay `None` (never fake `0`).
#[derive(Clone, Debug, PartialEq)]
pub struct HwStats {
pub instructions_median: Option<u64>,
pub cycles_median: Option<u64>,
pub branch_misses_median: Option<u64>,
/// `instructions_median / cycles_median` when both are available and `cycles_median > 0`.
pub ipc: Option<f64>,
/// `baseline.instructions_median / candidate.instructions_median` (`> 1.0` means fewer instructions, matching `speedup.ratio`; `None` for baseline/disqualified).
pub instructions_ratio: Option<f64>,
}
rt::shown_piece!(HwStats);
impl std::fmt::Display for HwStats {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "HwStats {{ instructions_median: {}, cycles_median: {}, branch_misses_median: {}, ipc: {}, instructions_ratio: {} }}", rt::Shown(&self.instructions_median), rt::Shown(&self.cycles_median), rt::Shown(&self.branch_misses_median), rt::Shown(&self.ipc), rt::Shown(&self.instructions_ratio))
}
}

/// Untimed preflight parity check result for one command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParityRecord {
pub checked: bool,
pub status: Str,
pub matches_baseline: bool,
pub exit_code: i32,
pub stdout_bytes: u64,
pub stdout_blake3: Str,
pub sorted: bool,
pub reason: Str,
/// Hash algorithm name (`"blake3"` or `"sha256"`) when a digest was recorded.
pub parity_hash: Option<Str>,
/// Full lowercase hexadecimal digest for the configured parity hash algorithm.
pub digest: Option<Str>,
}
rt::shown_piece!(ParityRecord);
impl std::fmt::Display for ParityRecord {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ParityRecord {{ checked: {}, status: {}, matches_baseline: {}, exit_code: {}, stdout_bytes: {}, stdout_blake3: {}, sorted: {}, reason: {}, parity_hash: {}, digest: {} }}", self.checked, self.status, self.matches_baseline, self.exit_code, self.stdout_bytes, self.stdout_blake3, self.sorted, self.reason, rt::Shown(&self.parity_hash), rt::Shown(&self.digest))
}
}

/// Static binary size and linkage metadata parsed from ELF64, Mach-O 64, or `#!` headers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryMeta {
pub path: Str,
pub format: Str,
pub arch: Str,
pub file_bytes: u64,
pub stripped_bytes: u64,
pub text_bytes: u64,
/// Bytes of debug sections/segments (ELF .debug_*/.zdebug_*, Mach-O __DWARF, PE .debug*/.zdebug*/.pdb), excluding symbol tables, capped at file_bytes.
pub debug_bytes: u64,
pub is_stripped: bool,
pub linkage: Str,
pub needed_libs: Vec<Str>,
/// Disassembler basename used for `--check-isa` (e.g. `"llvm-objdump"` or `"objdump"`).
pub isa_tool: Option<Str>,
/// Disassembled x86-64 instructions referencing `%zmm*` registers.
pub zmm_insns: Option<u64>,
/// Disassembled x86-64 instructions referencing `%ymm*` registers.
pub ymm_insns: Option<u64>,
/// Total disassembled instruction lines scanned.
pub disasm_lines: Option<u64>,
/// Explanatory note when ISA scanning was skipped (e.g. `"not x86-64"`).
pub isa_note: Option<Str>,
/// Number of unique resolved `DT_NEEDED` shared libraries scanned during ISA inspection.
pub dep_isa_scanned: Option<u64>,
/// Per-library `%zmm` or unverified findings from scanning resolved `DT_NEEDED` shared libraries.
pub dep_isa_findings: Vec<Str>,
}
rt::shown_piece!(BinaryMeta);
impl std::fmt::Display for BinaryMeta {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "BinaryMeta {{ path: {}, format: {}, arch: {}, file_bytes: {}, stripped_bytes: {}, text_bytes: {}, debug_bytes: {}, is_stripped: {}, linkage: {}, needed_libs: {}, isa_tool: {}, zmm_insns: {}, ymm_insns: {}, disasm_lines: {}, isa_note: {}, dep_isa_scanned: {}, dep_isa_findings: {} }}", self.path, self.format, self.arch, self.file_bytes, self.stripped_bytes, self.text_bytes, self.debug_bytes, self.is_stripped, self.linkage, rt::Shown(&self.needed_libs), rt::Shown(&self.isa_tool), rt::Shown(&self.zmm_insns), rt::Shown(&self.ymm_insns), rt::Shown(&self.disasm_lines), rt::Shown(&self.isa_note), rt::Shown(&self.dep_isa_scanned), rt::Shown(&self.dep_isa_findings))
}
}

/// Robust & parametric wall-clock statistics across timed samples. Seconds are the report's one
/// unit (matching the `median_s`/`p95_s` JSON keys): raw samples stay integer nanoseconds in
/// [[Sample]], and [[summarize_samples]] converts once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeStats {
pub runs: u64,
pub median_s: f64,
/// Median absolute deviation (1.4826-free, so it is the raw MAD in seconds).
pub mad_s: f64,
pub ci95_low_s: f64,
pub ci95_high_s: f64,
pub mean_s: f64,
pub stddev_s: f64,
pub min_s: f64,
pub max_s: f64,
/// Interquartile range, `p75 - p25`.
pub iqr_s: f64,
pub p25_s: f64,
pub p75_s: f64,
/// Linear-interpolated 95th percentile (R type 7).
pub p95_s: f64,
/// Coefficient of variation, `stddev / mean * 100`.
pub cv_pct: f64,
pub outliers_low: u64,
pub outliers_high: u64,
}
rt::shown_piece!(TimeStats);
impl std::fmt::Display for TimeStats {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TimeStats {{ runs: {}, median_s: {}, mad_s: {}, ci95_low_s: {}, ci95_high_s: {}, mean_s: {}, stddev_s: {}, min_s: {}, max_s: {}, iqr_s: {}, p25_s: {}, p75_s: {}, p95_s: {}, cv_pct: {}, outliers_low: {}, outliers_high: {} }}", self.runs, rt::Shown(&self.median_s), rt::Shown(&self.mad_s), rt::Shown(&self.ci95_low_s), rt::Shown(&self.ci95_high_s), rt::Shown(&self.mean_s), rt::Shown(&self.stddev_s), rt::Shown(&self.min_s), rt::Shown(&self.max_s), rt::Shown(&self.iqr_s), rt::Shown(&self.p25_s), rt::Shown(&self.p75_s), rt::Shown(&self.p95_s), rt::Shown(&self.cv_pct), self.outliers_low, self.outliers_high)
}
}

/// Per-command resource medians derived from Unix `wait4` or Windows job/process samples (supplemented on Linux
/// by an untimed post-`execve` `/proc/<pid>/status` `VmHWM` probe when `wait4` hits `bbench`'s own
/// inherited RSS floor).
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceStats {
pub peak_rss_median_bytes: u64,
pub peak_rss_kib: f64,
pub peak_rss_mib: f64,
pub peak_rss_min_bytes: u64,
pub peak_rss_max_bytes: u64,
/// Largest peak RSS seen in any run, in KiB (rusage's own unit on Linux).
pub max_rss_kb: f64,
pub user_median_ms: f64,
pub sys_median_ms: f64,
/// Counter medians are `None` unless every sample measured that counter (see [[Sample]]).
pub minor_faults_median: Option<u64>,
pub major_faults_median: Option<u64>,
pub voluntary_csw_median: Option<u64>,
pub involuntary_csw_median: Option<u64>,
/// Median total (minor + major on Unix, job/process total on Windows); omitted if any sample lacks it.
pub page_faults_median: Option<u64>,
/// On Linux, when `wait4(2)` `ru_maxrss` stayed at or below `bbench`'s own peak RSS and
/// `ptrace` probing was unavailable, records that inherited upper-bound floor in bytes.
pub peak_rss_floor_bytes: Option<u64>,
/// Number of independent RSS observations backing `peak_rss_*` (`1` when a single `ptrace` `VmHWM` probe was replicated).
pub rss_probe_samples: u64,
/// Measurement method backing `peak_rss_*` (`"wait4"`, `"ptrace_vmhwm"`, `"mixed"`, `"floored"`, `"job_object"`, `"ingested"`, or `"none"`).
pub rss_method: Str,
}
rt::shown_piece!(ResourceStats);
impl std::fmt::Display for ResourceStats {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ResourceStats {{ peak_rss_median_bytes: {}, peak_rss_kib: {}, peak_rss_mib: {}, peak_rss_min_bytes: {}, peak_rss_max_bytes: {}, max_rss_kb: {}, user_median_ms: {}, sys_median_ms: {}, minor_faults_median: {}, major_faults_median: {}, voluntary_csw_median: {}, involuntary_csw_median: {}, page_faults_median: {}, peak_rss_floor_bytes: {}, rss_probe_samples: {}, rss_method: {} }}", self.peak_rss_median_bytes, rt::Shown(&self.peak_rss_kib), rt::Shown(&self.peak_rss_mib), self.peak_rss_min_bytes, self.peak_rss_max_bytes, rt::Shown(&self.max_rss_kb), rt::Shown(&self.user_median_ms), rt::Shown(&self.sys_median_ms), rt::Shown(&self.minor_faults_median), rt::Shown(&self.major_faults_median), rt::Shown(&self.voluntary_csw_median), rt::Shown(&self.involuntary_csw_median), rt::Shown(&self.page_faults_median), rt::Shown(&self.peak_rss_floor_bytes), self.rss_probe_samples, self.rss_method)
}
}

/// Complete result row for one benchmarked command.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandReport {
pub index: u64,
pub name: Str,
pub command: Str,
pub is_baseline: bool,
pub disqualified: bool,
pub parity: ParityRecord,
pub binary: Option<BinaryMeta>,
pub stats: TimeStats,
pub resources: ResourceStats,
/// Median user-space hardware PMU counters when `--hw` is enabled and available on the host.
pub hw: Option<HwStats>,
/// The shared `std.perf.stats` verdict against the baseline, `None` for the baseline row itself
/// and for candidates disqualified by the parity gate.
pub speedup: Option<PerfVerdict>,
/// Two-sided Welch's t-test of this candidate's wall times against the baseline's, `None` for
/// the baseline row and for disqualified candidates.
pub welch: Option<WelchTest>,
pub warnings: Vec<Str>,
pub samples: Vec<Sample>,
/// Raw input bytes processed per run when `--bytes` (or JSONL `bytes`) is provided.
pub bytes: Option<u64>,
/// Binary throughput (`bytes / 1_048_576 / median_s`) when `bytes` and `median_s > 0`.
pub mib_per_sec: Option<f64>,
/// SI throughput (`bytes / 1_000_000 / median_s`) when `bytes` and `median_s > 0`.
pub mb_per_sec: Option<f64>,
/// Encoded output size in bytes when `--coded-bytes` (or JSONL `coded_bytes`) is provided.
pub coded_bytes: Option<u64>,
/// Compression ratio (`coded_bytes / bytes`) when both `coded_bytes` and `bytes` are set.
pub ratio: Option<f64>,
/// Coded-size percent delta vs baseline (`None` for baseline or when unavailable).
pub size_delta_pct: Option<f64>,
/// The same samples in seconds, matching the JSON report's unit.
pub samples_s: Vec<f64>,
}
rt::shown_piece!(CommandReport);
impl std::fmt::Display for CommandReport {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CommandReport {{ index: {}, name: {}, command: {}, is_baseline: {}, disqualified: {}, parity: {}, binary: {}, stats: {}, resources: {}, hw: {}, speedup: {}, welch: {}, warnings: {}, samples: {}, bytes: {}, mib_per_sec: {}, mb_per_sec: {}, coded_bytes: {}, ratio: {}, size_delta_pct: {}, samples_s: {} }}", self.index, self.name, self.command, self.is_baseline, self.disqualified, self.parity, rt::Shown(&self.binary), self.stats, self.resources, rt::Shown(&self.hw), rt::Shown(&self.speedup), rt::Shown(&self.welch), rt::Shown(&self.warnings), rt::Shown(&self.samples), rt::Shown(&self.bytes), rt::Shown(&self.mib_per_sec), rt::Shown(&self.mb_per_sec), rt::Shown(&self.coded_bytes), rt::Shown(&self.ratio), rt::Shown(&self.size_delta_pct), rt::Shown(&self.samples_s))
}
}

/// A two-sided Welch's t-test over two independent wall-time series.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WelchTest {
/// `(mean_a - mean_b) / sqrt(var_a/n_a + var_b/n_b)`.
pub t_stat: f64,
/// Welch–Satterthwaite degrees of freedom.
pub df: f64,
/// Exact two-sided Student-t tail probability.
pub p_value: f64,
/// `p_value < 0.05`.
pub significant: bool,
pub n_a: u64,
pub n_b: u64,
}
rt::shown_piece!(WelchTest);
impl std::fmt::Display for WelchTest {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "WelchTest {{ t_stat: {}, df: {}, p_value: {}, significant: {}, n_a: {}, n_b: {} }}", rt::Shown(&self.t_stat), rt::Shown(&self.df), rt::Shown(&self.p_value), self.significant, self.n_a, self.n_b)
}
}

/// Host hardware and kernel metadata (no private hostnames or home paths).
#[derive(Clone, Debug, PartialEq)]
pub struct HostInfo {
pub os: Str,
pub kernel: Str,
pub arch: Str,
pub cpu: Str,
pub cores: u64,
/// Host 1-minute load average observed before the run (`None` when unavailable).
pub load_1m: Option<f64>,
/// Host 1-minute load average sampled before warmup/timed runs.
pub loadavg_before_1m: Option<f64>,
/// Peak host 1-minute load average observed across before, per-round, and after samples.
pub loadavg_peak_1m: Option<f64>,
/// Host 1-minute load average sampled at the end of the run.
pub loadavg_after_1m: Option<f64>,
/// CPU steal-time percentage delta over the suite (Linux `/proc/stat` `cpu` column 8).
pub steal_pct: Option<f64>,
/// Active Linux CPU frequency governor (`cpu0/cpufreq/scaling_governor`).
pub cpu_governor: Option<Str>,
/// Whether Linux SMT is active (`/sys/devices/system/cpu/smt/active`).
pub smt_active: Option<bool>,
/// Active Linux transparent hugepage setting (`transparent_hugepage/enabled`).
pub thp: Option<Str>,
/// Policy version governing `publication_tier` and host telemetry fields.
pub runner_policy_version: Str,
}
rt::shown_piece!(HostInfo);
impl std::fmt::Display for HostInfo {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "HostInfo {{ os: {}, kernel: {}, arch: {}, cpu: {}, cores: {}, load_1m: {}, loadavg_before_1m: {}, loadavg_peak_1m: {}, loadavg_after_1m: {}, steal_pct: {}, cpu_governor: {}, smt_active: {}, thp: {}, runner_policy_version: {} }}", self.os, self.kernel, self.arch, self.cpu, self.cores, rt::Shown(&self.load_1m), rt::Shown(&self.loadavg_before_1m), rt::Shown(&self.loadavg_peak_1m), rt::Shown(&self.loadavg_after_1m), rt::Shown(&self.steal_pct), rt::Shown(&self.cpu_governor), rt::Shown(&self.smt_active), rt::Shown(&self.thp), self.runner_policy_version)
}
}

/// Serializable summary of benchmark run configuration.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigSummary {
pub warmup: u64,
pub runs: u64,
pub order: Str,
pub seed: Option<u64>,
pub shell: Str,
pub verify: bool,
pub verify_sort: bool,
pub ignore_failure: bool,
pub cwd: Option<Str>,
pub stdin_file: Option<Str>,
pub hw: bool,
pub max_load: Option<f64>,
pub locked: bool,
/// Linux CPU core index pinned via `--pin`.
pub pinned_cpu: Option<u64>,
/// Hash algorithm used for parity verification (`"blake3"` or `"sha256"`).
pub parity_hash: Option<Str>,
/// Active ISA scan mode (`"check"` or `"forbid-avx512"`).
pub isa_mode: Option<Str>,
/// Whether `DT_NEEDED` shared-library scanning was enabled during ISA inspection.
pub isa_deps: Option<bool>,
/// Fairness tier (`"strict-1to1"`, `"idiomatic-safe"`, or `"unchecked"`).
pub tier: Option<Str>,
/// Target CPU ISA label recorded via `--cpu-target`.
pub cpu_target: Option<Str>,
/// Raw input bytes per run configured via `--bytes`.
pub bytes: Option<u64>,
/// True when `--strict-hw-mux` was enabled.
pub strict_hw_mux: Option<bool>,
/// True when samples were loaded via `--ingest-jsonl`.
pub ingested_jsonl: Option<bool>,
}
rt::shown_piece!(ConfigSummary);
impl std::fmt::Display for ConfigSummary {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ConfigSummary {{ warmup: {}, runs: {}, order: {}, seed: {}, shell: {}, verify: {}, verify_sort: {}, ignore_failure: {}, cwd: {}, stdin_file: {}, hw: {}, max_load: {}, locked: {}, pinned_cpu: {}, parity_hash: {}, isa_mode: {}, isa_deps: {}, tier: {}, cpu_target: {}, bytes: {}, strict_hw_mux: {}, ingested_jsonl: {} }}", self.warmup, self.runs, self.order, rt::Shown(&self.seed), self.shell, self.verify, self.verify_sort, self.ignore_failure, rt::Shown(&self.cwd), rt::Shown(&self.stdin_file), self.hw, rt::Shown(&self.max_load), self.locked, rt::Shown(&self.pinned_cpu), rt::Shown(&self.parity_hash), rt::Shown(&self.isa_mode), rt::Shown(&self.isa_deps), rt::Shown(&self.tier), rt::Shown(&self.cpu_target), rt::Shown(&self.bytes), rt::Shown(&self.strict_hw_mux), rt::Shown(&self.ingested_jsonl))
}
}

/// Status of one baseline comparison row; serializes as the lowercase `bbench.v1` wire string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonStatus {
Compared,
MissingBaseline,
Disqualified,
NoSamples,
NoBaselineSamples,
}
rt::shown_piece!(ComparisonStatus);
impl std::fmt::Display for ComparisonStatus {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ComparisonStatus::Compared => f.write_str("ComparisonStatus.Compared"),
ComparisonStatus::MissingBaseline => f.write_str("ComparisonStatus.MissingBaseline"),
ComparisonStatus::Disqualified => f.write_str("ComparisonStatus.Disqualified"),
ComparisonStatus::NoSamples => f.write_str("ComparisonStatus.NoSamples"),
ComparisonStatus::NoBaselineSamples => f.write_str("ComparisonStatus.NoBaselineSamples"),
}
}
}

impl ComparisonStatus {
/// Wire string for a [[ComparisonStatus]] value.
pub fn as_str(self) -> Str {
match self {
ComparisonStatus::Compared => Str::lit("compared"),
ComparisonStatus::MissingBaseline => Str::lit("missing baseline"),
ComparisonStatus::Disqualified => Str::lit("disqualified"),
ComparisonStatus::NoSamples => Str::lit("no samples"),
ComparisonStatus::NoBaselineSamples => Str::lit("no baseline samples"),
}
}
}

impl ComparisonStatus {
/// Parses a `bbench.v1` JSON string into a [[ComparisonStatus]].
pub fn parse(s: &str) -> Option<ComparisonStatus> {
if s == "compared" {
Some(ComparisonStatus::Compared)
} else if s == "missing baseline" {
Some(ComparisonStatus::MissingBaseline)
} else if s == "disqualified" {
Some(ComparisonStatus::Disqualified)
} else if s == "no samples" {
Some(ComparisonStatus::NoSamples)
} else if s == "no baseline samples" {
Some(ComparisonStatus::NoBaselineSamples)
} else {
None
}
}
}

impl rt::Json for ComparisonStatus {
fn to_json(&self, out: &mut [u8], at: &mut u64) {
rt::json::put_str(out, at, &self.as_str());
}
fn from_json(bytes: &[u8], at: &mut u64) -> Result<ComparisonStatus, Bad> {
let start: u64 = rt::json::skip_ws(bytes, *at);
let raw: Str = rt::json::get_str(bytes, at)?;
match ComparisonStatus::parse(&raw) {
Some(v) => Ok(v),
None => Err(Bad { at: start, field: None, expected: Str::lit("comparison status"), found: rt::json::Token::Str }),
}
}
fn from_json_at(bytes: &[u8], at: &mut u64, _depth: u64) -> Result<ComparisonStatus, Bad> {
<ComparisonStatus as rt::Json>::from_json(bytes, at)
}
fn absent() -> Result<ComparisonStatus, Bad> {
Err(Bad { at: 0, field: None, expected: Str::lit("comparison status"), found: rt::json::Token::Missing })
}
}

/// Direction of a baseline comparison; serializes as `"slower"`, `"faster"`, `"mixed"`, or `"none"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparisonDirection {
Slower,
Faster,
Mixed,
None,
}
rt::shown_piece!(ComparisonDirection);
impl std::fmt::Display for ComparisonDirection {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ComparisonDirection::Slower => f.write_str("ComparisonDirection.Slower"),
ComparisonDirection::Faster => f.write_str("ComparisonDirection.Faster"),
ComparisonDirection::Mixed => f.write_str("ComparisonDirection.Mixed"),
ComparisonDirection::None => f.write_str("ComparisonDirection.None"),
}
}
}

impl ComparisonDirection {
/// Wire string for a [[ComparisonDirection]] value.
pub fn as_str(self) -> Str {
match self {
ComparisonDirection::Slower => Str::lit("slower"),
ComparisonDirection::Faster => Str::lit("faster"),
ComparisonDirection::Mixed => Str::lit("mixed"),
ComparisonDirection::None => Str::lit("none"),
}
}
}

impl ComparisonDirection {
/// Parses a `bbench.v1` JSON string into a [[ComparisonDirection]].
pub fn parse(s: &str) -> Option<ComparisonDirection> {
if s == "slower" {
Some(ComparisonDirection::Slower)
} else if s == "faster" {
Some(ComparisonDirection::Faster)
} else if s == "mixed" {
Some(ComparisonDirection::Mixed)
} else if s == "none" {
Some(ComparisonDirection::None)
} else {
None
}
}
}

impl rt::Json for ComparisonDirection {
fn to_json(&self, out: &mut [u8], at: &mut u64) {
rt::json::put_str(out, at, &self.as_str());
}
fn from_json(bytes: &[u8], at: &mut u64) -> Result<ComparisonDirection, Bad> {
let start: u64 = rt::json::skip_ws(bytes, *at);
let raw: Str = rt::json::get_str(bytes, at)?;
match ComparisonDirection::parse(&raw) {
Some(v) => Ok(v),
None => Err(Bad { at: start, field: None, expected: Str::lit("comparison direction"), found: rt::json::Token::Str }),
}
}
fn from_json_at(bytes: &[u8], at: &mut u64, _depth: u64) -> Result<ComparisonDirection, Bad> {
<ComparisonDirection as rt::Json>::from_json(bytes, at)
}
fn absent() -> Result<ComparisonDirection, Bad> {
Err(Bad { at: 0, field: None, expected: Str::lit("comparison direction"), found: rt::json::Token::Missing })
}
}

/// Typed failure returned by [[execute_suite]], replacing string-prefix exit-code dispatch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SuiteError {
/// Invalid `--cwd` or `--stdin` path (exit `2`).
InvalidPath(Str),
/// Unreadable, malformed, or invalid `--compare` baseline report (exit `2`).
InvalidBaseline(Str),
/// Invalid or unreadable `--bin` override (exit `2`).
InvalidBinary(Str),
/// Host 1-minute load exceeded `--max-load` or could not be read (exit `2`).
LoadTooHigh(Str),
/// Could not acquire the `--lock` epoch lock directory (exit `2`).
LockFailed(Str),
/// Feature unsupported on this host or invalid host affinity setup (exit `2`).
Unsupported(Str),
/// `--check-isa` could not find a disassembler or disassembly failed (exit `2`).
IsaScanFailed(Str),
/// Invalid `--ingest-jsonl` input or offline `--strict-hw-mux` failure (exit `2`).
InvalidIngest(Str),
/// Live `--strict-hw-mux` check failed on unavailable, missing, or multiplexed PMU counters (exit `2`).
HwMuxFailed(Str),
/// `--forbid-avx512` detected `%zmm` instructions in a scanned x86-64 binary (exit `1`).
IsaForbidden(Str),
/// Subprocess setup, spawn, pipe, wait, or hook failure (exit `1`).
Process(Str),
/// Benchmarked command exited non-zero without `--ignore-failure` (exit `1`).
CommandFailed(Str),
}
rt::shown_piece!(SuiteError);
impl std::fmt::Display for SuiteError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SuiteError::InvalidPath(v0) => write!(f, "SuiteError.InvalidPath {{ message: {} }}", v0),
SuiteError::InvalidBaseline(v0) => write!(f, "SuiteError.InvalidBaseline {{ message: {} }}", v0),
SuiteError::InvalidBinary(v0) => write!(f, "SuiteError.InvalidBinary {{ message: {} }}", v0),
SuiteError::LoadTooHigh(v0) => write!(f, "SuiteError.LoadTooHigh {{ message: {} }}", v0),
SuiteError::LockFailed(v0) => write!(f, "SuiteError.LockFailed {{ message: {} }}", v0),
SuiteError::Unsupported(v0) => write!(f, "SuiteError.Unsupported {{ message: {} }}", v0),
SuiteError::IsaScanFailed(v0) => write!(f, "SuiteError.IsaScanFailed {{ message: {} }}", v0),
SuiteError::InvalidIngest(v0) => write!(f, "SuiteError.InvalidIngest {{ message: {} }}", v0),
SuiteError::HwMuxFailed(v0) => write!(f, "SuiteError.HwMuxFailed {{ message: {} }}", v0),
SuiteError::IsaForbidden(v0) => write!(f, "SuiteError.IsaForbidden {{ message: {} }}", v0),
SuiteError::Process(v0) => write!(f, "SuiteError.Process {{ message: {} }}", v0),
SuiteError::CommandFailed(v0) => write!(f, "SuiteError.CommandFailed {{ message: {} }}", v0),
}
}
}

impl SuiteError {
/// Human-readable error text printed after `bbench: `.
pub fn message(&self) -> Str {
match self {
SuiteError::InvalidPath(message) | SuiteError::InvalidBaseline(message) | SuiteError::InvalidBinary(message) | SuiteError::LoadTooHigh(message) | SuiteError::LockFailed(message) | SuiteError::Unsupported(message) | SuiteError::IsaScanFailed(message) | SuiteError::InvalidIngest(message) | SuiteError::HwMuxFailed(message) | SuiteError::IsaForbidden(message) | SuiteError::Process(message) | SuiteError::CommandFailed(message) => rt::owned(&message),
}
}
}

impl SuiteError {
/// CLI exit code for `err`: `2` for invalid CLI inputs or preflight gates, `1` for runtime failures.
pub fn exit_code(&self) -> u8 {
match self {
SuiteError::InvalidPath(..) | SuiteError::InvalidBaseline(..) | SuiteError::InvalidBinary(..) | SuiteError::LoadTooHigh(..) | SuiteError::LockFailed(..) | SuiteError::Unsupported(..) | SuiteError::IsaScanFailed(..) | SuiteError::InvalidIngest(..) | SuiteError::HwMuxFailed(..) => 2,
SuiteError::IsaForbidden(..) | SuiteError::Process(..) | SuiteError::CommandFailed(..) => 1,
}
}
}

/// How one current row stands against its baseline row, in current-run order.
#[derive(Clone, Debug, PartialEq)]
pub struct ComparisonRow {
pub index: u64,
pub name: Str,
/// `"compared"`, `"missing baseline"`, `"disqualified"`, `"no samples"`, or `"no baseline samples"`.
pub status: ComparisonStatus,
pub baseline_median_s: f64,
pub current_median_s: f64,
/// `median(baseline) / median(candidate)`, so `> 1.0` means this run is faster.
pub ratio: f64,
pub ci_lo: f64,
pub ci_hi: f64,
/// Two-sided Welch p-value over the two runs' wall-time samples; omitted when unjudged.
pub p_value: Option<f64>,
/// `true` when judged and `p_value < 0.05`.
pub significant: bool,
/// Percent slower than the baseline (negative when faster).
pub delta_pct: f64,
/// `"slower"`, `"faster"`, `"mixed"`, or `"none"`: the Welch mean sign and the median
/// delta agree on the first two, disagree on `"mixed"`, and are insignificant on `"none"`.
pub direction: ComparisonDirection,
/// Significant slowdown against the baseline (`direction is .Slower`).
pub regression: bool,
/// `1.84x faster (p < 0.001)` / `mixed / inconclusive (p < 0.01)` / `no significant diff`.
pub verdict: Str,
}
rt::shown_piece!(ComparisonRow);
impl std::fmt::Display for ComparisonRow {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ComparisonRow {{ index: {}, name: {}, status: {}, baseline_median_s: {}, current_median_s: {}, ratio: {}, ci_lo: {}, ci_hi: {}, p_value: {}, significant: {}, delta_pct: {}, direction: {}, regression: {}, verdict: {} }}", self.index, self.name, self.status, rt::Shown(&self.baseline_median_s), rt::Shown(&self.current_median_s), rt::Shown(&self.ratio), rt::Shown(&self.ci_lo), rt::Shown(&self.ci_hi), rt::Shown(&self.p_value), self.significant, rt::Shown(&self.delta_pct), self.direction, self.regression, self.verdict)
}
}

/// The `--compare` block: every current row against a saved baseline report.
#[derive(Clone, Debug, PartialEq)]
pub struct ComparisonReport {
pub baseline: Str,
pub fail_on_regression_pct: Option<f64>,
pub regressions: u64,
/// Whether `--fail-on-regression` was given and at least one row crossed it.
pub failed: bool,
pub rows: Vec<ComparisonRow>,
}
rt::shown_piece!(ComparisonReport);
impl std::fmt::Display for ComparisonReport {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ComparisonReport {{ baseline: {}, fail_on_regression_pct: {}, regressions: {}, failed: {}, rows: {} }}", self.baseline, rt::Shown(&self.fail_on_regression_pct), self.regressions, self.failed, rt::Shown(&self.rows))
}
}

/// Top-level `bbench.v1` benchmark report.
#[derive(Clone, Debug, PartialEq)]
pub struct SuiteReport {
pub schema: Str,
pub version: Str,
pub host: HostInfo,
pub config: ConfigSummary,
pub parity_checked: bool,
pub parity_ok: bool,
pub results: Vec<CommandReport>,
/// Present only when `--compare` named a baseline report.
pub comparison: Option<ComparisonReport>,
/// Fairness caveats attached via `--caveat` (always emitted so caveats travel with the receipt).
pub caveats: Vec<Str>,
/// Minimum PMU counter residency percentage observed across live or ingested samples with `hw_time_enabled`/`hw_time_running`.
pub hw_mux_min_pct: Option<f64>,
/// Worst PMU residency status observed across samples (`"unavailable"`, `"resident"`, or `"scaled"`).
pub hw_mux_status: HwMuxStatus,
/// `"publishable"` when `max_load <= 0.5`, `--lock`, `runs >= 10`, and `--pin` all hold; else `"exploratory"`.
pub publication_tier: Str,
/// Gates that caused `publication_tier` to be `"exploratory"` (empty when `"publishable"`).
pub tier_reasons: Vec<Str>,
/// Suite-level diagnostic notes (e.g. elevated host load or unavailable `--hw` counters).
pub notes: Vec<Str>,
}
rt::shown_piece!(SuiteReport);
impl std::fmt::Display for SuiteReport {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "SuiteReport {{ schema: {}, version: {}, host: {}, config: {}, parity_checked: {}, parity_ok: {}, results: {}, comparison: {}, caveats: {}, hw_mux_min_pct: {}, hw_mux_status: {}, publication_tier: {}, tier_reasons: {}, notes: {} }}", self.schema, self.version, self.host, self.config, self.parity_checked, self.parity_ok, rt::Shown(&self.results), rt::Shown(&self.comparison), rt::Shown(&self.caveats), rt::Shown(&self.hw_mux_min_pct), self.hw_mux_status, self.publication_tier, rt::Shown(&self.tier_reasons), rt::Shown(&self.notes))
}
}
