//! `apps/bbench/suite.blood`.
use crate::*;

pub(crate) const PARITY_READ_CHUNK: u64 = 65_536;

pub(crate) const DEFAULT_RANDOM_SEED: u64 = 0xb100_dbec_4200_0001;

pub(crate) const DEFAULT_LOCK_DIR_NAME: &str = "bbench-epoch-lock";

pub(crate) const HIGH_LOAD_WARN_THRESHOLD: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
pub(crate) enum StdoutMode {
DevNull,
Pipe,
Capture { order: VerifyOrder, hash: ParityHash },
}

#[derive(Clone, Copy, Debug)]
pub enum VerifySwitch {
Off,
On,
}

#[derive(Clone, Copy, Debug)]
pub enum RunOrigin {
Live,
Ingested,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ReapedUsage {
pub(crate) exit_code: i32,
pub(crate) peak_rss_bytes: u64,
pub(crate) user_ns: u64,
pub(crate) sys_ns: u64,
pub(crate) minor_faults: Option<u64>,
pub(crate) major_faults: Option<u64>,
pub(crate) voluntary_csw: Option<u64>,
pub(crate) involuntary_csw: Option<u64>,
pub(crate) page_faults: Option<u64>,
}

pub(crate) fn empty_reaped_usage() -> ReapedUsage {
ReapedUsage { exit_code: -1, peak_rss_bytes: 0, user_ns: 0, sys_ns: 0, minor_faults: None, major_faults: None, voluntary_csw: None, involuntary_csw: None, page_faults: None }
}

#[derive(Debug)]
pub(crate) struct ChildOutcome {
pub(crate) usage: ReapedUsage,
pub(crate) wall_ns: u64,
pub(crate) stdout_bytes: u64,
pub(crate) digest: [u8; 32],
pub(crate) hw: Option<HwSample>,
pub(crate) rss_floor_bytes: u64,
}

#[derive(Debug)]
pub(crate) struct TimedRun {
pub(crate) sample: Sample,
pub(crate) rss_floor_bytes: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RawParityCapture {
pub(crate) exit_code: i32,
pub(crate) stdout_bytes: u64,
pub(crate) digest: [u8; 32],
}

pub(crate) fn exit_to_code(e: Exit) -> i32 {
match e {
Exit::Code(code) => code as i32,
Exit::Signal(number) => -(number as i32),
Exit::Unknown => -1,
}
}

pub(crate) fn fmt_exit_code(code: i32) -> Str {
if code < 0 {
let sig: i64 = -(code as i64);
rt::text(&[&"signal ", &sig])
} else {
rt::text(&[&code])
}
}

pub(crate) fn sample_from_outcome(round: u64, seq: u64, outcome: &ChildOutcome) -> Sample {
let (hw_en, hw_run) = match outcome.hw {
Some(h) => (h.time_enabled, h.time_running),
None => (None, None),
};
Sample { round, seq, wall_ns: outcome.wall_ns, peak_rss_bytes: outcome.usage.peak_rss_bytes, user_ns: outcome.usage.user_ns, sys_ns: outcome.usage.sys_ns, minor_faults: outcome.usage.minor_faults, major_faults: outcome.usage.major_faults, voluntary_csw: outcome.usage.voluntary_csw, involuntary_csw: outcome.usage.involuntary_csw, exit_code: outcome.usage.exit_code, hw: outcome.hw, hw_time_enabled: hw_en, hw_time_running: hw_run, hw_mux_status: hw_mux_status_of(hw_en, hw_run), page_faults: outcome.usage.page_faults, predecessor: None }
}

/// Probes OS, kernel release, CPU architecture, CPU brand/model, and core count without exposing
/// private hostnames or home paths.
pub(crate) fn detect_host_info() -> HostInfo {
{
unix_detect_host_info()
}
}

/// Runs an untimed `--prepare` or `--cleanup` hook (with `argv` built via [[hook_shell_mode]] in [[parse_cli]]) with stdin/stdout/stderr attached to `/dev/null` (`NUL` on Windows).
pub(crate) fn run_hook_once(argv: &Vec<Str>, raw_cmd: &str, flag_name: &str, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode) -> Result<(), Str> {
let eff_shell: ShellMode = hook_shell_mode(shell);
{
unix_run_hook_once(argv, raw_cmd, flag_name, cwd, envp, &eff_shell)
}
}

pub(crate) fn run_prepare(spec: &CommandSpec, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode) -> Result<(), Str> {
if let Some(prep_argv) = &spec.prepare {
let prep_raw = spec.prepare_raw.as_deref().unwrap_or("");
return run_hook_once(prep_argv, prep_raw, "--prepare", cwd, envp, path_env, shell);
}
Ok(())
}

/// Runs `--cleanup` after any prepared attempt (including init, pipe, or spawn failure), keeping
/// the primary error when `primary_ok` is false.
pub(crate) fn run_cleanup(spec: &CommandSpec, cwd: &Option<Str>, envp: &Vec<Str>, path_env: &str, shell: &ShellMode, primary_ok: bool) -> Result<(), Str> {
if let Some(clean_argv) = &spec.cleanup {
let clean_raw = spec.cleanup_raw.as_deref().unwrap_or("");
match run_hook_once(clean_argv, clean_raw, "--cleanup", cwd, envp, path_env, shell) {
Ok(_) => {},
Err(e) => if primary_ok {
return Err(e);
},
}
}
Ok(())
}

pub(crate) fn resolve_lock_dir(mode: &LockMode) -> Option<Str> {
match mode {
LockMode::Off => None,
LockMode::Default => Some(rt::path::join(&rt::sys::temp_dir(), DEFAULT_LOCK_DIR_NAME)),
LockMode::Dir(path) => Some(rt::owned(&path)),
}
}

pub(crate) fn format_lock_lost(dir: &str, epoch: u64, top: Option<u64>) -> SuiteError {
let detail_own__;
let detail: &str = match top {
Some(t) => {
detail_own__ = rt::text(&[&"reclaimed at epoch ", &t]);
&*detail_own__
},
None => "lock record removed",
};
SuiteError::LockFailed(rt::text(&[&"--lock '", &dir, &"': lock lost while running (held epoch ", &epoch, &", ", &detail, &")"]))
}

pub(crate) fn release_opt_lock_quiet(lock: Option<EpochLock>) {
match lock {
Some(l) => rt::EpochLock::release_quiet(l),
None => {},
}
}

pub(crate) fn acquire_suite_lock(dir_opt: Option<Str>, cfg: EpochLockConfig) -> Result<SuiteLock, SuiteError> {
let Some(dir) = &dir_opt else {
return Ok(SuiteLock { lock: None, dir: Str::new(), last_renew_ns: 0, renew_every_ns: 0 });
};
let owner: Str = rt::text(&[&"bbench-", &rt::os::current_pid()]);
let renew_every_ns: u64 = if cfg.stale_after_ns >= 4 {
cfg.stale_after_ns / 4
} else {
1
};
let now: u64 = rt::sys::clock::now();
match 'try_1: {
let l: EpochLock = match rt::EpochLock::try_acquire(&rt::owned(&dir), &owner, cfg) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(Ok(SuiteLock { lock: Some(l), dir: rt::owned(&dir), last_renew_ns: now, renew_every_ns }))
} { Ok(v) => v, Err(rt::OneOf2::B(LockBusy { holder })) => Err(SuiteError::LockFailed(rt::text(&[&"--lock '", &dir, &"': lock is held by '", &holder.owner, &"' (epoch ", &holder.epoch, &")"]))), Err(rt::OneOf2::A(IoError { kind, .. })) => Err(SuiteError::LockFailed(rt::text(&[&"--lock '", &dir, &"': ", &kind]))), }
}

pub(crate) fn suite_lock_renew_if_due(lease: &mut SuiteLock) -> Result<(), SuiteError> {
if matches!(lease.lock, None) {
return Ok(());
}
let now: u64 = rt::sys::clock::now();
if now >= lease.last_renew_ns && now - lease.last_renew_ns < lease.renew_every_ns {
return Ok(());
}
let mut l: EpochLock = match rt::option_::take(&mut lease.lock) {
Some(v) => v,
None => return Ok(()),
};
let res: Result<(), SuiteError> = match 'try_2: {
match rt::EpochLock::renew(&mut l) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
lease.last_renew_ns = rt::sys::clock::now();
Ok(Ok(()))
} { Ok(v) => v, Err(rt::OneOf2::B(LockLost { epoch, top })) => Err(format_lock_lost(&lease.dir, epoch, top)), Err(rt::OneOf2::A(IoError { kind, .. })) => Err(SuiteError::LockFailed(rt::text(&[&"--lock '", &lease.dir, &"': renew failed: ", &kind]))), };
let prev: Option<EpochLock> = std::mem::replace(&mut lease.lock, Some(l));
release_opt_lock_quiet(prev);
res
}

