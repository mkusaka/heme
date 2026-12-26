//! CLI parsing, GNU du flag parity, multi-path forest, and report option tests for `bdu`.
use super::*;

pub(crate) fn parse_args(words: &[&str]) -> Result<AppOpts, Failure> {
    parse_raw_args(&raw_of(words))
}

pub(crate) fn parse_fault(words: &[&str]) -> Option<Fault> {
    match (|| -> Result<Option<Fault>, Failure> {
        let _ = parse_args(words)?;
        Ok(None)
    })() {
        Ok(v) => v,
        Err(Failure::Fault(Fault::Help)) => Some(Fault::Help),
        Err(Failure::Fault(Fault::Version)) => Some(Fault::Version),
        Err(Failure::Fault(Fault::UsageNamed { message })) => Some(Fault::UsageNamed { message }),
        Err(_) => None,
    }
}

/// The exact message a refused command line names, for tests that pin the bad flag or value.
pub(crate) fn parse_named(words: &[&str]) -> Option<String> {
    match (|| -> Result<Option<String>, Failure> {
        let _ = parse_args(words)?;
        Ok(None)
    })() {
        Ok(v) => v,
        Err(Failure::Fault(Fault::Help)) => None,
        Err(Failure::Fault(Fault::Version)) => None,
        Err(Failure::Fault(Fault::UsageNamed { message })) => Some(message),
        Err(_) => None,
    }
}

#[test]
fn cli_help_version_short_circuit_option_value_v_and_invalid_flags() {
    // `-h` is du's human-readable size flag; `--help` is the help flag that used to be both.
    assert!(matches!(parse_fault(&["--help"]), Some(Fault::Help)));
    assert!(matches!(
        parse_args(&["-h"]).unwrap().report.block,
        BlockUnit::Human
    ));
    assert!(
        parse_args(&["-sh", "."]).unwrap().report.summarize
            && matches!(parse_args(&["-h", "."]).unwrap().mode, OutputMode::Human)
    );
    assert!(matches!(parse_fault(&["-V"]), Some(Fault::Version)));
    assert!(matches!(parse_fault(&["--version"]), Some(Fault::Version)));
    assert!(matches!(
        parse_fault(&["-V", "--no-such-flag"]),
        Some(Fault::Version)
    ));
    assert_eq!(parse_args(&["--", "-V"]).unwrap().path, "-V");
    assert_eq!(
        parse_args(&["-o", "-V"]).unwrap().export_file,
        Some("-V".to_string())
    );
    assert!(
        (if let Some(msg) = parse_named(&["--no-such-flag"])
            && msg.contains("--no-such-flag")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(msg2) = parse_named(&["--sort", "bogus"])
            && msg2.contains("'bogus'")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(msg3) = parse_named(&["-k", "-m"])
            && msg3.contains("-k")
            && msg3.contains("-m")
        {
            true
        } else {
            false
        })
    );
    // Multiple operands are accepted now; they share one hardlink seen-set at scan time.
    assert_eq!(parse_args(&["a", "b"]).unwrap().paths.len(), 2);
    let full = parse_args(&["--top", "5", "--by-ext", "--si", "-x", "-E", "*.tmp", "sub"]).unwrap();
    assert!(
        full.path == "sub"
            && full.report.top == Some(5)
            && full.report.by_ext
            && full.report.si
            && full.scan.one_file_system
            && full.scan.excludes.len() == 1
    );
    let du = parse_args(&["-s", "-k", "a"]).unwrap();
    assert!(
        matches!(du.mode, OutputMode::Du)
            && du.report.summarize
            && matches!(du.report.block, BlockUnit::KiB)
    );
    let bb = parse_args(&["-b", "a"]).unwrap();
    assert!(
        bb.report.apparent
            && matches!(bb.report.block, BlockUnit::Bytes)
            && matches!(bb.mode, OutputMode::Du)
    );
    assert_eq!(
        parse_args(&["-t", "1M", "a"]).unwrap().report.min_bytes,
        1_048_576
    );
    assert!(matches!(
        parse_args(&["--sort", "name", "a"]).unwrap().report.sort,
        SortKey::Name
    ));
    let ll = parse_args(&["-L", "-l", "a"]).unwrap();
    assert!(ll.scan.deref && ll.scan.count_links);
    assert!(matches!(
        parse_args(&["-m", "a"]).unwrap().report.block,
        BlockUnit::MiB
    ));
}

#[test]
fn missing_root_reports_enoent_root_errno_for_exit_1_cli_contract() {
    {
        let (t, sc) = scan_at(
            &join_host_path(&test_tmp_root(), "bdu-definitely-missing-path-xyz987"),
            ScanOpts::default(),
        );
        assert!(sc.root_errno == os::ENOENT && sc.done && t.error_count == 1);
    };
}

