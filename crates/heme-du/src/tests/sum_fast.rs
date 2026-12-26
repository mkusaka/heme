//! Regression tests for the Linux `bdu -s` fast summarize scanner.
use super::*;

pub(crate) fn raw_word(s: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(s.len());
    b.extend_from_slice(s.as_bytes());
    b
}

pub(crate) fn sf_scratch() -> FastScratch {
    FastScratch {
        buf: Vec::new(),
        stx: os::zero_statx(),
        st: sys::zero_stat(),
        path_buf: Vec::with_capacity(256),
        sub_names: Vec::new(),
        subs: Vec::new(),
        anc: Vec::new(),
        hl_seen: FastInoSet::new(),
        hl_hits: Vec::new(),
        deferred_jobs: Vec::new(),
        diags: Vec::new(),
        total: 0,
        errors: 0,
        overflow: false,
        fast_excl: Vec::new(),
        sum_mode: 0,
        cur_tk: 0,
        cur_ptk: 0,
        cur_depth: 0,
        cur_ord: 0,
        cur_leaf_ord: 0,
        cur_leaf_len: 0,
        root_rel_off: 0,
        next_tk: 1,
        cur_own_d: 0,
        sink: new_summary_sink(ReportOpts::default(), false, false),
    }
}

pub(crate) fn sf_lstat(p: &str) -> sys::CStat {
    let b = raw_word(p);
    match lstat_via_parent_bytes(&b[..]) {
        Ok(s) => s,
        Err(_) => {
            unreachable!()
        }
    }
}

pub(crate) fn sf_cmd(prog: &str, args: &[&str]) -> Result<(), sys::IoError> {
    run_cmd_ok(prog, args)
}

#[test]
fn du_summary_options_preserve_short_bundles_block_units_and_raw_roots() {
    let separate = parse_args(&["-s", "-B", "1", "-j", "8", "dir"]).unwrap();
    assert!(matches!(separate.mode, OutputMode::Du) && separate.report.summarize);
    assert!(separate.scan.threads == 8 && separate.path == "dir");
    assert!(!separate.report.apparent && separate.report.block == BlockUnit::Blocks { size: 1 });
    let bundled = parse_args(&["-sbclx"]).unwrap();
    assert!(
        matches!(bundled.mode, OutputMode::Du) && bundled.report.summarize && bundled.report.total
    );
    assert!(matches!(bundled.report.block, BlockUnit::Bytes) && bundled.report.apparent);
    assert!(bundled.scan.count_links && bundled.scan.one_file_system && bundled.scan.threads == 0);
    assert!(bundled.path == "." && &bundled.raw_path[..] == b".");
    let attached = parse_args(&["dir", "-sB1", "-j01"]).unwrap();
    assert!(attached.scan.threads == 1 && attached.path == "dir");
    assert_eq!(attached.report.block, BlockUnit::Blocks { size: 1 });
    let human = parse_args(&["-sh", "--", "-dir"]).unwrap();
    assert!(matches!(human.report.block, BlockUnit::Human) && human.path == "-dir");
    assert!(parse_named(&["-skm", "."]).is_some());
    assert!(parse_named(&["-sbk", "."]).is_some());
    assert!(parse_named(&["-s", "-B1", "-h", "."]).is_some());
    assert!(parse_named(&["-s", "-B1", "-B1", "."]).is_some());
    assert!(parse_named(&["-s", "-j1", "-j2", "."]).is_some());
    assert!(parse_named(&["-s", "-j", "abc", "."]).is_some());
}

#[test]
fn fast_open_cap_for_honors_tight_rlimit_nofile_budgets() {
    assert_eq!(fast_open_cap_for(6, 17), 0);
    assert_eq!(fast_open_cap_for(1, 17), 9);
    assert_eq!(fast_open_cap_for(8, 1024), FAST_OPEN_CAP_MT);
    assert_eq!(fast_open_cap_for(1, 1024), FAST_OPEN_CAP_1T);
}

#[test]
fn fast_frame_fits_u32_rejects_u32_overflow_and_fast_merge_and_replay_mt_returns_none() {
    let max32: usize = u32::MAX as usize;
    let over = max32 + 1;
    assert!(fast_frame_fits_u32(max32, max32, max32, max32));
    assert!(!fast_frame_fits_u32(over, max32, max32, max32));
    assert!(!fast_frame_fits_u32(max32, over, max32, max32));
    assert!(!fast_frame_fits_u32(max32, max32, over, max32));
    assert!(!fast_frame_fits_u32(max32, max32, max32, over));
    {
        let cfg = FastSumCfg {
            apparent: false,
            count_links: false,
            one_file_system: false,
            root_dev: 0,
            open_cap: 1,
            defer_hl: true,
            has_excl: false,
        };
        let ok_w = sf_scratch();
        let mut ov_w = sf_scratch();
        ov_w.overflow = true;
        assert!(fast_merge_and_replay_mt(cfg, vec![ok_w, ov_w]).is_none());
    };
}

