//! Fast-path regressions: cached literal probes, active-block exact literal scanning
//! with -w, and whole-buffer regex direct sink emission.
use super::*;

pub fn l1_naive_span_count(data: &[u8], needle: &[u8], word: bool) -> usize {
    if needle.is_empty() || data.len() < needle.len() {
        return 0;
    }
    let last = data.len() - needle.len();
    let mut at: usize = 0;
    let mut count: usize = 0;
    while at <= last {
        if lit_holds(data, at, needle) && (!word || word_ok(data, at, at + needle.len())) {
            count += 1;
            at += needle.len();
        } else {
            at += 1;
        }
    }
    count
}

pub fn l1_scan_span_count(data: &[u8], e: &Engine, opts: &Options) -> Result<usize, os::Errno> {
    let found = scan_block(data, opts, e, None, true)?;
    Ok(submatch_total(&found))
}

#[test]
fn l1_exact_literal_active_cursor_matches_naive_across_256b_and_128b_blocks_with_w() {
    let mut buf = Vec::with_capacity(4096);
    let parts: &[String] = &[
        "fn ".to_string(),
        "fn".to_string(),
        "xfn".to_string(),
        "fn_x".to_string(),
        "_fn".to_string(),
        " fnx ".to_string(),
        "fn ".to_string(),
        "\n".to_string(),
    ];
    let mut i: usize = 0;
    while i < 520 {
        buf.extend_from_slice(parts[i % parts.len()].as_bytes());
        i += 1;
    }
    let data = &buf[..];
    let needle = b"fn";
    let want = l1_naive_span_count(data, needle, true);
    assert!(want > 100);
    let mut s = CollectSink::new();
    drive_exact_pair_plan(
        data,
        needle,
        make_lit_probe(needle, false),
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
        &mut s,
    );
    assert_eq!(
        submatch_total(&Scan {
            lines: s.lines,
            binary: false
        }),
        want
    );
}

#[test]
fn l1_cached_engine_literal_probe_matches_fallback_probe_for_w_and_small_files() {
    let opts = t_opts(&["-F".to_string(), "-w".to_string(), "fn".to_string()]).unwrap();
    let data = "fn fnx _fn fn\nfn_x fn\n".as_bytes();
    let cached = make_literal_engine("fn".as_bytes().to_vec(), false, false);
    let fallback = Engine::Literal {
        needle: "fn".as_bytes().to_vec(),
        fold: false,
        fold_needle: None,
        probe: None,
        has_nl: false,
    };
    let want = l1_naive_span_count(data, b"fn", true);
    assert_eq!(want, 3);
    assert_eq!(l1_scan_span_count(data, &cached, &opts).unwrap(), want);
    assert_eq!(l1_scan_span_count(data, &fallback, &opts).unwrap(), want);
    assert_eq!(count_block(data, &opts, &cached, None).unwrap(), 2);
    assert_eq!(count_block(data, &opts, &fallback, None).unwrap(), 2);
}

#[test]
fn l1_regex_whole_buffer_direct_emit_matches_collectsink_line_scan() {
    let opts = t_opts(&["ab+c".to_string()]).unwrap();
    let e = Engine::new(&opts).unwrap();
    let data = "abbbc\nno\nabc\nabbbbbbc\nab\n".as_bytes();
    let count = count_block(data, &opts, &e, None).unwrap();
    let found = scan_block(data, &opts, &e, None, false).unwrap();
    assert!(count == 3 && found.lines.len() == 3);
    assert!(found.lines[0].number == 1 && found.lines[1].number == 3 && found.lines[2].number == 4);
}

pub fn l1_push_u16le(b: &mut Vec<u8>, s: &str) {
    for i in 0..s.len() {
        b.push(s.as_bytes()[i]);
        b.push(0);
    }
}

#[test]
fn l1_scan_human_block_reuse_restores_path_and_preserves_buffers_on_pcre_error() {
    let opts = argv_opts(&["-H".to_string(), "-F".to_string(), "hit".to_string()]).unwrap();
    let e = Engine::new(&opts).unwrap();
    let mut path_buf = Vec::with_capacity(32);
    path_buf.extend_from_slice("dir/file.txt".as_bytes());
    let orig_len = path_buf.len();
    let mut out = Vec::with_capacity(64);
    out.extend_from_slice("before\n".as_bytes());
    let hh = scan_human_block_reuse(b"hit\nmiss\n", &mut path_buf, 1, &opts, &e, None, &mut out)
        .unwrap();
    assert_eq!(hh.matched_lines, 1);
    assert_eq!(path_buf.len(), orig_len);
    assert_eq!(from_utf8_lossy(&path_buf[..]), "dir/file.txt");
    assert_eq!(from_utf8_lossy(&out[..]), "before\ndir/file.txt:1:hit\n");
    let mut evil_b = [b'a'; 43];
    evil_b[40] = b'!';
    evil_b[41] = b'b';
    evil_b[42] = b'\n';
    let o_ev = argv_opts(&[
        "-H".to_string(),
        "-P".to_string(),
        "((a+)+)b\\1".to_string(),
    ])
    .unwrap();
    let e_ev = Engine::new(&o_ev).unwrap();
    let mut path_ev = Vec::with_capacity(32);
    path_ev.extend_from_slice("dir/evil.txt".as_bytes());
    let ev_len = path_ev.len();
    let mut out_ev = Vec::with_capacity(32);
    out_ev.extend_from_slice("kept\n".as_bytes());
    let mut code: i32 = 0;
    match (|| -> Result<(), os::Errno> {
        let _ = scan_human_block_reuse(
            &evil_b[..],
            &mut path_ev,
            1,
            &o_ev,
            &e_ev,
            None,
            &mut out_ev,
        )?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(os::Errno { code: c }) => {
            code = c;
        }
    }
    assert_eq!(code, ERR_PCRE_MATCH_LIMIT);
    assert_eq!(path_ev.len(), ev_len);
    assert_eq!(from_utf8_lossy(&path_ev[..]), "dir/evil.txt");
    assert_eq!(from_utf8_lossy(&out_ev[..]), "kept\n");
}

#[test]
fn l1_walked_utf_16le_bom_huge_file_keeps_match_before_late_nul() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_u16_late_nul").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let path = path::join(&root, "u16.txt");
        let mut b = Vec::with_capacity(620000);
        b.push(0xFF);
        b.push(0xFE);
        let line = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n".to_string();
        let mut chars: usize = 0;
        while chars < 32800 {
            l1_push_u16le(&mut b, &line);
            chars += line.len();
        }
        l1_push_u16le(&mut b, "needle\n");
        chars += 7;
        while chars < 40000 {
            l1_push_u16le(&mut b, &line);
            chars += line.len();
        }
        b.push(0);
        b.push(0);
        chars += 1;
        while chars < 270000 {
            l1_push_u16le(&mut b, &line);
            chars += line.len();
        }
        assert!(b.len() > 524288);
        sys::Fs::write(&path, &b).unwrap();
        let opts = argv_opts(&["needle".to_string()]).unwrap();
        let (m, had_err, _, out) = run_par_dir(&root, &opts, false, 2).unwrap();
        assert!(m && !had_err);
        assert!(out.contains("needle"));
    };
}