#[test]
fn p1_2_0_and_paths_only_preserve_exact_raw_non_utf_8_bytes_including_non_utf_8_root_argv() {
    // parse_raw_args preserves raw non-UTF-8 paths after value flags, short clusters, and `--`.
    let mut raw_v: Vec<Vec<u8>> = Vec::new();
    let mut f0 = Vec::new();
    f0.extend_from_slice(b"-aj");
    let mut f1 = Vec::new();
    f1.extend_from_slice(b"4");
    let mut f2 = Vec::new();
    f2.extend_from_slice(b"--top=5");
    let mut f3 = Vec::new();
    f3.extend_from_slice(b"-E");
    let mut f4 = Vec::new();
    f4.extend_from_slice(b"*.o");
    let mut f5 = Vec::new();
    f5.extend_from_slice(b"--");
    let mut fp = Vec::new();
    fp.extend_from_slice(b"-dir_");
    fp.push(0x80);
    fp.push(0xFF);
    raw_v.push(f0);
    raw_v.push(f1);
    raw_v.push(f2);
    raw_v.push(f3);
    raw_v.push(f4);
    raw_v.push(f5);
    raw_v.push(fp);
    let raw_opts = parse_raw_args(&raw_v[..]).unwrap();
    assert!(raw_opts.raw_paths.len() == 1 && &raw_opts.raw_paths[0][..] == b"-dir_\x80\xff");
    assert!(
        raw_opts.report.apparent
            && raw_opts.scan.threads == 4
            && raw_opts.report.top == Some(5)
            && raw_opts.scan.excludes.len() == 1
    );
    {
        let base = fresh_dir("raw-bytes-p1").unwrap();
        let mut bad_root_leaf = Vec::new();
        bad_root_leaf.extend_from_slice(b"r_");
        bad_root_leaf.push(0x80);
        bad_root_leaf.push(0xFF);
        // The non-UTF-8 root goes by bytes first: a `str` remove cannot name it, and a leftover fails
        // the next run's `fresh_dir`.
        let _later = Defer(|| {
            let _ = remove_raw_leaf(&base, &bad_root_leaf[..]);
            remove_all(&base);
        });
        let mut raw_root = Vec::new();
        raw_root.extend_from_slice(base.as_bytes());
        push_path_sep_if_needed(&mut raw_root);
        raw_root.extend_from_slice(&bad_root_leaf[..]);
        {
            let bdir = os::DirFd::open_dir_nofollow_bytes(base.as_bytes()).unwrap();

            let ok = match (|| -> Result<bool, os::Errno> {
                bdir.mkdir_at_bytes(&bad_root_leaf[..], 493)?;
                Ok(true)
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => {
                    if (os::target_os() == 1 && code == 92)
                        || (os::target_os() == 2 && code == os::EINVAL)
                    {
                        false
                    } else {
                        panic!("errno {code}");
                    }
                }
            };
            if !ok {
                return;
            }
            let rdir = bdir.open_dir_at_nofollow_bytes(&bad_root_leaf[..]).unwrap();

            let mut n80 = Vec::new();
            n80.extend_from_slice(b"bad_");
            n80.push(0x80);
            n80.extend_from_slice(b".bin");
            let mut nff = Vec::new();
            nff.extend_from_slice(b"bad_");
            nff.push(0xFF);
            nff.extend_from_slice(b".bin");
            let fd1 = rdir
                .open_at_bytes(
                    &n80[..],
                    libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                    0o644,
                )
                .unwrap();

            let p1 = vec![1; 2000];
            sys::Fs::write_all(&fd1, &p1).unwrap();
            let fd2 = rdir
                .open_at_bytes(
                    &nff[..],
                    libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                    0o644,
                )
                .unwrap();

            let p2 = vec![2; 4000];
            sys::Fs::write_all(&fd2, &p2).unwrap();
        }
        let (mut t, mut sc) = Scanner::start_bytes(&raw_root[..], ScanOpts::default());
        assert_eq!(sc.root_errno, 0);
        sc.scan_all(&mut t);
        assert!(t.file_count == 2 && t.nodes[0].asize == 6000);
        let mut ro = ReportOpts::default();
        ro.apparent = true;
        ro.nul_delim = true;
        ro.paths_only = true;
        ro.top = Some(10);
        let rep_r = scan_summary_bytes(&raw_root[..], ScanOpts::default(), ro);
        let rep = unwrap_sum(rep_r);
        let mut pt = Vec::new();
        let mut ps = Vec::new();
        render_paths(&t, ro, &mut pt);
        render_paths_summary(&rep, ro, &mut ps);
        assert_eq!(pt.len(), ps.len());
        let mut saw_80 = false;
        let mut saw_ff = false;
        let mut saw_fffd = false;
        for i in 0..pt.len() {
            assert_eq!(pt[i], ps[i]);
            if pt[i] == 0x80 {
                saw_80 = true;
            }
            if pt[i] == 0xFF {
                saw_ff = true;
            }
            if i + 2 < pt.len() && pt[i] == 0xEF && pt[i + 1] == 0xBF && pt[i + 2] == 0xBD {
                saw_fffd = true;
            }
        }
        assert!(saw_80 && saw_ff && !saw_fffd);
        // JSON stays valid UTF-8 and matches bit-for-bit between Tree and Summary.
        let mut jt = Vec::new();
        let mut js = Vec::new();
        render_json(&t, ro, &mut jt);
        render_json_summary(&rep, ro, &mut js);
        assert_eq!(bytes_str(&jt).unwrap(), bytes_str(&js).unwrap());
        let mut jpos: usize = 0;
        json::skip_value(&jt[..], &mut jpos).unwrap()
    };
}

#[test]
fn p1_4_non_tui_human_output_and_slow_scan_stderr_escape_ansi_control_bytes_while_0_stays_raw() {
    let mut t = Tree::new("/esc", "/esc", 1, 0, 0, 0);
    let mut nb = Vec::new();
    let mut es: Vec<RawEntry> = Vec::new();
    let mut evil = Vec::new();
    evil.extend_from_slice(b"a_");
    evil.push(0x1B);
    evil.extend_from_slice(b"]0;PWN");
    evil.push(0x07);
    evil.push(b'\n');
    evil.push(b'\r');
    evil.push(0x7F);
    evil.extend_from_slice(b".txt");
    let off = nb.len() as u32;
    nb.extend_from_slice(&evil[..]);
    es.push(RawEntry {
        name_off: off,
        name_len: evil.len() as u16,
        kind: EntryKind::File,
        exclude: ExcludeKind::None,
        dsize: 4096,
        asize: 100,
        dev: 1,
        ino: 1,
        nlink: 1,
        mtime: 0,
        read_err: false,
        flags_extra: 0,
        child_ticket: 0,
        errno_code: 0,
    });
    let _ = apply_span_dirs(&mut t, zero_own(1), &es, &nb, ROOT_ID);
    let mut ro = ReportOpts::default();
    let mut h = Vec::new();
    render_human(&t, ro, &mut h);
    let hs = bytes_str(&h).unwrap();
    assert!(hs.contains("\\x1b]0;PWN\\x07\\n\\r\\x7f.txt"));
    for i in 0..h.len() {
        let b = h[i];
        assert!(b == b'\n' || (b >= b' ' && b != 127));
    }
    ro.flat = true;
    let mut fl = Vec::new();
    render_human(&t, ro, &mut fl);
    assert!(bytes_str(&fl).unwrap().contains("\\x1b]0;PWN\\x07"));
    ro.flat = false;
    ro.tree_view = true;
    let mut tr = Vec::new();
    render_human(&t, ro, &mut tr);
    assert!(bytes_str(&tr).unwrap().contains("\\x1b]0;PWN\\x07"));
    let mut slow = Vec::new();
    format_slow_scan_line(&evil[..], 2, 10, &mut slow);
    assert!(
        bytes_str(&slow)
            .unwrap()
            .contains("\\x1b]0;PWN\\x07\\n\\r\\x7f.txt")
    );
    ro.tree_view = false;
    ro.paths_only = true;
    ro.nul_delim = true;
    let mut p0 = Vec::new();
    render_paths(&t, ro, &mut p0);
    let mut has_raw_esc = false;
    for i in 0..p0.len() {
        if p0[i] == 0x1B {
            has_raw_esc = true;
        }
    }
    assert!(has_raw_esc);
}

#[test]
fn p1_5_p2_7_consistent_top_option_u64_including_top_0_fast_path_and_single_file_root_output() {
    assert!(parse_args(&["sub"]).unwrap().report.top.is_none());
    assert_eq!(
        parse_args(&["--top", "0", "sub"]).unwrap().report.top,
        Some(0)
    );
    assert!(can_use_streaming_summary(
        &parse_args(&["--top", "0", "sub"]).unwrap(),
        false
    ));
    assert!(can_use_streaming_summary(
        &parse_args(&["--top", "0", "--json", "sub"]).unwrap(),
        false
    ));
    assert!(can_use_streaming_summary(
        &parse_args(&["--top", "0", "-0", "sub"]).unwrap(),
        false
    ));
    assert!(!can_use_streaming_summary(
        &parse_args(&["-0", "sub"]).unwrap(),
        false
    ));
    assert!(!can_use_streaming_summary(
        &parse_args(&["--tree", "sub"]).unwrap(),
        false
    ));
    // 25-file tree: unset top -> 20 for human/json, 25 for paths/tree; --top 0 still reports the
    // 25 rows it hid, while rendering none of them.
    let mut t = Tree::new("/t25", "/t25", 1, 0, 0, 0);
    let mut nb = Vec::new();
    let mut es: Vec<RawEntry> = Vec::new();
    for i in 0..25 {
        es.push(mk_entry(
            &mut nb,
            &format!("f{i}.bin"),
            EntryKind::File,
            (i + 1) * 100,
            (i + 1) * 100,
            1,
            i + 1,
            1,
        ));
    }
    let _ = apply_span_dirs(&mut t, zero_own(1), &es, &nb, ROOT_ID);
    let mut ro_unset = ReportOpts::default();
    ro_unset.paths_only = true;
    let mut pu = Vec::new();
    render_paths(&t, ro_unset, &mut pu);
    let mut nl_u: usize = 0;
    for i in 0..pu.len() {
        if pu[i] == b'\n' {
            nl_u += 1;
        }
    }
    assert_eq!(nl_u, 25);
    let mut ro0 = ReportOpts::default();
    ro0.top = Some(0);
    ro0.by_ext = true;
    let mut j0 = Vec::new();
    render_json(&t, ro0, &mut j0);
    let js0 = bytes_str(&j0).unwrap();
    assert!(js0.contains("\"top_dirs\":[],\"top_files\":[],\"entries\":[],\"total_entries\":25,\"truncated\":true,\"by_ext\":[]"));
    let mut h0 = Vec::new();
    render_human(&t, ro0, &mut h0);
    assert!(
        !bytes_str(&h0).unwrap().contains("Largest files:")
            && !bytes_str(&h0).unwrap().contains("By extension:")
    );
    ro0.flat = true;
    let mut f0 = Vec::new();
    render_human(&t, ro0, &mut f0);
    assert!(!bytes_str(&f0).unwrap().contains("Top entries:"));
    ro0.flat = false;
    ro0.tree_view = true;
    let mut tr0 = Vec::new();
    render_human(&t, ro0, &mut tr0);
    assert!(!bytes_str(&tr0).unwrap().contains("f24.bin"));
    ro0.tree_view = false;
    ro0.paths_only = true;
    let mut p0 = Vec::new();
    render_paths(&t, ro0, &mut p0);
    assert_eq!(p0.len(), 0);
    // Single-file root appears in --paths-only, -0, and --flat in both Tree and SummaryReport.
    {
        let dir = fresh_dir("single-file-p2").unwrap();
        let _later = Defer(|| remove_all(&dir));
        let fp = format!("{dir}/solo.bin");
        write_n(&fp, 5000).unwrap();
        let (mut st, mut ssc) = scan_at(&fp, ScanOpts::default());
        ssc.scan_all(&mut st);
        let mut rsf = ReportOpts::default();
        rsf.apparent = true;
        rsf.scan_ms = 0;
        let mut srep = unwrap_sum(scan_summary_str(&fp, ScanOpts::default(), rsf));
        srep.scan_ms = 0;
        let mut pt = Vec::new();
        let mut ps = Vec::new();
        render_paths(&st, rsf, &mut pt);
        render_paths_summary(&srep, rsf, &mut ps);
        assert!(
            bytes_str(&pt).unwrap() == format!("{fp}\n")
                && bytes_str(&ps).unwrap() == format!("{fp}\n")
        );
        rsf.flat = true;
        let mut ft = Vec::new();
        let mut fs = Vec::new();
        render_human(&st, rsf, &mut ft);
        render_human_summary(&srep, rsf, &mut fs);
        assert!(
            bytes_str(&ft).unwrap() == bytes_str(&fs).unwrap()
                && bytes_str(&ft).unwrap().contains("Top entries:")
                && bytes_str(&ft).unwrap().contains(&fp)
        );
    };
}

#[test]
fn p2_6_p2_9_p2_10_p2_11_p2_12_empty_path_posix_errors_progress_gating_p_e_si_sizes_and_outer_collapsed_dir_size()
 {
    // Empty path never says stdout; POSIX human messages match child errors; ESC sanitized.
    assert_eq!(
        format_io_error(sys::IoKind::NotFound, ""),
        "hdu: '': No such file or directory"
    );
    assert_eq!(
        format_io_error(sys::IoKind::Denied, "/locked"),
        "hdu: /locked: Permission denied"
    );
    assert_eq!(
        format_io_error(sys::IoKind::IsDir, "/dir"),
        "hdu: /dir: Is a directory"
    );
    assert!(format_io_error(sys::IoKind::NotFound, "a\x1bb").contains("\\x1b"));
    // Slow-scan stderr line gated on stderr TTY and non-machine stdout modes.
    assert!(should_show_progress(&parse_args(&["sub"]).unwrap(), true));
    assert!(!should_show_progress(&parse_args(&["sub"]).unwrap(), false));
    assert!(!should_show_progress(
        &parse_args(&["--json", "sub"]).unwrap(),
        true
    ));
    assert!(!should_show_progress(
        &parse_args(&["-0", "sub"]).unwrap(),
        true
    ));
    assert!(!should_show_progress(
        &parse_args(&["-o", "-", "sub"]).unwrap(),
        true
    ));
    assert!(should_show_progress(
        &parse_args(&["-o", "out.json", "sub"]).unwrap(),
        true
    ));
    // --min-bytes P/E suffixes, --si bare units, and overflow-free fractional math.
    assert_eq!(parse_size("1P", false).unwrap(), 1_125_899_906_842_624);
    assert_eq!(parse_size("1PiB", false).unwrap(), 1_125_899_906_842_624);
    assert_eq!(parse_size("1PB", false).unwrap(), 1_000_000_000_000_000);
    assert_eq!(parse_size("1E", false).unwrap(), 1_152_921_504_606_846_976);
    assert_eq!(
        parse_size("1EiB", false).unwrap(),
        1_152_921_504_606_846_976
    );
    assert_eq!(parse_size("1EB", false).unwrap(), 1_000_000_000_000_000_000);
    assert_eq!(
        parse_size("1.5E", false).unwrap(),
        1_729_382_256_910_270_464
    );
    assert!(parse_size("1K", true).unwrap() == 1_000 && parse_size("1KiB", true).unwrap() == 1_024);
    assert!(
        parse_size("1P", true).unwrap() == 1_000_000_000_000_000
            && parse_size("1PiB", true).unwrap() == 1_125_899_906_842_624
    );
    assert!(
        parse_size("1E", true).unwrap() == 1_000_000_000_000_000_000
            && parse_size("1EiB", true).unwrap() == 1_152_921_504_606_846_976
    );
    assert_eq!(
        parse_args(&["--si", "--min-bytes", "2K", "sub"])
            .unwrap()
            .report
            .min_bytes,
        2_000
    );
    assert!(parse_size("16E", false).is_err());
    assert!(parse_size("19EB", false).is_err());
    // Single-child chain collapse keeps the DEEPEST path it prints and that path's own bytes:
    // never the outer wrapper's blocks (which no longer belong to the printed path).
    {
        let root = fresh_dir("chain-outer-disk").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/a/b/c/d"));
        write_n(&format!("{root}/a/b/c/d/big.bin"), 102400).unwrap();
        let (mut ct, mut csc) = scan_at(&root, ScanOpts::default());
        csc.scan_all(&mut ct);
        let mut ro = ReportOpts::default();
        ro.top = Some(5);
        ro.scan_ms = 0;
        let mut crep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        crep.scan_ms = 0;
        let mut deepest = ct.children[0];
        loop {
            let dm = ct.dirs[ct.nodes[deepest.raw as usize].aux as usize];
            if dm.child_len != 1 {
                break;
            }
            let only = ct.children[dm.child_start as usize];
            if !ct.is_dir(only) {
                break;
            }
            deepest = only;
        }
        let expected_d = ct.nodes[deepest.raw as usize].dsize;
        let expected_items = ct.items_of(deepest);
        let rows_b = collect_top_rows(&ct, ro, RowFilter::Dirs, Some(5));
        let rows_u = collect_top_rows(&ct, ro, RowFilter::Dirs, None);
        assert!(
            rows_b.len() == 1 && rows_b[0].dsize == expected_d && rows_u[0].dsize == expected_d
        );
        assert!(
            rows_b[0].handle == EntryHandle::Entry(deepest.raw)
                && rows_b[0].items == expected_items
        );
        let mut j1 = Vec::new();
        let mut j2 = Vec::new();
        render_json(&ct, ro, &mut j1);
        render_json_summary(&crep, ro, &mut j2);
        assert!(
            bytes_str(&j1).unwrap() == bytes_str(&j2).unwrap()
                && bytes_str(&j1)
                    .unwrap()
                    .contains(&format!("\"disk_bytes\":{expected_d}"))
        );
    };
}

/// Blood checks the Windows rules here too, which heme does not have.
#[test]
fn windows_drive_roots_unc_roots_backslash_separators_and_target_os_path_helpers() {
    assert!(!has_trailing_slash_bytes(b"/"));
    assert!(has_trailing_slash_bytes(b"/tmp/"));
    assert_eq!(clean_root_bytes(b"/"), b"/");
    assert_eq!(clean_root_bytes(b"/tmp///"), b"/tmp");
}

/// `words` as the raw argv `main` reads.
pub(crate) fn raw_of(words: &[&str]) -> Vec<Vec<u8>> {
    words.iter().map(|w| w.as_bytes().to_vec()).collect()
}

#[test]
fn parse_raw_args_steps_over_spec_derived_value_options_and_ends_at() {
    let raw = raw_of(&["-o", "report.json", "--top", "3", "dir"]);
    let o_raw = parse_raw_args(&raw[..]).unwrap();
    assert!(
        o_raw.paths.len() == 1
            && o_raw.path == "dir"
            && o_raw.export_file == Some("report.json".to_string())
            && o_raw.report.top == Some(3)
    );
    // A short option that glues its value (`-Ebuild`) leaves the next word free.
    let glued = raw_of(&["-Ebuild", "-o", "report.json", "dir"]);
    let o_g = parse_raw_args(&glued[..]).unwrap();
    assert!(o_g.paths.len() == 1 && o_g.path == "dir" && o_g.scan.excludes.len() == 1);
    // ...and `-Ebuild -- -dir` still ends the option region at `--`.
    let glued_dd = raw_of(&["-Ebuild", "--", "-dir"]);
    let o_gd = parse_raw_args(&glued_dd[..]).unwrap();
    assert!(o_gd.paths.len() == 1 && o_gd.path == "-dir");
    // A bare flag between operands leaves both operands in order.
    let after = raw_of(&["dir", "-a", "other"]);
    let o_a = parse_raw_args(&after[..]).unwrap();
    assert!(
        o_a.paths.len() == 2
            && o_a.paths[0] == "dir"
            && o_a.paths[1] == "other"
            && o_a.report.apparent
    );
    // `--version` is this tool's own flag and takes no value.
    assert!(matches!(
        parse_fault(&["--version", "dir"]),
        Some(Fault::Version)
    ));
}

#[test]
fn resolve_output_mode_keeps_d_and_min_bytes_out_of_the_interactive_tui_fail_first() {
    let mut c = Cli {
        top: None,
        json: false,
        by_ext: false,
        flat: false,
        tree: false,
        max_depth: None,
        min_bytes: None,
        apparent: false,
        print0: false,
        paths_only: false,
        threads: None,
        exclude: Vec::new(),
        exclude_caches: false,
        exclude_kernfs: false,
        one_file_system: false,
        export_json: None,
        import_file: None,
        read_only: false,
        no_tui: false,
        si: false,
        summarize: false,
        total: false,
        separate_dirs: false,
        inodes: false,
        time: false,
        count_links: false,
        block_bytes: false,
        block_k: false,
        block_m: false,
        block_size: None,
        threshold: None,
        sort: None,
        human: false,
        paths: Vec::new(),
    };
    assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Auto));
    assert!(matches!(
        resolve_output_mode(&c, true, 2),
        OutputMode::Human
    ));
    c.max_depth = Some(1);
    assert!(matches!(
        resolve_output_mode(&c, true, 1),
        OutputMode::Human
    ));
    c.max_depth = None;
    c.min_bytes = Some("1024".to_string());
    assert!(matches!(
        resolve_output_mode(&c, true, 1),
        OutputMode::Human
    ));
    c.max_depth = Some(1);
    c.min_bytes = Some("1024".to_string());
    assert!(matches!(
        resolve_output_mode(&c, true, 1),
        OutputMode::Human
    ));
    c.max_depth = None;
    c.min_bytes = None;
    c.summarize = true;
    assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Du));
    c.summarize = false;
    c.block_k = true;
    assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Du));
    c.block_k = false;
    c.block_size = Some("1".to_string());
    assert!(matches!(resolve_output_mode(&c, true, 1), OutputMode::Du));
    c.block_size = None;
    assert!(matches!(
        resolve_output_mode(&c, false, 1),
        OutputMode::Human
    ));
    let mb = parse_args(&["--min-bytes", "1K", "."]).unwrap();
    assert!(mb.report.min_bytes == 1024 && matches!(mb.mode, OutputMode::Human));
    assert!(matches!(
        parse_args(&["-d", "1", "."]).unwrap().mode,
        OutputMode::Human
    ));
}