pub(crate) fn release_suite_lock(lease: SuiteLock) -> Result<(), SuiteError> {
let SuiteLock { lock, dir, .. } = lease;
match lock {
None => Ok(()),
Some(l) => match 'try_3: {
match rt::EpochLock::release(l) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(rt::OneOf2::B(LockLost { epoch, top })) => Err(format_lock_lost(&dir, epoch, top)), Err(rt::OneOf2::A(IoError { kind, .. })) => Err(SuiteError::LockFailed(rt::text(&[&"--lock '", &dir, &"': release failed: ", &kind]))), },
}
}

pub(crate) fn release_suite_lock_quiet(lease: SuiteLock) {
let SuiteLock { lock, .. } = lease;
release_opt_lock_quiet(lock);
}

/// Tracks host 1-minute load average before warmup/timed runs, peak across rounds, and after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LoadTracker {
pub(crate) before: Option<f64>,
pub(crate) peak: Option<f64>,
pub(crate) after: Option<f64>,
}
rt::shown_piece!(LoadTracker);
impl std::fmt::Display for LoadTracker {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "LoadTracker {{ before: {}, peak: {}, after: {} }}", rt::Shown(&self.before), rt::Shown(&self.peak), rt::Shown(&self.after))
}
}

pub(crate) fn load_tracker_new(initial: Option<f64>) -> LoadTracker {
let clean: Option<f64> = match initial {
Some(v) if v.is_finite() && v >= 0.0 => Some(v),
_ => None,
};
LoadTracker { before: clean, peak: clean, after: clean }
}

