//! The benchmark lifecycle: preflight gates, parity check, warmup, timed rounds, and the report.
use crate::binary::{Target, inspect_command, os_text, resolve_exec};
use crate::cli::Options;
use crate::exec::{Error, Launch, Outcome, Stdout, now_ns, spawn_error};
use crate::fmt::{bytes as fmt_bytes, exit_code, fixed};
use crate::host::{self, Probe};
use crate::hw::Counters;
use crate::ingest::{self, Group, check_mux};
use crate::isa::{self, Mode};
use crate::lock::Lock;
use crate::parity::{Digest, Hasher, hex};
use crate::rng::Rng;
use crate::schedule::{Order, build, effective_max_runs, round_order, should_continue};
use crate::shell::is_known_shell;
use crate::types::*;
use crate::{compare, judge, stats, welch};
use std::ffi::CString;

pub const DEFAULT_SEED: u64 = 0xb100_dbec_4200_0001;
/// A 1-minute load above this makes timings suspect.
pub const HIGH_LOAD: f64 = 1.0;

pub struct Hook {
    pub argv: Vec<String>,
    pub raw: String,
}

pub struct Command {
    pub label: String,
    pub raw: String,
    pub argv: Vec<String>,
    pub bin: Option<String>,
    pub prepare: Option<Hook>,
    pub cleanup: Option<Hook>,
}

/// Where a command's peak RSS values came from.
pub struct RssSource {
    /// Our own peak, when it masked the child's and no better reading exists.
    pub floor: Option<u64>,
    pub probes: u64,
    pub method: &'static str,
}

/// What one command contributes to the report.
pub struct Arm {
    pub name: String,
    pub raw: String,
    pub parity: Parity,
    pub disqualified: bool,
    pub binary: Option<BinaryMeta>,
    pub samples: Vec<Sample>,
    pub rss: RssSource,
    pub bytes: Option<u64>,
    pub coded_bytes: Option<u64>,
}

pub fn verify_paths(o: &Options) -> Result<(), Failure> {
    if let Some(d) = &o.cwd
        && !std::fs::metadata(d).is_ok_and(|m| m.is_dir())
    {
        return Err(Kind::InvalidPath.because(format!(
            "--cwd '{d}': directory does not exist or is not accessible"
        )));
    }
    if let Some(f) = &o.stdin {
        match std::fs::metadata(f) {
            Ok(m) if m.is_dir() => {
                return Err(
                    Kind::InvalidPath.because(format!("--stdin '{f}': path is a directory"))
                );
            }
            Ok(_) => {}
            Err(e) => {
                return Err(Kind::InvalidPath.because(format!("--stdin '{f}': {}", os_text(&e))));
            }
        }
    }
    Ok(())
}

/// Runs the suite. The second value is the exit code of a completed run.
pub fn run(o: &Options) -> Result<(Report, u8), Failure> {
    if o.pin.is_some() && !cfg!(target_os = "linux") {
        return Err(Kind::Unsupported.because("--pin is only supported on Linux"));
    }
    verify_paths(o)?;
    // Input files are read before the lock is taken or anything is launched.
    let base = match &o.compare {
        Some(p) => {
            compare::load(p)
                .map_err(|m| Kind::InvalidBaseline.because(m))?
                .results
        }
        None => vec![],
    };
    let ingested = match &o.ingest {
        None => None,
        Some(p) => {
            let bad = |m: String| Kind::InvalidIngest.because(m);
            let fail = |why: &str| bad(format!("--ingest-jsonl '{p}': {why}"));
            let raw = std::fs::read(p).map_err(|_| fail("cannot read file"))?;
            let text = String::from_utf8(raw).map_err(|_| fail("file is not valid UTF-8"))?;
            let (groups, pct) = ingest::parse(&text, p, o.strict_mux, &o.names).map_err(bad)?;
            for (what, n) in [
                ("--bin paths", o.bins.len()),
                ("--coded-bytes values", o.coded_bytes.len()),
            ] {
                if n > groups.len() {
                    return Err(bad(format!(
                        "more {what} ({n}) than ingested commands ({})",
                        groups.len()
                    )));
                }
            }
            Some((groups, pct))
        }
    };
    let mut lock = match &o.lock {
        Some(d) => Some(Lock::acquire(d)?),
        None => None,
    };
    let report = match ingested {
        Some((groups, pct)) => run_ingested(o, groups, pct, &base, lock.is_some())?,
        None => Runner::new(o)?.run(&base, &mut lock)?,
    };
    if let Some(l) = lock {
        l.release()?;
    }
    let code = exit_status(&report);
    Ok((report, code))
}

/// Host load before the run, its peak, and the latest reading.
#[derive(Default)]
pub struct Load {
    pub before: Option<f64>,
    pub peak: Option<f64>,
    pub after: Option<f64>,
}

impl Load {
    fn sample(&mut self, limit: Option<f64>, phase: &str) -> Result<(), Failure> {
        let now = host::load_1m();
        self.record(now);
        check_load(now, limit, phase)
    }

    /// Unreadable and impossible values are skipped, and replaced where one was stored.
    pub fn record(&mut self, now: Option<f64>) {
        let valid = |v: &f64| v.is_finite() && *v >= 0.0;
        let Some(v) = now.filter(valid) else { return };
        self.before = self.before.filter(valid).or(now);
        self.peak = Some(self.peak.filter(valid).map_or(v, |p| p.max(v)));
        self.after = now;
    }
}

/// Thresholds below 0.01 need more digits to be recognizable.
fn load_decimals(limit: f64) -> usize {
    if limit > 0.0 && limit < 0.01 { 4 } else { 2 }
}

