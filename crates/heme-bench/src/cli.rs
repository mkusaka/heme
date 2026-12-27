//! The command line: argument table, validation, and the resolved options of a run.
use crate::isa::Mode;
use crate::opt::{Arg, Kind, Matches, Spec, Stop};
use crate::schedule::{MAX_SLOTS, Order, size_ok};
use crate::shell::split;
use crate::suite::{Command, Hook};
use crate::types::VERSION;

#[rustfmt::skip]
static ARGS: &[Arg] = &[
    Arg::one("warmup", Some('w'), "NUM", "Untimed warmup runs per command before timed rounds (default: 3)").default("3"),
    Arg::one("runs", Some('r'), "NUM", "Exact number of timed runs per command"),
    Arg::one("min-runs", Some('m'), "NUM", "Minimum timed runs per command when --runs is omitted (default: 10)").default("10"),
    Arg::one("max-runs", None, "NUM", "Maximum timed runs per command under --min-time (default cap: 10000)"),
    Arg::one("min-time", None, "SEC", "Minimum total benchmarking time in seconds when --runs is omitted (default: 3.0)"),
    Arg::one("output", None, "MODE", "Timed child stdout mode: null (default, /dev/null) or pipe (Unix-only, rejected on Windows; drain 64 KiB chunks)").default("null"),
    Arg::one("order", Some('o'), "MODE", "Execution order: auto (default: abba for <=2 commands, random for >=3), abba, balanced, sequential, or random").default("auto"),
    Arg::one("seed", None, "SEED", "Deterministic SplitMix64 seed for --order random (default: fixed deterministic seed when omitted)"),
    Arg::many("prepare", Some('p'), "CMD", "Shell command run untimed before each invocation (once global or once per command)"),
    Arg::many("cleanup", Some('c'), "CMD", "Shell command run untimed after each invocation (once global or once per command)"),
    Arg::many("name", Some('n'), "LABEL", "Display label for a command (repeatable, matched in order)"),
    Arg::many("command-name", None, "LABEL", "Alias for --name"),
    Arg::one("shell", Some('S'), "SHELL", "Shell mode for benchmarked commands: none (default direct exec) or sh / shell path; hooks always use a shell; ISA inference only resolves plain single commands (optional <, >, >>, 1>, 2> redirections), rejecting listed nested shells/wrappers (including resolved symlink targets) and common bare shell builtins (pass an explicit path or --bin for non-standard builtins, functions, aliases, or wrapped commands)"),
    Arg::flag("no-shell", Some('N'), "Execute benchmarked commands directly via posix_spawnp without a shell (default; hooks still use a shell)"),
    Arg::many("env", Some('e'), "K=V", "Set child environment variable K=V (repeatable)"),
    Arg::one("stdin", None, "FILE", "Redirect child stdin from FILE instead of /dev/null"),
    Arg::one("cwd", None, "DIR", "Working directory for child commands"),
    Arg::flag("ignore-failure", Some('i'), "Allow non-zero command exit codes during warmup and timed runs"),
    Arg {
        negatable: true,
        ..Arg::flag("verify", None, "Verify stdout hash + exit code parity (default: on when >= 2 commands)")
    },
    Arg::flag("verify-sort", None, "Sort stdout lines byte-lexicographically before parity hashing"),
    Arg::one("verify-hash", None, "ALGO", "Parity hash algorithm: blake3 (default) or sha256").default("blake3"),
    Arg::many("bin", None, "PATH", "Binary path to inspect for stripped size, linkage, and optional ISA scan (repeatable)"),
    Arg::one("pin", None, "CPU", "Pin calling thread (inherited by spawned children, restored on exit) to Linux CPU core index (0..1023)"),
    Arg::flag("check-isa", None, "Disassemble x86-64 binaries via llvm-objdump/objdump to count %zmm0..31/%ymm0..31 (excludes AVX-512VL %xmm/%ymm and %k0..%k7 opmasks; walks resolved Linux ELF DT_NEEDED .so files unless --no-isa-deps; advisory unverified/empty-disassembly counts are omitted when absent)"),
    Arg::flag("forbid-avx512", None, "Fail closed (exit 2 on unverified inputs, empty disassembly, or target changed before execution; pass an explicit path or --bin for non-plain --shell commands, non-standard builtins, functions, aliases, or wrappers; exit 1 on %zmm0..31 in scanned x86-64 binaries or resolved DT_NEEDED .so files unless --no-isa-deps; excludes AVX-512VL %xmm/%ymm and %k0..%k7 opmasks; implies --check-isa)"),
    Arg::flag("no-isa-deps", None, "Skip scanning resolved Linux ELF DT_NEEDED shared libraries during --check-isa / --forbid-avx512"),
    Arg::one("tier", None, "TIER", "Fairness tier: strict-1to1, idiomatic-safe, or unchecked"),
    Arg::one("cpu-target", None, "ISA", "Target CPU ISA label recorded in the report (e.g. x86-64-v3)"),
    Arg::many("caveat", None, "TEXT", "Fairness caveat attached to the report (repeatable)"),
    Arg::one("bytes", None, "N", "Raw input bytes processed per run for MiB/s and MB/s throughput (overrides --ingest-jsonl bytes)"),
    Arg::many("coded-bytes", None, "N", "Encoded output bytes per command (repeatable, matched by position; overrides --ingest-jsonl coded_bytes)"),
    Arg::one("ingest-jsonl", None, "FILE", "Ingest pre-recorded JSONL samples (one object per line) instead of spawning commands; >=2 commands require matching, duplicate-free rounds without mixing explicit/omitted (exit 2); non-zero exit_code exits 1 unless --ignore-failure"),
    Arg::flag("strict-hw-mux", None, "Fail with exit 2 if any live --hw sample or ingested hardware-counter sample has multiplexed PMU counters (hw_time_running < hw_time_enabled), missing/one-sided residency fields, or hw_time_enabled == 0"),
    Arg::one("json", None, "PATH", "Write canonical JSON report (bbench.v1) to PATH"),
    Arg::one("export-json", None, "PATH", "Alias for --json"),
    Arg::one("markdown", None, "PATH", "Write HN/GitHub Markdown benchmark table to PATH"),
    Arg::one("export-markdown", None, "PATH", "Alias for --markdown"),
    Arg::one("compare", None, "FILE", "Compare this run against a saved --export-json baseline report"),
    Arg::one("fail-on-regression", None, "PCT", "Exit 1 when a --compare row regresses by more than PCT% with p < 0.05"),
    Arg::flag("hw", None, "Collect user-space Linux hardware PMU counters (instructions, cycles, branch-misses, IPC)"),
    Arg::one("max-load", None, "LOAD", "Fail with exit 2 when the host 1-minute load average exceeds LOAD"),
    Arg {
        default_missing: Some("default"),
        ..Arg::one("lock", None, "DIR", "Acquire shared epoch lock directory (--lock or --lock=DIR; default: <tmp>/bbench-epoch-lock)")
    },
    Arg {
        choices: &["never", "always", "auto"],
        ..Arg::one("color", None, "WHEN", "Terminal color policy: auto, always, or never").default("auto")
    },
    Arg::flag("quiet", Some('q'), "Suppress preflight banner; print only final summary table and errors"),
    Arg {
        kind: Kind::Positional,
        ..Arg::one("commands", None, "CMD", "Commands to benchmark (1 or more)")
    },
];

