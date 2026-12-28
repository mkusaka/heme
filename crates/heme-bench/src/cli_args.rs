//! `apps/bbench/cli_args.blood`.
use crate::*;

pub(crate) const AFTER_HELP: &str = "Examples:\n  hbench -n blood './bgrep -c fn compiler' -n ripgrep 'rg -c fn compiler'\n  hbench --verify-sort -n bfd './bfd .blood compiler' -n fd 'fd .blood compiler'\n  hbench --hw --max-load 0.5 --lock -- './tool-a' './tool-b'\n  hbench --shell sh --markdown bench.md --json bench.json 'gzip -c data > /dev/null' 'zstd -c data > /dev/null'";

pub(crate) const LOCK_DEFAULT_SENTINEL: &str = "default";

/// A semantic usage error (exit code 2). `--help` / `--version` and every parse refusal already
/// travel as the `cli.Usage` std.cli produced, so `main` matches one `cli.UsageKind` instead of a
/// local fault enum that mirrors it.
pub(crate) fn usage_error(msg: Str) -> heme_cli::Usage {
heme_cli::refuse(msg)
}

#[derive(Debug)]
pub(crate) struct Cli {
pub warmup: u64,
pub runs: Option<u64>,
pub min_runs: u64,
pub max_runs: Option<u64>,
pub min_time: Option<f64>,
pub output: Str,
pub order: Str,
pub seed: Option<u64>,
pub prepare: Vec<Str>,
pub cleanup: Vec<Str>,
pub name: Vec<Str>,
pub command_name: Vec<Str>,
pub shell: Option<Str>,
pub no_shell: heme_cli::Toggle,
pub env: Vec<Str>,
pub stdin: Option<Str>,
pub cwd: Option<Str>,
pub ignore_failure: heme_cli::Toggle,
pub verify: heme_cli::Toggle,
pub verify_sort: heme_cli::Toggle,
pub verify_hash: Str,
pub bin: Vec<Str>,
pub pin: Option<u64>,
pub check_isa: heme_cli::Toggle,
pub forbid_avx512: heme_cli::Toggle,
pub no_isa_deps: heme_cli::Toggle,
pub tier: Option<Str>,
pub cpu_target: Option<Str>,
pub caveat: Vec<Str>,
pub bytes: Option<u64>,
pub coded_bytes: Vec<u64>,
pub ingest_jsonl: Option<Str>,
pub strict_hw_mux: heme_cli::Toggle,
pub json: Option<Str>,
pub export_json: Option<Str>,
pub markdown: Option<Str>,
pub export_markdown: Option<Str>,
pub compare: Option<Str>,
pub fail_on_regression: Option<f64>,
pub hw: heme_cli::Toggle,
pub max_load: Option<f64>,
pub lock: Option<Str>,
pub color: ColorMode,
pub quiet: heme_cli::Toggle,
pub commands: Vec<Str>,
}

pub(crate) fn str_has_nul(s: &str) -> bool {
rt::text::find_byte_in(s, 0, s.len() as u64, 0) < s.len() as u64
}

/// Splits a command line into `argv` tokens using POSIX shell-like quoting (`'...'`, `"..."`, `\`).
pub(crate) fn split_argv_posix(raw: &str) -> Result<Vec<Str>, Str> {
let mut out: Vec<Str> = Vec::new();
let mut cur: Bytes = Bytes::new();
let mut in_tok: bool = false;
let mut q: u8 = 0;
let mut i: u64 = 0;
while i < raw.len() as u64 {
let b: u8 = raw.as_bytes()[i as usize];
if q == 0 {
if b == b' ' || b == b'\t' || b == b'\n' || b == b'\r' {
if in_tok {
out.push(rt::text::from_utf8_lossy(&cur));
cur.clear();
in_tok = false;
}
} else if b == b'\'' || b == b'"' {
q = b;
in_tok = true;
} else if b == b'\\' {
if i + 1 >= raw.len() as u64 {
return Err(rt::text(&[&"trailing backslash in command: ", &raw]));
}
i += 1;
rt::push_byte(&mut cur, raw.as_bytes()[i as usize]);
in_tok = true;
} else {
rt::push_byte(&mut cur, b);
in_tok = true;
}
} else if q == b'\'' {
if b == b'\'' {
q = 0;
} else {
rt::push_byte(&mut cur, b);
}
} else if b == b'"' {
q = 0;
} else if b == b'\\' && i + 1 < raw.len() as u64 {
let nx: u8 = raw.as_bytes()[(i + 1) as usize];
if nx == b'"' || nx == b'\\' || nx == b'$' || nx == b'`' {
i += 1;
rt::push_byte(&mut cur, nx);
} else {
rt::push_byte(&mut cur, b);
}
} else {
rt::push_byte(&mut cur, b);
}
i += 1;
}
if q != 0 {
return Err(rt::text(&[&"unterminated quote in command: ", &raw]));
}
if in_tok {
out.push(rt::text::from_utf8_lossy(&cur));
}
if out.is_empty() {
Err(Str::lit("command cannot be empty"))
} else {
Ok(out)
}
}