#[test]
fn fast_process_chunk_rejects_min_length_dot_dirent_without_out_of_bounds_read() {
    {
        let cfg = FastSumCfg {
            apparent: false,
            count_links: false,
            one_file_system: false,
            root_dev: 0,
            open_cap: 1,
            defer_hl: false,
            has_excl: false,
        };
        let mut sc = FastScratch {
            buf: Vec::new(),
            stx: os::zero_statx(),
            st: sys::zero_stat(),
            path_buf: Vec::new(),
            sub_names: Vec::new(),
            subs: Vec::new(),
            anc: Vec::new(),
            hl_seen: FastInoSet::new(),
            hl_hits: Vec::new(),
            deferred_jobs: Vec::new(),
            diags: Vec::new(),
            total: 0,
            errors: 0,
            overflow: false,
            fast_excl: Vec::new(),
            sum_mode: 0,
            cur_tk: 0,
            cur_ptk: 0,
            cur_depth: 0,
            cur_ord: 0,
            cur_leaf_ord: 0,
            cur_leaf_len: 0,
            root_rel_off: 0,
            next_tk: 1,
            cur_own_d: 0,
            sink: new_summary_sink(ReportOpts::default(), false, false),
        };
        for _ in 0..16 {
            sc.buf.push(0);
        }
        sc.buf.push(20);
        sc.buf.push(0);
        sc.buf.push(0);
        sc.buf.push(46);
        let dir = os::DirFd::open_dir_bytes(b"/").unwrap();
        let ok = fast_process_chunk(cfg, &dir, 20, &mut sc);
        assert!(!ok && sc.errors == 1 && sc.diags.len() == 1 && sc.diags[0].code == os::EINVAL);
        // SWAR decode_linux_dirent lengths 1..20 (crossing reclen=27 boundary) and FastExcl u64 word rules.
        let mut buf = [0; 64];
        for bad in &[0, 18, 19, 65] {
            buf[16] = *bad;
            assert!(decode_linux_dirent(&buf[..], 0).is_none());
        }
        assert!(decode_linux_dirent(&buf[..], 45).is_none());
        for nlen in 1..=20 {
            let reclen = 20 + nlen;
            let off: usize = 4;
            let mut b = vec![0x5A; reclen + off];
            b[off + 16] = reclen as u8;
            b[off + 17] = 0;
            b[off + 18] = 8;
            assert!(decode_linux_dirent(&b[..], off).is_none());
            b[off + 19 + nlen] = 0;
            match decode_linux_dirent(&b[..], off) {
                Some(de) => {
                    assert!(
                        de.next_at == off + reclen
                            && de.name_off == off + 19
                            && de.name_len == nlen
                            && de.dtype == 8
                    );
                }
                None => {
                    unreachable!();
                }
            }
            b[off + 19] = 0;
            assert!(decode_linux_dirent(&b[..], off).is_none());
            if nlen >= 2 {
                b[off + 19] = 0x5A;
                b[off + 20] = 0;
                match decode_linux_dirent(&b[..], off) {
                    Some(de) => {
                        assert_eq!(de.name_len, 1);
                    }
                    None => {
                        unreachable!();
                    }
                }
            }
        }
        let mut pats: Vec<heme_walk::Glob> = Vec::new();
        for p in &[
            "*.dat".to_string(),
            "*z".to_string(),
            "pre*".to_string(),
            "exact".to_string(),
            "eightchr".to_string(),
            "ninechars".to_string(),
            "*.longsuffix".to_string(),
            "d_only/".to_string(),
        ] {
            pats.push(heme_walk::Glob::parse(p));
        }
        let rules = match compile_fast_excludes(&pats[..]) {
            Some(r) => r,
            None => {
                unreachable!()
            }
        };
        assert!(!fast_excl_matches(&rules[..], b"", false));
        assert!(
            fast_excl_matches(&rules[..], b"f_00000.dat", false)
                && fast_excl_matches(&rules[..], b"a.dat", false)
        );
        assert!(
            !fast_excl_matches(&rules[..], b"a.dax", false)
                && !fast_excl_matches(&rules[..], b"f_00000.dax", false)
        );
        assert!(
            fast_excl_matches(&rules[..], b"z", false)
                && fast_excl_matches(&rules[..], b"abcdefghz", false)
        );
        assert!(
            fast_excl_matches(&rules[..], b"pre", false)
                && fast_excl_matches(&rules[..], b"prefix_long", false)
                && !fast_excl_matches(&rules[..], b"prx_long", false)
        );
        assert!(
            fast_excl_matches(&rules[..], b"exact", false)
                && !fast_excl_matches(&rules[..], b"exact2", false)
        );
        assert!(
            fast_excl_matches(&rules[..], b"eightchr", false)
                && !fast_excl_matches(&rules[..], b"eightchx", false)
        );
        assert!(
            fast_excl_matches(&rules[..], b"ninechars", false)
                && !fast_excl_matches(&rules[..], b"ninecharx", false)
        );
        assert!(
            fast_excl_matches(&rules[..], b"x.longsuffix", false)
                && !fast_excl_matches(&rules[..], b"x.longsuffiy", false)
        );
        assert!(
            !fast_excl_matches(&rules[..], b"d_only", false)
                && fast_excl_matches(&rules[..], b"d_only", true)
        );
        let mid: Vec<heme_walk::Glob> = vec![heme_walk::Glob::parse("*mid*")];
        assert!(compile_fast_excludes(&mid[..]).is_none());
    };
}