pub fn check_load(now: Option<f64>, limit: Option<f64>, phase: &str) -> Result<(), Failure> {
    let Some(limit) = limit else { return Ok(()) };
    if !limit.is_finite() || limit < 0.0 {
        return Err(Kind::LoadTooHigh.because("--max-load must be a non-negative finite number"));
    }
    let limit = if limit == 0.0 { 0.0 } else { limit };
    let mut dec = load_decimals(limit);
    let Some(cur) = now else {
        let l = fixed(limit, dec);
        return Err(Kind::LoadTooHigh.because(format!(
            "unable to read host 1-minute load average on this platform (--max-load {l}) ({phase})"
        )));
    };
    if cur.is_finite() && cur <= limit {
        return Ok(());
    }
    // Widen until the message does not claim that a number exceeds itself.
    while dec < 18 && fixed(cur, dec) == fixed(limit, dec) {
        dec += 1;
    }
    let (mut c, mut l) = (fixed(cur, dec), fixed(limit, dec));
    if c == l {
        (c, l) = (format!("{cur:?}"), format!("{limit:?}"));
    }
    Err(Kind::LoadTooHigh.because(format!(
        "host 1-minute load average {c} exceeds --max-load {l} ({phase})"
    )))
}

pub fn skipped(sorted: bool) -> Parity {
    Parity {
        status: "SKIPPED".into(),
        matches_baseline: true,
        sorted,
        ..Default::default()
    }
}

fn algorithm(sha256: bool) -> &'static str {
    if sha256 { "sha256" } else { "blake3" }
}
pub fn algorithm_label(sha256: bool) -> &'static str {
    if sha256 { "SHA-256" } else { "BLAKE3" }
}

#[derive(Clone, Copy)]
pub struct Capture {
    pub exit: i32,
    pub bytes: u64,
    pub digest: Digest,
}

/// Parity record of a candidate; the baseline is compared with itself.
pub fn judge_parity(base: Capture, cand: Capture, sorted: bool, sha256: bool) -> Parity {
    let (ch, bh) = (hex(&cand.digest), hex(&base.digest));
    let mut why = vec![];
    if cand.exit != base.exit {
        why.push(format!(
            "exit {} != baseline {}",
            exit_code(cand.exit),
            exit_code(base.exit)
        ));
    }
    if cand.bytes != base.bytes {
        why.push(format!(
            "stdout {} B != baseline {} B",
            cand.bytes, base.bytes
        ));
    } else if ch != bh {
        let n = if sha256 { 64 } else { 16 };
        why.push(format!(
            "stdout {} {} != baseline {}",
            algorithm_label(sha256),
            &ch[..n],
            &bh[..n]
        ));
    }
    Parity {
        checked: true,
        status: if why.is_empty() { "PASS" } else { "DIFFER" }.into(),
        matches_baseline: why.is_empty(),
        exit_code: cand.exit,
        stdout_bytes: cand.bytes,
        stdout_blake3: if sha256 { String::new() } else { ch.clone() },
        sorted,
        reason: why.join("; "),
        parity_hash: Some(algorithm(sha256).into()),
        digest: Some(ch),
    }
}

/// Applies `--env`: an override replaces the first entry with its key, a new key goes to the end.
pub fn merge_env(mut env: Vec<Vec<u8>>, overrides: &[String]) -> Vec<Vec<u8>> {
    for kv in overrides {
        let key = &kv.as_bytes()[..=kv.find('=').expect("validated by the CLI")];
        match env.iter_mut().find(|e| e.starts_with(key)) {
            Some(e) => *e = kv.clone().into(),
            None => env.push(kv.clone().into()),
        }
    }
    env
}

/// `PATH` as the child sees it.
pub fn child_path<'a>(env: &'a [String], fallback: &'a str) -> &'a str {
    let set = env.iter().rev().find_map(|e| e.strip_prefix("PATH="));
    set.unwrap_or(fallback)
}

/// The entries as text, for the code that only looks up variables.
fn env_text(env: &[Vec<u8>]) -> Vec<String> {
    env.iter()
        .map(|e| String::from_utf8_lossy(e).into_owned())
        .collect()
}

/// A live run.
struct Runner<'a> {
    o: &'a Options,
    /// The child's environment.
    env: Vec<CString>,
    /// Program per command, resolved once so launches never search `PATH`.
    programs: Vec<String>,
    binaries: Vec<Option<BinaryMeta>>,
    /// Identity of each scanned binary, while it is still trusted.
    targets: Vec<Option<Target>>,
    /// `PATH` used to look up binaries.
    lookup: String,
    notes: Vec<String>,
    load: Load,
    samples: Vec<Vec<Sample>>,
    /// Largest own RSS that masked a child's measurement, per command.
    floors: Vec<u64>,
    min_pct: Option<f64>,
    last: Option<u64>,
}