static SPEC: Spec = Spec {
    name: "hbench",
    version: VERSION,
    after_help: "Examples:\n  hbench -n blood './bgrep -c fn compiler' -n ripgrep 'rg -c fn compiler'\n  hbench --verify-sort -n bfd './bfd .blood compiler' -n fd 'fd .blood compiler'\n  hbench --hw --max-load 0.5 --lock -- './tool-a' './tool-b'\n  hbench --shell sh --markdown bench.md --json bench.json 'gzip -c data > /dev/null' 'zstd -c data > /dev/null'",
    args: ARGS,
};

/// Exclusive upper bound of `--pin`, the size of Linux's `cpu_set_t`.
const MAX_CPU: u64 = 1024;
/// Shared with `bbench`, so runs of either tool exclude each other.
const LOCK_NAME: &str = "bbench-epoch-lock";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Never,
    Always,
    Auto,
}

pub struct Options {
    pub warmup: u64,
    pub runs: Option<u64>,
    pub min_runs: u64,
    pub max_runs: Option<u64>,
    /// Zero selects a fixed number of runs.
    pub min_time_ns: u64,
    pub pipe: bool,
    pub order: Order,
    pub seed: Option<u64>,
    /// `None` launches commands directly.
    pub shell: Option<String>,
    /// `None` verifies when there are at least two commands.
    pub verify: Option<bool>,
    pub verify_sort: bool,
    pub sha256: bool,
    pub ignore_failure: bool,
    pub env: Vec<String>,
    pub stdin: Option<String>,
    pub cwd: Option<String>,
    pub json: Option<String>,
    pub markdown: Option<String>,
    pub compare: Option<String>,
    pub fail_on_regression: Option<f64>,
    pub hw: bool,
    pub strict_mux: bool,
    pub pin: Option<u64>,
    pub isa: Mode,
    pub isa_deps: bool,
    pub tier: Option<String>,
    pub cpu_target: Option<String>,
    pub caveats: Vec<String>,
    pub bytes: Option<u64>,
    pub coded_bytes: Vec<u64>,
    pub ingest: Option<String>,
    pub names: Vec<String>,
    pub bins: Vec<String>,
    pub max_load: Option<f64>,
    pub lock: Option<String>,
    pub color: Color,
    pub quiet: bool,
    pub commands: Vec<Command>,
}