#[test]
fn try_scan_du_summarize_linux_matches_scan_summary_bytes_across_1t_4t_and_edge_cases() {
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let td = TempDir::with_prefix("bdu-fast-sum");

        let root = td.path();
        make_dir_all(&format!("{root}/a/sub/empty"));
        make_dir_all(&format!("{root}/b/chain1/chain2/chain3"));
        make_dir_all(&format!("{root}/c"));
        write_text(
            &format!("{root}/a/shared.bin"),
            "hello world payload 1234567890",
        );
        sf_cmd(
            "ln",
            &[
                &format!("{root}/a/shared.bin"),
                &format!("{root}/b/chain1/shared_hl.bin"),
            ],
        )
        .unwrap();
        sf_cmd(
            "ln",
            &[
                &format!("{root}/a/shared.bin"),
                &format!("{root}/c/shared_hl2.bin"),
            ],
        )
        .unwrap();
        sf_cmd("ln", &["-s", "shared.bin", &format!("{root}/a/sym_file")]).unwrap();
        sf_cmd(
            "ln",
            &["-s", &format!("{root}/a"), &format!("{root}/c/sym_dir")],
        )
        .unwrap();
        sf_cmd(
            "ln",
            &["-s", "missing_target", &format!("{root}/c/dangling")],
        )
        .unwrap();
        write_text(&format!("{root}/b/chain1/chain2/chain3/leaf.txt"), "abc");
        let locked = format!("{root}/c/locked");
        make_dir_all(&locked);
        write_text(&format!("{locked}/secret.txt"), "hidden");
        sf_cmd("chmod", &["000", &locked]).unwrap();
        let _later = Defer(|| {
            let _ = sf_cmd("chmod", &["755", &locked]);
        });
        let root_sym = format!("{root}-link");
        sf_cmd("ln", &["-s", &root, &root_sym]).unwrap();
        let _later = Defer(|| {
            let _ = sf_cmd("rm", &["-f", &root_sym]);
        });
        // Nonexistent, file, and symlink-without-trailing-slash roots defer to scan_summary_bytes.
        let base_fo = FastSumOpts {
            threads: 1,
            apparent: false,
            count_links: false,
            one_file_system: false,
        };
        let miss = raw_word(&format!("{root}/does-not-exist"));
        assert!(try_scan_du_summarize_linux(&miss[..], base_fo, &[]).is_none());
        let solo = raw_word(&format!("{root}/a/shared.bin"));
        assert!(try_scan_du_summarize_linux(&solo[..], base_fo, &[]).is_none());
        let sl_no_trail = raw_word(&root_sym);
        assert!(try_scan_du_summarize_linux(&sl_no_trail[..], base_fo, &[]).is_none());
        // Symlink root with trailing slash resolves cleanly and matches scan_summary_bytes.
        let sl_trail = raw_word(&format!("{root_sym}/"));
        let mut ro_trail = ReportOpts::default();
        ro_trail.summarize = true;
        ro_trail.apparent = true;
        let ref_trail = match scan_summary_bytes(&sl_trail[..], ScanOpts::default(), ro_trail) {
            Ok(r) => r,
            Err(_) => {
                unreachable!()
            }
        };
        let fo_trail = FastSumOpts {
            threads: 1,
            apparent: true,
            count_links: false,
            one_file_system: false,
        };
        match try_scan_du_summarize_linux(&sl_trail[..], fo_trail, &[]) {
            Some(res) => {
                assert_eq!(res.total, ref_trail.root_asize);
                assert_eq!(res.errors, ref_trail.error_count);
            }
            None => {
                unreachable!();
            }
        }
        // Cross-check 1T and 4T across (apparent, count_links, one_file_system).
        let raw_r = raw_word(&root);
        let threads_list: [usize; 2] = [1, 4];
        let bools: [bool; 2] = [false, true];
        for th in &threads_list {
            for app in &bools {
                for cl in &bools {
                    for xdev in &bools {
                        let mut so = ScanOpts::default();
                        so.threads = *th;
                        so.count_links = *cl;
                        so.one_file_system = *xdev;
                        let mut ro = ReportOpts::default();
                        ro.summarize = true;
                        ro.apparent = *app;
                        let want = match scan_summary_bytes(&raw_r[..], so, ro) {
                            Ok(r) => r,
                            Err(_) => {
                                unreachable!()
                            }
                        };
                        let fo = FastSumOpts {
                            threads: *th,
                            apparent: *app,
                            count_links: *cl,
                            one_file_system: *xdev,
                        };
                        match try_scan_du_summarize_linux(&raw_r[..], fo, &[]) {
                            Some(got) => {
                                let want_sz: usize = if *app {
                                    want.root_asize
                                } else {
                                    want.root_dsize
                                };
                                assert_eq!(got.total, want_sz);
                                assert_eq!(got.errors, want.error_count);
                                assert_eq!(got.diags.len(), want.diag_errors.len());
                            }
                            None => {
                                unreachable!();
                            }
                        }
                        for du_only in &bools {
                            let mut s2 = ScanOpts::default();
                            s2.threads = *th;
                            s2.count_links = *cl;
                            s2.one_file_system = *xdev;
                            s2.excludes = vec![heme_walk::Glob::parse("*.txt")];
                            let mut r2 = ReportOpts::default();
                            r2.apparent = *app;
                            r2.by_ext = !*du_only;
                            if *du_only {
                                r2.top = Some(0);
                            } else {
                                r2.top = Some(2);
                                r2.skip_hl_dups = true;
                            }
                            let w2 = match scan_summary_bytes(&raw_r[..], s2.clone_opts(), r2) {
                                Ok(r) => r,
                                Err(_) => {
                                    unreachable!()
                                }
                            };
                            match try_scan_summary_linux(&raw_r[..], &s2, r2, *du_only) {
                                Some(g2) => {
                                    if *du_only {
                                        assert_eq!(
                                            (if *app { g2.root_asize } else { g2.root_dsize }),
                                            (if *app { w2.root_asize } else { w2.root_dsize })
                                        );
                                    } else {
                                        assert!(
                                            g2.root_dsize == w2.root_dsize
                                                && g2.root_asize == w2.root_asize
                                        );
                                        assert!(
                                            g2.file_count == w2.file_count
                                                && g2.symlink_count == w2.symlink_count
                                                && g2.dir_count == w2.dir_count
                                        );
                                        assert!(
                                            g2.excluded_count == w2.excluded_count
                                                && g2.exts.len() == w2.exts.len()
                                                && g2.top_files.len() == w2.top_files.len()
                                        );
                                    }
                                    assert!(
                                        g2.error_count == w2.error_count
                                            && g2.diag_errors.len() == w2.diag_errors.len()
                                            && g2.dirs.len() == w2.dirs.len()
                                    );
                                }
                                None => {
                                    unreachable!();
                                }
                            }
                        }
                    }
                }
            }
        }
    };
}

#[test]
fn nul_mask_u64_and_is_ascii_printable_handle_every_lane_and_boundary() {
    assert_eq!(nul_mask_u64(0x0102_0304_0506_0708), 0);
    assert_eq!(nul_mask_u64(0x8080_8080_8080_8080), 0);
    for lane in 0..8 {
        let w = 0x5A5A_5A5A_5A5A_5A5A & !(0xFF << (lane * 8));
        let m = nul_mask_u64(w);
        assert!(m != 0 && (m.trailing_zeros() as usize >> 3) == lane);
        let w2 = w & !(0xFF << (7 * 8));
        assert_eq!((nul_mask_u64(w2).trailing_zeros() as usize >> 3), lane);
    }
    assert!(is_ascii_printable(b"") && is_ascii_printable(b" ~abc_09"));
    assert!(
        !is_ascii_printable(b"\x1f")
            && !is_ascii_printable(b"\x7f")
            && !is_ascii_printable(b"\x80")
            && !is_ascii_printable(b"a\nb")
    );
    let dev_cases: [(u32, u32); 6] = [
        (0, 0),
        (8, 1),
        (259, 1),
        (259, 3),
        (0xFFF, 0xFFF),
        (0x12345, 0x6789A),
    ];
    for (maj, min) in &dev_cases {
        let mut sx = os::zero_statx();
        sx.dev_major = *maj;
        sx.dev_minor = *min;
        assert_eq!(stx_dev(sx), os::linux_makedev(*maj, *min));
    }
}