impl<'a> Runner<'a> {
    fn new(o: &'a Options) -> Result<Runner<'a>, Failure> {
        let n = o.commands.len();
        let raw_env = merge_env(crate::exec::inherited_env(), &o.env);
        let env = env_text(&raw_env);
        let path = std::env::var("PATH").unwrap_or("/usr/local/bin:/usr/bin:/bin".into());
        let mut r = Runner {
            o,
            env: raw_env
                .into_iter()
                .map(|e| CString::new(e).expect("the CLI rejects embedded NULs"))
                .collect(),
            programs: vec![],
            binaries: vec![],
            targets: vec![],
            // A shell searches with the child's PATH, a direct launch with ours.
            lookup: match &o.shell {
                None => path.clone(),
                Some(_) => child_path(&env, &path).into(),
            },
            notes: vec![],
            load: Load::default(),
            samples: vec![vec![]; n],
            floors: vec![0; n],
            min_pct: None,
            last: None,
        };
        r.load.sample(o.max_load, "before run")?;
        if o.strict_mux && !o.hw {
            r.notes
                .push("--strict-hw-mux has no effect on live runs without --hw".into());
        }
        for c in &o.commands {
            let prog = &c.argv[0];
            r.programs.push(match &o.shell {
                Some(_) => prog.clone(),
                None => resolve_exec(prog, &path).map_err(|e| {
                    Kind::InvalidPath.because(format!(
                        "failed to resolve executable '{prog}' from PATH: {e}"
                    ))
                })?,
            });
        }
        let opaque = o
            .shell
            .as_ref()
            .is_some_and(|s| !is_known_shell(crate::binary::basename(s)));
        for (i, c) in o.commands.iter().enumerate() {
            let found = if opaque && c.bin.is_none() {
                None
            } else {
                inspect_command(c, r.direct(i), o.cwd.as_deref(), &r.lookup)
                    .map_err(|m| Kind::InvalidBinary.because(m))?
            };
            let (b, t) = found.unzip();
            r.binaries.push(b);
            r.targets.push(t);
        }
        let scan = isa::Env {
            path: &path,
            cwd: o.cwd.as_deref(),
            child: (!o.env.is_empty()).then_some(&env),
        };
        let notes = isa::apply(&mut r.binaries, &r.targets, o.isa, o.isa_deps, &scan)?;
        r.notes.extend(notes);
        Ok(r)
    }

    /// The resolved program of a direct launch.
    fn direct(&self, i: usize) -> Option<&str> {
        self.o.shell.is_none().then(|| self.programs[i].as_str())
    }

    fn launch<'b>(&'b self, program: &'b str, argv: &'b [String], stdin: &'b str) -> Launch<'b> {
        Launch {
            program,
            argv,
            env: &self.env,
            stdin,
            cwd: self.o.cwd.as_deref(),
        }
    }

    fn launch_command(&self, i: usize) -> Launch<'_> {
        let stdin = self.o.stdin.as_deref().unwrap_or("/dev/null");
        self.launch(&self.programs[i], &self.o.commands[i].argv, stdin)
    }

    fn hook(&self, h: &Option<Hook>, flag: &str) -> Result<(), Failure> {
        let Some(h) = h else { return Ok(()) };
        let l = self.launch(&h.argv[0], &h.argv, "/dev/null");
        match l.run(Stdout::Null, None) {
            Ok(r) if r.usage.exit_code == 0 => Ok(()),
            Ok(r) => Err(Kind::Process.because(format!(
                "{flag} command '{}' failed with exit {}",
                h.raw,
                exit_code(r.usage.exit_code)
            ))),
            // A hook always runs through a shell.
            Err(Error::Init(e) | Error::Spawn(e)) => Err(Kind::Process.because(format!(
                "{flag}: {}",
                spawn_error(&h.raw, &h.argv[0], &e, false)
            ))),
            Err(Error::Wait(e)) => {
                Err(Kind::Process.because(format!("{flag}: wait4 failed: {}", os_text(&e))))
            }
            Err(Error::Pipe(e) | Error::Read(e)) => {
                Err(Kind::Process.because(format!("{flag}: {}", os_text(&e))))
            }
        }
    }

    /// Runs `f` between the command's hooks. Cleanup follows every prepared attempt, but its own
    /// failure never hides the attempt's.
    fn attempt<T>(
        &mut self,
        i: usize,
        f: impl FnOnce(&Self) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let c = &self.o.commands[i];
        self.hook(&c.prepare, "--prepare")?;
        let res = match self.recheck(i) {
            Ok(()) => f(self),
            Err(e) => Err(e),
        };
        let cleaned = self.hook(&c.cleanup, "--cleanup");
        let v = res?;
        cleaned?;
        Ok(v)
    }

    /// Notices that a scanned binary changed since. Fatal only under `--forbid-avx512`.
    fn recheck(&mut self, i: usize) -> Result<(), Failure> {
        let (meta, target) = (self.binaries[i].as_ref(), self.targets[i].as_ref());
        let Some((t, shown)) = isa::recheck_target(self.o.isa, meta, target) else {
            return Ok(());
        };
        let (c, cwd) = (&self.o.commands[i], self.o.cwd.as_deref());
        let res = isa::recheck(c, t, shown, self.direct(i), cwd, &self.lookup);
        match res {
            Ok(()) => Ok(()),
            Err(e) if self.o.isa == Mode::Forbid => Err(e),
            Err(e) => {
                let b = self.binaries[i].as_mut().expect("checked above");
                (b.zmm_insns, b.ymm_insns, b.disasm_lines) = (None, None, None);
                b.isa_note = Some("unverified: binary changed before execution".into());
                self.targets[i] = None;
                self.notes.push(format!("{} (unverified)", e.message));
                Ok(())
            }
        }
    }