fn bad<T>(msg: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Error(msg.into()))
}

/// Empty text and embedded NULs can never name a file.
fn path(v: Option<String>, flag: &str) -> Result<Option<String>, Stop> {
    match v {
        Some(p) if p.is_empty() || p.contains('\0') => bad(format!("invalid {flag} path")),
        v => Ok(v),
    }
}

fn argv(raw: &str, shell: Option<&str>) -> Result<Vec<String>, String> {
    if raw.contains('\0') {
        return Err("command contains an embedded NUL byte".into());
    }
    match shell {
        None => split(raw),
        Some(_) if raw.trim_ascii().is_empty() => Err("command cannot be empty".into()),
        Some(p) => Ok(vec![p.into(), "-c".into(), raw.into()]),
    }
}

/// The `--prepare` / `--cleanup` hook of command `i`. Hooks always go through a shell.
fn hook(all: &[String], i: usize, n: usize, flag: &str, shell: &str) -> Result<Option<Hook>, Stop> {
    let raw = match all.len() {
        0 => return Ok(None),
        1 => &all[0],
        k if k == n => &all[i],
        k => {
            return bad(format!(
                "{flag} must be given once or once per command (got {k} for {n} commands)"
            ));
        }
    };
    match argv(raw, Some(shell)) {
        Ok(argv) => Ok(Some(Hook {
            argv,
            raw: raw.clone(),
        })),
        Err(e) => bad(format!("invalid {flag}: {e}")),
    }
}

fn order(text: &str, cmds: u64) -> Result<Order, Stop> {
    Ok(match text {
        "auto" if cmds >= 3 => Order::Random,
        "auto" | "abba" | "ABBA" => Order::Abba,
        "balanced" | "latin" => Order::Balanced,
        "sequential" | "seq" => Order::Sequential,
        "random" | "rand" | "shuffle" => Order::Random,
        _ => {
            return bad(format!(
                "invalid --order '{text}': expected auto, abba, balanced, sequential, or random"
            ));
        }
    })
}

/// The shell for benchmarked commands; the last of `--shell` and `--no-shell` wins.
fn shell(m: &Matches) -> Result<Option<String>, Stop> {
    if m.last_of(&["no-shell", "shell"]) != Some("shell") {
        return Ok(None);
    }
    let text = m.str("shell").unwrap_or_default();
    match text.trim_ascii() {
        "" => bad("--shell cannot be empty (use 'none' or 'sh')"),
        "none" => Ok(None),
        "default" => Ok(Some("sh".into())),
        t if t.contains('\0') => bad("--shell contains an embedded NUL byte"),
        t => Ok(Some(t.into())),
    }
}