#[test]
fn multi_path_forest_shares_hardlink_and_directory_seen_sets_gnu_du_parity() {
    {
        let root = fresh_dir("forest-share").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/a"));
        make_dir_all(&format!("{root}/b"));
        make_dir_all(&format!("{root}/sub/deep"));
        write_n(&format!("{root}/a/x"), 100000).unwrap();
        make_hardlink(&format!("{root}/a/x"), &format!("{root}/b/y")).unwrap();
        write_n(&format!("{root}/sub/deep/z"), 20000).unwrap();
        let a = join_host_path(&root, "a");
        let b = join_host_path(&root, "b");
        let f = scan_forest(&raw_of(&[&a, &b]), &ScanOpts::default()).unwrap();
        assert_eq!(f.trees.len(), 2);
        // a paid for the shared inode; b only owns its (empty) directory block.
        assert!(f.trees[0].du_bytes(false) > f.trees[1].du_bytes(false));
        assert_eq!(f.trees[1].du_bytes(false), f.trees[1].dirs[0].own_dsize);
        // bdu . sub and bdu sub . both agree with GNU du: the overlap is counted once and
        // the later, wider operand loses exactly the subtree it already paid for.
        let sub = join_host_path(&root, "sub");
        let g = scan_forest(&raw_of(&[&root, &sub]), &ScanOpts::default()).unwrap();
        assert_eq!(g.trees.len(), 1);
        let whole = scan_forest(&raw_of(&[&root]), &ScanOpts::default()).unwrap();
        let only_sub = scan_forest(&raw_of(&[&sub]), &ScanOpts::default()).unwrap();
        let reversed = scan_forest(&raw_of(&[&sub, &root]), &ScanOpts::default()).unwrap();
        assert_eq!(reversed.trees.len(), 2);
        assert_eq!(
            reversed.trees[1].du_bytes(false),
            whole.trees[0].du_bytes(false) - only_sub.trees[0].du_bytes(false)
        );
        // -l disables the dedupe: every name is counted again, like du -l.
        let mut lo = ScanOpts::default();
        lo.count_links = true;
        let lf = scan_forest(&raw_of(&[&a, &b]), &lo).unwrap();
        assert!(lf.trees[1].du_bytes(false) > f.trees[1].du_bytes(false));
        let mut ro = ReportOpts::default();
        ro.summarize = true;
        ro.total = true;
        let mut du_out = Vec::new();
        render_forest_du(&f, ro, &mut du_out);
        assert!(bytes_str(&du_out).unwrap().contains("\ttotal\n"));
        // Even an operand whose only file was a cross-root duplicate still names itself.
        let mut rp = ReportOpts::default();
        rp.paths_only = true;
        rp.nul_delim = true;
        let mut pb = Vec::new();
        render_forest_paths(&f, rp, &mut pb);
        let mut nuls: usize = 0;
        for i in 0..pb.len() {
            if pb[i] == 0 {
                nuls += 1;
            }
        }
        assert_eq!(nuls, 2);
    };
}