    fn launch_failure(&self, i: usize, e: Error, parity: bool) -> Failure {
        let c = &self.o.commands[i];
        let (label, prog) = (&c.label, &self.programs[i]);
        Kind::Process.because(match e {
            Error::Init(e) => format!(
                "failed to configure spawn actions for '{label}': {}",
                os_text(&e)
            ),
            Error::Spawn(e) => spawn_error(&c.raw, prog, &e, self.o.shell.is_none()),
            Error::Pipe(e) if parity => {
                format!("pipe failed for parity check: {}", os_text(&e))
            }
            Error::Pipe(e) => format!("pipe failed for '{label}': {}", os_text(&e)),
            Error::Read(e) if parity => format!(
                "failed reading stdout during parity check for '{label}': {}",
                os_text(&e)
            ),
            Error::Read(e) => {
                format!("failed reading stdout pipe for '{label}': {}", os_text(&e))
            }
            Error::Wait(e) if parity => format!(
                "wait4 failed during parity check for '{label}': {}",
                os_text(&e)
            ),
            Error::Wait(e) => format!("wait4 failed for '{label}': {}", os_text(&e)),
        })
    }

    fn capture(&mut self, i: usize) -> Result<Capture, Failure> {
        self.attempt(i, |s| {
            let mut h = Hasher::new(s.o.sha256, s.o.verify_sort);
            let r = s
                .launch_command(i)
                .run(Stdout::Hash(&mut h), None)
                .map_err(|e| s.launch_failure(i, e, true))?;
            Ok(Capture {
                exit: r.usage.exit_code,
                bytes: r.stdout_bytes,
                digest: r.digest,
            })
        })
    }

    fn time(&mut self, i: usize, hw: Option<&Counters>) -> Result<Outcome, Failure> {
        self.attempt(i, |s| {
            let out = if s.o.pipe {
                Stdout::Drain
            } else {
                Stdout::Null
            };
            s.launch_command(i)
                .run(out, hw)
                .map_err(|e| s.launch_failure(i, e, false))
        })
    }

    /// One timed slot: run, check, record.
    fn slot(
        &mut self,
        i: usize,
        round: u64,
        seq: u64,
        hw: Option<&Counters>,
        disqualified: &[bool],
    ) -> Result<(), Failure> {
        let r = self.time(i, hw)?;
        let u = r.usage;
        let label = &self.o.commands[i].label;
        if u.exit_code != 0 && !self.o.ignore_failure && !disqualified[i] {
            return Err(Kind::CommandFailed.because(format!(
                "command '{label}' failed on run {} with exit {} (pass -i/--ignore-failure to ignore)",
                round + 1,
                exit_code(u.exit_code)
            )));
        }
        let (en, run) =
            r.hw.map_or((None, None), |h| (h.time_enabled, h.time_running));
        if hw.is_some() {
            let src = format!("live sample '{label}' (round {round}, seq {seq})");
            check_mux(&src, true, en, run, self.o.strict_mux, &mut self.min_pct)
                .map_err(|m| Kind::HwMuxFailed.because(m))?;
        }
        let mut rss = u.peak_rss;
        let floor = host::rss_floor();
        if rss_is_floored(rss, floor) {
            rss = 0;
            self.floors[i] = self.floors[i].max(floor);
        }
        self.samples[i].push(Sample {
            round,
            seq,
            wall_ns: r.wall_ns,
            peak_rss_bytes: rss,
            user_ns: u.user_ns,
            sys_ns: u.sys_ns,
            minor_faults: Some(u.minor),
            major_faults: Some(u.major),
            voluntary_csw: Some(u.vcsw),
            involuntary_csw: Some(u.icsw),
            exit_code: u.exit_code,
            predecessor: self.last,
            hw: r.hw,
            hw_time_enabled: en,
            hw_time_running: run,
            hw_mux_status: MuxStatus::of(en, run),
            page_faults: Some(u.minor.saturating_add(u.major)),
        });
        self.last = Some(i as u64);
        Ok(())
    }

    fn check_parity(
        &mut self,
        lock: &mut Option<Lock>,
    ) -> Result<(Vec<Parity>, Vec<bool>), Failure> {
        let o = self.o;
        let n = o.commands.len();
        if !o.verify.unwrap_or(n >= 2) {
            return Ok((vec![skipped(o.verify_sort); n], vec![false; n]));
        }
        let mut caps = vec![];
        for i in 0..n {
            let c = self.capture(i)?;
            if i == 0 && c.exit != 0 && !o.ignore_failure {
                return Err(Kind::CommandFailed.because(format!(
                    "baseline command '{}' failed with exit {} (pass -i/--ignore-failure if non-zero exit is expected)",
                    o.commands[0].label,
                    exit_code(c.exit)
                )));
            }
            renew(lock)?;
            caps.push(c);
        }
        let mut all: Vec<Parity> = caps
            .iter()
            .map(|c| judge_parity(caps[0], *c, o.verify_sort, o.sha256))
            .collect();
        if n >= 2 {
            all[0].status = "BASELINE".into();
        }
        let dq = all.iter().map(|p| !p.matches_baseline).collect();
        Ok((all, dq))
    }

    fn warm_up(&mut self, dq: &[bool], lock: &mut Option<Lock>) -> Result<(), Failure> {
        for w in 0..self.o.warmup {
            // Alternating directions keeps caches equally warm for every command.
            for i in round_order(dq.len(), w, Order::Abba, &mut Rng::seeded(0)) {
                let code = self.time(i, None)?.usage.exit_code;
                if code != 0 && !self.o.ignore_failure && !dq[i] {
                    return Err(Kind::CommandFailed.because(format!(
                        "command '{}' failed during warmup with exit {} (pass -i/--ignore-failure to ignore)",
                        self.o.commands[i].label,
                        exit_code(code)
                    )));
                }
                renew(lock)?;
            }
        }
        Ok(())
    }

