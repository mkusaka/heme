//! Binary detection, NUL records, transcoding and read boundaries.
use super::*;

#[test]
fn scan_skips_a_file_with_a_nul_in_its_first_8_kib() {
    let data: Vec<u8> = vec![65, 0, 66];
    assert!(is_binary(&data[..]));
    let needle_a = text("A");
    let got = lit_scan(&data[..], &needle_a[..], false);
    assert!(got.binary);
    assert_eq!(got.lines.len(), 0);
}

#[test]
fn the_reader_allocates_only_its_8_kib_head_before_the_binary_verdict() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_lean").unwrap();
        let path = path::join(&root, "big.bin");
        let mut body = vec![65; 70000];
        body[3] = 0;
        sys::Fs::write(&path, &body).unwrap();
        let mut into = Vec::with_capacity(1024);
        let load = read_lean(path.as_bytes(), &mut into, ReadPolicy::default());
        let binary = matches!(close_load(load), LoadTag::Binary { .. });
        assert!(binary);
        assert_eq!(into.len(), 8192);
        os::remove_all(&root).unwrap()
    };
}

#[test]
fn full_buffer_nul_detection_catches_late_nul_past_8_kib_and_honors_a_text() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_nul").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let path = path::join(&root, "late.bin");
        let mut body = Vec::with_capacity(110000);
        let foo_ln = text("foo\n");
        let bar_ln = text("bar\n");
        body.extend_from_slice(&foo_ln[..]);
        for _i in 0..100000 {
            body.push(120);
        }
        body.push(10);
        let nul_off = body.len();
        body.push(0);
        body.extend_from_slice(&bar_ln[..]);
        assert!(is_binary(&body[..]));
        sys::Fs::write(&path, &body).unwrap();
        let mut into = Vec::new();
        let load = read_lean(path.as_bytes(), &mut into, ReadPolicy::default());
        assert!(match close_load(load) {
            LoadTag::Binary { at } => at == nul_off,
            _ => false,
        });
        let load_a = read_lean(
            path.as_bytes(),
            &mut into,
            ReadPolicy {
                binary: BinaryScan::Allow,
                ..ReadPolicy::default()
            },
        );
        assert!(matches!(close_load(load_a), LoadTag::Whole));
        let opts_bar = argv_opts(&["bar".to_string()]).unwrap();
        let e_bar = Engine::new(&opts_bar).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let w_hit = search_file(
            path.as_bytes(),
            &opts_bar,
            &e_bar,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!w_hit.matched && sink.is_empty());
        let x_hit = search_file(
            path.as_bytes(),
            &opts_bar,
            &e_bar,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(x_hit.matched);
        let notice = to_str(&sink).unwrap();
        assert!(notice.contains(&format!(
            "binary file matches (found \"\\0\" byte around offset {nul_off})"
        )));
        sink.clear();
        let opts_miss = argv_opts(&["zzzz_missing".to_string()]).unwrap();
        let e_miss = Engine::new(&opts_miss).unwrap();
        let m_hit = search_file(
            path.as_bytes(),
            &opts_miss,
            &e_miss,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!m_hit.matched && sink.is_empty());
        sink.clear();
        let opts_text = argv_opts(&["-a".to_string(), "bar".to_string()]).unwrap();
        let e_text = Engine::new(&opts_text).unwrap();
        let t_hit = search_file(
            path.as_bytes(),
            &opts_text,
            &e_text,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(t_hit.matched && t_hit.matched_lines == 1);
        assert!(find_byte(&sink[..], 0, sink.len(), 0) < sink.len());
    };
}

#[test]
fn streamed_huge_file_aborts_cleanly_on_late_nul_across_j_1_and_j_4_with_json_binary_offset() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_hnul").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let path = path::join(&root, "huge.bin");
        let mut filler = vec![97; 63];
        filler.push(10);
        let mut body = Vec::with_capacity(9000000);
        let ne_ln = text("needle_early\n");
        let na_ln = text("needle_after\n");
        body.extend_from_slice(&ne_ln[..]);
        while body.len() < 8500000 {
            body.extend_from_slice(&filler[..]);
        }
        let nul_off = body.len();
        body.push(0);
        body.extend_from_slice(&na_ln[..]);
        sys::Fs::write(&path, &body).unwrap();
        let opts1 =
            argv_opts(&["-j1".to_string(), "needle_early|needle_after".to_string()]).unwrap();
        let e1 = Engine::new(&opts1).unwrap();
        let mut scratch = Vec::new();
        let mut sink1 = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let h1 = search_file(
            path.as_bytes(),
            &opts1,
            &e1,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink1,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h1.matched && h1.matched_lines == 1);
        let out1 = to_str(&sink1).unwrap();
        assert!(out1.contains("needle_early"));
        assert!(!out1.contains("needle_after"));
        assert!(out1.contains(&format!("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset {nul_off})")));
        let opts_j = argv_opts(&[
            "-j4".to_string(),
            "--json".to_string(),
            "needle_early|needle_after".to_string(),
        ])
        .unwrap();
        let ej = Engine::new(&opts_j).unwrap();
        let mut sinkj = Vec::new();
        let hj = search_file(
            path.as_bytes(),
            &opts_j,
            &ej,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sinkj,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(hj.matched && hj.matched_lines == 1);
        let outj = to_str(&sinkj).unwrap();
        assert!(outj.contains(&format!("\"binary_offset\":{nul_off}")));
        let opts_a = argv_opts(&[
            "-j4".to_string(),
            "-a".to_string(),
            "-c".to_string(),
            "needle_early|needle_after".to_string(),
        ])
        .unwrap();
        let ea = Engine::new(&opts_a).unwrap();
        let mut sinka = Vec::new();
        let ha = search_file(
            path.as_bytes(),
            &opts_a,
            &ea,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sinka,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(ha.matched && ha.matched_lines == 2);
    };
}

#[test]
fn max_count_0_suppresses_matches_for_l_q_and_explicit_binary_files_explicit_binary_skips_truncated_line()
 {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let dir = os::temp_dir("/tmp", "b2_hgrep_m0_bin").unwrap();
        let _later = Defer(|| {
            let _ = sys::Fs::remove_tree(&dir);
        });
        let txt_path = format!("{dir}/two.txt");
        sys::Fs::write(&txt_path, &text("foo\nbar\n")).unwrap();
        let bin_path = format!("{dir}/bin.dat");
        let mut b: Vec<u8> = Vec::new();
        b.push(102);
        b.push(111);
        b.push(111);
        b.push(0);
        b.push(98);
        b.push(10);
        sys::Fs::write(&bin_path, &b).unwrap();
        // file_limit preserves Some(0) under -l and -q.
        let ol = argv_opts(&[
            "-m".to_string(),
            "0".to_string(),
            "-l".to_string(),
            "foo".to_string(),
        ])
        .unwrap();
        assert!(matches!(file_limit(&ol), Some(0)));
        let oq = argv_opts(&[
            "-m".to_string(),
            "0".to_string(),
            "-q".to_string(),
            "foo".to_string(),
        ])
        .unwrap();
        assert!(matches!(file_limit(&oq), Some(0)));
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let el = Engine::new(&ol).unwrap();
        let hl = search_file(
            txt_path.as_bytes(),
            &ol,
            &el,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!hl.matched && sink.is_empty());
        // -m 0 on explicit binary returns no_hit and emits nothing.
        let om = argv_opts(&["-m".to_string(), "0".to_string(), "foo".to_string()]).unwrap();
        let em = Engine::new(&om).unwrap();
        let hb = search_file(
            bin_path.as_bytes(),
            &om,
            &em,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!hb.matched && sink.is_empty());
        // Long single-line explicit binary (> 8 KiB) must not false-match -v, $, or -w on truncated head.
        let long_path = format!("{dir}/long.bin");
        let mut lb = Vec::with_capacity(9030);
        lb.push(102);
        lb.push(111);
        lb.push(111);
        lb.push(98);
        lb.push(97);
        lb.push(114);
        lb.push(0);
        for _i in 0..8189 {
            lb.push(32);
        }
        lb.push(102);
        lb.push(111);
        lb.push(111);
        lb.push(98);
        lb.push(97);
        lb.push(114);
        lb.push(10);
        sys::Fs::write(&long_path, &lb).unwrap();
        let ov = argv_opts(&["-v".to_string(), "foobar".to_string()]).unwrap();
        let ev = Engine::new(&ov).unwrap();
        let hv = search_file(
            long_path.as_bytes(),
            &ov,
            &ev,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!hv.matched && sink.is_empty());
        let ow = argv_opts(&["-w".to_string(), "fo".to_string()]).unwrap();
        let ew = Engine::new(&ow).unwrap();
        let hw = search_file(
            long_path.as_bytes(),
            &ow,
            &ew,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!hw.matched && sink.is_empty());
        let od = argv_opts(&[" $".to_string()]).unwrap();
        let ed = Engine::new(&od).unwrap();
        let hd = search_file(
            long_path.as_bytes(),
            &od,
            &ed,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!hd.matched && sink.is_empty());
    };
}

#[test]
fn mode_is_stdin_source_accepts_fifo_regular_file_and_socket_rejects_dev_null_chardev() {
    assert!(mode_is_stdin_source(4096 | 384));
    // S_IFIFO
    assert!(mode_is_stdin_source(32768 | 420));
    // S_IFREG
    assert!(mode_is_stdin_source(49152 | 493));
    // S_IFSOCK
    assert!(!mode_is_stdin_source(8192 | 438));
    // S_IFCHR (/dev/null, tty)
    assert!(!mode_is_stdin_source(16384 | 493));
    // S_IFDIR
    assert!(!mode_is_stdin_source(24576 | 384));
    // S_IFBLK
    assert!(!mode_is_stdin_source(0));
}

#[test]
fn early_exit_64_kib_streaming_for_q_and_l_matches_rg_binary_cutoff() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_qstream").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // NUL at ~61 KiB (inside first 64 KiB read): skipped as binary.
        let p_in = path::join(&root, "in64k.bin");
        let mut b_in = Vec::with_capacity(63000);
        let foo_ln = text("foo\n");
        b_in.extend_from_slice(&foo_ln[..]);
        for _i in 0..61440 {
            b_in.push(120);
        }
        b_in.push(0);
        b_in.push(10);
        sys::Fs::write(&p_in, &b_in).unwrap();
        // NUL at ~68 KiB (past first 64 KiB read): stops early on chunk 1 hit.
        let p_past = path::join(&root, "past64k.bin");
        let mut b_past = Vec::with_capacity(70000);
        b_past.extend_from_slice(&foo_ln[..]);
        for _i in 0..69632 {
            b_past.push(120);
        }
        b_past.push(0);
        b_past.push(10);
        sys::Fs::write(&p_past, &b_past).unwrap();
        let o_q = argv_opts(&["-q".to_string(), "foo".to_string()]).unwrap();
        let e = Engine::new(&o_q).unwrap();
        let mut scratch = Vec::with_capacity(65536);
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let h_in = search_file(
            p_in.as_bytes(),
            &o_q,
            &e,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h_in.matched);
        let h_past = search_file(
            p_past.as_bytes(),
            &o_q,
            &e,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_past.matched);
        // Buffer never grew past one 64 KiB chunk.
        assert!(scratch.len() <= 65536);
    };
}

