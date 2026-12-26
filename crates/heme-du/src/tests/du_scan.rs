//! Filesystem scanning, exclusion, parallel worker, progress, and Darwin bulk tests for `bdu`.
use super::*;

#[test]
fn real_fs_scan_counts_nested_tree_separates_files_vs_symlinks_non_repeating_header_deduplicates_hardlinks()
 {
    {
        let root = fresh_dir("real").unwrap();
        let ext = fresh_dir("external").unwrap();
        let _later = Defer(|| {
            remove_all(&root);
            remove_all(&ext);
        });
        make_dir_all(&format!("{root}/sub1"));
        make_dir_all(&format!("{root}/sub2"));
        make_dir_all(&format!("{root}/ignored"));
        write_n(&format!("{root}/sub1/big.bin"), 5000).unwrap();
        write_n(&format!("{root}/sub1/note.txt"), 100).unwrap();
        write_n(&format!("{root}/ignored/skip.bin"), 9000).unwrap();
        write_n(&format!("{ext}/huge.bin"), 50000).unwrap();
        run_ln(&["-s", &ext, &format!("{root}/sym_ext")]).unwrap();
        run_ln(&[
            "-s",
            "/tmp/does-not-exist-bdu-999",
            &format!("{root}/dangling"),
        ])
        .unwrap();
        make_hardlink(
            &format!("{root}/sub1/big.bin"),
            &format!("{root}/sub2/big_hardlink.bin"),
        )
        .unwrap();
        let mut opts = ScanOpts::default();
        opts.excludes.push(heme_walk::Glob::parse("ignored"));
        let (mut tree, mut sc) = scan_at(&root, opts.clone_opts());
        sc.scan_all(&mut tree);
        assert_eq!(tree.excluded_count, 1);
        assert!(tree.file_count == 3 && tree.symlink_count == 2);
        assert!(tree.nodes[0].asize < 25000);
        // one header line, files=3 symlinks=2, JSON symlink_count exact
        let mut ro = ReportOpts::default();
        ro.top = Some(5);
        ro.by_ext = true;
        ro.apparent = true;
        ro.scan_ms = 0;
        let mut jbuf = Vec::new();
        render_json(&tree, ro, &mut jbuf);
        let jtxt = bytes_str(&jbuf).unwrap();
        let mut pos: usize = 0;
        json::skip_value(&jbuf[..], &mut pos).unwrap();
        assert!(jtxt.contains(&format!("\"total_bytes\":{}", tree.nodes[0].asize)));
        assert!(jtxt.contains("\"file_count\":3,\"symlink_count\":2"));
        assert!(jtxt.contains("\"by_ext\":[") && jtxt.contains("\".bin\""));
        let mut h_app = Vec::new();
        render_human(&tree, ro, &mut h_app);
        let h_app_txt = bytes_str(&h_app).unwrap();
        assert!(h_app_txt.contains("(apparent; disk=") && !h_app_txt.contains("(apparent "));
        assert!(h_app_txt.contains("files=3 symlinks=2 dirs="));
        let mut ro_disk = ro;
        ro_disk.apparent = false;
        let mut h_disk = Vec::new();
        render_human(&tree, ro_disk, &mut h_disk);
        let h_disk_txt = bytes_str(&h_disk).unwrap();
        assert!(h_disk_txt.contains("(disk; apparent="));
        let mut rep = unwrap_sum(scan_summary_str(&root, opts, ro));
        rep.scan_ms = 0;
        let mut h_sum = Vec::new();
        render_human_summary(&rep, ro, &mut h_sum);
        assert_eq!(bytes_str(&h_sum).unwrap(), h_app_txt);
        ro.min_bytes = 5000;
        ro.nul_delim = true;
        let mut pbuf = Vec::new();
        render_paths(&tree, ro, &mut pbuf);
        assert!(!pbuf.is_empty() && pbuf[pbuf.len() - 1] == 0);
        let mut nbuf = Vec::new();
        export_ncdu_mem(&tree, 1700000000, &mut nbuf);
        let imp = import_ncdu(&nbuf[..]).unwrap();
        assert_eq!(imp.root_path, tree.root_path);
        assert!(
            imp.nodes[0].asize == tree.nodes[0].asize && imp.nodes[0].dsize == tree.nodes[0].dsize
        );
        assert!(
            imp.file_count == tree.file_count
                && imp.symlink_count == tree.symlink_count
                && imp.dir_count == tree.dir_count
        );
    };
}

#[test]
fn deterministic_slowprogress_stderr_emission_with_no_sleep_and_o_top_limit_file_names_compaction()
{
    let prog = SlowProgress::new(2, 1_000_000_000, 2_000_000_000, true);
    let mut path_b = Vec::new();
    path_b.extend_from_slice(b"/Users/demo/Library/Messages");
    let mut path_newer = Vec::new();
    path_newer.extend_from_slice(b"/Users/demo/fast");
    {
        prog.set_active(0, &path_b[..], 1_050_000_000);
        prog.set_active(1, &path_newer[..], 2_900_000_000);
    }
    prog.add_dir(4210, 0);
    let mut log0 = Vec::new();
    let took0 = prog.maybe_take_line(2_999_999_999, &mut log0);
    let mut log1 = Vec::new();
    let took1 = prog.maybe_take_line(3_100_000_000, &mut log1);
    let mut log2 = Vec::new();
    let took_early = prog.maybe_take_line(4_500_000_000, &mut log2);
    let took2 = prog.maybe_take_line(5_200_000_000, &mut log2);
    assert!(!took0 && log0.is_empty());
    assert!(
        took1
            && bytes_str(&log1).unwrap()
                == "hdu: still scanning /Users/demo/Library/Messages (2s, 4210 files)...\n"
    );
    assert!(!took_early && took2 && bytes_str(&log2).unwrap().contains("(4s, 4210 files)..."));
    // 400 increasing-size evictions into top_limit=4 keeps file_names slab compacted <= 1024 B!
    let mut top: Vec<SumTopFile> = Vec::new();
    let mut slab = NameSlab::new();
    let mut rels = TopRelPaths::new();
    for i in 1..401 {
        let mut nm = Vec::new();
        nm.extend_from_slice(
            format!("very_long_evicted_filename_padding_segment_number_{i}.bin").as_bytes(),
        );
        consider_worker_top_file(
            &mut top,
            &mut slab,
            &mut rels,
            4,
            true,
            0,
            i as u32,
            1,
            EntryKind::File,
            i * 100,
            i * 100,
            b"",
            &nm[..],
        );
    }
    assert!(top.len() == 4 && rels.spans.len() == 4);
    assert!(slab.bytes.len() <= 1024);
    assert_eq!(top[0].asize, 40000);
    assert!(
        slab.get(top[0].name_off, top[0].name_len)
            .contains("_400.bin")
    );
}

#[test]
fn audit_exclude_caches_leaves_the_cache_directory_and_its_tag_out_of_totals_and_listing() {
    {
        let root = fresh_dir("multichunk-cache").unwrap();
        let _later = Defer(|| remove_all(&root));
        let cache = format!("{root}/cache_dir");
        make_dir_all(&cache);
        for i in 0..900 {
            write_n(
                &format!("{cache}/cache_entry_with_long_filename_to_exceed_32k_chunk_{i}.dat"),
                100,
            )
            .unwrap();
        }
        let tag_txt = format!("{CACHEDIR_SIG}\n");
        let mut tag_bytes: Vec<u8> = Vec::new();
        for i in 0..tag_txt.len() {
            tag_bytes.push(tag_txt.as_bytes()[i]);
        }
        write_text(&format!("{cache}/CACHEDIR.TAG"), &tag_bytes);
        write_n(&format!("{root}/kept.bin"), 77).unwrap();
        let mut o1 = ScanOpts::default();
        o1.exclude_caches = true;
        let (mut t, mut sc) = scan_at(&root, o1.clone_opts());
        sc.scan_all(&mut t);
        // The directory carrying the tag is one excluded row; nothing inside it — the tag
        // included — is ever counted or listed, while its sibling still is.
        assert!(t.excluded_count == 1 && t.file_count == 1 && t.dir_count == 1);
        assert_eq!(t.nodes[0].asize, 77);
        let (mut t2, mut sc2) = scan_at(&root, ScanOpts::default());
        sc2.scan_all(&mut t2);
        assert!(t2.excluded_count == 0 && t2.file_count == 902 && t2.nodes[0].asize == 90121);
        let mut cache_tag: Vec<u8> = Vec::new();
        for i in 0..CACHEDIR_SIG.len() {
            cache_tag.push(CACHEDIR_SIG.as_bytes()[i]);
        }
        let mut ro = ReportOpts::default();
        ro.apparent = true;
        let rep = unwrap_sum(scan_summary_str(&root, o1, ro));
        assert!(rep.excluded_count == 1 && rep.file_count == 1 && rep.root_asize == 77);
        let mut pbuf = Vec::new();
        let mut pro = ReportOpts::default();
        pro.paths_only = true;
        pro.top = Some(100);
        render_paths_summary(&rep, pro, &mut pbuf);
        let paths = bytes_str(&pbuf).unwrap();
        assert!(
            !paths.contains("cache_dir")
                && !paths.contains("CACHEDIR.TAG")
                && paths.contains("kept.bin")
        );
    };
}

#[test]
fn empty_directory_and_deep_iterative_directory_depth_80_scan_cleanly() {
    {
        let empty = fresh_dir("empty").unwrap();
        let deep = fresh_dir("deep").unwrap();
        let _later = Defer(|| {
            remove_all(&empty);
            remove_all(&deep);
        });
        let (mut et, mut esc) = scan_at(&empty, ScanOpts::default());
        esc.scan_all(&mut et);
        assert!(et.file_count == 0 && et.dir_count == 1 && et.error_count == 0);
        let mut cur = deep.clone();
        for _i in 0..80 {
            cur = format!("{cur}/d");
        }
        make_dir_all(&cur);
        write_n(&format!("{cur}/leaf.dat"), 123).unwrap();
        let (mut dt, mut dsc) = scan_at(&deep, ScanOpts::default());
        dsc.scan_all(&mut dt);
        assert!(dt.file_count == 1 && dt.dir_count == 81 && dt.error_count == 0);
    };
}