#[test]
fn fast_scanner_skips_cross_filesystem_non_directories_and_unreadable_directories_silently() {
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let td = TempDir::with_prefix("bdu-fast-xdev");

        let root = td.path();
        make_dir_all(&format!("{root}/sub"));
        write_text(
            &format!("{root}/file.bin"),
            "cross filesystem payload 0123456789",
        );
        sf_cmd(
            "ln",
            &[&format!("{root}/file.bin"), &format!("{root}/file_hl.bin")],
        )
        .unwrap();
        sf_cmd("ln", &["-s", "file.bin", &format!("{root}/sym_file")]).unwrap();
        sf_cmd("mkfifo", &[&format!("{root}/fifo")]).unwrap();
        write_text(&format!("{root}/sub/inner.bin"), "nested");
        let locked = format!("{root}/locked");
        make_dir_all(&locked.clone());
        write_text(&format!("{locked}/secret.bin"), "hidden");
        sf_cmd("chmod", &["000", &locked]).unwrap();
        let _later = Defer(|| {
            let _ = sf_cmd("chmod", &["755", &locked]);
        });
        let raw_r = raw_word(&root);
        let rdir = os::DirFd::open_dir_bytes(&raw_r[..]).unwrap();

        let mut stx = os::zero_statx();
        rdir.statx_self(os::STATX_INO | os::STATX_BLOCKS, &mut stx)
            .unwrap();
        let real_dev = stx.dev();
        let bools: [bool; 2] = [false, true];
        for app in &bools {
            for def_hl in &bools {
                let rdir_x = os::DirFd::open_dir_bytes(&raw_r[..]).unwrap();

                let cfg_x = FastSumCfg {
                    apparent: *app,
                    count_links: false,
                    one_file_system: true,
                    root_dev: real_dev ^ 1,
                    open_cap: 4,
                    defer_hl: *def_hl,
                    has_excl: false,
                };
                let mut sc_x = sf_scratch();
                sc_x.path_buf.extend_from_slice(&raw_r[..]);
                assert!(fast_read_dir_all(cfg_x, &rdir_x, 0, false, &mut sc_x));
                assert_eq!(sc_x.total, 0);
                assert_eq!(sc_x.errors, 0);
                assert_eq!(sc_x.diags.len(), 0);
                assert_eq!(sc_x.subs.len(), 0);
                assert_eq!(sc_x.hl_seen.len, 0);
                assert_eq!(sc_x.hl_hits.len(), 0);
            }
        }
        let is_root_uid = exists(&format!("{locked}/secret.bin"));
        if !is_root_uid {
            let rdir_same = os::DirFd::open_dir_bytes(&raw_r[..]).unwrap();
            let cfg_same = FastSumCfg {
                apparent: false,
                count_links: false,
                one_file_system: true,
                root_dev: real_dev,
                open_cap: 4,
                defer_hl: false,
                has_excl: false,
            };
            let mut sc_same = sf_scratch();
            sc_same.path_buf.extend_from_slice(&raw_r[..]);
            let mut frames: Vec<FastFrame> = Vec::new();
            let mut open_fds: u32 = 0;
            fast_push_frame_for_dir(
                cfg_same,
                rdir_same,
                0,
                real_dev,
                stx.ino,
                &mut frames,
                &mut open_fds,
                &mut sc_same,
            );
            fast_drain_1t(cfg_same, &mut frames, &mut open_fds, &mut sc_same);
            assert_eq!(sc_same.errors, 1);
            assert_eq!(sc_same.diags.len(), 1);
            assert!(sc_same.total > 0);
            assert_eq!(open_fds, 0);
        }
    };
}

#[test]
fn fast_scanner_suppresses_diagnostics_for_unreadable_foreign_mountpoints_and_cycles() {
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let td = TempDir::with_prefix("bdu-fast-cyc");

        let root = td.path();
        let locked = format!("{root}/locked");
        make_dir_all(&locked.clone());
        write_text(&format!("{locked}/secret.bin"), "hidden");
        sf_cmd("chmod", &["000", &locked]).unwrap();
        let _later = Defer(|| {
            let _ = sf_cmd("chmod", &["755", &locked]);
        });
        let raw_r = raw_word(&root);
        let raw_l = raw_word(&locked);
        let rdir = os::DirFd::open_dir_bytes(&raw_r[..]).unwrap();

        let lst = match lstat_via_parent_bytes(&raw_l[..]) {
            Ok(s) => s,
            Err(_) => {
                unreachable!()
            }
        };
        let l_dev = sys::stat_dev(&lst);
        let l_ino = sys::stat_ino(&lst);
        let l_disk = stat_disk_bytes(&lst);
        assert!(l_ino != 0);
        let parents = [Some(&rdir), None];
        for praw in &parents {
            // Same-FS non-cycle deferred open error emits diagnostic and counts own directory disk size.
            let cfg_same = FastSumCfg {
                apparent: false,
                count_links: false,
                one_file_system: true,
                root_dev: l_dev,
                open_cap: 1,
                defer_hl: false,
                has_excl: false,
            };
            let mut sc_same = sf_scratch();
            sc_same.path_buf.extend_from_slice(&raw_l[..]);
            sc_same.sub_names.extend_from_slice(b"locked");
            sc_same.sub_names.push(0);
            let sub = FastSub {
                name_off: 0,
                name_len: 6,
                need_stat: true,
                dev: 0,
                ino: 0,
                ticket: 0,
                entry_ord: 0,
                depth: 0,
                pre_dsize: 0,
            };
            fast_handle_open_err(cfg_same, *praw, sub, os::EACCES, &mut sc_same);
            assert!(sc_same.errors == 1 && sc_same.diags.len() == 1 && sc_same.total == l_disk);
            // Cross-FS deferred open error returns silently with zero bytes.
            let cfg_other = FastSumCfg {
                apparent: false,
                count_links: false,
                one_file_system: true,
                root_dev: l_dev ^ 1,
                open_cap: 1,
                defer_hl: false,
                has_excl: false,
            };
            let mut sc_other = sf_scratch();
            sc_other.path_buf.extend_from_slice(&raw_l[..]);
            sc_other.sub_names.extend_from_slice(b"locked");
            sc_other.sub_names.push(0);
            fast_handle_open_err(cfg_other, *praw, sub, os::EACCES, &mut sc_other);
            assert!(sc_other.errors == 0 && sc_other.diags.is_empty() && sc_other.total == 0);
            // Unreadable ancestor cycle returns silently with zero bytes.
            let cfg_cyc = FastSumCfg {
                apparent: false,
                count_links: false,
                one_file_system: false,
                root_dev: l_dev,
                open_cap: 1,
                defer_hl: false,
                has_excl: false,
            };
            let mut sc_cyc = sf_scratch();
            sc_cyc.path_buf.extend_from_slice(&raw_l[..]);
            sc_cyc.sub_names.extend_from_slice(b"locked");
            sc_cyc.sub_names.push(0);
            sc_cyc.anc.push(l_dev);
            sc_cyc.anc.push(l_ino);
            fast_handle_open_err(cfg_cyc, *praw, sub, os::EACCES, &mut sc_cyc);
            assert!(sc_cyc.errors == 0 && sc_cyc.diags.is_empty() && sc_cyc.total == 0);
        }
        // End-to-end deferred DT_DIR open of an unreadable ancestor cycle stays silent and zero-byte.
        let is_root_uid = exists(&format!("{locked}/secret.bin"));
        if !is_root_uid {
            let mut stx2 = os::zero_statx();
            {
                let rp = os::DirFd::open_dir_bytes(&raw_r[..]).unwrap();

                rp.statx_self(os::STATX_INO, &mut stx2).unwrap();
            }
            let rd2 = os::DirFd::open_dir_bytes(&raw_r[..]).unwrap();
            let cfg_walk = FastSumCfg {
                apparent: false,
                count_links: false,
                one_file_system: false,
                root_dev: l_dev,
                open_cap: 1,
                defer_hl: false,
                has_excl: false,
            };
            let mut sc_walk = sf_scratch();
            sc_walk.path_buf.extend_from_slice(&raw_r[..]);
            sc_walk.anc.push(l_dev);
            sc_walk.anc.push(l_ino);
            let mut frames: Vec<FastFrame> = Vec::new();
            let mut open_fds: u32 = 0;
            fast_push_frame_for_dir(
                cfg_walk,
                rd2,
                0,
                stx2.dev(),
                stx2.ino,
                &mut frames,
                &mut open_fds,
                &mut sc_walk,
            );
            fast_drain_1t(cfg_walk, &mut frames, &mut open_fds, &mut sc_walk);
            assert!(
                sc_walk.errors == 0
                    && sc_walk.diags.is_empty()
                    && sc_walk.total == 0
                    && open_fds == 0
            );
        }
    };
}