/// Splits a command line into `argv` tokens using Win32 `CommandLineToArgvW` quoting rules:
/// backslashes are literal unless immediately preceding `"` (`2n` backslashes + `"` emits `n`
/// backslashes and toggles quoting; `2n+1` backslashes + `"` emits `n` backslashes and a
/// literal `"`). Single quotes are ordinary characters so Windows paths keep them verbatim.
pub(crate) fn split_argv_win(raw: &str) -> Result<Vec<Str>, Str> {
let mut out: Vec<Str> = Vec::new();
let mut cur: Bytes = Bytes::new();
let mut in_tok: bool = false;
let mut in_quote: bool = false;
let mut i: u64 = 0;
while i < raw.len() as u64 {
let b: u8 = raw.as_bytes()[i as usize];
if !in_quote && (b == b' ' || b == b'\t' || b == b'\n' || b == b'\r') {
if in_tok {
out.push(rt::text::from_utf8_lossy(&cur));
cur.clear();
in_tok = false;
}
i += 1;
} else if b == b'\\' {
let mut slashes: u64 = 0;
while i < raw.len() as u64 && raw.as_bytes()[i as usize] == b'\\' {
slashes += 1;
i += 1;
}
in_tok = true;
if i < raw.len() as u64 && raw.as_bytes()[i as usize] == b'"' {
for _k in 0..(slashes / 2) {
rt::push_byte(&mut cur, b'\\');
}
if slashes % 2 == 1 {
rt::push_byte(&mut cur, b'"');
} else {
in_quote = !in_quote;
}
i += 1;
} else {
for _k in 0..slashes {
rt::push_byte(&mut cur, b'\\');
}
}
} else if b == b'"' {
in_quote = !in_quote;
in_tok = true;
i += 1;
} else {
rt::push_byte(&mut cur, b);
in_tok = true;
i += 1;
}
}
if in_quote {
return Err(rt::text(&[&"unterminated quote in command: ", &raw]));
}
if in_tok {
out.push(rt::text::from_utf8_lossy(&cur));
}
if out.is_empty() {
Err(Str::lit("command cannot be empty"))
} else {
Ok(out)
}
}

/// Splits a command line into `argv` tokens without invoking a shell using `flavor`'s quoting rules.
pub(crate) fn split_argv_for(raw: &str, flavor: PathFlavor) -> Result<Vec<Str>, Str> {
if str_has_nul(raw) {
return Err(Str::lit("command contains an embedded NUL byte"));
}
match flavor {
PathFlavor::Windows => split_argv_win(raw),
PathFlavor::Posix => split_argv_posix(raw),
}
}

/// Splits a command line into `argv` tokens without invoking a shell using the host OS quoting rules.
pub(crate) fn split_argv(raw: &str) -> Result<Vec<Str>, Str> {
split_argv_for(raw, rt::path::host_flavor())
}

/// Detects unquoted shell operators so direct-mode `ENOENT` failures can hint `--shell sh`.
pub(crate) fn has_unquoted_shell_meta(raw: &str) -> bool {
let mut q: u8 = 0;
let mut i: u64 = 0;
while i < raw.len() as u64 {
let b: u8 = raw.as_bytes()[i as usize];
if q == 0 {
if b == b'\'' || b == b'"' {
q = b;
} else if b == b'\\' {
i += 1;
} else if b == b'|' || b == b';' || b == b'&' || b == b'>' || b == b'<' || b == b'`' {
return true;
} else if b == b'$' && i + 1 < raw.len() as u64 && raw.as_bytes()[(i + 1) as usize] == b'(' {
return true;
}
} else if b == q {
q = 0;
} else if q == b'"' && b == b'\\' {
i += 1;
}
i += 1;
}
false
}

