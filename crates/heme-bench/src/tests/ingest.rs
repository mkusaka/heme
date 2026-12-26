//! `--ingest-jsonl` and hardware counter residency.
use super::*;
use crate::hw;
use crate::ingest::{Group, check_mux, parse, record_mux};
use crate::suite::{coded_metrics, ingested_parity, throughput, worst_mux};

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn groups(text: &str, names: &[&str]) -> Vec<Group> {
    parse(text, "f.jsonl", false, &words(names)).unwrap().0
}

fn refused(text: &str, strict: bool, names: &[&str]) -> String {
    parse(text, "m.jsonl", strict, &words(names))
        .err()
        .unwrap_or_else(|| panic!("accepted {text}"))
}

fn sha_parity(g: &[Group]) -> Vec<Parity> {
    #[rustfmt::skip]
    let o = options(&["--ingest-jsonl", "x", "--verify-hash", "sha256", "--ignore-failure"]);
    ingested_parity(&o, g).unwrap()
}

#[test]
fn parse_ingest_jsonl_and_throughput_coded_bytes_pipeline_validate_reorder_and_round_trip() {
    let (mib, mb) = throughput(Some(1_048_576), 0.5);
    assert!(close(mib.unwrap(), 2.0, 1e-9) && close(mb.unwrap(), 2.097152, 1e-9));
    assert_eq!(throughput(Some(0), 1.0).0, None);
    assert_eq!(throughput(Some(100), 0.0).0, None);
    assert_eq!(throughput(Some(u64::MAX), 1.0e-308), (None, None));
    let (ratio, delta) = coded_metrics(Some(1000), Some(500), Some(500), 0);
    assert_eq!((ratio, delta), (Some(0.5), None));
    let (ratio, delta) = coded_metrics(Some(1000), Some(400), Some(500), 1);
    assert!(ratio == Some(0.4) && close(delta.unwrap(), -20.0, 1e-9));

    let up = DIGEST.to_uppercase();
    let good = format!(
        "{{\"name\":\"first\",\"wall_ns\":1000000,\"digest\":\"{DIGEST}\",\"hw_time_enabled\":100,\"hw_time_running\":100,\"instructions\":5000,\"cycles\":2500}}\n{{\"name\":\"second\",\"wall_ns\":500000,\"digest\":\"{up}\",\"hw_time_enabled\":100,\"hw_time_running\":100,\"instructions\":2500,\"cycles\":1250}}\n"
    );
    let (g, pct) = parse(&good, "t.jsonl", true, &[]).unwrap();
    assert_eq!(
        (g[0].name.as_str(), g[1].name.as_str()),
        ("first", "second")
    );
    assert_eq!((g.len(), pct), (2, Some(100.0)));
    assert_eq!(g[1].digest.as_deref(), Some(DIGEST));
    let g = groups(&good, &["second", "first"]);
    assert_eq!(
        (g[0].name.as_str(), g[1].name.as_str()),
        ("second", "first")
    );

    for bad in [
        "   \n\n",
        "{not-json}\n",
        "{\"wall_ns\":100}\n",
        "{\"name\":\"a\"}\n",
        "{\"name\":\"a\",\"wall_ns\":100,\"bytes\":0}\n",
        "{\"name\":\"a\",\"wall_ns\":100,\"digest\":\"xyz\"}\n",
        "{\"name\":\"a\",\"wall_ns\":100,\"hw_time_enabled\":50,\"hw_time_running\":100}\n",
    ] {
        refused(bad, false, &[]);
    }
    refused("{\"name\":\"a\",\"wall_ns\":100}\n", false, &["missing"]);
    let timed = |e, r| {
        format!(
            "{{\"name\":\"a\",\"wall_ns\":100,\"hw_time_enabled\":{e},\"hw_time_running\":{r}}}\n"
        )
    };
    assert!(refused(&timed(100, 50), true, &[]).contains("50.0%"));
    assert!(refused(&timed(0, 0), true, &[]).contains("0.0%"));
    let (_, pct) = parse(&timed(100, 75), "m.jsonl", false, &[]).unwrap();
    assert_eq!(pct, Some(75.0));

    let g = groups(
        "{\"name\":\"a\",\"wall_ns\":100,\"exit_code\":0}\n{\"name\":\"a\",\"wall_ns\":100,\"exit_code\":1}\n",
        &[],
    );
    let p = &sha_parity(&g)[0];
    assert!(!p.matches_baseline && p.status == "DIFFER");
    assert!(p.reason.contains("inconsistent sample exit code"));

    let d = Dir::new();
    let line = |name: &str, ns: u64| {
        format!(
            "{{\"name\":\"{name}\",\"wall_ns\":{ns},\"stdout_bytes\":4,\"digest\":\"{DIGEST}\",\"hw_time_enabled\":1000,\"hw_time_running\":1000}}\n"
        )
    };
    let text = line("base", 10_000_000).repeat(2) + &line("cand", 5_000_000).repeat(2);
    let input = d.file("in.jsonl", text);
    let (js, md) = (d.at("out.json"), d.at("out.md"));
    // The analysis host's load does not matter, so --max-load is ignored.
    #[rustfmt::skip]
    let code = exec(&[
        "--ingest-jsonl", &input, "--max-load", "0.0001", "--tier", "idiomatic-safe",
        "--cpu-target", "x86-64-v3", "--caveat", "demo caveat", "--bytes", "1048576",
        "--coded-bytes", "500000", "--coded-bytes", "400000", "--strict-hw-mux",
        "--json", &js, "--markdown", &md,
    ]);
    assert_eq!(code, 0);
    let text = read(&js);
    assert!(!text.contains("\"page_faults\"") && !text.contains("\"page_faults_median\""));
    assert!(text.contains("\"minor_faults_median\": null"));
    assert!(text.contains("\"voluntary_csw_median\": null"));
    let r = report(&js);
    assert_eq!(r.config.tier.as_deref(), Some("idiomatic-safe"));
    assert_eq!(r.config.cpu_target.as_deref(), Some("x86-64-v3"));
    assert_eq!(
        (r.config.ingested_jsonl, r.config.strict_hw_mux),
        (Some(true), Some(true))
    );
    assert_eq!(r.config.max_load, None);
    let h = &r.host;
    assert!(h.load_1m.is_none() && h.loadavg_before_1m.is_none());
    assert!(h.loadavg_peak_1m.is_none() && h.loadavg_after_1m.is_none());
    assert_eq!(r.caveats, ["demo caveat"]);
    assert_eq!(r.hw_mux_min_pct, Some(100.0));
    assert!(close(r.results[1].size_delta_pct.unwrap(), -20.0, 1e-9));
    let text = read(&md);
    for t in ["Caveats:", "demo caveat", "Throughput & size"] {
        assert!(text.contains(t), "{t}");
    }
    assert!(!text.contains("NOISY"));

    let row =
        |n: &str, dig: &str| format!("{{\"name\":\"{n}\",\"wall_ns\":100,\"digest\":\"{dig}\"}}\n");
    let diff = row("a", &"a".repeat(64)) + &row("b", &"b".repeat(64));
    let diff = d.file("diff.jsonl", diff);
    assert_eq!(exec(&["--ingest-jsonl", &diff]), 1);
    assert_eq!(exec(&["--ingest-jsonl", &diff, "--no-verify"]), 0);
    let short = d.file("short.jsonl", row("a", "aa"));
    assert_eq!(exec(&["--ingest-jsonl", &short]), 2);

    #[cfg(target_os = "linux")]
    {
        // The first CPU this process may use.
        let status = read("/proc/self/status");
        let list = status
            .lines()
            .find_map(|l| l.strip_prefix("Cpus_allowed_list:"))
            .unwrap();
        let cpu = list.trim().split(['-', ',']).next().unwrap();
        let js = d.at("pin.json");
        #[rustfmt::skip]
        let code = exec(&["--pin", cpu, "-w", "0", "-r", "1", "--json", &js, "/bin/true"]);
        assert_eq!(code, 0);
        assert_eq!(report(&js).config.pinned_cpu, cpu.parse().ok());
    }
}