#[test]
fn fast_donate_shallow_retains_unsent_slots_on_closed_channel_and_tight_open_cap_matches_1t_2t() {
    // Closed channel leaves sub_end untouched and restores out_cnt.
    let ch_closed = sync::Channel::unbounded();
    ch_closed.close();
    let out_cnt = AtomicUsize::new(1);
    let mut sc_d = sf_scratch();
    sc_d.path_buf.extend_from_slice(b"/tmp");
    for i in 0..4 {
        let name = format!("d{i}");
        let off = sc_d.sub_names.len();
        sc_d.sub_names.extend_from_slice(name.as_bytes());
        sc_d.sub_names.push(0);
        sc_d.subs.push(FastSub {
            name_off: off,
            name_len: name.len() as u16,
            need_stat: true,
            dev: 0,
            ino: 0,
            ticket: 0,
            entry_ord: 0,
            depth: 0,
            pre_dsize: 0,
        });
    }
    let mut dframes: Vec<FastFrame> = vec![FastFrame {
        sub_base: 0,
        sub_idx: 0,
        sub_end: 4,
        name_base: 0,
        path_len: 4,
        parent_path_len: 0,
        anc_len: 0,
        has_anc: false,
        dir: None,
        ticket: 0,
    }];
    fast_donate_shallow(&mut dframes, &sc_d, &ch_closed, &out_cnt);
    assert_eq!(dframes[0].sub_end, 4);
    assert_eq!(out_cnt.into_inner(), 1);
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let td = TempDir::with_prefix("bdu-fast-cap");

        let root = td.path();
        make_dir_all(&format!("{root}/a/b/c/d/e"));
        make_dir_all(&format!("{root}/a/b/sib1/x"));
        make_dir_all(&format!("{root}/a/sib2/y/z"));
        make_dir_all(&format!("{root}/p/q/r"));
        write_text(&format!("{root}/a/b/c/d/e/leaf.txt"), "deep payload");
        write_text(&format!("{root}/a/b/sib1/x/s1.txt"), "sib one");
        write_text(&format!("{root}/a/sib2/y/z/s2.txt"), "sib two");
        sf_cmd(
            "ln",
            &[
                &format!("{root}/a/b/c/d/e/leaf.txt"),
                &format!("{root}/p/q/r/leaf_hl.txt"),
            ],
        )
        .unwrap();
        let raw_r = raw_word(&root);
        let mut root_stx = os::zero_statx();
        {
            let rp = os::DirFd::open_dir_bytes(&raw_r[..]).unwrap();

            rp.statx_self(os::STATX_INO | os::STATX_BLOCKS, &mut root_stx)
                .unwrap();
        }
        let rdev = root_stx.dev();
        let rino = root_stx.ino;
        let rblocks = root_stx.blocks;
        let caps: [u32; 3] = [256, 1, 0];
        let mut ref_total: usize = 0;
        for ci in 0..caps.len() {
            let rd = os::DirFd::open_dir_bytes(&raw_r[..]).unwrap();
            let cfg = FastSumCfg {
                apparent: false,
                count_links: false,
                one_file_system: false,
                root_dev: rdev,
                open_cap: caps[ci],
                defer_hl: false,
                has_excl: false,
            };
            let mut sc = sf_scratch();
            sc.total = u64_blocks_to_disk_bytes(rblocks);
            sc.path_buf.extend_from_slice(&raw_r[..]);
            let mut frames: Vec<FastFrame> = Vec::new();
            let mut open_fds: u32 = 0;
            fast_push_frame_for_dir(cfg, rd, 0, rdev, rino, &mut frames, &mut open_fds, &mut sc);
            fast_drain_1t(cfg, &mut frames, &mut open_fds, &mut sc);
            assert!(sc.errors == 0 && open_fds == 0);
            if ci == 0 {
                ref_total = sc.total;
            } else {
                assert_eq!(sc.total, ref_total);
            }
        }
        // 2-worker run with open_cap = 1 matches ref_total.
        let cfg_mt = FastSumCfg {
            apparent: false,
            count_links: false,
            one_file_system: false,
            root_dev: rdev,
            open_cap: 1,
            defer_hl: true,
            has_excl: false,
        };
        let shared = FastShared::new(1, 1);
        shared.ch.send(FastJob {
            path: raw_word(&root),
            anc: Vec::new(),
            need_stat: true,
            dev: 0,
            ino: 0,
            ticket: 0,
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            pre_dsize: 0,
            leaf_len: 0,
        });
        let mut outs = vec![];
        fast_fork_workers(1, cfg_mt, &shared, sf_scratch(), &mut outs);
        match fast_merge_and_replay_mt(cfg_mt, outs) {
            Some((mt_total, mt_errs, _mt_diags)) => {
                assert!(mt_errs == 0 && mt_total == ref_total);
            }
            None => {
                unreachable!();
            }
        }
    };
}