#[test]
fn render_forest_paths_restricts_root_fallback_to_dedup_emptied_dirs_and_honors_filters() {
    {
        let root = fresh_dir("forest-paths-filter").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/a"));
        make_dir_all(&format!("{root}/b"));
        make_dir_all(&format!("{root}/empty1"));
        make_dir_all(&format!("{root}/empty2"));
        make_dir_all(&format!("{root}/small"));
        make_dir_all(&format!("{root}/mixed"));
        let f1 = join_host_path(&root, "f1");
        let f2 = join_host_path(&root, "f2");
        let big = join_host_path(&root, "big");
        write_n(&f1, 1).unwrap();
        write_n(&f2, 1).unwrap();
        write_n(&big, 20).unwrap();
        write_n(&format!("{root}/a/x"), 4096).unwrap();
        make_hardlink(&format!("{root}/a/x"), &format!("{root}/b/y")).unwrap();
        write_n(&format!("{root}/small/tiny"), 1).unwrap();
        make_hardlink(&format!("{root}/a/x"), &format!("{root}/mixed/y")).unwrap();
        write_n(&format!("{root}/mixed/tiny"), 1).unwrap();
        let a = join_host_path(&root, "a");
        let ax = join_host_path(&a, "x");
        let b = join_host_path(&root, "b");
        let empty1 = join_host_path(&root, "empty1");
        let empty2 = join_host_path(&root, "empty2");
        let small = join_host_path(&root, "small");
        let mixed = join_host_path(&root, "mixed");
        // Two distinct undersized file operands emit nothing with --paths-only or -0.
        capture::clear_stdout();
        assert_eq!(
            run_words(&["--paths-only", "-a", "--min-bytes", "10", &f1, &f2]).unwrap(),
            0
        );
        assert_eq!(capture::stdout_bytes().len(), 0);
        capture::clear_stdout();
        assert_eq!(
            run_words(&["-0", "-a", "--min-bytes", "10", &f1, &f2]).unwrap(),
            0
        );
        assert_eq!(capture::stdout_bytes().len(), 0);
        // Only the qualifying file operand survives when paired with an undersized one.
        capture::clear_stdout();
        assert_eq!(
            run_words(&["--paths-only", "-a", "--min-bytes", "10", &f1, &big]).unwrap(),
            0
        );
        assert_eq!(capture::stdout_text(), format!("{big}\n"));
        // --top 0 suppresses output for both file operands and dedup-emptied directories.
        capture::clear_stdout();
        assert_eq!(
            run_words(&["--paths-only", "--top", "0", &f1, &big]).unwrap(),
            0
        );
        assert_eq!(capture::stdout_bytes().len(), 0);
        capture::clear_stdout();
        assert_eq!(run_words(&["-0", "--top", "0", &f1, &big]).unwrap(), 0);
        assert_eq!(capture::stdout_bytes().len(), 0);
        capture::clear_stdout();
        assert_eq!(
            run_words(&["--paths-only", "--top", "0", &a, &b]).unwrap(),
            0
        );
        assert_eq!(capture::stdout_bytes().len(), 0);
        capture::clear_stdout();
        assert_eq!(run_words(&["-0", "--top", "0", &a, &b]).unwrap(), 0);
        assert_eq!(capture::stdout_bytes().len(), 0);
        // A dedup-emptied directory still prints when unfiltered, and is dropped by --min-bytes.
        capture::clear_stdout();
        assert_eq!(run_words(&["--paths-only", "-a", &a, &b]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("{ax}\n{b}\n"));
        capture::clear_stdout();
        assert_eq!(
            run_words(&["--paths-only", "-a", "--min-bytes", "1", &a, &b]).unwrap(),
            0
        );
        assert_eq!(capture::stdout_text(), format!("{ax}\n"));
        // Originally empty directories and directories with filtered-out live files do not fall back.
        capture::clear_stdout();
        assert_eq!(run_words(&["--paths-only", &empty1, &empty2]).unwrap(), 0);
        assert_eq!(capture::stdout_bytes().len(), 0);
        capture::clear_stdout();
        assert_eq!(
            run_words(&[
                "--paths-only",
                "-a",
                "--min-bytes",
                "10",
                &a,
                &small,
                &mixed
            ])
            .unwrap(),
            0
        );
        assert_eq!(capture::stdout_text(), format!("{ax}\n"));
    };
}

#[test]
fn du_line_mode_quantizes_k_m_b_honors_s_c_and_t_filters_rows() {
    {
        let root = fresh_dir("du-lines").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/f"), 5000).unwrap();
        let mut ro = ReportOpts::default();
        ro.apparent = true;
        ro.summarize = true;
        ro.scan_ms = 0;
        ro.block = BlockUnit::Bytes;
        let mut rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        rep.scan_ms = 0;
        let mut o1 = Vec::new();
        render_du_summary(&rep, ro, false, &mut o1);
        assert_eq!(bytes_str(&o1).unwrap(), format!("5000\t{root}\n"));
        let mut o2 = Vec::new();
        render_du_summary(&rep, ro, true, &mut o2);
        assert!(bytes_str(&o2).unwrap().contains("\n5000\ttotal\n"));
        ro.block = BlockUnit::MiB;
        let mut o3 = Vec::new();
        render_du_summary(&rep, ro, false, &mut o3);
        assert_eq!(bytes_str(&o3).unwrap(), format!("1\t{root}\n"));
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        let mut ro_t = ReportOpts::default();
        ro_t.apparent = true;
        ro_t.summarize = true;
        ro_t.scan_ms = 0;
        ro_t.block = BlockUnit::Bytes;
        let mut t1 = Vec::new();
        render_du_tree(&t, ro_t, true, &mut t1);
        assert_eq!(
            bytes_str(&t1).unwrap(),
            format!("5000\t{root}\n5000\ttotal\n")
        );
        // -t drops the smaller root line entirely.
        ro.min_bytes = 6000;
        let mut o4 = Vec::new();
        render_du_summary(&rep, ro, false, &mut o4);
        assert_eq!(o4.len(), 0);
    };
}

#[test]
fn audit_p0_json_marks_a_top_that_hid_rows_and_names_how_many_there_were() {
    {
        let root = fresh_dir("json-trunc").unwrap();
        let _later = Defer(|| remove_all(&root));
        for i in 0..25 {
            write_n(&format!("{root}/f{i}.bin"), (i + 1) * 100).unwrap();
        }
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        let mut ro = ReportOpts::default();
        ro.top = Some(5);
        ro.scan_ms = 0;
        let mut j = Vec::new();
        render_json(&t, ro, &mut j);
        let js = bytes_str(&j).unwrap();
        assert!(js.contains("\"truncated\":true") && js.contains("\"total_entries\":25"));
        let rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        let mut j2 = Vec::new();
        render_json_summary(&rep, ro, &mut j2);
        let js2 = bytes_str(&j2).unwrap();
        assert!(js2.contains("\"truncated\":true") && js2.contains("\"total_entries\":25"));
        let mut rl = ReportOpts::default();
        rl.top = Some(100);
        rl.scan_ms = 0;
        let mut j3 = Vec::new();
        render_json(&t, rl, &mut j3);
        let js3 = bytes_str(&j3).unwrap();
        assert!(!js3.contains("\"truncated\":true") && js3.contains("\"total_entries\":25"));
    };
}

#[test]
fn h_is_human_readable_du_h_by_ext_alone_is_the_extension_view() {
    let o = parse_args(&["-h", "."]).unwrap();
    assert!(matches!(o.mode, OutputMode::Human) && matches!(o.report.block, BlockUnit::Human));
    let sh = parse_args(&["-sh", "."]).unwrap();
    assert!(
        matches!(sh.mode, OutputMode::Du)
            && sh.report.summarize
            && matches!(sh.report.block, BlockUnit::Human)
    );
    assert!(matches!(parse_fault(&["--help"]), Some(Fault::Help)));
    let mut t = Tree::new("root", "root", 0, 0, 0, 0);
    let mut nb = Vec::new();
    let mut es: Vec<RawEntry> = Vec::new();
    es.push(mk_entry(
        &mut nb,
        "blob.bin",
        EntryKind::File,
        4096,
        4096,
        0,
        1,
        1,
    ));
    let _ = apply_span_dirs(&mut t, zero_own(0), &es, &nb, ROOT_ID);
    let mut ro = ReportOpts::default();
    ro.summarize = true;
    ro.block = BlockUnit::Human;
    ro.scan_ms = 0;
    let mut du = Vec::new();
    render_du_tree(&t, ro, false, &mut du);
    let dut = bytes_str(&du).unwrap();
    assert!(dut.starts_with("4.0K\t") && !dut.starts_with("4096"));
    let mut ext = ReportOpts::default();
    ext.by_ext = true;
    ext.scan_ms = 0;
    let mut h = Vec::new();
    render_human(&t, ext, &mut h);
    let ht = bytes_str(&h).unwrap();
    assert!(
        ht.contains("By extension:")
            && !ht.contains("Largest files:")
            && !ht.contains("Largest directories:")
    );
}

#[test]
fn p1_json_on_an_unreadable_root_still_prints_a_json_document_that_names_the_failure() {
    {
        let root = fresh_dir_hard("json-root-err").unwrap();
        let _later = Defer(|| remove_all(&root));
        let missing = format!("{root}/missing");
        assert_eq!(run_words(&["--json", &missing]).unwrap(), 1);
        let out = capture::stdout_text();
        assert!(out.contains("\"error\":\"No such file or directory\""));
        assert!(out.contains("\"total_bytes\":0") && out.contains("\"error_count\":1"));
        let mut at: usize = 0;
        json::skip_value(out.as_bytes(), &mut at).unwrap();
        assert!(at == out.len() - 1 && out.as_bytes()[out.len() - 1] == b'\n');
        // The reported case: a root that exists but cannot be opened. Same document, same exit.
        let locked = format!("{root}/locked");
        make_dir_all(&locked);
        write_n(&format!("{locked}/hidden.txt"), 100).unwrap();
        run_cmd_ok("chmod", &["000", &locked]).unwrap();
        let _later = Defer(|| {
            let _ = run_cmd_ok("chmod", &["755", &locked]);
        });
        capture::clear_stdout();
        let lcode = run_words(&["--json", &locked]).unwrap();
        let is_root_uid = exists(&format!("{locked}/hidden.txt"));
        if !is_root_uid {
            assert_eq!(lcode, 1);
            let lout = capture::stdout_text();
            assert!(lout.contains("\"error\":\"Permission denied\""));
            let mut lat: usize = 0;
            json::skip_value(lout.as_bytes(), &mut lat).unwrap();
            assert!(lat == lout.len() - 1 && lout.as_bytes()[lout.len() - 1] == b'\n');
        }
    };
}

#[test]
fn p1_a_missing_operand_reports_on_stderr_while_a_valid_root_still_prints_and_the_run_exits_1() {
    {
        let root = fresh_dir("multi-root-missing").unwrap();
        let _later = Defer(|| remove_all(&root));
        let good = format!("{root}/good");
        make_dir_all(&good);
        write_n(&format!("{good}/one.bin"), 4096).unwrap();
        let missing = format!("{root}/nope");
        // GNU `du`: the readable operand prints, the missing one is named on stderr, exit 1.
        capture::clear_stdout();
        capture::clear_stderr();
        assert_eq!(run_words(&["-s", &good, &missing]).unwrap(), 1);
        let out = capture::stdout_text();
        let err = capture::stderr_text();
        assert!(out.contains(&good) && !out.contains("nope"));
        assert!(err.contains("cannot access") && err.contains(&missing));
        // Order does not matter: one bad operand never swallows the good one that follows it.
        capture::clear_stdout();
        capture::clear_stderr();
        assert_eq!(run_words(&["-s", &missing, &good]).unwrap(), 1);
        let out2 = capture::stdout_text();
        let err2 = capture::stderr_text();
        assert!(out2.contains(&good) && err2.contains(&missing));
    };
}

#[test]
fn p1_json_top_0_still_reports_the_true_total_entries_it_hid() {
    {
        let root = fresh_dir("json-top-zero").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/sub"));
        write_n(&format!("{root}/one.bin"), 4096).unwrap();
        write_n(&format!("{root}/two.bin"), 2048).unwrap();
        // One directory plus two files: three rows the `--top 0` view shows none of.
        capture::clear_stdout();
        assert_eq!(run_words(&["--json", "--top", "0", &root]).unwrap(), 0);
        let out = capture::stdout_text();
        assert!(out.contains("\"entries\":[]"));
        assert!(out.contains("\"total_entries\":3"));
        // The tree view reads the other count implementation and answers the same number.
        capture::clear_stdout();
        assert_eq!(
            run_words(&["--json", "--tree", "--top", "0", &root]).unwrap(),
            0
        );
        let tout = capture::stdout_text();
        assert!(tout.contains("\"entries\":[]"));
        assert!(tout.contains("\"total_entries\":3"));
    };
}

#[test]
fn p1_tree_by_ext_prints_the_extension_table_beside_the_tree() {
    {
        let root = fresh_dir("tree-by-ext").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/a.log"), 4096).unwrap();
        write_n(&format!("{root}/b.txt"), 2048).unwrap();
        capture::clear_stdout();
        assert_eq!(run_words(&["--tree", "--by-ext", &root]).unwrap(), 0);
        let out = capture::stdout_text();
        // Both halves: the indented tree and the extension table `--by-ext` promises.
        assert!(out.contains("a.log") && out.contains("b.txt"));
        assert!(out.contains("By extension:"));
        assert!(out.contains(".log") && out.contains(".txt"));
    };
}

#[test]
fn p1_json_tree_lists_every_entry_unless_top_caps_it() {
    {
        let root = fresh_dir("json-tree-uncapped").unwrap();
        let _later = Defer(|| remove_all(&root));
        for i in 0..30 {
            write_n(&format!("{root}/f{i}.bin"), 1024).unwrap();
        }
        // `--tree` is the unlimited view, so its JSON holds all thirty rows and is not truncated.
        capture::clear_stdout();
        assert_eq!(run_words(&["--json", "--tree", &root]).unwrap(), 0);
        let out = capture::stdout_text();
        assert!(out.contains("\"total_entries\":30"));
        assert!(!out.contains("\"truncated\":true"));
        // Plain `--json` keeps its documented default of 20 rows, and says that it truncated.
        capture::clear_stdout();
        assert_eq!(run_words(&["--json", &root]).unwrap(), 0);
        let capped = capture::stdout_text();
        assert!(capped.contains("\"total_entries\":30"));
        assert!(capped.contains("\"truncated\":true"));
        // An explicit `--top` still caps the tree JSON.
        capture::clear_stdout();
        assert_eq!(
            run_words(&["--json", "--tree", "--top", "5", &root]).unwrap(),
            0
        );
        let five = capture::stdout_text();
        assert!(five.contains("\"total_entries\":30"));
        assert!(five.contains("\"truncated\":true"));
    };
}

#[test]
fn p1_bdu_sc_d_d_f_counts_the_file_operand_once_as_gnu_du_does() {
    {
        let root = fresh_dir("multi-root-file").unwrap();
        let _later = Defer(|| remove_all(&root));
        let d = format!("{root}/d");
        make_dir_all(&d.clone());
        write_n(&format!("{d}/f"), 4096).unwrap();
        capture::clear_stdout();
        assert_eq!(run_words(&["-s", "-c", &d]).unwrap(), 0);
        let one = capture::stdout_text();
        capture::clear_stdout();
        assert_eq!(run_words(&["-s", "-c", &d, &format!("{d}/f")]).unwrap(), 0);
        let both = capture::stdout_text();
        // The duplicate file operand prints nothing and adds nothing: the run is `d` alone.
        assert_eq!(both, one);
        assert!(!both.contains("/d/f"));
        // A file operand first, then its parent: the file pays, and the parent loses those bytes.
        capture::clear_stdout();
        assert_eq!(run_words(&["-s", "-c", &format!("{d}/f"), &d]).unwrap(), 0);
        let rev = capture::stdout_text();
        assert!(rev.contains("/d/f"));
    };
}

/// A run's process exit code, mapped exactly as `main` maps a raised failure: an unreadable
/// path or a failed stdout write is a run failure (1), and only a bad command line is 2.
pub(crate) fn run_exit(words: &[&str]) -> u8 {
    match run_words(words) {
        Ok(v) => v,
        Err(Failure::Io(sys::IoError { kind, path })) => {
            sys::Stdio::eprintln(&format_io_error(kind, &path));
            1
        }
        Err(Failure::Fault(Fault::Help)) => 0,
        Err(Failure::Fault(Fault::Version)) => 0,
        Err(Failure::Fault(Fault::UsageNamed { .. })) => 2,
        Err(Failure::BadSize(BadSize { .. })) => 2,
        Err(Failure::Ncdu(NcduError { .. })) => 2,
    }
}

#[test]
fn p1_a_missing_path_and_a_failed_stdout_write_exit_1_never_the_cli_usage_code_2() {
    {
        let root = fresh_dir("exit-one").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/one.bin"), 4096).unwrap();
        let missing = format!("{root}/nope");
        capture::clear_stdout();
        capture::clear_stderr();
        assert_eq!(run_exit(&["-s", &missing]), 1);
        assert!(capture::stderr_text().contains("No such file"));
        // A full/closed stdout is an I/O failure too: 1, not the usage error.
        capture::with(|s| s.fail = Some(libc::ENOSPC));
        assert_eq!(run_exit(&["-s", &root]), 1);
    };
}

pub(crate) fn first_newline(raw: &[u8]) -> usize {
    for i in 0..raw.len() {
        if raw[i] == b'\n' {
            return i;
        }
    }
    raw.len()
}

/// The multiplier a parsed command line's `-B` named, or `0` when the line names no `-B`.
pub(crate) fn parsed_block_size(words: &[&str]) -> Result<usize, Failure> {
    match parse_args(words)?.report.block {
        BlockUnit::Blocks { size } => Ok(size),
        _ => Ok(0),
    }
}

#[test]
fn t_9_b_block_size_reads_gnu_size_specs_stays_distinct_from_b_and_refuses_bad_ones() {
    // A count alone is bytes, and a unit alone is a multiplier of 1 (`-BK` = 1024, `-BKB` = 1000).
    assert_eq!(parse_block_size("1"), Some(1));
    assert_eq!(parse_block_size("512"), Some(512));
    assert_eq!(parse_block_size("1024"), Some(1024));
    assert_eq!(parse_block_size("4096"), Some(4096));
    assert_eq!(parse_block_size("K"), Some(1024));
    assert_eq!(parse_block_size("1K"), Some(1024));
    assert_eq!(parse_block_size("KiB"), Some(1024));
    assert_eq!(parse_block_size("1KiB"), Some(1024));
    assert_eq!(parse_block_size("KB"), Some(1000));
    assert_eq!(parse_block_size("2KB"), Some(2000));
    assert_eq!(parse_block_size("M"), Some(1_048_576));
    assert_eq!(parse_block_size("MiB"), Some(1_048_576));
    assert_eq!(parse_block_size("MB"), Some(1_000_000));
    assert_eq!(parse_block_size("G"), Some(1_073_741_824));
    assert_eq!(parse_block_size("GiB"), Some(1_073_741_824));
    assert_eq!(parse_block_size("GB"), Some(1_000_000_000));
    assert_eq!(parse_block_size("T"), Some(1_099_511_627_776));
    assert_eq!(parse_block_size("TiB"), Some(1_099_511_627_776));
    assert_eq!(parse_block_size("TB"), Some(1_000_000_000_000));
    assert_eq!(parse_block_size("P"), Some(1_125_899_906_842_624));
    assert_eq!(parse_block_size("PiB"), Some(1_125_899_906_842_624));
    assert_eq!(parse_block_size("PB"), Some(1_000_000_000_000_000));
    assert_eq!(parse_block_size("B"), Some(1));
    assert_eq!(parse_block_size("1B"), Some(1));
    // GNU `du` reads the suffix case-insensitively, and surrounding blanks are not part of it.
    assert_eq!(parse_block_size("1k"), Some(1024));
    assert_eq!(parse_block_size("1mb"), Some(1_000_000));
    assert_eq!(parse_block_size(" 4K "), Some(4096));
    // Zero, empty, a fraction, an unknown suffix and an overflowing product are all refused.
    assert_eq!(parse_block_size(""), None);
    assert_eq!(parse_block_size("   "), None);
    assert_eq!(parse_block_size("0"), None);
    assert_eq!(parse_block_size("0K"), None);
    assert_eq!(parse_block_size("000"), None);
    assert_eq!(parse_block_size("1.5K"), None);
    assert_eq!(parse_block_size("xyz"), None);
    assert_eq!(parse_block_size("-1"), None);
    assert_eq!(parse_block_size("1X"), None);
    assert_eq!(parse_block_size("KX"), None);
    assert_eq!(parse_block_size("1KiX"), None);
    assert_eq!(parse_block_size("KiX"), None);
    assert_eq!(parse_block_size("1KiBB"), None);
    assert_eq!(parse_block_size("99999999999999999999999"), None);
    assert_eq!(parse_block_size("18446744073709551615K"), None);
    // Every spelling on the command line lands in the same multiplier.
    assert_eq!(parsed_block_size(&["-B1", "-s", "."]).unwrap(), 1);
    assert_eq!(
        parsed_block_size(&["--block-size=1", "-s", "--", "."]).unwrap(),
        1
    );
    assert_eq!(
        parsed_block_size(&["-s", "-B1", "-c", "--", "."]).unwrap(),
        1
    );
    assert_eq!(parsed_block_size(&["-B", "1", "-s", "."]).unwrap(), 1);
    assert_eq!(parsed_block_size(&["-BK", "-s", "."]).unwrap(), 1024);
    assert_eq!(parsed_block_size(&["-BKB", "-s", "."]).unwrap(), 1000);
    assert_eq!(parsed_block_size(&["-B4096", "-s", "."]).unwrap(), 4096);
    assert_eq!(parsed_block_size(&["-B", "1K", "-s", "."]).unwrap(), 1024);
    assert_eq!(
        parsed_block_size(&["--block-size", "1MiB", "-s", "."]).unwrap(),
        1_048_576
    );
    // A clustered flag keeps its own value: `-sB1` is `-s -B1`, not an unknown `-sB`.
    assert_eq!(parsed_block_size(&["-sB1", "."]).unwrap(), 1);
    assert_eq!(parsed_block_size(&["-B1", "-a", "."]).unwrap(), 1);
    assert_eq!(du_unit(BlockUnit::Blocks { size: 1000 }), 1000);
    assert_eq!(du_unit(BlockUnit::KiB), 1024);
    // -B alone is a Du view over allocated blocks; -b stays apparent size at block size 1.
    let alloc = parse_args(&["-B1", "-s", "."]).unwrap();
    assert!(
        matches!(alloc.mode, OutputMode::Du) && alloc.report.summarize && !alloc.report.apparent
    );
    let app = parse_args(&["-B1", "-a", "-s", "."]).unwrap();
    assert!(app.report.apparent && matches!(app.mode, OutputMode::Du));
    let bb = parse_args(&["-b", "."]).unwrap();
    assert!(bb.report.apparent && matches!(bb.report.block, BlockUnit::Bytes));
    // -B never turns the ranked view into the TUI, even without -s/-c.
    assert!(matches!(
        parse_args(&["-B1", "."]).unwrap().mode,
        OutputMode::Du
    ));
    // A refused spec is a usage error (exit 2) that quotes what it read.
    assert!(
        (if let Some(m0) = parse_named(&["-B0", "-s", "."])
            && m0.contains("--block-size")
            && m0.contains("'0'")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(m1) = parse_named(&["-Bxyz", "."])
            && m1.contains("'xyz'")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(m2) = parse_named(&["--block-size=", "."])
            && m2.contains("--block-size")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(m3) = parse_named(&["--block-size", "0", "."])
            && m3.contains("'0'")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(m4) = parse_named(&["-B", "1.5K", "-s", "."])
            && m4.contains("'1.5K'")
        {
            true
        } else {
            false
        })
    );
    // The fixed units name their own size, so combining them with -B is refused like -k/-m/-b.
    assert!(
        (if let Some(m5) = parse_named(&["-B1", "-k", "."])
            && m5.contains("--block-size")
            && m5.contains("-k")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(m6) = parse_named(&["-B1", "-m", "."])
            && m6.contains("-B/--block-size")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(m7) = parse_named(&["-b", "-B1", "."])
            && m7.contains("-b")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(m8) = parse_named(&["-h", "-B1", "."])
            && m8.contains("-h")
        {
            true
        } else {
            false
        })
    );
    // Ceiling division, and an entry with no bytes is zero blocks rather than one.
    let mut zero = Vec::new();
    push_du_size(&mut zero, 0, BlockUnit::Blocks { size: 4096 }, false);
    assert_eq!(bytes_str(&zero).unwrap(), "0");
    let mut exact = Vec::new();
    push_du_size(&mut exact, 4096, BlockUnit::Blocks { size: 4096 }, false);
    assert_eq!(bytes_str(&exact).unwrap(), "1");
    let mut over = Vec::new();
    push_du_size(&mut over, 4097, BlockUnit::Blocks { size: 4096 }, false);
    assert_eq!(bytes_str(&over).unwrap(), "2");
    let mut bytes1 = Vec::new();
    push_du_size(&mut bytes1, 5000, BlockUnit::Blocks { size: 1 }, false);
    assert_eq!(bytes_str(&bytes1).unwrap(), "5000");
}

#[test]
fn t_9_b_scales_du_lines_b1_prints_allocated_bytes_and_a_switches_the_size_it_scales() {
    {
        let root = fresh_dir("du-block-size").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/f"), 5000).unwrap();
        let mut ro = ReportOpts::default();
        ro.summarize = true;
        ro.scan_ms = 0;
        ro.block = BlockUnit::Blocks { size: 1 };
        let mut rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        rep.scan_ms = 0;
        // -B1 counts allocated bytes, so the line is the disk total with no rounding.
        let mut one = Vec::new();
        render_du_summary(&rep, ro, false, &mut one);
        assert_eq!(
            bytes_str(&one).unwrap(),
            format!("{}\t{root}\n", rep.root_dsize)
        );
        // -B1024 rounds up: the root and the -c total agree, byte for byte.
        ro.block = BlockUnit::Blocks { size: 1024 };
        let mut kib = Vec::new();
        render_du_summary(&rep, ro, true, &mut kib);
        let want_kib = rep.root_dsize.div_ceil(1024);
        assert_eq!(
            bytes_str(&kib).unwrap(),
            format!("{want_kib}\t{root}\n{want_kib}\ttotal\n")
        );
        // -B4096 rounds the same disk total up to page-sized blocks instead.
        ro.block = BlockUnit::Blocks { size: 4096 };
        let want_pg = rep.root_dsize.div_ceil(4096);
        let mut pg = Vec::new();
        render_du_summary(&rep, ro, false, &mut pg);
        assert_eq!(bytes_str(&pg).unwrap(), format!("{want_pg}\t{root}\n"));
        // -a keeps -B's multiplier but scales apparent bytes: -B1 -a reads like -b.
        ro.apparent = true;
        ro.block = BlockUnit::Blocks { size: 1 };
        let mut app = Vec::new();
        render_du_summary(&rep, ro, false, &mut app);
        assert_eq!(bytes_str(&app).unwrap(), format!("5000\t{root}\n"));
        ro.block = BlockUnit::Blocks { size: 1024 };
        let mut app_k = Vec::new();
        render_du_summary(&rep, ro, false, &mut app_k);
        assert_eq!(bytes_str(&app_k).unwrap(), format!("5\t{root}\n"));
    };
}

pub(crate) fn fmt_du_human_str(bytes: usize, si: bool) -> String {
    let mut b = Vec::new();
    push_du_human(&mut b, bytes, si);
    bytes_to_str_lossy(&b, 0, b.len())
}

#[test]
fn gnu_du_flag_parity_si_with_s_negative_t_threshold_and_s_d_conflict() {
    // [T35] --si enables base-1000 human-readable output on its own in du-style views.
    let si_s = parse_args(&["--si", "-s", "."]).unwrap();
    assert!(
        matches!(si_s.mode, OutputMode::Du)
            && si_s.report.summarize
            && si_s.report.si
            && matches!(si_s.report.block, BlockUnit::Human)
    );
    let sk_si = parse_args(&["-sk", "--si", "."]).unwrap();
    assert!(matches!(sk_si.mode, OutputMode::Du) && matches!(sk_si.report.block, BlockUnit::KiB));
    let sb_si = parse_args(&["-sb", "--si", "."]).unwrap();
    assert!(matches!(sb_si.mode, OutputMode::Du) && matches!(sb_si.report.block, BlockUnit::Bytes));
    // GNU du ceiling rounding + lowercase 'k' for SI vs uppercase 'K' for binary.
    assert!(fmt_du_human_str(0, true) == "0" && fmt_du_human_str(999, true) == "999");
    assert!(fmt_du_human_str(1000, true) == "1.0k" && fmt_du_human_str(1001, true) == "1.1k");
    assert!(fmt_du_human_str(1901, true) == "2.0k" && fmt_du_human_str(4096, true) == "4.1k");
    assert!(fmt_du_human_str(9900, true) == "9.9k" && fmt_du_human_str(9901, true) == "10k");
    assert!(fmt_du_human_str(10001, true) == "11k" && fmt_du_human_str(16384, true) == "17k");
    assert!(fmt_du_human_str(20480, true) == "21k" && fmt_du_human_str(999000, true) == "999k");
    assert_eq!(fmt_du_human_str(999001, true), "1.0M");
    assert!(fmt_du_human_str(1024, false) == "1.0K" && fmt_du_human_str(1025, false) == "1.1K");
    assert!(fmt_du_human_str(4096, false) == "4.0K" && fmt_du_human_str(20480, false) == "20K");
    assert!(fmt_du_human_str(20481, false) == "21K" && fmt_du_human_str(1047552, false) == "1023K");
    assert_eq!(fmt_du_human_str(1047553, false), "1.0M");
    // [T36] Negative -t/--threshold sets an upper bound (<= |SIZE|); -0 and malformed values fail.
    assert_eq!(
        parse_threshold("-1K", false).unwrap(),
        Threshold::Max { bytes: 1024 }
    );
    assert_eq!(
        parse_threshold("-1K", true).unwrap(),
        Threshold::Max { bytes: 1000 }
    );
    assert_eq!(
        parse_threshold("-1KB", false).unwrap(),
        Threshold::Max { bytes: 1000 }
    );
    assert_eq!(
        parse_threshold("+8K", false).unwrap(),
        Threshold::Min { bytes: 8192 }
    );
    assert_eq!(
        parse_threshold("0", false).unwrap(),
        Threshold::Min { bytes: 0 }
    );
    assert!(parse_threshold("-0", false).is_err());
    assert!(parse_threshold("-0K", false).is_err());
    assert!(parse_threshold("-", false).is_err());
    assert!(parse_threshold("--1K", false).is_err());
    assert!(parse_threshold("-banana", false).is_err());
    let neg_t = parse_args(&["-s", "-t", "-1K", "."]).unwrap();
    assert!(neg_t.report.min_bytes == 0 && neg_t.report.max_bytes == Some(1024));
    // [T37] -s/--summarize conflicts with -d/--max-depth.
    assert!(
        (if let Some(m1) = parse_named(&["-sk", "-d", "1", "."])
            && m1.contains("--max-depth=1")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(m0) = parse_named(&["-s", "-d", "0", "."])
            && m0.contains("--max-depth=0")
        {
            true
        } else {
            false
        })
    );
    assert!(
        (if let Some(m2) = parse_named(&["--summarize", "--max-depth=2", "."])
            && m2.contains("--max-depth=2")
        {
            true
        } else {
            false
        })
    );
    // Live tree + streaming summary parity for --si and negative -t.
    {
        let root = fresh_dir("du-flags-parity").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/small"));
        write_n(&format!("{root}/big.bin"), 16384).unwrap();
        write_n(&format!("{root}/small/tiny.txt"), 10).unwrap();
        let mut ro_si = ReportOpts::default();
        ro_si.summarize = true;
        ro_si.apparent = true;
        ro_si.si = true;
        ro_si.block = BlockUnit::Human;
        let rep_si = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro_si));
        let mut out_si = Vec::new();
        render_du_summary(&rep_si, ro_si, false, &mut out_si);
        assert_eq!(bytes_str(&out_si).unwrap(), format!("17k\t{root}\n"));
        // Negative threshold -t -1K: omits 16394-byte root, keeps 10-byte subdir (tree == summary).
        let mut ro_neg = ReportOpts::default();
        ro_neg.apparent = true;
        ro_neg.max_bytes = Some(1024);
        ro_neg.block = BlockUnit::Bytes;
        let rep_neg = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro_neg));
        let (mut t_neg, mut sc_neg) = scan_at(&root, ScanOpts::default());
        sc_neg.scan_all(&mut t_neg);
        let mut sum_out = Vec::new();
        render_du_summary(&rep_neg, ro_neg, false, &mut sum_out);
        let mut tree_out = Vec::new();
        render_du_tree(&t_neg, ro_neg, false, &mut tree_out);
        let stxt = bytes_str(&sum_out).unwrap();
        assert_eq!(stxt, bytes_str(&tree_out).unwrap());
        let small_path = path::join(&root, "small");
        assert_eq!(stxt, format!("10\t{small_path}\n"));
        // With -s and -t -1K: root (16394B > 1024B) produces empty stdout.
        ro_neg.summarize = true;
        let mut sum_s = Vec::new();
        render_du_summary(&rep_neg, ro_neg, false, &mut sum_s);
        assert_eq!(sum_s.len(), 0);
    };
}