#[test]
fn one_file_system_x_excludes_entries_with_st_dev_root_dev_and_maps_darwin_flags() {
    assert!(!is_other_fs(false, 2, 1) && !is_other_fs(true, 1, 1) && is_other_fs(true, 2, 1));
    assert_eq!(darwin_stat_extra_flags(0), 0);
    assert_eq!(darwin_stat_extra_flags(DARWIN_SF_DATALESS), FLAG_DATALESS);
    assert_eq!(
        darwin_stat_extra_flags(DARWIN_UF_COMPRESSED),
        FLAG_COMPRESSED
    );
    assert_eq!(
        darwin_stat_extra_flags(DARWIN_SF_DATALESS | DARWIN_UF_COMPRESSED),
        (FLAG_DATALESS | FLAG_COMPRESSED)
    );
    {
        let root = fresh_dir("onefs").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/sub"));
        write_n(&format!("{root}/a.bin"), 1024).unwrap();
        write_n(&format!("{root}/sub/b.bin"), 2048).unwrap();
        let dir = os::DirFd::open_dir_nofollow_bytes(root.as_bytes()).unwrap();

        let real_dev = sys::stat_dev(&dir.fstatat_bytes(b".", STAT_FLAGS).unwrap());
        let other_root = real_dev ^ 1;
        let mut opts = ScanOpts::default();
        opts.one_file_system = true;
        let mut ws = WorkerScratch::new();
        let mut sink = TreeSink::new(&opts.clone_opts());
        let mut rjob = root_job(&root, other_root, 0);
        let _ = walk_dir_into(
            &opts,
            &dir,
            &mut rjob,
            other_root,
            zero_own(other_root),
            &mut ws,
            &mut sink,
        );
        sink.end_dir(&rjob, 0, 0);
        assert_eq!(sink.entries.len(), 2);
        for i in 0..sink.entries.len() {
            let u = unpack_entry(sink.entries[i], &sink.extras[..]);
            assert!(matches!(u.exclude, ExcludeKind::OtherFs));
            assert!(u.dsize == 0 && u.asize == 0);
        }
        let (mut ft, mut fsc) = scan_at(&format!("{root}/a.bin"), ScanOpts::default());
        fsc.scan_all(&mut ft);
        assert!(
            ft.file_count == 1
                && ft.symlink_count == 0
                && ft.dir_count == 0
                && ft.nodes[0].asize == 1024
        );
        run_ln(&["-s", &format!("{root}/sub"), &format!("{root}/root_sym")]).unwrap();
        let (mut st_tree, mut ssc) = scan_at(&format!("{root}/root_sym"), ScanOpts::default());
        ssc.scan_all(&mut st_tree);
        assert!(
            matches!(st_tree.kind_of(ROOT_ID), EntryKind::Symlink)
                && st_tree.file_count == 0
                && st_tree.symlink_count == 1
                && st_tree.dir_count == 0
        );
    };
}

#[test]
fn cli_j_threads_and_parallel_multi_worker_dirfd_scan_parity_hardlinks_cachedir_tag_permission_denied_subdir()
 {
    assert_eq!(parse_args(&["-j", "4", "sub"]).unwrap().scan.threads, 4);
    assert_eq!(parse_args(&["--threads", "1"]).unwrap().scan.threads, 1);
    assert_eq!(parse_args(&["-j", "0"]).unwrap().scan.threads, 0);
    {
        assert_eq!(heme_walk::compute_fd_plan(1).workers, 1);
        assert!(heme_walk::compute_fd_plan(64).workers <= heme_walk::MAX_WORKERS);
    };
    {
        let root = fresh_dir("par-parity").unwrap();
        let denied = format!("{root}/denied");
        let _later = Defer(|| {
            let _ = run_cmd_ok("chmod", &["755", &denied]);
            remove_all(&root);
        });
        make_dir_all(&format!("{root}/a/deep"));
        make_dir_all(&format!("{root}/b"));
        make_dir_all(&format!("{root}/cached"));
        make_dir_all(&denied);
        write_n(&format!("{root}/a/deep/data.bin"), 6000).unwrap();
        write_n(&format!("{root}/b/small.txt"), 250).unwrap();
        make_hardlink(
            &format!("{root}/a/deep/data.bin"),
            &format!("{root}/b/data_hl.bin"),
        )
        .unwrap();
        run_ln(&[
            "-s",
            "/nonexistent-par-sym-target",
            &format!("{root}/b/dangling"),
        ])
        .unwrap();
        let tag_txt = format!("{CACHEDIR_SIG}\n");
        let mut tag_bytes: Vec<u8> = Vec::new();
        for i in 0..tag_txt.len() {
            tag_bytes.push(tag_txt.as_bytes()[i]);
        }
        write_text(&format!("{root}/cached/CACHEDIR.TAG"), &tag_bytes);
        write_n(&format!("{root}/cached/ignored_blob.bin"), 16384).unwrap();
        write_n(&format!("{denied}/secret.bin"), 4096).unwrap();
        run_cmd_ok("chmod", &["000", &denied]).unwrap();
        let o1 = ScanOpts {
            one_file_system: false,
            exclude_caches: true,
            exclude_kernfs: false,
            threads: 1,
            excludes: Vec::new(),
            force_dt_unknown: false,
            show_progress: false,
            kern_dev: None,
            count_links: false,
            deref: false,
            deref_args: false,
            track_inodes: false,
            stat_workers: 1,
        };
        let (mut t1, mut sc1) = scan_at(&root, o1);
        sc1.scan_all(&mut t1);
        let o8 = ScanOpts {
            one_file_system: false,
            exclude_caches: true,
            exclude_kernfs: false,
            threads: 8,
            excludes: Vec::new(),
            force_dt_unknown: false,
            show_progress: false,
            kern_dev: None,
            count_links: false,
            deref: false,
            deref_args: false,
            track_inodes: false,
            stat_workers: 1,
        };
        let (mut t8, mut sc8) = scan_at(&root, o8);
        sc8.scan_all(&mut t8);
        assert!(t1.nodes[0].dsize == t8.nodes[0].dsize && t1.nodes[0].asize == t8.nodes[0].asize);
        // The cache directory is the one excluded row, and its tag is never seen at all.
        assert!(t1.file_count == 3 && t1.symlink_count == 1 && t1.dir_count == 5);
        assert!(
            t1.file_count == t8.file_count
                && t1.symlink_count == t8.symlink_count
                && t1.dir_count == t8.dir_count
        );
        assert!(t1.error_count == 1 && t8.error_count == 1);
        assert!(t1.excluded_count == 1 && t8.excluded_count == 1);
        assert_eq!(t8.nodes[0].asize, 6277);
    };
}