    /// Runs the timed rounds and returns how many completed.
    fn measure(&mut self, dq: &[bool], lock: &mut Option<Lock>) -> Result<u64, Failure> {
        let o = self.o;
        let n = dq.len();
        let hw = o.hw.then(Counters::open).flatten();
        if o.hw && hw.is_none() {
            let why = if cfg!(target_os = "linux") {
                "hardware PMU counters unavailable (perf_event_open refused or unsupported; check /proc/sys/kernel/perf_event_paranoid)"
            } else {
                "hardware PMU counters for child processes require Linux (perf_event_open)"
            };
            if o.strict_mux {
                return Err(Kind::HwMuxFailed.because(format!("--strict-hw-mux: {why}")));
            }
            self.notes.push(format!("--hw: {why}"));
        }
        let seed = o.seed.unwrap_or(DEFAULT_SEED);
        let min = o.runs.unwrap_or(o.min_runs);
        if o.min_time_ns == 0 {
            for (seq, (round, i)) in build(n, min, o.order, seed).into_iter().enumerate() {
                self.slot(i, round, seq as u64, hw.as_ref(), dq)?;
                renew(lock)?;
                if (seq + 1) % n == 0 {
                    let phase = format!("after round {}", (seq + 1) / n);
                    self.load.sample(o.max_load, &phase)?;
                }
            }
            return Ok(min);
        }
        let max = effective_max_runs(n as u64, min, o.max_runs);
        let mut rng = Rng::seeded(seed);
        let (mut done, mut seq) = (0, 0);
        let start = now_ns();
        while should_continue(
            done,
            min,
            max,
            now_ns().saturating_sub(start),
            o.min_time_ns,
        ) {
            for i in round_order(n, done, o.order, &mut rng) {
                self.slot(i, done, seq, hw.as_ref(), dq)?;
                seq += 1;
                renew(lock)?;
            }
            done += 1;
            self.load
                .sample(o.max_load, &format!("after round {done}"))?;
        }
        Ok(done)
    }

    /// Replaces RSS readings masked by our own with one ptrace measurement per command.
    fn fix_rss(&mut self, lock: &mut Option<Lock>) -> Result<Vec<RssSource>, Failure> {
        let mut out = vec![];
        let mut denied = false;
        let mut unprobed = 0;
        for i in 0..self.samples.len() {
            let real = self.samples[i]
                .iter()
                .filter(|s| s.peak_rss_bytes > 0)
                .count() as u64;
            let plain = if real > 0 { "wait4" } else { "none" };
            let floor = self.floors[i];
            if floor == 0 {
                out.push(RssSource {
                    floor: None,
                    probes: real,
                    method: plain,
                });
                continue;
            }
            let probe = if denied {
                Probe::Denied
            } else {
                let p = self.attempt(i, |s| Ok(host::probe_rss(&s.launch_command(i))))?;
                renew(lock)?;
                p
            };
            if let Probe::Measured(b) = probe {
                fill_floored_rss(&mut self.samples[i], b);
                let method = if real > 0 { "mixed" } else { "ptrace_vmhwm" };
                out.push(RssSource {
                    floor: None,
                    probes: real + 1,
                    method,
                });
                continue;
            }
            denied |= matches!(probe, Probe::Denied);
            unprobed = floor.max(unprobed);
            let method = if real > 0 { plain } else { "floored" };
            out.push(RssSource {
                floor: Some(floor),
                probes: real,
                method,
            });
        }
        if unprobed > 0 {
            self.notes.push(format!("Peak RSS: Linux wait4 ru_maxrss stayed at or below hbench's own peak RSS ({}) and ptrace probing was unavailable; affected rows show <= <floor> (0 in JSON)", fmt_bytes(unprobed)));
        }
        Ok(out)
    }

    fn run(mut self, base: &[BaselineRow], lock: &mut Option<Lock>) -> Result<Report, Failure> {
        let o = self.o;
        let mut info = host::detect();
        let stat = host::cpu_stat();
        let _pin = o.pin.map(host::pin).transpose()?;
        let (parities, dq) = self.check_parity(lock)?;
        self.warm_up(&dq, lock)?;
        let runs = self.measure(&dq, lock)?;
        let rss = self.fix_rss(lock)?;
        let steal = host::steal_pct(stat, host::cpu_stat());
        self.load.sample(o.max_load, "after run")?;
        info.load_1m = self.load.before;
        info.loadavg_before_1m = self.load.before;
        info.loadavg_peak_1m = self.load.peak;
        info.loadavg_after_1m = self.load.after;
        info.steal_pct = steal;
        if let Some(p) = self.load.peak.filter(|p| *p > HIGH_LOAD) {
            self.notes.push(format!(
                "high host load: peak 1-minute load average was {} (> 1.0); timings may be noisy",
                fixed(p, 2)
            ));
        }
        let mut arms = vec![];
        let rest = parities
            .into_iter()
            .zip(rss)
            .zip(self.binaries)
            .zip(self.samples);
        for (i, (((parity, rss), binary), samples)) in rest.enumerate() {
            arms.push(Arm {
                name: o.commands[i].label.clone(),
                raw: o.commands[i].raw.clone(),
                parity,
                disqualified: dq[i],
                binary,
                samples,
                rss,
                bytes: o.bytes,
                coded_bytes: o.coded_bytes.get(i).copied(),
            });
        }
        let seed = match o.order {
            Order::Random => Some(o.seed.unwrap_or(DEFAULT_SEED)),
            _ => o.seed,
        };
        let config = ConfigSummary {
            warmup: o.warmup,
            runs,
            order: o.order.label().into(),
            seed,
            shell: o.shell.clone().unwrap_or("none".into()),
            verify: o.verify.unwrap_or(arms.len() >= 2),
            max_load: o.max_load,
            locked: lock.is_some(),
            ..base_config(o)
        };
        Ok(assemble(
            o,
            info,
            config,
            arms,
            self.min_pct,
            self.notes,
            base,
        ))
    }
}