pub(crate) fn load_tracker_record(t: &mut LoadTracker, sample: Option<f64>) {
let Some(v) = sample else {
return;
};
if !v.is_finite() || v < 0.0 {
return;
}
match t.before {
None => { t.before = Some(v); },
Some(bf) => if !bf.is_finite() || bf < 0.0 {
t.before = Some(v);
},
}
t.after = Some(v);
match t.peak {
None => { t.peak = Some(v); },
Some(pk) => if !pk.is_finite() || pk < 0.0 || v > pk {
t.peak = Some(v);
},
}
}

pub(crate) fn load_threshold_decimals(limit: f64) -> u8 {
if limit > 0.0 && limit < 0.01 {
4
} else {
2
}
}

pub(crate) fn fmt_load_threshold(limit: f64) -> Str {
fmt_f64(limit, load_threshold_decimals(limit))
}

/// Format an observed load that failed `cur <= limit` alongside `limit` at a shared decimal width,
/// widening from `load_threshold_decimals(limit)` until the strings differ (so monotone rounding
/// keeps finite `cur` strictly above `limit`), falling back to shortest round-trip decimals past
/// 18 fractional digits.
pub(crate) fn fmt_load_exceeded(cur: f64, limit: f64) -> (Str, Str) {
let mut dec: u8 = load_threshold_decimals(limit);
let lim_norm: f64 = if limit == 0.0 {
0.0
} else {
limit
};
if !cur.is_finite() {
return (fmt_f64(cur, dec), fmt_f64(lim_norm, dec));
}
let mut cur_s: Str = fmt_f64(cur, dec);
let mut lim_s: Str = fmt_f64(lim_norm, dec);
while cur_s == lim_s && dec < 18 {
dec += 1;
cur_s = fmt_f64(cur, dec);
lim_s = fmt_f64(lim_norm, dec);
}
if cur_s == lim_s {
return (rt::text(&[&cur]), rt::text(&[&lim_norm]));
}
(cur_s, lim_s)
}

pub(crate) fn check_max_load_phase(load_1m: Option<f64>, max_load: Option<f64>, phase: &str) -> Result<(), SuiteError> {
let Some(limit) = max_load else {
return Ok(());
};
if !limit.is_finite() || limit < 0.0 {
return Err(SuiteError::LoadTooHigh(Str::lit("--max-load must be a non-negative finite number")));
}
let suffix_own__;
let suffix: &str = if !phase.is_empty() {
suffix_own__ = rt::text(&[&" (", &phase, &")"]);
&*suffix_own__
} else {
""
};
match load_1m {
Some(cur) => {
if !cur.is_finite() || cur > limit {
let (cur_s, lim_s) = fmt_load_exceeded(cur, limit);
Err(SuiteError::LoadTooHigh(rt::text(&[&"host 1-minute load average ", &cur_s, &" exceeds --max-load ", &lim_s, &suffix])))
} else {
Ok(())
}
},
None => Err(SuiteError::LoadTooHigh(rt::text(&[&"unable to read host 1-minute load average on this platform (--max-load ", &fmt_load_threshold(limit), &")", &suffix]))),
}
}