#[test]
fn non_utf_8_filenames_and_directories_scan_report_and_delete_node_safe_cleanly() {
    {
        let root = fresh_dir("non-utf8").unwrap();
        let _later = Defer(|| remove_all(&root));
        {
            let rdir = os::DirFd::open_dir_nofollow_bytes(root.as_bytes()).unwrap();

            let mut bad_dir = Vec::new();
            bad_dir.extend_from_slice(b"dir_");
            bad_dir.push(0xFF);
            bad_dir.push(0x80);
            let mk_ok = match (|| -> Result<bool, os::Errno> {
                rdir.mkdir_at_bytes(&bad_dir[..], 493)?;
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
            if !mk_ok {
                return;
            }
            let sdir = rdir.open_dir_at_nofollow_bytes(&bad_dir[..]).unwrap();

            let mut bad_file = Vec::new();
            bad_file.extend_from_slice(b"file_");
            bad_file.push(0xFE);
            bad_file.extend_from_slice(b".bin");
            let ffd = sdir
                .open_at_bytes(
                    &bad_file[..],
                    libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                    0o644,
                )
                .unwrap();

            let payload = vec![90; 3333];
            sys::Fs::write_all(&ffd, &payload).unwrap();
        }
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        assert!(
            t.error_count == 0 && t.file_count == 1 && t.dir_count == 2 && t.nodes[0].asize == 3333
        );
        let mut ro = ReportOpts::default();
        ro.apparent = true;
        ro.by_ext = true;
        let rep = unwrap_sum(scan_summary_str(&root, ScanOpts::default(), ro));
        assert!(rep.error_count == 0 && rep.file_count == 1 && rep.dir_count == 2);
        assert!(rep.root_asize == 3333 && rep.root_dsize == t.nodes[0].dsize);
        let mut j_tree = Vec::new();
        let mut j_sum = Vec::new();
        render_json(&t, ro, &mut j_tree);
        render_json_summary(&rep, ro, &mut j_sum);
        assert_eq!(bytes_str(&j_tree).unwrap(), bytes_str(&j_sum).unwrap());
        assert!(delete_ok(&t, t.children[0]));
        let (mut t2, mut sc2) = scan_at(&root, ScanOpts::default());
        sc2.scan_all(&mut t2);
        assert!(t2.file_count == 0 && t2.dir_count == 1);
    };
}

#[test]
fn t_250_deep_path_max_5500_byte_path_scans_and_deletes_cleanly_via_descriptor_relative_dirfd() {
    {
        let root = fresh_dir("pathmax-250").unwrap();
        let _later = Defer(|| remove_all(&root));
        let seg = "segment_twenty_two_chr".to_string();
        let mut seg_b = Vec::new();
        seg_b.extend_from_slice(seg.as_bytes());
        {
            let rdir = os::DirFd::open_dir_nofollow_bytes(root.as_bytes()).unwrap();
            let leaf_dir = {
                let mut cur = rdir;
                let mut depth = 0;
                loop {
                    if depth == 250 {
                        break cur;
                    }
                    let next = match (|| -> Result<os::DirFd, os::Errno> {
                        {
                            cur.mkdir_at_bytes(&seg_b[..], 493)?;
                            cur.open_dir_at_nofollow_bytes(&seg_b[..])
                        }
                    })() {
                        Ok(v) => v,
                        Err(os::Errno { code }) => {
                            panic!("errno {code}");
                        }
                    };
                    (cur, depth) = (next, depth + 1);
                    continue;
                }
            };

            let mut lf_name = Vec::new();
            lf_name.extend_from_slice(b"deep_leaf.bin");
            let ffd = leaf_dir
                .open_at_bytes(
                    &lf_name[..],
                    libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                    0o644,
                )
                .unwrap();

            let data = vec![66; 7777];
            sys::Fs::write_all(&ffd, &data).unwrap();
        }
        let mut full_raw = Vec::with_capacity(6000);
        full_raw.extend_from_slice(root.as_bytes());
        for _d in 0..250 {
            full_raw.push(b'/');
            full_raw.extend_from_slice(seg.as_bytes());
        }
        assert!(full_raw.len() > 5500);
        let _chk_fd = os::DirFd::open_path_bytes(&full_raw[..], false).unwrap();
        let rep = unwrap_sum(scan_summary_str(
            &root,
            ScanOpts::default(),
            ReportOpts::default(),
        ));
        assert!(
            rep.error_count == 0
                && rep.file_count == 1
                && rep.dir_count == 251
                && rep.root_asize == 7777
        );
        let (mut t, mut sc) = scan_at(&root, ScanOpts::default());
        sc.scan_all(&mut t);
        assert!(
            t.error_count == 0
                && t.file_count == 1
                && t.dir_count == 251
                && t.nodes[0].asize == 7777
        );
        assert!(delete_ok(&t, t.children[0]));
    };
}

#[test]
fn trailing_slash_root_symlink_traverses_target_while_non_slash_root_stats_symlink_itself() {
    {
        let target = fresh_dir("sym-target").unwrap();
        let link_holder = fresh_dir("sym-holder").unwrap();
        let _later = Defer(|| {
            remove_all(&target);
            remove_all(&link_holder);
        });
        make_dir_all(&format!("{target}/inner"));
        write_n(&format!("{target}/inner/payload.bin"), 6144).unwrap();
        let sym_path = format!("{link_holder}/sym_dir");
        run_ln(&["-s", &target, &sym_path]).unwrap();
        // Without trailing slash: stats symlink itself (0 dirs, 0 regular files, 1 symlink).
        let (mut t_no, mut sc_no) = scan_at(&sym_path, ScanOpts::default());
        sc_no.scan_all(&mut t_no);
        assert!(
            matches!(t_no.kind_of(ROOT_ID), EntryKind::Symlink)
                && t_no.dir_count == 0
                && t_no.file_count == 0
                && t_no.symlink_count == 1
        );
        let rep_no = unwrap_sum(scan_summary_str(
            &sym_path,
            ScanOpts::default(),
            ReportOpts::default(),
        ));
        assert!(rep_no.dir_count == 0 && rep_no.file_count == 0 && rep_no.symlink_count == 1);
        // With trailing slash (`sym_dir/`): traverses target directory matching POSIX `du sym_dir/`.
        let (mut t_sl, mut sc_sl) = scan_at(&format!("{sym_path}/"), ScanOpts::default());
        sc_sl.scan_all(&mut t_sl);
        assert!(
            matches!(t_sl.kind_of(ROOT_ID), EntryKind::Dir)
                && t_sl.dir_count == 2
                && t_sl.file_count == 1
                && t_sl.symlink_count == 0
        );
        assert_eq!(t_sl.nodes[0].asize, 6144);
        let rep_sl = unwrap_sum(scan_summary_str(
            &format!("{sym_path}/"),
            ScanOpts::default(),
            ReportOpts::default(),
        ));
        assert!(
            rep_sl.dir_count == 2
                && rep_sl.file_count == 1
                && rep_sl.symlink_count == 0
                && rep_sl.root_asize == 6144
        );
    };
}

#[test]
fn dt_unknown_dtype_0_evaluates_e_exclusion_globs_after_statx_fstatat_in_both_tree_and_summary() {
    {
        let root = fresh_dir("dt-unknown").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/skip_dir"));
        make_dir_all(&format!("{root}/keep_dir"));
        write_n(&format!("{root}/skip_dir/huge.bin"), 20000).unwrap();
        write_n(&format!("{root}/keep_dir/drop.skip"), 10000).unwrap();
        write_n(&format!("{root}/keep_dir/keep.dat"), 1234).unwrap();
        let mut opts1 = ScanOpts::default();
        opts1.force_dt_unknown = true;
        opts1.excludes.push(heme_walk::Glob::parse("skip_dir/"));
        opts1.excludes.push(heme_walk::Glob::parse("*.skip"));
        let (mut t, mut sc) = scan_at(&root, opts1.clone_opts());
        sc.scan_all(&mut t);
        assert!(
            t.excluded_count == 2
                && t.file_count == 1
                && t.dir_count == 2
                && t.nodes[0].asize == 1234
        );
        let rep = unwrap_sum(scan_summary_str(&root, opts1, ReportOpts::default()));
        assert!(
            rep.excluded_count == 2
                && rep.file_count == 1
                && rep.dir_count == 2
                && rep.root_asize == 1234
        );
    };
}

#[test]
fn eacces_subdirectory_records_stderr_diagnostic_and_returns_exit_code_1_kernfs_magic_matches() {
    assert!(os::is_linux_kernfs_magic(0x9fa0) && os::is_linux_kernfs_magic(0x62656572));
    assert!(!os::is_linux_kernfs_magic(0xef53) && !os::is_linux_kernfs_magic(0x01021994));
    {
        let root = fresh_dir("eacces-exit1").unwrap();
        let locked = format!("{root}/locked");
        let _later = Defer(|| {
            let _ = run_cmd_ok("chmod", &["755", &locked]);
            remove_all(&root);
        });
        make_dir_all(&locked);
        write_n(&format!("{root}/ok.txt"), 500).unwrap();
        write_n(&format!("{locked}/hidden.txt"), 4000).unwrap();
        run_cmd_ok("chmod", &["000", &locked]).unwrap();
        let code_stream = run_words(&["--json", &root]).unwrap();
        let code_tree = run_words(&["--tree", &root]).unwrap();
        let is_root_uid = exists(&format!("{locked}/hidden.txt"));
        if !is_root_uid {
            assert!(code_stream == 1 && code_tree == 1);
            let rep_e = unwrap_sum(scan_summary_str(
                &root,
                ScanOpts::default(),
                ReportOpts::default(),
            ));
            assert!(rep_e.error_count == 1 && rep_e.diag_errors.len() == 1);
            assert!(rep_e.diag_errors[0].code == os::EACCES && rep_e.diag_errors[0].path == locked);
        }
    };
}

/// Starts a scan of a UTF-8 path (the CLI and TUI start from raw argv bytes).
pub(crate) fn scan_at(root_path: &str, opts: ScanOpts) -> (Tree, Scanner) {
    let mut rb = Vec::with_capacity(root_path.len());
    rb.extend_from_slice(root_path.as_bytes());
    Scanner::start_bytes(&rb[..], opts)
}

/// Removes `base/leaf` by its raw bytes, for a leaf a `str` path cannot name.
pub(crate) fn remove_raw_leaf(base: &str, leaf: &[u8]) -> Result<(), os::Errno> {
    let bd = os::DirFd::open_dir_nofollow_bytes(base.as_bytes())?;

    bd.remove_tree_at_bytes(leaf)?;
    Ok(())
}

#[test]
fn p1_3_exclude_kernfs_skips_dev_on_linux_and_macos_without_skipping_user_dirs_named_dev() {
    {
        assert!(
            is_exact_dev_bytes(b"/dev")
                && is_exact_dev_bytes(b"/dev/")
                && is_exact_dev_bytes(b"///dev//")
        );
        assert!(
            !is_exact_dev_bytes(b"/dev/null")
                && !is_exact_dev_bytes(b"/tmp/dev")
                && !is_exact_dev_bytes(b"dev")
                && !is_exact_dev_bytes(b"/")
        );
    }
    {
        let mut kopts = ScanOpts::default();
        kopts.exclude_kernfs = true;
        if os::target_os() < 2 {
            let krep = unwrap_sum(scan_summary_str(
                "/dev",
                kopts.clone_opts(),
                ReportOpts::default(),
            ));
            assert!(
                krep.excluded_count == 1
                    && krep.file_count == 0
                    && krep.error_count == 0
                    && krep.root_dsize == 0
                    && krep.root_asize == 0
            );
            let (mut kt, mut ksc) = scan_at("/dev", kopts.clone_opts());
            ksc.scan_all(&mut kt);
            assert!(
                kt.excluded_count == 1
                    && kt.file_count == 0
                    && kt.error_count == 0
                    && kt.nodes[0].dsize == 0
            );
        }
        let root = fresh_dir("user-dev-dir").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/dev"));
        write_n(&format!("{root}/dev/keep.bin"), 1234).unwrap();
        let urep = unwrap_sum(scan_summary_str(&root, kopts, ReportOpts::default()));
        assert!(urep.excluded_count == 0 && urep.file_count == 1 && urep.root_asize == 1234);
    };
}

pub(crate) fn bytes_contains_str(hay: &[u8], needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    if hay.len() < needle.len() {
        return false;
    }
    let limit = hay.len() - needle.len() + 1;
    for i in 0..limit {
        let mut ok = true;
        for k in 0..needle.len() {
            if hay[i + k] != needle.as_bytes()[k] {
                ok = false;
                break;
            }
        }
        if ok {
            return true;
        }
    }
    false
}

#[derive()]
pub(crate) struct DepthStallHook {
    pub(crate) needle: String,
    pub(crate) stall_ns: usize,
    pub(crate) max_stalls: usize,
    pub(crate) entered: AtomicUsize,
    pub(crate) release: sync::WaitFlag,
}

impl OpenHook for DepthStallHook {
    fn before_open(&self, path: &[u8]) {
        if bytes_contains_str(path, &self.needle) {
            let prev: usize = self.entered.fetch_add(1, AtomicOrdering::AcqRel);
            if self.max_stalls == 0 || prev < self.max_stalls {
                let _ = self.release.wait_timeout(self.stall_ns);
            }
        }
    }
}

#[derive()]
pub(crate) struct SiblingReleaseHook {
    pub(crate) stuck_name: String,
    pub(crate) healthy_name: String,
    pub(crate) stuck_entered: sync::WaitFlag,
    pub(crate) healthy_opened: sync::WaitFlag,
    pub(crate) unblocked: AtomicU32,
}

impl OpenHook for SiblingReleaseHook {
    fn before_open(&self, path: &[u8]) {
        if bytes_contains_str(path, &self.stuck_name) {
            self.stuck_entered.notify_all();
            if self.healthy_opened.wait_timeout(4_000_000_000) {
                let _ = self.unblocked.fetch_add(1, AtomicOrdering::AcqRel);
            }
        } else if bytes_contains_str(path, &self.healthy_name) {
            self.healthy_opened.notify_all();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CaptureProgressSink {
    pub(crate) t0: usize,
    pub(crate) lines: Vec<String>,
    pub(crate) deltas: Vec<usize>,
}

impl ProgressSink for CaptureProgressSink {
    fn emit_line(&mut self, msg: &[u8], fired_ns: usize) {
        let mut b = Vec::with_capacity(msg.len());
        b.extend_from_slice(msg);
        self.lines.push(bytes_to_str_lossy(&b, 0, b.len()));
        self.deltas.push(fired_ns.saturating_sub(self.t0));
    }
}

pub(crate) fn capture_progress(t0: usize) -> ProgressOut<CaptureProgressSink> {
    ProgressOut::Sink {
        sink: CaptureProgressSink {
            t0,
            lines: Vec::new(),
            deltas: Vec::new(),
        },
    }
}

pub(crate) fn unwrap_progress(out: ProgressOut<CaptureProgressSink>) -> CaptureProgressSink {
    match out {
        ProgressOut::Sink { sink } => sink,
        ProgressOut::Stderr => CaptureProgressSink {
            t0: 0,
            lines: Vec::new(),
            deltas: Vec::new(),
        },
    }
}

#[test]
fn phase_1_compute_fd_plan_reserved_enforces_cli_reserve_4_and_tui_reserve_7_nofile_17_caps() {
    let cli = heme_walk::compute_fd_plan_for_reserved(0, 16, 17, CLI_FD_RESERVE);
    assert!(cli.workers == 6 && cli.pin_budget == 0 && (3 + cli.workers * 2) <= 17);
    let tui = heme_walk::compute_fd_plan_for_reserved(0, 16, 17, TUI_FD_RESERVE);
    assert!(tui.workers == 5 && tui.pin_budget == 0 && (6 + tui.workers * 2) <= 17);
}

#[test]
fn phase_1_cachedir_tag_stat_ok_rejects_darwin_sf_dataless_and_verify_cachedir_tag_rejects_symlink()
{
    let reg_mode: u16 = 0x81A4;
    assert!(cachedir_tag_stat_ok(reg_mode, 0, 0));
    assert!(cachedir_tag_stat_ok(reg_mode, 0, 1));
    assert!(cachedir_tag_stat_ok(reg_mode, 0, 2));
    assert!(cachedir_tag_stat_ok(reg_mode, DARWIN_SF_DATALESS, 0));
    assert!(!cachedir_tag_stat_ok(reg_mode, DARWIN_SF_DATALESS, 1));
    assert!(cachedir_tag_stat_ok(reg_mode, DARWIN_SF_DATALESS, 2));
    assert!(!cachedir_tag_stat_ok(0xA1FF, 0, 1));
    {
        let root = fresh_dir("cachedir-sym").unwrap();
        let _later = Defer(|| remove_all(&root));
        if os::target_os() < 2 {
            make_dir_all(&format!("{root}/target_dir"));
            write_text(
                &format!("{root}/real.tag"),
                format!("{CACHEDIR_SIG}\n# comment\n").as_bytes(),
            );
            run_ln(&[
                "-s",
                &format!("{root}/real.tag"),
                &format!("{root}/target_dir/CACHEDIR.TAG"),
            ])
            .unwrap();
            let dir = os::DirFd::open_dir_nofollow_bytes(format!("{root}/target_dir").as_bytes())
                .unwrap();

            assert!(!verify_cachedir_tag(&dir));
        }
        make_dir_all(&format!("{root}/real_cache"));
        write_text(
            &format!("{root}/real_cache/CACHEDIR.TAG"),
            format!("{CACHEDIR_SIG}\n").as_bytes(),
        );
        let rdir =
            os::DirFd::open_dir_nofollow_bytes(format!("{root}/real_cache").as_bytes()).unwrap();

        assert!(verify_cachedir_tag(&rdir));
    };
}

#[test]
fn phase_1_sibling_first_dispatch_children_never_strands_healthy_sibling_when_worker_stalls_in_openat()
 {
    within_time(|limits| {
        let root = fresh_dir("sibling-strand").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/sub/stuck_child"));
        make_dir_all(&format!("{root}/sub/healthy_child"));
        write_n(&format!("{root}/sub/stuck_child/a.bin"), 1024).unwrap();
        write_n(&format!("{root}/sub/healthy_child/b.bin"), 2048).unwrap();
        let hook = SiblingReleaseHook {
            stuck_name: "stuck_child".to_string(),
            healthy_name: "healthy_child".to_string(),
            stuck_entered: sync::WaitFlag::new(),
            healthy_opened: sync::WaitFlag::new(),
            unblocked: AtomicU32::new(0),
        };
        let mut opts = ScanOpts::default();
        opts.threads = 2;
        opts.show_progress = true;
        let mut rb = Vec::new();
        rb.extend_from_slice(root.as_bytes());
        let t0 = now_ns();
        let mut ps = capture_progress(t0);
        let raw_rep = scan_summary_with_hooks(
            &rb[..],
            opts,
            ReportOpts::default(),
            SLOW_SCAN_INTERVAL_NS,
            &hook,
            &mut ps,
        );
        let rep = unwrap_sum(raw_rep);
        let elapsed_ns = now_ns() - t0;
        let SiblingReleaseHook {
            stuck_entered: _,
            healthy_opened: _,
            unblocked,
            ..
        } = hook;
        let ok = unblocked.into_inner();
        assert!(ok == 1 && rep.file_count == 2);
        limits.at_most("scan", elapsed_ns, 2_000_000_000);
    });
}

#[test]
fn phase_1_all_14_workers_stalled_at_depth_6_emit_exact_deep_path_2s_heartbeat_on_schedule() {
    within_time(|limits| {
        let root = fresh_dir("stall-14w").unwrap();
        let _later = Defer(|| remove_all(&root));
        for i in 0..14 {
            make_dir_all(&format!("{root}/w{i}/l2/l3/l4/l5/deep_stall_{i}"));
            write_n(&format!("{root}/w{i}/l2/l3/l4/l5/deep_stall_{i}/f.bin"), 64).unwrap();
        }
        let hook = DepthStallHook {
            needle: "deep_stall_".to_string(),
            stall_ns: 2_300_000_000,
            max_stalls: 0,
            entered: AtomicUsize::new(0),
            release: sync::WaitFlag::new(),
        };
        let mut opts = ScanOpts::default();
        opts.threads = 14;
        opts.show_progress = true;
        let mut rb = Vec::new();
        rb.extend_from_slice(root.as_bytes());
        let t0 = now_ns();
        let mut ps_out = capture_progress(t0);
        let raw_rep = scan_summary_with_hooks(
            &rb[..],
            opts,
            ReportOpts::default(),
            SLOW_SCAN_INTERVAL_NS,
            &hook,
            &mut ps_out,
        );
        let ps = unwrap_progress(ps_out);
        let rep = unwrap_sum(raw_rep);
        let DepthStallHook { entered, .. } = hook;
        let got_entered = entered.into_inner();
        assert!(rep.file_count == 14 && got_entered == 14);
        assert!(!ps.lines.is_empty());
        assert!(ps.lines[0].contains("hdu: still scanning "));
        assert!(ps.lines[0].contains("/l2/l3/l4/l5/deep_stall_"));
        assert!(ps.lines[0].contains("(2s, "));
        assert!(ps.deltas[0] >= 2_000_000_000);
        limits.at_most("first heartbeat", ps.deltas[0], 2_250_000_000);
    });
}

#[test]
fn phase_1_j_1_single_worker_stall_at_depth_6_emits_exact_deep_path_2s_heartbeat_works_on_1_core() {
    within_time(|limits| {
        let root = fresh_dir("stall-1w").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/d1/d2/d3/d4/d5/deep_tcc_target"));
        write_n(&format!("{root}/d1/d2/d3/d4/d5/deep_tcc_target/x.bin"), 128).unwrap();
        let hook = DepthStallHook {
            needle: "deep_tcc_target".to_string(),
            stall_ns: 2_300_000_000,
            max_stalls: 0,
            entered: AtomicUsize::new(0),
            release: sync::WaitFlag::new(),
        };
        let mut opts = ScanOpts::default();
        opts.threads = 1;
        opts.show_progress = true;
        let mut rb = Vec::new();
        rb.extend_from_slice(root.as_bytes());
        let t0 = now_ns();
        let mut ps_out = capture_progress(t0);
        let raw_rep = scan_summary_with_hooks(
            &rb[..],
            opts,
            ReportOpts::default(),
            SLOW_SCAN_INTERVAL_NS,
            &hook,
            &mut ps_out,
        );
        let ps = unwrap_progress(ps_out);
        let rep = unwrap_sum(raw_rep);
        let DepthStallHook { entered, .. } = hook;
        let got_entered = entered.into_inner();
        assert!(rep.file_count == 1 && got_entered == 1);
        assert!(!ps.lines.is_empty());
        assert!(ps.lines[0].contains(&format!(
            "hdu: still scanning {root}/d1/d2/d3/d4/d5/deep_tcc_target (2s, "
        )));
        assert!(ps.deltas[0] >= 2_000_000_000);
        limits.at_most("first heartbeat", ps.deltas[0], 2_250_000_000);
    });
}

#[test]
fn phase_1_probe_root_bytes_stall_emits_root_path_heartbeat_in_both_streaming_summary_and_tree_modes()
 {
    within_time(|limits| {
        let root = fresh_dir("stall-root-probe").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/one.bin"), 32).unwrap();
        let mut rb = Vec::new();
        rb.extend_from_slice(root.as_bytes());
        let hook1 = DepthStallHook {
            needle: "stall-root-probe".to_string(),
            stall_ns: 2_300_000_000,
            max_stalls: 1,
            entered: AtomicUsize::new(0),
            release: sync::WaitFlag::new(),
        };
        let mut o1 = ScanOpts::default();
        o1.threads = 1;
        o1.show_progress = true;
        let t0 = now_ns();
        let mut ps1_out = capture_progress(t0);
        let raw_rep = scan_summary_with_hooks(
            &rb[..],
            o1,
            ReportOpts::default(),
            SLOW_SCAN_INTERVAL_NS,
            &hook1,
            &mut ps1_out,
        );
        let ps1 = unwrap_progress(ps1_out);
        let rep = unwrap_sum(raw_rep);
        let DepthStallHook {
            entered: e1,
            release: _r1,
            ..
        } = hook1;
        let _ = e1.into_inner();
        assert!(rep.file_count == 1 && !ps1.lines.is_empty());
        assert!(ps1.lines[0].contains(&format!("hdu: still scanning {root} (2s, 0 files)...")));
        assert!(ps1.deltas[0] >= 2_000_000_000);
        // Full-tree path (e.g. --tree / -o out.json) with 120 ms interval covers root probe too.
        let hook2 = DepthStallHook {
            needle: "stall-root-probe".to_string(),
            stall_ns: 220_000_000,
            max_stalls: 1,
            entered: AtomicUsize::new(0),
            release: sync::WaitFlag::new(),
        };
        let mut o2 = ScanOpts::default();
        o2.threads = 1;
        o2.show_progress = true;
        let mut ps2_out = capture_progress(now_ns());
        let (tr, _sc) = scan_tree_bytes_with_hooks(&rb[..], o2, 120_000_000, &hook2, &mut ps2_out);
        let ps2 = unwrap_progress(ps2_out);
        let DepthStallHook {
            entered: e2,
            release: _r2,
            ..
        } = hook2;
        let _ = e2.into_inner();
        assert!(tr.file_count == 1 && !ps2.lines.is_empty());
        assert!(ps2.lines[0].contains(&format!("hdu: still scanning {root} (")));
        limits.at_most("first heartbeat", ps1.deltas[0], 2_250_000_000);
    });
}

#[test]
fn phase_1_fast_tty_scan_wakes_in_2_ms_with_0_progress_lines_no_20_ms_pause_us_tail() {
    within_time(|limits| {
        let root = fresh_dir("fast-tty-wake").unwrap();
        let _later = Defer(|| remove_all(&root));
        for i in 0..8 {
            make_dir_all(&format!("{root}/d{i}"));
            write_n(&format!("{root}/d{i}/f.bin"), 64).unwrap();
        }
        let mut rb = Vec::new();
        rb.extend_from_slice(root.as_bytes());
        let mut ow = ScanOpts::default();
        ow.show_progress = true;
        ow.threads = 4;
        let mut psw = capture_progress(now_ns());
        let warm_raw = scan_summary_with_hooks(
            &rb[..],
            ow,
            ReportOpts::default(),
            SLOW_SCAN_INTERVAL_NS,
            &NoOpenHook {},
            &mut psw,
        );
        let _ = unwrap_sum(warm_raw);
        let mut emitted: usize = 0;
        let mut min_ns: usize = 0xFFFF_FFFF_FFFF_FFFF;
        for _ in 0..5 {
            let mut o = ScanOpts::default();
            o.show_progress = true;
            o.threads = 4;
            let t0 = now_ns();
            let mut ps_out = capture_progress(t0);
            let raw_r = scan_summary_with_hooks(
                &rb[..],
                o,
                ReportOpts::default(),
                SLOW_SCAN_INTERVAL_NS,
                &NoOpenHook {},
                &mut ps_out,
            );
            let ps = unwrap_progress(ps_out);
            let dt = now_ns() - t0;
            let rep = unwrap_sum(raw_r);
            assert_eq!(rep.file_count, 8);
            emitted += ps.lines.len();
            if dt < min_ns {
                min_ns = dt;
            }
        }
        assert_eq!(emitted, 0);
        limits.at_most("fastest scan", min_ns, 2_000_000);
    });
}

#[test]
fn phase_1_std_tasks_run_workers_runs_worker_0_on_caller_thread_and_forks_1_n_concurrently_under_pooltasks()
 {
    {
        let caller_tid = thread::current().id();
        let entered = AtomicU32::new(0);
        let go = sync::WaitFlag::new();
        let outs = run_workers(4, |wi: usize| {
            let n = entered.fetch_add(1, AtomicOrdering::AcqRel) + 1;
            if n == 4 {
                go.notify_all();
            }
            let woke = go.wait_timeout(2_000_000_000);
            (wi * 10 + 1, woke, thread::current().id())
        });
        let got = entered.into_inner();
        assert!(got == 4 && outs.len() == 4);
        assert!(outs[0].0 == 1 && outs[1].0 == 11 && outs[2].0 == 21 && outs[3].0 == 31);
        assert!(outs[0].1 && outs[1].1 && outs[2].1 && outs[3].1);
        assert_eq!(outs[0].2, caller_tid);
    };
}

#[test]
fn t_32_worker_slowprogress_slots_and_18_thread_bulk_vs_cursor_differential_parity_peeled_chains_hardlinks_caches_excludes()
 {
    let prog = SlowProgress::new(32, 1_000_000_000, 2_000_000_000, true);
    prog.set_active(17, b"/cellar/llvm", 1_500_000_000);
    prog.set_active(31, b"/cellar/oldest_slot31", 1_100_000_000);
    let mut chosen = Vec::new();
    let best: Option<usize> = prog.oldest_active(&mut chosen);
    assert!(
        best == Some(1_100_000_000)
            && bytes_to_str_lossy(&chosen, 0, chosen.len()) == "/cellar/oldest_slot31"
    );
    {
        let root = fresh_dir("bulk-cursor-parity").unwrap();
        let _later = Defer(|| remove_all(&root));
        // Flat leaf-only root exercises 0-fork root-peel completion.
        let flat = format!("{root}/flat_only");
        make_dir_all(&flat);
        write_n(&format!("{flat}/x.bin"), 4096).unwrap();
        write_n(&format!("{flat}/y.txt"), 777).unwrap();
        let mut flat_o18 = ScanOpts::default();
        flat_o18.threads = 18;
        let flat_rep = unwrap_sum(scan_summary_str(&flat, flat_o18, ReportOpts::default()));
        assert!(flat_rep.file_count == 2 && flat_rep.dir_count == 1 && flat_rep.root_asize == 4873);
        // Single-child wrapper chain a -> b -> fanout exercises multi-hop peel_root_chain_into + 18-worker fanout.
        let chain = format!("{root}/wrap_a/wrap_b");
        for i in 0..12 {
            make_dir_all(&format!("{chain}/pkg_{i}/sub"));
            write_n(&format!("{chain}/pkg_{i}/lib.a"), 2048 + i * 137).unwrap();
            write_n(&format!("{chain}/pkg_{i}/sub/drop.skip"), 8192).unwrap();
        }
        make_hardlink(
            &format!("{chain}/pkg_0/lib.a"),
            &format!("{chain}/pkg_1/lib_hl.a"),
        )
        .unwrap();
        run_ln(&["-s", "lib.a", &format!("{chain}/pkg_2/sym.a")]).unwrap();
        make_dir_all(&format!("{chain}/cached_dir"));
        write_text(
            &format!("{chain}/cached_dir/CACHEDIR.TAG"),
            format!("{CACHEDIR_SIG}\n").as_bytes(),
        );
        write_n(&format!("{chain}/cached_dir/ignored_blob.bin"), 65536).unwrap();
        let wrap_root = format!("{root}/wrap_a");
        let o_bulk = ScanOpts {
            one_file_system: true,
            exclude_caches: true,
            exclude_kernfs: false,
            threads: 18,
            excludes: vec![heme_walk::Glob::parse("*.skip")],
            force_dt_unknown: false,
            show_progress: false,
            kern_dev: None,
            count_links: false,
            deref: false,
            deref_args: false,
            track_inodes: false,
            stat_workers: 1,
        };
        let mut o_curs = o_bulk.clone_opts();
        o_curs.force_dt_unknown = true;
        o_curs.threads = 1;
        let mut ro = ReportOpts::default();
        ro.by_ext = true;
        let sum_bulk = unwrap_sum(scan_summary_str(&wrap_root, o_bulk.clone_opts(), ro));
        let sum_curs = unwrap_sum(scan_summary_str(&wrap_root, o_curs.clone_opts(), ro));
        assert!(
            sum_bulk.root_dsize == sum_curs.root_dsize
                && sum_bulk.root_asize == sum_curs.root_asize
        );
        assert!(
            sum_bulk.file_count == sum_curs.file_count && sum_bulk.dir_count == sum_curs.dir_count
        );
        assert!(
            sum_bulk.symlink_count == sum_curs.symlink_count
                && sum_bulk.excluded_count == sum_curs.excluded_count
        );
        assert_eq!(sum_bulk.exts.len(), sum_curs.exts.len());
        let (mut tb, mut scb) = scan_at(&wrap_root, o_bulk);
        scb.scan_all(&mut tb);
        let (mut tc, mut scc) = scan_at(&wrap_root, o_curs);
        scc.scan_all(&mut tc);
        assert!(tb.nodes[0].dsize == tc.nodes[0].dsize && tb.nodes[0].asize == tc.nodes[0].asize);
        assert!(
            tb.file_count == tc.file_count
                && tb.dir_count == tc.dir_count
                && tb.symlink_count == tc.symlink_count
                && tb.excluded_count == tc.excluded_count
        );
        // The tree prints mtimes, so every kept entry must carry the kernel's own: a bulk
        // request that omitted ATTR_CMN_MODTIME would leave all of them at epoch zero here.
        for i in 0..tb.nodes.len() {
            let n = tb.nodes[i];
            if matches!(n.flags.exclude(), ExcludeKind::None)
                && !n.flags.has(FLAG_READ_ERR)
                && !n.flags.has(FLAG_HARDLINK)
            {
                if matches!(n.flags.kind(), EntryKind::Dir) {
                    assert!(tb.dirs[n.aux as usize].mtime != 0);
                } else {
                    assert!(n.aux != 0);
                }
            }
        }
    };
}

#[test]
fn lock_free_walk_stealworker_retains_open_parent_dir_for_self_job_and_donates_shallow_half_to_idle_sibling()
 {
    {
        let root = fresh_dir("steal-lockfree").unwrap();
        let _later = Defer(|| remove_all(&root));
        for k in 0..4 {
            make_dir_all(&format!("{root}/s{k}"));
        }
        let rdir = os::DirFd::open_dir_bytes(root.as_bytes()).unwrap();
        let rjob = root_job(&root, 1, 0);
        let config = heme_walk::StealConfig {
            workers: 2,
            deadline: None,
        };
        let sh = heme_walk::StealShared::new(vec![root_job(&root, 1, 0)], 1, config);
        let mut w = heme_walk::StealWorker::new(0);
        assert!(w.next_job(&sh, None, || ()).is_some());
        let mut kids: Vec<heme_walk::DirJob> = (0..4)
            .map(|k| rjob.child(k + 1, k, format!("s{k}").as_bytes(), 1, 0, true))
            .collect();
        let act = w.dispatch_children(&sh, 2, rdir, &mut kids);
        assert!(act.as_ref().is_some_and(|act| act.parent_dir.is_some()));
        // Blood's test counts an idle sibling by hand. Here one really waits for a job, so one of
        // the two that are given away reaches it.
        let (waits, took) = (sync::WaitFlag::new(), sync::WaitFlag::new());
        let rem_left = thread::scope(|scope| {
            scope.spawn(|| {
                let mut sibling = heme_walk::StealWorker::new(0);
                assert!(sibling.next_job(&sh, None, || waits.notify_all()).is_some());
                took.notify_all();
                assert!(sibling.close(None).is_empty());
            });
            assert!(waits.wait_timeout(20_000_000_000));
            let mut act = act;
            while !took.is_set() {
                act = w.next_job(&sh, act, || ());
                took.wait_timeout(2_000_000_000);
            }
            assert!(act.as_ref().is_some_and(|act| act.parent_dir.is_some()));
            w.close(act)
        });
        let (ftk, chan_donated) = sh.finish();
        assert!(ftk == 1 && rem_left.len() == 2 && chan_donated.len() == 1);
    };
}

pub(crate) fn push_mock_darwin_rec(
    buf: &mut Vec<u8>,
    name: &str,
    ret_cmn: u32,
    ret_file: u32,
    objtype: u32,
    mode: u32,
    mtime_sec: usize,
    ino: usize,
    nlink: u32,
    alloc_sz: usize,
    data_sz: usize,
) {
    let start = buf.len();
    // Reserve 24-byte returned_attrs header (length + 5 x u32 bitmaps).
    for _i in 0..6 {
        buf.extend_from_slice(&0u32.to_le_bytes());
    }
    let name_ref_at = buf.len();
    // Reserve 8-byte attrreference_t (int32 offset from name_ref_at, uint32 length incl NUL).
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    if (ret_cmn & heme_walk::DARWIN_ATTR_CMN_OBJTYPE) != 0 {
        buf.extend_from_slice(&objtype.to_le_bytes());
    }
    if (ret_cmn & heme_walk::DARWIN_ATTR_CMN_MODTIME) != 0 {
        buf.extend_from_slice(&mtime_sec.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
    }
    if (ret_cmn & heme_walk::DARWIN_ATTR_CMN_ACCESSMASK) != 0 {
        buf.extend_from_slice(&mode.to_le_bytes());
    }
    if (ret_cmn & heme_walk::DARWIN_ATTR_CMN_FILEID) != 0 {
        buf.extend_from_slice(&ino.to_le_bytes());
    }
    if (ret_file & heme_walk::DARWIN_ATTR_FILE_LINKCOUNT) != 0 {
        buf.extend_from_slice(&nlink.to_le_bytes());
    }
    if (ret_file & heme_walk::DARWIN_ATTR_FILE_ALLOCSIZE) != 0 {
        buf.extend_from_slice(&alloc_sz.to_le_bytes());
    }
    if (ret_file & heme_walk::DARWIN_ATTR_FILE_DATALENGTH) != 0 {
        buf.extend_from_slice(&data_sz.to_le_bytes());
    }
    let name_at = buf.len();
    buf.extend_from_slice(name.as_bytes());
    buf.push(0);
    while (buf.len() & 3) != 0 {
        buf.push(0);
    }
    let rec_len = (buf.len() - start) as u32;
    let name_off_rel = (name_at - name_ref_at) as u32;
    let name_len_nul = (name.len() + 1) as u32;
    buf[start..start + 4].copy_from_slice(&rec_len.to_le_bytes());
    buf[start + 4..start + 4 + 4].copy_from_slice(&ret_cmn.to_le_bytes());
    buf[start + 16..start + 16 + 4].copy_from_slice(&ret_file.to_le_bytes());
    buf[name_ref_at..name_ref_at + 4].copy_from_slice(&name_off_rel.to_le_bytes());
    buf[name_ref_at + 4..name_ref_at + 4 + 4].copy_from_slice(&name_len_nul.to_le_bytes());
}

#[test]
fn unreadable_subdir_under_x_is_counted_once_in_treesink_and_matches_summarysink() {
    {
        let root = fresh_dir("locked-no-double").unwrap();
        let locked = format!("{root}/locked");
        let sib = format!("{root}/sib");
        let wrap = fresh_dir("locked-single-peel").unwrap();
        let wrap_locked = format!("{wrap}/only_locked");
        let _later = Defer(|| {
            let _ = run_cmd_ok("chmod", &["755", &locked]);
            let _ = run_cmd_ok("chmod", &["755", &wrap_locked]);
            remove_all(&root);
            remove_all(&wrap);
        });
        make_dir_all(&locked.clone());
        make_dir_all(&sib.clone());
        make_dir_all(&wrap_locked.clone());
        write_n(&format!("{root}/ok.bin"), 4096).unwrap();
        write_n(&format!("{sib}/s.bin"), 4096).unwrap();
        write_n(&format!("{locked}/secret.bin"), 16384).unwrap();
        write_n(&format!("{wrap_locked}/secret2.bin"), 16384).unwrap();
        run_cmd_ok("chmod", &["000", &locked]).unwrap();
        run_cmd_ok("chmod", &["000", &wrap_locked]).unwrap();
        let is_root_uid = exists(&format!("{locked}/secret.bin"));
        if !is_root_uid {
            // `-x` (`one_file_system: true`) forces parent pre-stat (`need_own_stat == false`, `pre_own_dsize > 0`).
            let o_sum = ScanOpts {
                one_file_system: true,
                exclude_caches: false,
                exclude_kernfs: false,
                threads: 4,
                excludes: Vec::new(),
                force_dt_unknown: false,
                show_progress: false,
                kern_dev: None,
                count_links: false,
                deref: false,
                deref_args: false,
                track_inodes: false,
                stat_workers: 1,
            };
            let sum = unwrap_sum(scan_summary_str(
                &root,
                o_sum.clone_opts(),
                ReportOpts::default(),
            ));
            let (mut tree, mut sc) = scan_at(&root, o_sum);
            sc.scan_all(&mut tree);
            assert!(tree.nodes[0].dsize == sum.root_dsize && tree.nodes[0].asize == sum.root_asize);
            assert!(tree.error_count == 1 && sum.error_count == 1);
            // Also cover single-child `peel_root_chain_into` (`parent_dir: .Some(dir)` path in `open_active_job`).
            let ow = ScanOpts {
                one_file_system: true,
                exclude_caches: false,
                exclude_kernfs: false,
                threads: 1,
                excludes: Vec::new(),
                force_dt_unknown: false,
                show_progress: false,
                kern_dev: None,
                count_links: false,
                deref: false,
                deref_args: false,
                track_inodes: false,
                stat_workers: 1,
            };
            let sum_w = unwrap_sum(scan_summary_str(
                &wrap,
                ow.clone_opts(),
                ReportOpts::default(),
            ));
            let (mut tree_w, mut sc_w) = scan_at(&wrap, ow);
            sc_w.scan_all(&mut tree_w);
            assert!(tree_w.nodes[0].dsize == sum_w.root_dsize && tree_w.error_count == 1);
        }
    };
}

#[test]
fn process_darwin_bulk_chunk_falls_back_to_stat_dirent_raw_on_missing_attrs_and_skips_single_malformed_records()
 {
    {
        let root = fresh_dir("darwin-bulk-fallback").unwrap();
        let _later = Defer(|| remove_all(&root));
        write_n(&format!("{root}/a.bin"), 4096).unwrap();
        write_n(&format!("{root}/b.bin"), 2048).unwrap();
        write_n(&format!("{root}/c.bin"), 512).unwrap();
        let dir = os::DirFd::open_dir_bytes(root.as_bytes()).unwrap();

        let mut stx = os::zero_statx();
        let own_meta = stat_open_dir(&dir, &mut stx, true).unwrap();
        let job = root_job(&root, own_meta.dev, own_meta.own_dsize);
        let mut ws = WorkerScratch::new();
        ws.dent_buf.clear();
        // Record 0: regular file `a.bin` where volume returns OBJTYPE + FILEID but omits FILE_ALLOCSIZE/DATALENGTH/LINKCOUNT.
        push_mock_darwin_rec(
            &mut ws.dent_buf,
            "a.bin",
            heme_walk::DARWIN_ATTR_CMN_NAME
                | heme_walk::DARWIN_ATTR_CMN_OBJTYPE
                | heme_walk::DARWIN_ATTR_CMN_FILEID,
            0,
            1,
            0,
            0,
            999,
            1,
            0,
            0,
        );
        // Record 1: malformed 28-byte record in the middle of the chunk (missing ATTR_CMN_NAME).
        ws.dent_buf.extend_from_slice(&28u32.to_le_bytes());
        for _i in 0..6 {
            ws.dent_buf.extend_from_slice(&0u32.to_le_bytes());
        }
        // Record 2: regular file `b.bin` where volume returns OBJTYPE + file sizes but omits ATTR_CMN_FILEID.
        push_mock_darwin_rec(
            &mut ws.dent_buf,
            "b.bin",
            heme_walk::DARWIN_ATTR_CMN_NAME | heme_walk::DARWIN_ATTR_CMN_OBJTYPE,
            heme_walk::DARWIN_ATTR_FILE_LINKCOUNT
                | heme_walk::DARWIN_ATTR_FILE_ALLOCSIZE
                | heme_walk::DARWIN_ATTR_FILE_DATALENGTH,
            1,
            0,
            0,
            0,
            1,
            4096,
            2048,
        );
        // Record 3: every attribute present except ATTR_CMN_MODTIME, which a TreeSink prints:
        // the bulk fast path must not hand out an epoch-zero mtime for it.
        push_mock_darwin_rec(
            &mut ws.dent_buf,
            "c.bin",
            heme_walk::DARWIN_ATTR_CMN_NAME
                | heme_walk::DARWIN_ATTR_CMN_OBJTYPE
                | heme_walk::DARWIN_ATTR_CMN_ACCESSMASK
                | heme_walk::DARWIN_ATTR_CMN_FILEID,
            heme_walk::DARWIN_ATTR_FILE_LINKCOUNT
                | heme_walk::DARWIN_ATTR_FILE_ALLOCSIZE
                | heme_walk::DARWIN_ATTR_FILE_DATALENGTH,
            1,
            0x0000_81A4,
            0,
            4242,
            1,
            8192,
            512,
        );
        let mut sopts = ScanOpts::default();
        sopts.track_inodes = true;
        let mut sink = TreeSink::new(&sopts.clone_opts());
        sink.begin_dir(&job, own_meta);
        let mut ord: u32 = 0;
        let mut reg_files: usize = 0;
        let mut dir_bytes: usize = 0;
        process_darwin_bulk_chunk(
            &ScanOpts::default(),
            &dir,
            &job,
            own_meta.dev,
            own_meta.dev,
            true,
            4,
            &mut ord,
            &mut reg_files,
            &mut dir_bytes,
            &mut ws,
            &mut sink,
        )
        .unwrap();
        sink.end_dir(&job, 0, 0);
        // Malformed middle record was recorded as a dirent error without aborting `b.bin`,
        // and `a.bin`, `b.bin` and `c.bin` all fell back to `stat_dirent_raw` instead of
        // silently reporting 0 B or an epoch-zero mtime!
        assert!(sink.cur_own.read_err && sink.cur_own.errno_code == os::EINVAL);
        assert!(reg_files == 3 && sink.entries.len() == 3);
        let e0 = unpack_entry(sink.entries[0], &sink.extras[..]);
        let e1 = unpack_entry(sink.entries[1], &sink.extras[..]);
        let e2 = unpack_entry(sink.entries[2], &sink.extras[..]);
        assert!(e0.asize == 4096 && e0.dsize >= 4096 && e0.ino != 0);
        assert!(e1.asize == 2048 && e1.dsize >= 2048 && e1.ino != 0);
        assert!(e2.asize == 512 && e2.mtime != 0 && e2.ino != 0);
    };
}

#[test]
fn symlink_roots_use_a_symlink_section_l_resolves_file_and_directory_targets() {
    {
        let root = fresh_dir("symlink-root").unwrap();
        let _later = Defer(|| remove_all(&root));
        make_dir_all(&format!("{root}/target"));
        write_n(&format!("{root}/target/f"), 4000).unwrap();
        let link = join_host_path(&root, "link");
        run_ln(&["-s", &join_host_path(&root, "target"), &link]).unwrap();
        let (mut lt, mut lsc) = scan_at(&link.clone(), ScanOpts::default());
        lsc.scan_all(&mut lt);
        let mut ro = ReportOpts::default();
        ro.scan_ms = 0;
        let mut h = Vec::new();
        render_human(&lt, ro, &mut h);
        let htxt = bytes_str(&h).unwrap();
        assert!(htxt.contains("Largest symlinks:") && !htxt.contains("Largest files:"));
        let mut so = ScanOpts::default();
        so.deref = true;
        let (mut dt, mut dsc) = scan_at(&link.clone(), so);
        dsc.scan_all(&mut dt);
        assert!(dt.is_dir(ROOT_ID) && dt.file_count == 1);
        assert!(dt.du_bytes(false) >= 4096);
    };
}

#[test]
fn issue_245_a_stolen_dirjob_carries_the_root_to_parent_dev_ino_chain() {
    // Root (dev 1, ino 10) with six sibling branches: the shape a wide tree publishes to the
    // work-stealing channel. Each branch is created by the worker that walked the root and then
    // runs on a worker that never saw it, so the ancestor chain has to ride in the job itself.
    let root = root_job("/scan", 1, 0);
    assert!(root.ancestors.is_empty() && !root.ancestor_has(1, 10));
    let mut branches: Vec<heme_walk::DirJob> = Vec::new();
    for k in 0..6 {
        let mut bj = root.child((k + 1) as u32, k as u32, b"branch", 1, 0, true);
        bj.push_ancestor(1, 10);
        branches.push(bj);
    }
    assert_eq!(branches.len(), 6);
    // A fresh worker owns ONE branch (no WorkerScratch, no ticket table) after a steal.
    let mine = branches.swap_remove(4);
    assert!(mine.depth == 1 && mine.ancestor_has(1, 10));
    assert!(!mine.ancestor_has(1, 11) && !mine.ancestor_has(2, 10));
    // Its own child is published again: the chain now names the root and branch 4, so the worker
    // that steals the child rejects a bind mount of EITHER, although it walked neither.
    let mut gc = mine.child(42, 0, b"loop", 1, 0, true);
    gc.push_ancestor(1, 11);
    assert_eq!(gc.depth, 2);
    assert!(gc.ancestor_has(1, 10) && gc.ancestor_has(1, 11));
    // The same pair at another dev, and a sibling's identity, are not ancestors: no false cycle.
    assert!(!gc.ancestor_has(2, 10) && !gc.ancestor_has(1, 12));
    // A wide, deep tree still scans cleanly with four workers: the richer chain must never excuse
    // an entry that merely shares a sibling's identity.
    {
        let root_dir = fresh_dir("ancestor-multiworker").unwrap();
        let _later = Defer(|| remove_all(&root_dir));
        for b in 0..6 {
            make_dir_all(&format!("{root_dir}/b{b}/x/y"));
            write_n(&format!("{root_dir}/b{b}/x/y/f.bin"), 512 + b).unwrap();
        }
        let mut opts = ScanOpts::default();
        opts.threads = 4;
        let (mut t, mut sc) = scan_at(&root_dir, opts);
        sc.scan_all(&mut t);
        assert!(t.error_count == 0 && t.excluded_count == 0);
        assert!(t.file_count == 6 && t.dir_count == 19);
    };
}

#[test]
fn t_247_take_seed_batch_keeps_the_pending_stack_s_exact_lifo_order() {
    // 130 pending dirs, one step's worth plus two: the batch must be the newest 128 in their own
    // stack order, so `StealShared.new`'s pop yields 129, 128, ... — the order one worker would
    // take them. Popping straight into a batch instead yields 2, 3, ... and reorders nested
    // tickets, which is the bug this pins.
    let mut pending: Vec<heme_walk::DirJob> = Vec::new();
    for k in 0..130 {
        let mut j = root_job("d", 1, 0);
        j.ticket = k as u32;
        pending.push(j);
    }
    let mut batch = take_seed_batch(&mut pending);
    assert!(batch.len() == SCAN_STEP_SEEDS && pending.len() == 2);
    for i in 0..batch.len() {
        assert_eq!(batch[i].ticket, (i + 2) as u32);
    }
    assert!(pending[0].ticket == 0 && pending[1].ticket == 1);
    let mut order: Vec<u32> = Vec::new();
    while !batch.is_empty() {
        let j = match batch.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        order.push(j.ticket);
    }
    assert_eq!(order.len(), SCAN_STEP_SEEDS);
    for i in 0..order.len() {
        assert_eq!(order[i], (129 - i) as u32);
    }
}

pub(crate) fn mk_sum_dir_node(
    parent_ticket: u32,
    entry_ord: u32,
    depth: u32,
    names: &mut NameSlab,
    label: &str,
) -> SumDir {
    let (off, len) = if !label.is_empty() {
        names.push_str(label)
    } else {
        (NameOff { raw: 0 }, 0)
    };
    SumDir {
        parent_ticket,
        entry_ord,
        depth,
        hl_stamp: 0,
        only_child_ticket: 0,
        dsize: 0,
        asize: 0,
        items: 0,
        name_off: off,
        name_len: len,
        present: true,
    }
}

pub(crate) fn merged_top_rel_paths(
    limit: usize,
    apparent: bool,
    dir_labels: &[String],
    tickets: &[u32],
    feed_order: &[usize],
) -> Vec<String> {
    let mut dir_names = NameSlab::new();
    let mut max_tk: usize = 0;
    for i in 0..tickets.len() {
        let t = tickets[i] as usize;
        if t > max_tk {
            max_tk = t;
        }
    }
    let mut dirs = vec![
        SumDir {
            parent_ticket: 0,
            entry_ord: 0,
            depth: 0,
            hl_stamp: 0,
            only_child_ticket: 0,
            dsize: 0,
            asize: 0,
            items: 0,
            name_off: NameOff { raw: 0 },
            name_len: 0,
            present: false
        };
        max_tk + 1
    ];
    dirs[0] = mk_sum_dir_node(0, 0, 0, &mut dir_names, "");
    let root_job = root_job("/scan", 1, 0);
    let mut ro = ReportOpts::default();
    ro.apparent = apparent;
    ro.top = Some(limit);
    let mut sink = mk_test_summary_sink(ro);
    let own = RawDirMeta {
        own_dsize: 0,
        own_asize: 0,
        mtime: 0,
        dev: 1,
        ino: 0,
        read_err: false,
        errno_code: 0,
        flags_extra: 0,
        has_own: false,
    };
    let entry = RawEntry {
        name_off: 0,
        name_len: 0,
        kind: EntryKind::File,
        exclude: ExcludeKind::None,
        dsize: 4096,
        asize: 4096,
        dev: 1,
        ino: 10,
        nlink: 1,
        mtime: 0,
        read_err: false,
        flags_extra: 0,
        child_ticket: 0,
        errno_code: 0,
    };
    for i in 0..dir_labels.len() {
        let tk = tickets[i];
        dirs[tk as usize] = mk_sum_dir_node(0, i as u32, 1, &mut dir_names, &dir_labels[i].clone());
    }
    for fi in 0..feed_order.len() {
        let idx = feed_order[fi];
        let lbl = dir_labels[idx].clone();
        let job = root_job.child(tickets[idx], 0, lbl.as_bytes(), 1, 0, false);
        sink.begin_dir(&job, own);
        let _ = sink.on_entry(&job, 0, b"same.bin", true, entry);
        sink.end_dir(&job, 0, 0);
    }
    let mut merged: Vec<SumTopFile> = Vec::new();
    let mut mslab = NameSlab::new();
    for i in 0..sink.top_files.len() {
        let wf = sink.top_files[i];
        let fo = wf.name_off.raw as usize;
        let leaf = &sink.file_names.bytes[fo..fo + wf.name_len as usize];
        consider_merged_top_file(
            &dirs,
            &dir_names,
            &mut merged,
            &mut mslab,
            limit,
            apparent,
            wf.parent_ticket,
            wf.entry_ord,
            wf.depth,
            wf.kind,
            wf.dsize,
            wf.asize,
            leaf,
        );
    }
    let mut out: Vec<String> = Vec::new();
    for i in 0..merged.len() {
        let f = merged[i];
        let mut pb = Vec::new();
        push_sum_rel_path(&dirs, &dir_names, f.parent_ticket, &mut pb);
        pb.push(b'/');
        mslab.push_into(f.name_off, f.name_len, &mut pb);
        out.push(bytes_to_str_lossy(&pb, 0, pb.len()));
    }
    out
}

#[test]
fn worker_top_k_breaks_equal_size_leaf_ties_by_relative_path_regardless_of_parent_ticket() {
    let labels: Vec<String> = vec![
        "alpha".to_string(),
        "beta".to_string(),
        "gamma".to_string(),
        "delta".to_string(),
        "epsilon".to_string(),
    ];
    let asc_tk: Vec<u32> = vec![1, 2, 3, 4, 5];
    let rev_tk: Vec<u32> = vec![5, 4, 3, 2, 1];
    let mix_tk: Vec<u32> = vec![99, 42, 1, 17, 3];
    let asc_ord: Vec<usize> = vec![0, 1, 2, 3, 4];
    let rev_ord: Vec<usize> = vec![4, 3, 2, 1, 0];
    let mix_ord: Vec<usize> = vec![2, 4, 3, 1, 0];
    for apparent in &[true, false] {
        let r1 = merged_top_rel_paths(2, *apparent, &labels, &asc_tk, &asc_ord);
        let r2 = merged_top_rel_paths(2, *apparent, &labels, &rev_tk, &rev_ord);
        let r3 = merged_top_rel_paths(2, *apparent, &labels, &mix_tk, &mix_ord);
        assert_eq!(
            r1,
            vec!["alpha/same.bin".to_string(), "beta/same.bin".to_string()]
        );
        assert_eq!(r2, r1);
        assert_eq!(r3, r1);
        let one = merged_top_rel_paths(1, *apparent, &labels, &rev_tk, &rev_ord);
        assert_eq!(one, vec!["alpha/same.bin".to_string()]);
        let zero = merged_top_rel_paths(0, *apparent, &labels, &rev_tk, &rev_ord);
        assert_eq!(zero.len(), 0);
    }
    // Direct limit=0 safety on both helpers.
    let z_dirs: Vec<SumDir> = Vec::new();
    let mut z_top: Vec<SumTopFile> = Vec::new();
    let mut z_slab = NameSlab::new();
    let mut z_rels = TopRelPaths::new();
    consider_worker_top_file(
        &mut z_top,
        &mut z_slab,
        &mut z_rels,
        0,
        true,
        1,
        0,
        1,
        EntryKind::File,
        100,
        100,
        b"a",
        b"x.bin",
    );
    consider_merged_top_file(
        &z_dirs,
        &NameSlab::new(),
        &mut z_top,
        &mut z_slab,
        0,
        true,
        1,
        0,
        1,
        EntryKind::File,
        100,
        100,
        b"x.bin",
    );
    assert!(z_top.is_empty() && z_slab.bytes.is_empty() && z_rels.spans.is_empty());
    // Nested and root-vs-subdir ties match push_sum_rel_path when nested winner has a higher ticket.
    let mut top: Vec<SumTopFile> = Vec::new();
    let mut slab = NameSlab::new();
    let mut rels = TopRelPaths::new();
    consider_worker_top_file(
        &mut top,
        &mut slab,
        &mut rels,
        2,
        true,
        1,
        0,
        2,
        EntryKind::File,
        512,
        512,
        b"b/x",
        b"dup.dat",
    );
    consider_worker_top_file(
        &mut top,
        &mut slab,
        &mut rels,
        2,
        true,
        2,
        0,
        2,
        EntryKind::File,
        512,
        512,
        b"a/z",
        b"dup.dat",
    );
    consider_worker_top_file(
        &mut top,
        &mut slab,
        &mut rels,
        2,
        true,
        3,
        0,
        2,
        EntryKind::File,
        512,
        512,
        b"a/y",
        b"dup.dat",
    );
    consider_worker_top_file(
        &mut top,
        &mut slab,
        &mut rels,
        2,
        true,
        4,
        0,
        1,
        EntryKind::File,
        512,
        512,
        b"",
        b"dup.dat",
    );
    assert!(top.len() == 2 && top[0].parent_ticket == 4 && top[1].parent_ticket == 3);
    // Large equal (size, leaf) tie stays strictly bounded and picks the smallest relative paths
    // even when they carry the highest tickets and arrive last.
    let mut big_top: Vec<SumTopFile> = Vec::new();
    let mut big_slab = NameSlab::new();
    let mut big_rels = TopRelPaths::new();
    for step in 0..500 {
        let rank = 499 - step;
        let tk = (step + 1) as u32;
        let mut p = Vec::new();
        p.extend_from_slice(b"d/");
        p.push((48 + (rank / 100)) as u8);
        p.push((48 + ((rank / 10) % 10)) as u8);
        p.push((48 + (rank % 10)) as u8);
        p.extend_from_slice(b"_pad_segment_for_compaction_check");
        consider_worker_top_file(
            &mut big_top,
            &mut big_slab,
            &mut big_rels,
            4,
            true,
            tk,
            0,
            2,
            EntryKind::File,
            4096,
            4096,
            &p[..],
            b"tie.bin",
        );
    }
    assert!(big_top.len() == 4 && big_rels.spans.len() == 4);
    assert!(big_slab.bytes.len() <= 1024 && big_rels.bytes.len() <= 1024);
    assert!(big_top[0].parent_ticket == 500 && big_top[1].parent_ticket == 499);
    assert!(big_top[2].parent_ticket == 498 && big_top[3].parent_ticket == 497);
    // Long relative paths exceeding limit * 256 trigger compaction and stay bounded.
    let mut long_top: Vec<SumTopFile> = Vec::new();
    let mut long_slab = NameSlab::new();
    let mut long_rels = TopRelPaths::new();
    for step in 0..80 {
        let rank = 79 - step;
        let mut lp = Vec::new();
        lp.push((48 + (rank / 10)) as u8);
        lp.push((48 + (rank % 10)) as u8);
        for _ in 0..60 {
            lp.extend_from_slice(b"/segment12");
        }
        consider_worker_top_file(
            &mut long_top,
            &mut long_slab,
            &mut long_rels,
            2,
            true,
            (step + 1) as u32,
            0,
            61,
            EntryKind::File,
            64,
            64,
            &lp[..],
            b"t.bin",
        );
    }
    assert!(
        long_top.len() == 2 && long_top[0].parent_ticket == 80 && long_top[1].parent_ticket == 79
    );
    assert!(long_rels.bytes.len() <= 2 * (2 * 602) + 602);
    // Two workers with a shared top-2 cutoff tie and inverted parent_ticket assignment still
    // merge to the lexicographically smallest relative paths alongside a strictly larger file.
    let mut w0_top: Vec<SumTopFile> = Vec::new();
    let mut w0_slab = NameSlab::new();
    let mut w0_rels = TopRelPaths::new();
    consider_worker_top_file(
        &mut w0_top,
        &mut w0_slab,
        &mut w0_rels,
        2,
        true,
        1,
        0,
        1,
        EntryKind::File,
        100,
        100,
        b"z",
        b"same.bin",
    );
    consider_worker_top_file(
        &mut w0_top,
        &mut w0_slab,
        &mut w0_rels,
        2,
        true,
        2,
        0,
        1,
        EntryKind::File,
        100,
        100,
        b"m",
        b"same.bin",
    );
    consider_worker_top_file(
        &mut w0_top,
        &mut w0_slab,
        &mut w0_rels,
        2,
        true,
        5,
        0,
        1,
        EntryKind::File,
        100,
        100,
        b"a",
        b"same.bin",
    );
    let mut w1_top: Vec<SumTopFile> = Vec::new();
    let mut w1_slab = NameSlab::new();
    let mut w1_rels = TopRelPaths::new();
    consider_worker_top_file(
        &mut w1_top,
        &mut w1_slab,
        &mut w1_rels,
        2,
        true,
        3,
        0,
        1,
        EntryKind::File,
        999,
        999,
        b"top",
        b"huge.bin",
    );
    consider_worker_top_file(
        &mut w1_top,
        &mut w1_slab,
        &mut w1_rels,
        2,
        true,
        4,
        0,
        1,
        EntryKind::File,
        100,
        100,
        b"b",
        b"same.bin",
    );
    let mut dnames = NameSlab::new();
    let ddirs: Vec<SumDir> = vec![
        mk_sum_dir_node(0, 0, 0, &mut dnames, ""),
        mk_sum_dir_node(0, 0, 1, &mut dnames, "z"),
        mk_sum_dir_node(0, 1, 1, &mut dnames, "m"),
        mk_sum_dir_node(0, 2, 1, &mut dnames, "top"),
        mk_sum_dir_node(0, 3, 1, &mut dnames, "b"),
        mk_sum_dir_node(0, 4, 1, &mut dnames, "a"),
    ];
    let mut mtop: Vec<SumTopFile> = Vec::new();
    let mut mslab = NameSlab::new();
    for i in 0..w0_top.len() {
        let f = w0_top[i];
        let fo = f.name_off.raw as usize;
        consider_merged_top_file(
            &ddirs,
            &dnames,
            &mut mtop,
            &mut mslab,
            2,
            true,
            f.parent_ticket,
            f.entry_ord,
            f.depth,
            f.kind,
            f.dsize,
            f.asize,
            &w0_slab.bytes[fo..fo + f.name_len as usize],
        );
    }
    for i in 0..w1_top.len() {
        let f = w1_top[i];
        let fo = f.name_off.raw as usize;
        consider_merged_top_file(
            &ddirs,
            &dnames,
            &mut mtop,
            &mut mslab,
            2,
            true,
            f.parent_ticket,
            f.entry_ord,
            f.depth,
            f.kind,
            f.dsize,
            f.asize,
            &w1_slab.bytes[fo..fo + f.name_len as usize],
        );
    }
    assert!(mtop.len() == 2 && mtop[0].parent_ticket == 3 && mtop[1].parent_ticket == 5);
}

pub(crate) fn run_farm_pipe_once(
    root: &str,
    farm: usize,
) -> Result<(usize, usize, usize, Vec<u8>), os::Errno> {
    let dir = os::DirFd::open_dir_nofollow_bytes(root.as_bytes())?;

    let rdev = sys::stat_dev(&dir.fstatat_bytes(b".", STAT_FLAGS)?);
    let mut opts = ScanOpts::default();
    opts.stat_workers = farm;
    let mut ws = WorkerScratch::new();
    let mut sink = TreeSink::new(&opts.clone_opts());
    let rjob = root_job(root, rdev, 0);
    sink.begin_dir(&rjob, zero_own(rdev));
    let mut cur = os::DirCursor::new();
    let mut bounds: Vec<usize> = Vec::new();
    let mut entry_ord: u32 = 0;
    let mut dir_files: usize = 0;
    let mut dir_bytes: usize = 0;
    if cur.read_chunk(&dir, &mut ws.dent_buf, FARM_BYTES)? {
        if !farm_slices(&ws.dent_buf, cur.chunk_bytes(), farm, &mut bounds) {
            return Err(os::Errno { code: os::EINVAL });
        }
        farm_pipe_dir(
            &opts,
            false,
            &dir,
            &rjob,
            rdev,
            rdev,
            false,
            farm,
            &mut cur,
            &mut bounds,
            &mut entry_ord,
            &mut dir_files,
            &mut dir_bytes,
            &mut ws,
            &mut sink,
        )?;
    }
    sink.end_dir(&rjob, 0, 0);
    let nent = sink.entries.len();
    for i in 0..nent {
        let u = unpack_entry(sink.entries[i], &sink.extras[..]);
        if u.asize != 2 {
            return Err(os::Errno { code: os::EIO });
        }
    }
    Ok((dir_files, dir_bytes, nent, sink.names))
}

/// Blood's `cpu_count: asked once, kept, and at least one`. A second question would see the one
/// processor this thread is left with. The scan asks for every directory.
#[cfg(target_os = "linux")]
#[test]
fn the_processor_count_is_asked_once_and_kept() {
    let kept = os::cpu_count();
    assert!(kept >= 1 && kept == heme_walk::os::cpu_count());
    thread::spawn(move || {
        // SAFETY: `cpu_set_t` is a plain bit set, for which all zeroes is the empty set.
        let mut set: libc::cpu_set_t = unsafe { std::mem::zeroed() };
        // SAFETY: `set` is a live set, and `sched_getcpu` returns a processor number.
        unsafe { libc::CPU_SET(libc::sched_getcpu() as usize, &mut set) };
        // SAFETY: `set` is a live set of the given size; 0 is the calling thread, which ends here.
        let ok = unsafe { libc::sched_setaffinity(0, size_of_val(&set), &set) };
        assert_eq!(ok, 0);
        assert_eq!(heme_walk::os::cpu_count(), 1);
        assert_eq!(os::cpu_count(), kept);
    })
    .join()
    .unwrap();
}

#[test]
fn farm_pipe_dir_handles_inline_forks_without_deadlock_and_bounds_outstanding_window() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let root = { fresh_dir("farm-pipe-inline").unwrap() };
    let _later = Defer(|| {
        {
            remove_all(&root);
        };
    });
    let pad = "abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz".to_string();
    let nfiles: usize = 1600;
    {
        for i in 0..nfiles {
            write_text(&format!("{root}/f_{i}_{pad}"), "xy");
        }
    };
    let (f_ref, b_ref, n_ref, names_ref) = { run_farm_pipe_once(&root, 4).unwrap() };
    assert!(f_ref == nfiles && n_ref == nfiles);
    let (f_blk, b_blk, n_blk, names_blk) =
        thread::scope(|scope| joined(scope.spawn(|| run_farm_pipe_once(&root, 8).unwrap())));
    assert!(f_blk == f_ref && b_blk == b_ref && n_blk == n_ref && names_blk[..] == names_ref[..]);
    let (f_pool, b_pool, n_pool, names_pool) = { run_farm_pipe_once(&root, 4).unwrap() };
    assert!(
        f_pool == f_ref && b_pool == b_ref && n_pool == n_ref && names_pool[..] == names_ref[..]
    );
    // Permit window invariant: holding seq 0 (stalled worker) prevents issuing past max_flight = 4.
    {
        let dir = os::DirFd::open_dir_nofollow_bytes(root.as_bytes()).unwrap();

        let mut cur = os::DirCursor::new();
        let mut buf = Vec::new();
        assert!(cur.read_chunk(&dir, &mut buf, FARM_BYTES).unwrap());
        let mut bounds: Vec<usize> = Vec::new();
        assert!(farm_slices(&buf, cur.chunk_bytes(), 8, &mut bounds) && bounds.len() > 5);
        let state = sync::Mutex::new(FarmPullState {
            cur,
            rbuf: buf,
            bounds,
            bidx: 0,
            issue_seq: 0,
            want: 8,
            req_cap: FARM_BYTES,
            done: false,
            err_code: 0,
        });
        let max_flight: usize = 4;
        let permits = sync::Channel::unbounded();
        for _k in 0..max_flight {
            permits.send(0);
        }
        assert!(permits.try_recv().is_ok());
        assert!(farm_pull_next(&state, &dir).is_some());
        let mut pulled: usize = 1;
        while permits.try_recv().is_ok() {
            if farm_pull_next(&state, &dir).is_some() {
                pulled += 1;
            } else {
                break;
            }
        }
        let (issued_stall, done_stall) =
            state.with(|st: &mut FarmPullState| (st.issue_seq, st.done));
        assert!(pulled == max_flight && issued_stall == max_flight && !done_stall);
        permits.send(0);
        assert!(permits.try_recv().is_ok() && farm_pull_next(&state, &dir).is_some());
    };
}