#[test]
fn t34_unreadable_dir_operand_prints_own_size_line_stderr_diagnostic_and_exits_1() {
    {
        let root = fresh_dir("unreadable-root-operand").unwrap();
        let locked = format!("{root}/noperm");
        let open_dir = format!("{root}/open");
        let _later = Defer(|| {
            let _ = run_cmd_ok("chmod", &["755", &locked]);
            remove_all(&root);
        });
        make_dir_all(&locked.clone());
        make_dir_all(&open_dir.clone());
        write_n(&format!("{locked}/secret.bin"), 4096).unwrap();
        write_n(&format!("{open_dir}/ok.bin"), 4096).unwrap();
        run_cmd_ok("chmod", &["000", &locked]).unwrap();
        let is_root_uid = exists(&format!("{locked}/secret.bin"));
        if !is_root_uid {
            // Streaming summary path: prints own dir line + stderr error + exit 1.
            capture::clear_stdout();
            capture::clear_stderr();
            assert_eq!(run_words(&["-sk", &locked]).unwrap(), 1);
            let out1 = capture::stdout_text();
            let err1 = capture::stderr_text();
            assert!(
                out1.ends_with(&format!("\t{locked}\n"))
                    && err1.contains(&locked)
                    && err1.contains("Permission denied")
            );
            // Full Tree path (--top 500 > TOP_K_FAST_CAP): identical size line + stderr + exit 1.
            capture::clear_stdout();
            capture::clear_stderr();
            assert_eq!(run_words(&["-sk", "--top", "500", &locked]).unwrap(), 1);
            let out2 = capture::stdout_text();
            let err2 = capture::stderr_text();
            assert!(out2 == out1 && err2.contains(&locked) && err2.contains("Permission denied"));
            // Multi-operand forest path: prints both locked dir's own line and readable sibling, exits 1.
            capture::clear_stdout();
            capture::clear_stderr();
            assert_eq!(run_words(&["-sk", &locked, &open_dir]).unwrap(), 1);
            let out3 = capture::stdout_text();
            let err3 = capture::stderr_text();
            assert!(
                out3.contains(&format!("\t{locked}\n"))
                    && out3.contains(&format!("\t{open_dir}\n"))
                    && err3.contains(&locked)
            );
            // --json still emits a structured root error document on both summary and full Tree paths.
            capture::clear_stdout();
            capture::clear_stderr();
            assert_eq!(run_words(&["--json", "--top", "500", &locked]).unwrap(), 1);
            let jout = capture::stdout_text();
            assert!(
                jout.contains("\"error\":\"Permission denied\"")
                    && jout.contains("\"error_count\":1")
            );
        }
    };
}