#[test]
fn fast_handle_open_err_counts_stale_dt_dir_replaced_by_non_directory_cleanly() {
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let td = TempDir::with_prefix("bdu-fast-stale");

        let root = td.path();
        let reg1 = format!("{root}/reg1");
        let reg2 = format!("{root}/reg2");
        let sym = format!("{root}/sym_dir");
        let target = format!("{root}/target_dir");
        make_dir_all(&target.clone());
        write_text(
            &reg1.clone(),
            "stale directory replaced by regular file payload",
        );
        sf_cmd("ln", &[&reg1, &reg2]).unwrap();
        sf_cmd("ln", &["-s", &target, &sym]).unwrap();
        let fifo = format!("{root}/pipe");
        sf_cmd("mkfifo", &[&fifo]).unwrap();
        let st_r1 = sf_lstat(&reg1);
        let st_sym = sf_lstat(&sym);
        let st_fifo = sf_lstat(&fifo);
        let dev = sys::stat_dev(&st_r1);
        assert!(sys::stat_nlink(&st_r1) >= 2);
        let raw_root = raw_word(&root);
        let rdir = os::DirFd::open_dir_bytes(&raw_root[..]).unwrap();

        let parents = [Some(&rdir), None];
        let bools: [bool; 2] = [false, true];
        for praw in &parents {
            for app in &bools {
                let r1_sz: usize = if *app {
                    stat_apparent_bytes(&st_r1)
                } else {
                    stat_disk_bytes(&st_r1)
                };
                let sym_sz: usize = if *app {
                    stat_apparent_bytes(&st_sym)
                } else {
                    stat_disk_bytes(&st_sym)
                };
                let fifo_sz: usize = if *app {
                    stat_apparent_bytes(&st_fifo)
                } else {
                    stat_disk_bytes(&st_fifo)
                };
                // Two hardlinks counted once when count_links is false; symlink and FIFO counted without error.
                let cfg_dedup = FastSumCfg {
                    apparent: *app,
                    count_links: false,
                    one_file_system: true,
                    root_dev: dev,
                    open_cap: 1,
                    defer_hl: false,
                    has_excl: false,
                };
                let mut sc = sf_scratch();
                let o1 = sc.sub_names.len();
                sc.sub_names.extend_from_slice(b"reg1");
                sc.sub_names.push(0);
                let o2 = sc.sub_names.len();
                sc.sub_names.extend_from_slice(b"reg2");
                sc.sub_names.push(0);
                let os = sc.sub_names.len();
                sc.sub_names.extend_from_slice(b"sym_dir");
                sc.sub_names.push(0);
                let of = sc.sub_names.len();
                sc.sub_names.extend_from_slice(b"pipe");
                sc.sub_names.push(0);
                sc.path_buf.clear();
                sc.path_buf.extend_from_slice(reg1.as_bytes());
                fast_handle_open_err(
                    cfg_dedup,
                    *praw,
                    FastSub {
                        name_off: o1,
                        name_len: 4,
                        need_stat: true,
                        dev: 0,
                        ino: 0,
                        ticket: 0,
                        entry_ord: 0,
                        depth: 0,
                        pre_dsize: 0,
                    },
                    os::ENOTDIR,
                    &mut sc,
                );
                sc.path_buf.clear();
                sc.path_buf.extend_from_slice(reg2.as_bytes());
                fast_handle_open_err(
                    cfg_dedup,
                    *praw,
                    FastSub {
                        name_off: o2,
                        name_len: 4,
                        need_stat: true,
                        dev: 0,
                        ino: 0,
                        ticket: 0,
                        entry_ord: 0,
                        depth: 0,
                        pre_dsize: 0,
                    },
                    os::ENOTDIR,
                    &mut sc,
                );
                sc.path_buf.clear();
                sc.path_buf.extend_from_slice(sym.as_bytes());
                fast_handle_open_err(
                    cfg_dedup,
                    *praw,
                    FastSub {
                        name_off: os,
                        name_len: 7,
                        need_stat: true,
                        dev: 0,
                        ino: 0,
                        ticket: 0,
                        entry_ord: 0,
                        depth: 0,
                        pre_dsize: 0,
                    },
                    os::ELOOP,
                    &mut sc,
                );
                sc.path_buf.clear();
                sc.path_buf.extend_from_slice(fifo.as_bytes());
                fast_handle_open_err(
                    cfg_dedup,
                    *praw,
                    FastSub {
                        name_off: of,
                        name_len: 4,
                        need_stat: true,
                        dev: 0,
                        ino: 0,
                        ticket: 0,
                        entry_ord: 0,
                        depth: 0,
                        pre_dsize: 0,
                    },
                    os::ENOTDIR,
                    &mut sc,
                );
                assert!(sc.errors == 0 && sc.diags.is_empty());
                assert_eq!(sc.total, r1_sz + sym_sz + fifo_sz);
                // count_links = true counts both hardlink names.
                let cfg_cl = FastSumCfg {
                    apparent: *app,
                    count_links: true,
                    one_file_system: false,
                    root_dev: dev,
                    open_cap: 1,
                    defer_hl: false,
                    has_excl: false,
                };
                let mut sc_cl = sf_scratch();
                sc_cl.sub_names.extend_from_slice(b"reg1");
                sc_cl.sub_names.push(0);
                let o2_cl = sc_cl.sub_names.len();
                sc_cl.sub_names.extend_from_slice(b"reg2");
                sc_cl.sub_names.push(0);
                sc_cl.path_buf.extend_from_slice(reg1.as_bytes());
                fast_handle_open_err(
                    cfg_cl,
                    *praw,
                    FastSub {
                        name_off: 0,
                        name_len: 4,
                        need_stat: true,
                        dev: 0,
                        ino: 0,
                        ticket: 0,
                        entry_ord: 0,
                        depth: 0,
                        pre_dsize: 0,
                    },
                    os::ENOTDIR,
                    &mut sc_cl,
                );
                sc_cl.path_buf.clear();
                sc_cl.path_buf.extend_from_slice(reg2.as_bytes());
                fast_handle_open_err(
                    cfg_cl,
                    *praw,
                    FastSub {
                        name_off: o2_cl,
                        name_len: 4,
                        need_stat: true,
                        dev: 0,
                        ino: 0,
                        ticket: 0,
                        entry_ord: 0,
                        depth: 0,
                        pre_dsize: 0,
                    },
                    os::ENOTDIR,
                    &mut sc_cl,
                );
                assert!(
                    sc_cl.errors == 0 && sc_cl.diags.is_empty() && sc_cl.total == r1_sz + r1_sz
                );
                // Cross-filesystem non-directory under -x is skipped silently with zero bytes.
                let cfg_x = FastSumCfg {
                    apparent: *app,
                    count_links: false,
                    one_file_system: true,
                    root_dev: dev ^ 1,
                    open_cap: 1,
                    defer_hl: false,
                    has_excl: false,
                };
                let mut sc_x = sf_scratch();
                sc_x.sub_names.extend_from_slice(b"reg1");
                sc_x.sub_names.push(0);
                sc_x.path_buf.extend_from_slice(reg1.as_bytes());
                fast_handle_open_err(
                    cfg_x,
                    *praw,
                    FastSub {
                        name_off: 0,
                        name_len: 4,
                        need_stat: true,
                        dev: 0,
                        ino: 0,
                        ticket: 0,
                        entry_ord: 0,
                        depth: 0,
                        pre_dsize: 0,
                    },
                    os::ENOTDIR,
                    &mut sc_x,
                );
                assert!(
                    sc_x.errors == 0
                        && sc_x.diags.is_empty()
                        && sc_x.total == 0
                        && sc_x.hl_seen.len == 0
                );
            }
            // Deferred hardlink recording (MT mode) pushes one FastHl for duplicate hardlinks.
            let cfg_def = FastSumCfg {
                apparent: true,
                count_links: false,
                one_file_system: false,
                root_dev: dev,
                open_cap: 1,
                defer_hl: true,
                has_excl: false,
            };
            let mut sc_def = sf_scratch();
            sc_def.sub_names.extend_from_slice(b"reg1");
            sc_def.sub_names.push(0);
            sc_def.path_buf.extend_from_slice(reg1.as_bytes());
            fast_handle_open_err(
                cfg_def,
                *praw,
                FastSub {
                    name_off: 0,
                    name_len: 4,
                    need_stat: true,
                    dev: 0,
                    ino: 0,
                    ticket: 0,
                    entry_ord: 0,
                    depth: 0,
                    pre_dsize: 0,
                },
                os::ENOTDIR,
                &mut sc_def,
            );
            fast_handle_open_err(
                cfg_def,
                *praw,
                FastSub {
                    name_off: 0,
                    name_len: 4,
                    need_stat: true,
                    dev: 0,
                    ino: 0,
                    ticket: 0,
                    entry_ord: 0,
                    depth: 0,
                    pre_dsize: 0,
                },
                os::ENOTDIR,
                &mut sc_def,
            );
            assert!(sc_def.errors == 0 && sc_def.total == 0 && sc_def.hl_hits.len() == 1);
            assert_eq!(sc_def.hl_hits[0].size, stat_apparent_bytes(&st_r1));
            // Non-ENOTDIR/ELOOP error on a non-directory still emits a diagnostic.
            let cfg_err = FastSumCfg {
                apparent: true,
                count_links: false,
                one_file_system: false,
                root_dev: dev,
                open_cap: 1,
                defer_hl: false,
                has_excl: false,
            };
            let mut sc_err = sf_scratch();
            sc_err.sub_names.extend_from_slice(b"reg1");
            sc_err.sub_names.push(0);
            sc_err.path_buf.extend_from_slice(reg1.as_bytes());
            fast_handle_open_err(
                cfg_err,
                *praw,
                FastSub {
                    name_off: 0,
                    name_len: 4,
                    need_stat: true,
                    dev: 0,
                    ino: 0,
                    ticket: 0,
                    entry_ord: 0,
                    depth: 0,
                    pre_dsize: 0,
                },
                os::EACCES,
                &mut sc_err,
            );
            assert!(
                sc_err.errors == 1
                    && sc_err.diags.len() == 1
                    && sc_err.diags[0].code == os::EACCES
                    && sc_err.total == 0
            );
        }
    };
}