#[test]
fn is_early_stream_preserves_64_kib_early_streaming_on_multi_core_l_files_without_match_and_m1_and_nul_past_64_kib_agrees_across_modes()
 {
    // 1. Multi-core DirFd workers stream 64 KiB chunks directly for -q, -l, --files-without-match, and -m1.
    let o_l = argv_opts(&["-l".to_string(), "(foo|bar)[0-9]+".to_string()]).unwrap();
    assert!(is_early_stream(&o_l, file_shape(&o_l)));
    let o_fwm = argv_opts(&[
        "--files-without-match".to_string(),
        "-v".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert!(is_early_stream(&o_fwm, file_shape(&o_fwm)));
    let o_m1 = argv_opts(&["-m1".to_string(), "(foo|bar)[0-9]+".to_string()]).unwrap();
    assert!(is_early_stream(&o_m1, file_shape(&o_m1)));
    let o_m2 = argv_opts(&["-m2".to_string(), "(foo|bar)[0-9]+".to_string()]).unwrap();
    assert!(!is_early_stream(&o_m2, file_shape(&o_m2)));
    let o_plain = argv_opts(&["(foo|bar)[0-9]+".to_string()]).unwrap();
    assert!(!is_early_stream(&o_plain, file_shape(&o_plain)));
    // 2. NUL past 64 KiB with matches in 0..64 KiB agrees across plain, -m2, -m1, -l, -q, -c, and slab ingest.
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_nul64k").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p_past = path::join(&root, "past64k.bin");
        let mut b_past = Vec::with_capacity(70100);
        let hdr = text("foo\nbar\nfoo\n");
        let tail_foo = text("\nfoo\n");
        b_past.extend_from_slice(&hdr[..]);
        for _i in 0..70000 {
            b_past.push(b'x');
        }
        b_past.push(0);
        b_past.extend_from_slice(&tail_foo[..]);
        sys::Fs::write(&p_past, &b_past).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        // Plain walked search emits matches before NUL + StoppedAfterMatch warning (matched == true).
        let o_p = argv_opts(&["(foo|qux)".to_string()]).unwrap();
        let e_p = Engine::new(&o_p).unwrap();
        let h_p = search_file(
            p_past.as_bytes(),
            &o_p,
            &e_p,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_p.matched && h_p.matched_lines == 2);
        let out_p = to_str(&sink).unwrap();
        assert!(out_p.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70012)"));
        // -m2 stops cleanly in chunk 1 before reading chunk 2's NUL (no warning, matched == true).
        sink.clear();
        let o_2 = argv_opts(&["-m2".to_string(), "(foo|qux)".to_string()]).unwrap();
        let h_2 = search_file(
            p_past.as_bytes(),
            &o_2,
            &Engine::new(&o_2).unwrap(),
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_2.matched && h_2.matched_lines == 2);
        assert!(!text::contains(&to_str(&sink).unwrap(), "WARNING"));
        // -m1, -l, and -q all match via 64 KiB early streaming; walked -c suppresses partial binary count.
        sink.clear();
        let o_1 = argv_opts(&["-m1".to_string(), "(foo|qux)".to_string()]).unwrap();
        let h_1 = search_file(
            p_past.as_bytes(),
            &o_1,
            &Engine::new(&o_1).unwrap(),
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_1.matched && h_1.matched_lines == 1);
        sink.clear();
        let o_list = argv_opts(&["-l".to_string(), "(foo|qux)".to_string()]).unwrap();
        let h_list = search_file(
            p_past.as_bytes(),
            &o_list,
            &Engine::new(&o_list).unwrap(),
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_list.matched && to_str(&sink).unwrap() == format!("{p_past}\n"));
        sink.clear();
        let o_q = argv_opts(&["-q".to_string(), "(foo|qux)".to_string()]).unwrap();
        let h_q = search_file(
            p_past.as_bytes(),
            &o_q,
            &Engine::new(&o_q).unwrap(),
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_q.matched && sink.is_empty());
        sink.clear();
        let o_c = argv_opts(&["-c".to_string(), "(foo|qux)".to_string()]).unwrap();
        let h_c = search_file(
            p_past.as_bytes(),
            &o_c,
            &Engine::new(&o_c).unwrap(),
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h_c.matched && sink.is_empty());
        // Multi-core DirFd search_file_at matches sequential search_file byte-for-byte on NUL past 64 KiB.
        let root_fd = os::DirFd::open_dir(&root).unwrap();

        let mut sink_par = Vec::new();
        let mut ctx_par = Ctx::new(0, 0);
        let pf_cstr = walker::new_cstr("past64k.bin".as_bytes());
        let pf_shape = file_shape(&o_p);
        let pf_cfg = WalkFileCfg {
            color: false,
            shape: pf_shape,
            early_64k: is_early_stream(&o_p, pf_shape),
            sink_mode: SinkMode::Buffer,
            expect_reg: false,
            trust_short: false,
            allow_mmap: false,
        };
        let mut log = FragmentLog::default();
        let mut shown_past = path_bytes(p_past.as_bytes());
        let h_at = match search_walked_direct_reuse(
            &root_fd,
            &pf_cstr,
            0,
            11,
            &mut shown_past,
            &o_p,
            &e_p,
            pf_cfg,
            b"",
            &mut scratch,
            &mut sink_par,
            &mut ctx_par,
            &mut log,
        ) {
            Ok(h) => h,
            Err(code) => panic!("{:?}", os::Errno { code }),
        };
        assert!(h_at.matched && to_str(&sink_par).unwrap() == out_p);
    };
}

#[test]
fn huge_4_mib_64_kib_binary_nul_parity_12_kib_vs_70_kib_vs_210_kib_and_leftmost_first_o_json_count_matches_a_ab()
 {
    // 1. Leftmost-first spans across -o, --json, --count-matches, and -c -o (matching rg 15.2.0),
    //    while metacharacter-free / fixed-length patterns keep the non-pike fast path.
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "(a|ab)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a\n"
    );
    assert_eq!(
        whole_out(
            "abab\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "(a|ab)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a\na\n"
    );
    assert_eq!(
        whole_out(
            "aba\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "(a*|b)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a\na\n"
    );
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "a?(ab)?".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a\n\n"
    );
    assert_eq!(
        whole_out(
            "abab\n",
            &argv_opts(&[
                "-I".to_string(),
                "--count-matches".to_string(),
                "(a|aba)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    assert_eq!(
        whole_out(
            "abab\n",
            &argv_opts(&[
                "-I".to_string(),
                "-c".to_string(),
                "-o".to_string(),
                "(a|aba)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    let js_ab = whole_out(
        "ab\n",
        &argv_opts(&["--json".to_string(), "(a|ab)".to_string()]).unwrap(),
    )
    .unwrap();
    assert!(js_ab.contains("\"match\":{\"text\":\"a\"},\"start\":0,\"end\":1"));
    assert!(js_ab.contains("\"matches\":1"));
    assert!(!pattern_needs_pike_spans("[0-9]{4}-[0-9]{2}-[0-9]{2}"));
    assert!(!pattern_needs_pike_spans("(?i)fo[o0|*?+]"));
    assert!(!pattern_needs_pike_spans("a{1,2}"));
    assert!(pattern_needs_pike_spans("(a|ab)"));
    assert!(pattern_needs_pike_spans("a{1,2}a"));
    // 2. >= 4 MiB (HUGE) and >= 8 MiB (PAR_HUGE_MIN) files honor rg's 64 KiB binary NUL cutoff.
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_huge64k").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let line64 = text("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n");
        let hit_ln = text("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxfoo\n");
        // (a) >= 4 MiB with match at ~4 KiB and NUL at ~12 KiB (in 8..64 KiB): skipped when walked, binary notice when explicit.
        let p12 = path::join(&root, "nul12k.bin");
        let mut b12 = Vec::with_capacity(HUGE + 65536);
        while b12.len() < 4096 {
            b12.extend_from_slice(&line64[..]);
        }
        b12.extend_from_slice(&hit_ln[..]);
        while b12.len() < 12288 {
            b12.extend_from_slice(&line64[..]);
        }
        let nul12 = b12.len();
        b12.push(0);
        b12.push(NL);
        while b12.len() < HUGE + 4096 {
            b12.extend_from_slice(&line64[..]);
        }
        sys::Fs::write(&p12, &b12).unwrap();
        let o_seq = argv_opts(&["-j1".to_string(), "(foo|qux)[0-9]*".to_string()]).unwrap();
        let e_seq = Engine::new(&o_seq).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let h12_w = search_file(
            p12.as_bytes(),
            &o_seq,
            &e_seq,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h12_w.matched && sink.is_empty());
        let h12_x = search_file(
            p12.as_bytes(),
            &o_seq,
            &e_seq,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(
            h12_x.matched
                && text::contains(
                    &to_str(&sink).unwrap(),
                    &format!("binary file matches (found \"\\0\" byte around offset {nul12})")
                )
        );
        // (b) >= 8 MiB with match at ~10 KiB (block 0), match at ~66 KiB (block 1), and NUL at ~70 KiB (block 1):
        //     both -j1 (huge_search_step) and -j4 (huge_search_par) emit ONLY the 10 KiB match + binary stop notice!
        let p70 = path::join(&root, "nul70k.bin");
        let mut b70 = Vec::with_capacity(PAR_HUGE_MIN + 65536);
        while b70.len() < 10240 {
            b70.extend_from_slice(&line64[..]);
        }
        b70.extend_from_slice(&hit_ln[..]);
        while b70.len() < 67584 {
            b70.extend_from_slice(&line64[..]);
        }
        b70.extend_from_slice(&hit_ln[..]);
        while b70.len() < 71680 {
            b70.extend_from_slice(&line64[..]);
        }
        let nul70 = b70.len();
        b70.push(0);
        b70.push(NL);
        while b70.len() < PAR_HUGE_MIN + 4096 {
            b70.extend_from_slice(&line64[..]);
        }
        sys::Fs::write(&p70, &b70).unwrap();
        sink.clear();
        let h70_1 = search_file(
            p70.as_bytes(),
            &o_seq,
            &e_seq,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out70_1 = to_str(&sink).unwrap();
        assert!(h70_1.matched && h70_1.matched_lines == 1);
        assert!(out70_1.contains(&format!("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset {nul70})")));
        let o_par = argv_opts(&["-j4".to_string(), "(foo|qux)[0-9]*".to_string()]).unwrap();
        let e_par = Engine::new(&o_par).unwrap();
        sink.clear();
        let h70_4 = search_file(
            p70.as_bytes(),
            &o_par,
            &e_par,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h70_4.matched && h70_4.matched_lines == 1 && to_str(&sink).unwrap() == out70_1);
        // (c) >= 8 MiB with match at ~150 KiB (block 2), match at ~205 KiB (block 3), and NUL at ~210 KiB (block 3):
        //     256 KiB CHUNK read in -j1 and 4 MiB PAR_WINDOW read in -j4 both drain block 2 and stop before block 3!
        let p210 = path::join(&root, "nul210k.bin");
        let mut b210 = Vec::with_capacity(PAR_HUGE_MIN + 65536);
        while b210.len() < 153600 {
            b210.extend_from_slice(&line64[..]);
        }
        b210.extend_from_slice(&hit_ln[..]);
        while b210.len() < 209920 {
            b210.extend_from_slice(&line64[..]);
        }
        b210.extend_from_slice(&hit_ln[..]);
        while b210.len() < 215040 {
            b210.extend_from_slice(&line64[..]);
        }
        let nul210 = b210.len();
        b210.push(0);
        b210.push(NL);
        while b210.len() < PAR_HUGE_MIN + 4096 {
            b210.extend_from_slice(&line64[..]);
        }
        sys::Fs::write(&p210, &b210).unwrap();
        sink.clear();
        let h210_1 = search_file(
            p210.as_bytes(),
            &o_seq,
            &e_seq,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out210_1 = to_str(&sink).unwrap();
        assert!(h210_1.matched && h210_1.matched_lines == 1);
        assert!(out210_1.contains(&format!("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset {nul210})")));
        sink.clear();
        let h210_4 = search_file(
            p210.as_bytes(),
            &o_par,
            &e_par,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h210_4.matched && h210_4.matched_lines == 1 && to_str(&sink).unwrap() == out210_1);
    };
}

#[test]
fn torture_test_fixes_binary_c_json_uuu_late_nul_l_v_all_binary_files_without_match_gitignore_bom_p0_3_pipe_p2_18_cap_reuse()
 {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_torture").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // Explicit binary: -c counts past NUL; --json emits match records + real bytes_printed + binary_offset.
        let binp = path::join(&root, "exp.bin");
        let mut bd = "NEEDLE\naXb\nNEEDLE\n".as_bytes().to_vec();
        bd[8] = 0;
        sys::Fs::write(&binp, &bd).unwrap();
        let mut scratch = Vec::with_capacity(READ_BLOCK);
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let oc = argv_opts(&["-I".to_string(), "-c".to_string(), "NEEDLE".to_string()]).unwrap();
        let hc = search_file(
            binp.as_bytes(),
            &oc,
            &Engine::new(&oc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(hc.matched && hc.matched_lines == 2 && to_str(&sink).unwrap() == "2\n");
        sink.clear();
        let oj = argv_opts(&["--json".to_string(), "NEEDLE".to_string()]).unwrap();
        let hj = search_file(
            binp.as_bytes(),
            &oj,
            &Engine::new(&oj).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let js = to_str(&sink).unwrap();
        assert!(hj.matched && hj.matched_lines == 2 && hj.matches == 2 && hj.bytes_printed > 0);
        assert!(js.contains("\"binary_offset\":8"));
        assert!(js.contains("\"type\":\"match\""));
        assert!(js.contains(&format!("\"bytes_printed\":{}", hj.bytes_printed)));
        // Walked binary directory: --files-without-match exits 0 with empty stdout; -uuu emits notice (not raw NUL).
        let bdir = path::join(&root, "allbin");
        sys::Fs::make_dir_all(&bdir).unwrap();
        sys::Fs::write(&path::join(&bdir, "b.bin"), &bd).unwrap();
        let (m_fwm, _, _, o_fwm) = run_par_dir(
            &bdir,
            &argv_opts(&["--files-without-match".to_string(), "NEEDLE".to_string()]).unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(m_fwm && o_fwm.is_empty());
        let (m_u3, _, _, o_u3) = run_par_dir(
            &bdir,
            &argv_opts(&["-uuu".to_string(), "NEEDLE".to_string()]).unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(m_u3 && o_u3.contains("binary file matches"));
        let (m_u3c, _, _, o_u3c) = run_par_dir(
            &bdir,
            &argv_opts(&["-uuu".to_string(), "-c".to_string(), "NEEDLE".to_string()]).unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(m_u3c && o_u3c.contains(":2\n"));
        // Walked binary with late NUL >= 64 KiB: -l -v matches when first 64 KiB has an inverted match,
        // and skips when all pre-NUL chunks match so streaming reaches the NUL at >= 64 KiB (rg 16.0.0 parity).
        let ldir = path::join(&root, "late");
        sys::Fs::make_dir_all(&ldir).unwrap();
        let mut lb = Vec::with_capacity(72016);
        let line_v = "hello\n".as_bytes().to_vec();
        for _i in 0..12000 {
            for j in 0..line_v.len() {
                lb.push(line_v[j]);
            }
        }
        lb.push(0);
        lb.push(10);
        sys::Fs::write(&path::join(&ldir, "late.bin"), &lb).unwrap();
        let (m_lv, _, _, o_lv) = run_par_dir(
            &ldir,
            &argv_opts(&["-l".to_string(), "-v".to_string(), "NEEDLE".to_string()]).unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(m_lv && o_lv.contains("late.bin\n"));
        let (m_lv_all, _, _, o_lv_all) = run_par_dir(
            &ldir,
            &argv_opts(&["-l".to_string(), "-v".to_string(), "hello".to_string()]).unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(!m_lv_all && o_lv_all.is_empty());
        // UTF-8 BOM stripped from .gitignore.
        let gdir = path::join(&root, "bom");
        sys::Fs::make_dir_all(&path::join(&gdir, ".git")).unwrap();
        let mut gi: Vec<u8> = vec![239, 187, 191];
        let rule_v = "secret.txt\n".as_bytes().to_vec();
        for j in 0..rule_v.len() {
            gi.push(rule_v[j]);
        }
        sys::Fs::write(&path::join(&gdir, ".gitignore"), &gi).unwrap();
        sys::Fs::write(&path::join(&gdir, "secret.txt"), "HIT\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&gdir, "keep.txt"), "HIT\n".as_bytes()).unwrap();
        let (m_bom, _, _, o_bom) =
            run_par_dir(&gdir, &argv_opts(&["HIT".to_string()]).unwrap(), false, 2).unwrap();
        assert!(m_bom && o_bom.contains("keep.txt") && !o_bom.contains("secret.txt"));
        // read_lean_fd64 preserves warmed buffer capacity (> READ_BLOCK) on later small files.
        let bigf = path::join(&root, "med.txt");
        let mut med = vec![97; 100000];
        med[99999] = 10;
        sys::Fs::write(&bigf, &med).unwrap();
        let smallf = path::join(&root, "sm.txt");
        sys::Fs::write(&smallf, "hi\n".as_bytes()).unwrap();
        let mut reuse_buf = Vec::with_capacity(READ_BLOCK);
        let _ = close_load(read_lean(
            bigf.as_bytes(),
            &mut reuse_buf,
            ReadPolicy::default(),
        ));
        let grown_cap = reuse_buf.capacity();
        assert!(grown_cap >= 100000);
        let _ = close_load(read_lean(
            smallf.as_bytes(),
            &mut reuse_buf,
            ReadPolicy::default(),
        ));
        assert!(reuse_buf.capacity() == grown_cap && reuse_buf.len() == 3);
        // read_lean_fd64 never truncates short reads from a FIFO (POSIX mkfifo).
        let fifo_ok = if os::target_os() == 2 {
            true
        } else {
            let fifo = path::join(&root, "stream.fifo");
            let mut mk = sys::command("/usr/bin/env");
            sys::arg(&mut mk, "sh");
            sys::arg(&mut mk, "-c");
            sys::arg(
                &mut mk,
                &format!(
                    "mkfifo '{fifo}' && ( (seq 1 100000 > '{fifo}') </dev/null >/dev/null 2>&1 & )"
                ),
            );
            let _ = sys::Process::run_status(&mk).unwrap();
            let mut fbuf = Vec::with_capacity(READ_BLOCK);
            let mut fsink = Vec::new();
            let mut fctx = Ctx::new(0, 0);
            let of = argv_opts(&["-I".to_string(), "-N".to_string(), "99999".to_string()]).unwrap();
            let hf = search_file(
                fifo.as_bytes(),
                &of,
                &Engine::new(&of).unwrap(),
                false,
                PathOrigin::Explicit,
                &mut fbuf,
                &mut fsink,
                &mut fctx,
                SinkMode::Buffer,
            )
            .unwrap();
            hf.matched && to_str(&fsink).unwrap() == "99999\n"
        };
        assert!(fifo_ok);
    };
}

#[test]
fn p2_16_fifo_nul_streams_once_without_reopening_and_reports_its_offset() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        if os::target_os() >= 2 {
            return;
        }
        let root = os::temp_dir("/tmp", "b2_hgrep_fifo_nul").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let mut buf = Vec::with_capacity(READ_BLOCK);
        // Case 1: NUL past 64 KiB with an early match: streams 64 KiB blocks once (never reopens).
        let fifo1 = path::join(&root, "early.fifo");
        let o1 = argv_opts(&["-I".to_string(), "-N".to_string(), "early_hit".to_string()]).unwrap();
        let e1 = Engine::new(&o1).unwrap();
        let mut mk1 = sys::command("/usr/bin/env");
        sys::arg(&mut mk1, "sh");
        sys::arg(&mut mk1, "-c");
        sys::arg(
            &mut mk1,
            &format!(
                "mkfifo '{fifo1}' && ( ( {{ printf 'early_hit\\n'; head -c 70000 /dev/zero | tr '\\000' a; printf '\\nmid\\000nul\\nlate_hit\\n'; }} > '{fifo1}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk1).unwrap();
        let mut sink1 = Vec::new();
        let mut ctx1 = Ctx::new(0, 0);
        let h1 = search_file(
            fifo1.as_bytes(),
            &o1,
            &e1,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink1,
            &mut ctx1,
            SinkMode::Buffer,
        )
        .unwrap();
        let out1 = to_str(&sink1).unwrap();
        assert!(
            h1.matched
                && out1
                    == "early_hit\nbinary file matches (found \"\\0\" byte around offset 70014)\n"
        );
        // Case 2: NUL past 64 KiB, only a late match: binary notice without printing late_hit.
        let fifo2 = path::join(&root, "late.fifo");
        let o2 = argv_opts(&["-I".to_string(), "-N".to_string(), "late_hit".to_string()]).unwrap();
        let e2 = Engine::new(&o2).unwrap();
        let mut mk2 = sys::command("/usr/bin/env");
        sys::arg(&mut mk2, "sh");
        sys::arg(&mut mk2, "-c");
        sys::arg(
            &mut mk2,
            &format!(
                "mkfifo '{fifo2}' && ( ( {{ printf 'early_hit\\n'; head -c 70000 /dev/zero | tr '\\000' a; printf '\\nmid\\000nul\\nlate_hit\\n'; }} > '{fifo2}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk2).unwrap();
        let mut sink2 = Vec::new();
        let mut ctx2 = Ctx::new(0, 0);
        let h2 = search_file(
            fifo2.as_bytes(),
            &o2,
            &e2,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink2,
            &mut ctx2,
            SinkMode::Buffer,
        )
        .unwrap();
        let out2 = to_str(&sink2).unwrap();
        assert!(
            h2.matched && out2 == "binary file matches (found \"\\0\" byte around offset 70014)\n"
        );
        // Case 3: NUL inside the first 64 KiB, match after it: binary notice, no pre-NUL lines.
        let fifo3 = path::join(&root, "earlynul.fifo");
        let o3 = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "early_hit|late_hit".to_string(),
        ])
        .unwrap();
        let e3 = Engine::new(&o3).unwrap();
        let mut mk3 = sys::command("/usr/bin/env");
        sys::arg(&mut mk3, "sh");
        sys::arg(&mut mk3, "-c");
        sys::arg(
            &mut mk3,
            &format!(
                "mkfifo '{fifo3}' && ( ( {{ printf 'early_hit\\n\\000late_hit\\n'; }} > '{fifo3}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk3).unwrap();
        let mut sink3 = Vec::new();
        let mut ctx3 = Ctx::new(0, 0);
        let h3 = search_file(
            fifo3.as_bytes(),
            &o3,
            &e3,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink3,
            &mut ctx3,
            SinkMode::Buffer,
        )
        .unwrap();
        let out3 = to_str(&sink3).unwrap();
        assert!(
            h3.matched && out3 == "binary file matches (found \"\\0\" byte around offset 10)\n"
        );
        assert!(!out3.contains("early_hit"));
        // Case 4: NUL inside the first 64 KiB, no match: quiet miss with empty output.
        let fifo4 = path::join(&root, "earlynul_miss.fifo");
        let o4 =
            argv_opts(&["-I".to_string(), "-N".to_string(), "absent_xyz".to_string()]).unwrap();
        let e4 = Engine::new(&o4).unwrap();
        let mut mk4 = sys::command("/usr/bin/env");
        sys::arg(&mut mk4, "sh");
        sys::arg(&mut mk4, "-c");
        sys::arg(
            &mut mk4,
            &format!(
                "mkfifo '{fifo4}' && ( ( {{ printf 'early_hit\\n\\000late_hit\\n'; }} > '{fifo4}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk4).unwrap();
        let mut sink4 = Vec::new();
        let mut ctx4 = Ctx::new(0, 0);
        let h4 = search_file(
            fifo4.as_bytes(),
            &o4,
            &e4,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink4,
            &mut ctx4,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h4.matched && sink4.is_empty());
        // Case 5: explicit -B/-C/--passthru on a binary FIFO only looks at the pre-NUL prefix.
        let fifo5b = path::join(&root, "prefixB.fifo");
        let o5b = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-B".to_string(),
            "2".to_string(),
            "match".to_string(),
        ])
        .unwrap();
        let e5b = Engine::new(&o5b).unwrap();
        let mut mk5b = sys::command("/usr/bin/env");
        sys::arg(&mut mk5b, "sh");
        sys::arg(&mut mk5b, "-c");
        sys::arg(
            &mut mk5b,
            &format!(
                "mkfifo '{fifo5b}' && ( ( printf 'a\\000match\\n' > '{fifo5b}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk5b).unwrap();
        let mut sink5b = Vec::new();
        let mut ctx5b = Ctx::new(o5b.before, o5b.after);
        let h5b = search_file(
            fifo5b.as_bytes(),
            &o5b,
            &e5b,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink5b,
            &mut ctx5b,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h5b.matched && sink5b.is_empty());
        let fifo5c = path::join(&root, "prefixC.fifo");
        let o5c = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-C".to_string(),
            "2".to_string(),
            "match".to_string(),
        ])
        .unwrap();
        let e5c = Engine::new(&o5c).unwrap();
        let mut mk5c = sys::command("/usr/bin/env");
        sys::arg(&mut mk5c, "sh");
        sys::arg(&mut mk5c, "-c");
        sys::arg(
            &mut mk5c,
            &format!(
                "mkfifo '{fifo5c}' && ( ( printf 'a\\000match\\n' > '{fifo5c}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk5c).unwrap();
        let mut sink5c = Vec::new();
        let mut ctx5c = Ctx::new(o5c.before, o5c.after);
        let h5c = search_file(
            fifo5c.as_bytes(),
            &o5c,
            &e5c,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink5c,
            &mut ctx5c,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h5c.matched && sink5c.is_empty());
        let fifo5p = path::join(&root, "prefixP.fifo");
        let o5p = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "--passthru".to_string(),
            "match".to_string(),
        ])
        .unwrap();
        let e5p = Engine::new(&o5p).unwrap();
        let mut mk5p = sys::command("/usr/bin/env");
        sys::arg(&mut mk5p, "sh");
        sys::arg(&mut mk5p, "-c");
        sys::arg(
            &mut mk5p,
            &format!(
                "mkfifo '{fifo5p}' && ( ( printf 'a\\000match\\n' > '{fifo5p}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk5p).unwrap();
        let mut sink5p = Vec::new();
        let mut ctx5p = Ctx::new(o5p.before, o5p.after);
        let h5p = search_file(
            fifo5p.as_bytes(),
            &o5p,
            &e5p,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink5p,
            &mut ctx5p,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h5p.matched && sink5p.is_empty());
        let fifo5q = path::join(&root, "prefixQ.fifo");
        let o5q = argv_opts(&[
            "-q".to_string(),
            "-B".to_string(),
            "2".to_string(),
            "match".to_string(),
        ])
        .unwrap();
        let e5q = Engine::new(&o5q).unwrap();
        let mut mk5q = sys::command("/usr/bin/env");
        sys::arg(&mut mk5q, "sh");
        sys::arg(&mut mk5q, "-c");
        sys::arg(
            &mut mk5q,
            &format!(
                "mkfifo '{fifo5q}' && ( ( printf 'a\\000match\\n' > '{fifo5q}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk5q).unwrap();
        let mut sink5q = Vec::new();
        let mut ctx5q = Ctx::new(o5q.before, o5q.after);
        let h5q = search_file(
            fifo5q.as_bytes(),
            &o5q,
            &e5q,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink5q,
            &mut ctx5q,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h5q.matched && sink5q.is_empty());
        let fifo5l = path::join(&root, "prefixL.fifo");
        let o5l = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-l".to_string(),
            "-B".to_string(),
            "2".to_string(),
            "match".to_string(),
        ])
        .unwrap();
        let e5l = Engine::new(&o5l).unwrap();
        let mut mk5l = sys::command("/usr/bin/env");
        sys::arg(&mut mk5l, "sh");
        sys::arg(&mut mk5l, "-c");
        sys::arg(
            &mut mk5l,
            &format!(
                "mkfifo '{fifo5l}' && ( ( printf 'a\\000match\\n' > '{fifo5l}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk5l).unwrap();
        let mut sink5l = Vec::new();
        let mut ctx5l = Ctx::new(o5l.before, o5l.after);
        let h5l = search_file(
            fifo5l.as_bytes(),
            &o5l,
            &e5l,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink5l,
            &mut ctx5l,
            SinkMode::Buffer,
        )
        .unwrap();
        let out5l = to_str(&sink5l).unwrap();
        assert!(h5l.matched && out5l.contains(&fifo5l));
        let fifo5w = path::join(&root, "prefixW.fifo");
        let o5w = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "--files-without-match".to_string(),
            "-B".to_string(),
            "2".to_string(),
            "match".to_string(),
        ])
        .unwrap();
        let e5w = Engine::new(&o5w).unwrap();
        let mut mk5w = sys::command("/usr/bin/env");
        sys::arg(&mut mk5w, "sh");
        sys::arg(&mut mk5w, "-c");
        sys::arg(
            &mut mk5w,
            &format!(
                "mkfifo '{fifo5w}' && ( ( printf 'a\\000match\\n' > '{fifo5w}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk5w).unwrap();
        let mut sink5w = Vec::new();
        let mut ctx5w = Ctx::new(o5w.before, o5w.after);
        let h5w = search_file(
            fifo5w.as_bytes(),
            &o5w,
            &e5w,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink5w,
            &mut ctx5w,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h5w.matched && sink5w.is_empty());
        let fifo5m = path::join(&root, "prefixM.fifo");
        let o5m = argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-B".to_string(),
            "2".to_string(),
            "match".to_string(),
        ])
        .unwrap();
        let e5m = Engine::new(&o5m).unwrap();
        let mut mk5m = sys::command("/usr/bin/env");
        sys::arg(&mut mk5m, "sh");
        sys::arg(&mut mk5m, "-c");
        sys::arg(
            &mut mk5m,
            &format!(
                "mkfifo '{fifo5m}' && ( ( printf 'match\\000\\n' > '{fifo5m}' ) </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk5m).unwrap();
        let mut sink5m = Vec::new();
        let mut ctx5m = Ctx::new(o5m.before, o5m.after);
        let h5m = search_file(
            fifo5m.as_bytes(),
            &o5m,
            &e5m,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink5m,
            &mut ctx5m,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h5m.matched);
        // Case 6: UTF-16LE FIFO streams pre-NUL matches and reports the decoded NUL offset.
        let src6 = path::join(&root, "u16_src.bin");
        let mut u16_b: Vec<u8> = vec![0xFF, 0xFE];
        for _i in 0..4500 {
            for b in "alpha line\n".as_bytes() {
                u16_b.push(*b);
                u16_b.push(0);
            }
        }
        u16_b.push(0);
        u16_b.push(0);
        for b in "tail\n".as_bytes() {
            u16_b.push(*b);
            u16_b.push(0);
        }
        sys::Fs::write(&src6, &u16_b).unwrap();
        let fifo6 = path::join(&root, "u16.fifo");
        let o6 =
            argv_opts(&["-I".to_string(), "-N".to_string(), "alpha line".to_string()]).unwrap();
        let e6 = Engine::new(&o6).unwrap();
        let mut mk6 = sys::command("/usr/bin/env");
        sys::arg(&mut mk6, "sh");
        sys::arg(&mut mk6, "-c");
        sys::arg(
            &mut mk6,
            &format!(
                "mkfifo '{fifo6}' && ( (cat '{src6}' > '{fifo6}') </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk6).unwrap();
        let mut sink6 = Vec::new();
        let mut ctx6 = Ctx::new(0, 0);
        let h6 = search_file(
            fifo6.as_bytes(),
            &o6,
            &e6,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink6,
            &mut ctx6,
            SinkMode::Buffer,
        )
        .unwrap();
        let out6 = to_str(&sink6).unwrap();
        assert!(h6.matched);
        assert!(out6.contains("alpha line\n"));
        assert!(out6.contains("binary file matches (found \"\\0\" byte around offset 49500)"));
        assert!(!out6.contains("tail"));
        // Case 7: a UTF-16LE FIFO bigger than HEAD_MAX still decodes its unread raw tail after
        // the decoded NUL stops the prefix pass, so a late match is found.
        let src7 = path::join(&root, "u16_tail_src.bin");
        let mut u16_7: Vec<u8> = vec![0xFF, 0xFE];
        u16_7.push(0x61);
        u16_7.push(0);
        u16_7.push(0);
        u16_7.push(0);
        for _i in 0..5000 {
            u16_7.push(0x78);
            u16_7.push(0);
        }
        for b in "\nmatch\n".as_bytes() {
            u16_7.push(*b);
            u16_7.push(0);
        }
        sys::Fs::write(&src7, &u16_7).unwrap();
        let fifo7 = path::join(&root, "u16_tail.fifo");
        let o7 = argv_opts(&["-I".to_string(), "-N".to_string(), "match".to_string()]).unwrap();
        let e7 = Engine::new(&o7).unwrap();
        let mut mk7 = sys::command("/usr/bin/env");
        sys::arg(&mut mk7, "sh");
        sys::arg(&mut mk7, "-c");
        sys::arg(
            &mut mk7,
            &format!(
                "mkfifo '{fifo7}' && ( (cat '{src7}' > '{fifo7}') </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk7).unwrap();
        let mut sink7 = Vec::new();
        let mut ctx7 = Ctx::new(0, 0);
        let h7 = search_file(
            fifo7.as_bytes(),
            &o7,
            &e7,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink7,
            &mut ctx7,
            SinkMode::Buffer,
        )
        .unwrap();
        let out7 = to_str(&sink7).unwrap();
        assert!(h7.matched);
        assert_eq!(
            out7,
            "binary file matches (found \"\\0\" byte around offset 1)\n"
        );
        // Case 8: a UTF-8 BOM-stripped FIFO whose carry starts with FF FE is not re-sniffed as
        // UTF-16; the NUL offset stays relative to the stripped text.
        let src8 = path::join(&root, "bom_then_fffe.bin");
        let mut b8: Vec<u8> = vec![0xEF, 0xBB, 0xBF, 0xFF, 0xFE];
        for b in "\nmatch\n".as_bytes() {
            b8.push(*b);
        }
        b8.push(0);
        b8.push(0x78);
        b8.push(0x0A);
        sys::Fs::write(&src8, &b8).unwrap();
        let fifo8 = path::join(&root, "bom_then_fffe.fifo");
        let o8 = argv_opts(&["-I".to_string(), "-N".to_string(), "match".to_string()]).unwrap();
        let e8 = Engine::new(&o8).unwrap();
        let mut mk8 = sys::command("/usr/bin/env");
        sys::arg(&mut mk8, "sh");
        sys::arg(&mut mk8, "-c");
        sys::arg(
            &mut mk8,
            &format!(
                "mkfifo '{fifo8}' && ( (cat '{src8}' > '{fifo8}') </dev/null >/dev/null 2>&1 & )"
            ),
        );
        let _ = sys::Process::run_status(&mk8).unwrap();
        let mut sink8 = Vec::new();
        let mut ctx8 = Ctx::new(0, 0);
        let h8 = search_file(
            fifo8.as_bytes(),
            &o8,
            &e8,
            false,
            PathOrigin::Explicit,
            &mut buf,
            &mut sink8,
            &mut ctx8,
            SinkMode::Buffer,
        )
        .unwrap();
        let out8 = to_str(&sink8).unwrap();
        assert!(h8.matched);
        assert_eq!(
            out8,
            "binary file matches (found \"\\0\" byte around offset 9)\n"
        );
    };
}

#[test]
fn a_dt_reg_read_whose_first_chunk_is_short_is_never_truncated_proc_seq_file_fuse_nfs() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        if os::target_os() == 2 {
            return;
        }
        let root = os::temp_dir("/tmp", "b2_hgrep_shortreg").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // A FIFO stands in for any descriptor the walker saw as `DT_REG` that still hands out
        // short chunks: its first read returns only the 3000 bytes written before the pause.
        let fifo = path::join(&root, "short.fifo");
        let mut mk = sys::command("/usr/bin/env");
        sys::arg(&mut mk, "sh");
        sys::arg(&mut mk, "-c");
        sys::arg(
            &mut mk,
            &format!(
                "mkfifo '{fifo}' && ( (head -c 3000 /dev/zero | tr '\\000' a; sleep 0.3; printf 'TAIL\\n') > '{fifo}' </dev/null 2>/dev/null & )"
            ),
        );
        let _ = sys::Process::run_status(&mk).unwrap();
        let mut buf = Vec::with_capacity(READ_BLOCK);
        let tag = close_load(read_lean(
            fifo.as_bytes(),
            &mut buf,
            ReadPolicy {
                expect_reg: true,
                ..ReadPolicy::default()
            },
        ));
        assert!(matches!(tag, LoadTag::Whole));
        assert!(buf.len() == 3005 && &buf[3000..3005] == b"TAIL\n");
        // Linux `/proc` entries are `DT_REG` with `st_size == 0` and return ~4 KiB per read.
        if os::target_os() == 0 {
            let mut maps = Vec::with_capacity(READ_BLOCK);
            let _ = close_load(read_lean(
                "/proc/self/smaps".as_bytes(),
                &mut maps,
                ReadPolicy {
                    expect_reg: true,
                    ..ReadPolicy::default()
                },
            ));
            assert!(maps.len() > 8192 && maps[maps.len() - 1] == 10);
        }
    };
}

#[test]
fn regression_parallel_context_seam_late_nul_rewind_binary_offset_and_json_avx2_escapes() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_rc").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 2.4 MiB file with hits straddling 128K/512K window seams.
        let cf = path::join(&root, "ctx.txt");
        let mut cb = Vec::with_capacity(2500000);
        let mut ln: usize = 0;
        while cb.len() < 2400000 {
            ln += 1;
            let off = cb.len();
            if (524180..=524400).contains(&off) || (1048480..=1048700).contains(&off) {
                cb.extend_from_slice("SEAM_HIT_".as_bytes());
                push_u64(&mut cb, ln);
                cb.extend_from_slice(" payload line\n".as_bytes());
            } else {
                cb.extend_from_slice("pad_line_".as_bytes());
                push_u64(&mut cb, ln);
                cb.extend_from_slice(" ordinary filler text here\n".as_bytes());
            }
        }
        sys::Fs::write(&cf, &cb[..]).unwrap();
        let mut s1 = Vec::new();
        let mut s8 = Vec::new();
        let mut sc = Vec::with_capacity(READ_BLOCK);
        let mut c1 = Ctx::new(3, 3);
        let mut c8 = Ctx::new(3, 3);
        let o1 = argv_opts(&[
            "-I".to_string(),
            "-j1".to_string(),
            "-C3".to_string(),
            "-n".to_string(),
            "SEAM_HIT".to_string(),
        ])
        .unwrap();
        let o8 = argv_opts(&[
            "-I".to_string(),
            "-j8".to_string(),
            "-C3".to_string(),
            "-n".to_string(),
            "SEAM_HIT".to_string(),
        ])
        .unwrap();
        let _ = search_file(
            cf.as_bytes(),
            &o1,
            &Engine::new(&o1).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut s1,
            &mut c1,
            SinkMode::Buffer,
        )
        .unwrap();
        let _ = search_file(
            cf.as_bytes(),
            &o8,
            &Engine::new(&o8).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut s8,
            &mut c8,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(to_str(&s1).unwrap() == to_str(&s8).unwrap() && !s1.is_empty());
        // Late NUL right past a 64 KiB boundary must report identical `binary_offset` on -j1 and -j8.
        let nf = path::join(&root, "nul.bin");
        let mut nb = Vec::with_capacity(2700000);
        for _ in 0..40000 {
            nb.extend_from_slice("clean line zero hits padding 0123456789abcdef\n".as_bytes());
        }
        let nul_off = nb.len() + 13;
        nb.extend_from_slice("nul_line_here".as_bytes());
        nb.push(0);
        nb.extend_from_slice("after\n".as_bytes());
        for _ in 0..18000 {
            nb.extend_from_slice("tail line after nul padding 0123456789abcdef!\n".as_bytes());
        }
        let mut nv = nb[..].to_vec();
        let tag_v = "PRE_HIT".as_bytes().to_vec();
        for j in 0..tag_v.len() {
            nv[100000 + j] = tag_v[j];
        }
        sys::Fs::write(&nf, &nv).unwrap();
        let oj1 = argv_opts(&[
            "-j1".to_string(),
            "--json".to_string(),
            "PRE_HIT".to_string(),
        ])
        .unwrap();
        let oj8 = argv_opts(&[
            "-j8".to_string(),
            "--json".to_string(),
            "PRE_HIT".to_string(),
        ])
        .unwrap();
        let mut j1 = Vec::new();
        let mut j8 = Vec::new();
        let mut jc1 = Ctx::new(0, 0);
        let mut jc8 = Ctx::new(0, 0);
        let _ = search_file(
            nf.as_bytes(),
            &oj1,
            &Engine::new(&oj1).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut j1,
            &mut jc1,
            SinkMode::Buffer,
        )
        .unwrap();
        let _ = search_file(
            nf.as_bytes(),
            &oj8,
            &Engine::new(&oj8).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut j8,
            &mut jc8,
            SinkMode::Buffer,
        )
        .unwrap();
        let needle_bo = format!("\"binary_offset\":{nul_off}");
        assert!(text::contains(&to_str(&j1).unwrap(), &needle_bo));
        assert!(text::contains(&to_str(&j8).unwrap(), &needle_bo));
        // AVX2 JSON escaping beyond 128-byte lane width.
        let mut jb = Vec::new();
        let mut raw_j = Vec::new();
        for _ in 0..140 {
            raw_j.push(b'a');
        }
        raw_j.push(b'"');
        raw_j.push(b'\\');
        raw_j.push(9);
        raw_j.push(1);
        json::push_str_bytes(&mut jb, &raw_j[..]);
        let jtxt = to_str(&jb).unwrap();
        assert!(jtxt.contains("aaaa\\\"\\\\\\t\\u0001"));
    };
}

#[test]
fn regression_utf_16le_utf_16be_and_utf_8_bom_auto_transcoding_and_e_none() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_u16").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let units: Vec<u16> = vec![
            105, 100, 44, 110, 97, 109, 101, 10, 49, 44, 97, 108, 105, 99, 101, 32, 55357, 56960,
            32, 99, 97, 102, 233, 10,
        ];
        let mut le_b: Vec<u8> = vec![255, 254];
        let mut be_b: Vec<u8> = vec![254, 255];
        for i in 0..units.len() {
            let u = units[i];
            let lo = (u & 255) as u8;
            let hi = (u >> 8) as u8;
            le_b.push(lo);
            le_b.push(hi);
            be_b.push(hi);
            be_b.push(lo);
        }
        let le_p = path::join(&root, "le.csv");
        let be_p = path::join(&root, "be.csv");
        let u8_p = path::join(&root, "u8.txt");
        let nul_p = path::join(&root, "nul_le.csv");
        sys::Fs::write(&le_p, &le_b).unwrap();
        sys::Fs::write(&be_p, &be_b).unwrap();
        let mut u8_b: Vec<u8> = vec![239, 187, 191];
        let id_v = "id,name\n".as_bytes().to_vec();
        for i in 0..id_v.len() {
            u8_b.push(id_v[i]);
        }
        sys::Fs::write(&u8_p, &u8_b).unwrap();
        let nul_le: Vec<u8> = vec![255, 254, 104, 0, 105, 0, 0, 0, 120, 0, 10, 0];
        sys::Fs::write(&nul_p, &nul_le).unwrap();
        let mut sc = Vec::with_capacity(READ_BLOCK);
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let o_nb = argv_opts(&[
            "-I".to_string(),
            "-n".to_string(),
            "-b".to_string(),
            "alice".to_string(),
        ])
        .unwrap();
        let e_nb = Engine::new(&o_nb).unwrap();
        let h_le = search_file(
            le_p.as_bytes(),
            &o_nb,
            &e_nb,
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_le.matched && to_str(&sink).unwrap() == "2:8:1,alice 🚀 café\n");
        sink.clear();
        let h_be = search_file(
            be_p.as_bytes(),
            &o_nb,
            &e_nb,
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_be.matched && to_str(&sink).unwrap() == "2:8:1,alice 🚀 café\n");
        let o_q = argv_opts(&["-q".to_string(), "café".to_string()]).unwrap();
        sink.clear();
        let h_q = search_file(
            le_p.as_bytes(),
            &o_q,
            &Engine::new(&o_q).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_q.matched);
        let o_none = argv_opts(&[
            "-I".to_string(),
            "-E".to_string(),
            "none".to_string(),
            "alice".to_string(),
        ])
        .unwrap();
        sink.clear();
        let h_none = search_file(
            le_p.as_bytes(),
            &o_none,
            &Engine::new(&o_none).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h_none.matched);
        let o_id = argv_opts(&[
            "-I".to_string(),
            "-n".to_string(),
            "-b".to_string(),
            "^id".to_string(),
        ])
        .unwrap();
        sink.clear();
        let h_u8 = search_file(
            u8_p.as_bytes(),
            &o_id,
            &Engine::new(&o_id).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut sc,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_u8.matched && to_str(&sink).unwrap() == "1:0:id,name\n");
        let (wm, _, _, wout) =
            run_par_dir(&root, &argv_opts(&["alice".to_string()]).unwrap(), false, 2).unwrap();
        assert!(wm && wout.contains("le.csv") && wout.contains("be.csv"));
        let (wn, _, _, _) =
            run_par_dir(&root, &argv_opts(&["hi".to_string()]).unwrap(), false, 2).unwrap();
        assert!(!wn);
        let mut st_u16 = Utf16State::new(false);
        let mut dec = Vec::new();
        let p1: Vec<u8> = vec![61, 216, 128];
        let p2: Vec<u8> = vec![222, 65];
        transcode_utf16_chunk(&mut st_u16, &p1[..], false, &mut dec);
        transcode_utf16_chunk(&mut st_u16, &p2[..], true, &mut dec);
        let dv = &dec[..];
        assert!(dv.len() == 7 && dv[4] == 239 && dv[5] == 191 && dv[6] == 189);
        assert!(text::starts_with(&to_str(&dec).unwrap(), "🚀"));
    };
}

#[test]
fn final_crush_walk_f_file_pattern_files_empty_f_g_over_t_t_t_hidden_file_q_j4_walked_binary_utf16()
{
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_fcrush").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::make_dir_all(&path::join(&root, "sub")).unwrap();
        sys::Fs::make_dir_all(&path::join(&root, ".hdir")).unwrap();
        sys::Fs::write(
            &path::join(&root, "a.txt"),
            "foo 1\nbar 2\nFOO 3\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(&path::join(&root, ".hidden.txt"), "foo hidden\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, ".hdir/in.txt"), "foo hdir\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "ign.txt"), "foo ign\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, ".ignore"), "ign.txt\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "sub/nested.rs"), "foo rs\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "p1.pat"), "foo\r\nbar\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "upper.pat"), "FOO\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "empty.pat"), "".as_bytes()).unwrap();
        // 1. -f / --file loading, CRLF stripping, -S smart-case re-resolution, and missing file refusal.
        let mut o_f = argv_opts(&[
            "-f".to_string(),
            path::join(&root, "p1.pat"),
            path::join(&root, "a.txt"),
        ])
        .unwrap();
        let _ = load_pattern_files(&mut o_f).unwrap();
        assert!(o_f.patterns.len() == 2 && o_f.patterns[0] == "foo" && o_f.patterns[1] == "bar");
        let up_path = path::join(&root, "upper.pat");
        let mut o_su = argv_opts(&[
            "-S".to_string(),
            format!("--file={up_path}"),
            path::join(&root, "a.txt"),
        ])
        .unwrap();
        let _ = load_pattern_files(&mut o_su).unwrap();
        assert!(!o_su.ignore_case);
        let mut o_sl = argv_opts(&[
            "-S".to_string(),
            "-f".to_string(),
            path::join(&root, "p1.pat"),
            path::join(&root, "a.txt"),
        ])
        .unwrap();
        let _ = load_pattern_files(&mut o_sl).unwrap();
        assert!(o_sl.ignore_case);
        let mut o_miss = argv_opts(&[
            "-f".to_string(),
            path::join(&root, "nope.pat"),
            path::join(&root, "a.txt"),
        ])
        .unwrap();
        let miss_err = match (|| -> Result<bool, Fault> {
            let _ = load_pattern_files(&mut o_miss)?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Fault::Usage { .. }) => true,
            Err(e) => panic!("{e:?}"),
        };
        assert!(miss_err);
        // 2. Empty -f short-circuits when !invert (matching rg --files-without-match / --json), matches all under -v.
        let r_ef = run_with_args(
            &[
                "--files-without-match".to_string(),
                "-f".to_string(),
                path::join(&root, "empty.pat"),
                path::join(&root, "a.txt"),
            ],
            &Vec::new(),
        )
        .unwrap();
        assert!(!r_ef.matched);
        let r_m0 = run_with_args(
            &[
                "-m".to_string(),
                "0".to_string(),
                "--json".to_string(),
                "foo".to_string(),
                path::join(&root, "a.txt"),
            ],
            &Vec::new(),
        )
        .unwrap();
        assert!(!r_m0.matched);
        // 3. -t txt whitelists `.hidden.txt` while still honoring `.ignore` and skipping `.hdir/`, and `-g` overrides `-T`.
        let o_t = argv_opts(&[
            "-l".to_string(),
            "-t".to_string(),
            "txt".to_string(),
            "foo".to_string(),
        ])
        .unwrap();
        let mut tt = Totals::default();
        let mut st_buf = Vec::new();
        let mut ct = Ctx::new(0, 0);
        let _ = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &o_t,
            &Engine::new(&o_t).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tt,
            &mut st_buf,
            &mut ct,
        )
        .unwrap();
        let out_t = to_str(&st_buf).unwrap();
        assert!(out_t.contains(".hidden.txt") && out_t.contains("a.txt"));
        assert!(!out_t.contains("ign.txt") && !out_t.contains(".hdir"));
        let o_gt = argv_opts(&[
            "-l".to_string(),
            "-T".to_string(),
            "txt".to_string(),
            "-g".to_string(),
            "*.txt".to_string(),
            "foo".to_string(),
        ])
        .unwrap();
        let mut tgt = Totals::default();
        let mut sgt = Vec::new();
        let mut cgt = Ctx::new(0, 0);
        let ex_gt = {
            let _layers = layers(&["EmptyEnv"]);
            walk_opts(
                std::slice::from_ref(&root),
                &o_gt,
                walker::GitIgnorePolicy::RepoOnly,
            )
        };
        let _ = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &ex_gt.excludes[..],
            &o_gt,
            &Engine::new(&o_gt).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tgt,
            &mut sgt,
            &mut cgt,
        )
        .unwrap();
        assert!(text::contains(&to_str(&sgt).unwrap(), "a.txt"));
        let o_gs = argv_opts(&[
            "-l".to_string(),
            "-g".to_string(),
            "**/sub/*".to_string(),
            "foo".to_string(),
        ])
        .unwrap();
        let mut tgs = Totals::default();
        let mut sgs = Vec::new();
        let mut cgs = Ctx::new(0, 0);
        let ex_gs = {
            let _layers = layers(&["EmptyEnv"]);
            walk_opts(
                std::slice::from_ref(&root),
                &o_gs,
                walker::GitIgnorePolicy::RepoOnly,
            )
        };
        let _ = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &ex_gs.excludes[..],
            &o_gs,
            &Engine::new(&o_gs).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tgs,
            &mut sgs,
            &mut cgs,
        )
        .unwrap();
        let out_gs = to_str(&sgs).unwrap();
        assert!(out_gs.contains(&t_host_path("sub/nested.rs")) && !out_gs.contains("a.txt"));
        // 4. `-q -j4 --sort=path` always records `matched == true` even when a nested subdir cancels workers early.
        let o_q = argv_opts(&[
            "-q".to_string(),
            "-t".to_string(),
            "rust".to_string(),
            "-j".to_string(),
            "4".to_string(),
            "--sort=path".to_string(),
            "(?i)foo".to_string(),
        ])
        .unwrap();
        let mut tq = Totals::default();
        let mut sq = Vec::new();
        let mut cq = Ctx::new(0, 0);
        let rq = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &o_q,
            &Engine::new(&o_q).unwrap(),
            false,
            4,
            SinkMode::Buffer,
            &mut tq,
            &mut sq,
            &mut cq,
        )
        .unwrap();
        assert!(rq.matched && !rq.had_error);
        // 5. Walked `--binary` on a UTF-16LE file with embedded NUL reports `binary file matches`.
        let mut u16_nul: Vec<u8> = vec![0xFF, 0xFE];
        for b in "hello\n".as_bytes() {
            u16_nul.push(*b);
            u16_nul.push(0);
        }
        u16_nul.push(0);
        u16_nul.push(0);
        for b in "tail\n".as_bytes() {
            u16_nul.push(*b);
            u16_nul.push(0);
        }
        sys::Fs::write(&path::join(&root, "u16nul.txt"), &u16_nul).unwrap();
        let o_bin = argv_opts(&[
            "--binary".to_string(),
            "-H".to_string(),
            "hello".to_string(),
        ])
        .unwrap();
        let mut tb = Totals::default();
        let mut sb = Vec::new();
        let mut cb = Ctx::new(0, 0);
        let _ = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &o_bin,
            &Engine::new(&o_bin).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tb,
            &mut sb,
            &mut cb,
        )
        .unwrap();
        assert!(text::contains(
            &to_str(&sb).unwrap(),
            "u16nul.txt: binary file matches"
        ));
    };
}

#[test]
fn t_40_40_speed_paths_lazy_nul_c_whole_mmap_a_b_context_nul_safety_fused_json_and_adaptive_1b_2b_scanner()
 {
    // 1. Adaptive 1-byte (c1 -> c2) -> 2-byte exact literal scanner across 256B/128B/32B/EOF boundaries.
    let mut hay = Vec::with_capacity(6000);
    for _i in 0..20 {
        hay.extend_from_slice("O_filler_line_without_match_here_0123456789\n".as_bytes());
    }
    for _i in 0..80 {
        hay.extend_from_slice("plain_ascii_padding_line_for_256b_simd_loop\n".as_bytes());
    }
    hay.extend_from_slice("hit_O_P: RARE_NOPE at_end\n".as_bytes());
    for _i in 0..20 {
        hay.extend_from_slice("f_only_and_n_only_filler_for_pair_fallback\n".as_bytes());
    }
    hay.extend_from_slice("fn real_match()\n".as_bytes());
    let hdata = &hay[..];
    let o_np = argv_opts(&["-c".to_string(), "RARE_NOPE".to_string()]).unwrap();
    assert_eq!(
        count_block(hdata, &o_np, &Engine::new(&o_np).unwrap(), None).unwrap(),
        1
    );
    let o_fn = argv_opts(&["-c".to_string(), "fn ".to_string()]).unwrap();
    assert_eq!(
        count_block(hdata, &o_fn, &Engine::new(&o_fn).unwrap(), None).unwrap(),
        1
    );
    let o_fn_s = argv_opts(&["fn ".to_string()]).unwrap();
    let sc_fn = scan_block(hdata, &o_fn_s, &Engine::new(&o_fn_s).unwrap(), None, false).unwrap();
    assert!(sc_fn.lines.len() == 1 && sc_fn.lines[0].start < hdata.len());
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_40_40").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 3. >= 2 MiB explicit file: lazy-NUL -c (clean + late NUL convert(0) + -a + -m + -w) & -l.
        let p_cnt = path::join(&root, "huge_cnt.bin");
        let mut b_cnt = Vec::with_capacity(2200000);
        for _i in 0..46600 {
            push_s(
                &mut b_cnt,
                "normal filler line with some words 0123456789\n",
            );
        }
        push_s(&mut b_cnt, "NEEDLE");
        b_cnt.push(0);
        push_s(&mut b_cnt, "NEEDLE\n");
        push_s(&mut b_cnt, "NEEDLE");
        b_cnt.push(0);
        push_s(&mut b_cnt, "other\n");
        push_s(&mut b_cnt, "other");
        b_cnt.push(0);
        push_s(&mut b_cnt, "NEEDLE\n");
        sys::Fs::write(&p_cnt, &b_cnt).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        // Explicit -c counts raw lines (only `\n` breaks a line, as rg 16 does): 3 lines.
        let o_c = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-c".to_string(),
            "NEEDLE".to_string(),
        ])
        .unwrap();
        let h_c = search_file(
            p_cnt.as_bytes(),
            &o_c,
            &Engine::new(&o_c).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_c.matched && h_c.matched_lines == 3 && to_str(&sink).unwrap() == "3\n");
        // `-a -c` keeps raw lines (3 lines).
        sink.clear();
        let o_ca = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-a".to_string(),
            "-c".to_string(),
            "NEEDLE".to_string(),
        ])
        .unwrap();
        let h_ca = search_file(
            p_cnt.as_bytes(),
            &o_ca,
            &Engine::new(&o_ca).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_ca.matched && h_ca.matched_lines == 3 && to_str(&sink).unwrap() == "3\n");
        // `-c -m2 -w` stops at 2 conceptual lines and treats NUL as non-word boundary.
        sink.clear();
        let o_cm = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-c".to_string(),
            "-m2".to_string(),
            "-w".to_string(),
            "NEEDLE".to_string(),
        ])
        .unwrap();
        let h_cm = search_file(
            p_cnt.as_bytes(),
            &o_cm,
            &Engine::new(&o_cm).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_cm.matched && h_cm.matched_lines == 2 && to_str(&sink).unwrap() == "2\n");
        // `-l` finds late match via 256 KiB L2-hot read().
        sink.clear();
        let o_l = argv_opts(&["-j1".to_string(), "-l".to_string(), "NEEDLE".to_string()]).unwrap();
        let h_l = search_file(
            p_cnt.as_bytes(),
            &o_l,
            &Engine::new(&o_l).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_l.matched && text::contains(&to_str(&sink).unwrap(), "huge_cnt.bin"));
        // 4. >= 2 MiB explicit file: whole-slice -A2 -B2 (wide gap + adjacent merge + zero-hit) AND
        //    lazy_context NUL safety when NUL sits on a -A1 or -B1 context line (zero raw NUL bytes leaked!).
        let p_ctx = path::join(&root, "huge_ctx.txt");
        let mut b_ctx = Vec::with_capacity(2200000);
        for _i in 0..23300 {
            push_s(
                &mut b_ctx,
                "normal filler line with some words 0123456789\n",
            );
        }
        push_s(
            &mut b_ctx,
            "b2_first\nb1_first\nHIT_ONE\na1_first\na2_first\n",
        );
        push_s(&mut b_ctx, "b2_adj\nb1_adj\nHIT_ONE\na1_adj\na2_adj\n");
        for _i in 0..23300 {
            push_s(
                &mut b_ctx,
                "normal filler line with some words 0123456789\n",
            );
        }
        push_s(&mut b_ctx, "b2_far\nb1_far\nHIT_ONE\na1_far\na2_far\n");
        sys::Fs::write(&p_ctx, &b_ctx).unwrap();
        sink.clear();
        let mut c2 = Ctx::new(2, 2);
        let o_ctx = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "-A2".to_string(),
            "-B2".to_string(),
            "HIT_ONE".to_string(),
        ])
        .unwrap();
        let h_ctx = search_file(
            p_ctx.as_bytes(),
            &o_ctx,
            &Engine::new(&o_ctx).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut c2,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_ctx = to_str(&sink).unwrap();
        assert!(h_ctx.matched && h_ctx.matched_lines == 3);
        assert!(out_ctx.contains("b2_first\nb1_first\nHIT_ONE\na1_first\na2_first\nb2_adj\nb1_adj\nHIT_ONE\na1_adj\na2_adj\n--\nb2_far\nb1_far\nHIT_ONE\na1_far\na2_far\n"));
        // Zero-hit whole-slice context returns matched == false with empty output.
        sink.clear();
        let mut c0 = Ctx::new(2, 2);
        let o_ctx0 = argv_opts(&[
            "-j1".to_string(),
            "-A2".to_string(),
            "-B2".to_string(),
            "NO_SUCH_NEEDLE_XYZ".to_string(),
        ])
        .unwrap();
        let h_ctx0 = search_file(
            p_ctx.as_bytes(),
            &o_ctx0,
            &Engine::new(&o_ctx0).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut c0,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h_ctx0.matched && sink.is_empty());
        // NUL on -A1 context line (whole-slice context path) must NEVER leak raw \x00 to stdout.
        let p_an = path::join(&root, "huge_ctx_after_nul.bin");
        let mut b_an = Vec::with_capacity(2200000);
        for _i in 0..46600 {
            push_s(&mut b_an, "normal filler line with some words 0123456789\n");
        }
        push_s(&mut b_an, "before_ok\nCTX_MATCH\nafter_bad");
        b_an.push(0);
        push_s(&mut b_an, "tail\n");
        sys::Fs::write(&p_an, &b_an).unwrap();
        sink.clear();
        let mut ca = Ctx::new(1, 1);
        let mut o_an = argv_opts(&[
            "-j1".to_string(),
            "-A1".to_string(),
            "-B1".to_string(),
            "CTX_MATCH".to_string(),
        ])
        .unwrap();
        let h_an = search_file(
            p_an.as_bytes(),
            &o_an,
            &Engine::new(&o_an).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ca,
            SinkMode::Buffer,
        )
        .unwrap();
        // Without `--mmap` (unsettled `Auto`), `CTX_MATCH` shares the 64 KiB read buffer with the
        // NUL on `after_bad`; `-B1` hits `before_ok` first and ripgrep stops with exit 1, no output.
        assert!(!h_an.matched && sink.is_empty());
        sink.clear();
        let mut ca_m = Ctx::new(1, 1);
        o_an.mmap = MmapMode::Always;
        let h_an_m = search_file(
            p_an.as_bytes(),
            &o_an,
            &Engine::new(&o_an).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ca_m,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_an_m.matched);
        assert_eq!(find_nul_range(&sink[..], 0, sink.len()), sink.len());
        assert!(text::contains(
            &to_str(&sink).unwrap(),
            "binary file matches"
        ));
        // NUL on -B1 context line (whole-slice context path) must NEVER leak raw \x00 to stdout.
        let p_bn = path::join(&root, "huge_ctx_before_nul.bin");
        let mut b_bn = Vec::with_capacity(2200000);
        for _i in 0..46600 {
            push_s(&mut b_bn, "normal filler line with some words 0123456789\n");
        }
        push_s(&mut b_bn, "before_bad");
        b_bn.push(0);
        push_s(&mut b_bn, "line\nCTX_MATCH\nafter_ok\n");
        sys::Fs::write(&p_bn, &b_bn).unwrap();
        sink.clear();
        let mut cb = Ctx::new(1, 1);
        let o_bn = argv_opts(&[
            "-j1".to_string(),
            "-A1".to_string(),
            "-B1".to_string(),
            "CTX_MATCH".to_string(),
        ])
        .unwrap();
        let h_bn = search_file(
            p_bn.as_bytes(),
            &o_bn,
            &Engine::new(&o_bn).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut cb,
            SinkMode::Buffer,
        )
        .unwrap();
        // The NUL sits on the `-B1` context line before the only match; under non-quiet `-B`/`-C`,
        // ripgrep stops without emitting the line or a match (exit 1, empty output).
        assert!(!h_bn.matched && sink.is_empty());
        // Dense (>4096 hits) chunked lazy_context with NUL on -A1 context line must also never leak raw \x00.
        let p_dn = path::join(&root, "huge_ctx_dense_nul.bin");
        let mut b_dn = Vec::with_capacity(2300000);
        for _i in 0..46600 {
            push_s(&mut b_dn, "normal filler line with some words 0123456789\n");
        }
        for _i in 0..4200 {
            push_s(&mut b_dn, "DENSE_CTX_HIT\n");
        }
        push_s(&mut b_dn, "after_dense_bad");
        b_dn.push(0);
        push_s(&mut b_dn, "end\n");
        sys::Fs::write(&p_dn, &b_dn).unwrap();
        sink.clear();
        let mut cd = Ctx::new(1, 1);
        let o_dn = argv_opts(&[
            "-j1".to_string(),
            "-A1".to_string(),
            "-B1".to_string(),
            "DENSE_CTX_HIT".to_string(),
        ])
        .unwrap();
        let h_dn = search_file(
            p_dn.as_bytes(),
            &o_dn,
            &Engine::new(&o_dn).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut cd,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_dn.matched);
        assert_eq!(find_nul_range(&sink[..], 0, sink.len()), sink.len());
        assert!(text::contains(
            &to_str(&sink).unwrap(),
            "binary file matches"
        ));
        // 5. >= 2 MiB explicit file: whole-slice fused --json preserves exact line_number & binary_offset.
        sink.clear();
        let mut cj = Ctx::new(0, 0);
        let o_js = argv_opts(&[
            "-j1".to_string(),
            "--json".to_string(),
            "NEEDLE".to_string(),
        ])
        .unwrap();
        let h_js = search_file(
            p_cnt.as_bytes(),
            &o_js,
            &Engine::new(&o_js).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut cj,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_js = to_str(&sink).unwrap();
        assert!(h_js.matched && h_js.matched_lines == 3);
        assert!(out_js.contains("\"line_number\":46601"));
        assert!(out_js.contains("\"binary_offset\":"));
        assert!(!out_js.contains("\"binary_offset\":null"));
        assert!(out_js.contains("\\u0000"));
        // 6. Negative-only -g '!...' preserves -t/-T filtering (matching rg 15.2.0).
        sys::Fs::write(&path::join(&root, "keep.rs"), &text("pat\n")).unwrap();
        sys::Fs::write(&path::join(&root, "drop.rs"), &text("pat\n")).unwrap();
        sys::Fs::write(&path::join(&root, "other.txt"), &text("pat\n")).unwrap();
        let o_nt = argv_opts(&[
            "-l".to_string(),
            "-t".to_string(),
            "rust".to_string(),
            "-g".to_string(),
            "!drop.rs".to_string(),
            "pat".to_string(),
        ])
        .unwrap();
        let mut tnt = Totals::default();
        let mut snt = Vec::new();
        let mut cnt = Ctx::new(0, 0);
        let ex_nt = {
            let _layers = layers(&["EmptyEnv"]);
            walk_opts(
                std::slice::from_ref(&root),
                &o_nt,
                walker::GitIgnorePolicy::RepoOnly,
            )
        };
        let _ = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &ex_nt.excludes[..],
            &o_nt,
            &Engine::new(&o_nt).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tnt,
            &mut snt,
            &mut cnt,
        )
        .unwrap();
        let out_nt = to_str(&snt).unwrap();
        assert!(
            out_nt.contains("keep.rs")
                && !out_nt.contains("drop.rs")
                && !out_nt.contains("other.txt")
        );
    };
}

// On >= 2 MiB explicit files without `-a`, buffered reads (`--no-mmap` / unsettled `Auto`) never
// emit post-NUL matches as plain text when an earlier NUL sat on a non-matching line past 64 KiB;
// mapped reads (`--mmap`) treat undelivered NUL-bearing lines past 64 KiB as text.
#[test]
fn audit_3_p1_4_1_huge_explicit_lazy_nul_distinguishes_buffered_and_mapped_non_matching_nul() {
    {
        let _layers = layers(&["PoolTasks"]);
        let root = os::temp_dir("/tmp", "b2_p14_1").unwrap();
        let _later = Defer(|| {
            let _ = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&root)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        // (a) NUL on non-matching line at ~100 KiB, 5 clean matches at ~2.5 MiB: zero post-NUL lines emitted.
        let p_post = path::join(&root, "post_nul.bin");
        let mut b_post = Vec::with_capacity(2700000);
        for _i in 0..2200 {
            push_s(
                &mut b_post,
                "normal filler line with some words 0123456789\n",
            );
        }
        push_s(&mut b_post, "nonmatching_line_with_nul");
        let nul_post = b_post.len();
        b_post.push(0);
        push_s(&mut b_post, "here\n");
        for _i in 0..55000 {
            push_s(
                &mut b_post,
                "normal filler line with some words 0123456789\n",
            );
        }
        for i in 0..5 {
            push_s(&mut b_post, &format!("POST_NUL_MATCH_{i}\n"));
        }
        sys::Fs::write(&p_post, &b_post).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let want_notice =
            format!("binary file matches (found \"\\0\" byte around offset {nul_post})\n");
        // lazy_direct (`-j1 -I -N`)
        let o_dir = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "POST_NUL_MATCH".to_string(),
        ])
        .unwrap();
        let h_dir = search_file(
            p_post.as_bytes(),
            &o_dir,
            &Engine::new(&o_dir).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_dir = to_str(&sink).unwrap();
        assert!(h_dir.matched && out_dir == want_notice);
        // whole-slice lazy_context (`-j1 -I -N -C1`)
        sink.clear();
        let mut c_ctx = Ctx::new(1, 1);
        let o_ctx = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "-C1".to_string(),
            "POST_NUL_MATCH".to_string(),
        ])
        .unwrap();
        let h_ctx = search_file(
            p_post.as_bytes(),
            &o_ctx,
            &Engine::new(&o_ctx).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut c_ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_ctx = to_str(&sink).unwrap();
        // Without `--mmap` (unsettled `Auto`), ripgrep stops at the read-buffer NUL under non-quiet
        // `-C` context without scanning past it, returning empty output and exit 1.
        assert!(!h_ctx.matched && out_ctx.is_empty());
        // (b) Pre-NUL match at ~72 KiB, NUL at ~100 KiB, post-NUL match at ~2.5 MiB: buffered emits
        // only the notice (or nothing under `-C1`); mapped prints both matches with no notice.
        let p_mix = path::join(&root, "pre_and_post_nul.bin");
        let mut b_mix = Vec::with_capacity(2700000);
        for _i in 0..1600 {
            push_s(
                &mut b_mix,
                "normal filler line with some words 0123456789\n",
            );
        }
        push_s(&mut b_mix, "PRE_NUL_ONLY_MATCH\n");
        for _i in 0..600 {
            push_s(
                &mut b_mix,
                "normal filler line with some words 0123456789\n",
            );
        }
        push_s(&mut b_mix, "nonmatching_line_with_nul");
        let nul_mix = b_mix.len();
        b_mix.push(0);
        push_s(&mut b_mix, "here\n");
        for _i in 0..55000 {
            push_s(
                &mut b_mix,
                "normal filler line with some words 0123456789\n",
            );
        }
        push_s(&mut b_mix, "PRE_NUL_ONLY_MATCH_POST_FORBIDDEN\n");
        sys::Fs::write(&p_mix, &b_mix).unwrap();
        sink.clear();
        ctx = Ctx::new(0, 0);
        let mut o_m = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "PRE_NUL_ONLY_MATCH".to_string(),
        ])
        .unwrap();
        let h_m = search_file(
            p_mix.as_bytes(),
            &o_m,
            &Engine::new(&o_m).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_m = to_str(&sink).unwrap();
        // ripgrep's read buffer (`--no-mmap`, macOS, or a run that never settled `Auto`) holds the
        // ~72 KiB match in the same 64 KiB read as the NUL, so only the notice prints (rg 14.1.0 and
        // 16.0.0). A mapped file (Linux default) is text past 64 KiB: both matching lines print.
        assert!(h_m.matched && h_m.matched_lines == 1);
        assert_eq!(
            out_m,
            format!("binary file matches (found \"\\0\" byte around offset {nul_mix})\n")
        );
        sink.clear();
        o_m.mmap = MmapMode::Always;
        let h_mm = search_file(
            p_mix.as_bytes(),
            &o_m,
            &Engine::new(&o_m).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_mm = to_str(&sink).unwrap();
        assert!(
            h_mm.matched && out_mm == "PRE_NUL_ONLY_MATCH\nPRE_NUL_ONLY_MATCH_POST_FORBIDDEN\n"
        );
        sink.clear();
        let mut cm = Ctx::new(1, 1);
        let mut o_mc = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "-C1".to_string(),
            "PRE_NUL_ONLY_MATCH".to_string(),
        ])
        .unwrap();
        let h_mc = search_file(
            p_mix.as_bytes(),
            &o_mc,
            &Engine::new(&o_mc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut cm,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_mc = to_str(&sink).unwrap();
        // Buffered (`--no-mmap` / unsettled `Auto`): the ~72 KiB match shares the 64 KiB read with
        // the NUL, so `-C1` stops on its preceding context line with empty output (rg 16.0.0).
        assert!(!h_mc.matched && out_mc.is_empty());
        sink.clear();
        let mut cm_m = Ctx::new(1, 1);
        o_mc.mmap = MmapMode::Always;
        let h_mcm = search_file(
            p_mix.as_bytes(),
            &o_mc,
            &Engine::new(&o_mc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut cm_m,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_mcm = to_str(&sink).unwrap();
        assert!(h_mcm.matched && h_mcm.matched_lines == 2);
        assert_eq!(
            out_mcm,
            "normal filler line with some words 0123456789\nPRE_NUL_ONLY_MATCH\nnormal filler line with some words 0123456789\n--\nnormal filler line with some words 0123456789\nPRE_NUL_ONLY_MATCH_POST_FORBIDDEN\n"
        );
        // (c) Dense (>4096) post-NUL matches in Chunk 1 after a non-matching NUL in Chunk 0 (chunked lazy_context, nul_abs < pos).
        let p_dp = path::join(&root, "dense_post_nul.bin");
        let mut b_dp = Vec::with_capacity(2500000);
        for _i in 0..2200 {
            push_s(&mut b_dp, "normal filler line with some words 0123456789\n");
        }
        push_s(&mut b_dp, "nonmatching_chunk0_nul");
        b_dp.push(0);
        push_s(&mut b_dp, "here\n");
        for _i in 0..46600 {
            push_s(&mut b_dp, "normal filler line with some words 0123456789\n");
        }
        for i in 0..4200 {
            push_s(&mut b_dp, &format!("DENSE_POST_NUL_{i}\n"));
        }
        sys::Fs::write(&p_dp, &b_dp).unwrap();
        sink.clear();
        let mut cdp = Ctx::new(2, 1);
        let o_dp = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "-B2".to_string(),
            "-A1".to_string(),
            "DENSE_POST_NUL".to_string(),
        ])
        .unwrap();
        let h_dp = search_file(
            p_dp.as_bytes(),
            &o_dp,
            &Engine::new(&o_dp).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut cdp,
            SinkMode::Buffer,
        )
        .unwrap();
        // Same non-quiet `-B`/`-C` rule without `--mmap`: ripgrep stops at the read-buffer NUL
        // without scanning past it, returning empty output and exit 1.
        assert!(!h_dp.matched && sink.is_empty());
    };
}

// Chunked `lazy_context` (> 4096 hits) must preserve cross-chunk `-B 2` lines
// buffered at the end of Chunk 0 when Chunk 1 stops on a NUL byte after a clean match.
#[test]
fn audit_3_p1_4_2_huge_explicit_lazy_context_preserves_cross_chunk_b2_lines_on_chunk_nul_stop() {
    {
        let _layers = layers(&["PoolTasks"]);
        let root = os::temp_dir("/tmp", "b2_p14_2").unwrap();
        let _later = Defer(|| {
            let _ = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&root)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        // Build Chunk 0 (~2 MiB = HUGE) with 4200 early hits (forcing chunked lazy_context),
        // then clean filler lines ending right past 2 MiB with CTX_B2_CROSS + CTX_B1_CROSS, followed by
        // Chunk 1 starting with a clean match BOUNDARY_X_HIT and then a NUL-bearing line.
        let p_x = path::join(&root, "cross_chunk_b2_nul.bin");
        let mut b_x = Vec::with_capacity(2250000);
        for i in 0..4200 {
            push_s(&mut b_x, &format!("BOUNDARY_X_HIT_{i}\n"));
        }
        while b_x.len() + 26 < HUGE {
            push_s(&mut b_x, "normal filler line with some words 0123456789\n");
        }
        push_s(&mut b_x, "CTX_B2_CROSS\n");
        // Push CTX_B1_CROSS across the HUGE byte boundary so Chunk 0 ends right after CTX_B1_CROSS\n.
        push_s(&mut b_x, "CTX_B1_CROSS_PAD_TO_BOUNDARY_0123456789\n");
        assert!(b_x.len() > HUGE);
        push_s(&mut b_x, "BOUNDARY_X_HIT_FINAL\n");
        push_s(&mut b_x, "after_boundary_nul");
        let nul_x = b_x.len();
        b_x.push(0);
        push_s(&mut b_x, "tail\n");
        sys::Fs::write(&p_x, &b_x).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        // Buffered (`--no-mmap` / unsettled `Auto`): `BOUNDARY_X_HIT_FINAL` shares the 64 KiB read
        // block with the NUL, so only the 4200 earlier matches print before the notice.
        let mut ctx_b = Ctx::new(2, 1);
        let o_xb = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "-B2".to_string(),
            "-A1".to_string(),
            "BOUNDARY_X_HIT".to_string(),
        ])
        .unwrap();
        let h_xb = search_file(
            p_x.as_bytes(),
            &o_xb,
            &Engine::new(&o_xb).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx_b,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_xb = to_str(&sink).unwrap();
        assert!(h_xb.matched && h_xb.matched_lines == 4200);
        assert_eq!(find_nul_range(&sink[..], 0, sink.len()), sink.len());
        assert!(!out_xb.contains("BOUNDARY_X_HIT_FINAL"));
        assert!(out_xb.ends_with(&format!(
            "binary file matches (found \"\\0\" byte around offset {nul_x})\n"
        )));
        // Mapped (`--mmap`): prints through `BOUNDARY_X_HIT_FINAL` with its cross-chunk `-B2` lines.
        sink.clear();
        let mut ctx = Ctx::new(2, 1);
        let o_x = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "--mmap".to_string(),
            "-B2".to_string(),
            "-A1".to_string(),
            "BOUNDARY_X_HIT".to_string(),
        ])
        .unwrap();
        let h_x = search_file(
            p_x.as_bytes(),
            &o_x,
            &Engine::new(&o_x).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_x = to_str(&sink).unwrap();
        let want_tail = format!(
            "--\nCTX_B2_CROSS\nCTX_B1_CROSS_PAD_TO_BOUNDARY_0123456789\nBOUNDARY_X_HIT_FINAL\nbinary file matches (found \"\\0\" byte around offset {nul_x})\n"
        );
        assert!(h_x.matched && h_x.matched_lines == 4201);
        assert_eq!(find_nul_range(&sink[..], 0, sink.len()), sink.len());
        assert!(out_x.ends_with(&want_tail));
        // Same with `-n` (exact line numbers preserved across chunk boundary).
        sink.clear();
        let mut ctx_n = Ctx::new(2, 1);
        let o_xn = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-n".to_string(),
            "--mmap".to_string(),
            "-B2".to_string(),
            "-A1".to_string(),
            "BOUNDARY_X_HIT".to_string(),
        ])
        .unwrap();
        let h_xn = search_file(
            p_x.as_bytes(),
            &o_xn,
            &Engine::new(&o_xn).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx_n,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_xn = to_str(&sink).unwrap();
        let total_pre_lines = bytes::count_byte(&b_x[..nul_x], NL);
        let want_tail_n = format!(
            "--\n{}-CTX_B2_CROSS\n{}-CTX_B1_CROSS_PAD_TO_BOUNDARY_0123456789\n{total_pre_lines}:BOUNDARY_X_HIT_FINAL\nbinary file matches (found \"\\0\" byte around offset {nul_x})\n",
            total_pre_lines - 2,
            total_pre_lines - 1
        );
        assert!(h_xn.matched && h_xn.matched_lines == 4201);
        assert_eq!(find_nul_range(&sink[..], 0, sink.len()), sink.len());
        assert!(out_xn.ends_with(&want_tail_n));
    };
}

