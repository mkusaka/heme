//! One test per test of upstream's `apps/bbench/bbench_tests.blood`, with the same inputs and
//! assertions. docs/tools/hbench.md maps the names and lists the ones that cannot be carried over.
mod cli_e2e;
mod ingest;
mod isa;
mod judge;
mod render;
mod stats;

use crate::binary::{Target, canonical};
use crate::cli::{self, Options};
use crate::compare;
use crate::opt::Stop;
use crate::suite::{self, Command};
use crate::types::*;
use std::path::Path;

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| s.to_string()).collect()
}

fn options(w: &[&str]) -> Options {
    match cli::parse(&words(w)) {
        Ok(o) => o,
        Err(Stop::Error(m) | Stop::Info(m)) => panic!("{w:?}: {m}"),
    }
}

fn rejected(w: &[&str]) -> bool {
    matches!(cli::parse(&words(w)), Err(Stop::Error(_)))
}

/// Runs a whole command line in this process and returns its exit code.
fn exec(w: &[&str]) -> u8 {
    crate::exec_words(&words(w))
}

fn run(w: &[&str]) -> Result<(Report, u8), Failure> {
    suite::run(&options(w))
}

/// The failure of a run that must fail with `kind`.
fn failure(w: &[&str], kind: Kind) -> String {
    let e = run(w).err().unwrap_or_else(|| panic!("{w:?} succeeded"));
    assert_eq!(e.kind, kind, "{}", e.message);
    e.message
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn report(path: &str) -> Report {
    serde_json::from_str(&read(path)).unwrap()
}

fn json(r: &Report) -> String {
    serde_json::to_string_pretty(r).unwrap() + "\n"
}

fn round_trip(r: &Report) {
    assert_eq!(serde_json::from_str::<Report>(&json(r)).unwrap(), *r);
}

fn terminal(r: &Report) -> String {
    crate::report::terminal(r, false, false)
}

/// A directory that disappears with the test, and paths inside it.
struct Dir(tempfile::TempDir);

impl Dir {
    fn new() -> Dir {
        Dir(tempfile::tempdir().unwrap())
    }
    fn root(&self) -> &str {
        self.0.path().to_str().unwrap()
    }
    fn at(&self, name: &str) -> String {
        format!("{}/{name}", self.root())
    }
    fn file(&self, name: &str, text: impl AsRef<[u8]>) -> String {
        let p = self.at(name);
        std::fs::write(&p, text).unwrap();
        p
    }
    fn exists(&self, name: &str) -> bool {
        Path::new(&self.at(name)).exists()
    }
    fn dir(&self, name: &str) -> String {
        let p = self.at(name);
        std::fs::create_dir(&p).unwrap();
        p
    }
    /// A file with the given permission bits.
    fn mode(&self, name: &str, text: &str, mode: u32) -> String {
        use std::os::unix::fs::PermissionsExt;
        let p = self.file(name, text);
        std::fs::set_permissions(&p, PermissionsExt::from_mode(mode)).unwrap();
        p
    }
    fn link(&self, target: &str, name: &str) -> String {
        let p = self.at(name);
        std::os::unix::fs::symlink(target, &p).unwrap();
        p
    }
}

fn real(path: &str) -> String {
    canonical(path).unwrap()
}

fn spec(raw: &str, argv: &[&str]) -> Command {
    Command {
        label: "c".into(),
        raw: raw.into(),
        argv: words(argv),
        bin: None,
        prepare: None,
        cleanup: None,
    }
}

fn shell_spec(raw: &str) -> Command {
    spec(raw, &["/bin/sh", "-c", raw])
}

fn target(path: &str) -> Target {
    Target::new(path, &std::fs::metadata(path).unwrap())
}

fn sample(round: u64, wall_ns: u64, rss: u64, user_ns: u64, sys_ns: u64) -> Sample {
    Sample {
        round,
        seq: round,
        wall_ns,
        peak_rss_bytes: rss,
        user_ns,
        sys_ns,
        minor_faults: Some(120 + round),
        major_faults: Some(0),
        voluntary_csw: Some(2),
        involuntary_csw: Some(1),
        page_faults: Some(120 + round),
        ..Default::default()
    }
}

/// Samples with these wall times and nothing else of interest.
fn walls(ns: &[u64]) -> Vec<Sample> {
    let one = |(i, w): (usize, &u64)| sample(i as u64, *w, 1024, 0, 0);
    ns.iter().enumerate().map(one).collect()
}

fn seconds(s: &[Sample]) -> Vec<f64> {
    s.iter().map(|s| s.wall_ns as f64 / 1e9).collect()
}

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn skipped() -> Parity {
    suite::skipped(false)
}

fn host() -> HostInfo {
    HostInfo {
        os: "Linux".into(),
        kernel: "6.12.0".into(),
        arch: "x86_64".into(),
        cpu: "Test Zen4".into(),
        cores: 16,
        ..Default::default()
    }
}

fn config(runs: u64) -> ConfigSummary {
    ConfigSummary {
        runs,
        order: "ABBA".into(),
        shell: "none".into(),
        ..Default::default()
    }
}

/// One result row, the first being the baseline.
fn result(index: u64, name: &str, parity: Parity, samples: Vec<Sample>) -> CommandReport {
    let (stats, resources, _) = crate::stats::summarize(&samples, 0);
    CommandReport {
        index,
        name: name.into(),
        command: name.into(),
        is_baseline: index == 0,
        disqualified: false,
        parity,
        binary: None,
        stats,
        resources,
        hw: None,
        speedup: None,
        welch: None,
        warnings: vec![],
        samples_s: seconds(&samples),
        samples,
        bytes: None,
        mib_per_sec: None,
        mb_per_sec: None,
        coded_bytes: None,
        ratio: None,
        size_delta_pct: None,
    }
}

fn suite_report(config: ConfigSummary, results: Vec<CommandReport>) -> Report {
    Report {
        schema: SCHEMA.into(),
        version: VERSION.into(),
        host: host(),
        config,
        parity_checked: false,
        parity_ok: true,
        results,
        comparison: None,
        caveats: vec![],
        hw_mux_min_pct: None,
        hw_mux_status: MuxStatus::Unavailable,
        publication_tier: "exploratory".into(),
        tier_reasons: vec![],
        notes: vec![],
    }
}

fn baseline(name: &str, median_s: f64, samples_s: &[f64]) -> Vec<BaselineRow> {
    vec![BaselineRow {
        name: name.into(),
        is_baseline: true,
        stats: BaselineStats {
            median_s,
            mean_s: median_s,
            p95_s: median_s,
            runs: samples_s.len() as u64,
            ..Default::default()
        },
        samples_s: samples_s.into(),
        ..Default::default()
    }]
}

fn load_error(path: &str) -> String {
    compare::load(path).err().expect("the baseline is unusable")
}