pub(crate) fn command_argv_for(raw: &str, shell: &ShellMode) -> Result<Vec<Str>, Str> {
if str_has_nul(raw) {
return Err(Str::lit("command contains an embedded NUL byte"));
}
match shell {
ShellMode::Direct => split_argv(raw),
ShellMode::Shell(program) => {
if raw.trim_ascii().is_empty() {
Err(Str::lit("command cannot be empty"))
} else {
Ok(vec![rt::owned(&program), Str::lit("-c"), rt::owned(&raw)])
}
},
}
}

pub fn parse_verify_hash(text: &str) -> Result<ParityHash, heme_cli::Usage> {
if text == "blake3" || text == "BLAKE3" {
Ok(ParityHash::Blake3)
} else if text == "sha256" || text == "SHA256" || text == "sha-256" || text == "SHA-256" {
Ok(ParityHash::Sha256)
} else {
Err(usage_error(rt::text(&[&"invalid --verify-hash '", &text, &"': expected blake3 or sha256"])))
}
}

pub fn parse_tier(text: &str) -> Result<BenchTier, heme_cli::Usage> {
if text == "strict-1to1" {
Ok(BenchTier::Strict1To1)
} else if text == "idiomatic-safe" {
Ok(BenchTier::IdiomaticSafe)
} else if text == "unchecked" {
Ok(BenchTier::Unchecked)
} else {
Err(usage_error(rt::text(&[&"invalid --tier '", &text, &"': expected strict-1to1, idiomatic-safe, or unchecked"])))
}
}

pub(crate) fn parse_output(text: &str) -> Result<OutputMode, heme_cli::Usage> {
if text == "null" {
Ok(OutputMode::Null)
} else if text == "pipe" {
Ok(OutputMode::Pipe)
} else {
Err(usage_error(rt::text(&[&"invalid --output '", &text, &"': expected null or pipe"])))
}
}

pub(crate) fn parse_order_for(text: &str, num_cmds: u64) -> Result<Order, heme_cli::Usage> {
if text == "auto" {
if num_cmds >= 3 {
Ok(Order::Random)
} else {
Ok(Order::Abba)
}
} else if text == "abba" || text == "ABBA" {
Ok(Order::Abba)
} else if text == "balanced" || text == "latin" {
Ok(Order::Balanced)
} else if text == "sequential" || text == "seq" {
Ok(Order::Sequential)
} else if text == "random" || text == "rand" || text == "shuffle" {
Ok(Order::Random)
} else {
Err(usage_error(rt::text(&[&"invalid --order '", &text, &"': expected auto, abba, balanced, sequential, or random"])))
}
}

pub(crate) fn resolve_shell_mode(m: &heme_cli::Matches, c: &Cli) -> Result<ShellMode, heme_cli::Usage> {
match heme_cli::last_of(m, heme_cli::ROOT_CMD, &vec![Str::lit("no_shell"), Str::lit("shell")]) {
None => Ok(ShellMode::Direct),
Some(which) => {
if which == "no_shell" {
Ok(ShellMode::Direct)
} else {
let text = c.shell.as_deref().unwrap_or("none").trim_ascii();
if text == "" {
Err(usage_error(Str::lit("--shell cannot be empty (use 'none' or 'sh')")))
} else if text == "none" {
Ok(ShellMode::Direct)
} else if text == "default" {
Ok(ShellMode::Shell(Str::lit("sh")))
} else if str_has_nul(text) {
Err(usage_error(Str::lit("--shell contains an embedded NUL byte")))
} else {
Ok(ShellMode::Shell(rt::owned(&text)))
}
}
},
}
}

pub(crate) fn validate_env_entry(kv: &str) -> Result<(), heme_cli::Usage> {
if str_has_nul(kv) {
return Err(usage_error(Str::lit("invalid --env entry: contains NUL byte")));
}
let eq: u64 = rt::text::find_byte_in(kv, 0, kv.len() as u64, b'=');
if eq == 0 || eq >= kv.len() as u64 {
return Err(usage_error(rt::text(&[&"invalid --env '", &kv, &"': expected KEY=VALUE"])));
};
Ok(())
}