// Chunked `lazy_context` (> 4096 hits) must never erase valid pre-NUL matches
// sitting in `ctx.ring` when the final line of the file contains a NUL byte (`-B2 -A1`).
#[test]
fn audit_3_p1_4_3_huge_explicit_lazy_context_preserves_pre_nul_eof_ring_match_on_nul_stop() {
    {
        let _layers = layers(&["PoolTasks"]);
        let root = os::temp_dir("/tmp", "b2_p14_3").unwrap();
        let _later = Defer(|| {
            let _ = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&root)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        let p_e = path::join(&root, "eof_ring_nul.bin");
        let mut b_e = Vec::with_capacity(2300000);
        for _i in 0..46600 {
            push_s(&mut b_e, "normal filler line with some words 0123456789\n");
        }
        for i in 0..4200 {
            push_s(&mut b_e, &format!("DENSE_EOF_HIT_{i}\n"));
        }
        push_s(&mut b_e, "eof_gap_1\neof_gap_2\neof_gap_3\neof_gap_4\n");
        push_s(&mut b_e, "DENSE_EOF_HIT_LAST\n");
        push_s(&mut b_e, "after_eof_bad");
        let nul_e = b_e.len();
        b_e.push(0);
        push_s(&mut b_e, "tail\n");
        sys::Fs::write(&p_e, &b_e).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        // Buffered (`--no-mmap` / unsettled `Auto`): stops before the 64 KiB block holding the NUL.
        let mut ctx_b = Ctx::new(2, 1);
        let o_eb = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "-B2".to_string(),
            "-A1".to_string(),
            "DENSE_EOF_HIT".to_string(),
        ])
        .unwrap();
        let h_eb = search_file(
            p_e.as_bytes(),
            &o_eb,
            &Engine::new(&o_eb).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx_b,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_eb = to_str(&sink).unwrap();
        assert!(h_eb.matched && h_eb.matched_lines > 0 && h_eb.matched_lines < 4201);
        assert_eq!(find_nul_range(&sink[..], 0, sink.len()), sink.len());
        assert!(!out_eb.contains("DENSE_EOF_HIT_LAST"));
        assert!(out_eb.ends_with(&format!(
            "binary file matches (found \"\\0\" byte around offset {nul_e})\n"
        )));
        // Mapped (`--mmap`): preserves the pre-NUL EOF ring match before the notice.
        sink.clear();
        let mut ctx = Ctx::new(2, 1);
        let o_e = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "--mmap".to_string(),
            "-B2".to_string(),
            "-A1".to_string(),
            "DENSE_EOF_HIT".to_string(),
        ])
        .unwrap();
        let h_e = search_file(
            p_e.as_bytes(),
            &o_e,
            &Engine::new(&o_e).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_e = to_str(&sink).unwrap();
        let want_tail = format!(
            "DENSE_EOF_HIT_4199\neof_gap_1\n--\neof_gap_3\neof_gap_4\nDENSE_EOF_HIT_LAST\nbinary file matches (found \"\\0\" byte around offset {nul_e})\n"
        );
        assert!(h_e.matched && h_e.matched_lines == 4201);
        assert_eq!(find_nul_range(&sink[..], 0, sink.len()), sink.len());
        assert!(out_e.ends_with(&want_tail));
    };
}

