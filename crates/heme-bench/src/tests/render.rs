//! Resource counters, renderers, hashing, host facts and the binary inspector.
use super::*;
use crate::fmt::fixed;
use crate::host::{cpu_model, parse_hwm};
use crate::inspect::inspect;
use crate::parity::{Hasher, hex, normalize_hex};
use crate::report::{binary, markdown, os_counters, rss};
use crate::stats::{summarize, summarize_hw};
use crate::suite::{
    Capture, Load, check_load, fill_floored_rss, instructions_ratio, judge_parity, merge_env,
    rss_is_floored, speedup,
};

#[test]
fn rusage_to_reaped_maps_wait4_results_and_parse_linux_cpu_model_extracts_cpu_name() {
    use crate::exec::rusage_to_reaped;
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;
    let status = ExitStatus::from_raw;
    // SAFETY: an all-zero rusage is a valid value of this plain C struct.
    let zero: libc::rusage = unsafe { std::mem::zeroed() };
    let time = |tv_sec, tv_usec| libc::timeval { tv_sec, tv_usec };
    let mut ru = zero;
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    ru.ru_maxrss = 2_097_152 / unit;
    (ru.ru_utime, ru.ru_stime) = (time(2, 345_678), time(0, 123));
    (ru.ru_minflt, ru.ru_majflt, ru.ru_nvcsw, ru.ru_nivcsw) = (42, 1, 5, 2);
    let u = rusage_to_reaped(status(0), &ru);
    assert_eq!((u.exit_code, u.peak_rss), (0, 2_097_152));
    assert_eq!((u.user_ns, u.sys_ns), (2_345_678_000, 123_000));
    assert_eq!((u.minor, u.major, u.vcsw, u.icsw), (42, 1, 5, 2));

    let u = rusage_to_reaped(status(9), &zero);
    assert_eq!((u.exit_code, u.peak_rss), (-9, 0));
    assert_eq!((u.minor, u.icsw), (0, 0));

    let info = "processor\t: 0\nvendor_id\t: AuthenticAMD\nmodel name\t: AMD EPYC 9654 96-Core Processor\n";
    assert_eq!(
        cpu_model(info).as_deref(),
        Some("AMD EPYC 9654 96-Core Processor")
    );
}

/// A sample as a platform reports it that knows only the total number of page faults.
fn total_only(round: u64, page_faults: Option<u64>) -> Sample {
    Sample {
        round,
        seq: round,
        wall_ns: 10_000_000 + round,
        peak_rss_bytes: 4096,
        user_ns: 1_000_000,
        sys_ns: 500_000,
        page_faults,
        ..Default::default()
    }
}

#[test]
fn usage_with_only_total_page_faults_marks_the_split_and_context_switches_unavailable() {
    let samples = vec![
        total_only(0, Some(70)),
        total_only(1, Some(90)),
        total_only(2, Some(77)),
    ];
    let (_, r, _) = summarize(&samples, 0);
    assert_eq!(r.page_faults_median, Some(77));
    assert!(r.minor_faults_median.is_none() && r.major_faults_median.is_none());
    assert!(r.voluntary_csw_median.is_none() && r.involuntary_csw_median.is_none());
    // One sample without a total makes the median unavailable instead of skewing it.
    let mixed = [total_only(0, Some(70)), total_only(1, None)];
    assert_eq!(summarize(&mixed, 0).1.page_faults_median, None);
    let empty = summarize(&[], 0).1;
    assert!(empty.minor_faults_median.is_none() && empty.page_faults_median.is_none());

    let rep = suite_report(config(3), vec![result(0, "w", skipped(), samples)]);
    let term = terminal(&rep);
    assert!(term.contains("faults 77 total (min/maj n/a) · csw n/a"));
    assert!(!term.contains(" maj ") && !term.contains("0 vol"));
    let js = json(&rep);
    for t in [
        "\"minor_faults_median\": null",
        "\"involuntary_csw_median\": null",
        "\"page_faults_median\": 77",
        "\"page_faults\": 70",
    ] {
        assert!(js.contains(t), "{t}");
    }
    round_trip(&rep);

    let shown = |min, maj, vol, inv, total| {
        os_counters(&ResourceStats {
            minor_faults_median: min,
            major_faults_median: maj,
            voluntary_csw_median: vol,
            involuntary_csw_median: inv,
            page_faults_median: total,
            ..Default::default()
        })
    };
    let n = None;
    let cases = [
        (
            shown(Some(5), Some(0), Some(0), Some(3), Some(5)),
            "faults 5 min / 0 maj · csw 0 vol / 3 invol",
        ),
        (
            shown(Some(10), n, n, n, Some(12)),
            "faults 12 total (10 min / n/a maj) · csw n/a",
        ),
        (
            shown(n, Some(2), n, n, Some(12)),
            "faults 12 total (n/a min / 2 maj) · csw n/a",
        ),
        (
            shown(Some(10), n, n, n, n),
            "faults 10 min / n/a maj · csw n/a",
        ),
        (
            shown(n, Some(2), n, n, n),
            "faults n/a min / 2 maj · csw n/a",
        ),
        (
            shown(n, n, Some(4), n, n),
            "faults n/a · csw 4 vol / n/a invol",
        ),
        (
            shown(n, n, n, Some(6), n),
            "faults n/a · csw n/a vol / 6 invol",
        ),
        (shown(n, n, n, n, n), "faults n/a · csw n/a"),
    ];
    for (got, want) in cases {
        assert_eq!(got, want);
    }
}