/// Overlays `K=V` entries from `overrides` onto `inherited`. On Windows (`2u8`), deduplicates
/// ASCII case-insensitively and sorts keys to match `CREATE_UNICODE_ENVIRONMENT` rules; on Unix,
/// replaces matching keys in place case-sensitively.
pub(crate) fn merge_env_for(inherited: &Vec<Str>, overrides: &Vec<Str>, target_os: u8) -> Vec<Str> {
if target_os == 2 {
let mut combined: Vec<Str> = Vec::with_capacity(inherited.len() + overrides.len());
for item in inherited.iter() {
combined.push(rt::owned(&item));
}
for kv in overrides.iter() {
let eq: u64 = rt::text::find_byte_in(kv, 0, kv.len() as u64, b'=');
if eq > 0 && eq < kv.len() as u64 {
combined.push(rt::owned(&kv));
}
}
return rt::sys::win_sort_env(&combined);
}
let mut out: Vec<Str> = Vec::with_capacity(inherited.len() + overrides.len());
for item in inherited.iter() {
out.push(rt::owned(&item));
}
for kv in overrides.iter() {
let eq: u64 = rt::text::find_byte_in(kv, 0, kv.len() as u64, b'=');
if eq == 0 || eq >= kv.len() as u64 {
continue;
}
let prefix: Str = Str::from(&kv[..(eq + 1) as usize]);
let mut replaced: bool = false;
for i in 0..out.len() as u64 {
if out[i as usize].starts_with(&*prefix) {
out[i as usize] = rt::owned(&kv);
replaced = true;
break;
}
}
if !replaced {
out.push(rt::owned(&kv));
}
}
out
}

pub(crate) fn merge_env(inherited: &Vec<Str>, overrides: &Vec<Str>) -> Vec<Str> {
merge_env_for(inherited, overrides, target_os() as u8)
}

/// Extracts the effective `PATH` value from merged child environment `envp` (ASCII case-insensitive
/// on Windows `2u8`). An explicit empty `PATH=` returns `""` rather than `fallback`; `fallback`
/// is returned only when no `PATH` entry is present in `envp`.
pub fn env_path_from_for(envp: &[Str], fallback: &str, target_os: u8) -> Str {
let mut found: Option<Str> = None;
for entry in envp.iter() {
let eq: u64 = rt::text::find_byte_in(entry, 0, entry.len() as u64, b'=');
if eq == 4 && eq < entry.len() as u64 {
let key = &entry[..4];
let is_path: bool = if target_os == 2 {
key.eq_ignore_ascii_case("PATH")
} else {
key == "PATH"
};
if is_path {
found = Some(Str::from(&entry[5..entry.len()]));
}
}
}
match found {
Some(v) => v,
None => rt::owned(&fallback),
}
}

pub(crate) fn collect_ordered_names(m: &heme_cli::Matches) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
for h in m.hits.iter() {
let f = m.spec.field(h.arg);
if (f == "name" || f == "command_name") && let Some(val) = &h.text {
out.push(rt::owned(&val));
}
}
out
}

pub(crate) fn resolve_path_alias(m: &heme_cli::Matches, primary_field: &str, alias_field: &str, primary: &Option<Str>, alias: &Option<Str>) -> Option<Str> {
match heme_cli::last_of(m, heme_cli::ROOT_CMD, &vec![rt::owned(&primary_field), rt::owned(&alias_field)]) {
Some(last) => if last == *primary_field {
primary.clone()
} else {
alias.clone()
},
None => None,
}
}

/// Resolves the shell used to execute untimed `--prepare` and `--cleanup` hooks.
/// Direct mode (`--shell none` / `-N`) applies only to benchmarked commands so they stay free of
/// shell-startup overhead; hooks always run through the configured shell, or the platform default
/// (`sh` on Unix, `cmd.exe` on Windows) so operators like `&&`, `>>`, and globs work without
/// silently passing literal tokens to `rm` or `echo`.
pub(crate) fn hook_shell_mode_for(shell: &ShellMode, target_os: u8) -> ShellMode {
match shell {
ShellMode::Direct => ShellMode::Shell(if target_os == 2 {
Str::lit("cmd.exe")
} else {
Str::lit("sh")
}),
ShellMode::Shell(program) => ShellMode::Shell(rt::owned(&program)),
}
}

pub(crate) fn hook_shell_mode(shell: &ShellMode) -> ShellMode {
hook_shell_mode_for(shell, target_os() as u8)
}