pub fn parse(words: &[String]) -> Result<Options, Stop> {
    let m = SPEC.parse(words)?;
    // Numbers and choices are read in declaration order, so the first bad one is reported.
    let warmup = m.u64("warmup")?.unwrap_or(3);
    let runs = m.u64("runs")?;
    let min_given = m.u64("min-runs")?;
    let mut min_runs = min_given.unwrap_or(10);
    let max_runs = m.u64("max-runs")?;
    let min_time = m.f64("min-time")?;
    let seed = m.u64("seed")?;
    let pin = m.u64("pin")?;
    let bytes = m.u64("bytes")?;
    let coded_bytes = m.all_u64("coded-bytes")?;
    let fail_on_regression = m.f64("fail-on-regression")?;
    let max_load = m.f64("max-load")?;
    let color = match m.str("color").as_deref() {
        None | Some("auto") => Color::Auto,
        Some("never") => Color::Never,
        Some("always") => Color::Always,
        Some(t) => return Err(m.invalid("color", t, "one of: never, always, auto")),
    };

    let commands = m.all("commands");
    let n = commands.len() as u64;
    let ingest = path(m.str("ingest-jsonl"), "--ingest-jsonl")?;
    if ingest.is_some() && n > 0 {
        return bad("--ingest-jsonl cannot be combined with positional command arguments");
    }
    if ingest.is_none() && n == 0 {
        return bad("at least one command is required (try `hbench --help`)");
    }
    if let Some(cpu) = pin {
        if cpu >= MAX_CPU {
            return bad(format!(
                "--pin CPU index ({cpu}) must be less than {MAX_CPU}"
            ));
        }
        if ingest.is_some() {
            return bad(
                "--pin cannot be combined with --ingest-jsonl (pin the harness process instead)",
            );
        }
    }
    if bytes == Some(0) {
        return bad("--bytes must be greater than 0");
    }
    let tier = m.str("tier");
    if let Some(t) = &tier
        && !["strict-1to1", "idiomatic-safe", "unchecked"].contains(&t.as_str())
    {
        return bad(format!(
            "invalid --tier '{t}': expected strict-1to1, idiomatic-safe, or unchecked"
        ));
    }
    let blank = |s: &String| s.trim_ascii().is_empty() || s.contains('\0');
    let cpu_target = m.str("cpu-target");
    if cpu_target.as_ref().is_some_and(blank) {
        return bad("--cpu-target must be a non-empty string");
    }
    let caveats = m.all("caveat");
    if caveats.iter().any(blank) {
        return bad("--caveat must be a non-empty string");
    }
    let bins = m.all("bin");
    if bins.iter().any(|b| b.is_empty() || b.contains('\0')) {
        return bad("invalid --bin path");
    }
    let isa = if m.on("forbid-avx512") {
        Mode::Forbid
    } else if m.on("check-isa") {
        Mode::Check
    } else {
        Mode::Off
    };
    let sha256 = match m.str("verify-hash").as_deref() {
        None | Some("blake3" | "BLAKE3") => false,
        Some("sha256" | "SHA256" | "sha-256" | "SHA-256") => true,
        Some(t) => {
            return bad(format!(
                "invalid --verify-hash '{t}': expected blake3 or sha256"
            ));
        }
    };
    for (flag, v) in [
        ("--runs", runs),
        ("--min-runs", Some(min_runs)),
        ("--max-runs", max_runs),
    ] {
        if v == Some(0) {
            return bad(format!("{flag} must be at least 1"));
        }
    }
    if let Some(r) = runs {
        if min_given.is_some() && r < min_runs {
            return bad(format!(
                "--runs ({r}) cannot be less than --min-runs ({min_runs})"
            ));
        }
        if let Some(mr) = max_runs.filter(|mr| r > *mr) {
            return bad(format!("--runs ({r}) cannot exceed --max-runs ({mr})"));
        }
        if min_time.is_some() {
            return bad("--runs cannot be combined with --min-time");
        }
    }
    if let Some(mr) = max_runs.filter(|mr| *mr < min_runs) {
        if min_given.is_some() {
            return bad(format!(
                "--max-runs ({mr}) cannot be less than --min-runs ({min_runs})"
            ));
        }
        min_runs = mr;
    }
    if ingest.is_none() {
        let too_big = |flag: &str, v: u64| {
            bad(format!(
                "{flag} ({v}) across {n} command(s) exceeds maximum schedule size ({MAX_SLOTS})"
            ))
        };
        let (flag, r) = match runs {
            Some(r) => ("--runs", r),
            None => ("--min-runs", min_runs),
        };
        if !size_ok(n, r) {
            return too_big(flag, r);
        }
        if let Some(mr) = max_runs.filter(|mr| !size_ok(n, *mr)) {
            return too_big("--max-runs", mr);
        }
    }
    let order = order(m.str("order").as_deref().unwrap_or("auto"), n)?;
    let min_time_s = if runs.is_some() {
        0.0
    } else {
        if min_time.is_some_and(|t| !t.is_finite() || t < 0.0) {
            return bad("--min-time must be a non-negative number of seconds");
        }
        if order != Order::Sequential {
            min_time.unwrap_or(3.0)
        } else if min_time.is_some_and(|t| t > 0.0) {
            return bad("--order sequential cannot be combined with --min-time > 0");
        } else {
            0.0
        }
    };
    let pipe = match m.str("output").as_deref() {
        None | Some("null") => false,
        Some("pipe") => true,
        Some(t) => return bad(format!("invalid --output '{t}': expected null or pipe")),
    };
    let shell = shell(&m)?;
    let env = m.all("env");
    for kv in &env {
        if kv.contains('\0') {
            return bad("invalid --env entry: contains NUL byte");
        }
        if kv.find('=').is_none_or(|i| i == 0) {
            return bad(format!("invalid --env '{kv}': expected KEY=VALUE"));
        }
    }
    let stdin = path(m.str("stdin"), "--stdin")?;
    let cwd = path(m.str("cwd"), "--cwd")?;
    let names = m.all_of(&["name", "command-name"]);
    if ingest.is_none() {
        for (what, k) in [
            ("--name labels", names.len()),
            ("--bin paths", bins.len()),
            ("--coded-bytes values", coded_bytes.len()),
        ] {
            if k as u64 > n {
                return bad(format!("more {what} ({k}) than commands ({n})"));
            }
        }
    }
    let verify = if m.has("verify") {
        Some(m.on("verify"))
    } else {
        (m.on("verify-sort") || m.has("verify-hash")).then_some(true)
    };
    let out = |a, b| m.last_of(&[a, b]).and_then(|l| m.str(l));
    let json = path(out("json", "export-json"), "--json output")?;
    let markdown = path(out("markdown", "export-markdown"), "--markdown output")?;
    let compare = path(m.str("compare"), "--compare")?;
    if let Some(pct) = fail_on_regression {
        if compare.is_none() {
            return bad("--fail-on-regression requires --compare <baseline.json>");
        }
        if !pct.is_finite() || pct < 0.0 {
            return bad("--fail-on-regression must be a non-negative percentage");
        }
    }
    if max_load.is_some_and(|l| !l.is_finite() || l < 0.0) {
        return bad("--max-load must be a non-negative finite number");
    }
    let lock = match path(m.str("lock"), "--lock")? {
        Some(d) if d == "default" => Some(format!(
            "{}/{LOCK_NAME}",
            crate::host::temp_dir().trim_end_matches('/')
        )),
        d => d,
    };
    let hook_shell = shell.as_deref().unwrap_or("sh");
    let (prepare, cleanup) = (m.all("prepare"), m.all("cleanup"));
    let total = commands.len();
    let mut specs = vec![];
    for (i, raw) in commands.into_iter().enumerate() {
        specs.push(Command {
            argv: match argv(&raw, shell.as_deref()) {
                Ok(v) => v,
                Err(e) => return bad(e),
            },
            label: names
                .get(i)
                .filter(|s| !s.is_empty())
                .unwrap_or(&raw)
                .clone(),
            raw,
            bin: bins.get(i).cloned(),
            prepare: hook(&prepare, i, total, "--prepare", hook_shell)?,
            cleanup: hook(&cleanup, i, total, "--cleanup", hook_shell)?,
        });
    }
    Ok(Options {
        warmup,
        runs,
        min_runs,
        max_runs,
        min_time_ns: (min_time_s * 1e9) as u64,
        pipe,
        order,
        seed,
        shell,
        verify,
        verify_sort: m.on("verify-sort"),
        sha256,
        ignore_failure: m.on("ignore-failure"),
        env,
        stdin,
        cwd,
        json,
        markdown,
        compare,
        fail_on_regression,
        hw: m.on("hw"),
        strict_mux: m.on("strict-hw-mux"),
        pin,
        isa,
        isa_deps: !m.on("no-isa-deps"),
        tier,
        cpu_target,
        caveats,
        bytes,
        coded_bytes,
        ingest,
        names,
        bins,
        // `-0` would print as such in messages.
        max_load: max_load.map(|l| if l == 0.0 { 0.0 } else { l }),
        lock,
        color,
        quiet: m.on("quiet"),
        commands: specs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(line: &str) -> Result<Options, String> {
        parse(&split(line).unwrap_or_default()).map_err(|e| match e {
            Stop::Info(s) | Stop::Error(s) => s,
        })
    }
    fn ok(line: &str) -> Options {
        run(line).unwrap_or_else(|e| panic!("{line}: {e}"))
    }

    #[test]
    fn defaults_depend_on_the_number_of_commands() {
        assert_eq!(ok("a b").order, Order::Abba);
        assert_eq!(ok("a b c").order, Order::Random);
        let o = ok("a");
        assert_eq!(
            (o.warmup, o.min_runs, o.min_time_ns),
            (3, 10, 3_000_000_000)
        );
        assert_eq!(ok("-r5 a").min_time_ns, 0);
        assert_eq!(ok("-o seq a").min_time_ns, 0);
        assert_eq!(ok("--max-runs 4 a").min_runs, 4);
    }

    #[test]
    fn last_occurrence_wins() {
        assert_eq!(ok("-w1 --warmup=2 a").warmup, 2);
        assert_eq!(ok("--verify --no-verify a").verify, Some(false));
        assert_eq!(ok("--verify=false a").verify, Some(false));
        assert_eq!(ok("-S sh -N a").shell, None);
        assert_eq!(ok("-N -S bash a").shell.as_deref(), Some("bash"));
        assert_eq!(ok("--json x --export-json y a").json.as_deref(), Some("y"));
    }

    #[test]
    fn labels_hooks_and_lock() {
        let o = ok("-n x --command-name y -p 'echo 1 && echo 2' a 'b c'");
        assert_eq!(
            (o.commands[0].label.as_str(), o.commands[1].label.as_str()),
            ("x", "y")
        );
        assert_eq!(o.commands[1].argv, ["b", "c"]);
        assert_eq!(o.commands[1].prepare.as_ref().unwrap().argv[0], "sh");
        assert!(ok("--lock a").lock.unwrap().ends_with("/bbench-epoch-lock"));
        assert_eq!(ok("--lock=/x a").lock.as_deref(), Some("/x"));
    }

    #[test]
    fn invalid_combinations_are_refused() {
        for line in [
            "",
            "-r0 a",
            "-r3 --min-time 1 a",
            "-r3 -m5 a",
            "--max-runs 2 -m5 a",
            "-r9 --max-runs 2 a",
            "-r1000001 a",
            "--max-runs 500001 a b",
            "--min-time nan a",
            "--min-time -1 a",
            "-o seq --min-time 1 a",
            "-o x a",
            "--output x a",
            "-S '' a",
            "-e A a",
            "-e =x a",
            "-n a -n b c",
            "--bin '' a",
            "--fail-on-regression 1 a",
            "--max-load inf a",
            "--pin 1024 a",
            "--bytes 0 a",
            "--tier x a",
            "--cpu-target ' ' a",
            "--caveat '' a",
            "-p a -p b c d e",
            "--ingest-jsonl f a",
            "--ingest-jsonl ''",
            "--verify-hash md5 a",
            "'a \"'",
            "--json= a",
        ] {
            assert!(run(line).is_err(), "{line}");
        }
    }
}