#[test]
fn p0_4_p0_5_binary_v_json_nul_to_nl_j4_sorted_binary_c_and_utf_16_nul() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_p045").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        // binary -v treats NUL as line terminator (BinaryDetection::convert(0)).
        let p_fb = path::join(&root, "foobar.bin");
        let mut b_fb = text("foo");
        b_fb.push(0);
        push_s(&mut b_fb, "bar\n");
        sys::Fs::write(&p_fb, &b_fb).unwrap();
        let ov1 = argv_opts(&["-v".to_string(), "foo".to_string()]).unwrap();
        let hv1 = search_file(
            p_fb.as_bytes(),
            &ov1,
            &Engine::new(&ov1).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(hv1.matched && text::contains(&to_str(&sink).unwrap(), "binary file matches"));
        let p_ff = path::join(&root, "foofoo.bin");
        let mut b_ff = text("foo");
        b_ff.push(0);
        push_s(&mut b_ff, "foo\n");
        sys::Fs::write(&p_ff, &b_ff).unwrap();
        sink.clear();
        let ov2 = argv_opts(&["-v".to_string(), "^foo$".to_string()]).unwrap();
        let hv2 = search_file(
            p_ff.as_bytes(),
            &ov2,
            &Engine::new(&ov2).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!hv2.matched && sink.is_empty());
        // --json keeps NUL as line content (only `\n` breaks a line, rg 16 parity).
        let p_jn = path::join(&root, "json_nul.bin");
        let mut b_jn = text("before needle");
        b_jn.push(0);
        push_s(&mut b_jn, "after\n");
        sys::Fs::write(&p_jn, &b_jn).unwrap();
        sink.clear();
        let oj1 = argv_opts(&["--json".to_string(), "needle".to_string()]).unwrap();
        let hj1 = search_file(
            p_jn.as_bytes(),
            &oj1,
            &Engine::new(&oj1).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_j1 = to_str(&sink).unwrap();
        assert!(hj1.matched && hj1.matched_lines == 1 && out_j1.contains("\\u0000"));
        assert!(
            out_j1.contains("\"text\":\"before needle\\u0000after\\n\"")
                && out_j1.contains("\"binary_offset\":13")
        );
        sink.clear();
        let oj2 = argv_opts(&["--json".to_string(), "^after$".to_string()]).unwrap();
        let hj2 = search_file(
            p_jn.as_bytes(),
            &oj2,
            &Engine::new(&oj2).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_j2 = to_str(&sink).unwrap();
        assert!(!hj2.matched && out_j2.is_empty());
        // -j1 vs -j4 sorted walk on >= 2 MiB walked binary file with --binary -c and
        // --binary --json.
        let wdir = path::join(&root, "walk_huge_bin");
        sys::Fs::make_dir_all(&wdir).unwrap();
        let mut hb = Vec::with_capacity(2200000);
        for _i in 0..46600 {
            push_s(&mut hb, "normal filler line with some words 0123456789\n");
        }
        push_s(&mut hb, "pre");
        hb.push(0);
        push_s(&mut hb, "AFTER_NUL\n");
        sys::Fs::write(&path::join(&wdir, "big.bin"), &hb).unwrap();
        // Only `\n` breaks a line: the NUL stays inside the record, so `^pre$` never matches and
        // `AFTER_NUL` matches the whole 46 601st line with exact JSON line number and offset.
        let (mc1, ec1, _, oc1) = run_par_dir(
            &wdir,
            &argv_opts(&[
                "--binary".to_string(),
                "-c".to_string(),
                "^pre$".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        let (mc4, ec4, _, oc4) = run_par_dir(
            &wdir,
            &argv_opts(&[
                "--binary".to_string(),
                "-c".to_string(),
                "^pre$".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(!mc1 && !ec1 && !mc4 && !ec4 && oc1 == oc4 && oc1.is_empty());
        let (mj1, ej1, _, oj1) = run_par_dir(
            &wdir,
            &argv_opts(&[
                "--binary".to_string(),
                "--json".to_string(),
                "AFTER_NUL".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        let (mj4, ej4, _, oj4) = run_par_dir(
            &wdir,
            &argv_opts(&[
                "--binary".to_string(),
                "--json".to_string(),
                "AFTER_NUL".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(
            mj1 && !ej1
                && mj4
                && !ej4
                && strip_json_elapsed(&oj1).unwrap() == strip_json_elapsed(&oj4).unwrap()
        );
        assert!(oj4.contains("\"line_number\":46601"));
        assert!(oj4.contains("\"text\":\"pre\\u0000AFTER_NUL\\n\""));
        assert!(oj4.contains("\"binary_offset\":2143603"));
        // UTF-16LE file containing U+0000 converts NUL to NL under -c and --json.
        let p_u16 = path::join(&root, "u16_nul.bin");
        let mut u16b: Vec<u8> = vec![0xFF, 0xFE];
        let u16_s = "pre\x00AFTER_U16\n".to_string();
        for i in 0..u16_s.len() {
            u16b.push(u16_s.as_bytes()[i]);
            u16b.push(0);
        }
        sys::Fs::write(&p_u16, &u16b).unwrap();
        sink.clear();
        let ou1 = argv_opts(&["--json".to_string(), "^AFTER_U16$".to_string()]).unwrap();
        let hu1 = search_file(
            p_u16.as_bytes(),
            &ou1,
            &Engine::new(&ou1).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_u1 = to_str(&sink).unwrap();
        assert!(hu1.matched && hu1.matched_lines == 1 && !out_u1.contains("\\u0000"));
        assert!(out_u1.contains("\"text\":\"AFTER_U16\\n\""));
    };
}

#[test]
fn p1_4_p1_5_huge_j1_lazy_trailing_nul_notice_and_huge_stats_bytes_printed_c_stats_matches() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_p145").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // >= 2 MiB explicit file with early match and trailing NUL at ~2.5 MiB.
        let p_tn = path::join(&root, "trailing_nul.bin");
        let mut b_tn = Vec::with_capacity(2700000);
        push_s(&mut b_tn, "before_early\nEARLY_HIT\nafter_early\n");
        for _i in 0..56000 {
            push_s(&mut b_tn, "normal filler line with some words 0123456789\n");
        }
        let nul_pos = b_tn.len();
        b_tn.push(0);
        push_s(&mut b_tn, "tail_after_nul\n");
        sys::Fs::write(&p_tn, &b_tn).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let od = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "EARLY_HIT".to_string(),
        ])
        .unwrap();
        let hd = search_file(
            p_tn.as_bytes(),
            &od,
            &Engine::new(&od).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_d = to_str(&sink).unwrap();
        assert!(hd.matched && out_d.contains("EARLY_HIT\n"));
        assert!(out_d.contains(&format!(
            "binary file matches (found \"\\0\" byte around offset {nul_pos})"
        )));
        sink.clear();
        let mut cc = Ctx::new(1, 1);
        let oc = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "-C".to_string(),
            "1".to_string(),
            "EARLY_HIT".to_string(),
        ])
        .unwrap();
        let hc = search_file(
            p_tn.as_bytes(),
            &oc,
            &Engine::new(&oc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut cc,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_c = to_str(&sink).unwrap();
        assert!(hc.matched && out_c.contains("before_early\nEARLY_HIT\nafter_early\n"));
        assert!(out_c.contains(&format!(
            "binary file matches (found \"\\0\" byte around offset {nul_pos})"
        )));
        // >= 2 MiB text file with -j4 --stats -N (pread_par pre_rendered) reports exact
        // bytes_printed, and -j1 -c --stats reports exact submatch count (not 0).
        let p_st = path::join(&root, "huge_stats.txt");
        let mut b_st = Vec::with_capacity(2400000);
        for _i in 0..50000 {
            push_s(&mut b_st, "NEEDLE middle NEEDLE padding 0123456789abcdef\n");
        }
        sys::Fs::write(&p_st, &b_st).unwrap();
        sink.clear();
        ctx = Ctx::new(0, 0);
        let os4 = argv_opts(&[
            "-j4".to_string(),
            "-I".to_string(),
            "-N".to_string(),
            "--stats".to_string(),
            "NEEDLE".to_string(),
        ])
        .unwrap();
        let hs4 = search_file(
            p_st.as_bytes(),
            &os4,
            &Engine::new(&os4).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(hs4.matched && hs4.matched_lines == 50000 && hs4.matches == 100000);
        assert!(hs4.bytes_printed == sink.len() && hs4.bytes_printed > 0);
        sink.clear();
        ctx = Ctx::new(0, 0);
        let osc1 = argv_opts(&[
            "-j1".to_string(),
            "-I".to_string(),
            "-c".to_string(),
            "--stats".to_string(),
            "NEEDLE".to_string(),
        ])
        .unwrap();
        let hsc1 = search_file(
            p_st.as_bytes(),
            &osc1,
            &Engine::new(&osc1).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(hsc1.matched && hsc1.matched_lines == 50000 && hsc1.matches == 100000);
        assert_eq!(to_str(&sink).unwrap(), "50000\n");
    };
}

#[test]
fn w1b_parity_literals_p_ucp_escapes_json_order_passthru_m_c_colors_stats_binary_and_u_o_n() {
    // 1. Unescaped `}` / `]` literals vs invalid `{...}` refusal, and `\<` / `\>` word boundaries.
    assert_eq!(
        whole_out(
            "fn f() { ok }\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "}".to_string()]).unwrap()
        )
        .unwrap(),
        "fn f() { ok }\n"
    );
    assert_eq!(
        whole_out(
            "arr[0] = 1\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "]".to_string()]).unwrap()
        )
        .unwrap(),
        "arr[0] = 1\n"
    );
    assert!(Engine::new(&argv_opts(&["{a}".to_string()]).unwrap()).is_err());
    assert_eq!(
        whole_out(
            "xfoo foo_bar\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "\\<foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            "foo_bar xfoo!\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "foo\\>".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    // 2. `-P` Unicode POSIX classes and PCRE2 constructs (`\Q...\E`, `\h`, `\v`, `\R`, `\X`, `\G`, `(?|...)`, `\p{Emoji}`).
    assert_eq!(
        whole_out(
            "123 café\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "-o".to_string(),
                "[[:alpha:]]+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "café\n"
    );
    assert_eq!(
        whole_out(
            "a+b\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "\\Qa+b\\E".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a+b\n"
    );
    assert_eq!(
        whole_out(
            "a\tb\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "-o".to_string(),
                "\\h+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "\t\n"
    );
    assert_eq!(
        whole_out(
            "ab cd\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "-o".to_string(),
                "\\G\\w".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a\nb\n"
    );
    assert_eq!(
        whole_out(
            "a-a\nbc-b\nbc-c\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "(?|(a)|(b)(c))-\\1".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a-a\nbc-b\n"
    );
    assert_eq!(
        whole_out(
            "hi 😀!\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-P".to_string(),
                "-o".to_string(),
                "\\p{Emoji}".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "😀\n"
    );
    assert!(
        Engine::new(&argv_opts(&["-P".to_string(), "\\p{Letter}".to_string()]).unwrap()).is_err()
    );
    // 3. `--json` vs output-mode CLI order precedence.
    let o_jl = argv_opts(&["--json".to_string(), "-l".to_string(), "foo".to_string()]).unwrap();
    assert!(!o_jl.json && matches!(o_jl.mode, Mode::List));
    let o_lj = argv_opts(&["-l".to_string(), "--json".to_string(), "foo".to_string()]).unwrap();
    assert!(o_lj.json && matches!(o_lj.mode, Mode::Lines));
    let o_jc = argv_opts(&["--json".to_string(), "-c".to_string(), "foo".to_string()]).unwrap();
    assert!(!o_jc.json && matches!(o_jc.mode, Mode::Count));
    let o_cj = argv_opts(&["-c".to_string(), "--json".to_string(), "foo".to_string()]).unwrap();
    assert!(o_cj.json && matches!(o_cj.mode, Mode::Lines));
    // 4. `--passthru` vs `-A`/`-B`/`-C` CLI order and `--passthru -m N` context tail.
    let o_pt_a = argv_opts(&[
        "-I".to_string(),
        "--passthru".to_string(),
        "-A".to_string(),
        "1".to_string(),
        "HIT".to_string(),
    ])
    .unwrap();
    assert!(!o_pt_a.passthru && o_pt_a.after == 1);
    let o_a_pt = argv_opts(&[
        "-I".to_string(),
        "-A".to_string(),
        "1".to_string(),
        "--passthru".to_string(),
        "HIT".to_string(),
    ])
    .unwrap();
    assert!(o_a_pt.passthru && o_a_pt.after == 0);
    assert_eq!(
        whole_out(
            "0\nHIT 1\n2\nHIT 2\n3\nHIT 3\n",
            &argv_opts(&[
                "-I".to_string(),
                "-n".to_string(),
                "--passthru".to_string(),
                "-m".to_string(),
                "2".to_string(),
                "HIT".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1-0\n2:HIT 1\n3-2\n4:HIT 2\n5-3\n6-HIT 3\n"
    );
    // 5. `--colors` validation (even with `--color never`) and custom ANSI SGR rendering.
    assert!(
        parse_argv(&[
            "--colors".to_string(),
            "bogus".to_string(),
            "foo".to_string()
        ])
        .is_err()
    );
    assert!(
        parse_argv(&[
            "--color".to_string(),
            "never".to_string(),
            "--colors".to_string(),
            "bogus".to_string(),
            "foo".to_string()
        ])
        .is_err()
    );
    assert!(
        parse_argv(&[
            "--colors".to_string(),
            "foo:bar:baz".to_string(),
            "foo".to_string()
        ])
        .is_err()
    );
    assert!(
        parse_argv(&[
            "--colors".to_string(),
            "match:fg:notacolor".to_string(),
            "foo".to_string()
        ])
        .is_err()
    );
    let o_blue = argv_opts(&[
        "--color".to_string(),
        "always".to_string(),
        "--colors".to_string(),
        "path:fg:blue".to_string(),
        "--colors".to_string(),
        "match:none".to_string(),
        "-H".to_string(),
        "-N".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out_color("foo bar\n", &o_blue, true).unwrap(),
        "\x1b[0m\x1b[34ma.txt\x1b[0m:foo bar\n"
    );
    // 6. `-U -o '\n'` suppresses empty newline-only segments while preserving non-empty segments.
    assert_eq!(
        whole_out(
            "foo\nbar\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "-o".to_string(),
                "\\n".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "bar\nfoo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-n".to_string(),
                "-U".to_string(),
                "-o".to_string(),
                "\\nfoo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2:foo\n"
    );
}

#[test]
fn regression_262145_byte_utf_8_bom_walked_file_keeps_its_tail_no_196_kib_truncation() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_bom_tail").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let sub = path::join(&root, "sub");
        sys::Fs::make_dir_all(&sub).unwrap();
        let path = path::join(&sub, "bom.txt");
        let mut b = Vec::with_capacity(280_000);
        b.push(239);
        b.push(187);
        b.push(191);
        let pad = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n".to_string();
        while b.len() < 262_045 {
            b.extend_from_slice(pad.as_bytes());
        }
        b.extend_from_slice("NEEDLE_AT_TAIL".as_bytes());
        while b.len() < 262_145 {
            b.push(120);
        }
        assert_eq!(b.len(), 262_145);
        sys::Fs::write(&path, &b).unwrap();
        let opts = argv_opts(&["NEEDLE_AT_TAIL".to_string()]).unwrap();
        let (m, _, _, out) = run_par_dir(&root, &opts, false, 2).unwrap();
        assert!(m);
        assert!(out.contains("bom.txt"));
        assert!(out.contains("NEEDLE_AT_TAIL"));
    };
}

#[test]
fn top8_5_e_encoding_transcoding_latin1_iso_8859_1_iso_8859_1_windows_1252_cp1252_utf_16_le_be_utf_8_none_invalid()
 {
    // Invalid encoding exits with Fault.Usage.
    let bad_enc = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&[
            "-E".to_string(),
            "bogus-enc".to_string(),
            "hello".to_string(),
        ])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    assert!(bad_enc);
    // Verify all accepted aliases parse cleanly (case-insensitive).
    assert!(matches!(
        argv_opts(&["-E".to_string(), "auto".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Auto
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "none".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::None
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "UTF-8".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Utf8
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "utf8".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Utf8
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "utf-16".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Utf16
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "UTF-16LE".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Utf16Le
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "utf-16be".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Utf16Be
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "latin1".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Latin1
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "ISO-8859-1".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Latin1
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "iso_8859_1".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Latin1
    ));
    assert!(matches!(
        argv_opts(&[
            "-E".to_string(),
            "windows-1252".to_string(),
            "a".to_string()
        ])
        .unwrap()
        .encoding,
        Encoding::Windows1252
    ));
    assert!(matches!(
        argv_opts(&["-E".to_string(), "cp1252".to_string(), "a".to_string()])
            .unwrap()
            .encoding,
        Encoding::Windows1252
    ));
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_top8_enc").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // Latin-1: "caf\xe9\n"
        let p_lat = path::join(&root, "lat.txt");
        let lat_raw: Vec<u8> = vec![99, 97, 102, 0xE9, 10];
        sys::Fs::write(&p_lat, &lat_raw).unwrap();
        // CP1252: "\x80 \x93hi\x94 \x96\n" -> "€ “hi” –\n"
        let p_cp = path::join(&root, "cp.txt");
        let cp_raw: Vec<u8> = vec![0x80, 32, 0x93, 104, 105, 0x94, 32, 0x96, 10];
        sys::Fs::write(&p_cp, &cp_raw).unwrap();
        // UTF-16LE without BOM: "hi\n"
        let p_u16l = path::join(&root, "u16l.txt");
        let u16l_raw: Vec<u8> = vec![104, 0, 105, 0, 10, 0];
        sys::Fs::write(&p_u16l, &u16l_raw).unwrap();
        // UTF-16BE without BOM: "hi\n"
        let p_u16b = path::join(&root, "u16b.txt");
        let u16b_raw: Vec<u8> = vec![0, 104, 0, 105, 0, 10];
        sys::Fs::write(&p_u16b, &u16b_raw).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let mut o_lat = argv_opts(&[
            "-E".to_string(),
            "iso_8859_1".to_string(),
            "café".to_string(),
            p_lat.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_lat,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_lat = search_file(
            p_lat.as_bytes(),
            &o_lat,
            &Engine::new(&o_lat).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_lat.matched && from_utf8_lossy(&sink[..]) == "café\n");
        sink.clear();
        let mut o_cp = argv_opts(&[
            "-E".to_string(),
            "cp1252".to_string(),
            "€ “hi” –".to_string(),
            p_cp.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_cp,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_cp = search_file(
            p_cp.as_bytes(),
            &o_cp,
            &Engine::new(&o_cp).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_cp.matched && from_utf8_lossy(&sink[..]) == "€ “hi” –\n");
        sink.clear();
        let mut o_u16 = argv_opts(&[
            "-E".to_string(),
            "utf-16".to_string(),
            "hi".to_string(),
            p_u16l.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_u16,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_u16 = search_file(
            p_u16l.as_bytes(),
            &o_u16,
            &Engine::new(&o_u16).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_u16.matched && from_utf8_lossy(&sink[..]) == "hi\n");
        sink.clear();
        let mut o_u16b = argv_opts(&[
            "-E".to_string(),
            "utf-16be".to_string(),
            "hi".to_string(),
            p_u16b.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_u16b,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_u16b = search_file(
            p_u16b.as_bytes(),
            &o_u16b,
            &Engine::new(&o_u16b).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_u16b.matched && from_utf8_lossy(&sink[..]) == "hi\n");
    };
}

// Two bgrep regression reports, pinned against
// `rg 14.1.0` on Linux x86-64. The EPIPE status is bgrep's own documented contract (the README
// says "2 on usage, regex, or I/O error"); the binary-file split is ripgrep's behaviour.
/// Writes `data` to `root/name` and answers the path.
pub fn pipe_bytes_file(root: &str, name: &str, data: &[u8]) -> Result<String, sys::IoError> {
    let p = path::join(root, name);
    sys::Fs::write(&p, data)?;
    Ok(p.clone())
}

/// `pre`, then `filler` bytes of `fill`, then one NUL, then `post`.
pub fn pipe_spread_file(
    root: &str,
    name: &str,
    pre: &str,
    filler: usize,
    fill: u8,
    post: &str,
) -> Result<String, sys::IoError> {
    let mut v = pre.as_bytes().to_vec();
    for _i in 0..filler {
        v.push(fill);
    }
    v.push(0);
    let tail = post.as_bytes().to_vec();
    v.extend_from_slice(&tail[..]);
    pipe_bytes_file(root, name, &v)
}

#[test]
fn p1_an_explicit_binary_file_with_its_nul_past_the_first_block_reports_matches_and_the_notice() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_p1_bin").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // The match sits in the first 64 KiB block, the NUL 70 KiB in: the block is searched, the
        // scan stops at the NUL, and the notice names where. (rg 15.2 prints both, which is what
        // bconform's matrix records; rg 14.1 prints only the match line.)
        let late = pipe_spread_file(&root, "late.bin", "alpha\n", 70000, 121, "zzz\n").unwrap();
        let (h_late, o_late) =
            t_search(&late, &["alpha".to_string()], PathOrigin::Explicit).unwrap();
        assert!(h_late.matched && h_late.matched_lines == 1);
        assert!(o_late.contains("alpha"));
        assert!(o_late.contains("binary file matches (found \"\\0\" byte around offset 70006)"));
        // A NUL inside the first block is met before anything could be reported: the notice.
        let early = pipe_spread_file(&root, "early.bin", "alpha\n", 0, 121, "zzz\n").unwrap();
        let (h_early, o_early) =
            t_search(&early, &["alpha".to_string()], PathOrigin::Explicit).unwrap();
        assert!(h_early.matched);
        assert!(o_early.contains("binary file matches (found \"\\0\" byte around offset 6)"));
        assert!(!o_early.contains(":alpha"));
        // A counted match is a count either way (both sides scan the prefix), and -l names the file.
        let (h_c, o_c) = t_search(
            &late,
            &["-c".to_string(), "alpha".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_c.matched && o_c.trim().ends_with(":1"));
        let (h_l, o_l) = t_search(
            &late,
            &["-l".to_string(), "alpha".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_l.matched && o_l.contains("late.bin"));
        // A walked file keeps its pre-NUL match and says why it stopped, and a walked file whose
        // only NUL is past the first block is reported the same way.
        // A walked file says why it stopped instead of printing the explicit notice.
        let (h_walk, o_walk) = t_search(&late, &["alpha".to_string()], PathOrigin::Walked).unwrap();
        assert!(h_walk.matched && o_walk.contains(":alpha"));
        assert!(o_walk.contains("WARNING: stopped searching binary file after match"));
        assert!(!o_walk.contains("binary file matches"));
    };
}

#[test]
fn p1_a_nul_only_tail_past_the_first_block_still_stops_a_walked_file_after_its_match() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_p1_tail").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // A long NUL run starting past the match's block: one scan for the run, a clean stop.
        let p = pipe_spread_file(&root, "run.bin", "needle\n", 200000, 121, "tail\n").unwrap();
        let (h, o) = t_search(&p, &["needle".to_string()], PathOrigin::Walked).unwrap();
        assert!(h.matched && o.contains(":needle"));
        assert!(o.contains("byte around offset 200007"));
    };
}

#[test]
fn v0_1_4_p0_5_walked_binary_files_search_only_lines_within_the_bom_peek_read() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v014_bin").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 1. `BM\n\0xyz\n`: the complete line before the NUL matches (rg: path:BM + warning, rc=0).
        let p_pre = t_binary(&root, "pre_nul.bin", "BM\n", 1, "xyz\n").unwrap();
        let (h_pre, out_pre) = t_search(&p_pre, &["BM".to_string()], PathOrigin::Walked).unwrap();
        assert!(h_pre.matched && h_pre.matched_lines == 1);
        assert!(out_pre.contains(":BM\n"));
        assert!(out_pre.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 3)"));
        assert!(!out_pre.contains("xyz"));
        // 2. `-l` reports the path, `-q` exits matched, and count modes keep skipping walked binaries.
        let (h_l, out_l) = t_search(
            &p_pre,
            &["-l".to_string(), "BM".to_string()],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_l.matched && out_l == format!("{p_pre}\n"));
        let (h_q, out_q) = t_search(
            &p_pre,
            &["-q".to_string(), "BM".to_string()],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_q.matched && out_q.is_empty());
        let (h_c, out_c) = t_search(
            &p_pre,
            &["-c".to_string(), "BM".to_string()],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_c.matched && out_c.is_empty());
        let (h_cm, out_cm) = t_search(
            &p_pre,
            &["--count-matches".to_string(), "BM".to_string()],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_cm.matched && out_cm.is_empty());
        // 3. `--json` reports the searched prefix (3 bytes) and the real binary offset.
        let (h_j, out_j) = t_search(
            &p_pre,
            &["--json".to_string(), "BM".to_string()],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_j.matched && h_j.matched_lines == 1 && h_j.matches == 1);
        assert!(out_j.contains("\"bytes_searched\":3"));
        assert!(out_j.contains("\"binary_offset\":3"));
        assert!(out_j.contains("\"type\":\"match\""));
        // 4. `BM\0xyz\n`: the NUL sits on the match's own line, so nothing before it is searched.
        let p_same = t_binary(&root, "same_line.bin", "BM", 1, "xyz\n").unwrap();
        let (h_same, out_same) =
            t_search(&p_same, &["BM".to_string()], PathOrigin::Walked).unwrap();
        assert!(!h_same.matched && out_same.is_empty());
        let (h_same_j, out_same_j) = t_search(
            &p_same,
            &["--json".to_string(), "BM".to_string()],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_same_j.matched && !out_same_j.contains("\"type\":\"match\""));
        // 5. `hello\nworld\n\0tail\n`: no line ends within BOM_PEEK (3 bytes), so ripgrep skips it.
        let p_spans = t_binary(&root, "spans.bin", "hello\nworld\n", 1, "tail\n").unwrap();
        let (h_world, out_world) =
            t_search(&p_spans, &["world".to_string()], PathOrigin::Walked).unwrap();
        assert!(!h_world.matched && out_world.is_empty());
        let (h_tail, out_tail) =
            t_search(&p_spans, &["tail".to_string()], PathOrigin::Walked).unwrap();
        assert!(!h_tail.matched && out_tail.is_empty());
        // 6. The plain.bmp head shape: a non-newline byte shares the NUL's line, so only line 1 counts.
        let p_bmp = t_binary(&root, "plain.bmp", "BM\nx", 1, "yz\n").unwrap();
        let (h_bmp, out_bmp) = t_search(&p_bmp, &["BM".to_string()], PathOrigin::Walked).unwrap();
        assert!(h_bmp.matched && out_bmp.contains(":BM\n"));
        assert!(out_bmp.contains("byte around offset 4"));
        // 7. Walked binary files stay skipped under `-v` (rg parity).
        let (h_v, out_v) = t_search(
            &p_pre,
            &["-v".to_string(), "BM".to_string()],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_v.matched && out_v.is_empty());
    };
}

#[test]
fn walked_binary_prefix_matches_ripgrep_3_byte_bom_peek_within_first_64_kib() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let tmp = test::TempDir::with_prefix("hgrep-walk-nul").unwrap();

        let root = tmp.path();
        let pad_4k = repeat_str("filler line\n", 333);
        let pad_20k = repeat_str("filler line\n", 1666);
        let _a = t_binary(
            &root,
            "nul_4k.bin",
            &format!("needle\n{pad_4k}"),
            1,
            "tail\n",
        )
        .unwrap();
        let _b = t_binary(
            &root,
            "nul_20k.bin",
            &format!("needle\n{pad_20k}"),
            1,
            "tail\n",
        )
        .unwrap();
        let _c = t_binary(
            &root,
            "head_20k.bin",
            &format!("BM\n{pad_20k}"),
            1,
            "tail\n",
        )
        .unwrap();
        let _d = t_binary(&root, "nul_at_2.bin", "q\n", 1, "bar\n").unwrap();
        let _e = t_binary(&root, "nul_at_3.bin", "a\nb", 1, "xyz\n").unwrap();
        let _f = t_binary(&root, "crlf_4.bin", "BM\r\n", 1, "xyz\n").unwrap();
        let _g = t_binary(&root, "crlf_3.bin", "r\r\n", 1, "xyz\n").unwrap();
        sys::Fs::write(
            &path::join(&root, "utf8_bom.bin"),
            b"\xef\xbb\xbfZX\n\x00xyz\n",
        )
        .unwrap();
        let (m_plain, out_plain) = t_walk_hits(&root, &["needle".to_string()]).unwrap();
        assert!(!m_plain && out_plain.is_empty());
        let (m_list, out_list) =
            t_walk_hits(&root, &["-l".to_string(), "needle".to_string()]).unwrap();
        assert!(!m_list && out_list.is_empty());
        // A line ending within the first 3 bytes is still found even when the NUL is past 8 KiB,
        // while a 4-byte CRLF line (BM\r\n) and a second line before the NUL are skipped.
        let (m_head, out_head) = t_walk_hits(&root, &["-l".to_string(), "BM".to_string()]).unwrap();
        assert!(m_head && out_head.contains("head_20k.bin") && !out_head.contains("crlf_4.bin"));
        let (m_head_p, out_head_p) = t_walk_hits(&root, &["BM".to_string()]).unwrap();
        assert!(
            m_head_p && out_head_p.contains("head_20k.bin") && !out_head_p.contains("crlf_4.bin")
        );
        let (m_map, out_map) = t_walk_hits(
            &root,
            &["--mmap".to_string(), "-l".to_string(), "BM".to_string()],
        )
        .unwrap();
        assert!(!m_map && out_map.is_empty());
        // A NUL inside the 3-byte peek (offset 2) skips the file; at offset 3, only line 1 matches.
        let (m_n2, out_n2) = t_walk_hits(&root, &["-l".to_string(), "q".to_string()]).unwrap();
        assert!(!m_n2 && out_n2.is_empty());
        let (m_n3a, out_n3a) = t_walk_hits(&root, &["-l".to_string(), "^a$".to_string()]).unwrap();
        assert!(m_n3a && out_n3a.contains("nul_at_3.bin"));
        let (m_n3b, out_n3b) = t_walk_hits(&root, &["-l".to_string(), "^b$".to_string()]).unwrap();
        assert!(!m_n3b && out_n3b.is_empty());
        let (m_cr3, out_cr3) = t_walk_hits(
            &root,
            &["--crlf".to_string(), "-l".to_string(), "^r$".to_string()],
        )
        .unwrap();
        assert!(m_cr3 && out_cr3.contains("crlf_3.bin"));
        // A stripped UTF-8 BOM consumes the 3-byte peek, so the line after it is not searched.
        let (m_bom_p, out_bom_p) = t_walk_hits(&root, &["ZX".to_string()]).unwrap();
        assert!(!m_bom_p && out_bom_p.is_empty());
        let (m_bom_l, out_bom_l) =
            t_walk_hits(&root, &["-l".to_string(), "ZX".to_string()]).unwrap();
        assert!(!m_bom_l && out_bom_l.is_empty());
    };
}

#[test]
fn walked_binary_prefix_uses_the_decoded_bom_peek_with_explicit_encodings() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let tmp = test::TempDir::with_prefix("hgrep-encoded-peek").unwrap();

        let root = tmp.path();
        sys::Fs::write(&path::join(&root, "plain.bin"), b"BM\n\x00tail\n").unwrap();
        sys::Fs::write(&path::join(&root, "bom.bin"), b"\xef\xbb\xbfBM\n\x00tail\n").unwrap();
        for enc in &["utf-8".to_string(), "latin1".to_string()] {
            let (matched, out) = t_walk_hits(
                &root,
                &["-E".to_string(), enc.to_string(), "BM".to_string()],
            )
            .unwrap();
            assert!(matched && out.contains("plain.bin:BM\n") && out.contains("offset 3"));
            assert!(!out.contains("bom.bin"));
            let (listed, names) = t_walk_hits(
                &root,
                &[
                    "-l".to_string(),
                    "-E".to_string(),
                    enc.to_string(),
                    "BM".to_string(),
                ],
            )
            .unwrap();
            assert!(listed && names.contains("plain.bin") && !names.contains("bom.bin"));
        }
        // Three raw bytes can expand to four decoded bytes, including the newline or the NUL.
        sys::Fs::write(&path::join(&root, "expanded.bin"), b"\xe9A\n\x00tail\n").unwrap();
        sys::Fs::write(&path::join(&root, "early.bin"), b"\xe9\n\x00tail\n").unwrap();
        let (found, lines) = t_walk_hits(
            &root,
            &["-E".to_string(), "latin1".to_string(), "é".to_string()],
        )
        .unwrap();
        assert!(found && lines.contains("expanded.bin:éA\n") && lines.contains("offset 4"));
        assert!(!lines.contains("early.bin"));
    };
}

#[test]
fn v0_1_4_p0_5_the_parallel_walker_reports_walked_binary_pre_nul_matches_and_l_paths() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v014_walk").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let _p = t_binary(&root, "pre.bin", "BM\n", 1, "xyz\n").unwrap();
        let _q = t_binary(&root, "same.bin", "BM", 1, "xyz\n").unwrap();
        let _t = t_binary(&root, "plain.txt", "no needle here\n", 0, "").unwrap();
        let (m_plain, out_plain) = t_walk_hits(&root, &["BM".to_string()]).unwrap();
        assert!(m_plain && out_plain.contains("pre.bin:BM"));
        assert!(out_plain.contains("WARNING: stopped searching binary file after match"));
        assert!(!out_plain.contains("same.bin"));
        let (m_list, out_list) = t_walk_hits(&root, &["-l".to_string(), "BM".to_string()]).unwrap();
        assert!(m_list && out_list.contains("pre.bin"));
        assert!(!out_list.contains("same.bin"));
        let (m_json, out_json) =
            t_walk_hits(&root, &["--json".to_string(), "BM".to_string()]).unwrap();
        assert!(m_json && out_json.contains("\"bytes_searched\":3"));
    };
}

#[test]
fn v0_1_4_p1_11_2_an_early_nul_plus_a_long_nul_run_stops_at_the_match_chunk_not_the_file_end() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v014_perf").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 768 KiB of NULs after the first NUL: the old per-byte `find_nul_range` loop made the
        // binary-notice scan walk all of it (21x the match-chunk cost).
        let p_tail = t_binary(&root, "tail.bin", "BM\n", 786433, "").unwrap();
        let (h_tail, out_tail) =
            t_search(&p_tail, &["BM".to_string()], PathOrigin::Explicit).unwrap();
        assert!(h_tail.matched);
        assert!(out_tail.contains("binary file matches (found \"\\0\" byte around offset 3)"));
        assert!(h_tail.searched < 262144);
        // A match only reachable past the NUL run is still found, and `-c` still counts past the NUL.
        let p_late = t_binary(&root, "late.bin", "", 786433, "NEEDLE\n").unwrap();
        let (h_late, out_late) =
            t_search(&p_late, &["NEEDLE".to_string()], PathOrigin::Explicit).unwrap();
        assert!(h_late.matched && out_late.contains("binary file matches"));
        let (h_lc, out_lc) = t_search(
            &p_late,
            &["-c".to_string(), "NEEDLE".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_lc.matched && h_lc.matched_lines == 1 && out_lc.ends_with(":1\n"));
        let (h_cm, out_cm) = t_search(
            &p_late,
            &["--count-matches".to_string(), "NEEDLE".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_cm.matched && h_cm.matches == 1 && out_cm.ends_with(":1\n"));
        // `-a`/`--text` keeps searching the whole file as text.
        let (h_a, out_a) = t_search(
            &p_late,
            &["-a".to_string(), "NEEDLE".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_a.matched && out_a.contains("NEEDLE"));
        // `-v` keeps the explicit binary notice, and `--json` keeps its binary offset + match record.
        let (h_v, out_v) = t_search(
            &p_late,
            &["-v".to_string(), "NEEDLE".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_v.matched && out_v.contains("binary file matches"));
        let (h_j, out_j) = t_search(
            &p_tail,
            &["--json".to_string(), "BM".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_j.matched && out_j.contains("\"binary_offset\":3"));
        assert!(out_j.contains("\"type\":\"match\""));
    };
}

#[test]
fn v0_1_5_r1_null_data_splits_records_on_nul_keeps_inner_newlines_and_never_flags_nul_binary() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_nd").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // `foo\nbar\0baz\0`: two records, the first holding a newline.
        let p = t_binary_records(&root, "n.dat", "foo\nbar", 1, "baz", 1).unwrap();
        // 1. `foo` prints its whole record, newline intact, terminated by NUL (rg: `foo\nbar\0`).
        let (h_foo, out_foo) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_foo.matched && h_foo.matched_lines == 1);
        assert!(t_record(&out_foo, "foo\nbar"));
        assert_eq!(out_foo.as_bytes()[out_foo.len() - 1], 0);
        // 2. `^baz$` anchors at the record boundary the NUL makes (rg: `baz\0`).
        let (h_baz, out_baz) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "^baz$".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_baz.matched && t_record(&out_baz, "baz"));
        assert_eq!(out_baz.as_bytes()[out_baz.len() - 1], 0);
        // 3. A record is one haystack: `^`/`$` anchor its edges only, never the newline inside
        //    record one (rg 16: `^bar` and `foo$` do not match `foo\nbar\0`). `.` still refuses
        //    the newline, and a pattern's literal newline matches across it.
        let (h_bar, _out_bar) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "^bar".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_bar.matched);
        let (h_foobar, _out_foobar) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "foo$".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_foobar.matched);
        let (h_dot, out_dot) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "foo.bar".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_dot.matched && out_dot.is_empty());
        let (h_lit_nl, out_lit_nl) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "foo\nbar".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_lit_nl.matched && t_record(&out_lit_nl, "foo\nbar"));
        let (h_sp, out_sp) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "foo\\s+bar".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_sp.matched && t_record(&out_sp, "foo\nbar"));
        // 3b. `-0`'s filename separator stays NUL even though records end at NUL (rg:
        //     `path\0foo\nbar\0`), so a filename is never confused with a record.
        let (h_n0, out_n0) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-0".to_string(),
                "-H".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_n0.matched && out_n0.len() == p.len() + 1 + "foo\nbar".len() + 1);
        assert!(out_n0.starts_with(&p));
        assert_eq!(out_n0.as_bytes()[p.len()], 0);
        assert!(out_n0[p.len() + 1..].starts_with("foo\nbar"));
        assert_eq!(out_n0.as_bytes()[out_n0.len() - 1], 0);
        // 4. `-l` and `-c` end with NUL instead of newline, and NUL is a record terminator, never a
        //    binary marker.
        let (h_l, out_l) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-l".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_l.matched && out_l.len() == p.len() + 1);
        assert!(out_l.starts_with(&p));
        assert_eq!(out_l.as_bytes()[out_l.len() - 1], 0);
        let (h_c, out_c) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_c.matched && t_record(&out_c, "1"));
        assert_eq!(out_c.as_bytes()[out_c.len() - 1], 0);
        assert!(!out_c.contains("binary"));
        // 5. Context lines keep their own NUL terminators (`rg --null-data -n -A1`).
        let p_ctx = t_binary_records(&root, "ctx.dat", "a", 1, "target", 1).unwrap();
        let (h_ctx, out_ctx) = t_search(
            &p_ctx,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-n".to_string(),
                "-A1".to_string(),
                "target".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ctx.matched && t_record(&out_ctx, "2:target"));
        assert_eq!(out_ctx.as_bytes()[out_ctx.len() - 1], 0);
        // 6. A pattern's own newline stands for the record's newline: `x\ny` matches `x\ny\0`.
        let p_nl = t_binary_records(&root, "nl.dat", "x\ny", 1, "", 0).unwrap();
        let (h_nl, out_nl) = t_search(
            &p_nl,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "x\ny".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_nl.matched && t_record(&out_nl, "x\ny"));
        assert_eq!(out_nl.as_bytes()[out_nl.len() - 1], 0);
        // 7. The same file without `--null-data` is binary; with it, it is not.
        let p_bin = t_binary_records(&root, "bin.dat", "hello", 1, "needle", 1).unwrap();
        let (h_plain, out_plain) =
            t_search(&p_bin, &["needle".to_string()], PathOrigin::Explicit).unwrap();
        assert!(h_plain.matched && out_plain.contains("binary file matches"));
        let (h_nd, out_nd) = t_search(
            &p_bin,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_nd.matched && t_record(&out_nd, "needle"));
        assert_eq!(out_nd.as_bytes()[out_nd.len() - 1], 0);
    };
}

#[test]
fn v0_1_5_r1_null_data_also_governs_walked_files() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_nd_walk").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p_w = t_binary_records(&root, "a.dat", "needle\nsecond", 1, "other", 1).unwrap();
        let (m, out) =
            t_walk_hits(&root, &["--null-data".to_string(), "needle".to_string()]).unwrap();
        assert!(m);
        assert!(t_record(&out, &format!("{p_w}:needle\nsecond")));
        assert_eq!(out.as_bytes()[out.len() - 1], 0);
    };
}

#[test]
fn v0_1_5_r1_null_data_reads_a_walked_file_past_walked_whole_max_as_one_record() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_nd_big").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // One record larger than WALKED_WHOLE_MAX (256 KiB) that holds newlines and the match late:
        // the newline-block streaming path would split it, so this pins the whole-record walk.
        let pad = flags_repeat("x", 300_000);
        let rec = format!("pad{pad}\nneedle\nsecond");
        let p = t_binary_records(&root, "big.dat", &rec, 1, "", 0).unwrap();
        assert!(rec.len() > 262144);
        let (m, out) =
            t_walk_hits(&root, &["--null-data".to_string(), "needle".to_string()]).unwrap();
        assert!(m);
        assert_eq!(out.len(), p.len() + 1 + rec.len() + 1);
        assert!(out.starts_with(&format!("{p}:")));
        assert!(out[p.len() + 1..].starts_with(&rec));
        assert_eq!(out.as_bytes()[out.len() - 1], 0);
    };
}

#[test]
fn v0_1_5_r1_a_binary_are_last_flag_wins_and_the_ignore_flags_parse_into_opts() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_ab").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let o_ab = t_opts(&[
            "-a".to_string(),
            "--binary".to_string(),
            "needle".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_ab.binary && !o_ab.text);
        let o_ba = t_opts(&[
            "--binary".to_string(),
            "-a".to_string(),
            "needle".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_ba.text && !o_ba.binary);
        let o_uuu_a = t_opts(&[
            "-uuu".to_string(),
            "-a".to_string(),
            "needle".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_uuu_a.text && !o_uuu_a.binary);
        let o_a_uuu = t_opts(&[
            "-a".to_string(),
            "-uuu".to_string(),
            "needle".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_a_uuu.binary && !o_a_uuu.text);
        // Flag order decides between the notice and the raw text line.
        let p = t_binary_records(&root, "bin.dat", "hello", 1, "needle", 1).unwrap();
        let (h_ab, out_ab) = t_search(
            &p,
            &[
                "-a".to_string(),
                "--binary".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ab.matched && out_ab.contains("binary file matches"));
        let (h_ba, out_ba) = t_search(
            &p,
            &[
                "--binary".to_string(),
                "-a".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ba.matched && out_ba.contains("needle"));
        assert!(!out_ba.contains("binary file matches"));
        // Lane 2's ignore hooks are parsed (each is one `walk.Options` line once that lane lands).
        let o_ig = t_opts(&[
            "--no-ignore-dot".to_string(),
            "--no-ignore-global".to_string(),
            "--no-ignore-exclude".to_string(),
            "--no-ignore-files".to_string(),
            "--ignore-file-case-insensitive".to_string(),
            "--one-file-system".to_string(),
            "--require-git".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_ig.no_ignore_dot && o_ig.no_ignore_global && o_ig.no_ignore_exclude);
        assert!(o_ig.no_ignore_files && o_ig.ignore_file_case_insensitive && o_ig.one_file_system);
        assert!(!o_ig.no_require_git);
        let o_nrg = t_opts(&[
            "--require-git".to_string(),
            "--no-require-git".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_nrg.no_require_git);
    };
}

#[test]
fn v0_1_5_r1_r3_null_data_starts_a_fresh_context_window_per_file_and_nul_ends_the_gap() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_nd_files").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let f1 = t_binary_records(&root, "f1.dat", "a\nx", 1, "b ny", 1).unwrap();
        let f2 = t_binary_records(&root, "f2.dat", "c\nx", 1, "d\ny", 1).unwrap();
        // Each file begins its own window: f1's `last_printed` must not swallow f2's `--` gap, and
        // that gap is a record, so it ends with NUL instead of a stray newline.
        let (m, out) = flags_search_seq(
            &[f1.clone(), f2.clone()],
            &[
                "--null-data".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "-I".to_string(),
                "x".to_string(),
            ],
        )
        .unwrap();
        assert!(m);
        assert_eq!(
            out,
            join_records(
                &[
                    "a\nx".to_string(),
                    "b ny".to_string(),
                    "--".to_string(),
                    "c\nx".to_string(),
                    "d\ny".to_string()
                ],
                0
            )
        );
        // The heading gap goes through `Format.term` too, so no newline appears between files.
        let (mh, out_h) = flags_search_seq(
            &[f1.clone(), f2.clone()],
            &[
                "--null-data".to_string(),
                "--heading".to_string(),
                "-H".to_string(),
                "x".to_string(),
            ],
        )
        .unwrap();
        assert!(mh);
        assert_eq!(
            out_h,
            join_records(
                &[
                    f1,
                    "a\nx".to_string(),
                    String::new(),
                    f2,
                    "c\nx".to_string()
                ],
                0
            )
        );
    };
}

#[test]
fn v0_1_5_r1_r3_an_inter_file_gap_is_a_record_terminator_under_null_data() {
    let o = t_opts(&[
        "--null-data".to_string(),
        "-C".to_string(),
        "1".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    let mut b = Vec::new();
    assert_eq!(push_group_sep_if_needed(&mut b, &o), 3);
    assert!(b.len() == 3 && b[0] == 45 && b[1] == 45 && b[2] == 0);
    let oh = t_opts(&[
        "--null-data".to_string(),
        "--heading".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    b.clear();
    assert!(push_group_sep_if_needed(&mut b, &oh) == 1 && b[0] == 0);
    // Without `--null-data` the same gap stays `--\n` / a blank `\n` line.
    let o_n = t_opts(&["-C".to_string(), "1".to_string(), "x".to_string()]).unwrap();
    b.clear();
    assert!(push_group_sep_if_needed(&mut b, &o_n) == 3 && b[2] == NL);
}

#[test]
fn v0_1_5_r1_r3_no_unicode_reaches_pcre2_the_fold_needles_and_null_data_alike() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_uni2").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // `-P --no-unicode`: PCRE2's `\w` is ASCII, exactly as on the default engine.
        let p_cafe = t_text(&root, "cafe.txt", "café\n").unwrap();
        let (h_p, out_p) = t_search(
            &p_cafe,
            &[
                "-I".to_string(),
                "-P".to_string(),
                "--no-unicode".to_string(),
                "-o".to_string(),
                "\\w+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_p.matched && out_p == "caf\n");
        // `--no-pcre2-unicode` (the deprecated alias) still turns Unicode folding off under `-P`,
        // while the Unicode default keeps folding `ſ` to `s`.
        let p_sk = t_text(&root, "sk.txt", "ſſ\n").unwrap();
        let (h_alias, out_alias) = t_search(
            &p_sk,
            &[
                "-I".to_string(),
                "-P".to_string(),
                "--no-pcre2-unicode".to_string(),
                "-i".to_string(),
                "s+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_alias.matched && out_alias.is_empty());
        let (h_uni, out_uni) = t_search(
            &p_sk,
            &[
                "-I".to_string(),
                "-P".to_string(),
                "-i".to_string(),
                "s+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_uni.matched && out_uni == "ſſ\n");
        // `--null-data` + `-i -F`: no Unicode fold needle is built, so the ASCII `ss` never matches.
        let p_nul = t_binary_records(&root, "sk.dat", "ſſ", 1, "", 0).unwrap();
        let (h_nd, out_nd) = t_search(
            &p_nul,
            &[
                "--null-data".to_string(),
                "--no-unicode".to_string(),
                "-i".to_string(),
                "-F".to_string(),
                "ss".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_nd.matched && out_nd.is_empty());
        let (h_ndu, out_ndu) = t_search(
            &p_nul,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-i".to_string(),
                "-F".to_string(),
                "ss".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ndu.matched && t_record(&out_ndu, "ſſ"));
    };
}

#[test]
fn p3_null_data_anchors_the_whole_nul_record_not_its_inner_newlines() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_jf_nulrec").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = t_host_join(&root, "n.dat");
        let mut bytes = "aaa\nbbb".as_bytes().to_vec();
        bytes.push(0);
        sys::Fs::write(&p, &bytes).unwrap();
        // Record-inner newlines are ordinary bytes: ^/$ never see them.
        let (h_b, _ob) = config_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "^bbb".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_b.matched);
        let (h_a, _oa) = config_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "aaa$".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_a.matched);
        let (h_x, _ox) = config_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-x".to_string(),
                "aaa".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_x.matched);
        // Record edges are real: ^aaa, bbb$ and -x on the whole record all match.
        let (h_s, out_s) = config_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "^aaa".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_s.matched && t_record(&out_s, "aaa\nbbb"));
        let (h_e, out_e) = config_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "bbb$".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_e.matched && t_record(&out_e, "aaa\nbbb"));
        let (h_w, out_w) = config_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-x".to_string(),
                "aaa\nbbb".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_w.matched && t_record(&out_w, "aaa\nbbb"));
        // -o spans stay inside the record, with record-edge anchors.
        let (h_o, out_o) = config_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-o".to_string(),
                "-N".to_string(),
                "bbb$".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_o.matched && t_record(&out_o, "bbb"));
        // An explicit -U still compiles the multi-line engine, so ^ sees the record's newline…
        let (h_u, out_u) = config_search(
            &p,
            &[
                "--null-data".to_string(),
                "-U".to_string(),
                "-I".to_string(),
                "^bbb".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_u.matched && t_record(&out_u, "aaa\nbbb"));
        // …and --multiline-dotall still lets . cross it, matching `rg --null-data -U`.
        let (h_d, out_d) = config_search(
            &p,
            &[
                "--null-data".to_string(),
                "-U".to_string(),
                "--multiline-dotall".to_string(),
                "-I".to_string(),
                "aaa.bbb".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_d.matched && t_record(&out_d, "aaa\nbbb"));
    };
}

/// Writes `pre`, one NUL, then `post`, returning the path.
pub fn flags_bin(root: &str, name: &str, pre: &str, post: &str) -> Result<String, sys::IoError> {
    t_binary(root, name, pre, 1, post)
}

pub fn flags_walk(root: &str, args: &[String]) -> Result<(bool, String, Totals), Failure> {
    let opts = t_opts(args)?;
    let mut totals = Totals::default();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let res = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        None,
        &[],
        &opts,
        &Engine::new(&opts)?,
        false,
        2,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok((res.matched, from_utf8_lossy(&sink[..]), totals))
}

/// A > 400 KiB deterministic line file: a match every 37th line, short enough to stay on the
/// whole-file (not HUGE) context path.
pub fn flags_big_file(root: &str) -> Result<String, sys::IoError> {
    let p = t_host_join(root, "big.txt");
    let mut s = String::new();
    let mut i: usize = 0;
    while s.len() < 430_000 {
        if i.is_multiple_of(37) {
            s.push_str("MATCH ");
        }
        let mut j: usize = 0;
        while j < 48 {
            s.push('x');
            j += 1;
        }
        s.push('\n');
        i += 1;
    }
    sys::Fs::write(&p, s.as_bytes())?;
    Ok(p.clone())
}

#[test]
fn v0_1_5_v_reports_the_pre_nul_line_of_a_walked_binary_and_binary_and_v_json_keep_rg_parity() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_inv").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = flags_bin(&root, "p.bmp", "BM\n", "xyz\n").unwrap();
        let (h_e, out_e) = t_search(
            &p,
            &["-v".to_string(), "needle".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_e.matched);
        assert!(out_e.contains("binary file matches"));
        let (matched_w, out_w, _tm) =
            flags_walk(&root, &["-v".to_string(), "needle".to_string()]).unwrap();
        assert!(matched_w);
        assert!(out_w.contains(":BM\n"));
        assert!(out_w.contains("WARNING: stopped searching binary file after match"));
        assert!(!out_w.contains("xyz"));
        let (h_b, out_b) = t_search(
            &p,
            &[
                "--binary".to_string(),
                "-v".to_string(),
                "needle".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_b.matched && out_b.contains("binary file matches"));
        let (h_j, out_j) = t_search(
            &p,
            &["-v".to_string(), "--json".to_string(), "needle".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_j.matched && h_j.matched_lines == 2);
        assert_eq!(h_j.searched, 3);
        assert!(out_j.contains("\"line_number\":1"));
        assert!(out_j.contains("\"line_number\":2"));
        assert!(out_j.contains("\\u0000xyz\\n"));
        assert!(out_j.contains("\"bytes_searched\":3"));
    };
}

#[test]
fn v0_1_5_stats_and_json_bytes_searched_count_the_pre_nul_prefix_of_an_abandoned_binary() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_stats").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let text = t_host_join(&root, "t.txt");
        sys::Fs::write(&text, "0123456789ab".as_bytes()).unwrap();
        let bin = flags_bin(&root, "p.bmp", "BM\n", "xyz\n").unwrap();
        let (ht, _txt) = t_search(
            &text,
            &["--stats".to_string(), "zzz".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert_eq!(ht.searched, 12);
        let (hb, _bin) = t_search(
            &bin,
            &["--stats".to_string(), "zzz".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert_eq!(hb.searched, 3);
        let (hj, _jbin) = t_search(
            &bin,
            &["--json".to_string(), "zzz".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert_eq!(hj.searched, 3);
        // Walked: the abandoned binary still counts as searched with its 3-byte pre-NUL prefix,
        // so `--stats` totals are 12 + 3 = 15 bytes over 2 files (rg's bin-stats-mix).
        let (wm, wout, wt) =
            flags_walk(&root, &["--stats".to_string(), "zzz".to_string()]).unwrap();
        assert!(!wm && wout.is_empty());
        assert!(wt.searches == 2 && wt.bytes == 15 && wt.matched_files == 0);
        // `-v --stats`: both pre-NUL text lines are inverted matches; the binary is still 3 bytes.
        let (vm, vout, vt) = flags_walk(
            &root,
            &["-v".to_string(), "--stats".to_string(), "zzz".to_string()],
        )
        .unwrap();
        assert!(vm && vout.contains(":BM\n"));
        assert!(vt.searches == 2 && vt.bytes == 15 && vt.matched_files == 2);
        // `-v --stats` on a pattern the prefix holds: only the text file inverts, 3 bytes searched.
        let (pm, pout, pt) = flags_walk(
            &root,
            &["-v".to_string(), "--stats".to_string(), "BM".to_string()],
        )
        .unwrap();
        assert!(pm && !pout.contains(":BM\n"));
        assert!(pt.searches == 2 && pt.bytes == 15 && pt.matched_files == 1);
    };
}

#[test]
fn v0_1_5_json_line_numbers_count_only_newlines_in_nul_bearing_files() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_nul").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = t_host_join(&root, "n");
        let mut v = "aa".as_bytes().to_vec();
        v.push(0);
        v.extend_from_slice("bb\ncc needle".as_bytes());
        v.push(0);
        v.extend_from_slice("dd\nee needle\n".as_bytes());
        sys::Fs::write(&p, &v).unwrap();
        let (h, out) = t_search(
            &p,
            &["--json".to_string(), "needle".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h.matched && h.matched_lines == 2 && h.searched == 2);
        assert!(out.contains("\"line_number\":2"));
        assert!(out.contains("\"line_number\":3"));
        assert!(!out.contains("\"line_number\":5"));
        assert!(out.contains("cc needle\\u0000dd\\n"));
        assert!(out.contains("\"bytes_searched\":2"));
    };
}

#[test]
fn p1_7_files_prints_an_explicit_non_regular_operand_dev_null_and_a_fifo() {
    {
        let _layers = layers(&["W15Env", "Tasks.Deterministic", "Stdio.Capture"]);
        if os::windows() {
            return;
        }
        let present = sys::Fs::exists("/dev/null").unwrap();
        assert!(present);
        // `flush` writes fd 1 directly, so a test pins the exit status (`matched`, rc 0) and
        // the walk-level contract; the printed path is `display_path(root)` under `push_path`.
        let r_dev = run_with_args(
            &[
                "--no-config".to_string(),
                "--files".to_string(),
                "/dev/null".to_string(),
            ],
            &Vec::new(),
        )
        .unwrap();
        assert!(r_dev.matched && !r_dev.had_error);
        let root = t_fresh("b2_hgrep_p17_fifo").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let fifo = path::join(&root, "pipe");
        assert!(t_mkfifo(&fifo));
        let r_fifo = run_with_args(
            &[
                "--no-config".to_string(),
                "--files".to_string(),
                fifo.clone(),
            ],
            &Vec::new(),
        )
        .unwrap();
        assert!(r_fifo.matched && !r_fifo.had_error);
        // A walked directory lists regular files only (rg parity): the FIFO inside it is not
        // printed, while the same path named as an operand above is.
        let r_dir = run_with_args(
            &[
                "--no-config".to_string(),
                "--files".to_string(),
                root.clone(),
            ],
            &Vec::new(),
        )
        .unwrap();
        assert!(!r_dir.matched && !r_dir.had_error);
    };
}

#[test]
fn p1_7_walk_rawwalk_yields_an_explicit_dev_null_operand_instead_of_skipping_it() {
    if os::windows() {
        return;
    }
    {
        let present = sys::Fs::exists("/dev/null").unwrap();
        assert!(present);
        let mut w = walker::RawWalk::new(walker::raw_options(&["/dev/null".to_string()]));
        match w.next() {
            Some(e) => {
                assert!(e.rel.is_empty() && &e.name[..] == b"null");
                assert!(!matches!(e.kind, sys::FileKind::Dir));
            }
            None => {
                unreachable!();
            }
        }
        assert!(w.next().is_none());
    };
}

#[test]
fn v0_1_6_empty_null_data_records_are_lines_and_match_empty_patterns() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v016_nd").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = t_nuls(&root, "f3", 3).unwrap();
        // `-c ''` and `-c '^$'` count every empty record (rg prints `3\0`).
        let (h_c, out_c) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                String::new(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_c.matched && t_record(&out_c, "3"));
        let (h_e, out_e) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "^$".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_e.matched && t_record(&out_e, "3"));
        let (h_cm, out_cm) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "--count-matches".to_string(),
                String::new(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_cm.matched && t_record(&out_cm, "3"));
        // `-x ''`, `--passthru ''` and `-o ''` print the three records, each ending in NUL.
        let (h_x, out_x) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-x".to_string(),
                String::new(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_x.matched && stream_nul_records(&out_x, 3));
        let (h_p, out_p) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "--passthru".to_string(),
                String::new(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_p.matched && stream_nul_records(&out_p, 3));
        let (h_o, out_o) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-o".to_string(),
                String::new(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_o.matched && stream_nul_records(&out_o, 3));
        // `-v ''` selects nothing, `-l`/`-q` report a match, and `--files-without-match` does not.
        let (h_v, out_v) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-v".to_string(),
                String::new(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_v.matched && out_v.is_empty());
        let (h_l, out_l) = t_search(
            &p,
            &["--null-data".to_string(), "-l".to_string(), String::new()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(
            h_l.matched && out_l.len() == p.len() + 1 && out_l.as_bytes()[out_l.len() - 1] == 0
        );
        let (h_q, out_q) = t_search(
            &p,
            &["--null-data".to_string(), "-q".to_string(), String::new()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_q.matched && out_q.is_empty());
        let (h_fw, out_fw) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "--files-without-match".to_string(),
                String::new(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_fw.matched && out_fw.is_empty());
        // A non-empty pattern still finds nothing in an empty record.
        let (h_a, out_a) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "a".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_a.matched && out_a.is_empty());
    };
}

#[test]
fn v0_1_6_null_data_transcodes_e_and_bom_before_nul_splitting() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v016_u16").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let le = stream_utf16(
            &root,
            "le16",
            &["foo".to_string(), "bar".to_string()],
            false,
            false,
        )
        .unwrap();
        let be = stream_utf16(
            &root,
            "be16",
            &["foo".to_string(), "bar".to_string()],
            true,
            false,
        )
        .unwrap();
        let bom_le = stream_utf16(
            &root,
            "bomle",
            &["foo".to_string(), "bar".to_string()],
            false,
            true,
        )
        .unwrap();
        let bom_be = stream_utf16(
            &root,
            "bombe",
            &["foo".to_string(), "bar".to_string()],
            true,
            true,
        )
        .unwrap();
        for path in &[le.clone(), be.clone(), bom_le.clone(), bom_be.clone()] {
            let enc = if *path == be || *path == bom_be {
                "utf-16be".to_string()
            } else {
                "utf-16le".to_string()
            };
            let (h_c, out_c) = t_search(
                path,
                &[
                    "--null-data".to_string(),
                    "-E".to_string(),
                    enc,
                    "-I".to_string(),
                    "-c".to_string(),
                    "foo".to_string(),
                ],
                PathOrigin::Explicit,
            )
            .unwrap();
            assert!(h_c.matched && t_record(&out_c, "1"));
        }
        // A BOM is auto-detected without -E, and the record prints its own decoded text.
        let (h_b, out_b) = t_search(
            &bom_le,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_b.matched && t_record(&out_b, "foo"));
        // `^bar$` sees the record's boundaries, never the UTF-16 NUL padding.
        let (h_r, out_r) = t_search(
            &le,
            &[
                "--null-data".to_string(),
                "-E".to_string(),
                "utf-16le".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "^bar$".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_r.matched && t_record(&out_r, "1"));
    };
}

#[test]
fn v0_1_6_crlf_null_data_and_the_unicode_flags_obey_last_flag_wins() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v016_lw").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let o_nc = t_opts(&[
            "--null-data".to_string(),
            "--crlf".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_nc.crlf && !o_nc.null_data);
        let o_cn = t_opts(&[
            "--crlf".to_string(),
            "--null-data".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_cn.null_data && !o_cn.crlf);
        // The same last flag decides the live search: `--crlf` last means NUL is binary again and
        // the count line ends CRLF; `--null-data` last means one NUL-terminated record.
        let ab = stream_raw(&root, "ab", b"a\x00b\x00").unwrap();
        let (h_nc, out_nc) = t_search(
            &ab,
            &[
                "--null-data".to_string(),
                "--crlf".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "a".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_nc.matched && out_nc == "1\r\n");
        let (h_cn, out_cn) = t_search(
            &ab,
            &[
                "--crlf".to_string(),
                "--null-data".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "a".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_cn.matched && t_record(&out_cn, "1"));
        let o_nu = t_opts(&[
            "--no-unicode".to_string(),
            "--unicode".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(!o_nu.no_unicode);
        let o_un = t_opts(&[
            "--unicode".to_string(),
            "--no-unicode".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_un.no_unicode);
        let o_np = t_opts(&[
            "--no-unicode".to_string(),
            "--pcre2-unicode".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(!o_np.no_unicode);
        let o_pn = t_opts(&[
            "--pcre2-unicode".to_string(),
            "--no-unicode".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_pn.no_unicode);
        // `--no-pcre2-unicode` writes the same `no_unicode` switch, disabling Unicode for every
        // engine (rg 14).
        let o_alias = t_opts(&[
            "--no-unicode".to_string(),
            "--no-pcre2-unicode".to_string(),
            "x".to_string(),
        ])
        .unwrap();
        assert!(o_alias.no_unicode);
        let o_alias2 = t_opts(&["--no-pcre2-unicode".to_string(), "x".to_string()]).unwrap();
        assert!(o_alias2.no_unicode);
    };
}

#[test]
fn v0_1_6_a_literal_nul_under_null_data_is_refused_a_mixed_class_is_not() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        assert!(stream_engine_refuses(&["--null-data".to_string(), "\\x00".to_string()]).unwrap());
        assert!(
            stream_engine_refuses(&["--null-data".to_string(), "a\\x00b".to_string()]).unwrap()
        );
        assert!(
            stream_engine_refuses(&["--null-data".to_string(), "[\\x00]".to_string()]).unwrap()
        );
        // A class with another scalar simply loses NUL, and NUL is an ordinary byte otherwise.
        assert!(
            !stream_engine_refuses(&["--null-data".to_string(), "[a\\x00]".to_string()]).unwrap()
        );
        assert!(
            !stream_engine_refuses(&["--null-data".to_string(), "[\\x00-\\x01]".to_string()])
                .unwrap()
        );
        assert!(!stream_engine_refuses(&["\\x00".to_string()]).unwrap());
        // PCRE2 keeps its own byte patterns, so it compiles a NUL escape.
        assert!(
            !stream_engine_refuses(&[
                "--null-data".to_string(),
                "-P".to_string(),
                "\\x00".to_string()
            ])
            .unwrap()
        );
    };
}

#[test]
fn v0_1_6_r2_byte_mode_w_literal_nul_routing_and_one_byte_empty_steps() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v016_r2").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let ff = stream_raw(&root, "ff", b"\xff\n").unwrap();
        let eacute = t_text(&root, "eacute", "é\n").unwrap();
        // Byte-mode `-w` stays on the default engine: the raw byte is the match and ASCII bounds
        // are the word check (PCRE2 would judge the file as UTF-8).
        let (h_wff, out_wff) = t_search(
            &ff,
            &[
                "--no-unicode".to_string(),
                "-a".to_string(),
                "-I".to_string(),
                "-w".to_string(),
                "--count-matches".to_string(),
                "\\xff".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_wff.matched && out_wff == "1\n");
        let (h_wd, out_wd) = t_search(
            &ff,
            &[
                "--no-unicode".to_string(),
                "-a".to_string(),
                "-I".to_string(),
                "-w".to_string(),
                "--count-matches".to_string(),
                ".".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_wd.matched && out_wd == "1\n");
        // The line path refuses a literal NUL under `--null-data` too, for the default engine only.
        assert!(
            stream_engine_refuses(&[
                "--null-data".to_string(),
                "--no-unicode".to_string(),
                "-w".to_string(),
                "\\x00".to_string()
            ])
            .unwrap()
        );
        assert!(stream_engine_refuses(&["--null-data".to_string(), "\\x00".to_string()]).unwrap());
        assert!(
            !stream_engine_refuses(&[
                "--null-data".to_string(),
                "--auto-hybrid-regex".to_string(),
                "\\x00".to_string()
            ])
            .unwrap()
        );
        // A non-ASCII scalar cannot join a byte class: `rg` refuses it instead of falling to PCRE2.
        assert!(
            stream_engine_refuses(&[
                "--no-unicode".to_string(),
                "[é]".to_string(),
                "x".to_string()
            ])
            .unwrap()
        );
        // Empty matches step one byte in byte mode, so `é\n` holds three (`rg` counts three).
        let (h_e, out_e) = t_search(
            &eacute,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "--count-matches".to_string(),
                String::new(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_e.matched && out_e == "3\n");
        let (h_a, out_a) = t_search(
            &eacute,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "--count-matches".to_string(),
                "a*".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_a.matched && out_a == "3\n");
    };
}

#[test]
fn v0_1_6_r3e_null_data_byte_mode_empty_matches_step_one_byte() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v016_r3e").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let enul = t_text(&root, "enul", "é\x00").unwrap();
        // The NUL record \`é\0\` holds three empty matches in byte mode (rg prints \`3\0\`).
        let (h_nul, out_nul) = t_search(
            &enul,
            &[
                "--null-data".to_string(),
                "--no-unicode".to_string(),
                "-I".to_string(),
                "--count-matches".to_string(),
                String::new(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_nul.matched && t_record(&out_nul, "3"));
    };
}

#[test]
fn p0_null_data_streams_records_across_read_block_with_exact_numbers_offsets_and_counts() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_v016_nd_stream").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = stream_null_fixture(&root, "stream.dat").unwrap();
        let st = sys::Fs::stat(&p).unwrap();
        assert_eq!(st.len, 135594);
        // Record numbers count NUL records, not the inner newlines of record 7.
        let (h_n, o_n) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-n".to_string(),
                "hit".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_n.matched && h_n.matched_lines == 3);
        assert_eq!(
            o_n,
            join_records(
                &[
                    "4:hit one".to_string(),
                    "6:hit two".to_string(),
                    "8:hit three".to_string()
                ],
                0
            )
        );
        let (h_c, o_c) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "hit".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_c.matched && h_c.matched_lines == 3);
        assert_eq!(o_c, join_records(&["3".to_string()], 0));
        let (h_o, o_o) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-o".to_string(),
                "hit".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_o.matched && h_o.matched_lines == 3);
        assert_eq!(
            o_o,
            join_records(
                &["hit".to_string(), "hit".to_string(), "hit".to_string()],
                0
            )
        );
        // Byte offsets are absolute across the 64 KiB block boundary.
        let (h_b, o_b) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-n".to_string(),
                "-b".to_string(),
                "hit".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_b.matched);
        assert_eq!(
            o_b,
            join_records(
                &[
                    "4:135538:hit one".to_string(),
                    "6:135551:hit two".to_string(),
                    "8:135578:hit three".to_string()
                ],
                0
            )
        );
        let (h_ob, o_ob) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-n".to_string(),
                "-b".to_string(),
                "-o".to_string(),
                "hit".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ob.matched);
        assert_eq!(
            o_ob,
            join_records(
                &[
                    "4:135538:hit".to_string(),
                    "6:135551:hit".to_string(),
                    "8:135578:hit".to_string()
                ],
                0
            )
        );
        let (h_m, o_m) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-n".to_string(),
                "-m".to_string(),
                "2".to_string(),
                "hit".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_m.matched && h_m.matched_lines == 2);
        assert_eq!(
            o_m,
            join_records(&["4:hit one".to_string(), "6:hit two".to_string()], 0)
        );
        let (h_a, o_a) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-n".to_string(),
                "-A".to_string(),
                "1".to_string(),
                "hit".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_a.matched && h_a.matched_lines == 3);
        assert_eq!(
            o_a,
            join_records(
                &[
                    "4:hit one".to_string(),
                    "5-beta".to_string(),
                    "6:hit two".to_string(),
                    "7-gamma\nwith newline".to_string(),
                    "8:hit three".to_string(),
                    "9-omega".to_string()
                ],
                0
            )
        );
        let (h_bb, o_bb) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "-I".to_string(),
                "-n".to_string(),
                "-B".to_string(),
                "1".to_string(),
                "hit".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_bb.matched && h_bb.matched_lines == 3);
        assert_eq!(
            o_bb,
            join_records(
                &[
                    "3-alpha".to_string(),
                    "4:hit one".to_string(),
                    "5-beta".to_string(),
                    "6:hit two".to_string(),
                    "7-gamma\nwith newline".to_string(),
                    "8:hit three".to_string()
                ],
                0
            )
        );
        // JSON keeps each record's own NUL escaped and reports its absolute offset and spans.
        let (h_j, o_j) = t_search(
            &p,
            &[
                "--null-data".to_string(),
                "--json".to_string(),
                "hit".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_j.matched && h_j.matched_lines == 3 && h_j.matches == 3);
        assert!(o_j.contains("\"text\":\"hit one\\u0000\""));
        assert!(o_j.contains("\"line_number\":4,\"absolute_offset\":135538,\"submatches\":[{\"match\":{\"text\":\"hit\"},\"start\":0,\"end\":3}]"));
        assert!(o_j.contains("\"line_number\":8,\"absolute_offset\":135578"));
    };
}

#[test]
fn p0_null_data_walks_the_same_record_fixture_at_1_and_2_workers() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_v016_nd_walk").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let _p = stream_null_fixture(&root, "data.dat").unwrap();
        // A subdirectory keeps the 2-worker path on the listed parallel walker.
        sys::Fs::make_dir_all(&t_host_join(&root, "sub")).unwrap();
        let want = join_records(
            &[
                "4:hit one".to_string(),
                "6:hit two".to_string(),
                "8:hit three".to_string(),
            ],
            0,
        );
        let (m1, e1, o1) = t_parallel_walk(
            &root.clone(),
            &t_opts(&[
                "--null-data".to_string(),
                "-I".to_string(),
                "-n".to_string(),
                "hit".to_string(),
            ])
            .unwrap(),
            1,
        )
        .unwrap();
        assert!(m1 && !e1 && o1 == want);
        let (m2, e2, o2) = t_parallel_walk(
            &root.clone(),
            &t_opts(&[
                "--null-data".to_string(),
                "-I".to_string(),
                "-n".to_string(),
                "hit".to_string(),
            ])
            .unwrap(),
            2,
        )
        .unwrap();
        assert!(m2 && !e2 && o2 == want);
        let (c1, ce1, co1) = t_parallel_walk(
            &root.clone(),
            &t_opts(&[
                "--null-data".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "hit".to_string(),
            ])
            .unwrap(),
            1,
        )
        .unwrap();
        assert!(c1 && !ce1 && co1 == join_records(&["3".to_string()], 0));
        let (c2, ce2, co2) = t_parallel_walk(
            &root,
            &t_opts(&[
                "--null-data".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "hit".to_string(),
            ])
            .unwrap(),
            2,
        )
        .unwrap();
        assert!(c2 && !ce2 && co2 == join_records(&["3".to_string()], 0));
    };
}

#[test]
fn p1_json_streams_a_nul_padded_5k_line_with_exact_escapes_and_spans() {
    {
        let mut pad = vec![0; 5000];
        let hitv = "hit\n".as_bytes().to_vec();
        pad.extend_from_slice(&hitv[..]);
        let data = &pad[..];
        let o = t_opts(&[
            "-a".to_string(),
            "--json".to_string(),
            "-o".to_string(),
            "hit".to_string(),
        ])
        .unwrap();
        let e = Engine::new(&o).unwrap();
        let shape = file_shape(&o);
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let h = search_slice(
            "a.txt".as_bytes(),
            &o,
            &e,
            false,
            data,
            BinaryCheck::Checked,
            &mut sink,
            &mut ctx,
            &make_paint("a.txt".as_bytes(), &o, false, shape),
            shape,
        )
        .unwrap();
        let whole = to_str(&sink).unwrap();
        assert!(h.matched && h.matched_lines == 1);
        assert_eq!(text::count(&whole, "\\u0000"), 5000);
        assert!(whole.contains("\"line_number\":1,\"absolute_offset\":0,\"submatches\":[{\"match\":{\"text\":\"hit\"},\"start\":5000,\"end\":5003}]"));
        // The streamed JSON record is byte-identical to the buffered twin.
        let found = scan_block(data, &o, &e, None, true).unwrap();
        let mut buf = Vec::new();
        render_scan_block(
            &mut buf,
            "a.txt".as_bytes(),
            data,
            &found,
            1,
            0,
            &o,
            &e,
            false,
        );
        let mut live = Vec::new();
        let emitted = render_scan_block_live(
            &mut live,
            "a.txt".as_bytes(),
            data,
            &found,
            1,
            0,
            &o,
            &e,
            false,
            SinkMode::Flush,
        )
        .unwrap();
        let got = to_str(&live).unwrap();
        assert_eq!(emitted, got.len());
        assert_eq!(got, to_str(&buf).unwrap());
        assert_eq!(text::count(&got, "\\u0000"), 5000);
    };
}

#[test]
fn p1_c_b_passthru_on_an_explicit_binary_file_stop_at_the_first_nul() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_v016_binctx").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        assert!(
            stream_binary_miss(&t_binary(&root, "nul_first.bin", "", 1, "match\n").unwrap())
                .unwrap()
        );
        assert!(
            stream_binary_miss(&t_binary(&root, "a_nul.bin", "a", 1, "match\n").unwrap()).unwrap()
        );
        assert!(
            stream_binary_miss(
                &t_binary(&root, "lines_nul.bin", "x\nx\n", 1, "\nmatch\n").unwrap()
            )
            .unwrap()
        );
        assert!(
            stream_binary_hit(&t_binary(&root, "match_nul.bin", "match", 1, "\n").unwrap())
                .unwrap()
        );
        assert!(
            stream_binary_hit(&t_binary(&root, "match_x_nul.bin", "match\nx\n", 1, "\n").unwrap())
                .unwrap()
        );
    };
}

#[test]
fn p0_multi_file_null_data_m_1_clears_scratch_between_files_no_cross_file_leak() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_v016_nd_multi").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let f1 = t_host_join(&root, "f1.bin");
        let f2 = t_host_join(&root, "f2.bin");
        let mut b1 = "hit_one".as_bytes().to_vec();
        b1.push(0);
        let tail1 = "LEAK_FROM_F1".as_bytes().to_vec();
        b1.extend_from_slice(&tail1[..]);
        sys::Fs::write(&f1, &b1).unwrap();
        let mut b2 = "clean_second".as_bytes().to_vec();
        b2.push(0);
        sys::Fs::write(&f2, &b2).unwrap();
        let opts = t_opts(&[
            "--null-data".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "hit_one|LEAK_FROM_F1|clean_second".to_string(),
        ])
        .unwrap();
        let e = Engine::new(&opts).unwrap();
        let mut scratch = Vec::with_capacity(READ_BLOCK);
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let h1 = search_file(
            f1.as_bytes(),
            &opts,
            &e,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h1.matched && h1.matched_lines == 1);
        assert_eq!(scratch.len(), 0);
        sink.clear();
        let h2 = search_file(
            f2.as_bytes(),
            &opts,
            &e,
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h2.matched && h2.matched_lines == 1);
        let out2 = from_utf8_lossy(&sink[..]);
        assert!(out2.contains("clean_second"));
        assert!(!out2.contains("LEAK_FROM_F1"));
    };
}

#[test]
fn p1_q_passthru_c_b_on_explicit_binary_matches_rg_16_0_0_rc_0() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("b2_hgrep_v016_binq").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = t_binary(&root, "nul_m.bin", "", 1, "match\n").unwrap();
        let (h1, o1) = t_search(
            &p,
            &[
                "-q".to_string(),
                "--passthru".to_string(),
                "match".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h1.matched && o1.is_empty());
        let (h2, o2) = t_search(
            &p,
            &[
                "-q".to_string(),
                "-C".to_string(),
                "2".to_string(),
                "match".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h2.matched && o2.is_empty());
        let (h3, o3) = t_search(
            &p,
            &[
                "-q".to_string(),
                "-B".to_string(),
                "2".to_string(),
                "match".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h3.matched && o3.is_empty());
    };
}

/// Writes `body` to `name` under `root` and returns the file's path.
pub fn named_put(root: &str, name: &[u8], body: &[u8]) -> Result<Vec<u8>, os::Errno> {
    let dir = os::DirFd::open_dir(root)?;

    let fd = dir.open_at_bytes(name, os::O_WRONLY | os::O_CREAT | os::O_TRUNC, 420)?;

    os::write_all(&fd, body)?;
    let mut path = path_bytes(root.as_bytes());
    path.push(47);
    path.extend_from_slice(name);
    Ok(path)
}

/// Appends `needle N\n` for every `N` in `lo..hi`.
pub fn named_needles(out: &mut Vec<u8>, lo: usize, hi: usize) {
    for i in lo..hi {
        out.extend_from_slice("needle ".as_bytes());
        push_u64(out, i);
        out.push(NL);
    }
}

/// The reporter's file: `needle 1..10000`, `nul \0 here`, `needle 10001..10100` (NUL at 118898).
pub fn named_late() -> Vec<u8> {
    let mut b = Vec::new();
    named_needles(&mut b, 1, 10001);
    b.extend_from_slice(b"nul \x00 here\n");
    named_needles(&mut b, 10001, 10101);
    b
}

/// Non-matching filler, then `<word> \0 tail` (a 6-byte `word`) with its NUL at byte `at`, then
/// three matching lines.
pub fn named_nul_at(at: usize, word: &[u8]) -> Vec<u8> {
    let fill = at - 7;
    let mut b = Vec::with_capacity(at + 64);
    while b.len() + 64 <= fill {
        for _k in 0..63 {
            b.push(122);
        }
        b.push(NL);
    }
    let rest = fill - b.len();
    if rest > 0 {
        for _k in 0..rest - 1 {
            b.push(122);
        }
        b.push(NL);
    }
    b.extend_from_slice(word);
    b.extend_from_slice(b" \x00 tail\n");
    for _k in 0..3 {
        b.extend_from_slice(b"needle after\n");
    }
    b
}

/// ripgrep's notice for a named binary file whose first NUL is at `at`.
pub fn named_notice(at: usize) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice("binary file matches (found \"\\0\" byte around offset ".as_bytes());
    push_u64(&mut b, at);
    b.extend_from_slice(")\n".as_bytes());
    b
}

/// `rg needle PATH` piped (no path, no line numbers) under the given map choice.
pub fn named_opts(mmap: MmapMode) -> Options {
    let mut o = Options::new();
    o.mode = Mode::Lines;
    o.with_filename = false;
    o.line_number = false;
    o.color = sys::ColorMode::Never;
    o.query = "needle".to_string();
    o.patterns = vec!["needle".to_string()];
    o.mmap = mmap;
    o
}

/// Searches one named file into a fresh sink.
pub fn named_search(path: &[u8], opts: &Options) -> Result<Vec<u8>, Failure> {
    let e = Engine::new(opts)?;
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let _hit = search_file(
        path,
        opts,
        &e,
        false,
        PathOrigin::Explicit,
        &mut scratch,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
    )?;
    Ok(sink)
}

/// `n36_search` with the file's `FileHit` (`--stats` counts, bytes searched).
pub fn named_hit(path: &[u8], opts: &Options) -> Result<(FileHit, Vec<u8>), Failure> {
    let e = Engine::new(opts)?;
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let hit = search_file(
        path,
        opts,
        &e,
        false,
        PathOrigin::Explicit,
        &mut scratch,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
    )?;
    Ok((hit, sink))
}

/// `body` padded with non-matching 64-byte `z` lines to exactly `size` bytes.
pub fn named_padded(body: &[u8], size: usize) -> Vec<u8> {
    let mut b = Vec::with_capacity(size);
    b.extend_from_slice(body);
    while b.len() + 64 <= size {
        for _k in 0..63 {
            b.push(122);
        }
        b.push(NL);
    }
    if b.len() < size {
        while b.len() + 1 < size {
            b.push(122);
        }
        b.push(NL);
    }
    b
}

/// The reporter's file with a matching NUL line: `needle 1..10000`, `needle \0 nul` (NUL at
/// 118901), `needle 10001..10100`.
pub fn named_late2() -> Vec<u8> {
    let mut b = Vec::new();
    named_needles(&mut b, 1, 10001);
    b.extend_from_slice(b"needle \x00 nul\n");
    named_needles(&mut b, 10001, 10101);
    b
}

/// `count` copies of a 64-byte line: 63 `fill` bytes and a newline.
pub fn named_lines64(out: &mut Vec<u8>, fill: u8, count: usize) {
    for _i in 0..count {
        for _k in 0..63 {
            out.push(fill);
        }
        out.push(NL);
    }
}

#[test]
fn homebrew_tap_36_a_mapped_named_file_with_a_nul_past_64_kib_prints_every_match_like_rg() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_n36_late").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let body = named_late();
        let late = named_put(&root, b"late.txt", &body[..]).unwrap();
        // Mapped (Linux default, `--mmap`): the NUL at 118898 is past the mapped check, so all 10100
        // matches print and no notice follows.
        let mut want_map = Vec::new();
        named_needles(&mut want_map, 1, 10101);
        let got_map = named_search(&late[..], &named_opts(MmapMode::Always)).unwrap();
        assert!(got_map[..] == want_map[..]);
        // Read buffer (`--no-mmap`, macOS): lines 1..5553 fill the first 64 KiB read; the next read
        // holds the NUL, so ripgrep prints the notice instead of any match from it on.
        let mut want_read = Vec::new();
        named_needles(&mut want_read, 1, 5554);
        let notice = named_notice(118898);
        want_read.extend_from_slice(&notice[..]);
        let got_read = named_search(&late[..], &named_opts(MmapMode::Never)).unwrap();
        assert!(got_read[..] == want_read[..]);
    };
}