#[test]
fn pr3_hw_mux_residency_strict_live_offline_checks_and_extended_counter_conversion() {
    for (s, wire) in [
        (MuxStatus::Unavailable, "\"unavailable\""),
        (MuxStatus::Resident, "\"resident\""),
        (MuxStatus::Scaled, "\"scaled\""),
    ] {
        assert_eq!(serde_json::to_string(&s).unwrap(), wire);
        assert_eq!(serde_json::from_str::<MuxStatus>(wire).unwrap(), s);
    }
    assert!(serde_json::from_str::<MuxStatus>("\"bogus\"").is_err());
    for (e, r, want) in [
        (None, None, MuxStatus::Unavailable),
        (Some(100), None, MuxStatus::Unavailable),
        (Some(100), Some(100), MuxStatus::Resident),
        (Some(100), Some(50), MuxStatus::Scaled),
        (Some(0), Some(0), MuxStatus::Scaled),
    ] {
        assert_eq!(MuxStatus::of(e, r), want);
    }

    // Offline, a row with counters needs their residency.
    let line = |instructions, cycles| IngestLine {
        name: "a".into(),
        wall_ns: Some(10),
        instructions,
        cycles,
        ..Default::default()
    };
    let mut pct = None;
    let mut rec = |l: &IngestLine, strict| record_mux(l, "x.jsonl", 1, strict, &mut pct);
    let bare = line(Some(500), None);
    assert!(
        rec(&bare, true)
            .unwrap_err()
            .contains("missing hw_time_enabled")
    );
    assert!(rec(&bare, false).is_ok());
    assert!(rec(&line(None, None), true).is_ok());
    assert!(rec(&line(None, Some(100)), true).is_err());

    // The times survive even when no counter was ever scheduled.
    let unscheduled = [Some([0, 200, 0]), None, None];
    let h = hw::diff(&unscheduled, &[Some([0, 0, 0]), None, None]).unwrap();
    assert_eq!((h.time_enabled, h.time_running), (Some(200), Some(0)));

    let mut pct = None;
    let mut live = |e, r, strict| check_mux("live sample 'a'", true, e, r, strict, &mut pct);
    assert!(live(Some(1000), Some(1000), true).is_ok());
    assert!(live(None, None, true).is_err());
    assert!(live(Some(1000), Some(600), true).is_err());
    assert!(live(Some(1000), Some(600), false).is_ok());
    assert_eq!(pct, Some(60.0));
    let mut pct = None;
    check_mux("s", true, Some(1000), Some(1000), true, &mut pct).unwrap();
    assert_eq!(pct, Some(100.0));
    assert_eq!(Kind::HwMuxFailed.because("mux").exit_code(), 2);

    let with = |hw_mux_status| Sample {
        hw_mux_status,
        ..Default::default()
    };
    let (r, s, u) = (
        with(MuxStatus::Resident),
        with(MuxStatus::Scaled),
        with(MuxStatus::Unavailable),
    );
    assert_eq!(worst_mux([&r, &r].into_iter()), MuxStatus::Resident);
    assert_eq!(worst_mux([&r, &s].into_iter()), MuxStatus::Scaled);
    assert_eq!(worst_mux([&u].into_iter()), MuxStatus::Unavailable);
}