/// Runs the complete benchmark lifecycle: path validation, optional epoch lock and load gate,
/// binary inspection, untimed parity preflight (BLAKE3 default or SHA-256 via `--verify-hash`), interleaved warmup, scheduled timed rounds
/// (with optional Linux hardware PMU counters), statistical synthesis, and exit-code determination
/// (`0` all clean, `1` parity mismatch or failed regression gate, `2` input/preflight gate failure).
pub(crate) fn execute_suite(opts: &BenchOptions) -> Result<(SuiteReport, u8), SuiteError> {
if opts.pin_cpu.is_some() && !cfg!(target_os = "linux") {
return Err(SuiteError::Unsupported(Str::lit("--pin is only supported on Linux")));
}
if let Err(message) = validate_paths_up_front(opts) {
return Err(SuiteError::InvalidPath(message));
}
// Read the baseline before acquiring the lock or spawning: a bad --compare path is a
// command-line error and should cost no lock epoch or benchmark time.
let mut baseline_path: Option<Str> = None;
let mut baseline_rows: Vec<BaselineRow> = Vec::new();
if let Some(path) = opts.compare.clone() {
let doc: BaselineDoc = match load_baseline(&path.clone()) {
Ok(d) => d,
Err(message) => return Err(SuiteError::InvalidBaseline(message)),
};
baseline_path = Some(path);
baseline_rows = doc.results;
}
let ingested: Option<IngestBundle> = match opts.ingest_jsonl.clone() {
None => None,
Some(ip) => {
let b: IngestBundle = match load_ingest_jsonl(&ip, opts.hw_mux, &opts.ingest_names) {
Ok(v) => v,
Err(message) => return Err(SuiteError::InvalidIngest(message)),
};
if opts.ingest_bins.len() > b.groups.len() {
return Err(SuiteError::InvalidIngest(rt::text(&[&"more --bin paths (", &(opts.ingest_bins.len() as u64), &") than ingested commands (", &(b.groups.len() as u64), &")"])));
}
if opts.coded_bytes.len() > b.groups.len() {
return Err(SuiteError::InvalidIngest(rt::text(&[&"more --coded-bytes values (", &(opts.coded_bytes.len() as u64), &") than ingested commands (", &(b.groups.len() as u64), &")"])));
}
Some(b)
},
};
let mut lease: SuiteLock = match acquire_suite_lock(resolve_lock_dir(&opts.lock), EpochLockConfig { stale_after_ns: 600_000_000_000 }) {
Ok(l) => l,
Err(e) => return Err(e),
};
let res: Result<(SuiteReport, u8), SuiteError> = match ingested {
Some(bundle) => execute_suite_ingest_locked(opts, bundle, baseline_path, &baseline_rows, &mut lease),
None => execute_suite_locked(opts, baseline_path, &baseline_rows, &mut lease),
};
match &res {
Ok(pair) => match release_suite_lock(lease) {
Ok(()) => Ok(pair.clone()),
Err(e) => Err(e),
},
Err(e) => {
release_suite_lock_quiet(lease);
Err(e.clone())
},
}
}