#[test]
fn bbench_v1_samples_saved_before_page_faults_existed_still_decode_with_measured_counters() {
    let s: Sample = serde_json::from_str(r#"{"round":0,"seq":0,"wall_ns":5,"peak_rss_bytes":0,"user_ns":0,"sys_ns":0,"minor_faults":3,"major_faults":1,"voluntary_csw":2,"involuntary_csw":0,"exit_code":0}"#).unwrap();
    assert_eq!((s.minor_faults, s.major_faults), (Some(3), Some(1)));
    assert_eq!((s.voluntary_csw, s.involuntary_csw), (Some(2), Some(0)));
    assert_eq!(s.page_faults, None);

    let text = "{\"name\":\"a\",\"wall_ns\":100}\n";
    let (g, _) = crate::ingest::parse(text, "t.jsonl", false, &[]).unwrap();
    let s = &g[0].samples[0];
    assert!(s.minor_faults.is_none() && s.voluntary_csw.is_none() && s.page_faults.is_none());

    let r: ResourceStats = serde_json::from_str(r#"{"peak_rss_median_bytes":4096,"peak_rss_kib":4.0,"peak_rss_mib":0.0,"peak_rss_min_bytes":4096,"peak_rss_max_bytes":4096,"max_rss_kb":4.0,"user_median_ms":1.5,"sys_median_ms":0.5,"minor_faults_median":3,"major_faults_median":1,"voluntary_csw_median":2,"involuntary_csw_median":0}"#).unwrap();
    assert_eq!(
        (r.minor_faults_median, r.major_faults_median),
        (Some(3), Some(1))
    );
    assert_eq!(
        (r.voluntary_csw_median, r.involuntary_csw_median),
        (Some(2), Some(0))
    );
    assert_eq!(r.page_faults_median, None);
    assert_eq!(
        os_counters(&r),
        "faults 3 min / 1 maj · csw 2 vol / 0 invol"
    );
}

fn sorted_hash(sha: bool, b: &[u8]) -> [u8; 32] {
    let mut h = Hasher::new(sha, true);
    h.push(b);
    h.finish()
}

fn blake(b: &[u8]) -> [u8; 32] {
    *blake3::hash(b).as_bytes()
}

fn sha(b: &[u8]) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(b).into()
}

fn capture(exit: i32, bytes: u64, digest: [u8; 32]) -> Capture {
    Capture {
        exit,
        bytes,
        digest,
    }
}

#[test]
fn sorted_line_blake3_canonicalizer_matches_raw_when_sorted_and_catches_newline_or_content_drift() {
    for b in [&b""[..], b"\n", b"\n\n", b"alpha\nbeta\ngamma\n"] {
        assert_eq!(sorted_hash(false, b), blake(b));
    }
    let h = |b: &[u8]| sorted_hash(false, b);
    assert_eq!(h(b"gamma\nalpha\nbeta\n"), h(b"beta\ngamma\nalpha\n"));
    assert_eq!(h(b"b\na"), h(b"a\nb"));
    assert_ne!(h(b"a\nb"), h(b"a\nb\n"));

    let base = capture(0, 6, blake(b"hello\n"));
    let judge = |c| judge_parity(base, c, false, false);
    let p = judge(base);
    assert!(p.matches_baseline && p.status == "PASS" && p.reason.is_empty());
    for (cand, why) in [
        (capture(0, 6, blake(b"world\n")), "BLAKE3"),
        (capture(0, 5, blake(b"hello")), "5 B != baseline 6 B"),
        (capture(1, 6, blake(b"hello\n")), "exit 1 != baseline 0"),
    ] {
        let p = judge(cand);
        assert!(!p.matches_baseline && p.status == "DIFFER");
        assert!(p.reason.contains(why), "{}", p.reason);
    }
}

#[test]
fn parity_hasher_streaming_sha_256_matches_one_shot_supports_sorted_lines_and_full_digests() {
    let payload = b"hello world\nsecond line\n";
    let mut h = Hasher::new(true, false);
    for part in [&payload[..5], &payload[5..12], &payload[12..]] {
        h.push(part);
    }
    let digest = h.finish();
    assert_eq!(digest, sha(payload));
    assert_eq!(hex(&digest).len(), 64);
    // A second finish answers zeroes.
    assert_eq!(hex(&h.finish()), "0".repeat(64));

    assert_eq!(sorted_hash(true, b"b\na\n"), sha(b"a\nb\n"));
    assert_ne!(sorted_hash(true, b"b\na"), sha(b"a\nb\n"));

    let lower = "0123456789abcdef".repeat(4);
    assert_eq!(normalize_hex(&lower.to_uppercase()), Some(lower));
    let a63 = "a".repeat(63);
    for bad in [
        "",
        "aa",
        "abc",
        "deadbeef",
        "zz00",
        &a63,
        &"a".repeat(65),
        &(a63.clone() + "g"),
    ] {
        assert_eq!(normalize_hex(bad), None, "{bad}");
    }

    let base = capture(0, 4, sha(b"abc\n"));
    let p = judge_parity(base, base, false, true);
    assert!(p.matches_baseline && p.stdout_blake3.is_empty());
    assert_eq!(p.parity_hash.as_deref(), Some("sha256"));
    assert_eq!(p.digest, Some(hex(&sha(b"abc\n"))));
    let p = judge_parity(base, capture(0, 4, sha(b"xyz\n")), false, true);
    assert!(!p.matches_baseline && p.reason.contains("SHA-256"));
    assert!(p.reason.contains(&hex(&sha(b"xyz\n"))));
}

#[test]
fn cli_parser_argv_splitter_and_env_merger_handle_flags_negations_quotes_and_errors() {
    use crate::schedule::Order;
    use crate::shell::{has_operators, split};
    assert_eq!(
        split(r#"./tool 'hello world' "a\"b" "" c\ d"#).unwrap(),
        ["./tool", "hello world", "a\"b", "", "c d"]
    );
    for bad in ["   ", "'unterminated", "trailing\\", "\"unterminated"] {
        assert!(split(bad).is_err(), "{bad}");
    }
    assert_eq!(
        split("tool --flag \"hello world\"").unwrap(),
        ["tool", "--flag", "hello world"]
    );
    assert!(has_operators("cat a | wc -l"));
    assert!(!has_operators("./tool 'a | b' \"c > d\""));

    let verified = |o: &Options| o.verify.unwrap_or(o.commands.len() >= 2);
    let o = options(&["-n", "base", "/bin/true", "-n", "cand", "/bin/echo hi"]);
    assert_eq!((o.warmup, o.min_runs, o.order), (3, 10, Order::Abba));
    assert!(o.shell.is_none() && verified(&o));
    assert_eq!(
        (o.commands[0].label.as_str(), o.commands[1].label.as_str()),
        ("base", "cand")
    );
    assert_eq!(o.commands[1].argv, ["/bin/echo", "hi"]);

    assert!(!verified(&options(&["/bin/true"])));
    let o = options(&["--verify-sort", "/bin/true"]);
    assert!(verified(&o) && o.verify_sort);

    #[rustfmt::skip]
    let o = options(&["--no-verify", "--shell", "sh", "--order", "random", "--seed", "77", "-w", "1", "-r", "4", "echo a | cat", "echo b | cat"]);
    assert!(!verified(&o) && o.order == Order::Random && o.seed == Some(77));
    assert_eq!(o.commands[0].argv, ["sh", "-c", "echo a | cat"]);
    assert!(
        options(&["--shell", "sh", "-N", "/bin/true"])
            .shell
            .is_none()
    );

    let env = [&b"PATH=/bin"[..], b"FOO=old"].map(<[u8]>::to_vec).to_vec();
    let merged = merge_env(env, &words(&["FOO=new", "BAR=1"]));
    assert_eq!(merged, [&b"PATH=/bin"[..], b"FOO=new", b"BAR=1"]);

    for bad in [
        &[][..],
        &["--runs", "0", "/bin/true"],
        &["--order", "bogus", "/bin/true"],
        &["--env", "NO_EQUALS", "/bin/true"],
        &["-n", "a", "-n", "b", "/bin/true"],
    ] {
        assert!(rejected(bad), "{bad:?}");
    }
    let info = |flag: &str| match cli::parse(&words(&[flag])) {
        Err(Stop::Info(t)) => t,
        _ => panic!("{flag} must print information"),
    };
    assert!(info("--help").contains("--verify"));
    assert!(info("--version").contains("hbench 0.1.0"));
}

#[test]
fn markdown_and_pretty_json_renderers_include_parity_badges_and_round_trip_suite_report() {
    let parity = |status: &str, ok, digest: &str, bytes| Parity {
        checked: true,
        status: status.into(),
        matches_baseline: ok,
        stdout_bytes: bytes,
        stdout_blake3: digest.repeat(64),
        ..Default::default()
    };
    let s = || vec![sample(0, 10_000_000, 1_048_576, 4_000_000, 1_000_000)];
    let mut bad = result(1, "broken-fast", parity("DIFFER", false, "b", 0), s());
    bad.disqualified = true;
    bad.parity.reason = "stdout 0 B != baseline 3 B".into();
    bad.warnings = vec!["DISQUALIFIED from speedup ratios: stdout 0 B != baseline 3 B".into()];
    let mut c = config(3);
    (c.warmup, c.verify) = (1, true);
    let mut rep = suite_report(
        c,
        vec![
            result(0, "baseline", parity("BASELINE", true, "a", 3), s()),
            bad,
        ],
    );
    (rep.parity_checked, rep.parity_ok) = (true, false);

    let md = markdown(&rep);
    for t in ["Test Zen4", "FAIL", "**DISQUALIFIED** (`DIFFER`)"] {
        assert!(md.contains(t), "{t}");
    }
    assert!(terminal(&rep).contains("DISQUALIFIED (DIFFER)"));
    let js = json(&rep);
    assert!(js.contains("\n  \"schema\": \"bbench.v1\"") && js.ends_with('\n'));
    round_trip(&rep);
}

#[test]
fn render_terminal_inverts_ratio_and_ci_bounds_when_paired_verdict_is_slower() {
    // Medians favor `win` (100 ms < 101 ms) while the paired ratios have a median of 0.96.
    let ms = |v: Vec<u64>| walls(&v.iter().map(|x| x * 1_000_000).collect::<Vec<_>>());
    let win = ms((0..15).map(|i| if i < 8 { 100 } else { 200 }).collect());
    let other = |i| match i {
        0..5 => 92,
        5..7 => 94,
        7 => 101,
        _ => 192,
    };
    let other = ms((0..15).map(other).collect());
    assert!(matches!(
        speedup(&other, &win),
        crate::judge::Verdict::Slower { .. }
    ));
    let rows = vec![
        result(0, "win", skipped(), win),
        result(1, "other", skipped(), other),
    ];
    assert!(rows[0].stats.median_s < rows[1].stats.median_s);
    let term = terminal(&suite_report(config(15), rows));
    assert!(term.contains("1.04x slower than other"), "{term}");
    assert!(term.contains("95% CI: 1.04x .. 1.09x"));
    assert!(!term.contains("0.96x slower than"));
}

#[test]
fn summarize_hw_and_renderers_format_counter_medians_ipc_ratios_and_load_warnings() {
    let counted = |i, c, b: Option<u64>| Sample {
        hw: Some(HwSample {
            instructions: Some(i),
            cycles: Some(c),
            branch_misses: b,
            ..Default::default()
        }),
        ..sample(0, 1_000_000, 4096, 500_000, 100_000)
    };
    let plain = sample(0, 1_000_000, 4096, 500_000, 100_000);
    assert!(summarize_hw(&[plain]).is_none());
    let (a, b, c) = (
        counted(2_000_000, 1_000_000, Some(1200)),
        counted(4_000_000, 2_000_000, Some(2400)),
        counted(1_000_000, 500_000, Some(600)),
    );
    let h = summarize_hw(&[a.clone(), b, c.clone()]).unwrap();
    assert_eq!(h.instructions_median, Some(2_000_000));
    assert_eq!(h.cycles_median, Some(1_000_000));
    assert_eq!(h.branch_misses_median, Some(1200));
    assert!(close(h.ipc.unwrap(), 2.0, 1e-9));
    let z = summarize_hw(&[counted(100, 0, None)]).unwrap();
    assert!(z.ipc.is_none() && z.branch_misses_median.is_none());

    let r = instructions_ratio(Some(2_000_000), Some(1_000_000));
    assert!(close(r.unwrap(), 2.0, 1e-9));
    assert_eq!(instructions_ratio(Some(2_000_000), Some(0)), None);
    assert_eq!(instructions_ratio(Some(0), Some(1_000_000)), Some(0.0));
    assert_eq!(instructions_ratio(None, Some(1_000_000)), None);
    assert_eq!(instructions_ratio(Some(2_000_000), None), None);

    let mut rows = vec![
        result(0, "base", skipped(), vec![a]),
        result(1, "cand", skipped(), vec![c]),
    ];
    rows[0].hw = Some(h);
    rows[1].hw = Some(HwStats {
        instructions_median: Some(1_000_000),
        cycles_median: Some(500_000),
        branch_misses_median: Some(600),
        ipc: Some(2.0),
        instructions_ratio: Some(2.0),
    });
    let mut cfg = config(1);
    (cfg.hw, cfg.max_load, cfg.locked) = (true, Some(4.0), true);
    let mut rep = suite_report(cfg, rows);
    rep.host.load_1m = Some(2.35);
    rep.notes =
        vec!["high host load: 1-minute load average is 2.35 (> 1.0); timings may be noisy".into()];
    let term = terminal(&rep);
    for t in [
        "load 2.35 (> 1.0)",
        "Hardware counters",
        "1.00M (2.00x)",
        "2.00",
    ] {
        assert!(term.contains(t), "{t}");
    }
    let md = markdown(&rep);
    for t in [
        "**2.35** (> 1.0)",
        "### Hardware counters",
        "1.00M (2.00x)",
        "**Note:**",
    ] {
        assert!(md.contains(t), "{t}");
    }
    round_trip(&rep);
}

#[test]
fn rss_is_floored_parse_proc_vmhwm_bytes_fmt_rss_cell_and_floored_rss_medians() {
    // A floor of zero stands for the platforms that measure a child alone.
    let f = 7_864_320;
    assert!(!rss_is_floored(f, 0) && !rss_is_floored(1_048_576, 0));
    assert!(rss_is_floored(f, f) && rss_is_floored(4_194_304, f));
    assert!(!rss_is_floored(f + 1, f) && !rss_is_floored(0, f));

    let status = "Name:\ttrue\nVmPeak:\t   5120 kB\nVmHWM:\t   1408 kB\nVmRSS:\t   1280 kB\n";
    assert_eq!(parse_hwm(status), Some(1_441_792));
    for bad in [
        "VmPeak:\t   5120 kB\nVmRSS:\t   1280 kB\n",
        "VmHWM:\t      0 kB\n",
        "VmHWM:\t    abc kB\n",
        "VmHWM:\t   1408 MB\n",
        "VmHWM:\t99999999999999999999 kB\n",
        "VmHWM:\t18014398509481984 kB\n",
    ] {
        assert_eq!(parse_hwm(bad), None, "{bad}");
    }

    let cell = |median, floor| {
        rss(&ResourceStats {
            peak_rss_median_bytes: median,
            peak_rss_floor_bytes: floor,
            ..Default::default()
        })
    };
    assert_eq!(cell(1_572_864, None), "1.50 MiB");
    assert_eq!(cell(1_572_864, Some(f)), "1.50 MiB");
    assert_eq!(cell(0, None), "n/a");
    assert_eq!(cell(0, Some(0)), "n/a");
    assert_eq!(cell(0, Some(f)), "<= 7.50 MiB");

    let with =
        |v: &[u64]| -> Vec<Sample> { v.iter().map(|r| sample(0, 1_000_000, *r, 0, 0)).collect() };
    // Half of the samples unmeasured leaves no median, instead of half of the other one.
    let even = summarize(&with(&[0, 20_971_520]), 0).1;
    assert_eq!(
        (even.peak_rss_median_bytes, even.peak_rss_max_bytes),
        (0, 20_971_520)
    );
    let odd = summarize(&with(&[0, 20_971_520, 23_068_672]), 0).1;
    assert_eq!(odd.peak_rss_median_bytes, 20_971_520);

    let mut s = with(&[0, 20_971_520]);
    fill_floored_rss(&mut s, 1_441_792);
    assert_eq!(
        (s[0].peak_rss_bytes, s[1].peak_rss_bytes),
        (1_441_792, 20_971_520)
    );

    let floored = ResourceStats {
        peak_rss_floor_bytes: Some(f),
        ..even
    };
    let text = serde_json::to_string(&floored).unwrap();
    assert_eq!(
        serde_json::from_str::<ResourceStats>(&text).unwrap(),
        floored
    );
}

#[test]
fn load_tracker_tracks_before_peak_after_and_max_load_rejects_over_limit_and_unreadable_samples() {
    let mut l = Load::default();
    for v in [Some(0.4), Some(1.8), Some(0.7), Some(-2.0), None] {
        l.record(v);
    }
    assert_eq!(
        (l.before, l.peak, l.after),
        (Some(0.4), Some(1.8), Some(0.7))
    );

    assert!(check_load(Some(0.5), Some(1.0), "after round 1").is_ok());
    assert!(check_load(Some(0.5), Some(0.5), "after round 16").is_ok());
    let msg = |now, limit, phase| {
        let e = check_load(now, Some(limit), phase).unwrap_err();
        assert_eq!(e.kind, Kind::LoadTooHigh);
        e.message
    };
    assert_eq!(
        msg(Some(0.504), 0.5, "after round 16"),
        "host 1-minute load average 0.504 exceeds --max-load 0.500 (after round 16)"
    );
    let r16 = "after round 16";
    let cases: &[(Option<f64>, f64, &str, &[&str])] = &[
        (
            Some(1.5),
            1.0,
            "after round 2",
            &["after round 2", "1.50", "1.00"],
        ),
        (Some(0.05), 0.0001, "before run", &["0.0500", "0.0001"]),
        // Both numbers widen together until they differ.
        (Some(0.504), 0.501, r16, &["0.504 exceeds --max-load 0.501"]),
        (Some(0.5), 0.499, r16, &["0.500 exceeds --max-load 0.499"]),
        (
            Some(0.004),
            0.0001,
            r16,
            &["0.0040 exceeds --max-load 0.0001"],
        ),
        (
            Some(0.00014),
            0.0001,
            r16,
            &["0.00014 exceeds --max-load 0.00010"],
        ),
        (
            Some(0.500_000_000_000_000_1),
            0.5,
            r16,
            &["0.5000000000000001 exceeds --max-load 0.5000000000000000"],
        ),
        (Some(1.0e-20), 0.0, r16, &["1e-20 exceeds --max-load 0.0"]),
        (Some(0.001), -0.0, r16, &["0.001 exceeds --max-load 0.000"]),
        (None, 1.0, "after run", &["after run"]),
        (Some(f64::NAN), 1.0, r16, &["NaN exceeds --max-load 1.00"]),
        (
            Some(f64::INFINITY),
            1.0,
            r16,
            &["inf exceeds --max-load 1.00"],
        ),
        (Some(0.1), f64::NAN, "direct", &[]),
        (Some(0.1), f64::INFINITY, "direct", &[]),
        (Some(0.1), f64::NEG_INFINITY, "direct", &[]),
        (Some(0.1), -0.1, "direct", &[]),
    ];
    for (now, limit, phase, parts) in cases {
        let m = msg(*now, *limit, phase);
        assert!(parts.iter().all(|p| m.contains(p)), "{m}");
    }
    let nan = Some(f64::NAN);
    let mut l = Load {
        before: nan,
        peak: nan,
        after: nan,
    };
    l.record(Some(0.35));
    assert_eq!(
        (l.before, l.peak, l.after),
        (Some(0.35), Some(0.35), Some(0.35))
    );

    let mut c = config(1);
    c.pinned_cpu = Some(2);
    let mut rep = suite_report(
        c,
        vec![result(
            0,
            "a",
            skipped(),
            vec![sample(0, 1_000_000, 0, 0, 0)],
        )],
    );
    (rep.host.load_1m, rep.host.loadavg_before_1m) = (Some(0.4), Some(0.4));
    (rep.host.loadavg_peak_1m, rep.host.loadavg_after_1m) = (Some(1.8), Some(0.7));
    let term = terminal(&rep);
    assert!(term.contains("load before/peak/after 0.40/1.80/0.70 NOISY"));
    assert!(term.contains("Pin: CPU 2"));
    let md = markdown(&rep);
    for t in ["0.40/1.80/0.70", "NOISY", "CPU 2"] {
        assert!(md.contains(t), "{t}");
    }
    round_trip(&rep);
}

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}
fn p16(b: &mut [u8], at: usize, v: u16) {
    put(b, at, &v.to_le_bytes());
}
fn p32(b: &mut [u8], at: usize, v: u32) {
    put(b, at, &v.to_le_bytes());
}
fn p64(b: &mut [u8], at: usize, v: u64) {
    put(b, at, &v.to_le_bytes());
}

fn facts(m: &BinaryMeta) -> (&str, &str, &str) {
    (&m.format, &m.arch, &m.linkage)
}

#[test]
fn binary_inspector_parses_elf64_dynamic_and_static_mach_o_64_and_shebang_scripts() {
    // A dynamic x86-64 image with .text (128 bytes), .symtab (64) and .debug_info (96).
    let mut b = vec![0u8; 704];
    put(&mut b, 0, b"\x7fELF\x02\x01\x01");
    p16(&mut b, 16, 3);
    p16(&mut b, 18, 62);
    p64(&mut b, 32, 64);
    p64(&mut b, 40, 256);
    for (at, v) in [(54, 56), (56, 2), (58, 64), (60, 6), (62, 1)] {
        p16(&mut b, at, v);
    }
    p32(&mut b, 64, 3);
    p32(&mut b, 120, 2);
    put(
        &mut b,
        180,
        b"\0.shstrtab\0.text\0.dynstr\0.dynamic\0.debug_info\0libc.so.6\0libm.so.6\0",
    );
    // Section headers: name, type, flags, offset, size.
    for (i, name, kind, flags, off, size) in [
        (1, 1, 3, 0, 180, 66),
        (2, 11, 1, 6, 0, 128),
        (3, 0, 2, 0, 0, 64),
        (4, 34, 1, 0, 0, 96),
        (5, 25, 6, 2, 640, 48),
    ] {
        let at = 256 + i * 64;
        p32(&mut b, at, name);
        p32(&mut b, at + 4, kind);
        p64(&mut b, at + 8, flags);
        p64(&mut b, at + 24, off);
        p64(&mut b, at + 32, size);
    }
    p32(&mut b, 576 + 40, 1);
    for (i, v) in [1, 46, 1, 56, 0, 0].into_iter().enumerate() {
        p64(&mut b, 640 + i * 8, v);
    }
    let m = inspect("/usr/bin/demo", &b);
    assert_eq!(facts(&m), ("ELF64", "x86_64", "dynamic"));
    assert_eq!(m.needed_libs, ["libc.so.6", "libm.so.6"]);
    assert_eq!((m.text_bytes, m.debug_bytes, m.file_bytes), (128, 96, 704));
    assert_eq!(m.stripped_bytes, 704 - (64 + 96));
    assert!(!m.is_stripped);

    // A symbol table named .debug_info is still a symbol table.
    let mut sym = b.clone();
    p32(&mut sym, 448, 34);
    let s = inspect("/usr/bin/demo_sym_dbg", &sym);
    assert!(!s.is_stripped);
    assert_eq!((s.stripped_bytes, s.debug_bytes), (704 - (64 + 96), 96));
    p32(&mut sym, 452, 11);
    let s = inspect("/usr/bin/demo", &sym);
    assert_eq!((s.debug_bytes, s.stripped_bytes), (96, 704 - 96));

    let mut st = vec![0u8; 128];
    put(&mut st, 0, b"\x7fELF\x02\x01\x01");
    p16(&mut st, 16, 2);
    p16(&mut st, 18, 183);
    let s = inspect("./static_tool", &st);
    assert_eq!(facts(&s), ("ELF64", "aarch64", "static"));
    assert!(s.is_stripped && s.stripped_bytes == 128 && s.debug_bytes == 0);

    // Mach-O with __text (256 bytes), a symbol table of 80 bytes and one dylib.
    let mut mo = vec![0u8; 320];
    for (at, v) in [
        (0, 0xfeed_facf),
        (4, 0x0100_000c),
        (16, 3),
        (20, 232),
        (32, 0x19),
        (36, 152),
        (96, 1),
        (184, 2),
        (188, 24),
        (196, 2),
        (204, 48),
        (208, 0x0c),
        (212, 56),
        (216, 24),
    ] {
        p32(&mut mo, at, v);
    }
    put(&mut mo, 104, b"__text");
    put(&mut mo, 120, b"__TEXT");
    p64(&mut mo, 144, 256);
    put(&mut mo, 232, b"/usr/lib/libSystem.B.dylib\0");
    let s = inspect("/bin/mac_tool", &mo);
    assert_eq!(facts(&s), ("Mach-O 64", "aarch64", "dynamic"));
    assert_eq!((s.text_bytes, s.debug_bytes), (256, 0));
    assert!(s.stripped_bytes == 320 - 80 && !s.is_stripped);
    assert_eq!(s.needed_libs, ["libSystem.B.dylib"]);

    // Damaged images report unknown linkage instead of static.
    let s = inspect("/usr/bin/trunc", &b[..639]);
    assert_eq!(facts(&s), ("ELF64", "x86_64", "unknown"));
    assert_eq!(s.text_bytes, 0);
    p32(&mut mo, 96, 99);
    let s = inspect("/bin/bad_mac", &mo);
    assert_eq!(facts(&s), ("Mach-O 64", "aarch64", "unknown"));
    assert_eq!(s.text_bytes, 0);

    let s = inspect("./run.sh", b"#!/bin/sh\necho ok\n");
    assert_eq!(
        (s.format.as_str(), s.linkage.as_str()),
        ("script", "script")
    );
    assert_eq!((s.debug_bytes, s.needed_libs), (0, vec!["/bin/sh".into()]));

    let text = serde_json::to_string(&m).unwrap();
    assert!(text.contains("\"debug_bytes\":96"));
    assert_eq!(serde_json::from_str::<BinaryMeta>(&text).unwrap(), m);
    let old: BinaryMeta = serde_json::from_str(r#"{"path":"/x","format":"ELF64","arch":"x86_64","file_bytes":100,"stripped_bytes":100,"text_bytes":50,"is_stripped":true,"linkage":"static","needed_libs":[]}"#).unwrap();
    assert_eq!(old.debug_bytes, 0);
}

/// `(name, virtual size, address, raw size, raw offset, flags)`.
type PeSection = (&'static [u8], u32, u32, u32, u32, u32);

fn pe_image(len: usize, at: usize, machine: u16, opt: u16, sections: &[PeSection]) -> Vec<u8> {
    let mut b = vec![0u8; len];
    put(&mut b, 0, b"MZ");
    p32(&mut b, 0x3c, at as u32);
    put(&mut b, at, b"PE\0\0");
    p16(&mut b, at + 4, machine);
    p16(&mut b, at + 6, sections.len() as u16);
    p16(&mut b, at + 20, opt);
    p16(&mut b, at + 24, 0x020b);
    for (i, s) in sections.iter().enumerate() {
        let e = at + 24 + usize::from(opt) + i * 40;
        put(&mut b, e, s.0);
        for (o, v) in [(8, s.1), (12, s.2), (16, s.3), (20, s.4), (36, s.5)] {
            p32(&mut b, e + o, v);
        }
    }
    b
}

#[test]
fn pe32_plus_binary_inspector_parses_sections_textbss_skip_and_idata_imports() {
    // .textbss is executable but uninitialized, so it must not count as code.
    let mut b = pe_image(
        1536,
        128,
        0x8664,
        240,
        &[
            (b".text", 512, 0x1000, 512, 640, 0x6000_0020),
            (b".idata", 256, 0x2000, 256, 1152, 0xc000_0040),
            (b".debug_i", 128, 0x3000, 128, 1408, 0x4200_0040),
            (b".textbss", 4096, 0x4000, 0, 0, 0xe000_00a0),
        ],
    );
    for (at, v) in [(260, 16), (272, 0x2000), (276, 80)] {
        p32(&mut b, at, v);
    }
    for (at, name) in [(1152, 0x2080), (1172, 0x2090), (1192, 0x20a0)] {
        p32(&mut b, at, 0x2060);
        p32(&mut b, at + 12, name);
        p32(&mut b, at + 16, 0x2070);
    }
    put(&mut b, 1280, b"KERNEL32.dll\0");
    put(&mut b, 1296, b"WS2_32.dll\0");
    put(&mut b, 1312, b"bcrypt.dll\0");
    let m = inspect("C:\\Tools\\demo.exe", &b);
    assert_eq!(facts(&m), ("PE32+", "x86_64", "dynamic"));
    assert_eq!(m.needed_libs, ["KERNEL32.dll", "WS2_32.dll", "bcrypt.dll"]);
    assert_eq!((m.text_bytes, m.debug_bytes), (512, 128));
    assert_eq!((m.file_bytes, m.stripped_bytes), (1536, 1536 - 128));
    assert!(!m.is_stripped);

    let arm = pe_image(
        768,
        64,
        0xaa64,
        112,
        &[(b".text", 300, 0x1000, 512, 256, 0x6000_0020)],
    );
    let m = inspect("C:\\Tools\\arm.exe", &arm);
    assert_eq!(facts(&m), ("PE32+", "aarch64", "static"));
    assert!(m.is_stripped && m.text_bytes == 300 && m.debug_bytes == 0);
    assert!(m.stripped_bytes == 768 && m.needed_libs.is_empty());

    // A 32-bit image with a short optional header, and a truncated 64-bit one.
    let mut old = pe_image(128, 64, 0, 16, &[]);
    p16(&mut old, 88, 0x010b);
    assert_eq!(inspect("old32.exe", &old).format, "other");
    let m = inspect("C:\\Tools\\trunc.exe", &arm[..220]);
    assert_eq!(facts(&m), ("PE32+", "aarch64", "unknown"));
    assert_eq!(m.text_bytes, 0);

    // The path helpers follow the rules of this platform.
    use crate::binary::{basename, join_cwd};
    assert_eq!(basename("a\\b"), "a\\b");
    assert_eq!((basename("/a/b/"), basename("/")), ("b", "/"));
    assert_eq!(
        join_cwd(Some("/w"), "D:\\abs\\tool.exe"),
        "/w/D:\\abs\\tool.exe"
    );
}

#[test]
fn pe32_plus_import_directory_smaller_than_one_descriptor_returns_no_dlls() {
    let mut b = pe_image(
        1024,
        128,
        0x8664,
        240,
        &[(b".rdata", 256, 0x1000, 256, 512, 0x4000_0040)],
    );
    for (at, v) in [
        (260, 16),
        (272, 0x1000),
        (276, 40),
        (368, 0x1040),
        (372, 0),
        (512, 0x1060),
        (524, 0x1080),
        (528, 0x1070),
        (580, 0x1090),
    ] {
        p32(&mut b, at, v);
    }
    put(&mut b, 640, b"KERNEL32.dll\0");
    put(&mut b, 656, b"DELAY.dll\0");
    let libs = |b: &[u8]| inspect("x.exe", b).needed_libs;
    assert_eq!(libs(&b), ["KERNEL32.dll"]);
    p32(&mut b, 276, 0);
    assert!(libs(&b).is_empty());
    p32(&mut b, 276, 19);
    assert!(libs(&b).is_empty());
    // The delay-import directory has 32-byte descriptors.
    p32(&mut b, 372, 31);
    assert!(libs(&b).is_empty());
    p32(&mut b, 372, 32);
    assert_eq!(libs(&b), ["DELAY.dll"]);
}

#[test]
fn macho64_meta_adds_bounded_dwarf_filesize_to_strip_drop_capped_at_file_bytes() {
    // A __DWARF segment of 120 bytes and a symbol table of 50.
    let mut b = vec![0u8; 500];
    for (at, v) in [
        (0, 0xfeed_facf),
        (4, 0x0100_000c),
        (16, 2),
        (20, 96),
        (32, 0x19),
        (36, 72),
        (104, 2),
        (108, 24),
        (116, 2),
        (124, 18),
    ] {
        p32(&mut b, at, v);
    }
    put(&mut b, 40, b"__DWARF");
    p64(&mut b, 80, 120);
    let m = inspect("/bin/mac_dwarf", &b);
    assert!(!m.is_stripped);
    assert_eq!((m.stripped_bytes, m.debug_bytes), (330, 120));

    let m = inspect("/bin/mac_dwarf_cap", &b[..150]);
    assert!(!m.is_stripped);
    assert_eq!((m.stripped_bytes, m.debug_bytes), (150, 120));

    let mut two = vec![0u8; 200];
    put(&mut two, 0, &b[..104]);
    p32(&mut two, 20, 144);
    put(&mut two, 104, &b[32..104]);
    let m = inspect("/bin/mac_dwarf_two", &two);
    assert!(!m.is_stripped && m.debug_bytes == 200);
}

/// The renderer half of the upstream test "IsaScanner counts ..."; the rest is in `isa.rs`.
pub fn binary_cells_name_the_isa_finding() {
    let meta = |zmm, note: Option<&str>| BinaryMeta {
        zmm_insns: zmm,
        isa_note: note.map(Into::into),
        ..Default::default()
    };
    assert!(binary(&Some(meta(Some(76), None))).contains("zmm=76"));
    assert!(binary(&Some(meta(None, Some("not x86-64")))).contains("not x86-64"));
}

/// Decimal places beyond 18 are clamped (part of "R3: PATH exec alignment, ...").
pub fn decimals_are_clamped() {
    assert_eq!(fixed(1.5, 18), fixed(1.5, 255));
}