#[test]
fn fast_merge_and_replay_mt_replays_deferred_jobs_with_cross_worker_hardlink_deduplication() {
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let td = TempDir::with_prefix("bdu-fast-replay");

        let root = td.path();
        make_dir_all(&format!("{root}/seen"));
        make_dir_all(&format!("{root}/d1"));
        make_dir_all(&format!("{root}/d2/nested"));
        write_text(&format!("{root}/seen/shared.bin"), "shared-worker-payload");
        sf_cmd(
            "ln",
            &[
                &format!("{root}/seen/shared.bin"),
                &format!("{root}/d1/shared_hl.bin"),
            ],
        )
        .unwrap();
        write_text(&format!("{root}/d1/pair.bin"), "pair-deferred-payload-123");
        sf_cmd(
            "ln",
            &[
                &format!("{root}/d1/pair.bin"),
                &format!("{root}/d2/nested/pair_hl.bin"),
            ],
        )
        .unwrap();
        write_text(&format!("{root}/d2/unique.bin"), "only-once");
        let st_sh = sf_lstat(&format!("{root}/seen/shared.bin"));
        let st_d1 = sf_lstat(&format!("{root}/d1"));
        let st_d2 = sf_lstat(&format!("{root}/d2"));
        let st_n = sf_lstat(&format!("{root}/d2/nested"));
        let st_p = sf_lstat(&format!("{root}/d1/pair.bin"));
        let st_u = sf_lstat(&format!("{root}/d2/unique.bin"));
        let dev = sys::stat_dev(&st_sh);
        let sh_ino = sys::stat_ino(&st_sh);
        // Apparent mode: duplicate worker hl_hits, shared file in d1, paired hardlink across d1/d2,
        // and one missing deferred directory reporting ENOENT.
        let cfg_a = FastSumCfg {
            apparent: true,
            count_links: false,
            one_file_system: false,
            root_dev: dev,
            open_cap: 8,
            defer_hl: true,
            has_excl: false,
        };
        let mut w0 = sf_scratch();
        w0.total = 100;
        w0.hl_hits.push(FastHl {
            dev,
            ino: sh_ino,
            size: stat_apparent_bytes(&st_sh),
        });
        w0.deferred_jobs.push(FastJob {
            path: raw_word(&format!("{root}/d1")),
            anc: Vec::new(),
            need_stat: true,
            dev: 0,
            ino: 0,
            ticket: 0,
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            pre_dsize: 0,
            leaf_len: 0,
        });
        w0.deferred_jobs.push(FastJob {
            path: raw_word(&format!("{root}/d2")),
            anc: Vec::new(),
            need_stat: false,
            dev: sys::stat_dev(&st_d2),
            ino: sys::stat_ino(&st_d2),
            ticket: 0,
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            pre_dsize: 0,
            leaf_len: 0,
        });
        let mut w1 = sf_scratch();
        w1.hl_hits.push(FastHl {
            dev,
            ino: sh_ino,
            size: stat_apparent_bytes(&st_sh),
        });
        w1.deferred_jobs.push(FastJob {
            path: raw_word(&format!("{root}/missing_def")),
            anc: Vec::new(),
            need_stat: true,
            dev: 0,
            ino: 0,
            ticket: 0,
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            pre_dsize: 0,
            leaf_len: 0,
        });
        match fast_merge_and_replay_mt(cfg_a, vec![w0, w1]) {
            Some((tot_a, err_a, diag_a)) => {
                assert_eq!(
                    tot_a,
                    100 + stat_apparent_bytes(&st_sh)
                        + stat_apparent_bytes(&st_p)
                        + stat_apparent_bytes(&st_u)
                );
                assert!(err_a == 1 && diag_a.len() == 1 && diag_a[0].code == os::ENOENT);
            }
            None => {
                unreachable!();
            }
        }
        // Disk mode: d2 has need_stat = false so its pre-counted own directory blocks are not added twice.
        let cfg_d = FastSumCfg {
            apparent: false,
            count_links: false,
            one_file_system: false,
            root_dev: dev,
            open_cap: 8,
            defer_hl: true,
            has_excl: false,
        };
        let mut wd = sf_scratch();
        wd.total = stat_disk_bytes(&st_d2);
        wd.hl_hits.push(FastHl {
            dev,
            ino: sh_ino,
            size: stat_disk_bytes(&st_sh),
        });
        wd.deferred_jobs.push(FastJob {
            path: raw_word(&format!("{root}/d1")),
            anc: Vec::new(),
            need_stat: true,
            dev: 0,
            ino: 0,
            ticket: 0,
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            pre_dsize: 0,
            leaf_len: 0,
        });
        wd.deferred_jobs.push(FastJob {
            path: raw_word(&format!("{root}/d2")),
            anc: Vec::new(),
            need_stat: false,
            dev: sys::stat_dev(&st_d2),
            ino: sys::stat_ino(&st_d2),
            ticket: 0,
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            pre_dsize: 0,
            leaf_len: 0,
        });
        let want_d = stat_disk_bytes(&st_d2)
            + stat_disk_bytes(&st_d1)
            + stat_disk_bytes(&st_n)
            + stat_disk_bytes(&st_sh)
            + stat_disk_bytes(&st_p)
            + stat_disk_bytes(&st_u);
        match fast_merge_and_replay_mt(cfg_d, vec![wd]) {
            Some((tot_d, err_d, diag_d)) => {
                assert!(tot_d == want_d && err_d == 0 && diag_d.is_empty());
            }
            None => {
                unreachable!();
            }
        }
        // Genuine EMFILE during 1T open reports EMFILE and counts own directory disk size.
        let mut sc_em = sf_scratch();
        sc_em
            .path_buf
            .extend_from_slice(format!("{root}/d1").as_bytes());
        fast_handle_open_err(
            cfg_d,
            None,
            FastSub {
                name_off: 0,
                name_len: 0,
                need_stat: true,
                dev: 0,
                ino: 0,
                ticket: 0,
                entry_ord: 0,
                depth: 0,
                pre_dsize: 0,
            },
            os::EMFILE,
            &mut sc_em,
        );
        assert!(sc_em.errors == 1 && sc_em.diags.len() == 1 && sc_em.diags[0].code == os::EMFILE);
        assert_eq!(sc_em.total, stat_disk_bytes(&st_d1));
    };
}