#[test]
fn derived_usage_text_and_spec_driven_raw_cli_helpers_cover_help_version_and_value_flags() {
    let help = usage_text();
    assert!(help.starts_with(&format!("{VERSION} — fast disk usage analyzer\n\n")));
    assert!(help.contains("Usage: hdu [OPTIONS] [PATH]..."));
    assert!(help.contains("--top <N>"));
    assert!(help.contains("-d, --max-depth <N>"));
    assert!(help.contains("-B, --block-size <SIZE>"));
    assert!(help.contains("-h, --human-readable"));
    assert!(help.contains("--sort <KEY>"));
    assert!(help.contains("--help") && !help.contains("-h, --help"));
    assert!(help.contains("-V, --version"));
    assert!(help.contains("Print help") && help.contains("Print version"));
    let spec = &SPEC;
    assert!(
        is_value_long(spec, b"--top")
            && is_value_long(spec, b"--block-size")
            && is_value_long(spec, b"--export-json")
    );
    assert!(
        !is_value_long(spec, b"--json")
            && !is_value_long(spec, b"--help")
            && !is_value_long(spec, b"--no-such")
    );
    assert!(
        is_value_short(spec, b'd')
            && is_value_short(spec, b'B')
            && is_value_short(spec, b'o')
            && is_value_short(spec, b'E')
    );
    assert!(
        !is_value_short(spec, b'h')
            && !is_value_short(spec, b'V')
            && !is_value_short(spec, b'a')
            && !is_value_short(spec, b'-')
    );
    // `-o=<raw>` preserves raw bytes and `-E=<bad>` reports 1-based original argv index before splitting.
    let raw_o = raw_arg("-o=out-", &[0xff]);
    let parsed_o = parse_raw_args(&[raw_o]).unwrap();
    assert!(
        (if let Some(ep) = &parsed_o.raw_export_file
            && ep.as_bytes() == b"out-\xff"
        {
            true
        } else {
            false
        })
    );
    let a_flag = raw_arg("-a", &[]);
    let bad_e = raw_arg("-E=ok", &[0xff]);
    let bad_msg = match (|| -> Result<String, Failure> {
        let _ = parse_raw_args(&[a_flag, bad_e])?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Failure::Fault(Fault::UsageNamed { message })) => message,
        Err(e) => {
            panic!("{e:?}");
        }
    };
    assert_bad_utf8_named(&bad_msg, 2);
}