/// Whether a child's peak cannot be told from ours. `floor` is our own peak on Linux and zero where
/// a child is measured alone.
pub fn rss_is_floored(child: u64, floor: u64) -> bool {
    floor > 0 && child > 0 && child <= floor
}

pub fn fill_floored_rss(samples: &mut [Sample], measured: u64) {
    for s in samples.iter_mut().filter(|s| s.peak_rss_bytes == 0) {
        s.peak_rss_bytes = measured;
    }
}

fn renew(lock: &mut Option<Lock>) -> Result<(), Failure> {
    lock.as_mut().map_or(Ok(()), Lock::renew_if_due)
}

/// The settings that live and ingested runs record alike.
fn base_config(o: &Options) -> ConfigSummary {
    ConfigSummary {
        verify_sort: o.verify_sort,
        ignore_failure: o.ignore_failure,
        cwd: o.cwd.clone(),
        stdin_file: o.stdin.clone(),
        hw: o.hw,
        pinned_cpu: o.pin,
        isa_mode: match o.isa {
            Mode::Off => None,
            Mode::Check => Some("check".into()),
            Mode::Forbid => Some("forbid-avx512".into()),
        },
        isa_deps: (o.isa != Mode::Off).then_some(o.isa_deps),
        tier: o.tier.clone(),
        cpu_target: o.cpu_target.clone(),
        bytes: o.bytes,
        strict_hw_mux: o.strict_mux.then_some(true),
        ..Default::default()
    }
}

/// Why a run does not qualify as publishable; empty when it does.
pub fn tier_reasons(c: &ConfigSummary) -> Vec<String> {
    let mut why = vec![];
    match c.max_load {
        None => why.push("missing --max-load (requires <= 0.5)".into()),
        Some(l) if l > 0.5 => {
            why.push(format!(
                "--max-load {} exceeds 0.5",
                fixed(l, load_decimals(l))
            ));
        }
        _ => {}
    }
    if !c.locked {
        why.push("missing --lock".into());
    }
    if c.runs < 10 {
        why.push(format!("runs ({}) < 10", c.runs));
    }
    if c.pinned_cpu.is_none() {
        why.push("missing --pin".into());
    }
    why
}

fn wall_ns(s: &[Sample]) -> Vec<f64> {
    s.iter().map(|s| s.wall_ns as f64).collect()
}

/// Paired verdict for `cand` against `base`, matching samples by run order.
pub fn speedup(base: &[Sample], cand: &[Sample]) -> judge::Verdict {
    judge::analyze(cand.iter().zip(base).map(|(c, b)| (c.wall_ns, b.wall_ns)))
}
pub fn unpaired(a: &[Sample], b: &[Sample]) -> welch::Welch {
    welch::welch(&wall_ns(a), &wall_ns(b))
}

/// 1 when a command was disqualified or the regression gate tripped.
pub fn exit_status(r: &Report) -> u8 {
    let ok = r.parity_ok && !r.comparison.as_ref().is_some_and(|c| c.failed);
    u8::from(!ok)
}

/// Baseline over candidate, like the speedup ratio.
pub fn instructions_ratio(base: Option<u64>, cand: Option<u64>) -> Option<f64> {
    let (b, c) = (base?, cand.filter(|c| *c > 0)?);
    Some(b as f64 / c as f64)
}

/// `(MiB/s, MB/s)` for an input of `bytes`.
pub fn throughput(bytes: Option<u64>, median_s: f64) -> (Option<f64>, Option<f64>) {
    let rate = |unit: f64| {
        let b = bytes.filter(|b| *b > 0 && median_s > 0.0)?;
        Some(b as f64 / unit / median_s).filter(|r| r.is_finite())
    };
    (rate(1_048_576.0), rate(1_000_000.0))
}

/// Output size over input size, and the size change against the baseline in percent.
pub fn coded_metrics(
    bytes: Option<u64>,
    coded: Option<u64>,
    base_coded: Option<u64>,
    index: usize,
) -> (Option<f64>, Option<f64>) {
    let c = coded.map(|c| c as f64);
    let ratio = c.zip(bytes.filter(|b| *b > 0)).map(|(c, b)| c / b as f64);
    let delta = c
        .zip(base_coded.filter(|b| index > 0 && *b > 0))
        .map(|(c, b)| (c - b as f64) / b as f64 * 100.0);
    (ratio, delta)
}

/// The least trustworthy counter reading of any sample.
pub fn worst_mux<'a>(samples: impl Iterator<Item = &'a Sample> + Clone) -> MuxStatus {
    [MuxStatus::Scaled, MuxStatus::Resident]
        .into_iter()
        .find(|s| samples.clone().any(|x| x.hw_mux_status == *s))
        .unwrap_or_default()
}