#[test]
fn homebrew_tap_36_the_mapped_check_ends_at_64_kib_a_nul_at_65535_is_binary_at_65536_is_text() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_n36_edge").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let body_last = named_nul_at(65535, b"filler");
        let at_last = named_put(&root, b"at65535.txt", &body_last[..]).unwrap();
        let body_past = named_nul_at(65536, b"filler");
        let past = named_put(&root, b"at65536.txt", &body_past[..]).unwrap();
        let got_last = named_search(&at_last[..], &named_opts(MmapMode::Always)).unwrap();
        let notice_last = named_notice(65535);
        assert!(got_last[..] == notice_last[..]);
        // Past the check the NUL line is plain text, and it is never printed, so nothing stops.
        let got_past = named_search(&past[..], &named_opts(MmapMode::Always)).unwrap();
        let want_past = b"needle after\nneedle after\nneedle after\n";
        assert!(&got_past[..] == want_past);
        // The read buffer still sees it: its second read starts at the last line end (65529).
        let got_read = named_search(&past[..], &named_opts(MmapMode::Never)).unwrap();
        let notice_past = named_notice(65536);
        assert!(got_read[..] == notice_past[..]);
    };
}

#[test]
fn homebrew_tap_36_a_mapped_file_stops_at_the_first_printed_line_holding_a_nul_match_or_context() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_n36_printed").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // The NUL line matches: ripgrep prints lines 1..10000, then the notice at that NUL.
        let mut body2 = Vec::new();
        named_needles(&mut body2, 1, 10001);
        body2.extend_from_slice(b"needle \x00 nul\n");
        named_needles(&mut body2, 10001, 10101);
        let late2 = named_put(&root, b"late2.txt", &body2[..]).unwrap();
        let mut want = Vec::new();
        named_needles(&mut want, 1, 10001);
        let notice2 = named_notice(118901);
        want.extend_from_slice(&notice2[..]);
        let got = named_search(&late2[..], &named_opts(MmapMode::Always)).unwrap();
        assert!(got[..] == want[..]);
        // The reporter's NUL line only prints as `-A 1` context, and that is enough to stop.
        let body = named_late();
        let late = named_put(&root, b"late.txt", &body[..]).unwrap();
        let mut ctx_opts = named_opts(MmapMode::Always);
        ctx_opts.after = 1;
        let mut want_ctx = Vec::new();
        named_needles(&mut want_ctx, 1, 10001);
        let notice = named_notice(118898);
        want_ctx.extend_from_slice(&notice[..]);
        let got_ctx = named_search(&late[..], &ctx_opts).unwrap();
        assert!(got_ctx[..] == want_ctx[..]);
        // `-v`: the NUL line is the only inverted match, so only the notice prints.
        let mut inv_opts = named_opts(MmapMode::Always);
        inv_opts.invert = true;
        let got_inv = named_search(&late[..], &inv_opts).unwrap();
        assert!(got_inv[..] == notice[..]);
    };
}

