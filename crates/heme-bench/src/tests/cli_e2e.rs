//! Option validation and complete runs that start real commands.
use super::*;
use crate::lock;

/// Runs with `--json` added and returns the exit code and the report.
fn exec_json(d: &Dir, name: &str, w: &[&str]) -> (u8, Report) {
    let p = d.at(name);
    let code = exec(&[w, &["--json", &p]].concat());
    (code, report(&p))
}

fn seqs(r: &Report, i: usize) -> Vec<u64> {
    r.results[i].samples.iter().map(|s| s.seq).collect()
}

#[test]
fn e2e_benchmark_verifies_parity_pass_abba_telemetry_binary_metadata_and_artifacts() {
    let d = Dir::new();
    let md = d.at("out.md");
    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "out.json", &[
        "--warmup", "1", "--runs", "4", "--order", "abba",
        "-n", "echo-a", "/bin/echo parity-payload-123",
        "-n", "echo-b", "sh -c 'printf \"parity-payload-123\\n\"'",
        "--markdown", &md,
    ]);
    assert_eq!(code, 0);
    assert!(read(&md).contains("`PASS` (BLAKE3 stdout + exit verified)"));
    assert!(r.parity_checked && r.parity_ok && r.results.len() == 2);
    let (a, b) = (&r.results[0], &r.results[1]);
    assert_eq!(
        (a.parity.status.as_str(), b.parity.status.as_str()),
        ("BASELINE", "PASS")
    );
    assert_eq!(a.parity.stdout_bytes, 19);
    assert_eq!(a.parity.stdout_blake3, b.parity.stdout_blake3);
    assert_eq!((a.stats.runs, b.stats.runs), (4, 4));
    assert_eq!(seqs(&r, 0), [0, 3, 4, 7]);
    assert_eq!(seqs(&r, 1), [1, 2, 5, 6]);
    assert!(a.resources.minor_faults_median.is_some());
    assert!(a.resources.page_faults_median.is_some());
    assert!(a.resources.peak_rss_median_bytes > 0 && b.resources.peak_rss_median_bytes > 0);
    assert!(a.binary.is_some() && b.speedup.is_some() && !b.disqualified);
}

#[test]
fn e2e_benchmark_flags_differ_disqualifies_mismatched_candidate_and_exits_1() {
    let d = Dir::new();
    let md = d.at("diff.md");
    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "diff.json", &[
        "--warmup", "0", "--runs", "2",
        "-n", "correct", "/bin/echo expected-answer",
        "-n", "cheater", "/bin/echo wrong-answer",
        "--markdown", &md,
    ]);
    assert_eq!(code, 1);
    assert!(r.parity_checked && !r.parity_ok);
    assert!(!r.results[0].disqualified && r.results[0].speedup.is_none());
    assert!(r.results[1].disqualified && r.results[1].speedup.is_none());
    assert_eq!(r.results[1].parity.status, "DIFFER");
    let md = read(&md);
    assert!(md.contains("FAIL") && md.contains("**DISQUALIFIED** (`DIFFER`)"));
}

#[test]
fn e2e_verify_sort_passes_unordered_output_and_hooks_env_stdin_cwd_ignore_failure_work() {
    let d = Dir::new();
    let input = d.file("input.txt", "from-stdin\n");
    d.file("seed.txt", "from-prepare-cwd\n");
    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "hooks.json", &[
        "--verify-sort", "--ignore-failure", "--warmup", "0", "--runs", "2",
        "--cwd", d.root(), "--stdin", &input, "--env", "BBENCH_E2E_KEY=magic42",
        "--prepare", "cp seed.txt live.txt", "--cleanup", "rm -f live.txt", "--shell", "sh",
        "-n", "order-1", "cat; cat live.txt; echo zeta; printenv BBENCH_E2E_KEY; echo alpha; exit 7",
        "-n", "order-2", "echo alpha; printenv BBENCH_E2E_KEY; cat live.txt; echo zeta; cat; exit 7",
    ]);
    assert_eq!(code, 0);
    assert!(!d.exists("live.txt") && r.parity_ok);
    let (a, b) = (&r.results[0].parity, &r.results[1].parity);
    assert_eq!((a.exit_code, b.exit_code), (7, 7));
    assert_eq!(a.stdout_blake3, b.stdout_blake3);
}