#[test]
fn pr3_ingest_missing_both_digests_predecessor_logging_and_non_utf8_symlinks() {
    let d = Dir::new();
    // Two missing digests are never a PASS.
    let input = d.file(
        "nodig.jsonl",
        "{\"name\":\"a\",\"wall_ns\":1000}\n{\"name\":\"b\",\"wall_ns\":2000}\n",
    );
    let js = d.at("nodig.json");
    assert_eq!(exec(&["--ingest-jsonl", &input, "--json", &js]), 1);
    let r = report(&js);
    assert!(!r.parity_checked && !r.parity_ok);
    for c in &r.results {
        assert!(c.parity.status == "UNVERIFIED" && !c.parity.checked);
    }
    assert_eq!(exec(&["--ingest-jsonl", &input, "--no-verify"]), 0);

    let input = d.file(
        "nores.jsonl",
        "{\"name\":\"a\",\"wall_ns\":1000,\"instructions\":500}\n",
    );
    #[rustfmt::skip]
    assert_eq!(exec(&["--ingest-jsonl", &input, "--strict-hw-mux", "--no-verify"]), 2);

    // Three commands run in random order and remember who ran before them.
    let (js, t) = (d.at("three.json"), "/usr/bin/true");
    #[rustfmt::skip]
    assert_eq!(exec(&["-w", "0", "-r", "2", "--no-verify", "--json", &js, t, t, t]), 0);
    let r = report(&js);
    assert_eq!(r.config.order, "random");
    assert_eq!(r.config.seed, Some(suite::DEFAULT_SEED));
    assert_eq!(r.host.runner_policy_version, POLICY_VERSION);
    assert_eq!(r.publication_tier, "exploratory");
    assert_eq!(r.tier_reasons.len(), 4);
    let mut by_seq = [(0, None); 6];
    for c in &r.results {
        for s in &c.samples {
            by_seq[s.seq as usize] = (c.index, s.predecessor);
        }
    }
    assert_eq!(by_seq[0].1, None);
    for w in by_seq.windows(2) {
        assert_eq!(w[1].1, Some(w[0].0));
    }

    // Linux allows a symlink whose name is not UTF-8. It must not be mistaken for the next match.
    #[cfg(target_os = "linux")]
    {
        use crate::binary::resolve;
        use std::os::unix::{ffi::OsStrExt, fs::symlink};
        let (d1, d2) = (d.dir("d_bad"), d.dir("d_good"));
        d.mode("d_good/mytool", "#!/bin/sh\nexit 0\n", 0o755);
        let bad = [d1.as_bytes(), b"/bad\xff"].concat();
        let bad = Path::new(std::ffi::OsStr::from_bytes(&bad));
        symlink("/bin/sh", bad).unwrap();
        symlink(bad, d.at("d_bad/mytool")).unwrap();
        let both = format!("{d1}:{d2}");
        let bare = shell_spec("mytool -c true");
        assert_eq!(resolve(&bare, None, None, &both), Ok(None));
        let full = shell_spec(&format!("{d1}/mytool -c true"));
        assert_eq!(resolve(&full, None, None, ""), Ok(None));
        let sh = ["--shell", "/bin/sh", "-w", "0", "-r", "1", "--env"];
        let path = format!("PATH={both}");
        #[rustfmt::skip]
        assert_eq!(exec(&[&sh[..], &[&path, "--forbid-avx512", "mytool -c true"]].concat()), 2);
        let (path, js) = (format!("PATH={d1}"), d.at("adv.json"));
        #[rustfmt::skip]
        assert_eq!(exec(&[&sh[..], &[&path, "--check-isa", "--json", &js, "mytool -c true"]].concat()), 0);
        assert!(report(&js).results[0].binary.is_none());
    }
}