#[test]
fn homebrew_tap_36_a_nul_past_64_kib_keeps_ripgrep_s_verdict_at_and_past_2_mib() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_n36_huge").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let late = named_late();
        let mut want_map = Vec::new();
        named_needles(&mut want_map, 1, 10101);
        let mut want_read = Vec::new();
        named_needles(&mut want_read, 1, 5554);
        let notice = named_notice(118898);
        want_read.extend_from_slice(&notice[..]);
        // One byte under `HUGE` reads whole; `HUGE` and past stream (and fan out): same verdict.
        let sizes: &[usize] = &[HUGE - 1, HUGE, 3 * HUGE / 2];
        for i in 0..sizes.len() {
            let body = named_padded(&late[..], sizes[i]);
            let path = named_put(&root, b"cliff.txt", &body[..]).unwrap();
            let got_map = named_search(&path[..], &named_opts(MmapMode::Always)).unwrap();
            assert!(got_map[..] == want_map[..]);
            let got_read = named_search(&path[..], &named_opts(MmapMode::Never)).unwrap();
            assert!(got_read[..] == want_read[..]);
        }
        // A matching NUL line in a mapped 2 MiB file still ends the output, as rg's does.
        let late2 = named_late2();
        let body2 = named_padded(&late2[..], HUGE);
        let path2 = named_put(&root, b"cliff2.txt", &body2[..]).unwrap();
        let mut want2 = Vec::new();
        named_needles(&mut want2, 1, 10001);
        let notice2 = named_notice(118901);
        want2.extend_from_slice(&notice2[..]);
        let got2 = named_search(&path2[..], &named_opts(MmapMode::Always)).unwrap();
        assert!(got2[..] == want2[..]);
    };
}