#[test]
fn l1_passthru_v_unterminated_eof_line_advances_by_terminators_only() {
    let opts = argv_opts(&[
        "--passthru".to_string(),
        "-v".to_string(),
        "-n".to_string(),
        "-I".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    let e = Engine::new(&opts).unwrap();
    let mut st = StreamState {
        base: 0,
        line_no: 1,
        remaining: None,
        matched_lines: 0,
        matches: 0,
        started: false,
        stopped: None,
        stop_line: 0,
        done: false,
        binary_offset: None,
        bytes_printed: 0,
        start_ns: 0,
        last_match_end: 0,
        keep_summary_after: false,
    };
    let mut sink = Vec::with_capacity(128);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let shape = file_shape(&opts);
    let paint = make_paint(b"a.txt", &opts, false, shape);
    let data = text("foo\nbar");
    stream_part(
        b"a.txt",
        &opts,
        &e,
        &mut st,
        &mut sink,
        &mut ctx,
        &paint,
        shape,
        &data[..],
    )
    .unwrap();
    assert_eq!(st.line_no, 2);
    assert_eq!(to_str(&sink).unwrap(), "1-foo\n2:bar\n");
}

#[test]
fn l1_lean_read_in_dir_continues_past_full_buffer_bom_and_boundary_nul_without_reopening() {
    {
        let root = os::temp_dir("/tmp", "b2_hgrep_lean_read").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let dir = os::DirFd::open_dir(&root).unwrap();

        let trust = lean_trusts_short_eof(&dir, false);
        // Exact boundary sizes around 64 KiB and 256 KiB.
        let sizes: &[usize] = &[
            0, 1, 4095, 4096, 65535, 65536, 65537, 131072, 262143, 262144, 262145,
        ];
        let mut scratch = Vec::with_capacity(READ_BLOCK);
        let policy = ReadPolicy {
            binary: BinaryScan::Check,
            encoding: Encoding::Auto,
            known_size: None,
            expect_reg: true,
        };
        for si in 0..sizes.len() {
            let sz = sizes[si];
            let nm = format!("f_{sz}.txt");
            let mut raw = Vec::with_capacity(sz);
            for k in 0..sz {
                raw.push(if k + 1 == sz { b'Z' } else { b'a' });
            }
            sys::Fs::write(&path::join(&root, &nm), &raw).unwrap();
            let nb = make_cstr_bytes(nm.as_bytes());
            let loaded = lean_read_in_dir(&dir, &nb, 0, nm.len(), &mut scratch, policy, trust);
            match loaded {
                Load::Whole => {
                    assert!(sz < WALKED_WHOLE_MAX);
                    assert_eq!(scratch.len(), sz);
                    if sz > 0 {
                        assert_eq!(scratch[sz - 1], b'Z');
                    }
                }
                Load::Huge { fd, size } => {
                    os::close_quiet(fd);
                    assert!(sz >= WALKED_WHOLE_MAX);
                    assert_eq!(size, sz);
                    assert!(scratch.len() <= sz && scratch.len() >= READ_BLOCK);
                }
                Load::HugeBom { fd, .. } => {
                    os::close_quiet(fd);
                    unreachable!();
                }
                Load::Binary { .. } => {
                    unreachable!();
                }
                Load::Failed { .. } => {
                    unreachable!();
                }
            }
        }
        // UTF-8 BOM on small file and > 64 KiB file strips the 3-byte BOM once.
        let bom_nm = "bom_big.txt".to_string();
        let mut bom = Vec::with_capacity(70003);
        bom.push(0xEF);
        bom.push(0xBB);
        bom.push(0xBF);
        for _k in 0..70000 {
            bom.push(b'b');
        }
        sys::Fs::write(&path::join(&root, &bom_nm), &bom).unwrap();
        let mut cold = Vec::with_capacity(READ_BLOCK);
        let bom_nb = make_cstr_bytes(bom_nm.as_bytes());
        let bl = lean_read_in_dir(&dir, &bom_nb, 0, bom_nm.len(), &mut cold, policy, trust);
        match bl {
            Load::Whole => {
                assert_eq!(cold.len(), 70000);
            }
            Load::Huge { fd, .. } => {
                os::close_quiet(fd);
                unreachable!();
            }
            Load::HugeBom { fd, .. } => {
                os::close_quiet(fd);
                unreachable!();
            }
            Load::Binary { .. } => {
                unreachable!();
            }
            Load::Failed { .. } => {
                unreachable!();
            }
        }
        // NUL byte past READ_BLOCK on a 300 KiB file reports stream=true.
        let bin_nm = "bin_late.dat".to_string();
        let mut bin = Vec::with_capacity(300000);
        for k in 0..300000 {
            bin.push(if k == 100000 { 0 } else { b'c' });
        }
        sys::Fs::write(&path::join(&root, &bin_nm), &bin).unwrap();
        let bin_nb = make_cstr_bytes(bin_nm.as_bytes());
        let bres = lean_read_in_dir(&dir, &bin_nb, 0, bin_nm.len(), &mut scratch, policy, trust);
        match bres {
            Load::Binary { at, stream, .. } => {
                assert!(at == 100000 && stream);
            }
            Load::Huge { fd, .. } => {
                os::close_quiet(fd);
                unreachable!();
            }
            Load::HugeBom { fd, .. } => {
                os::close_quiet(fd);
                unreachable!();
            }
            Load::Whole => {
                unreachable!();
            }
            Load::Failed { .. } => {
                unreachable!();
            }
        }
    };
}

pub fn l1_alt_dispatch(data: &[u8], from: usize, plan: &AltPlan, word: bool) -> Option<Submatch> {
    let mut mode: u8 = 0;
    let mut fp: usize = 0;
    alt_next_dispatch(data, from, plan, word, &mut mode, &mut fp)
}

#[test]
fn l1_altplan_common_pair_matches_leftmost_first_word_limit_suffix_shared_and_fallbacks() {
    let n1: Vec<Vec<u8>> = vec![text("kmalloc"), text("kzalloc"), text("kcalloc")];
    let p1 = AltPlan::build(&n1, false);
    match p1.common_pair {
        Some(cp) => {
            assert!(cp.c1_rare);
        }
        None => {
            unreachable!();
        }
    }
    // 1. Dense lone-'k' > 256B input (forces next_byte_hit256 -> next_pair_hit128 fallback at byte 0),
    //    plus matches with/without word boundaries and a match ending right at EOF.
    let mut hay = Vec::with_capacity(1024);
    for _i in 0..40 {
        hay.extend_from_slice("k0 k1 k2 k3 ".as_bytes());
    }
    // Prefix length is 480 bytes; matches start at 482, 490, 498, 508, and EOF-7.
    hay.extend_from_slice("\nxkmalloc kmalloc kzalloc_2 kcalloc\n".as_bytes());
    for _i in 0..40 {
        hay.extend_from_slice("XXXX YYYY ZZZZ ".as_bytes());
    }
    hay.extend_from_slice("kcalloc".as_bytes());
    let data = &hay[..];
    let mut s_all = CollectSink::new();
    drive_alternation_plan(
        data,
        &p1,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
        &mut s_all,
    );
    assert_eq!(
        submatch_total(&Scan {
            lines: s_all.lines,
            binary: false
        }),
        5
    );
    let mut s_word = CollectSink::new();
    drive_alternation_plan(
        data,
        &p1,
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
        &mut s_word,
    );
    assert_eq!(
        submatch_total(&Scan {
            lines: s_word.lines,
            binary: false
        }),
        3
    );
    let mut s_lim = CollectSink::new();
    drive_alternation_plan(
        data,
        &p1,
        MatchFlags {
            fold: false,
            word: false,
            spans: false,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        Some(1),
        &mut s_lim,
    );
    assert_eq!(s_lim.lines.len(), 1);
    // Same dense fallback input through alt_next_dispatch (exercises alt_next_common_pair + from > 0 + word + EOF).
    match l1_alt_dispatch(data, 0, &p1, false) {
        Some(m) => {
            assert!(m.start == 482 && m.end == 489);
        }
        _ => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(data, 0, &p1, true) {
        Some(m) => {
            assert!(m.start == 490 && m.end == 497);
        }
        _ => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(data, 483, &p1, false) {
        Some(m) => {
            assert!(m.start == 490 && m.end == 497);
        }
        _ => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(data, data.len() - 7, &p1, true) {
        Some(m) => {
            assert!(m.start == data.len() - 7 && m.end == data.len());
        }
        _ => {
            unreachable!();
        }
    }
    assert!(l1_alt_dispatch(data, data.len() - 6, &p1, false).is_none());
    // 2. Sparse starts >= 256 input with zero lone 'k' before each match: hits inside next_byte_hit256
    //    without triggering the fallback, for both drive_alternation_plan and alt_next_dispatch.
    let mut sp_buf = Vec::with_capacity(800);
    for _i in 0..40 {
        sp_buf.extend_from_slice("abcd efgh ".as_bytes());
    }
    sp_buf.extend_from_slice("kmalloc".as_bytes());
    for _i in 0..30 {
        sp_buf.extend_from_slice("abcd efgh ".as_bytes());
    }
    sp_buf.extend_from_slice("kzalloc".as_bytes());
    let sp_data = &sp_buf[..];
    let mut s_sp = CollectSink::new();
    drive_alternation_plan(
        sp_data,
        &p1,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
        &mut s_sp,
    );
    assert_eq!(
        submatch_total(&Scan {
            lines: s_sp.lines,
            binary: false
        }),
        2
    );
    match l1_alt_dispatch(sp_data, 0, &p1, false) {
        Some(m) => {
            assert!(m.start == 400 && m.end == 407);
        }
        _ => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(sp_data, 17, &p1, false) {
        Some(m) => {
            assert!(m.start == 400 && m.end == 407);
        }
        _ => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(sp_data, 401, &p1, false) {
        Some(m) => {
            assert!(m.start == 707 && m.end == 714);
        }
        _ => {
            unreachable!();
        }
    }
    assert!(l1_alt_dispatch(sp_data, 708, &p1, false).is_none());
    assert!(l1_alt_dispatch(&sp_data[..400], 0, &p1, false).is_none());
    let mut s_sp_miss = CollectSink::new();
    drive_alternation_plan(
        &sp_data[..400],
        &p1,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
        &mut s_sp_miss,
    );
    assert_eq!(s_sp_miss.lines.len(), 0);
    // 3. Leftmost-first alternation tie-breaking via alt_next_dispatch (common_pair active).
    let p_short = AltPlan::build(&[text("kfoo"), text("kfoobar")], false);
    let p_long = AltPlan::build(&[text("kfoobar"), text("kfoo")], false);
    assert!(p_short.common_pair.is_some());
    assert!(p_long.common_pair.is_some());
    match l1_alt_dispatch(b"xx kfoobar yy", 0, &p_short, false) {
        Some(m) => {
            assert!(m.start == 3 && m.end == 7);
        }
        _ => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(b"xx kfoobar yy", 0, &p_long, false) {
        Some(m) => {
            assert!(m.start == 3 && m.end == 10);
        }
        _ => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(b"kfoobar xx kfoobar yy", 1, &p_short, false) {
        Some(m) => {
            assert!(m.start == 11 && m.end == 15);
        }
        _ => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(b"kfoobar xx kfoobar yy", 1, &p_long, false) {
        Some(m) => {
            assert!(m.start == 11 && m.end == 18);
        }
        _ => {
            unreachable!();
        }
    }
    // 4. Suffix-shared (k1 > k2) via alt_next_dispatch and drive_alternation_plan (short, from > 0, and sparse >= 256B).
    let p_suf = AltPlan::build(&[text("malloc_k"), text("calloc_k")], false);
    match p_suf.common_pair {
        Some(cp) => {
            assert!(cp.k1 > cp.k2 && cp.c1_rare);
        }
        None => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(b"zz calloc_k", 0, &p_suf, false) {
        Some(m) => {
            assert!(m.start == 3 && m.end == 11);
        }
        _ => {
            unreachable!();
        }
    }
    match l1_alt_dispatch(b"malloc_k zz calloc_k", 1, &p_suf, false) {
        Some(m) => {
            assert!(m.start == 12 && m.end == 20);
        }
        _ => {
            unreachable!();
        }
    }
    let mut suf_buf = Vec::with_capacity(420);
    for _i in 0..40 {
        suf_buf.extend_from_slice("abcd efgh ".as_bytes());
    }
    suf_buf.extend_from_slice("calloc_k".as_bytes());
    let suf_data = &suf_buf[..];
    match l1_alt_dispatch(suf_data, 13, &p_suf, false) {
        Some(m) => {
            assert!(m.start == 400 && m.end == 408);
        }
        _ => {
            unreachable!();
        }
    }
    let mut s_suf = CollectSink::new();
    drive_alternation_plan(
        suf_data,
        &p_suf,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
        &mut s_suf,
    );
    assert_eq!(
        submatch_total(&Scan {
            lines: s_suf.lines,
            binary: false
        }),
        1
    );
    // 5. Empty arm and case-fold disable common_pair.
    let p_empty = AltPlan::build(&[text("kmalloc"), text(""), text("kzalloc")], false);
    assert!(p_empty.common_pair.is_none());
    let p_fold = AltPlan::build(&[text("kmalloc"), text("kzalloc")], true);
    assert!(p_fold.common_pair.is_none());
}

#[test]
fn l1_common_pair_next_scans_dense_false_positives_to_eof_without_bailing_when_small_pair_and_teddy_are_absent()
 {
    let needles: Vec<Vec<u8>> = vec![text("kmalloc"), text("kzalloc")];
    let mut plan = AltPlan::build(&needles, false);
    plan.small_pair = None;
    plan.teddy = None;
    let cp = match plan.common_pair {
        Some(c) => c,
        None => {
            unreachable!();
        }
    };
    let min_len = plan.min_len;
    let blocks: usize = 60;
    let mut raw = vec![113; blocks * min_len];
    let mut bi: usize = 0;
    while bi < blocks {
        raw[bi * min_len + cp.k1] = cp.c1;
        raw[bi * min_len + cp.k2] = cp.c2;
        bi += 1;
    }
    let pad_to = raw.len() + 32;
    while raw.len() < pad_to {
        raw.push(b'x');
    }
    let data = &raw[..];
    let starts = data.len() - min_len + 1;
    assert!((blocks - 1) * min_len < starts - 1);
    let slot = &plan.slot[..];
    let a = &data[cp.k1..cp.k1 + starts];
    let b = &data[cp.k2..cp.k2 + starts];
    let mut at: usize = 0;
    let mut rare = cp.c1_rare && starts >= 256;
    let mut fp: usize = 0;
    let mut bailed = true;
    let res: Option<Submatch> = common_pair_next(
        data,
        0,
        a,
        b,
        starts,
        cp,
        &plan,
        slot,
        false,
        &mut at,
        &mut rare,
        &mut fp,
        &mut bailed,
    );
    assert!(res.is_none());
    assert!(!bailed);
    assert_eq!(at, starts);
    assert!(fp >= 32);
    // Padded EOF reaches the pair-loop hit >= starts exit through alt_next_common_pair; with
    // small_pair and teddy absent it does not bail, so mode stays unchanged.
    let mut cm: u8 = 0;
    let mut cfp: usize = 0;
    let cres: Option<Submatch> = alt_next_common_pair(data, 0, cp, &plan, false, &mut cm, &mut cfp);
    assert!(cres.is_none() && cm != 3);
    // Rare-loop EOF exit: 300 non-matching bytes with no c1 byte at all.
    let xbuf = vec![b'x'; 300];
    let xdata = &xbuf[..];
    let xstarts = xdata.len() - min_len + 1;
    let xslot = &plan.slot[..];
    let xa = &xdata[cp.k1..cp.k1 + xstarts];
    let xb = &xdata[cp.k2..cp.k2 + xstarts];
    let mut xat: usize = 0;
    let mut xrare = true;
    let mut xfp: usize = 0;
    let mut xbailed = false;
    let xres: Option<Submatch> = common_pair_next(
        xdata,
        0,
        xa,
        xb,
        xstarts,
        cp,
        &plan,
        xslot,
        false,
        &mut xat,
        &mut xrare,
        &mut xfp,
        &mut xbailed,
    );
    assert!(xres.is_none() && xat == xstarts && !xbailed);
    // A three-needle alternation keeps small_pair present, so dense false positives bail early
    // and alt_next_common_pair switches to mode 3.
    let bail_needles: Vec<Vec<u8>> = vec![text("kmalloc"), text("kzalloc"), text("kcalloc")];
    let bail_plan = AltPlan::build(&bail_needles, false);
    assert!(bail_plan.common_pair.is_some());
    assert!(bail_plan.small_pair.is_some() || bail_plan.teddy.is_some());
    let bcp = match bail_plan.common_pair {
        Some(c) => c,
        None => {
            unreachable!();
        }
    };
    let bmin = bail_plan.min_len;
    let mut braw = vec![113; blocks * bmin];
    let mut bj: usize = 0;
    while bj < blocks {
        braw[bj * bmin + bcp.k1] = bcp.c1;
        braw[bj * bmin + bcp.k2] = bcp.c2;
        bj += 1;
    }
    let bpad_to = braw.len() + 32;
    while braw.len() < bpad_to {
        braw.push(b'x');
    }
    let bdata = &braw[..];
    let bstarts = bdata.len() - bmin + 1;
    let bslot = &bail_plan.slot[..];
    let ba = &bdata[bcp.k1..bcp.k1 + bstarts];
    let bb = &bdata[bcp.k2..bcp.k2 + bstarts];
    let mut bat: usize = 0;
    let mut brare = bcp.c1_rare && bstarts >= 256;
    let mut bfp: usize = 0;
    let mut bbailed = false;
    let bres: Option<Submatch> = common_pair_next(
        bdata,
        0,
        ba,
        bb,
        bstarts,
        bcp,
        &bail_plan,
        bslot,
        false,
        &mut bat,
        &mut brare,
        &mut bfp,
        &mut bbailed,
    );
    assert!(bres.is_none() && bbailed && bat < bstarts && bfp >= 32);
    let mut bm: u8 = 0;
    let mut bcfp: usize = 0;
    let bcres: Option<Submatch> =
        alt_next_common_pair(bdata, 0, bcp, &bail_plan, false, &mut bm, &mut bcfp);
    assert!(bcres.is_none() && bm == 3);
    // The 32nd false-positive pair at exactly starts - 1 reaches EOF without tripping the bailout.
    let mut e32 = vec![113; 32 * bmin];
    let mut ej: usize = 0;
    while ej < 32 {
        e32[ej * bmin + bcp.k1] = bcp.c1;
        e32[ej * bmin + bcp.k2] = bcp.c2;
        ej += 1;
    }
    let e32d = &e32[..];
    let e32s = e32d.len() - bmin + 1;
    assert_eq!(31 * bmin, e32s - 1);
    let e32a = &e32d[bcp.k1..bcp.k1 + e32s];
    let e32b = &e32d[bcp.k2..bcp.k2 + e32s];
    let mut e32at: usize = 0;
    let mut e32rare = false;
    let mut e32fp: usize = 0;
    let mut e32bailed = false;
    let e32res: Option<Submatch> = common_pair_next(
        e32d,
        0,
        e32a,
        e32b,
        e32s,
        bcp,
        &bail_plan,
        bslot,
        false,
        &mut e32at,
        &mut e32rare,
        &mut e32fp,
        &mut e32bailed,
    );
    assert!(e32res.is_none() && e32at == e32s && !e32bailed && e32fp == 32);
}

#[test]
fn l1_lean_unsorted_walk_donates_huge_file_siblings_and_preserves_rel_off_across_nested_dirs() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_lean_donate").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let sub = path::join(&root, "sub");
        os::mkdir_all(&sub).unwrap();
        // One > 2 MiB file alongside 12 small sibling files forces huge-file sibling donation.
        let mut big = Vec::with_capacity(PAR_HUGE_MIN + 64);
        for _i in 0..(PAR_HUGE_MIN / 8) {
            big.extend_from_slice("aaaaaaaa".as_bytes());
        }
        big.extend_from_slice("\nkmalloc(1)\n".as_bytes());
        sys::Fs::write(&path::join(&sub, "00_big.c"), &big).unwrap();
        for i in 0..12 {
            let body = if i % 2 == 0 {
                format!("kzalloc({i})\n")
            } else {
                "nothing\n".to_string()
            };
            sys::Fs::write(&format!("{sub}/s_{i}.c"), &text(&body)).unwrap();
        }
        sys::Fs::write(&path::join(&root, "top.c"), &text("kcalloc(1, 2)\n")).unwrap();
        let opts = argv_opts(&[
            "--no-ignore".to_string(),
            "--hidden".to_string(),
            "-a".to_string(),
            "-H".to_string(),
            "-n".to_string(),
            "kmalloc|kzalloc|kcalloc".to_string(),
        ])
        .unwrap();
        let (m, had_err, _, out) = run_par_dir(&root, &opts, false, 4).unwrap();
        assert!(m && !had_err);
        assert_eq!(bytes::count_byte(out.as_bytes(), NL), 8);
        assert!(out.contains("sub/00_big.c"));
        assert!(out.contains("top.c"));
        // Walked non-`-a` mmap parity: clean >= HUGE, late NUL at 64/256 KiB boundaries, BOM, -c/-n/-l/-L.
        let mdir = path::join(&root, "wm");
        os::mkdir_all(&mdir).unwrap();
        let filler =
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde\n".to_string();
        let mut clean = Vec::with_capacity(HUGE + 256);
        clean.extend_from_slice(b"WM_TOP\n");
        for _i in 0..16_384 {
            clean.extend_from_slice(filler.as_bytes());
        }
        clean.extend_from_slice(b"WM_MID\n");
        for _i in 0..16_384 {
            clean.extend_from_slice(filler.as_bytes());
        }
        clean.extend_from_slice(b"WM_TAIL");
        sys::Fs::write(&path::join(&mdir, "clean.txt"), &clean).unwrap();
        let mut lnul = vec![b'x'; HUGE + 128];
        lnul[0] = b'W';
        lnul[1] = b'M';
        lnul[2] = b'_';
        lnul[3] = b'\n';
        lnul[READ_BLOCK] = 0;
        lnul[CHUNK + 8] = b'\n';
        sys::Fs::write(&path::join(&mdir, "nul64k.txt"), &lnul).unwrap();
        let mut bom = vec![b'b'; HUGE + 64];
        bom[0] = 0xEF;
        bom[1] = 0xBB;
        bom[2] = 0xBF;
        bom[3] = b'W';
        bom[4] = b'M';
        bom[5] = b'_';
        bom[6] = b'\n';
        sys::Fs::write(&path::join(&mdir, "bom.txt"), &bom).unwrap();
        let modes: &[&[String]] = &[
            &[
                "--no-ignore".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "-H".to_string(),
                "-c".to_string(),
                "-F".to_string(),
                "WM_".to_string(),
            ],
            &[
                "--no-ignore".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "-H".to_string(),
                "-n".to_string(),
                "-F".to_string(),
                "WM_".to_string(),
            ],
            &[
                "--no-ignore".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "-l".to_string(),
                "-F".to_string(),
                "WM_".to_string(),
            ],
            &[
                "--no-ignore".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "--files-without-match".to_string(),
                "-F".to_string(),
                "WM_".to_string(),
            ],
            &[
                "--no-ignore".to_string(),
                "--sort".to_string(),
                "path".to_string(),
                "-H".to_string(),
                "-c".to_string(),
                "-m".to_string(),
                "2".to_string(),
                "-F".to_string(),
                "WM_".to_string(),
            ],
        ];
        for argv in modes {
            let mut o_on = argv_opts(argv).unwrap();
            o_on.walk_mmap = true;
            let mut o_off = argv_opts(argv).unwrap();
            o_off.walk_mmap = false;
            let (m1, e1, t1, s1) = run_par_dir(&mdir, &o_on, false, 1).unwrap();
            let (m2, e2, t2, s2) = run_par_dir(&mdir, &o_off, false, 1).unwrap();
            assert!(m1 == m2 && !e1 && !e2 && t1.lines == t2.lines && s1 == s2);
            let (m3, e3, t3, s3) = run_par_dir(&mdir, &o_on, false, 4).unwrap();
            let (m4, e4, t4, s4) = run_par_dir(&mdir, &o_off, false, 4).unwrap();
            assert!(m3 == m4 && !e3 && !e4 && t3.lines == t4.lines && s3 == s4);
        }
        // Flat-striped mapped path (>= FLAT_STRIPE_MIN): clean + late-NUL parity.
        let fdir = path::join(&root, "fs");
        os::mkdir_all(&fdir).unwrap();
        let fsz = FLAT_STRIPE_MIN + 1024;
        let mut f1 = vec![b'a'; fsz];
        f1[0] = b'W';
        f1[1] = b'M';
        f1[2] = b'_';
        f1[3] = b'\n';
        let mut k: usize = 1024;
        while k < fsz {
            f1[k] = b'\n';
            k += 1024;
        }
        sys::Fs::write(&path::join(&fdir, "a.txt"), &f1).unwrap();
        let mut f2 = vec![b'b'; fsz];
        f2[0] = b'W';
        f2[1] = b'M';
        f2[2] = b'_';
        f2[3] = b'\n';
        f2[CHUNK + 5] = 0;
        let mut j: usize = 1024;
        while j < fsz {
            f2[j] = b'\n';
            j += 1024;
        }
        sys::Fs::write(&path::join(&fdir, "b.txt"), &f2).unwrap();
        let mut fc_on = argv_opts(&[
            "--no-ignore".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "-H".to_string(),
            "-c".to_string(),
            "-F".to_string(),
            "WM_".to_string(),
        ])
        .unwrap();
        fc_on.walk_mmap = true;
        let mut fc_off = argv_opts(&[
            "--no-ignore".to_string(),
            "--sort".to_string(),
            "path".to_string(),
            "-H".to_string(),
            "-c".to_string(),
            "-F".to_string(),
            "WM_".to_string(),
        ])
        .unwrap();
        fc_off.walk_mmap = false;
        let (fm1, fe1, ft1, fs1) = run_par_dir(&fdir, &fc_on, false, 4).unwrap();
        let (fm2, fe2, ft2, fs2) = run_par_dir(&fdir, &fc_off, false, 4).unwrap();
        assert!(
            fm1 && fm1 == fm2 && !fe1 && !fe2 && ft1.lines == 1 && ft2.lines == 1 && fs1 == fs2
        );
        // Late NUL after carry-shifted read (109226 * "xx\n" + "x\0"): Flush mode must abort cleanly (.None) before flushing.
        if os::linux() {
            let lsz = HUGE;
            let mut lbuf = vec![b'x'; lsz];
            let mut li: usize = 0;
            while li < 109226 {
                lbuf[li * 3 + 2] = b'\n';
                li += 1;
            }
            lbuf[109226 * 3 + 1] = 0;
            let lp = path::join(&root, "late_flush.txt");
            sys::Fs::write(&lp, &lbuf).unwrap();
            let mut lo = argv_opts(&[
                "-j1".to_string(),
                "--block-buffered".to_string(),
                "-I".to_string(),
                "-F".to_string(),
                "x".to_string(),
            ])
            .unwrap();
            lo.walk_mmap = true;
            let le = Engine::new(&lo).unwrap();
            let lfd = os::open(&lp, os::O_RDONLY, 0).unwrap();

            let mut lc = Vec::new();
            let mut lsink = Vec::new();
            let mut lctx = Ctx::new(0, 0);
            let lshape = file_shape(&lo);
            let lpaint = make_paint(lp.as_bytes(), &lo, false, lshape);
            let lres: Option<FileHit> = try_search_walked_huge_mapped(
                lp.as_bytes(),
                &lo,
                &le,
                &lfd,
                lsz,
                &mut lc,
                &mut lsink,
                &mut lctx,
                &lpaint,
                lshape,
                SinkMode::Flush,
            )
            .unwrap();
            assert!(lres.is_none() && lsink.is_empty());
        }
    };
}

pub fn l1_read_fifo_chunks(
    dir: &os::DirFd,
    root: &str,
    name: &str,
    script: &str,
    scratch: &mut Vec<u8>,
    policy: ReadPolicy,
) -> Result<Load, sys::IoError> {
    let fifo = path::join(root, name);
    let mut mk = sys::command("/usr/bin/env");
    sys::arg(&mut mk, "sh");
    sys::arg(&mut mk, "-c");
    sys::arg(
        &mut mk,
        &format!("mkfifo '{fifo}' && ( ( ({script}) > '{fifo}' ) </dev/null >/dev/null 2>&1 & )"),
    );
    let _ = sys::Process::run_status(&mk)?;
    let nb = make_cstr_bytes(name.as_bytes());
    Ok(lean_read_in_dir(
        dir,
        &nb,
        0,
        name.len(),
        scratch,
        policy,
        true,
    ))
}

pub fn l1_drain_huge_decoded(load: Load, scratch: &mut Vec<u8>) -> Option<Vec<u8>> {
    match load {
        Load::Huge { fd, size } => {
            if size != 0 {
                return None;
            }
            let ok = (|| -> Result<bool, os::Errno> {
                loop {
                    if os::read_from_fd(scratch, &fd, READ_BLOCK)? == 0 {
                        break;
                    }
                }
                Ok(true)
            })()
            .unwrap_or(false);
            if !ok {
                return None;
            }
            let (mut tc, bskip) = Transcoder::sniff(Encoding::Auto, &scratch[..]);
            if !tc.needs_decode() {
                return None;
            }
            let mut out = Vec::new();
            let rv = &scratch[..];
            if rv.len() > bskip {
                tc.decode_chunk(&rv[bskip..], true, &mut out);
            }
            Some(out)
        }
        other => {
            let _ = close_load(other);
            None
        }
    }
}

#[test]
fn l1_lean_read_in_dir_does_not_truncate_short_read_bom_files_or_miss_split_boms() {
    {
        if os::target_os() >= 2 {
            return;
        }
        let root = os::temp_dir("/tmp", "b2_hgrep_bom_short").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let dir = os::DirFd::open_dir(&root).unwrap();

        let policy = ReadPolicy {
            binary: BinaryScan::Check,
            encoding: Encoding::Auto,
            known_size: None,
            expect_reg: true,
        };
        let mut scratch = Vec::with_capacity(READ_BLOCK);
        // 1. UTF-8 BOM + head, then TAIL, then EOF (trust_short=true must not stop on the short head).
        let t1 = close_load(l1_read_fifo_chunks(&dir, &root, "utf8_short.fifo", "/usr/bin/env printf '\\357\\273\\277x\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy).unwrap());
        assert!(matches!(t1, LoadTag::Whole) && &scratch[..] == b"x\nTAIL\n");
        // 2. Three chunks (verifies continuation past the first probe read).
        let t2 = close_load(l1_read_fifo_chunks(&dir, &root, "utf8_3chunk.fifo", "/usr/bin/env printf '\\357\\273\\277x\\n'; sleep 0.15; /usr/bin/env printf 'MID\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy).unwrap());
        assert!(matches!(t2, LoadTag::Whole) && &scratch[..] == b"x\nMID\nTAIL\n");
        // 3. Split UTF-8 BOM: EF | BB BF x\n | TAIL\n.
        let t3 = close_load(l1_read_fifo_chunks(&dir, &root, "utf8_split1.fifo", "/usr/bin/env printf '\\357'; sleep 0.15; /usr/bin/env printf '\\273\\277x\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy).unwrap());
        assert!(matches!(t3, LoadTag::Whole) && &scratch[..] == b"x\nTAIL\n");
        // 4. Split UTF-8 BOM: EF BB | BF x\n | TAIL\n.
        let t4 = close_load(l1_read_fifo_chunks(&dir, &root, "utf8_split2.fifo", "/usr/bin/env printf '\\357\\273'; sleep 0.15; /usr/bin/env printf '\\277x\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy).unwrap());
        assert!(matches!(t4, LoadTag::Whole) && &scratch[..] == b"x\nTAIL\n");
        // 5. Split UTF-8 BOM one byte at a time: EF | BB | BF | TAIL\n.
        let t5 = close_load(l1_read_fifo_chunks(&dir, &root, "utf8_split111.fifo", "/usr/bin/env printf '\\357'; sleep 0.15; /usr/bin/env printf '\\273'; sleep 0.15; /usr/bin/env printf '\\277'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, policy).unwrap());
        assert!(matches!(t5, LoadTag::Whole) && &scratch[..] == b"TAIL\n");
        // 6. Truncated potential BOMs hit EOF cleanly without stripping.
        let t6 = close_load(
            l1_read_fifo_chunks(
                &dir,
                &root,
                "trunc1.fifo",
                "/usr/bin/env printf '\\357'",
                &mut scratch,
                policy,
            )
            .unwrap(),
        );
        assert!(matches!(t6, LoadTag::Whole) && scratch.len() == 1 && scratch[0] == 0xEF);
        let t7 = close_load(
            l1_read_fifo_chunks(
                &dir,
                &root,
                "trunc2.fifo",
                "/usr/bin/env printf '\\357'; sleep 0.15; /usr/bin/env printf '\\273'",
                &mut scratch,
                policy,
            )
            .unwrap(),
        );
        assert!(
            matches!(t7, LoadTag::Whole)
                && scratch.len() == 2
                && scratch[0] == 0xEF
                && scratch[1] == 0xBB
        );
        // 7. Split UTF-16LE BOM: FF | FE x\0 \n\0 | TAIL\n (UTF-16LE); transcoded non-regular
        // FIFOs now hand off Load.Huge { size: 0 } for streaming decode even when expect_reg: true.
        let l8 = l1_read_fifo_chunks(&dir, &root, "utf16le_split.fifo", "/usr/bin/env printf '\\377'; sleep 0.15; /usr/bin/env printf '\\376x\\000\\n\\000'; sleep 0.15; /usr/bin/env printf 'T\\000A\\000I\\000L\\000\\n\\000'", &mut scratch, policy).unwrap();
        let d8: Option<Vec<u8>> = l1_drain_huge_decoded(l8, &mut scratch);
        let Some(dec8) = &d8 else {
            unreachable!();
        };
        assert!(&dec8[..] == b"x\nTAIL\n");
        // 8. Split UTF-16BE BOM: FE | FF \0x \0\n | TAIL\n (UTF-16BE).
        let l9 = l1_read_fifo_chunks(&dir, &root, "utf16be_split.fifo", "/usr/bin/env printf '\\376'; sleep 0.15; /usr/bin/env printf '\\377\\000x\\000\\n'; sleep 0.15; /usr/bin/env printf '\\000T\\000A\\000I\\000L\\000\\n'", &mut scratch, policy).unwrap();
        let d9: Option<Vec<u8>> = l1_drain_huge_decoded(l9, &mut scratch);
        let Some(dec9) = &d9 else {
            unreachable!();
        };
        assert!(&dec9[..] == b"x\nTAIL\n");
        // 8b. Small regular UTF-16LE and UTF-16BE files still finish whole via finish_read_transcoded_fd.
        let le_reg = "utf16le_reg.txt".to_string();
        let mut le_b = Vec::with_capacity(32);
        le_b.push(0xFF);
        le_b.push(0xFE);
        l1_push_u16le(&mut le_b, "x\nTAIL\n");
        sys::Fs::write(&path::join(&root, &le_reg), &le_b).unwrap();
        let le_nb = make_cstr_bytes(le_reg.as_bytes());
        let le_load = lean_read_in_dir(&dir, &le_nb, 0, le_reg.len(), &mut scratch, policy, true);
        let le_tag = close_load(le_load);
        assert!(matches!(le_tag, LoadTag::Whole) && &scratch[..] == b"x\nTAIL\n");
        let be_reg = "utf16be_reg.txt".to_string();
        let mut be_b = Vec::with_capacity(32);
        be_b.push(0xFE);
        be_b.push(0xFF);
        let be_text = "x\nTAIL\n".to_string();
        for i in 0..be_text.len() {
            be_b.push(0);
            be_b.push(be_text.as_bytes()[i]);
        }
        sys::Fs::write(&path::join(&root, &be_reg), &be_b).unwrap();
        let be_nb = make_cstr_bytes(be_reg.as_bytes());
        let be_load = lean_read_in_dir(&dir, &be_nb, 0, be_reg.len(), &mut scratch, policy, true);
        let be_tag = close_load(be_load);
        assert!(matches!(be_tag, LoadTag::Whole) && &scratch[..] == b"x\nTAIL\n");
        // 9. Non-BOM 0xEF prefix is preserved and read to EOF.
        let t10 = close_load(
            l1_read_fifo_chunks(
                &dir,
                &root,
                "nonbom.fifo",
                "/usr/bin/env printf '\\357'; sleep 0.15; /usr/bin/env printf 'AB\\n'",
                &mut scratch,
                policy,
            )
            .unwrap(),
        );
        assert!(
            matches!(t10, LoadTag::Whole)
                && scratch.len() == 4
                && scratch[0] == 0xEF
                && &scratch[1..4] == b"AB\n"
        );
        // 10. expect_reg=false also reads past the short UTF-8 BOM head to EOF.
        let noreg = ReadPolicy {
            binary: BinaryScan::Check,
            encoding: Encoding::Auto,
            known_size: None,
            expect_reg: false,
        };
        let t11 = close_load(l1_read_fifo_chunks(&dir, &root, "utf8_short_noreg.fifo", "/usr/bin/env printf '\\357\\273\\277x\\n'; sleep 0.15; /usr/bin/env printf 'TAIL\\n'", &mut scratch, noreg).unwrap());
        assert!(matches!(t11, LoadTag::Whole) && &scratch[..] == b"x\nTAIL\n");
    };
}

#[test]
fn find_uni_fold_small_2_needle_tail_with_fwd_pad_falls_back_to_scalar() {
    let n0_opt: Option<FoldNeedle> = build_fold_needle(b"\xc3\xa9abz");
    let n1_opt: Option<FoldNeedle> = build_fold_needle(b"\xc3\xbccdq");
    let Some(n0) = &n0_opt else {
        unreachable!();
    };
    let Some(n1) = &n1_opt else {
        unreachable!();
    };
    assert!(n0.has_sec && n0.sec_off > n0.anchor_min_off);
    let min_off: usize = if n0.anchor_min_off < n1.anchor_min_off {
        n0.anchor_min_off
    } else {
        n1.anchor_min_off
    };
    let fwd0 = n0.sec_off - n0.anchor_min_off;
    let fwd1: usize = if n1.has_sec && n1.sec_off > n1.anchor_min_off {
        n1.sec_off - n1.anchor_min_off
    } else {
        0
    };
    let fwd_pad: usize = if fwd0 > fwd1 { fwd0 } else { fwd1 };
    assert!(fwd_pad > 0);
    let fns: [FoldNeedle; 2] = [n0.clone(), n1.clone()];
    for rem in 64..=(64 + fwd_pad + 2) {
        let total = min_off + rem;
        let miss = vec![b'.'; total];
        assert!(find_uni_fold_small(&miss[..], 0, total, &fns, false).is_none());
        let mut hit = vec![b'.'; total];
        let pos = total - 5;
        // Uppercase "ÉABZ" at tail so scalar fallback must match it.
        hit[pos] = 0xC3;
        hit[pos + 1] = 0x89;
        hit[pos + 2] = b'A';
        hit[pos + 3] = b'B';
        hit[pos + 4] = b'Z';
        let got: Option<Submatch> = find_uni_fold_small(&hit[..], 0, total, &fns, false);
        assert!(
            (if let Some(sm) = got
                && sm.start == pos
                && sm.end == pos + 5
            {
                true
            } else {
                false
            })
        );
    }
}

#[test]
fn align_up_read_block_rounds_up_to_read_block_and_clamps_to_size() {
    assert_eq!(align_up_read_block(0, HUGE), 0);
    assert_eq!(align_up_read_block(1, HUGE), READ_BLOCK);
    assert_eq!(align_up_read_block(READ_BLOCK - 1, HUGE), READ_BLOCK);
    assert_eq!(align_up_read_block(READ_BLOCK, HUGE), READ_BLOCK);
    assert_eq!(align_up_read_block(READ_BLOCK + 1, HUGE), READ_BLOCK * 2);
    assert_eq!(align_up_read_block(HUGE - 1, HUGE), HUGE);
    assert_eq!(align_up_read_block(HUGE, HUGE), HUGE);
    assert_eq!(align_up_read_block(HUGE + 99, HUGE), HUGE);
    assert_eq!(
        align_up_read_block(READ_BLOCK + 5, READ_BLOCK + 10),
        READ_BLOCK + 10
    );
}

#[test]
fn smallquad_shared_pair_simd_matches_scalar_scan() {
    let sets: &[Vec<Vec<u8>>] = &[
        vec![text("500"), text("501"), text("502"), text("503")],
        vec![text("500"), text("501"), text("502"), text("404")],
        vec![text("500"), text("501"), text("404"), text("302")],
        vec![text("500"), text("404"), text("302"), text("200")],
        vec![text("5a"), text("5b"), text("5c"), text("5d")],
        vec![text("q0x"), text("q1x"), text("q2x"), text("q3x")],
    ];
    let offs: &[usize] = &[0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129];
    let decoy = b"504 509 5x 409 309 209 q0y q9x 50 ";
    for ns in sets {
        let plan = AltPlan::build(&ns.to_vec(), false);
        let Some(sq) = plan.small_quad else {
            unreachable!();
        };
        let slot = &plan.slot[..];
        let mut miss = Vec::with_capacity(512);
        while miss.len() < 300 {
            miss.extend_from_slice(decoy);
        }
        let mv = &miss[..];
        assert!(alt_next_quad_exact(mv, 0, sq, &plan, false).is_none());
        assert!(alt_next_quad_exact(mv, 0, sq, &plan, true).is_none());
        for needle in ns {
            let nv = &needle[..];
            for off in offs {
                let mut hay = Vec::with_capacity(*off + nv.len() + 200);
                for k in 0..*off {
                    hay.push(if k % 3 == 0 { b'5' } else { b'.' });
                }
                hay.extend_from_slice(nv);
                for _k in 0..160 {
                    hay.push(b'.');
                }
                let hv = &hay[..];
                let starts = hv.len() - plan.min_len + 1;
                for word in &[false, true] {
                    let want: Option<Submatch> = alt_scan_scalar(hv, 0, starts, &plan, slot, *word);
                    let got: Option<Submatch> = alt_next_quad_exact(hv, 0, sq, &plan, *word);
                    match (want, got) {
                        (None, None) => {}
                        (Some(w), Some(g)) => {
                            assert_eq!(g.start, w.start);
                            assert_eq!(g.end, w.end);
                        }
                        _ => {
                            unreachable!();
                        }
                    }
                }
            }
        }
    }
    // Pin preconditions on shared-pair sets and cover !has_c2, <32-byte tails, EOF hits, and from > 0.
    let p50x = AltPlan::build(&[text("500"), text("501"), text("502"), text("503")], false);
    let Some(sq50x) = p50x.small_quad else {
        unreachable!();
    };
    assert!(sq50x.a0 == sq50x.a1 && sq50x.a0 == sq50x.a2 && sq50x.a0 == sq50x.a3);
    assert!(sq50x.b0 == sq50x.b1 && sq50x.b0 == sq50x.b2 && sq50x.b0 == sq50x.b3);
    assert!(sq50x.rare_c0);
    assert!(sq50x.has_c2);
    let pqx = AltPlan::build(&[text("q0x"), text("q1x"), text("q2x"), text("q3x")], false);
    let Some(sqqx) = pqx.small_quad else {
        unreachable!();
    };
    assert!(sqqx.a0 == sqqx.a1 && sqqx.a0 == sqqx.a2 && sqqx.a0 == sqqx.a3);
    assert!(sqqx.b0 == sqqx.b1 && sqqx.b0 == sqqx.b2 && sqqx.b0 == sqqx.b3);
    assert!(sqqx.rare_c0);
    assert!(sqqx.has_c2);
    let p2 = AltPlan::build(&[text("50"), text("500"), text("501"), text("502")], false);
    let Some(sq2) = p2.small_quad else {
        unreachable!();
    };
    assert!(sq2.a0 == sq2.a1 && sq2.a0 == sq2.a2 && sq2.a0 == sq2.a3);
    assert!(sq2.b0 == sq2.b1 && sq2.b0 == sq2.b2 && sq2.b0 == sq2.b3);
    assert!(sq2.rare_c0);
    assert!(!sq2.has_c2);
    let tiny = b"x50 50";
    let Some(t_any) = alt_next_quad_exact(tiny, 0, sq2, &p2, false) else {
        unreachable!();
    };
    assert_eq!(t_any.start, 1);
    assert_eq!(t_any.end, 3);
    let Some(t_word) = alt_next_quad_exact(tiny, 0, sq2, &p2, true) else {
        unreachable!();
    };
    assert_eq!(t_word.start, 4);
    assert_eq!(t_word.end, 6);
    let Some(t_from) = alt_next_quad_exact(tiny, 2, sq2, &p2, false) else {
        unreachable!();
    };
    assert_eq!(t_from.start, 4);
    assert_eq!(t_from.end, 6);
    assert!(alt_next_quad_exact(tiny, 5, sq2, &p2, false).is_none());
    // >64-byte haystack with an earlier match skipped by `from > 0` and a match at exact EOF.
    let mut tail_buf = Vec::with_capacity(128);
    tail_buf.extend_from_slice(b"500 ");
    for _k in 0..70 {
        tail_buf.push(b'.');
    }
    tail_buf.extend_from_slice(b"509.503");
    let tv = &tail_buf[..];
    let Some(tail_hit) = alt_next_quad_exact(tv, 3, sq50x, &p50x, true) else {
        unreachable!();
    };
    assert_eq!(tail_hit.start, tv.len() - 3);
    assert_eq!(tail_hit.end, tv.len());
    assert!(matches!(
        alt_next_quad_exact(b"509 502", 0, sq50x, &p50x, true),
        Some(Submatch { start: 4, end: 7 })
    ));
    assert!(alt_next_quad_exact(b"509 502", 5, sq50x, &p50x, false).is_none());
}