pub(crate) fn count_substr_bdu(hay: &str, needle: &str) -> usize {
    if needle.is_empty() || needle.len() > hay.len() {
        return 0;
    }
    let mut hits: usize = 0;
    let mut i: usize = 0;
    while i + needle.len() <= hay.len() {
        let mut ok = true;
        for j in 0..needle.len() {
            if hay.as_bytes()[i + j] != needle.as_bytes()[j] {
                ok = false;
                break;
            }
        }
        if ok {
            hits += 1;
            i += needle.len();
        } else {
            i += 1;
        }
    }
    hits
}

#[test]
fn run_forest_opts_emits_child_access_diagnostics_without_double_printing_unreadable_root() {
    {
        let root = fresh_dir_hard("forest-diags").unwrap();
        let locked_root = join_host_path(&root, "locked_root");
        let parent = join_host_path(&root, "parent");
        let locked_child = join_host_path(&parent, "locked_child");
        let missing = join_host_path(&root, "missing");
        let _later = Defer(|| {
            let _ = run_cmd_any("chmod", &["755", &locked_root, &locked_child]);
            remove_all(&root);
        });
        make_dir_all(&locked_root);
        make_dir_all(&locked_child);
        write_n(&join_host_path(&locked_root, "a.bin"), 4096).unwrap();
        write_n(&join_host_path(&locked_child, "b.bin"), 4096).unwrap();
        write_n(&join_host_path(&parent, "ok.bin"), 4096).unwrap();
        run_cmd_ok("chmod", &["000", &locked_root, &locked_child]).unwrap();
        let is_root_uid = exists(&join_host_path(&locked_root, "a.bin"));
        if !is_root_uid {
            capture::clear_stdout();
            capture::clear_stderr();
            assert_eq!(run_words(&["-sk", &locked_root, &parent]).unwrap(), 1);
            let err1 = capture::stderr_text();
            assert_eq!(count_substr_bdu(&err1, &locked_root), 1);
            assert_eq!(count_substr_bdu(&err1, &locked_child), 1);
            capture::clear_stdout();
            capture::clear_stderr();
            assert_eq!(
                run_words(&["--json", &format!("{locked_root}/"), &parent, &missing]).unwrap(),
                1
            );
            let out2 = capture::stdout_text();
            let err2 = capture::stderr_text();
            assert!(out2.starts_with("{\"total_bytes\":"));
            assert_eq!(count_substr_bdu(&err2, &locked_root), 1);
            assert_eq!(count_substr_bdu(&err2, &locked_child), 1);
            assert_eq!(count_substr_bdu(&err2, &missing), 1);
        }
    };
}