#[test]
fn homebrew_tap_36_u_on_a_mapped_file_stops_at_the_nul_line_and_never_prints_a_raw_nul() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_n36_multi").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let body = named_late2();
        let late2 = named_put(&root, b"late2.txt", &body[..]).unwrap();
        let mut o = named_opts(MmapMode::Always);
        o.multiline = true;
        let mut want = Vec::new();
        named_needles(&mut want, 1, 10001);
        let notice = named_notice(118901);
        want.extend_from_slice(&notice[..]);
        let got = named_search(&late2[..], &o).unwrap();
        assert!(got[..] == want[..]);
    };
}

#[test]
fn homebrew_tap_36_a_utf_8_bom_file_s_read_buffer_starts_past_the_stripped_mark() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_n36_bom").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // After the mark, 1023 `y` lines and `x..xzz` fill ripgrep's first 64 KiB buffer exactly;
        // the next buffer holds the NUL (65603 past the mark). No line is `zz`.
        let mut b = Vec::new();
        b.extend_from_slice(b"\xef\xbb\xbf");
        named_lines64(&mut b, 121, 1023);
        for _k in 0..61 {
            b.push(120);
        }
        b.extend_from_slice(b"zz\n");
        named_lines64(&mut b, 121, 1);
        b.extend_from_slice(b"yy \x00 yy\nneedle tail\n");
        let path = named_put(&root, b"bomroll.txt", &b[..]).unwrap();
        let modes: &[MmapMode] = &[MmapMode::Never, MmapMode::Always];
        for i in 0..modes.len() {
            // The buffer is checked from its own start, never from 3 bytes back inside `x..xzz`.
            let mut zz = named_opts(modes[i]);
            zz.query = "zz".to_string();
            zz.patterns = vec!["zz".to_string()];
            zz.line_regexp = true;
            let (hit_zz, got_zz) = named_hit(&path[..], &zz).unwrap();
            assert!(!hit_zz.matched && got_zz.is_empty());
            let got = named_search(&path[..], &named_opts(modes[i])).unwrap();
            let notice = named_notice(65603);
            assert!(got[..] == notice[..]);
        }
    };
}

/// `prefix`, 70000 `x` bytes and a newline, then `suffix`: the late-NUL bodies below.
pub fn walked_mmap_body(prefix: &[u8], suffix: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(prefix.len() + 70001 + suffix.len());
    b.extend_from_slice(prefix);
    for _i in 0..70000 {
        b.push(120);
    }
    b.push(NL);
    b.extend_from_slice(suffix);
    b
}

/// Piped search options for `args` with an explicit map choice and no filename/line prefix.
pub fn walked_opts(args: &[String], mmap: MmapMode) -> Result<Options, Fault> {
    let mut o = argv_opts(args)?;
    o.with_filename = false;
    o.line_number = false;
    o.color = sys::ColorMode::Never;
    o.mmap = mmap;
    Ok(o)
}

/// Searches `path` as a walked regular file into a fresh sink.
pub fn walked_search(
    path: &[u8],
    opts: &Options,
    origin: PathOrigin,
) -> Result<(FileHit, Vec<u8>), Failure> {
    let e = Engine::new(opts)?;
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    if matches!(file_shape(opts), Shape::Context) {
        ctx.begin_file();
    }
    let hit = search_file(
        path,
        opts,
        &e,
        false,
        origin,
        &mut scratch,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
    )?;
    Ok((hit, sink))
}