#[test]
fn fastsub_name_off_and_fastframe_name_base_hold_u64_offsets() {
    let big: usize = 0x1_0000_0100;
    let sub = FastSub {
        name_off: big,
        name_len: 255,
        need_stat: true,
        dev: 0,
        ino: 0,
        ticket: 0,
        entry_ord: 0,
        depth: 0,
        pre_dsize: 0,
    };
    let frame = FastFrame {
        sub_base: 0,
        sub_idx: 0,
        sub_end: 1,
        name_base: big,
        path_len: 1,
        parent_path_len: 0,
        anc_len: 0,
        has_anc: false,
        dir: None,
        ticket: 0,
    };
    assert!(sub.name_off == big && frame.name_base == big);
}

#[test]
fn du_summary_prints_a_directory_total_and_falls_back_for_a_single_file() {
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let td = TempDir::with_prefix("bdu-fast-disp");

        let root = td.path();
        let solo = format!("{root}/solo.bin");
        write_text(&solo.clone(), "abc");
        assert_eq!(run_words(&["-sbc", "-j1", &root]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("3\t{root}\n3\ttotal\n"));
        capture::clear_stdout();
        assert_eq!(run_words(&["-sb", "-j1", &solo]).unwrap(), 0);
        assert_eq!(capture::stdout_text(), format!("3\t{solo}\n"));
        assert_eq!(capture::stderr_text(), "");
    };
}

#[test]
fn fast_scan_flat_dir_mt_handles_inline_forks_and_keeps_deterministic_diagnostic_order() {
    if !cfg!(target_os = "linux") {
        return;
    }
    {
        let td = TempDir::with_prefix("bdu-fast-flat-diag");

        let root = td.path();
        let pad =
            "abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789".to_string();
        let nfiles: usize = 900;
        for i in 0..nfiles {
            write_text(&format!("{root}/e_{i}_{pad}"), "abcd");
        }
        // Inline fork path: call fast_scan_flat_dir_mt directly under Tasks.Deterministic.
        {
            let dir = os::DirFd::open_dir_nofollow_bytes(root.as_bytes()).unwrap();

            let mut cur = os::DirCursor::new();
            let mut sc = sf_scratch();
            sc.path_buf.extend_from_slice(root.as_bytes());
            assert!(cur.read_chunk(&dir, &mut sc.buf, DENT_BUF_BYTES).unwrap());
            let filled = cur.chunk_bytes();
            assert!(filled >= FAST_FLAT_FALLBACK_BYTES);
            let cfg = FastSumCfg {
                apparent: true,
                count_links: false,
                one_file_system: false,
                root_dev: 0,
                open_cap: 0,
                defer_hl: true,
                has_excl: false,
            };
            fast_scan_flat_dir_mt(cfg, &dir, 4, &mut cur, filled, &mut sc);
            assert!(sc.total == nfiles * 4 && sc.errors == 0);
        };
        // Non-searchable readable directory: every statx fails with EACCES (skipped when root).
        sf_cmd("chmod", &["0444", &root]).unwrap();
        let _later = Defer(|| {
            let _ = sf_cmd("chmod", &["0755", &root]);
        });
        let raw_r = raw_word(&root);
        let fo1 = FastSumOpts {
            threads: 1,
            apparent: true,
            count_links: false,
            one_file_system: false,
        };
        let ref_res = match try_scan_du_summarize_linux(&raw_r[..], fo1, &[]) {
            Some(r) => r,
            None => {
                unreachable!()
            }
        };
        if ref_res.diags.len() < nfiles {
            return;
        }
        let fo8 = FastSumOpts {
            threads: 8,
            apparent: true,
            count_links: false,
            one_file_system: false,
        };
        for _run in 0..3 {
            let got = match try_scan_du_summarize_linux(&raw_r[..], fo8, &[]) {
                Some(r) => r,
                None => {
                    unreachable!()
                }
            };
            assert!(got.errors == ref_res.errors && got.diags.len() == ref_res.diags.len());
            for i in 0..ref_res.diags.len() {
                assert!(
                    got.diags[i].path == ref_res.diags[i].path
                        && got.diags[i].code == ref_res.diags[i].code
                );
            }
        }
    };
}