#[test]
fn e2e_exit_code_mismatch_disqualifies_min_runs_sets_floor_and_bad_paths_exit_2() {
    let d = Dir::new();
    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "exit_diff.json", &[
        "--warmup", "0", "--min-runs", "3", "--min-time", "0",
        "--bin", "/bin/sh", "--shell", "sh",
        "-n", "ok-base", "printf 'same-bytes\n'; exit 0",
        "-n", "bad-exit", "printf 'same-bytes\n'; exit 2",
    ]);
    assert_eq!(code, 1);
    assert!(!r.parity_ok && r.config.runs == 3);
    assert_eq!(r.results[0].binary.as_ref().unwrap().path, "/bin/sh");
    let c = &r.results[1];
    assert!(c.disqualified && c.parity.status == "DIFFER" && c.speedup.is_none());
    assert!(c.parity.reason.contains("exit 2 != baseline 0"));
    for flag in ["--cwd", "--stdin", "--bin"] {
        assert_eq!(exec(&[flag, &d.at("does-not-exist"), "/bin/true"]), 2);
    }
}

#[test]
fn e2e_compare_judges_a_saved_baseline_and_fails_only_on_a_crossed_significant_regression() {
    let d = Dir::new();
    // Five recorded runs of 100 ms against a baseline of about 1 us.
    let runs = d.file(
        "slow.jsonl",
        "{\"name\":\"tool\",\"wall_ns\":100000000}\n".repeat(5),
    );
    let base = d.file("slow_base.json", r#"{"schema":"bbench.v1","results":[{"index":0,"name":"tool","stats":{"median_s":0.000001},"samples_s":[0.000001,0.0000011,0.0000012,0.0000013,0.0000014]}]}"#);
    for gated in [true, false] {
        let mut w = vec!["--ingest-jsonl", &runs, "--compare", &base];
        if gated {
            w.extend(["--fail-on-regression", "5"]);
        }
        let (code, r) = exec_json(&d, "slow.json", &w);
        assert_eq!(code, u8::from(gated));
        let c = r.comparison.unwrap();
        assert!(c.failed == gated && c.regressions == 1);
        assert_eq!(c.fail_on_regression_pct, gated.then_some(5.0));
        let row = &c.rows[0];
        assert!(row.regression && row.delta_pct > 5.0 && row.p_value < 0.05);
        assert!(row.verdict.contains("slower"));
    }

    // Any real launch beats a 100 s baseline, so a zero-percent gate stays quiet.
    let base = d.file("fast_base.json", r#"{"schema":"bbench.v1","results":[{"index":0,"name":"/usr/bin/true","stats":{"median_s":100.0},"samples_s":[99.0,100.0,101.0,100.0,100.0]}]}"#);
    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "win.json", &[
        "--warmup", "0", "--runs", "3", "--compare", &base, "--fail-on-regression", "0", "/usr/bin/true",
    ]);
    assert_eq!(code, 0);
    let c = r.comparison.unwrap();
    assert!(!c.failed && c.regressions == 0);
    assert!(c.rows[0].ratio > 1.0 && c.rows[0].verdict.contains("faster"));

    assert_eq!(exec(&["--compare", &d.at("nope.json"), "/usr/bin/true"]), 2);
    let junk = d.file("junk.json", "not json at all");
    assert_eq!(exec(&["--compare", &junk, "/usr/bin/true"]), 2);
    assert!(rejected(&["--fail-on-regression", "5", "/bin/true"]));
    #[rustfmt::skip]
    assert!(rejected(&["--compare", "x.json", "--fail-on-regression", "-1", "/bin/true"]));
}

#[test]
fn e2e_compare_leaves_a_saved_differ_row_unscored_so_a_passing_rerun_cannot_trip_the_gate() {
    use crate::compare::{finish, row};
    let d = Dir::new();
    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "diff.json", &[
        "--warmup", "0", "--runs", "3",
        "-n", "correct", "/bin/echo expected-answer",
        "-n", "cheater", "/bin/echo wrong-answer",
    ]);
    assert_eq!(code, 1);
    assert!(r.parity_checked && !r.parity_ok);
    assert!(!r.results[0].disqualified && r.results[1].disqualified);
    assert_eq!(r.results[1].parity.status, "DIFFER");

    let saved = d.at("diff.json");
    let doc = compare::load(&saved).ok().unwrap().results;
    assert!(doc.len() == 2 && !doc[0].disqualified && doc[1].disqualified);
    let slow = [100.0, 100.01, 100.02, 100.03, 100.04];
    let differs = "baseline parity DIFFER: not scored";
    let unscored = |r: &ComparisonRow| {
        r.status == ComparisonStatus::Disqualified
            && r.direction == Direction::None
            && !r.significant
            && !r.regression
    };
    let r = row(0, "cheater", false, 100.02, &slow, &doc);
    assert!(unscored(&r) && r.verdict == differs);
    assert_eq!((r.ratio, r.delta_pct, r.p_value), (1.0, 0.0, 1.0));
    let gate = finish(vec![r], &saved, Some(0.0));
    assert!(!gate.failed && gate.regressions == 0);
    let r = row(0, "correct", false, 100.02, &slow, &doc);
    assert_eq!(
        (r.status, r.direction),
        (ComparisonStatus::Compared, Direction::Slower)
    );
    assert!(r.significant && r.regression);
    let gate = finish(vec![r], &saved, Some(5.0));
    assert!(gate.failed && gate.regressions == 1);

    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "rerun.json", &[
        "--warmup", "0", "--runs", "3", "--compare", &saved, "--fail-on-regression", "0",
        "-n", "cheater", "/bin/echo expected-answer",
    ]);
    assert!(code == 0 && r.parity_ok && !r.results[0].disqualified);
    let c = r.comparison.unwrap();
    assert!(!c.failed && c.regressions == 0 && c.rows.len() == 1);
    assert!(unscored(&c.rows[0]) && c.rows[0].verdict == differs);

    // Even a disqualified baseline that no launch can beat scores only `correct`.
    let fast = d.file("fast_diff.json", r#"{"schema":"bbench.v1","results":[{"index":0,"name":"correct","is_baseline":true,"disqualified":false,"stats":{"median_s":10.0},"samples_s":[9.9,10.0,10.0,10.0,10.1]},{"index":1,"name":"cheater","is_baseline":false,"disqualified":true,"stats":{"median_s":0.000001},"samples_s":[0.000001,0.0000011,0.0000012,0.0000013,0.0000014]}]}"#);
    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "pass.json", &[
        "--warmup", "0", "--runs", "3", "--compare", &fast, "--fail-on-regression", "0",
        "-n", "correct", "/bin/echo expected-answer",
        "-n", "cheater", "/bin/echo expected-answer",
    ]);
    assert!(code == 0 && r.parity_checked && r.parity_ok);
    assert!(!r.results[0].disqualified && !r.results[1].disqualified);
    let c = r.comparison.unwrap();
    assert!(!c.failed && c.regressions == 0 && c.rows.len() == 2);
    assert_eq!(c.rows[0].status, ComparisonStatus::Compared);
    assert!(!c.rows[0].regression && unscored(&c.rows[1]));
}