#[test]
fn walked_files_under_mmap_follow_ripgrep_late_nul_semantics() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_walk_mmap").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 1. A NUL line no pattern prints stays invisible under an explicit map, with or without --binary.
        let nonmatch_body = walked_mmap_body(b"hit1\n", b"hit2\n\x00\nhit3\n");
        let nonmatch = named_put(&root, b"nonmatch.txt", &nonmatch_body[..]).unwrap();
        let (nm_hit, nm_out_b) = walked_search(
            &nonmatch[..],
            &walked_opts(&["hit".to_string()], MmapMode::Always).unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let nm_out = from_utf8_lossy(&nm_out_b[..]);
        assert!(nm_hit.matched && nm_hit.matched_lines == 3);
        assert_eq!(nm_out, "hit1\nhit2\nhit3\n");
        let (nmb_hit, nmb_out_b) = walked_search(
            &nonmatch[..],
            &walked_opts(
                &["--binary".to_string(), "hit".to_string()],
                MmapMode::Always,
            )
            .unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let nmb_out = from_utf8_lossy(&nmb_out_b[..]);
        assert!(nmb_hit.matched && nmb_out == "hit1\nhit2\nhit3\n");
        let (nmr_hit, nmr_out_b) = walked_search(
            &nonmatch[..],
            &walked_opts(&["hit".to_string()], MmapMode::Never).unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let nmr_out = from_utf8_lossy(&nmr_out_b[..]);
        assert!(nmr_hit.matched && nmr_out.contains("hit1\n"));
        assert!(nmr_out.contains("WARNING: stopped searching binary file after match"));
        assert!(!nmr_out.contains("hit2") && !nmr_out.contains("hit3"));
        // 2. Only a match on the printed NUL line: mapped walked files report nothing.
        let only_nul_body = walked_mmap_body(b"", b"hit2\x00bad\nhit3\n");
        let only_nul = named_put(&root, b"only_match_nul.txt", &only_nul_body[..]).unwrap();
        let (onn_hit, onn_out_b) = walked_search(
            &only_nul[..],
            &walked_opts(&["hit".to_string()], MmapMode::Always).unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!onn_hit.matched && onn_out_b.is_empty());
        let (onb_hit, onb_out_b) = walked_search(
            &only_nul[..],
            &walked_opts(
                &["--binary".to_string(), "hit".to_string()],
                MmapMode::Always,
            )
            .unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let onb_out = from_utf8_lossy(&onb_out_b[..]);
        assert!(onb_hit.matched && onb_out.contains("binary file matches"));
        // 3. A match before the printed NUL line: without --binary stop after it with the warning;
        //    with --binary the same stop reports the binary notice.
        let after_body = walked_mmap_body(b"hit1\n", b"hit2\x00bad\nhit3\n");
        let after_nul = named_put(&root, b"after_hit_nul.txt", &after_body[..]).unwrap();
        let (anh_hit, anh_out_b) = walked_search(
            &after_nul[..],
            &walked_opts(&["hit".to_string()], MmapMode::Always).unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let anh_out = from_utf8_lossy(&anh_out_b[..]);
        assert!(anh_hit.matched && anh_out.contains("hit1\n"));
        assert!(anh_out.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70010)"));
        assert!(!anh_out.contains("hit2") && !anh_out.contains("hit3"));
        let (anb_hit, anb_out_b) = walked_search(
            &after_nul[..],
            &walked_opts(
                &["--binary".to_string(), "hit".to_string()],
                MmapMode::Always,
            )
            .unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let anb_out = from_utf8_lossy(&anb_out_b[..]);
        assert!(anb_hit.matched && anb_out.contains("hit1\n"));
        assert!(anb_out.contains("binary file matches (found \"\\0\" byte around offset 70010)"));
        assert!(!anb_out.contains("hit2") && !anb_out.contains("hit3"));
        // 4. -B 1 still prints the context line owed before the NUL match line, with no notice.
        let b1_body = walked_mmap_body(b"", b"ctx_before\nhit2\x00bad\n");
        let b1 = named_put(&root, b"only_match_nul_b1.txt", &b1_body[..]).unwrap();
        let b1_opts = walked_opts(
            &["-B".to_string(), "1".to_string(), "hit".to_string()],
            MmapMode::Always,
        )
        .unwrap();
        let (b1_hit, b1_out_b) = walked_search(&b1[..], &b1_opts, PathOrigin::Walked).unwrap();
        let b1_out = from_utf8_lossy(&b1_out_b[..]);
        assert!(!b1_hit.matched && b1_out.contains("ctx_before"));
        assert!(!b1_out.contains("WARNING") && !b1_out.contains("binary"));
        // 5. A UTF-8 BOM is not mapped by ripgrep: walked files follow the read buffer instead.
        let bom_body = walked_mmap_body(b"\xef\xbb\xbfhit1\n", b"hit2\n\x00\nhit3\n");
        let bom_path = named_put(&root, b"bom_nonmatch.txt", &bom_body[..]).unwrap();
        let (bom_hit, bom_out_b) = walked_search(
            &bom_path[..],
            &walked_opts(&["hit".to_string()], MmapMode::Always).unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let bom_out = from_utf8_lossy(&bom_out_b[..]);
        assert!(bom_hit.matched && bom_out.contains("hit1"));
        assert!(bom_out.contains("WARNING: stopped searching binary file after match"));
        assert!(!bom_out.contains("hit3"));
        // 6. JSON reports binary_offset and stops a walked non---binary search at the printed NUL line;
        //    --binary scans on past it.
        let (aj_hit, aj_out_b) = walked_search(
            &after_nul[..],
            &walked_opts(&["--json".to_string(), "hit".to_string()], MmapMode::Always).unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let aj_out = from_utf8_lossy(&aj_out_b[..]);
        assert!(aj_hit.matched && aj_out.contains("hit1"));
        assert!(aj_out.contains("\"binary_offset\":70010"));
        assert!(!aj_out.contains("hit2"));
        let (oj_hit, oj_out_b) = walked_search(
            &only_nul[..],
            &walked_opts(&["--json".to_string(), "hit".to_string()], MmapMode::Always).unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!oj_hit.matched && oj_out_b.is_empty());
        let (obj_hit, obj_out_b) = walked_search(
            &only_nul[..],
            &walked_opts(
                &[
                    "--binary".to_string(),
                    "--json".to_string(),
                    "hit".to_string(),
                ],
                MmapMode::Always,
            )
            .unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let obj_out = from_utf8_lossy(&obj_out_b[..]);
        assert!(obj_hit.matched && obj_out.contains("hit2"));
        assert!(obj_out.contains("\"binary_offset\":70005"));
        // 7. Both real directory walkers (-j1 seq and -j2 sorted/unsorted) agree on these files.
        let walk_nm = t_host_join(&root, "walk_nm");
        sys::Fs::make_dir_all(&walk_nm).unwrap();
        let _ = named_put(&walk_nm, b"nonmatch.txt", &nonmatch_body[..]).unwrap();
        let sub_nm = t_host_join(&walk_nm, "sub");
        sys::Fs::make_dir_all(&sub_nm).unwrap();
        let _ = named_put(&sub_nm, b"dummy.txt", b"nothing\n").unwrap();
        let walk_after = t_host_join(&root, "walk_after");
        sys::Fs::make_dir_all(&walk_after).unwrap();
        let _ = named_put(&walk_after, b"after_hit_nul.txt", &after_body[..]).unwrap();
        let sub_after = t_host_join(&walk_after, "sub");
        sys::Fs::make_dir_all(&sub_after).unwrap();
        let _ = named_put(&sub_after, b"dummy.txt", b"nothing\n").unwrap();
        let (w1_nm, _, _, w1_nm_out) = run_par_dir(
            &walk_nm,
            &walked_opts(&["hit".to_string()], MmapMode::Always).unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(
            w1_nm
                && w1_nm_out.contains("hit1")
                && w1_nm_out.contains("hit2")
                && w1_nm_out.contains("hit3")
        );
        assert!(!w1_nm_out.contains("WARNING") && !w1_nm_out.contains("binary file"));
        let mut w2_opts =
            argv_opts(&["--sort".to_string(), "path".to_string(), "hit".to_string()]).unwrap();
        w2_opts.mmap = MmapMode::Always;
        let (w2_nm, _, _, w2_nm_out) = run_par_dir(&walk_nm, &w2_opts, false, 2).unwrap();
        assert!(
            w2_nm
                && w2_nm_out.contains("hit1")
                && w2_nm_out.contains("hit2")
                && w2_nm_out.contains("hit3")
        );
        assert!(!w2_nm_out.contains("WARNING") && !w2_nm_out.contains("binary file"));
        let (u2_nm, _, _, u2_nm_out) = run_par_dir(
            &walk_nm,
            &walked_opts(&["hit".to_string()], MmapMode::Always).unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(
            u2_nm
                && u2_nm_out.contains("hit1")
                && u2_nm_out.contains("hit2")
                && u2_nm_out.contains("hit3")
        );
        assert!(!u2_nm_out.contains("WARNING") && !u2_nm_out.contains("binary file"));
        let (w1_ah, _, _, w1_ah_out) = run_par_dir(
            &walk_after,
            &walked_opts(&["hit".to_string()], MmapMode::Always).unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(w1_ah && w1_ah_out.contains("hit1"));
        assert!(w1_ah_out.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70010)"));
        assert!(!w1_ah_out.contains("hit2") && !w1_ah_out.contains("hit3"));
        let mut w2_ah_opts =
            argv_opts(&["--sort".to_string(), "path".to_string(), "hit".to_string()]).unwrap();
        w2_ah_opts.mmap = MmapMode::Always;
        let (w2_ah, _, _, w2_ah_out) = run_par_dir(&walk_after, &w2_ah_opts, false, 2).unwrap();
        assert!(w2_ah && w2_ah_out.contains("hit1"));
        assert!(w2_ah_out.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70010)"));
        assert!(!w2_ah_out.contains("hit2") && !w2_ah_out.contains("hit3"));
        let (u2_ah, _, _, u2_ah_out) = run_par_dir(
            &walk_after,
            &walked_opts(&["hit".to_string()], MmapMode::Always).unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(u2_ah && u2_ah_out.contains("hit1"));
        assert!(u2_ah_out.contains("WARNING: stopped searching binary file after match (found \"\\0\" byte around offset 70010)"));
        assert!(!u2_ah_out.contains("hit2") && !u2_ah_out.contains("hit3"));
        // 8. JSON context and --passthru end records keep begin/end balanced and bytes_searched exact.
        let (b1j_hit, b1j_out_b) = walked_search(
            &b1[..],
            &walked_opts(
                &[
                    "--json".to_string(),
                    "-B".to_string(),
                    "1".to_string(),
                    "hit".to_string(),
                ],
                MmapMode::Always,
            )
            .unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let b1j_out = from_utf8_lossy(&b1j_out_b[..]);
        assert!(!b1j_hit.matched);
        assert!(
            b1j_out.contains("\"type\":\"begin\"")
                && b1j_out.contains("\"type\":\"context\"")
                && b1j_out.contains("\"type\":\"end\"")
        );
        assert!(b1j_out.contains("\"binary_offset\":70016"));
        assert!(
            b1j_out.contains("\"searches_with_match\":0")
                && b1j_out.contains("\"bytes_searched\":70016")
        );
        assert!(b1j_hit.searched == 70016 && b1j_hit.bytes_printed > 0);
        let pt_body = walked_mmap_body(b"", b"bad\x00line\nhit2\n");
        let pt_path = named_put(&root, b"passthru_nul.txt", &pt_body[..]).unwrap();
        let (pt_hit, pt_out_b) = walked_search(
            &pt_path[..],
            &walked_opts(
                &[
                    "--json".to_string(),
                    "--passthru".to_string(),
                    "hit".to_string(),
                ],
                MmapMode::Always,
            )
            .unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let pt_out = from_utf8_lossy(&pt_out_b[..]);
        assert!(!pt_hit.matched);
        assert!(pt_out.contains("\"type\":\"begin\"") && pt_out.contains("\"type\":\"end\""));
        assert!(
            pt_out.contains("\"binary_offset\":70004")
                && pt_out.contains("\"searches_with_match\":0")
                && pt_out.contains("\"bytes_searched\":70004")
        );
        assert!(pt_hit.searched == 70004 && pt_hit.bytes_printed > 0);
        let ab1_body = walked_mmap_body(b"hit1\n", b"ctx_before\nhit2\x00bad\n");
        let ab1 = named_put(&root, b"after_hit_nul_b1.txt", &ab1_body[..]).unwrap();
        let (ab1_hit, ab1_out_b) = walked_search(
            &ab1[..],
            &walked_opts(
                &[
                    "--json".to_string(),
                    "-B".to_string(),
                    "1".to_string(),
                    "hit".to_string(),
                ],
                MmapMode::Always,
            )
            .unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        let ab1_out = from_utf8_lossy(&ab1_out_b[..]);
        assert!(ab1_hit.matched && ab1_hit.searched == 70021);
        assert!(
            ab1_out.contains("\"bytes_searched\":70021")
                && ab1_out.contains("\"binary_offset\":70021")
        );
        assert!(!ab1_out.contains("hit2"));
        assert!(ab1_out.contains(&format!("\"bytes_printed\":{}", ab1_hit.bytes_printed)));
        let end_at = find_run(&ab1_out_b[..], 0, ab1_out_b.len(), b"{\"type\":\"end\"");
        assert!(end_at > 0 && ab1_hit.bytes_printed == end_at);
        let (ons_hit, _ons_out) = walked_search(
            &only_nul[..],
            &walked_opts(
                &["--stats".to_string(), "hit".to_string()],
                MmapMode::Always,
            )
            .unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        assert_eq!(ons_hit.searched, 70005);
        let (ahs_hit, _ahs_out) = walked_search(
            &after_nul[..],
            &walked_opts(
                &["--stats".to_string(), "hit".to_string()],
                MmapMode::Always,
            )
            .unwrap(),
            PathOrigin::Walked,
        )
        .unwrap();
        assert_eq!(ahs_hit.searched, 70010);
        let huge_dir = t_host_join(&root, "walk_huge_nul");
        sys::Fs::make_dir_all(&huge_dir).unwrap();
        let huge_sub = t_host_join(&huge_dir, "sub");
        sys::Fs::make_dir_all(&huge_sub).unwrap();
        let _ = named_put(&huge_sub, b"dummy.txt", b"nothing\n").unwrap();
        let mut huge_body = Vec::with_capacity(HUGE + 4096);
        huge_body.extend_from_slice("hit_start\n".as_bytes());
        let huge_x = vec![120; HUGE];
        huge_body.extend_from_slice(&huge_x[..]);
        huge_body.extend_from_slice("\n\x00\n".as_bytes());
        let huge_tail = "hit_tail_0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdefghij\n".to_string();
        for _i in 0..500 {
            huge_body.extend_from_slice(huge_tail.as_bytes());
        }
        huge_body.extend_from_slice("hit_end\n".as_bytes());
        let _ = named_put(&huge_dir, b"huge_mm.txt", &huge_body[..]).unwrap();
        let mut huge_opts =
            argv_opts(&["--sort".to_string(), "path".to_string(), "hit".to_string()]).unwrap();
        huge_opts.mmap = MmapMode::Always;
        let (huge_m, _, _, huge_out) = run_par_dir(&huge_dir, &huge_opts, false, 2).unwrap();
        assert!(
            huge_m
                && huge_out.contains("hit_start")
                && huge_out.contains("hit_tail_0123")
                && huge_out.contains("hit_end")
        );
        assert!(!huge_out.contains("WARNING:") && !huge_out.contains("binary file matches"));
        let huge_start_at = text::find(&huge_out, "hit_start").unwrap();
        let huge_end_at = text::find(&huge_out, "hit_end").unwrap();
        assert!(huge_start_at < huge_end_at);
        let huge_dir2 = t_host_join(&root, "walk_huge_stop");
        sys::Fs::make_dir_all(&huge_dir2).unwrap();
        let huge_sub2 = t_host_join(&huge_dir2, "sub");
        sys::Fs::make_dir_all(&huge_sub2).unwrap();
        let _ = named_put(&huge_sub2, b"dummy.txt", b"nothing\n").unwrap();
        let mut huge_stop_body = Vec::with_capacity(HUGE + 64);
        huge_stop_body.extend_from_slice("hit_before\n".as_bytes());
        huge_stop_body.extend_from_slice(&huge_x[..]);
        huge_stop_body.extend_from_slice("\nhit_nul\x00bad\nhit_after\n".as_bytes());
        let _ = named_put(&huge_dir2, b"huge_stop.txt", &huge_stop_body[..]).unwrap();
        let mut huge_stop_opts =
            argv_opts(&["--sort".to_string(), "path".to_string(), "hit".to_string()]).unwrap();
        huge_stop_opts.mmap = MmapMode::Always;
        let (huge_stop_m, _, _, huge_stop_out) =
            run_par_dir(&huge_dir2, &huge_stop_opts, false, 2).unwrap();
        assert!(huge_stop_m && huge_stop_out.contains("hit_before"));
        assert!(huge_stop_out.contains("WARNING: stopped searching binary file after match"));
        assert!(!huge_stop_out.contains("hit_nul") && !huge_stop_out.contains("hit_after"));
    };
}

#[test]
fn read_append_with_zero_cap_preserves_buffers_and_file_offset_and_caps_zero_spare_reads() {
    {
        let payload = b"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdefXYZ";
        let tf = test::TempFile::create("b2_hgrep_read_append_zero").unwrap();
        let path = tf.path();
        let w_err: Option<sys::IoError> =
            match (|| -> Result<Option<sys::IoError>, sys::IoError> {
                tf.write_all(payload)?;
                Ok(None)
            })() {
                Ok(v) => v,
                Err(e) => Some(e),
            };
        if let Some(e) = &w_err {
            tf.remove();
            panic!("{:?}", e.clone());
        }
        let _later = Defer(|| {
            os::unlink_quiet(&path);
        });
        tf.close().unwrap();
        let fd = os::open(&path, os::O_RDONLY, 0).unwrap();

        // New buffer (cap == 0) with spare == 0, count == 0: must not grow or advance fd.
        let mut fresh = Vec::new();
        assert_eq!(read_append(&fd, &mut fresh, 0, 0).unwrap(), 0);
        assert!(fresh.is_empty() && fresh.capacity() == 0);
        assert_eq!(fd.lseek(0, os::SEEK_CUR).unwrap(), 0);
        // Full buffer (len == cap) with spare == 0, count == 0: must not grow or advance fd.
        let mut full = Vec::with_capacity(4);
        full.extend_from_slice(b"PRE:");
        while full.len() < full.capacity() {
            full.push(46);
        }
        let full_len0 = full.len();
        let full_cap0 = full.capacity();
        assert!(full_len0 == full_cap0 && full_cap0 >= 4);
        assert_eq!(read_append(&fd, &mut full, 0, 0).unwrap(), 0);
        assert!(full.len() == full_len0 && full.capacity() == full_cap0);
        assert_eq!(fd.lseek(0, os::SEEK_CUR).unwrap(), 0);
        // Buffer with existing spare and count == 0: must not read or advance fd.
        let mut spare_buf = Vec::with_capacity(16);
        let spare_cap0 = spare_buf.capacity();
        assert_eq!(read_append(&fd, &mut spare_buf, 0, 0).unwrap(), 0);
        assert!(spare_buf.is_empty() && spare_buf.capacity() == spare_cap0);
        assert_eq!(fd.lseek(0, os::SEEK_CUR).unwrap(), 0);
        // New buffer with spare == 0, count == 1: must cap at 1 byte even though grow allocates >= 64.
        let mut one = Vec::new();
        assert_eq!(read_append(&fd, &mut one, 0, 1).unwrap(), 1);
        assert!(one.len() == 1 && one[0] == 48);
        assert_eq!(fd.lseek(0, os::SEEK_CUR).unwrap(), 1);
        // Full buffer with spare == 0, count == 1: must also cap at 1 byte and preserve prefix.
        assert_eq!(read_append(&fd, &mut full, 0, 1).unwrap(), 1);
        assert!(full.len() == full_len0 + 1 && full[full_len0] == 49);
        assert!(&full[0..4] == b"PRE:");
        assert_eq!(fd.lseek(0, os::SEEK_CUR).unwrap(), 2);
        // Subsequent zero-cap read at a non-zero offset preserves that offset.
        assert_eq!(read_append(&fd, &mut fresh, 0, 0).unwrap(), 0);
        assert!(fresh.is_empty() && fresh.capacity() == 0);
        assert_eq!(fd.lseek(0, os::SEEK_CUR).unwrap(), 2);
        // Non-zero spare with zero cap also preserves the file offset.
        let mut reserved = Vec::new();
        assert_eq!(read_append(&fd, &mut reserved, 16, 0).unwrap(), 0);
        assert_eq!(reserved.len(), 0);
        assert_eq!(fd.lseek(0, os::SEEK_CUR).unwrap(), 2);
    };
}

#[test]
fn nul_byte_parity_walked_mmap_summary_modes_buffered_late_nul_and_b_c_line_1() {
    {
        let _layers = layers(&["PoolTasks"]);
        let root = os::temp_dir("/tmp", "hgrep_nul_parity").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 1. Walked file with NUL past 64 KiB under explicit `--mmap`.
        let p_after = path::join(&root, "after.bin");
        let mut b_after = Vec::with_capacity(105000);
        for _i in 0..20000 {
            push_s(&mut b_after, "line\n");
        }
        push_s(&mut b_after, "HIT\nbad");
        let nul_after = b_after.len();
        b_after.push(0);
        push_s(&mut b_after, "x\n");
        sys::Fs::write(&p_after, &b_after).unwrap();
        let p_before = path::join(&root, "before.bin");
        let mut b_before = Vec::with_capacity(105000);
        for _i in 0..20000 {
            push_s(&mut b_before, "line\n");
        }
        push_s(&mut b_before, "bad");
        b_before.push(0);
        push_s(&mut b_before, "x\nHIT\n");
        sys::Fs::write(&p_before, &b_before).unwrap();
        let p_both = path::join(&root, "both.bin");
        let mut b_both = Vec::with_capacity(80000);
        for _i in 0..35000 {
            push_s(&mut b_both, "a\n");
        }
        push_s(&mut b_both, "HIT");
        b_both.push(0);
        push_s(&mut b_both, "x\nHIT\n");
        sys::Fs::write(&p_both, &b_both).unwrap();
        // `-c`, `--count-matches`, `-l`, `-q`, and `--files-without-match` when the NUL is not on a delivered line.
        let (h_c, o_c) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_c.matched && o_c == "1\n");
        let (h_cm, o_cm) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "--count-matches".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_cm.matched && o_cm == "1\n");
        let (h_l, o_l) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-l".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_l.matched && o_l == format!("{p_after}\n"));
        let (h_q, o_q) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-q".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_q.matched && o_q.is_empty());
        let (h_fwm_hit, o_fwm_hit) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "--files-without-match".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_fwm_hit.matched && o_fwm_hit.is_empty());
        let (h_fwm_miss, o_fwm_miss) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "--files-without-match".to_string(),
                "NOPE".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_fwm_miss.matched && o_fwm_miss == format!("{p_after}\n"));
        // Delivered context line holding a NUL suppresses `-c`; `-l`/`-q` keep an earlier match
        // unless `--stats` disables early exit (then binary quit clears `matched` and keeps counts).
        let (h_ac, o_ac) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-A1".to_string(),
                "-c".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_ac.matched && o_ac.is_empty());
        let (h_al, o_al) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-A1".to_string(),
                "-l".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_al.matched && o_al == format!("{p_after}\n"));
        let (h_aq, o_aq) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-A1".to_string(),
                "-q".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_aq.matched && o_aq.is_empty());
        let (h_als, o_als) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-A1".to_string(),
                "-l".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(
            !h_als.matched && o_als.is_empty() && h_als.matched_lines == 1 && h_als.matches == 1
        );
        let (h_aqs, o_aqs) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-A1".to_string(),
                "-q".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(
            !h_aqs.matched && o_aqs.is_empty() && h_aqs.matched_lines == 1 && h_aqs.matches == 1
        );
        let (h_bc_ok, o_bc_ok) = t_search(
            &p_before,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_bc_ok.matched && o_bc_ok == "1\n");
        let (h_bc_skip, o_bc_skip) = t_search(
            &p_before,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "-c".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_bc_skip.matched && o_bc_skip.is_empty());
        // Count modes and inverted `-l` also suppress output while retaining `--stats` counts.
        let (h_acs, o_acs) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-A1".to_string(),
                "-c".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(
            !h_acs.matched
                && o_acs.is_empty()
                && h_acs.matched_lines == 1
                && h_acs.matches == 1
                && h_acs.searched == 100004
        );
        let (h_m1ls, o_m1ls) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "-l".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(
            !h_m1ls.matched
                && o_m1ls.is_empty()
                && h_m1ls.matched_lines == 1
                && h_m1ls.searched == 100004
        );
        let (h_m1qs, o_m1qs) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "-q".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(
            !h_m1qs.matched
                && o_m1qs.is_empty()
                && h_m1qs.matched_lines == 1
                && h_m1qs.searched == 100004
        );
        let (h_lvs, o_lvs) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-l".to_string(),
                "-v".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_lvs.matched && o_lvs.is_empty() && h_lvs.matched_lines == 20000);
        // Walked binary quit under `--files-without-match` inverts to matched (exit 0, empty stdout)
        // while keeping `--stats` counts and matching ripgrep's `bytes_searched` cursor.
        let (h_fwm_both, o_fwm_both) = t_search(
            &p_both,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "--files-without-match".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_fwm_both.matched && o_fwm_both.is_empty() && h_fwm_both.searched == 70003);
        let (h_fwm_a1, o_fwm_a1) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-A1".to_string(),
                "--files-without-match".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(
            h_fwm_a1.matched
                && o_fwm_a1.is_empty()
                && h_fwm_a1.matched_lines == 1
                && h_fwm_a1.searched == 100004
        );
        let (h_fwm_b1, o_fwm_b1) = t_search(
            &p_before,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-B1".to_string(),
                "--files-without-match".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_fwm_b1.matched && o_fwm_b1.is_empty() && h_fwm_b1.searched == 0);
        // `--files-without-match` under `--mmap` does not stop after the first clean match: a later
        // NUL-bearing matching line still triggers a binary quit (unless `-m1` caps the search).
        let p_two = path::join(&root, "two.bin");
        let mut b_two = Vec::with_capacity(80000);
        for _i in 0..35000 {
            push_s(&mut b_two, "a\n");
        }
        push_s(&mut b_two, "HIT\nHIT");
        b_two.push(0);
        push_s(&mut b_two, "x\n");
        sys::Fs::write(&p_two, &b_two).unwrap();
        let (h_two, o_two) = t_search(
            &p_two,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "--files-without-match".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_two.matched && o_two.is_empty());
        let (h_two_q, o_two_q) = t_search(
            &p_two,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-q".to_string(),
                "--files-without-match".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_two_q.matched && o_two_q.is_empty());
        let (h_two_m1, o_two_m1) = t_search(
            &p_two,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "--files-without-match".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_two_m1.matched && o_two_m1.is_empty());
        // Quiet precedence over `-c` and with `--json` (which enables stats on the quiet summary).
        let (h_qc, o_qc) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-q".to_string(),
                "-c".to_string(),
                "-A1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_qc.matched && o_qc.is_empty());
        let (h_qj, o_qj) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-q".to_string(),
                "--json".to_string(),
                "-A1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_qj.matched && o_qj.is_empty() && h_qj.matched_lines == 1);
        // `-v` and `--passthru` advance the cursor before delivering context, so `searched` is `p.at`.
        let p_inv = path::join(&root, "inv.bin");
        let mut b_inv = Vec::with_capacity(80000);
        for _i in 0..17500 {
            push_s(&mut b_inv, "HIT\n");
        }
        push_s(&mut b_inv, "HIT");
        b_inv.push(0);
        push_s(&mut b_inv, "x\nother\n");
        sys::Fs::write(&p_inv, &b_inv).unwrap();
        let (h_inv, o_inv) = t_search(
            &p_inv,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-v".to_string(),
                "-B1".to_string(),
                "-c".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_inv.matched && o_inv.is_empty() && h_inv.searched == 70003);
        let (h_pt, o_pt) = t_search(
            &p_before,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "--passthru".to_string(),
                "-c".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_pt.matched && o_pt.is_empty() && h_pt.searched == 100003);
        // Exact 64 KiB boundary (match ends at byte 65536, `-A1` NUL in the next read block) via directory walk.
        let bdir = path::join(&root, "bnd_dir");
        os::mkdir_all(&bdir).unwrap();
        let mut b_bnd = Vec::with_capacity(66000);
        for _i in 0..32766 {
            push_s(&mut b_bnd, "a\n");
        }
        push_s(&mut b_bnd, "HIT\nbad");
        b_bnd.push(0);
        push_s(&mut b_bnd, "x\n");
        sys::Fs::write(&path::join(&bdir, "bnd.bin"), &b_bnd).unwrap();
        let (bm_l, be_l, bt_l, bs_l) = run_par_dir(
            &bdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "-l".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(!bm_l && !be_l && bt_l.lines == 1 && bs_l.is_empty());
        let (bm_q, be_q, bt_q, bs_q) = run_par_dir(
            &bdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "-q".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(!bm_q && !be_q && bt_q.lines == 1 && bs_q.is_empty());
        let (bm_f, be_f, _bt_f, bs_f) = run_par_dir(
            &bdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "--files-without-match".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(bm_f && !be_f && bs_f.is_empty());
        let (bm_pl, be_pl, bt_pl, bs_pl) = run_par_dir(
            &bdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "--passthru".to_string(),
                "-m1".to_string(),
                "-l".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(!bm_pl && !be_pl && bt_pl.lines == 1 && bs_pl.is_empty());
        let (bm_pc, be_pc, _bt_pc, bs_pc) = run_par_dir(
            &bdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "--passthru".to_string(),
                "-m1".to_string(),
                "-c".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(!bm_pc && !be_pc && bs_pc.is_empty());
        let (bm_pf, be_pf, _bt_pf, bs_pf) = run_par_dir(
            &bdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "--passthru".to_string(),
                "-m1".to_string(),
                "--files-without-match".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(bm_pf && !be_pf && bs_pf.is_empty());
        // Mapped-to-mapped `CHUNK` boundary (undelivered NUL at 64 KiB enters `search_mapped_rest`,
        // then `HIT\n` ends exactly at `READ_BLOCK + CHUNK` with `bad\0x\n` in the next chunk).
        let mdir = path::join(&root, "mchunk_dir");
        os::mkdir_all(&mdir).unwrap();
        let mut b_mc = Vec::with_capacity(READ_BLOCK + CHUNK + 16);
        for _i in 0..32768 {
            push_s(&mut b_mc, "a\n");
        }
        push_s(&mut b_mc, "x");
        b_mc.push(0);
        push_s(&mut b_mc, "y\n");
        while b_mc.len() + 4 < READ_BLOCK + CHUNK {
            push_s(&mut b_mc, "a\n");
        }
        push_s(&mut b_mc, "HIT\nbad");
        b_mc.push(0);
        push_s(&mut b_mc, "x\n");
        sys::Fs::write(&path::join(&mdir, "mchunk.bin"), &b_mc).unwrap();
        let (mm_l, me_l, mt_l, ms_l) = run_par_dir(
            &mdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "-l".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(!mm_l && !me_l && mt_l.lines == 1 && ms_l.is_empty());
        let (mm_f, me_f, _mt_f, ms_f) = run_par_dir(
            &mdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "--files-without-match".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(mm_f && !me_f && ms_f.is_empty());
        // Incidental matching context line ending at byte 65536 must not extend an exhausted `-m1 -A2`
        // window onto `bad\0x\n` (2 lines after the second `HIT`, 3 lines after the first).
        let hdir = path::join(&root, "hh_dir");
        os::mkdir_all(&hdir).unwrap();
        let mut b_hh = Vec::with_capacity(66000);
        for _i in 0..32764 {
            push_s(&mut b_hh, "a\n");
        }
        push_s(&mut b_hh, "HIT\nHIT\na\nbad");
        b_hh.push(0);
        push_s(&mut b_hh, "x\n");
        let p_hh = path::join(&hdir, "hh.bin");
        sys::Fs::write(&p_hh, &b_hh).unwrap();
        let (hm_c, he_c, _ht_c, hs_c) = run_par_dir(
            &hdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-m1".to_string(),
                "-A2".to_string(),
                "-c".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(hm_c && !he_c && hs_c == "2\n");
        let (hm_l, he_l, ht_l, hs_l) = run_par_dir(
            &hdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "-A2".to_string(),
                "-l".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(hm_l && !he_l && ht_l.lines == 2 && hs_l == format!("{p_hh}\n"));
        let (hm_f, he_f, _ht_f, hs_f) = run_par_dir(
            &hdir,
            &t_opts(&[
                "--no-ignore".to_string(),
                "--mmap".to_string(),
                "-m1".to_string(),
                "-A2".to_string(),
                "--files-without-match".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(!hm_f && !he_f && hs_f.is_empty());
        // PCRE2 (`-P`) uses the slow line matcher, so `searched` caps at `p.at` on context NULs.
        let (h_pcre, o_pcre) = t_search(
            &p_before,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-P".to_string(),
                "-B1".to_string(),
                "-c".to_string(),
                "--stats".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_pcre.matched && o_pcre.is_empty() && h_pcre.searched == 100003);
        // Without `--binary`, a NUL on a delivered match line abandons the walked file;
        // `--mmap --binary -c` still scans the full file past it.
        let (h_both_skip, o_both_skip) = t_search(
            &p_both,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(!h_both_skip.matched && o_both_skip.is_empty());
        let (h_both_bin, o_both_bin) = t_search(
            &p_both,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "--binary".to_string(),
                "-I".to_string(),
                "-c".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Walked,
        )
        .unwrap();
        assert!(h_both_bin.matched && o_both_bin == "2\n");
        // 2. Buffered explicit stream (named `--no-mmap -A1` and `size == 0` stdin-style serial stream)
        // prints only the notice when the match shares the 64 KiB read block with the NUL.
        let want_notice =
            format!("binary file matches (found \"\\0\" byte around offset {nul_after})\n");
        let (h_a1, o_a1) = t_search(
            &p_after,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-I".to_string(),
                "-A1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_a1.matched && o_a1 == want_notice);
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let fd_in = open_read_bytes(p_after.as_bytes()).unwrap();

        let o_in = argv_opts(&["-j1".to_string(), "-I".to_string(), "HIT".to_string()]).unwrap();
        let sh_in = file_shape(&o_in);
        let pt_in = make_paint(b"<stdin>", &o_in, false, sh_in);
        let mut c_in = Ctx::new(0, 0);
        let h_in = huge_search_serial(
            b"<stdin>",
            &o_in,
            &Engine::new(&o_in).unwrap(),
            &mut scratch,
            &mut sink,
            &mut c_in,
            &pt_in,
            sh_in,
            &fd_in,
            0,
            PathOrigin::Explicit,
            READ_BLOCK,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_in.matched && to_str(&sink).unwrap() == want_notice);
        // 3. Explicit binary file with `-B1`/`-C1`: only line 1 reports a notice. Buffered reads
        // convert NUL to `\n` (so `\0HIT\n` matches `^$` and misses `HIT`); mapped regular files
        // search the raw first line up to `\n` (so `a\0HIT\n` and `\0HIT\n` match `HIT`).
        let p_l2 = t_binary(&root, "l2.bin", "a1\nHIT\nbad", 1, "x\n").unwrap();
        let p_l1 = t_binary(&root, "l1.bin", "HIT\nbad", 1, "x\n").unwrap();
        let p_l1n = t_binary(&root, "l1n.bin", "HIT", 1, "x\n").unwrap();
        let p_nl1 = t_binary(&root, "nl1.bin", "", 1, "HIT\n").unwrap();
        let p_anl = t_binary(&root, "anl.bin", "a", 1, "HIT\n").unwrap();
        let (h_l2b, o_l2b) = t_search(
            &p_l2,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_l2b.matched && o_l2b.is_empty());
        let (h_l2c, o_l2c) = t_search(
            &p_l2,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-I".to_string(),
                "-C1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_l2c.matched && o_l2c.is_empty());
        let (h_l1, o_l1) = t_search(
            &p_l1,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(
            h_l1.matched && o_l1 == "binary file matches (found \"\\0\" byte around offset 7)\n"
        );
        let (h_l1n, o_l1n) = t_search(
            &p_l1n,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(
            h_l1n.matched && o_l1n == "binary file matches (found \"\\0\" byte around offset 3)\n"
        );
        let (h_nl1_nm, o_nl1_nm) = t_search(
            &p_nl1,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_nl1_nm.matched && o_nl1_nm.is_empty());
        let (h_nl1_emp, o_nl1_emp) = t_search(
            &p_nl1,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "^$".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(
            h_nl1_emp.matched
                && o_nl1_emp == "binary file matches (found \"\\0\" byte around offset 0)\n"
        );
        let (h_anl_nm, o_anl_nm) = t_search(
            &p_anl,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_anl_nm.matched && o_anl_nm.is_empty());
        let (h_anl_mm, o_anl_mm) = t_search(
            &p_anl,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(
            h_anl_mm.matched
                && o_anl_mm == "binary file matches (found \"\\0\" byte around offset 1)\n"
        );
        let (h_nl1_mm, o_nl1_mm) = t_search(
            &p_nl1,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(
            h_nl1_mm.matched
                && o_nl1_mm == "binary file matches (found \"\\0\" byte around offset 0)\n"
        );
        let (h_nl1_mme, o_nl1_mme) = t_search(
            &p_nl1,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "^$".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_nl1_mme.matched && o_nl1_mme.is_empty());
        // BOM-bearing and explicit `-E` files stay on the buffered path even under `--mmap`.
        let p_bom = path::join(&root, "bom.bin");
        let mut b_bom: Vec<u8> = Vec::new();
        b_bom.push(0xef);
        b_bom.push(0xbb);
        b_bom.push(0xbf);
        push_s(&mut b_bom, "a");
        b_bom.push(0);
        push_s(&mut b_bom, "HIT\n");
        sys::Fs::write(&p_bom, &b_bom).unwrap();
        let (h_bom, o_bom) = t_search(
            &p_bom,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_bom.matched && o_bom.is_empty());
        let (h_bom_none, o_bom_none) = t_search(
            &p_bom,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-E".to_string(),
                "none".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(
            h_bom_none.matched
                && o_bom_none == "binary file matches (found \"\\0\" byte around offset 4)\n"
        );
        let (h_enc, o_enc) = t_search(
            &p_anl,
            &[
                "-j1".to_string(),
                "--mmap".to_string(),
                "-E".to_string(),
                "utf-8".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_enc.matched && o_enc.is_empty());
        // Summary modes (`-l`, `-q`, `-c`) emit no context and still report the match, including
        // when entering `search_binary_fd` directly (bypassing `is_early_stream`).
        let (h_sl, o_sl) = t_search(
            &p_l2,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-B1".to_string(),
                "-l".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_sl.matched && o_sl == format!("{p_l2}\n"));
        let (h_sq, o_sq) = t_search(
            &p_l2,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-B1".to_string(),
                "-q".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_sq.matched && o_sq.is_empty());
        let (h_sc, o_sc) = t_search(
            &p_l2,
            &[
                "-j1".to_string(),
                "--no-mmap".to_string(),
                "-I".to_string(),
                "-B1".to_string(),
                "-c".to_string(),
                "HIT".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_sc.matched && o_sc == "1\n");
        sink.clear();
        scratch.clear();
        let fd_nl1 = open_read_bytes(p_nl1.as_bytes()).unwrap();

        let _got = read_append(&fd_nl1, &mut scratch, READ_BLOCK, READ_BLOCK).unwrap();
        let o_sbf = argv_opts(&[
            "-j1".to_string(),
            "--no-mmap".to_string(),
            "-B1".to_string(),
            "-l".to_string(),
            "HIT".to_string(),
        ])
        .unwrap();
        let mut c_sbf = Ctx::new(1, 0);
        let h_sbf = search_binary_fd(
            p_nl1.as_bytes(),
            &o_sbf,
            &Engine::new(&o_sbf).unwrap(),
            false,
            file_shape(&o_sbf),
            0,
            &fd_nl1,
            &mut scratch,
            &mut sink,
            &mut c_sbf,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_sbf.matched && to_str(&sink).unwrap() == format!("{p_nl1}\n"));
    };
}