pub fn assemble(
    o: &Options,
    host: HostInfo,
    mut config: ConfigSummary,
    arms: Vec<Arm>,
    min_pct: Option<f64>,
    notes: Vec<String>,
    base_rows: &[BaselineRow],
) -> Report {
    let base_bad = arms.first().is_some_and(|a| a.disqualified);
    let base_samples = arms.first().map_or(vec![], |a| a.samples.clone());
    let base_coded = arms.first().and_then(|a| a.coded_bytes);
    let mut base_ins = None;
    let parity_ok = arms.iter().all(|a| !a.disqualified);
    let mux_status = worst_mux(arms.iter().flat_map(|a| &a.samples));
    let mut rows = vec![];
    let mut results = vec![];
    for (i, a) in arms.into_iter().enumerate() {
        let (stats, mut res, mut warnings) = stats::summarize(&a.samples, config.warmup);
        if a.disqualified {
            warnings.push(format!(
                "DISQUALIFIED from speedup ratios: {}",
                a.parity.reason
            ));
        }
        let scored = i > 0 && !base_bad && !a.disqualified;
        let mut hw = stats::summarize_hw(&a.samples);
        if let Some(h) = &mut hw {
            if i == 0 && !base_bad {
                base_ins = h.instructions_median;
            }
            let ratio = instructions_ratio(base_ins, h.instructions_median);
            h.instructions_ratio = ratio.filter(|_| scored);
        }
        if res.peak_rss_median_bytes == 0 {
            res.peak_rss_floor_bytes = a.rss.floor;
        }
        res.rss_probe_samples = a.rss.probes;
        res.rss_method = a.rss.method.into();
        let samples_s: Vec<f64> = a.samples.iter().map(|s| s.wall_ns as f64 / 1e9).collect();
        if o.compare.is_some() {
            rows.push(compare::row(
                i,
                &a.name,
                a.disqualified,
                stats.median_s,
                &samples_s,
                base_rows,
            ));
        }
        let (mib_per_sec, mb_per_sec) = throughput(a.bytes, stats.median_s);
        let (ratio, size_delta_pct) = coded_metrics(a.bytes, a.coded_bytes, base_coded, i);
        results.push(CommandReport {
            index: i as u64,
            command: a.raw,
            is_baseline: i == 0,
            disqualified: a.disqualified,
            parity: a.parity,
            binary: a.binary,
            stats,
            resources: res,
            hw,
            speedup: scored.then(|| speedup(&base_samples, &a.samples)),
            welch: scored.then(|| unpaired(&base_samples, &a.samples)),
            warnings,
            bytes: a.bytes,
            mib_per_sec,
            mb_per_sec,
            coded_bytes: a.coded_bytes,
            ratio,
            size_delta_pct,
            samples: a.samples,
            samples_s,
            name: a.name,
        });
    }
    config.parity_hash = config.verify.then(|| algorithm(o.sha256).into());
    let reasons = tier_reasons(&config);
    Report {
        schema: SCHEMA.into(),
        version: VERSION.into(),
        host,
        parity_checked: config.verify,
        config,
        parity_ok,
        results,
        comparison: o
            .compare
            .as_ref()
            .map(|p| compare::finish(rows, p, o.fail_on_regression)),
        caveats: o.caveats.clone(),
        hw_mux_min_pct: min_pct,
        hw_mux_status: mux_status,
        publication_tier: if reasons.is_empty() {
            "publishable"
        } else {
            "exploratory"
        }
        .into(),
        tier_reasons: reasons,
        notes,
    }
}

/// Parity of ingested groups, from the exit codes and digests their records claim.
pub fn ingested_parity(o: &Options, groups: &[Group]) -> Result<Vec<Parity>, Failure> {
    let base = &groups[0];
    let has = |g: &Group| g.all_digests && g.digest.is_some();
    let base_bad = !base.conflict.is_empty();
    if !base_bad && base.exit != 0 && !o.ignore_failure {
        return Err(Kind::CommandFailed.because(format!(
            "baseline command '{}' failed with exit {} (pass -i/--ignore-failure if non-zero exit is expected)",
            base.name,
            exit_code(base.exit)
        )));
    }
    let mut out = vec![];
    for (i, g) in groups.iter().enumerate() {
        let mut why = vec![];
        if !g.conflict.is_empty() {
            why.push(g.conflict.clone());
        }
        let mut undigested = false;
        if i == 0 {
            if why.is_empty() && !has(g) {
                undigested = true;
                why.push("missing digest (pass --no-verify to skip parity)".into());
            }
        } else if base_bad {
            why.push(format!("baseline '{}' was disqualified", base.name));
        } else {
            if g.exit != base.exit {
                why.push(format!(
                    "exit {} != baseline {}",
                    exit_code(g.exit),
                    exit_code(base.exit)
                ));
            }
            match (base.stdout_bytes, g.stdout_bytes) {
                (Some(b), Some(c)) if b != c => {
                    why.push(format!("stdout {c} B != baseline {b} B"));
                }
                (Some(_), None) => {
                    why.push("missing stdout_bytes while baseline provided one".into());
                }
                (None, Some(_)) => {
                    why.push("provided stdout_bytes while baseline omitted one".into());
                }
                _ => {}
            }
            match (&base.digest, &g.digest) {
                (Some(b), Some(c)) if b != c => why.push(format!(
                    "stdout {} {c} != baseline {b}",
                    algorithm_label(o.sha256)
                )),
                (Some(_), None) => why.push("missing digest while baseline provided one".into()),
                (None, Some(_)) => why.push("provided digest while baseline omitted one".into()),
                (None, None) => {
                    undigested = true;
                    why.push(
                        "missing digest on both sides (pass --no-verify to skip parity)".into(),
                    );
                }
                _ => {}
            }
        }
        let ok = why.is_empty() && has(base) && has(g);
        let status = if ok {
            match (i, groups.len()) {
                (0, 2..) => "BASELINE",
                _ => "PASS",
            }
        } else if i > 0 && base_bad && g.conflict.is_empty() {
            "BASELINE_DISQUALIFIED"
        } else if undigested && why.len() == 1 {
            "UNVERIFIED"
        } else {
            "DIFFER"
        };
        out.push(Parity {
            checked: has(base) && has(g),
            status: status.into(),
            matches_baseline: ok,
            exit_code: g.exit,
            stdout_bytes: g.stdout_bytes.unwrap_or(0),
            stdout_blake3: g.digest.clone().filter(|_| !o.sha256).unwrap_or_default(),
            sorted: o.verify_sort,
            reason: why.join("; "),
            parity_hash: has(g).then(|| algorithm(o.sha256).into()),
            digest: g.digest.clone(),
        });
    }
    Ok(out)
}