pub(crate) fn hook_for_index(hooks: &Vec<Str>, idx: u64, num_cmds: u64, flag_name: &str, shell: &ShellMode) -> Result<(Option<Vec<Str>>, Option<Str>), heme_cli::Usage> {
if hooks.is_empty() {
return Ok((None, None));
}
let raw: Str = if hooks.len() == 1 {
hooks[0].clone()
} else if hooks.len() as u64 == num_cmds {
hooks[idx as usize].clone()
} else {
return Err(usage_error(rt::text(&[&flag_name, &" must be given once or once per command (got ", &(hooks.len() as u64), &" for ", &num_cmds, &" commands)"])));
};
match command_argv_for(&raw, shell) {
Ok(argv) => Ok((Some(argv), Some(raw))),
Err(reason) => Err(usage_error(rt::text(&[&"invalid ", &flag_name, &": ", &reason]))),
}
}

/// Parses raw CLI arguments (excluding `argv[0]`) into validated `BenchOptions`.
pub(crate) fn parse_cli(words: &Vec<Str>) -> Result<BenchOptions, heme_cli::Usage> {
let spec: heme_cli::Spec = heme_cli::with_after_help(heme_cli::with_version(heme_cli::describe::<Cli>("hbench"), VERSION), AFTER_HELP);
let m: heme_cli::Matches = heme_cli::matches(spec, words)?;
let c: Cli = <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD)?;
let is_ingest: bool = c.ingest_jsonl.is_some();
if let Some(ip) = &c.ingest_jsonl && (ip.is_empty() || str_has_nul(ip)) {
return Err(usage_error(Str::lit("invalid --ingest-jsonl path")));
}
let num_cmds: u64 = c.commands.len() as u64;
if is_ingest && num_cmds > 0 {
return Err(usage_error(Str::lit("--ingest-jsonl cannot be combined with positional command arguments")));
}
if !is_ingest && num_cmds == 0 {
return Err(usage_error(Str::lit("at least one command is required (try `hbench --help`)")));
}
if let Some(cpu) = c.pin {
if cpu >= LINUX_MAX_CPU {
return Err(usage_error(rt::text(&[&"--pin CPU index (", &cpu, &") must be less than ", &LINUX_MAX_CPU])));
}
if is_ingest {
return Err(usage_error(Str::lit("--pin cannot be combined with --ingest-jsonl (pin the harness process instead)")));
}
}
if let Some(nb) = c.bytes && nb == 0 {
return Err(usage_error(Str::lit("--bytes must be greater than 0")));
}
let tier: Option<BenchTier> = match &c.tier {
None => None,
Some(ts) => Some(parse_tier(ts)?),
};
if let Some(ct) = &c.cpu_target && (ct.trim_ascii().is_empty() || str_has_nul(ct)) {
return Err(usage_error(Str::lit("--cpu-target must be a non-empty string")));
}
for cav in c.caveat.iter() {
if cav.trim_ascii().is_empty() || str_has_nul(cav) {
return Err(usage_error(Str::lit("--caveat must be a non-empty string")));
}
}
for bp in c.bin.iter() {
if bp.is_empty() || str_has_nul(bp) {
return Err(usage_error(Str::lit("invalid --bin path")));
}
}
let isa_mode: IsaMode = if c.forbid_avx512.on {
IsaMode::ForbidAvx512
} else if c.check_isa.on {
IsaMode::Check
} else {
IsaMode::Off
};
let hw_mux: HwMuxMode = if c.strict_hw_mux.on {
HwMuxMode::Strict
} else {
HwMuxMode::Relaxed
};
let verify_hash: ParityHash = parse_verify_hash(&c.verify_hash)?;
if let Some(r) = c.runs && r == 0 {
return Err(usage_error(Str::lit("--runs must be at least 1")));
}
if c.min_runs == 0 {
return Err(usage_error(Str::lit("--min-runs must be at least 1")));
}
if let Some(mr) = c.max_runs && mr == 0 {
return Err(usage_error(Str::lit("--max-runs must be at least 1")));
}
let min_runs_explicit: bool = matches!(heme_cli::last_of(&m, heme_cli::ROOT_CMD, &vec![Str::lit("min_runs")]), Some(_));
if let Some(r) = c.runs && min_runs_explicit && r < c.min_runs {
return Err(usage_error(rt::text(&[&"--runs (", &r, &") cannot be less than --min-runs (", &c.min_runs, &")"])));
}
if let Some(r) = c.runs && let Some(mr) = c.max_runs && r > mr {
return Err(usage_error(rt::text(&[&"--runs (", &r, &") cannot exceed --max-runs (", &mr, &")"])));
}
if matches!(c.runs, Some(_)) && matches!(c.min_time, Some(_)) {
return Err(usage_error(Str::lit("--runs cannot be combined with --min-time")));
}
if let Some(mr) = c.max_runs && min_runs_explicit && mr < c.min_runs {
return Err(usage_error(rt::text(&[&"--max-runs (", &mr, &") cannot be less than --min-runs (", &c.min_runs, &")"])));
}
let resolved_min_runs: u64 = if !min_runs_explicit && let Some(mr) = c.max_runs && mr < c.min_runs {
mr
} else {
c.min_runs
};
let eff_runs: u64 = c.runs.unwrap_or(resolved_min_runs);
if !is_ingest && !schedule_size_ok(num_cmds, eff_runs) {
let flag: &str = if matches!(c.runs, Some(_)) {
"--runs"
} else {
"--min-runs"
};
return Err(usage_error(rt::text(&[&flag, &" (", &eff_runs, &") across ", &num_cmds, &" command(s) exceeds maximum schedule size (", &MAX_SCHEDULE_SLOTS, &")"])));
}
if !is_ingest && let Some(mr) = c.max_runs && !schedule_size_ok(num_cmds, mr) {
return Err(usage_error(rt::text(&[&"--max-runs (", &mr, &") across ", &num_cmds, &" command(s) exceeds maximum schedule size (", &MAX_SCHEDULE_SLOTS, &")"])));
}
let order: Order = parse_order_for(&c.order, num_cmds)?;
let min_time_s: Option<f64> = match c.runs {
Some(_) => None,
None => {
if let Some(mt) = c.min_time && (mt.is_nan() || mt.is_infinite() || mt < 0.0) {
return Err(usage_error(Str::lit("--min-time must be a non-negative number of seconds")));
}
if matches!(order, Order::Sequential) {
if let Some(mt) = c.min_time && mt > 0.0 {
return Err(usage_error(Str::lit("--order sequential cannot be combined with --min-time > 0")));
}
Some(0.0)
} else {
Some(c.min_time.unwrap_or(DEFAULT_MIN_TIME_S))
}
},
};
let output: OutputMode = parse_output(&c.output)?;
let shell: ShellMode = resolve_shell_mode(&m, &c)?;
for kv in c.env.iter() {
validate_env_entry(kv)?;
}
if let Some(sf) = &c.stdin && (sf.is_empty() || str_has_nul(sf)) {
return Err(usage_error(Str::lit("invalid --stdin path")));
}
if let Some(cd) = &c.cwd && (cd.is_empty() || str_has_nul(cd)) {
return Err(usage_error(Str::lit("invalid --cwd path")));
}
let names: Vec<Str> = collect_ordered_names(&m);
if !is_ingest && names.len() as u64 > num_cmds {
return Err(usage_error(rt::text(&[&"more --name labels (", &(names.len() as u64), &") than commands (", &num_cmds, &")"])));
}
if !is_ingest && c.bin.len() as u64 > num_cmds {
return Err(usage_error(rt::text(&[&"more --bin paths (", &(c.bin.len() as u64), &") than commands (", &num_cmds, &")"])));
}
if !is_ingest && c.coded_bytes.len() as u64 > num_cmds {
return Err(usage_error(rt::text(&[&"more --coded-bytes values (", &(c.coded_bytes.len() as u64), &") than commands (", &num_cmds, &")"])));
}
let verify_hash_explicit: bool = matches!(heme_cli::last_of(&m, heme_cli::ROOT_CMD, &vec![Str::lit("verify_hash")]), Some(_));
let verify: VerifyPolicy = match heme_cli::last_of(&m, heme_cli::ROOT_CMD, &vec![Str::lit("verify")]) {
Some(_) => if c.verify.on {
VerifyPolicy::Enabled
} else {
VerifyPolicy::Disabled
},
None => if c.verify_sort.on || verify_hash_explicit {
VerifyPolicy::Enabled
} else {
VerifyPolicy::Auto
},
};
let verify_order: VerifyOrder = if c.verify_sort.on {
VerifyOrder::SortedLines
} else {
VerifyOrder::Raw
};
let json_out: Option<Str> = resolve_path_alias(&m, "json", "export_json", &c.json, &c.export_json);
let markdown_out: Option<Str> = resolve_path_alias(&m, "markdown", "export_markdown", &c.markdown, &c.export_markdown);
if let Some(jp) = &json_out && (jp.is_empty() || str_has_nul(jp)) {
return Err(usage_error(Str::lit("invalid --json output path")));
}
if let Some(mp) = &markdown_out && (mp.is_empty() || str_has_nul(mp)) {
return Err(usage_error(Str::lit("invalid --markdown output path")));
}
if let Some(cp) = &c.compare && (cp.is_empty() || str_has_nul(cp)) {
return Err(usage_error(Str::lit("invalid --compare path")));
}
if let Some(pct) = c.fail_on_regression {
if matches!(c.compare, None) {
return Err(usage_error(Str::lit("--fail-on-regression requires --compare <baseline.json>")));
}
if pct.is_nan() || pct.is_infinite() || pct < 0.0 {
return Err(usage_error(Str::lit("--fail-on-regression must be a non-negative percentage")));
}
}
let max_load: Option<f64> = match c.max_load {
None => None,
Some(ml) => {
if ml.is_nan() || ml.is_infinite() || ml < 0.0 {
return Err(usage_error(Str::lit("--max-load must be a non-negative finite number")));
}
Some(if ml == 0.0 {
0.0
} else {
ml
})
},
};
let lock: LockMode = match &c.lock {
None => LockMode::Off,
Some(lp) => {
if lp.is_empty() || str_has_nul(lp) {
return Err(usage_error(Str::lit("invalid --lock path")));
}
if lp == LOCK_DEFAULT_SENTINEL {
LockMode::Default
} else {
LockMode::Dir(rt::owned(&lp))
}
},
};
let hook_shell: ShellMode = hook_shell_mode(&shell);
let mut specs: Vec<CommandSpec> = Vec::with_capacity(num_cmds as usize);
for i in 0..num_cmds {
let raw_cmd: Str = c.commands[i as usize].clone();
let argv: Vec<Str> = match command_argv_for(&raw_cmd, &shell) {
Ok(v) => v,
Err(reason) => return Err(usage_error(reason)),
};
let label: Str = if i < names.len() as u64 && !names[i as usize].is_empty() {
names[i as usize].clone()
} else {
raw_cmd.clone()
};
let bin_override: Option<Str> = if i < c.bin.len() as u64 {
if c.bin[i as usize].is_empty() || str_has_nul(&c.bin[i as usize]) {
return Err(usage_error(Str::lit("invalid --bin path")));
}
Some(c.bin[i as usize].clone())
} else {
None
};
let (prep_argv, prep_raw) = hook_for_index(&c.prepare, i, num_cmds, "--prepare", &hook_shell)?;
let (clean_argv, clean_raw) = hook_for_index(&c.cleanup, i, num_cmds, "--cleanup", &hook_shell)?;
specs.push(CommandSpec { label, raw: raw_cmd, argv, bin_override, prepare: prep_argv, prepare_raw: prep_raw, cleanup: clean_argv, cleanup_raw: clean_raw });
}
Ok(BenchOptions { warmup: c.warmup, runs: c.runs, min_runs: resolved_min_runs, max_runs: c.max_runs, min_time_s, output, order, seed: c.seed, shell, verify, verify_order, verify_hash, ignore_failure: c.ignore_failure.on, env_vars: c.env, stdin_file: c.stdin, cwd: c.cwd, json_out, markdown_out, compare: c.compare, fail_on_regression: c.fail_on_regression, hw: c.hw.on, hw_mux, pin_cpu: c.pin, isa_mode, isa_deps: !c.no_isa_deps.on, tier, cpu_target: c.cpu_target, caveats: c.caveat, input_bytes: c.bytes, coded_bytes: c.coded_bytes, ingest_jsonl: c.ingest_jsonl, ingest_names: if is_ingest {
names
} else {
Vec::new()
}, ingest_bins: if is_ingest {
c.bin
} else {
Vec::new()
}, max_load, lock, color: c.color, quiet: c.quiet.on, commands: specs })
}