pub(crate) fn execute_suite_locked(opts: &BenchOptions, baseline_path: Option<Str>, baseline_rows: &Vec<BaselineRow>, lease: &mut SuiteLock) -> Result<(SuiteReport, u8), SuiteError> {
let locked: bool = !matches!(lease.lock, None);
let num_cmds: u64 = opts.commands.len() as u64;
let runs: u64 = effective_runs(opts);
let do_verify: bool = verify_active(opts.verify, num_cmds);
let is_sorted: bool = matches!(opts.verify_order, VerifyOrder::SortedLines);
let is_win: bool = false;
let stdin_path_own__;
let stdin_path: &str = match opts.stdin_file.as_deref() {
Some(v) => v,
None => {
stdin_path_own__ = ({
Str::lit("/dev/null")
});
&*stdin_path_own__
}
};
let inherited: Vec<Str> = {
rt::sys::inherited_env()
};
let os_tag: u8 = target_os() as u8;
let envp: Vec<Str> = {
merge_env(&inherited, &opts.env_vars)
};
let path_env: Str = {
rt::sys::env::var("PATH").unwrap_or_else(|| Str::lit("/usr/local/bin:/usr/bin:/bin"))
};
let child_path_env: Str = {
env_path_from_for(&envp, &path_env, os_tag)
};
let inspect_path: Str = if matches!(opts.shell, ShellMode::Direct) {
path_env.clone()
} else {
child_path_env.clone()
};
let base_host: HostInfo = detect_host_info();
let load_before: Option<f64> = rt::perf::host_loadavg_1m();
if let Err(e) = check_max_load_phase(load_before, opts.max_load, "before run") {
return Err(e);
}
let stat_before: Option<ProcStatCpu> = {
read_proc_stat_cpu()
};
let mut load_tr: LoadTracker = load_tracker_new(load_before);
let mut suite_notes: Vec<Str> = Vec::new();
if !opts.hw && matches!(opts.hw_mux, HwMuxMode::Strict) {
suite_notes.push(Str::lit("--strict-hw-mux has no effect on live runs without --hw"));
}
let chosen_seed: Option<u64> = choose_random_seed(opts);
let timed_stdout: StdoutMode = match opts.output {
OutputMode::Null => StdoutMode::DevNull,
OutputMode::Pipe => StdoutMode::Pipe,
};
let is_unix_direct: bool = matches!(opts.shell, ShellMode::Direct);
let mut exec_paths: Vec<Str> = Vec::with_capacity(num_cmds as usize);
for i in 0..num_cmds {
let prog: Str = opts.commands[i as usize].argv[0].clone();
if is_unix_direct {
match resolve_unix_exec_path(&prog, &path_env) {
Ok(p) => exec_paths.push(p),
Err(e) => return Err(SuiteError::InvalidPath(rt::text(&[&"failed to resolve executable '", &prog, &"' from PATH: ", &e]))),
}
} else {
exec_paths.push(prog);
}
}
let unknown_shell: bool = match &opts.shell {
ShellMode::Direct => false,
ShellMode::Shell(program) => !is_known_shell_name(&basename_of(program)),
};
let mut binaries: Vec<Option<BinaryMeta>> = Vec::with_capacity(num_cmds as usize);
let mut bin_targets: Vec<Option<BinaryTarget>> = Vec::with_capacity(num_cmds as usize);
for i in 0..num_cmds {
if unknown_shell && matches!(opts.commands[i as usize].bin_override, None) {
binaries.push(None);
bin_targets.push(None);
continue;
}
let resolved_exec: Option<Str> = if is_unix_direct {
Some(exec_paths[i as usize].clone())
} else {
None
};
match inspect_command_binary(&opts.commands[i as usize], &resolved_exec, &opts.cwd, &inspect_path) {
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
}
let scan_env: Option<Vec<Str>> = if !opts.env_vars.is_empty() {
Some(rt::clone_vec(&envp))
} else {
None
};
match apply_isa_scan(&mut binaries, &bin_targets, opts.isa_mode, opts.isa_deps, &path_env, &opts.cwd, &scan_env) {
Ok(isa_notes) => { for note in isa_notes.iter() {
suite_notes.push(rt::owned(&note));
} },
Err(e) => return Err(e),
}
for i in 0..num_cmds {
if let Some(bm) = &binaries[i as usize] && is_unverified_isa_note(&bm.isa_note) {
bin_targets[i as usize] = None;
}
}
let pin_guard: CpuPinGuard = match acquire_cpu_pin(opts.pin_cpu) {
Ok(g) => g,
Err(e) => return Err(e),
};
let mut pin_guard_scope = Scoped::new(pin_guard, release_cpu_pin);
let pin_guard = &mut *pin_guard_scope;
let mut parities: Vec<ParityRecord> = Vec::with_capacity(num_cmds as usize);
let mut disqualified: Vec<bool> = vec![false; num_cmds as usize];
if do_verify {
let mut captures: Vec<RawParityCapture> = Vec::with_capacity(num_cmds as usize);
for i in 0..num_cmds {
let rc: Option<IsaRecheck> = build_isa_recheck(opts.isa_mode, &binaries[i as usize], &bin_targets[i as usize], is_unix_direct, &exec_paths[i as usize], &inspect_path);
let mut drifted: Option<Str> = None;
let cap: RawParityCapture = match run_parity_capture(&opts.commands[i as usize], &exec_paths[i as usize], opts.verify_order, opts.verify_hash, stdin_path, &opts.cwd, &envp, &path_env, &opts.shell, &rc, &mut drifted) {
Ok(c) => c,
Err(e) => return Err(e),
};
if let Some(msg) = &drifted {
mark_isa_unverified_before_exec(&mut binaries, &mut bin_targets, &mut suite_notes, i, msg);
}
if i == 0 && cap.exit_code != 0 && !opts.ignore_failure {
return Err(SuiteError::CommandFailed(rt::text(&[&"baseline command '", &opts.commands[0].label, &"' failed with exit ", &fmt_exit_code(cap.exit_code), &" (pass -i/--ignore-failure if non-zero exit is expected)"])));
}
if let Err(e) = suite_lock_renew_if_due(lease) {
return Err(e);
}
captures.push(cap);
}
let base_cap: RawParityCapture = captures[0];
let base_hex: Str = rt::enc::hex_32(base_cap.digest);
let base_label: &str = if num_cmds >= 2 {
"BASELINE"
} else {
"PASS"
};
parities.push(ParityRecord { checked: true, status: rt::owned(&base_label), matches_baseline: true, exit_code: base_cap.exit_code, stdout_bytes: base_cap.stdout_bytes, stdout_blake3: parity_blake3_field(opts.verify_hash, &base_hex), sorted: is_sorted, reason: Str::new(), parity_hash: Some(parity_hash_name(opts.verify_hash)), digest: Some(base_hex) });
for i in 1..num_cmds {
let rec: ParityRecord = judge_candidate_parity_with(base_cap, captures[i as usize], opts.verify_order, opts.verify_hash);
if !rec.matches_baseline {
disqualified[i as usize] = true;
}
parities.push(rec);
}
} else {
for _ in 0..num_cmds {
parities.push(ParityRecord { checked: false, status: Str::lit("SKIPPED"), matches_baseline: true, exit_code: 0, stdout_bytes: 0, stdout_blake3: Str::new(), sorted: is_sorted, reason: Str::new(), parity_hash: None, digest: None });
}
}
// Interleaved warmup rounds so cache warmth is symmetric across all commands.
{
let no_hw: HwCounters = rt::HwCounters::none();
let mut no_hw_scope = Scoped::new(no_hw, rt::HwCounters::close);
let no_hw = &mut *no_hw_scope;
for w in 0..opts.warmup {
for i in 0..num_cmds {
let c_idx: u64 = if (w & 1) == 0 {
i
} else {
num_cmds - 1 - i
};
let rc: Option<IsaRecheck> = build_isa_recheck(opts.isa_mode, &binaries[c_idx as usize], &bin_targets[c_idx as usize], is_unix_direct, &exec_paths[c_idx as usize], &inspect_path);
let mut drifted: Option<Str> = None;
let samp: Sample = match run_timed_once(&opts.commands[c_idx as usize], &exec_paths[c_idx as usize], 0, w, stdin_path, timed_stdout, &opts.cwd, &envp, &path_env, &opts.shell, no_hw, false, &rc, &mut drifted) {
Ok(r) => r.sample,
Err(e) => return Err(e),
};
if let Some(msg) = &drifted {
mark_isa_unverified_before_exec(&mut binaries, &mut bin_targets, &mut suite_notes, c_idx, msg);
}
if samp.exit_code != 0 && !opts.ignore_failure && !disqualified[c_idx as usize] {
return Err(SuiteError::CommandFailed(rt::text(&[&"command '", &opts.commands[c_idx as usize].label, &"' failed during warmup with exit ", &fmt_exit_code(samp.exit_code), &" (pass -i/--ignore-failure to ignore)"])));
}
if let Err(e) = suite_lock_renew_if_due(lease) {
return Err(e);
}
}
}
}
let min_time_ns: u64 = min_time_to_ns(opts.min_time_s);
let max_runs: u64 = effective_max_runs(num_cmds, runs, opts.max_runs);
let sched_seed: u64 = chosen_seed.unwrap_or(DEFAULT_RANDOM_SEED);
let mut collected: Vec<Vec<Sample>> = Vec::with_capacity(num_cmds as usize);
for _ in 0..num_cmds {
collected.push(Vec::with_capacity(runs as usize));
}
let mut clamped_floors: Vec<u64> = vec![0; num_cmds as usize];
let mut completed_runs: u64 = 0;
let mut live_hw_mux_min_pct: Option<f64> = None;
{
let hw: HwCounters = if opts.hw {
rt::HwCounters::open_profile_core()
} else {
rt::HwCounters::none()
};
let mut hw_scope = Scoped::new(hw, rt::HwCounters::close);
let hw = &mut *hw_scope;
let hw_active: bool = opts.hw && rt::HwCounters::available(hw);
if opts.hw && !hw_active {
let hw_msg: &str = if cfg!(target_os = "linux") {
"hardware PMU counters unavailable (perf_event_open refused or unsupported; check /proc/sys/kernel/perf_event_paranoid)"
} else {
"hardware PMU counters for child processes require Linux (perf_event_open)"
};
if matches!(opts.hw_mux, HwMuxMode::Strict) {
return Err(SuiteError::HwMuxFailed(rt::text(&[&"--strict-hw-mux: ", &hw_msg])));
}
suite_notes.push(rt::text(&[&"--hw: ", &hw_msg]));
}
let mut last_cmd: Option<u64> = None;
if min_time_ns == 0 {
let schedule: Vec<ScheduleSlot> = build_schedule(num_cmds, runs, opts.order, sched_seed);
let mut slots_in_round: u64 = 0;
let mut rounds_checked: u64 = 0;
for seq in 0..schedule.len() as u64 {
let slot: ScheduleSlot = schedule[seq as usize];
let c_idx: u64 = slot.cmd_index;
let rc: Option<IsaRecheck> = build_isa_recheck(opts.isa_mode, &binaries[c_idx as usize], &bin_targets[c_idx as usize], is_unix_direct, &exec_paths[c_idx as usize], &inspect_path);
let mut drifted: Option<Str> = None;
let run: TimedRun = match run_timed_once(&opts.commands[c_idx as usize], &exec_paths[c_idx as usize], slot.round, seq, stdin_path, timed_stdout, &opts.cwd, &envp, &path_env, &opts.shell, hw, hw_active, &rc, &mut drifted) {
Ok(r) => r,
Err(e) => return Err(e),
};
if let Some(msg) = &drifted {
mark_isa_unverified_before_exec(&mut binaries, &mut bin_targets, &mut suite_notes, c_idx, msg);
}
if run.sample.exit_code != 0 && !opts.ignore_failure && !disqualified[c_idx as usize] {
return Err(SuiteError::CommandFailed(rt::text(&[&"command '", &opts.commands[c_idx as usize].label, &"' failed on run ", &(slot.round + 1), &" with exit ", &fmt_exit_code(run.sample.exit_code), &" (pass -i/--ignore-failure to ignore)"])));
}
if let Err(e) = check_live_hw_sample(&opts.commands[c_idx as usize].label, slot.round, seq, hw_active, &run.sample, opts.hw_mux, &mut live_hw_mux_min_pct) {
return Err(e);
}
if run.rss_floor_bytes > clamped_floors[c_idx as usize] {
clamped_floors[c_idx as usize] = run.rss_floor_bytes;
}
collected[c_idx as usize].push(Sample { predecessor: last_cmd, ..run.sample });
last_cmd = Some(c_idx);
if let Err(e) = suite_lock_renew_if_due(lease) {
return Err(e);
}
slots_in_round += 1;
if slots_in_round == num_cmds {
slots_in_round = 0;
rounds_checked += 1;
let load_mid: Option<f64> = rt::perf::host_loadavg_1m();
load_tracker_record(&mut load_tr, load_mid);
if let Err(e) = check_max_load_phase(load_mid, opts.max_load, &rt::text(&[&"after round ", &rounds_checked])) {
return Err(e);
}
}
}
completed_runs = runs;
} else {
let mut rng: Rng = rt::rand::seeded(sched_seed);
let mut perm: Vec<u64> = Vec::with_capacity(num_cmds as usize);
for c in 0..num_cmds {
perm.push(c);
}
let mut seq: u64 = 0;
let budget_start: u64 = now_ns();
loop {
let now: u64 = now_ns();
let elapsed_ns: u64 = if now >= budget_start {
now - budget_start
} else {
0
};
if !should_continue_rounds(completed_runs, runs, max_runs, elapsed_ns, min_time_ns) {
break;
}
fill_round_order(num_cmds, completed_runs, opts.order, &mut perm, &mut rng);
for step in 0..num_cmds {
let c_idx: u64 = perm[step as usize];
let rc: Option<IsaRecheck> = build_isa_recheck(opts.isa_mode, &binaries[c_idx as usize], &bin_targets[c_idx as usize], is_unix_direct, &exec_paths[c_idx as usize], &inspect_path);
let mut drifted: Option<Str> = None;
let run: TimedRun = match run_timed_once(&opts.commands[c_idx as usize], &exec_paths[c_idx as usize], completed_runs, seq, stdin_path, timed_stdout, &opts.cwd, &envp, &path_env, &opts.shell, hw, hw_active, &rc, &mut drifted) {
Ok(r) => r,
Err(e) => return Err(e),
};
if let Some(msg) = &drifted {
mark_isa_unverified_before_exec(&mut binaries, &mut bin_targets, &mut suite_notes, c_idx, msg);
}
if run.sample.exit_code != 0 && !opts.ignore_failure && !disqualified[c_idx as usize] {
return Err(SuiteError::CommandFailed(rt::text(&[&"command '", &opts.commands[c_idx as usize].label, &"' failed on run ", &(completed_runs + 1), &" with exit ", &fmt_exit_code(run.sample.exit_code), &" (pass -i/--ignore-failure to ignore)"])));
}
if let Err(e) = check_live_hw_sample(&opts.commands[c_idx as usize].label, completed_runs, seq, hw_active, &run.sample, opts.hw_mux, &mut live_hw_mux_min_pct) {
return Err(e);
}
if run.rss_floor_bytes > clamped_floors[c_idx as usize] {
clamped_floors[c_idx as usize] = run.rss_floor_bytes;
}
collected[c_idx as usize].push(Sample { predecessor: last_cmd, ..run.sample });
last_cmd = Some(c_idx);
seq += 1;
if let Err(e) = suite_lock_renew_if_due(lease) {
return Err(e);
}
}
completed_runs += 1;
let load_mid: Option<f64> = rt::perf::host_loadavg_1m();
load_tracker_record(&mut load_tr, load_mid);
if let Err(e) = check_max_load_phase(load_mid, opts.max_load, &rt::text(&[&"after round ", &completed_runs])) {
return Err(e);
}
}
}
}
// On Linux, any command whose wait4 ru_maxrss stayed at or below bbench's own peak RSS is
// probed once untimed under PTRACE_O_TRACEEXIT so timed brackets pay zero ptrace overhead.
let mut rss_floors: Vec<Option<u64>> = vec![None; num_cmds as usize];
let mut rss_probe_counts: Vec<u64> = vec![0; num_cmds as usize];
let mut rss_methods: Vec<Str> = Vec::with_capacity(num_cmds as usize);
for _ in 0..num_cmds {
rss_methods.push(Str::lit("none"));
}
let mut ptrace_denied: bool = false;
let mut max_unprobed_floor: u64 = 0;
for i in 0..num_cmds {
let raw_nz: u64 = count_nonzero_rss(&collected[i as usize]);
if clamped_floors[i as usize] == 0 {
rss_probe_counts[i as usize] = raw_nz;
rss_methods[i as usize] = if raw_nz > 0 {
{
Str::lit("wait4")
}
} else {
Str::lit("none")
};
continue;
}
let probe: RssProbeResult = if ptrace_denied {
RssProbeResult::Denied
} else {
let rc: Option<IsaRecheck> = build_isa_recheck(opts.isa_mode, &binaries[i as usize], &bin_targets[i as usize], is_unix_direct, &exec_paths[i as usize], &inspect_path);
let mut drifted: Option<Str> = None;
let p: RssProbeResult = match run_linux_rss_probe(&opts.commands[i as usize], &exec_paths[i as usize], stdin_path, &opts.cwd, &envp, &path_env, &opts.shell, &rc, &mut drifted) {
Ok(r) => r,
Err(e) => return Err(e),
};
if let Some(msg) = &drifted {
mark_isa_unverified_before_exec(&mut binaries, &mut bin_targets, &mut suite_notes, i, msg);
}
if let Err(e) = suite_lock_renew_if_due(lease) {
return Err(e);
}
p
};
match probe {
RssProbeResult::Measured(bytes) => {
fill_floored_rss(&mut collected[i as usize], bytes);
if raw_nz == 0 {
rss_probe_counts[i as usize] = 1;
rss_methods[i as usize] = Str::lit("ptrace_vmhwm");
} else {
rss_probe_counts[i as usize] = raw_nz + 1;
rss_methods[i as usize] = Str::lit("mixed");
}
},
RssProbeResult::Denied | RssProbeResult::Unavailable => {
if matches!(probe, RssProbeResult::Denied) {
ptrace_denied = true;
}
rss_floors[i as usize] = Some(clamped_floors[i as usize]);
if raw_nz > 0 {
rss_probe_counts[i as usize] = raw_nz;
rss_methods[i as usize] = {
Str::lit("wait4")
};
} else {
rss_probe_counts[i as usize] = 0;
rss_methods[i as usize] = Str::lit("floored");
}
if clamped_floors[i as usize] > max_unprobed_floor {
max_unprobed_floor = clamped_floors[i as usize];
}
},
}
}
if max_unprobed_floor > 0 {
suite_notes.push(rt::text(&[&"Peak RSS: Linux wait4 ru_maxrss stayed at or below hbench's own peak RSS (", &fmt_bytes_iec(max_unprobed_floor), &") and ptrace probing was unavailable; affected rows show <= <floor> (0 in JSON)"]));
}
let load_after: Option<f64> = rt::perf::host_loadavg_1m();
let stat_after: Option<ProcStatCpu> = {
read_proc_stat_cpu()
};
load_tracker_record(&mut load_tr, load_after);
if let Err(e) = check_max_load_phase(load_after, opts.max_load, "after run") {
return Err(e);
}
let host: HostInfo = HostInfo { load_1m: load_tr.before, loadavg_before_1m: load_tr.before, loadavg_peak_1m: load_tr.peak, loadavg_after_1m: load_tr.after, steal_pct: compute_steal_pct(stat_before, stat_after), ..base_host };
if let Some(pk) = load_tr.peak && pk > HIGH_LOAD_WARN_THRESHOLD {
suite_notes.push(rt::text(&[&"high host load: peak 1-minute load average was ", &fmt_f64(pk, 2), &" (> 1.0); timings may be noisy"]));
}
// Internal invariant guard (reuses SuiteError.Process because SuiteError has no dedicated
// internal-error variant). Other per-arm vectors are filled to num_cmds or already indexed above.
if parities.len() as u64 != num_cmds || binaries.len() as u64 != num_cmds {
return Err(SuiteError::Process(rt::text(&[&"internal invariant: live arm metadata length mismatch (expected ", &num_cmds, &": parities=", &(parities.len() as u64), &", binaries=", &(binaries.len() as u64), &")"])));
}
let mut arms: Vec<ArmCapture> = Vec::with_capacity(num_cmds as usize);
for step in 0..num_cmds {
let i: u64 = num_cmds - 1 - step;
let (Some(parity), Some(binary), Some(samples), Some(rss_method)) = (parities.pop(), binaries.pop(), collected.pop(), rss_methods.pop()) else {
return Err(SuiteError::Process(rt::text(&[&"internal invariant: live arm metadata truncated at index ", &i])));
};
arms.push(ArmCapture { name: opts.commands[i as usize].label.clone(), raw_cmd: opts.commands[i as usize].raw.clone(), parity, disqualified: disqualified[i as usize], binary, samples, rss_floor: rss_floors[i as usize], rss_probe_count: Some(rss_probe_counts[i as usize]), rss_method: Some(rss_method), input_bytes: opts.input_bytes, coded_bytes: if i < opts.coded_bytes.len() as u64 {
Some(opts.coded_bytes[i as usize])
} else {
None
} });
}
arms.reverse();
let meta: SuiteReportMeta = SuiteReportMeta { host, warmup: opts.warmup, completed_runs, order_text: order_label(opts.order), seed: chosen_seed, shell_text: shell_label(&opts.shell), verify: if do_verify {
VerifySwitch::On
} else {
VerifySwitch::Off
}, verify_sort: opts.verify_order, verify_hash: opts.verify_hash, ignore_failure: opts.ignore_failure, locked, origin: RunOrigin::Live, hw_mux_min_pct: live_hw_mux_min_pct, suite_notes, arms, baseline_path, baseline_rows: rt::clone_vec(baseline_rows) };
Ok(build_suite_report(opts, &meta))
}