#[test]
fn pr3_r2_ingest_later_missing_digest_and_predecessor_remap_on_name_reorder() {
    use crate::isa::Env;
    use crate::ldd::{reconcile, resolve_deps};
    let row = |n: &str, r: u64, rest: &str| {
        format!("{{\"name\":\"{n}\",\"round\":{r},\"wall_ns\":1000{rest}}}\n")
    };
    let dig = format!(",\"digest\":\"{DIGEST}\"");
    let late = row("A", 0, &dig) + &row("B", 0, &dig) + &row("A", 1, &dig) + &row("B", 1, "");
    let g = groups(&late, &[]);
    assert!(g[0].all_digests && !g[1].all_digests);
    let p = sha_parity(&g);
    assert!(p[0].matches_baseline && !p[1].matches_baseline && !p[1].checked);
    assert!(p[1].reason.contains("digest presence"));

    // An earlier exit code conflict does not hide a later missing digest.
    let text = row("A", 0, &format!(",\"exit_code\":0{dig}"))
        + &row("A", 1, &format!(",\"exit_code\":1{dig}"))
        + &row("A", 2, ",\"exit_code\":0");
    assert!(!groups(&text, &[])[0].all_digests);

    let predecessors =
        |g: &Group| -> Vec<Option<u64>> { g.samples.iter().map(|s| s.predecessor).collect() };
    let text = row("A", 0, ",\"seq\":0")
        + &row("B", 0, ",\"seq\":1,\"predecessor\":0")
        + &row("A", 1, ",\"seq\":2,\"predecessor\":1")
        + &row("B", 1, ",\"seq\":3,\"predecessor\":7");
    let g = groups(&text, &["B", "A"]);
    assert_eq!((g[0].name.as_str(), g[1].name.as_str()), ("B", "A"));
    assert_eq!(predecessors(&g[0]), [Some(1), None]);
    assert_eq!(predecessors(&g[1]), [None, Some(0)]);

    // Naming only C moves it to the front: [A, B, C] becomes [C, A, B].
    let text = row("A", 0, ",\"predecessor\":2")
        + &row("B", 0, ",\"predecessor\":0")
        + &row("C", 0, ",\"predecessor\":1")
        + &row("C", 1, ",\"predecessor\":99")
        + &row("A", 1, "")
        + &row("B", 1, "");
    let g = groups(&text, &["C"]);
    let names: Vec<&str> = g.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["C", "A", "B"]);
    assert_eq!(predecessors(&g[0]), [Some(2), None]);
    assert_eq!(predecessors(&g[1])[0], Some(0));
    assert_eq!(predecessors(&g[2])[0], Some(1));
    assert_eq!(predecessors(&groups(&text, &[])[2])[1], None);

    let d = Dir::new();
    let input = d.file("late.jsonl", &late);
    let js = d.at("late.json");
    assert_eq!(exec(&["--ingest-jsonl", &input, "--json", &js]), 1);
    let r = report(&js);
    assert!(!r.parity_checked && !r.parity_ok);
    #[rustfmt::skip]
    assert_eq!(exec(&["--ingest-jsonl", &input, "--no-verify", "--json", &js]), 0);
    let r = report(&js);
    assert!(!r.parity_checked && r.parity_ok);

    // Relative library paths belong to the child's directory.
    let (work, bin, empty) = (d.dir("work"), d.dir("bin"), d.dir("empty"));
    let rel = real(&d.file("work/librel.so", "fake"));
    let app = d.file("app", "fake");
    let r = reconcile(
        "\t./librel.so (0x1)\n\tlibmiss.so => ./nope.so (0x2)\n",
        Some(&work),
        &words(&["./librel.so", "libabsent.so"]),
    );
    assert_eq!(r.paths, [rel.as_str()]);
    assert_eq!(r.unresolved, ["libmiss.so", "libabsent.so"]);

    // A fake ldd that fails outside `work` and prints what it finds in its environment.
    let script = format!(
        "#!/bin/sh\necho \"\tlibenv.so => $LD_LIBRARY_PATH/libenv.so (0x1)\"\necho \"\t./librel.so (0x2)\"\necho \"\tlibaud.so => $LD_AUDIT (0x3)\"\nif [ \"$(pwd -P)\" != \"$(cd '{work}' && pwd -P)\" ]; then exit 9; fi\n"
    );
    d.mode("bin/ldd", &script, 0o755);
    let child = words(&[
        "LD_LIBRARY_PATH=/opt/custom",
        "LD_PRELOAD=/opt/miss_pre.so",
        "LD_AUDIT=/opt/aud.so",
    ]);
    let env = Env {
        path: &bin,
        cwd: Some(&work),
        child: Some(&child),
    };
    let r = resolve_deps(&app, &words(&["libenv.so", "./librel.so"]), &env).unwrap();
    assert_eq!(r.paths, ["/opt/custom/libenv.so", rel.as_str()]);
    assert_eq!(
        r.unresolved,
        ["libaud.so", "/opt/miss_pre.so", "LD_AUDIT:/opt/aud.so"]
    );

    // Without ldd, a custom library path cannot be guessed at.
    let env = Env {
        path: &empty,
        cwd: None,
        child: Some(&words(&["LD_LIBRARY_PATH=/opt/custom"])),
    };
    assert!(resolve_deps(&app, &words(&["libc.so.6"]), &env).is_err());
    let gone = d.at("no_such_dir");
    let env = Env {
        path: &bin,
        cwd: Some(&gone),
        child: None,
    };
    assert!(resolve_deps(&app, &[], &env).is_err());
}