#[test]
fn compare_rejects_empty_hyperfine_wrong_schema_and_malformed_result_rows_with_exit_2() {
    let d = Dir::new();
    let v1 = |rows: &str| format!("{{\"schema\":\"bbench.v1\",\"results\":[{rows}]}}\n");
    let gate = &["--fail-on-regression", "5"][..];
    let cases: &[(&str, String, &str, &str, &[&str])] = &[
        ("empty", "{}\n".into(), "schema", "1", gate),
        ("hyperfine", "{\"results\":[{\"command\":\"true\",\"mean\":0.001,\"median\":0.001,\"times\":[0.001,0.001]}]}\n".into(), "schema", "1", gate),
        ("v0", "{\"schema\":\"bbench.v0\",\"results\":[{\"name\":\"true\",\"stats\":{\"median_s\":0.001}}]}\n".into(), "bbench.v0", "1", &[]),
        ("no_rows", v1(""), "no results", "1", &[]),
        ("bad_row", v1(r#"{"name":"true"}"#), "unusable median", "1", &[]),
        ("neg_only", v1(r#"{"name":"true","samples_s":[-1,-1,-1]}"#), "", "3", gate),
        ("neg_with_med", v1(r#"{"name":"true","stats":{"median_s":0.01},"samples_s":[-1,-1,-1]}"#), "samples_s", "3", gate),
        // Raw samples alone are not enough.
        ("empty_samples", v1(r#"{"name":"true","samples":[{},{}]}"#), "", "3", gate),
        ("zero_med", v1(r#"{"name":"true","stats":{"median_s":0.0},"samples_s":[0.01,0.01]}"#), "median", "3", gate),
        ("neg_med", v1(r#"{"name":"true","stats":{"median_s":-0.01},"samples_s":[0.01,0.01]}"#), "negative", "3", gate),
        ("no_samples", v1(r#"{"name":"true","stats":{"median_s":0.01}}"#), "no timing samples", "3", gate),
    ];
    for (name, text, why, runs, extra) in cases {
        let p = d.file(name, text);
        assert!(load_error(&p).contains(why), "{name}");
        let base = ["-w", "0", "-r", runs, "-q", "--no-verify", "--compare", &p];
        assert_eq!(exec(&[&base[..], extra, &["true"]].concat()), 2, "{name}");
    }

    let live = d.at("live_base.json");
    let base = ["-w", "0", "-r", "3", "-q", "--no-verify"];
    let run = |rest: &[&str]| exec(&[&base[..], rest, &["/usr/bin/true"]].concat());
    assert_eq!(run(&["--json", &live]), 0);
    assert!(compare::load(&live).is_ok());
    assert_eq!(
        run(&["--compare", &live, "--fail-on-regression", "1000"]),
        0
    );
}

#[test]
fn spawn_failures_report_real_os_errors_instead_of_bogus_wait4_echild() {
    let d = Dir::new();
    let noexec = d.mode("noexec.sh", "#!/bin/sh\necho hi\n", 0o644);
    let failed = "failed to spawn";
    for (rest, parts) in [
        (
            &["no_such_binary_xyz_123"][..],
            &["no_such_binary_xyz_123", failed][..],
        ),
        (
            &["-S", "no_such_shell_xyz_123", "true"],
            &["no_such_shell_xyz_123", failed],
        ),
        (
            &["--prepare", "no_such_prep_xyz_123", "true"],
            &["--prepare", "no_such_prep_xyz_123"],
        ),
        (&[&noexec], &[failed]),
        (&[d.root()], &[failed]),
        // Found by the parity preflight.
        (
            &["/usr/bin/true", "no_such_binary_xyz_123"],
            &["no_such_binary_xyz_123", failed],
        ),
    ] {
        let m = failure(
            &[&["-w", "0", "-r", "1", "-q"], rest].concat(),
            Kind::Process,
        );
        assert!(parts.iter().all(|p| m.contains(p)), "{m}");
        assert!(!m.contains("wait4 failed"), "{m}");
    }
}

#[test]
fn is_regular_file_rejects_special_files_while_following_symlinks_to_regular_files() {
    use crate::binary::is_file;
    let d = Dir::new();
    let reg = d.file("reg.bin", "ok");
    let missing = d.at("missing");
    assert!(!is_file(d.root()) && is_file(&reg) && !is_file(&missing));
    assert!(!is_file("/dev/zero") && !is_file("/dev/null") && is_file("/bin/sh"));
    assert!(!is_file(&d.link("/dev/zero", "link_zero")));
    assert!(is_file(&d.link(&reg, "link_reg")));
    assert!(!is_file(&d.link(&missing, "link_dangling")));
    for dev in ["/dev/zero", "/dev/null"] {
        let w = ["-w", "0", "-r", "1", "-q", "--bin", dev, "/usr/bin/true"];
        assert_eq!(exec(&w), 2);
    }
}

#[test]
fn suite_error_routes_cli_input_failures_to_exit_2_and_runtime_failures_to_exit_1() {
    for (kind, code, message) in [
        (Kind::InvalidPath, 2, "--cwd '/nope': missing"),
        (Kind::InvalidBaseline, 2, "--compare '/nope': missing"),
        (Kind::InvalidBinary, 2, "--bin '/nope': missing"),
        (Kind::Process, 1, "failed to spawn 'x'"),
        (Kind::CommandFailed, 1, "command 'x' failed"),
    ] {
        let e = kind.because(message);
        assert_eq!((e.exit_code(), e.message.as_str()), (code, message));
    }
    let d = Dir::new();
    for (flag, kind) in [
        ("--cwd", Kind::InvalidPath),
        ("--stdin", Kind::InvalidPath),
        ("--compare", Kind::InvalidBaseline),
        ("--bin", Kind::InvalidBinary),
    ] {
        let m = failure(&[flag, &d.at("nope"), "/bin/true"], kind);
        assert!(m.contains(flag), "{m}");
    }
    let w = ["-w", "0", "-r", "1", "-q", "-S", "sh", "exit 3"];
    assert!(failure(&w, Kind::CommandFailed).contains("exit 3"));
}

#[test]
fn cleanup_hook_still_runs_when_a_spawn_fails_and_stays_skipped_when_prepare_fails() {
    let d = Dir::new();
    let touch = format!("touch {}", d.at("marker"));
    let remove = format!("rm -f {}", d.at("marker"));
    let quick = ["-w", "0", "-r", "1", "-q"];
    let hooks = ["--prepare", &touch, "--cleanup", &remove];
    let missing = "no_such_binary_xyz_123";
    let parity = [&quick[..], &hooks, &[missing, "/bin/true"]].concat();
    let timed = [&quick[..], &["--no-verify"], &hooks, &[missing]].concat();
    for w in [parity, timed] {
        assert!(failure(&w, Kind::Process).contains("failed to spawn"));
        assert!(!d.exists("marker"));
    }
    #[rustfmt::skip]
    let w = [&quick[..], &["--no-verify", "--prepare", "no_such_prep_xyz_123", "--cleanup", &touch, "/bin/true"]].concat();
    assert!(failure(&w, Kind::Process).contains("--prepare"));
    assert!(!d.exists("marker"));
}

#[test]
fn e2e_output_pipe_drains_over_64_kib_without_deadlock_and_min_time_respects_run_limits() {
    let dd = "dd if=/dev/zero bs=65536 count=4 2>/dev/null";
    #[rustfmt::skip]
    let (r, code) = run(&["-w", "1", "-r", "2", "-q", "--output", "pipe", "--shell", "sh", dd]).unwrap();
    assert!(code == 0 && r.config.runs == 2 && r.results[0].samples.len() == 2);
    #[rustfmt::skip]
    let (_, code) = run(&["-w", "0", "-r", "2", "-q", "--output", "null", "--shell", "sh", dd]).unwrap();
    assert_eq!(code, 0);

    let t = "/usr/bin/true";
    #[rustfmt::skip]
    let (r, code) = run(&["-w", "0", "-q", "--no-verify", "--min-runs", "2", "--min-time", "10", "--max-runs", "4", t, t]).unwrap();
    assert!(code == 0 && r.config.runs == 4);
    assert_eq!(seqs(&r, 0), [0, 3, 4, 7]);
    assert_eq!(seqs(&r, 1), [1, 2, 5, 6]);
    #[rustfmt::skip]
    let (r, code) = run(&["-w", "0", "-q", "--min-runs", "2", "--min-time", "0.05", "--max-runs", "500", t]).unwrap();
    assert!(code == 0 && (2..=500).contains(&r.config.runs));
}

#[test]
fn order_sequential_stays_blocked_without_runs_and_rejects_explicit_min_time_above_zero() {
    let t = "/usr/bin/true";
    let seq = ["--order", "sequential"];
    assert!(rejected(&[&seq[..], &["--min-time", "1", t, t]].concat()));
    for zero in ["0", "-0.0"] {
        let w = [&seq[..], &["--min-time", zero, "--min-runs", "2", t]].concat();
        assert_eq!(options(&w).min_time_ns, 0);
    }
    #[rustfmt::skip]
    let w = [&["-w", "0", "-q", "--no-verify"], &seq[..], &["--min-runs", "3", t, t]].concat();
    assert_eq!(options(&w).min_time_ns, 0);
    let (r, code) = run(&w).unwrap();
    assert!(code == 0 && r.config.runs == 3);
    assert_eq!((seqs(&r, 0), seqs(&r, 1)), (vec![0, 1, 2], vec![3, 4, 5]));
}

#[test]
fn parse_cli_validates_hw_max_load_and_lock_flags() {
    let o = options(&["/bin/true"]);
    assert!(!o.hw && o.max_load.is_none() && o.lock.is_none());
    let default = |o: &Options| {
        o.lock
            .as_ref()
            .is_some_and(|d| d.ends_with("/bbench-epoch-lock"))
    };
    let o = options(&["--hw", "--lock", "--max-load", "0.5", "/bin/true"]);
    assert!(o.hw && o.max_load == Some(0.5) && default(&o));
    assert!(o.commands.len() == 1 && o.commands[0].raw == "/bin/true");
    // A bare --lock does not swallow the first command.
    let o = options(&["--lock", "./a", "./b"]);
    assert!(default(&o) && o.commands.len() == 2);
    assert_eq!(
        (o.commands[0].raw.as_str(), o.commands[1].raw.as_str()),
        ("./a", "./b")
    );
    let o = options(&["--lock=/tmp/custom-lock", "--max-load", "-0.0", "/bin/true"]);
    assert_eq!(o.max_load, Some(0.0));
    assert_eq!(o.lock.as_deref(), Some("/tmp/custom-lock"));
    #[rustfmt::skip]
    let o = options(&["--lock=/tmp/first", "--lock", "--max-load", "1.0", "--max-load", "2.5", "/bin/true"]);
    assert!(default(&o) && o.max_load == Some(2.5));

    for bad in [
        &["--max-load", "-0.5"][..],
        &["--max-load=-0.5"],
        &["--max-load", "nan"],
        &["--max-load", "inf"],
        &["--max-load", "-inf"],
        &["--max-load", "nope"],
        &["--lock="],
        &["--lock=bad\0dir"],
    ] {
        assert!(rejected(&[bad, &["/bin/true"]].concat()), "{bad:?}");
    }
    assert_eq!(Kind::LoadTooHigh.because("busy").exit_code(), 2);
    assert_eq!(Kind::LockFailed.because("held").exit_code(), 2);
    use crate::suite::check_load;
    assert!(check_load(Some(0.5), None, "").is_ok());
    assert!(check_load(Some(0.5), Some(0.5), "").is_ok());
    let m = check_load(Some(0.51), Some(0.5), "").unwrap_err().message;
    assert!(m.contains("0.51") && m.contains("0.50"));
    let m = check_load(None, Some(0.5), "").unwrap_err().message;
    assert!(m.contains("unable to read"));
}

#[test]
fn e2e_max_load_lock_and_hw_integrate_with_the_epoch_lock_and_counters() {
    let d = Dir::new();
    let dir = d.at("epoch-lock");
    let flag = format!("--lock={dir}");
    let released = || lock::peek(&dir).unwrap().state == lock::State::Released;
    let t = "/usr/bin/true";
    let quick = ["-w", "0", "-r", "1", "-q"];
    let with = |rest: &[&'static str]| [&quick[..], &[&flag], rest].concat();

    #[rustfmt::skip]
    let (r, code) = run(&["-w", "0", "-r", "2", "-q", "--max-load", "9999.0", &flag, t]).unwrap();
    assert!(code == 0 && r.host.load_1m.is_some() && r.config.locked);
    assert!(r.config.max_load == Some(9999.0) && released());

    if r.host.load_1m > Some(0.0) {
        let m = failure(&with(&["--max-load", "0.0", t]), Kind::LoadTooHigh);
        assert!(m.contains("exceeds --max-load") && released());
    }
    {
        let owner = "other-agent".to_string();
        let clock = crate::exec::now_ns;
        let _held = lock::Lock::acquire_as(&dir, owner, 600_000_000_000, clock).unwrap();
        let m = failure(&with(&[t]), Kind::LockFailed);
        assert!(m.contains("other-agent"));
    }
    failure(&with(&["-S", "sh", "exit 3"]), Kind::CommandFailed);
    assert!(released());

    // A command that deletes the lock does not leave a report claiming `locked`.
    let steal = format!("rm -f '{dir}'/*.lock");
    let w = [&quick[..], &[&flag, "-S", "sh", &steal]].concat();
    assert!(failure(&w, Kind::LockFailed).contains("lock lost"));

    #[rustfmt::skip]
    let (r, code) = run(&["-w", "0", "-r", "3", "-q", "--no-verify", "--hw", t, t]).unwrap();
    assert!(code == 0 && r.config.hw);
    match &r.results[0].hw {
        Some(h) => {
            let any = [
                h.instructions_median,
                h.cycles_median,
                h.branch_misses_median,
            ];
            assert!(any.iter().any(Option::is_some));
            assert!(crate::report::markdown(&r).contains("### Hardware counters"));
        }
        None => assert!(r.notes.iter().any(|n| n.starts_with("--hw:"))),
    }
}

thread_local! {
    static NOW: std::cell::Cell<u64> = const { std::cell::Cell::new(5) };
}
fn test_clock() -> u64 {
    NOW.get()
}
fn advance(ns: u64) {
    NOW.set(NOW.get() + ns);
}

#[test]
fn suite_lock_renews_at_a_quarter_of_stale_after_and_reports_lock_lost_on_renew_and_release() {
    use lock::{Lock, State};
    let d = Dir::new();
    let take =
        |dir: &str, owner: &str| Lock::acquire_as(dir, owner.into(), 1000, test_clock).unwrap();
    let dir = d.at("bench-lock");
    let held = |epoch, owner: &str| {
        let r = lock::peek(&dir).unwrap();
        r.epoch == epoch && r.owner == owner && r.state == State::Held
    };
    let mut lease = take(&dir, "lease");
    assert!(held(1, "lease"));
    advance(200);
    assert!(lease.renew_if_due().is_ok() && held(1, "lease"));
    advance(100);
    assert!(lease.renew_if_due().is_ok() && held(2, "lease"));
    // Once stale, another owner takes over and the renewal must not overwrite it.
    advance(1000);
    let thief = take(&dir, "thief");
    let e = lease.renew_if_due().unwrap_err();
    assert_eq!(e.kind, Kind::LockFailed);
    assert!(e.message.contains("lock lost") && e.message.contains("epoch 3"));
    assert!(held(3, "thief"));
    drop((lease, thief));

    let dir = d.at("bench-lock-2");
    let lease = take(&dir, "lease");
    advance(1000);
    let _thief = take(&dir, "thief-2");
    let e = lease.release().unwrap_err();
    assert_eq!(e.kind, Kind::LockFailed);
    assert!(e.message.contains("lock lost") && e.message.contains("epoch 2"));
}

#[test]
fn parse_cli_runs_prepare_and_cleanup_through_a_shell_even_in_direct_mode() {
    let hook = |h: &Option<suite::Hook>| h.as_ref().unwrap().argv.clone();
    #[rustfmt::skip]
    let o = options(&["--prepare", "a && b", "--cleanup", "c || d", "/bin/true"]);
    let c = &o.commands[0];
    assert!(o.shell.is_none() && c.argv == ["/bin/true"]);
    assert_eq!(hook(&c.prepare), ["sh", "-c", "a && b"]);
    assert_eq!(hook(&c.cleanup), ["sh", "-c", "c || d"]);

    let o = options(&["-N", "--prepare", "echo x >> f", "/bin/true"]);
    let c = &o.commands[0];
    assert!(o.shell.is_none() && c.argv == ["/bin/true"]);
    assert_eq!(hook(&c.prepare), ["sh", "-c", "echo x >> f"]);

    #[rustfmt::skip]
    let o = options(&["--shell", "none", "--prepare", "a && b", "--prepare", "c && d", "/bin/true", "/bin/false"]);
    assert!(o.shell.is_none());
    assert_eq!(hook(&o.commands[0].prepare), ["sh", "-c", "a && b"]);
    assert_eq!(hook(&o.commands[1].prepare), ["sh", "-c", "c && d"]);

    let o = options(&["--shell", "/bin/bash", "--prepare", "a && b", "true"]);
    assert_eq!(o.shell.as_deref(), Some("/bin/bash"));
    assert_eq!(hook(&o.commands[0].prepare), ["/bin/bash", "-c", "a && b"]);
}

#[test]
fn e2e_prepare_and_cleanup_interpret_shell_operators_while_commands_stay_direct() {
    let d = Dir::new();
    // Each run needs state that only --prepare creates, and deletes it again.
    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "stateful.json", &[
        "--warmup", "0", "--runs", "1", "--order", "abba", "--cwd", d.root(),
        "--prepare", "rm -rf work && mkdir -p work && printf 'fresh\\n' > work/state && printf 'P' >> trace",
        "--cleanup", "test ! -e work && printf 'C' >> trace",
        "-n", "cand-a", "sh -c 'printf \"A\" >> trace && cat work/state && rm -rf work'",
        "-n", "cand-b", "sh -c 'printf \"B\" >> trace && cat work/state && rm -rf work'",
    ]);
    assert_eq!((code, r.config.shell.as_str()), (0, "none"));
    assert!(r.parity_checked && r.parity_ok && r.results.len() == 2);
    let trace = read(&d.at("trace"));
    let rest = trace.strip_prefix("PACPBCPACPBC").expect(&trace);
    // Linux adds one untimed run per command whose peak RSS was masked by ours. Without ptrace
    // permission that run stops after --prepare.
    let floored = r
        .results
        .iter()
        .any(|c| c.resources.peak_rss_floor_bytes.is_some());
    if !cfg!(target_os = "linux") {
        assert_eq!(rest, "");
    } else if floored {
        #[rustfmt::skip]
        assert!(["P", "PP", "PAC", "PBC", "PACP", "PPBC", "PACPBC"].contains(&rest), "{trace}");
    } else {
        assert!(["", "PAC", "PBC", "PACPBC"].contains(&rest), "{trace}");
    }
    assert!(floored || !d.exists("work"));

    // The command itself sees `&&` as an ordinary argument.
    #[rustfmt::skip]
    let (code, r) = exec_json(&d, "direct.json", &[
        "--warmup", "0", "--runs", "1", "--cwd", d.root(), "--prepare", "printf 'x' >> ticks",
        "/bin/echo a && b", "/bin/echo a && b",
    ]);
    assert_eq!((code, r.config.shell.as_str()), (0, "none"));
    let extra = if cfg!(target_os = "linux") { 2 } else { 0 };
    let ticks = read(&d.at("ticks"));
    assert!(ticks.bytes().all(|b| b == b'x') && (4..=4 + extra).contains(&ticks.len()));
    assert!(r.parity_ok && r.results[0].parity.stdout_bytes == 7);
}

#[test]
fn e2e_per_child_peak_rss_is_not_polluted_by_larger_prior_child_or_parent_rss() {
    const MIB12: u64 = 12_582_912;
    // Touched here so that our own peak is far above that of /usr/bin/true.
    let bloat = std::hint::black_box(vec![1u8; MIB12 as usize]);
    assert!(bloat[0] == 1 && bloat[bloat.len() - 1] == 1);
    // SAFETY: an all-zero rusage is a valid value of this plain C struct.
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: `ru` is a valid out-pointer.
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    let ours = ru.ru_maxrss as u64 * unit;
    assert!(ours >= MIB12);

    #[cfg(target_os = "linux")]
    {
        let argv = words(&["/nonexistent_bbench_probe_xyz"]);
        let l = crate::exec::Launch {
            program: &argv[0],
            argv: &argv,
            env: &[],
            stdin: "/dev/null",
            cwd: None,
        };
        let p = crate::host::probe_rss(&l);
        assert!(!matches!(p, crate::host::Probe::Measured(_)));
    }

    #[rustfmt::skip]
    let (r, code) = run(&[
        "--warmup", "0", "--runs", "2", "--order", "sequential", "--no-verify", "-q",
        "-n", "big", "/bin/sh -c 'dd if=/dev/zero bs=20971520 count=1 of=/dev/null'",
        "-n", "tiny", "/usr/bin/true",
        "-n", "sh-true", "/bin/sh -c true",
    ]).unwrap();
    assert!(code == 0 && r.results.len() == 3);
    let peak = |i: usize| r.results[i].resources.peak_rss_median_bytes;
    let floor = |i: usize| r.results[i].resources.peak_rss_floor_bytes;
    let (big, tiny, sh) = (peak(0), peak(1), peak(2));
    if big == 0 {
        assert!(cfg!(target_os = "linux") && floor(0).is_some());
    } else {
        assert!(big >= MIB12);
    }
    if tiny == 0 {
        assert!(cfg!(target_os = "linux") && floor(1) >= Some(MIB12));
        assert!(r.notes.iter().any(|n| n.starts_with("Peak RSS:")));
        assert!(crate::report::terminal(&r, false, true).contains("<= "));
    } else {
        assert!(tiny < 8_388_608 && tiny < ours && floor(1).is_none());
        assert!(sh > 0 && sh < ours && (big < MIB12 || tiny < big));
    }
}

#[test]
fn parse_cli_accepts_fairness_upgrade_flags_and_rejects_invalid_combinations() {
    use crate::isa::Mode;
    #[rustfmt::skip]
    let o = options(&[
        "--pin", "2", "--verify-hash", "sha256", "--check-isa", "--tier", "idiomatic-safe",
        "--cpu-target", "x86-64-v3", "--caveat", "caveat one", "--caveat", "caveat two",
        "--bytes", "1048576", "--coded-bytes", "500000", "--coded-bytes", "400000",
        "/bin/true", "/bin/true",
    ]);
    assert!(o.pin == Some(2) && o.sha256 && o.isa == Mode::Check);
    assert_eq!(o.tier.as_deref(), Some("idiomatic-safe"));
    assert_eq!(o.cpu_target.as_deref(), Some("x86-64-v3"));
    assert_eq!(o.caveats, ["caveat one", "caveat two"]);
    assert_eq!(o.bytes, Some(1_048_576));
    assert_eq!(o.coded_bytes, [500_000, 400_000]);

    let o = options(&["--forbid-avx512", "--tier", "strict-1to1", "/bin/true"]);
    assert!(o.isa == Mode::Forbid && o.tier.as_deref() == Some("strict-1to1"));

    #[rustfmt::skip]
    let o = options(&[
        "--ingest-jsonl", "samples.jsonl", "--strict-hw-mux", "--tier", "unchecked",
        "-n", "b", "-n", "a", "--bin", "/bin/true", "--coded-bytes", "10", "--coded-bytes", "20",
    ]);
    assert_eq!(o.ingest.as_deref(), Some("samples.jsonl"));
    assert!(o.strict_mux && o.tier.as_deref() == Some("unchecked"));
    assert!(o.names.len() == 2 && o.bins.len() == 1 && o.commands.is_empty());

    for bad in [
        &["--pin", "1024", "/bin/true"][..],
        &["--pin", "9999", "/bin/true"],
        &["--pin", "0", "--ingest-jsonl", "samples.jsonl"],
        &["--verify-hash", "md5", "/bin/true"],
        &["--tier", "unknown-tier", "/bin/true"],
        &["--cpu-target", "   ", "/bin/true"],
        &["--caveat", "", "/bin/true"],
        &["--caveat", " \t\u{c}", "/bin/true"],
        &["--bytes", "0", "/bin/true"],
        &["--coded-bytes", "10", "--coded-bytes", "20", "/bin/true"],
        &["--ingest-jsonl", "samples.jsonl", "/bin/true"],
        &["--ingest-jsonl", "", "/bin/true"],
    ] {
        assert!(rejected(bad), "{bad:?}");
    }
    // Blood's `trim` takes away the five spaces of ASCII. Rust's also takes this one.
    assert!(!rejected(&["--caveat", "\u{3000}", "/bin/true"]));
}

#[test]
#[cfg(not(target_os = "linux"))]
fn cpu_pinning_is_refused_as_unsupported_where_there_is_no_affinity_mask() {
    assert_eq!(crate::host::pin(0).err().unwrap().kind, Kind::Unsupported);
}

#[test]
#[cfg(target_os = "linux")]
fn cpu_affinity_linux_pin_restore_and_invalid_cpu_rejection() {
    use crate::host::pin;
    let allowed = || -> Vec<usize> {
        // SAFETY: an all-zero cpu_set_t is the empty set.
        let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
        // SAFETY: `set` is a valid out-pointer of the given size.
        let rc = unsafe { libc::sched_getaffinity(0, size_of_val(&set), &mut set) };
        assert_eq!(rc, 0);
        // SAFETY: every index is below the capacity of the set.
        (0..1024)
            .filter(|c| unsafe { libc::CPU_ISSET(*c, &set) })
            .collect()
    };
    let before = allowed();
    let guard = pin(before[0] as u64).unwrap();
    assert_eq!(allowed(), before[..1]);
    drop(guard);
    assert_eq!(allowed(), before);
    assert_eq!(pin(1024).err().unwrap().kind, Kind::Unsupported);
    assert_eq!(allowed(), before);
}
