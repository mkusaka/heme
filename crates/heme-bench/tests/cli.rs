//! End-to-end runs. Timings vary, so these check structure, schedules, artifacts and exit codes.
use serde_json::Value;
use std::io::{Read, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_hbench");

fn hbench(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("TMPDIR", dir)
        .stdin(Stdio::null());
    c
}
fn run(dir: &Path, args: &[&str]) -> Output {
    hbench(dir, args).output().unwrap()
}
fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}
fn json(dir: &Path, name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(dir.join(name)).unwrap()).unwrap()
}
fn tmp() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}
fn executable(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn live_run_writes_a_complete_report() {
    let d = tmp();
    let args = [
        "-r3",
        "-w1",
        "--json",
        "sub/dir/o.json",
        "--markdown",
        "o.md",
        "-n",
        "one",
        "--bytes",
        "1000",
        "--coded-bytes",
        "10",
        "--coded-bytes",
        "12",
        "--tier",
        "unchecked",
        "--caveat",
        "same host",
        "/bin/echo hi",
        "/bin/echo hi",
    ];
    let o = run(d.path(), &args);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let r = json(d.path(), "sub/dir/o.json");
    assert_eq!(r["schema"], "bbench.v1");
    assert_eq!(r["config"]["order"], "ABBA");
    assert_eq!(
        (&r["parity_checked"], &r["parity_ok"]),
        (&true.into(), &true.into())
    );
    assert_eq!(r["config"]["parity_hash"], "blake3");
    let rows = r["results"].as_array().unwrap();
    assert_eq!(
        (&rows[0]["name"], &rows[1]["name"]),
        (&"one".into(), &"/bin/echo hi".into())
    );
    assert_eq!(rows[0]["parity"]["status"], "BASELINE");
    assert_eq!(
        rows[1]["parity"]["digest"],
        blake3::hash(b"hi\n").to_hex().as_str()
    );
    assert!(rows[0]["speedup"].is_null() && rows[0]["welch"].is_null());
    assert_eq!(
        rows[1]["speedup"]["Inconclusive"]["reason"],
        "InsufficientSamples"
    );
    assert_eq!(rows[1]["size_delta_pct"], 20.0);
    // A, B, B, A, A, B: each sample names the command before it.
    let pred = |i: usize| -> Vec<Value> {
        let s = rows[i]["samples"].as_array().unwrap();
        s.iter().map(|s| s["predecessor"].clone()).collect()
    };
    assert_eq!(pred(0), [Value::Null, 1.into(), 0.into()]);
    assert_eq!(pred(1), [Value::from(0), 1.into(), 0.into()]);
    for s in rows.iter().flat_map(|r| r["samples"].as_array().unwrap()) {
        assert!(s["wall_ns"].as_u64().unwrap() > 0 && s["exit_code"] == 0);
        assert!(s["minor_faults"].is_u64() && s["page_faults"].is_u64());
    }
    let res = &rows[0]["resources"];
    let measured = res["peak_rss_median_bytes"].as_u64().unwrap() > 0;
    assert!(measured || res["peak_rss_floor_bytes"].is_u64());
    let bin = &rows[0]["binary"];
    assert!(bin["path"].as_str().unwrap().ends_with("/echo"));
    assert!(r["host"]["cores"].as_u64().unwrap() > 0);
    assert_eq!(r["publication_tier"], "exploratory");
    let md = std::fs::read_to_string(d.path().join("o.md")).unwrap();
    assert!(md.starts_with("> **Host:** ") && md.contains("| `one` |"));
    assert!(md.contains("### Throughput & size") && md.contains("**Caveats:**\n\n- same host\n"));
    let out = text(&o.stdout);
    assert!(out.starts_with("hbench · ") && out.contains("\nSummary\n"));
    assert!(!out.contains('\x1b'));
}

#[test]
fn different_output_disqualifies_the_candidate() {
    let d = tmp();
    let o = run(
        d.path(),
        &["-r1", "-w0", "--json", "j", "/bin/echo a", "/bin/echo b"],
    );
    assert_eq!(o.status.code(), Some(1));
    let r = json(d.path(), "j");
    assert_eq!(r["parity_ok"], false);
    assert_eq!(r["results"][1]["parity"]["status"], "DIFFER");
    assert!(r["results"][1]["speedup"].is_null());
    assert!(text(&o.stdout).contains("DISQUALIFIED (DIFFER)"));
}

#[test]
fn sorted_verification_accepts_reordered_lines() {
    let d = tmp();
    let cmds = ["printf 'a\\nb\\n'", "printf 'b\\na\\n'"];
    let plain = [&["-q", "-r1", "-w0", "-S", "sh"][..], &cmds].concat();
    assert_eq!(run(d.path(), &plain).status.code(), Some(1));
    let sorted = [&["--verify-sort"][..], &plain].concat();
    assert_eq!(run(d.path(), &sorted).status.code(), Some(0));
}

#[test]
fn hooks_surround_every_launch_and_see_the_child_environment() {
    let d = tmp();
    let o = run(
        d.path(),
        &[
            "-q",
            "-r2",
            "-w1",
            "--verify",
            "--json",
            "hooks.json",
            "-e",
            "TAG=x",
            "-p",
            "printf \"p$TAG\" >> log",
            "-c",
            "printf c >> log",
            "-S",
            "sh",
            "printf r >> log",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    // One parity check, one warmup and two timed runs.
    let log = std::fs::read_to_string(d.path().join("log")).unwrap();
    let prefix = "pxrc".repeat(4);
    let suffix = log
        .strip_prefix(&prefix)
        .expect("parity, warmup and both timed runs must be surrounded by hooks");
    let report = json(d.path(), "hooks.json");
    let row = &report["results"][0];
    assert_eq!(row["stats"]["runs"], 2);
    let samples = row["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 2);
    let peaks: Vec<_> = samples
        .iter()
        .map(|s| s["peak_rss_bytes"].as_u64().unwrap())
        .collect();
    let observed = peaks.iter().filter(|&&bytes| bytes != 0).count() as u64;
    let rs = &row["resources"];
    let count = rs["rss_probe_samples"].as_u64().unwrap();
    let median = rs["peak_rss_median_bytes"].as_u64().unwrap();
    let method = rs["rss_method"].as_str().unwrap();
    let low = peaks[0].min(peaks[1]);
    let high = peaks[0].max(peaks[1]);
    assert_eq!(rs["peak_rss_min_bytes"], low);
    assert_eq!(rs["peak_rss_max_bytes"], high);
    assert_eq!(median, if low == 0 { 0 } else { low + (high - low) / 2 });
    if suffix.is_empty() {
        // No extra attempt: both timed wait4 observations must be measured.
        assert_eq!(method, "wait4", "{log}");
        assert_eq!((observed, count), (2, 2));
        assert!(median > 0 && rs["peak_rss_floor_bytes"].is_null());
    } else if cfg!(target_os = "linux") {
        // A successful extra ptrace observation means the payload really executed.
        if matches!(method, "ptrace_vmhwm" | "mixed") {
            assert_eq!(suffix, "pxrc");
            assert_eq!(observed, 2);
            assert_eq!(count, if method == "ptrace_vmhwm" { 1 } else { 2 });
            if method == "ptrace_vmhwm" {
                assert_eq!(peaks[0], peaks[1]);
            }
            assert!(median > 0 && rs["peak_rss_floor_bytes"].is_null());
        } else {
            // A failed attempt can stop before exec, after prepare. Cleanup still runs.
            // Only an explicit unmeasured floor permits a missing payload marker.
            assert!(matches!(suffix, "pxrc" | "pxc"), "{log}");
            assert_eq!(median, 0);
            assert!(rs["peak_rss_floor_bytes"].as_u64().is_some_and(|f| f > 0));
            assert!(observed < 2);
            assert_eq!(count, observed);
            assert_eq!(method, if observed == 0 { "floored" } else { "wait4" });
            assert!(
                report["notes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|n| n.as_str().is_some_and(|s| s.starts_with("Peak RSS:")))
            );
        }
    } else {
        panic!("unexpected RSS probe hooks on non-Linux: {log}");
    }
}

#[test]
fn child_stdin_directory_and_drained_output() {
    let d = tmp();
    std::fs::write(d.path().join("in"), vec![b'x'; 300_000]).unwrap();
    std::fs::create_dir(d.path().join("sub")).unwrap();
    let stdin = d.path().join("in");
    let args = [
        "-r2",
        "-w0",
        "--output",
        "pipe",
        "--verify",
        "--stdin",
        stdin.to_str().unwrap(),
        "--cwd",
        "sub",
        "--json",
        "j",
        "/bin/cat",
    ];
    assert_eq!(run(d.path(), &args).status.code(), Some(0));
    let r = json(d.path(), "j");
    assert_eq!(r["results"][0]["parity"]["stdout_bytes"], 300_000);
    assert_eq!(r["results"][0]["parity"]["status"], "PASS");
    assert_eq!(r["config"]["cwd"], "sub");
}

#[test]
fn relative_programs_run_in_the_child_directory() {
    let d = tmp();
    std::fs::create_dir(d.path().join("sub")).unwrap();
    executable(&d.path().join("sub/tool"), "#!/bin/sh\npwd\n");
    let o = run(
        d.path(),
        &["-q", "-r1", "-w0", "--cwd", "sub", "--json", "j", "./tool"],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let r = json(d.path(), "j");
    assert_eq!(r["results"][0]["binary"]["path"], "sub/./tool");
    assert_eq!(r["results"][0]["binary"]["format"], "script");
}

#[test]
fn time_budget_respects_the_run_bounds() {
    let d = tmp();
    let runs = |extra: &[&str]| {
        let args = [extra, &["-q", "-w0", "--json", "j", "true"]].concat();
        assert_eq!(run(d.path(), &args).status.code(), Some(0));
        json(d.path(), "j")["config"]["runs"].as_u64().unwrap()
    };
    assert_eq!(runs(&["--min-time", "0", "-m4"]), 4);
    assert_eq!(runs(&["--min-time", "60", "--max-runs", "5"]), 5);
    assert_eq!(runs(&["--min-time", "0.000001", "-m2"]), 2);
}

#[test]
fn random_order_is_reproducible() {
    let d = tmp();
    let order = |seed: &str| {
        let args = [
            "-q",
            "-r6",
            "-w0",
            "--no-verify",
            "--seed",
            seed,
            "--json",
            "j",
            "true",
            "true ",
            " true",
        ];
        assert_eq!(run(d.path(), &args).status.code(), Some(0));
        let r = json(d.path(), "j");
        assert_eq!(r["config"]["order"], "random");
        let mut v = vec![];
        for (i, c) in r["results"].as_array().unwrap().iter().enumerate() {
            v.extend(
                c["samples"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| (s["seq"].as_u64(), i)),
            );
        }
        v.sort_unstable();
        v
    };
    assert_eq!(order("1"), order("1"));
    assert_ne!(order("1"), order("2"));
}

#[test]
fn saved_report_works_as_a_baseline() {
    let d = tmp();
    let rows = |ns: u64| -> String {
        (0..8)
            .map(|i| format!("{{\"name\":\"t\",\"wall_ns\":{}}}\n", ns + i * 1000))
            .collect()
    };
    std::fs::write(d.path().join("a"), rows(10_000_000)).unwrap();
    std::fs::write(d.path().join("b"), rows(20_000_000)).unwrap();
    assert!(
        run(d.path(), &["-q", "--ingest-jsonl", "a", "--json", "base"])
            .status
            .success()
    );
    let args = [
        "--ingest-jsonl",
        "b",
        "--compare",
        "base",
        "--fail-on-regression",
        "50",
        "--json",
        "j",
        "--markdown",
        "m",
    ];
    let o = run(d.path(), &args);
    assert_eq!(o.status.code(), Some(1));
    let c = &json(d.path(), "j")["comparison"];
    assert_eq!((&c["regressions"], &c["failed"]), (&1.into(), &true.into()));
    assert_eq!(c["rows"][0]["direction"], "slower");
    assert!(text(&o.stdout).contains("✗ regression gate FAILED"));
    let md = std::fs::read_to_string(d.path().join("m")).unwrap();
    assert!(md.contains("**REGRESSION**: 2.00x slower"));
}

#[test]
fn a_held_lock_refuses_a_second_run() {
    let d = tmp();
    let mut first = hbench(d.path(), &["-q", "-r1", "-w0", "--lock", "sleep 2"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let dir = d.path().join("bbench-epoch-lock");
    while !dir.join("00000000000000000001.lock").exists() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let o = run(d.path(), &["-q", "-r1", "-w0", "--lock", "true"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains(&format!("lock is held by 'bbench-{}'", first.id())));
    assert!(first.wait().unwrap().success());
    assert!(
        run(d.path(), &["-q", "-r1", "-w0", "--lock", "true"])
            .status
            .success()
    );
}

#[test]
fn load_gate_refuses_before_running() {
    let d = tmp();
    let o = run(
        d.path(),
        &["-q", "-r1", "-w0", "--max-load", "0", "touch ran"],
    );
    // Only a machine with a load of exactly zero may pass.
    if o.status.code() != Some(0) {
        assert_eq!(o.status.code(), Some(2));
        assert!(text(&o.stderr).contains("exceeds --max-load 0"));
        assert!(!d.path().join("ran").exists());
    }
}

/// A minimal x86-64 Mach-O or ELF header is enough for the scan, because `objdump` is replaced.
#[test]
fn isa_scan_reads_the_disassembler_on_path() {
    let d = tmp();
    let mut elf = vec![0u8; 64];
    elf[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    elf[16] = 2;
    elf[18] = 62;
    std::fs::write(d.path().join("prog"), &elf).unwrap();
    executable(
        &d.path().join("objdump"),
        "#!/bin/sh\nprintf ' 10:\\tvaddps %%zmm0,%%zmm1,%%zmm2\\n 16:\\tret\\n'\n",
    );
    let path = format!("{}:/usr/bin:/bin", d.path().display());
    let go = |mode: &str| {
        let args = [
            "-q", "-r1", "-w0", mode, "--bin", "prog", "--json", "j", "true",
        ];
        hbench(d.path(), &args).env("PATH", &path).output().unwrap()
    };
    // Prefer our stand-in even where llvm-objdump is installed in /usr/bin.
    std::fs::copy(d.path().join("objdump"), d.path().join("llvm-objdump")).unwrap();
    assert_eq!(go("--check-isa").status.code(), Some(0));
    let b = &json(d.path(), "j")["results"][0]["binary"];
    assert_eq!(
        (&b["zmm_insns"], &b["disasm_lines"]),
        (&1.into(), &2.into())
    );
    let o = go("--forbid-avx512");
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o.stderr).contains("'prog' contains 1 %zmm instruction(s)"));
}

#[test]
fn a_binary_replaced_during_the_run_is_reported() {
    let d = tmp();
    let mut elf = vec![0u8; 64];
    elf[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    elf[18] = 183;
    std::fs::write(d.path().join("prog"), &elf).unwrap();
    let args = [
        "-q",
        "-r1",
        "-w0",
        "--check-isa",
        "-p",
        "touch -t 200001010000 prog",
        "--bin",
        "prog",
        "--json",
        "j",
        "true",
    ];
    assert_eq!(run(d.path(), &args).status.code(), Some(0));
    let r = json(d.path(), "j");
    assert_eq!(
        r["results"][0]["binary"]["isa_note"],
        "unverified: binary changed before execution"
    );
    let args = args.map(|a| {
        if a == "--check-isa" {
            "--forbid-avx512"
        } else {
            a
        }
    });
    std::fs::write(d.path().join("prog"), &elf).unwrap();
    let o = run(d.path(), &args);
    assert_eq!(o.status.code(), Some(2));
    assert!(text(&o.stderr).contains("changed before execution"));
}

#[test]
fn closed_stdout_is_a_quiet_success() {
    let d = tmp();
    for args in [&["--help"][..], &["-r1", "-w0", "true"]] {
        let (r, w) = std::io::pipe().unwrap();
        drop(r);
        let o = hbench(d.path(), args).stdout(w).output().unwrap();
        assert_eq!((o.status.code(), o.status.signal()), (Some(0), None));
        assert!(o.stderr.is_empty());
    }
}

#[test]
fn unwritable_stdout_is_an_error_not_lost_output() {
    let d = tmp();
    let read_only = std::fs::File::open("/dev/null").unwrap();
    let o = hbench(d.path(), &["--version"])
        .stdout(read_only)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(text(&o.stderr), "hbench: <stdout>: Bad file descriptor\n");
}

#[test]
fn color_follows_the_terminal_and_environment() {
    let d = tmp();
    let args = ["-q", "-r1", "-w0", "true"];
    let colored = |k: &str, v: &str| {
        let o = hbench(d.path(), &args).env(k, v).output().unwrap();
        o.stdout.contains(&0x1b)
    };
    assert!(!colored("X", "1") && colored("FORCE_COLOR", "1") && colored("CLICOLOR_FORCE", "1"));
    assert!(!colored("FORCE_COLOR", "0"));
    let (mut a, mut b) = (0, 0);
    let null = std::ptr::null_mut();
    // SAFETY: both descriptors are valid out-pointers; null selects default names and modes.
    let rc = unsafe { libc::openpty(&mut a, &mut b, null, null.cast(), null.cast()) };
    assert_eq!(rc, 0);
    // SAFETY: openpty returned two fresh descriptors that nothing else owns.
    let (mut main, sub) = unsafe { (std::fs::File::from_raw_fd(a), OwnedFd::from_raw_fd(b)) };
    // This side stays open until all is read: macOS can drop what is unread when the last copy closes.
    let mut child = hbench(d.path(), &args)
        .stdout(sub.try_clone().unwrap())
        .spawn()
        .unwrap();
    let reader = std::thread::spawn(move || {
        let (mut got, mut buf) = (vec![], [0; 4096]);
        while let Ok(n @ 1..) = main.read(&mut buf) {
            got.extend_from_slice(&buf[..n]);
            if got.ends_with(b"<END>") {
                break;
            }
        }
        got
    });
    child.wait().unwrap();
    std::fs::File::from(sub).write_all(b"<END>").unwrap();
    let got = reader.join().unwrap();
    assert!(got.contains(&0x1b));
}

#[test]
fn invalid_utf8_arguments_are_named() {
    let d = tmp();
    let bad = std::ffi::OsStr::from_bytes(b"a\xe3\x81");
    let o = hbench(d.path(), &["-q"]).arg(bad).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(
        text(&o.stderr),
        "hbench: argument 2 is not valid UTF-8 (byte 3: 0x00)\n"
    );
}

#[test]
fn completions_name_this_binary() {
    let d = tmp();
    for sh in ["bash", "zsh", "fish"] {
        let o = run(d.path(), &["--completions", sh]);
        let t = text(&o.stdout);
        assert!(o.status.success() && t.contains("hbench") && t.contains("ingest-jsonl"));
    }
    let script = run(d.path(), &["--completions", "bash"]).stdout;
    let mut sh = Command::new("bash")
        .arg("-n")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    sh.stdin.take().unwrap().write_all(&script).unwrap();
    assert!(sh.wait().unwrap().success());
}

/// Every combination of unusable standard descriptors.
const CLOSED: [&str; 7] = ["0", "1", "2", "01", "02", "12", "012"];

/// Runs the tool with the descriptors in `closed` open in the wrong direction only.
fn run_unusable(dir: &Path, closed: &str, args: &[&str]) -> Output {
    let mut script = String::from("exec \"$0\" \"$@\"");
    for fd in closed.chars() {
        script += if fd == '0' {
            " 0>/dev/null"
        } else if fd == '1' {
            " 1</dev/null"
        } else {
            " 2</dev/null"
        };
    }
    Command::new("/bin/sh")
        .args(["-c", &script, BIN])
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn unusable_descriptors_are_reported() {
    let d = tmp();
    std::fs::write(d.path().join("i"), "{\"name\":\"a\",\"wall_ns\":10}\n").unwrap();
    for c in CLOSED {
        let check = |args: &[&str], code: i32, err: &str| {
            let o = run_unusable(d.path(), c, args);
            assert_eq!(o.status.code(), Some(code), "closed {c}: {args:?}");
            let want = if c.contains('2') { "" } else { err };
            assert_eq!(text(&o.stderr), want, "closed {c}: {args:?}");
        };
        let (code, err) = if c.contains('1') {
            (2, "hbench: <stdout>: Bad file descriptor\n")
        } else {
            (0, "")
        };
        check(&["--help"], code, err);
        check(&["--version"], code, err);
        // The report file is complete even when the table has nowhere to go.
        let live = [
            "-q",
            "-r1",
            "-w0",
            "--verify",
            "--output",
            "pipe",
            "--json",
            "live",
            "/bin/echo hi",
        ];
        check(&["-q", "--ingest-jsonl", "i", "--json", "j"], code, err);
        check(&live, code, err);
        assert_eq!(
            json(d.path(), "j")["results"][0]["samples"][0]["wall_ns"],
            10
        );
        assert_eq!(
            json(d.path(), "live")["results"][0]["parity"]["stdout_bytes"],
            3
        );
        let missing = "hbench: failed to spawn 'nosuchcmd': No such file or directory\n";
        check(&["-r1", "-w0", "nosuchcmd"], 1, missing);
        check(&["-r0", "true"], 2, "hbench: --runs must be at least 1\n");
        std::fs::remove_file(d.path().join("j")).unwrap();
        std::fs::remove_file(d.path().join("live")).unwrap();
    }
}