fn run_ingested(
    o: &Options,
    groups: Vec<Group>,
    min_pct: Option<f64>,
    base: &[BaselineRow],
    locked: bool,
) -> Result<Report, Failure> {
    let n = groups.len();
    let path = std::env::var("PATH").unwrap_or("/usr/local/bin:/usr/bin:/bin".into());
    let mut notes = vec![];
    if o.max_load.is_some() {
        notes.push("--max-load ignored for offline --ingest-jsonl input (analysis host load is not sampled)".to_string());
    }
    let (mut binaries, mut targets) = (vec![None; n], vec![None; n]);
    for (i, bin) in o.bins.iter().enumerate() {
        let c = Command {
            label: groups[i].name.clone(),
            raw: String::new(),
            argv: vec![],
            bin: Some(bin.clone()),
            prepare: None,
            cleanup: None,
        };
        let found = inspect_command(&c, None, o.cwd.as_deref(), &path)
            .map_err(|m| Kind::InvalidBinary.because(m))?;
        (binaries[i], targets[i]) = found.unzip();
    }
    let env = env_text(&merge_env(crate::exec::inherited_env(), &o.env));
    let scan = isa::Env {
        path: &path,
        cwd: o.cwd.as_deref(),
        child: (!o.env.is_empty()).then_some(&env),
    };
    notes.extend(isa::apply(
        &mut binaries,
        &targets,
        o.isa,
        o.isa_deps,
        &scan,
    )?);
    let verify = o.verify.unwrap_or(n >= 2);
    let digests = groups.iter().all(|g| g.all_digests);
    if verify && !digests {
        notes.push("--ingest-jsonl: parity not checked because one or more samples lack a digest (pass --no-verify to skip parity)".into());
    }
    let parities = if verify {
        ingested_parity(o, &groups)?
    } else {
        vec![skipped(o.verify_sort); n]
    };
    if !o.ignore_failure {
        for (g, _) in groups
            .iter()
            .zip(&parities)
            .filter(|x| x.1.matches_baseline)
        {
            if let Some(s) = g.samples.iter().find(|s| s.exit_code != 0) {
                return Err(Kind::CommandFailed.because(format!(
                    "command '{}' failed in round {} with exit {} (pass -i/--ignore-failure to ignore)",
                    g.name,
                    s.round,
                    exit_code(s.exit_code)
                )));
            }
        }
    }
    let config = ConfigSummary {
        runs: groups[0].samples.len() as u64,
        order: "ingested".into(),
        shell: "none".into(),
        verify: verify && digests,
        locked,
        ingested_jsonl: Some(true),
        ..base_config(o)
    };
    let mut arms = vec![];
    for (i, ((g, parity), binary)) in groups.into_iter().zip(parities).zip(binaries).enumerate() {
        let measured = g.samples.iter().filter(|s| s.peak_rss_bytes > 0).count() as u64;
        arms.push(Arm {
            raw: g.name.clone(),
            name: g.name,
            disqualified: !parity.matches_baseline,
            parity,
            binary,
            samples: g.samples,
            rss: RssSource {
                floor: None,
                probes: measured,
                method: if measured > 0 { "ingested" } else { "none" },
            },
            bytes: o.bytes.or(g.bytes),
            coded_bytes: o.coded_bytes.get(i).copied().or(g.coded_bytes),
        });
    }
    // The machine doing the analysis is not the one that was measured.
    let host = HostInfo {
        cpu_governor: None,
        smt_active: None,
        thp: None,
        ..host::detect()
    };
    Ok(assemble(o, host, config, arms, min_pct, notes, base))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_replace_in_place() {
        let env = vec![b"A=1".to_vec(), b"AB=2".to_vec()];
        let merged = merge_env(env, &["A=x=y".into(), "C=".into()]);
        assert_eq!(env_text(&merged), ["A=x=y", "AB=2", "C="]);
    }

    #[test]
    fn load_gate_messages_never_compare_equal_numbers() {
        assert!(check_load(Some(0.5), Some(0.5), "x").is_ok());
        assert!(check_load(None, None, "x").is_ok());
        let m = check_load(Some(0.500_1), Some(0.5), "before run").unwrap_err();
        assert_eq!(m.exit_code(), 2);
        assert_eq!(
            m.message,
            "host 1-minute load average 0.5001 exceeds --max-load 0.5000 (before run)"
        );
        assert!(
            check_load(None, Some(0.001), "x")
                .unwrap_err()
                .message
                .contains("0.0010")
        );
    }

    #[test]
    fn publication_needs_every_gate() {
        let mut c = ConfigSummary {
            max_load: Some(0.5),
            locked: true,
            runs: 10,
            pinned_cpu: Some(0),
            ..Default::default()
        };
        assert!(tier_reasons(&c).is_empty());
        c.max_load = Some(0.6);
        c.runs = 9;
        assert_eq!(
            tier_reasons(&c),
            ["--max-load 0.60 exceeds 0.5", "runs (9) < 10"]
        );
    }
}