#[test]
fn pr3_r2_parse_ldd_output_pathname_and_relative_lines_needed_reconcile_and_loader_env() {
    use crate::ldd::{has_loader_env, ldd_env, reconcile, value};
    let text = "\tlinux-vdso.so.1 =>  (0x00007fff)\n\tlinux-gate.so.1 (0x00007ffe)\n\tstatically linked\n\t/opt/libfoo.so (0x00007f01)\n\t/opt/linux-vdso-fake/libevil.so (0x00007f09)\n\t./libbar.so (0x00007f02)\n\t../libup.so (0x00007f03)\n\tlibbaz.so => ./libbaz.so (0x00007f04)\n\tlibweird.so => cannot load (0x0)\n\t/lib64/ld-linux-x86-64.so.2 (0x00007f05)\n\t/lib/ld-musl-x86_64.so.1 (0x00007f06)\n";
    let r = reconcile(text, None, &[]);
    assert_eq!(
        r.paths,
        ["/opt/libfoo.so", "/opt/linux-vdso-fake/libevil.so"]
    );
    let missing = ["libweird.so", "./libbar.so", "../libup.so", "libbaz.so"];
    assert_eq!(r.unresolved, missing);

    // DT_NEEDED adds what ldd left out, and a wrong directory does not count as found.
    #[rustfmt::skip]
    let needed = words(&["/opt/libfoo.so", "/opt/other/libfoo.so", "libghost.so", "libweird.so", "ld-linux-x86-64.so.2", "linux-vdso.so.1"]);
    let r = reconcile(text, None, &needed);
    let more = ["/opt/other/libfoo.so", "libghost.so"];
    assert_eq!(r.unresolved, [&missing[..], &more].concat());

    // Only loader variables come from the child, and ldd never sees LD_AUDIT.
    let ours = words(&["PATH=/usr/bin", "LD_LIBRARY_PATH=/parent", "HOME=/h"]);
    let child = words(&[
        "PATH=/empty",
        "LD_LIBRARY_PATH=/child",
        "LD_PRELOAD=/p.so",
        "LD_AUDIT=/a.so",
    ]);
    assert_eq!(
        ["LD_LIBRARY_PATH", "LD_PRELOAD", "LD_AUDIT"].map(|k| value(&child, k)),
        ["/child", "/p.so", "/a.so"]
    );
    let env = ldd_env(&ours, &child);
    assert_eq!(
        ["PATH", "LD_LIBRARY_PATH", "LD_PRELOAD", "LD_AUDIT"].map(|k| value(&env, k)),
        ["/usr/bin", "/child", "/p.so", ""]
    );
    assert!(!env.iter().any(|e| e.starts_with("LD_AUDIT=")));
    let cleared = words(&["PATH=/x"]);
    let env = ldd_env(&ours, &cleared);
    assert!(!env.iter().any(|e| e.starts_with("LD_LIBRARY_PATH=")));

    let empty = words(&["LD_LIBRARY_PATH="]);
    assert!(value(&empty, "LD_LIBRARY_PATH").is_empty() && !has_loader_env(&empty));
    assert!(has_loader_env(&child) && !has_loader_env(&cleared));
    for extra in [
        "LD_DYNAMIC_WEAK=1",
        "LD_HWCAP_MASK=0x1",
        "LD_ORIGIN_PATH=/opt",
        "GLIBC_TUNABLES=glibc.malloc.mmap_threshold=1",
    ] {
        assert!(has_loader_env(&words(&[extra])), "{extra}");
    }
}

#[test]
fn parse_ldd_lines_records_empty_rhs_non_ignored_deps_as_unresolved() {
    let p = crate::ldd::parse("\tlibfoo.so => (0x00007f)\n\tlinux-vdso.so.1 => (0x00007f)\n");
    assert_eq!(p.unresolved, ["libfoo.so"]);
}