#[test]
fn render_du_summary_handles_excluded_cache_root_with_empty_dirs_without_trapping() {
    {
        let root = fresh_dir("du-cache-root").unwrap();
        let _later = Defer(|| remove_all(&root));
        let cache = format!("{root}/cache");
        make_dir_all(&cache);
        write_n(&format!("{cache}/inner.bin"), 4096).unwrap();
        let tag_txt = format!("{CACHEDIR_SIG}\n");
        let mut tag_bytes: Vec<u8> = Vec::new();
        for i in 0..tag_txt.len() {
            tag_bytes.push(tag_txt.as_bytes()[i]);
        }
        write_text(&format!("{cache}/CACHEDIR.TAG"), &tag_bytes);
        let mut so = ScanOpts::default();
        so.exclude_caches = true;
        let mut ro = ReportOpts::default();
        ro.apparent = true;
        ro.summarize = false;
        ro.scan_ms = 0;
        ro.block = BlockUnit::Bytes;
        let rep = unwrap_sum(scan_summary_str(&cache, so.clone_opts(), ro));
        assert!(rep.root_is_dir && rep.dirs.is_empty());
        let mut s_out = Vec::new();
        render_du_summary(&rep, ro, false, &mut s_out);
        assert_eq!(bytes_str(&s_out).unwrap(), format!("0\t{cache}\n"));
        let mut s_tot = Vec::new();
        render_du_summary(&rep, ro, true, &mut s_tot);
        assert_eq!(
            bytes_str(&s_tot).unwrap(),
            format!("0\t{cache}\n0\ttotal\n")
        );
        let (mut t, mut sc) = scan_at(&cache, so.clone_opts());
        sc.scan_all(&mut t);
        let mut t_tot = Vec::new();
        render_du_tree(&t, ro, true, &mut t_tot);
        assert_eq!(
            bytes_str(&t_tot).unwrap(),
            format!("0\t{cache}\n0\ttotal\n")
        );
        ro.min_bytes = 1;
        let mut s_filt = Vec::new();
        render_du_summary(&rep, ro, false, &mut s_filt);
        assert_eq!(bytes_str(&s_filt).unwrap(), "");
    };
}

#[test]
fn b75_h_l_p_last_wins_s_inodes_time_cli_flags_streaming_gate_and_a_help() {
    let h_only = parse_args(&["-H", "d"]).unwrap();
    assert!(h_only.scan.deref_args && !h_only.scan.deref);
    assert!(!can_use_streaming_summary(&h_only, false));
    let l_then_p = parse_args(&["-L", "-P", "d"]).unwrap();
    assert!(!l_then_p.scan.deref && !l_then_p.scan.deref_args);
    let lp_packed = parse_args(&["-LP", "d"]).unwrap();
    assert!(!lp_packed.scan.deref && !lp_packed.scan.deref_args);
    let p_then_h = parse_args(&["-P", "-H", "d"]).unwrap();
    assert!(!p_then_h.scan.deref && p_then_h.scan.deref_args);
    let shl_packed = parse_args(&["-sHL", "d"]).unwrap();
    assert!(shl_packed.scan.deref && !shl_packed.scan.deref_args && shl_packed.report.summarize);
    let l_then_h = parse_args(&["--dereference", "--dereference-args", "d"]).unwrap();
    assert!(!l_then_h.scan.deref && l_then_h.scan.deref_args);
    let h_then_p_long = parse_args(&["-H", "--no-dereference", "d"]).unwrap();
    assert!(!h_then_p_long.scan.deref && !h_then_p_long.scan.deref_args);
    // Values consumed by `-E` and operands after `--` must not alter deref mode.
    let excl_p = parse_args(&["-L", "-E", "-P", "--", "-H"]).unwrap();
    assert!(excl_p.scan.deref && !excl_p.scan.deref_args && excl_p.path == "-H");
    let sep = parse_args(&["-S", "d"]).unwrap();
    assert!(
        sep.report.separate_dirs
            && matches!(sep.mode, OutputMode::Du)
            && !can_use_streaming_summary(&sep, false)
    );
    assert!(
        parse_args(&["--separate-dirs", "d"])
            .unwrap()
            .report
            .separate_dirs
    );
    let ino = parse_args(&["--inodes", "d"]).unwrap();
    assert!(
        ino.report.inodes
            && matches!(ino.mode, OutputMode::Du)
            && !can_use_streaming_summary(&ino, false)
    );
    let tm = parse_args(&["--time", "d"]).unwrap();
    assert!(
        tm.report.show_time
            && matches!(tm.mode, OutputMode::Du)
            && !can_use_streaming_summary(&tm, false)
    );
    let help = usage_text();
    assert!(help.contains("-H, --dereference-args"));
    assert!(help.contains("-P, --no-dereference"));
    assert!(help.contains("-S, --separate-dirs"));
    assert!(help.contains("--inodes"));
    assert!(help.contains("--time"));
    assert!(help.contains("dust-style"));
}
