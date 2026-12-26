//! `apps/bgrep/count_simd_tests.blood`.
use super::*;

pub fn t_raw_b(s: &str) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(s.as_bytes());
    b
}

pub fn t_find_sub(hay: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() || hay.len() < needle.len() {
        return hay.len();
    }
    for i in 0..=hay.len() - needle.len() {
        if &hay[i..i + needle.len()] == needle {
            return i;
        }
    }
    hay.len()
}

pub fn ref_count_lines_naive(data: &[u8], needle: &[u8]) -> usize {
    let n = data.len();
    let m = needle.len();
    if m == 0 || n < m {
        return 0;
    }
    let starts = n - m + 1;
    let mut count: usize = 0;
    let mut matched = false;
    for i in 0..starts {
        if data[i] == NL {
            matched = false;
        } else if !matched && &data[i..i + m] == needle {
            count += 1;
            matched = true;
        }
    }
    count
}

#[test]
fn count_literal_lines_simd_matches_naive_across_lengths_start_offsets_overlaps_and_multi_chunk_borrows()
 {
    let needles: Vec<&[u8]> = vec![
        &b"x"[..],
        &b"fn"[..],
        &b"fn "[..],
        &b"hot,"[..],
        &b"hot,2"[..],
        &b"aaaaaa"[..],
        &b"0123456789abcdefX"[..],
    ];
    let mut sample = Vec::new();
    for rep in 0..4 {
        sample.extend_from_slice(b"redhot,21\nhot,hot,hot,2\naaaaaaaaaa\n");
        sample.extend_from_slice(
            b"no match here at all on this reasonably long padding line 1234567890\n",
        );
        sample
            .extend_from_slice(b"fn compute(x) fn two()\n0123456789abcdefX-mid-0123456789abcdefX");
        if rep % 2 == 0 {
            sample.push(NL);
        } else {
            sample.extend_from_slice(b"xxx\n");
        }
    }
    // Single line > 200 bytes with match at byte 0 and second match at byte 204 (borrow across 3+ chunks).
    sample.extend_from_slice(b"hot,");
    for _ in 0..200 {
        sample.push(b"z"[0]);
    }
    sample.extend_from_slice(b"hot,2\nend-hot,2");
    let data = &sample[..];
    for ni in 0..needles.len() {
        let nd = needles[ni];
        let pr = make_lit_probe(nd, false);
        assert_eq!(
            count_literal_lines_simd(data, nd, pr),
            ref_count_lines_naive(data, nd)
        );
        for len in 0..=140 {
            assert_eq!(
                count_literal_lines_simd(&data[..len], nd, pr),
                ref_count_lines_naive(&data[..len], nd)
            );
        }
        for off in 0..=64 {
            assert_eq!(
                count_literal_lines_simd(&data[off..], nd, pr),
                ref_count_lines_naive(&data[off..], nd)
            );
        }
    }
}

#[test]
fn par_search_explicit_roots_matches_j1_lines_preserves_mixed_deferred_order_and_excludes_amplifying_modes()
 {
    {
        let _layers = layers(&["PoolTasks"]);
        let dir = os::temp_dir("/tmp", "b2_hgrep_par_exp").unwrap();
        let _later = Defer(|| {
            let _ = os::remove_all(&dir);
        });
        let d1 = format!("{dir}/d1");
        let d2 = format!("{dir}/d2");
        sys::Fs::create_dir(&d1).unwrap();
        sys::Fs::create_dir(&d2).unwrap();
        sys::write_text(&format!("{d1}/n1.txt"), "needle D1_MARK\n").unwrap();
        sys::write_text(&format!("{d2}/n2.txt"), "needle D2_MARK\n").unwrap();
        // Huge (> 128 KiB) files must be deferred in Mode.Lines.
        let big1_p = format!("{dir}/big1.txt");
        let big2_p = format!("{dir}/big2.txt");
        let mut b1 = Vec::with_capacity(140_000);
        b1.extend_from_slice(b"needle B1_MARK\n");
        for _ in 0..14_000 {
            b1.extend_from_slice(b"padding12\n");
        }
        sys::write_text(&big1_p.clone(), &to_str(&b1).unwrap()).unwrap();
        let mut b2 = Vec::with_capacity(140_000);
        b2.extend_from_slice(b"needle B2_MARK\n");
        for _ in 0..14_000 {
            b2.extend_from_slice(b"padding12\n");
        }
        sys::write_text(&big2_p.clone(), &to_str(&b2).unwrap()).unwrap();
        // Interleave dirs and deferred files: d1, big1, f0..f19, f0, d2, big2, missing.
        let mut roots: Vec<Vec<u8>> = Vec::new();
        roots.push(t_raw_b(&d1));
        roots.push(t_raw_b(&big1_p));
        for i in 0..20 {
            let p = format!("{dir}/f{i}.txt");
            sys::write_text(
                &p.clone(),
                &(if i % 2 == 0 {
                    format!("alpha\nneedle {i}\n")
                } else {
                    "alpha\nbeta\n".to_string()
                }),
            )
            .unwrap();
            roots.push(t_raw_b(&p));
        }
        roots.push(t_raw_b(&format!("{dir}/f0.txt")));
        roots.push(t_raw_b(&d2));
        roots.push(t_raw_b(&big2_p));
        roots.push(t_raw_b(&format!("{dir}/missing.txt")));
        let mut opts = Options::new();
        opts.fixed = true;
        opts.query = "needle".to_string();
        opts.patterns = vec!["needle".to_string()];
        opts.mode = Mode::Lines;
        opts.with_filename = true;
        opts.no_messages = true;
        opts.no_ignore = true;
        opts.roots = roots.clone();
        assert!(can_par_explicit_roots(&opts, false, 4, SinkMode::Buffer));
        let mut ok_l = copy_options(&opts);
        ok_l.mode = Mode::List;
        assert!(can_par_explicit_roots(&ok_l, false, 4, SinkMode::Buffer));
        let mut ok_c = copy_options(&opts);
        ok_c.mode = Mode::Count;
        assert!(can_par_explicit_roots(&ok_c, false, 4, SinkMode::Buffer));
        let mut bad_vg = copy_options(&opts);
        bad_vg.vimgrep = true;
        assert!(!can_par_explicit_roots(&bad_vg, false, 4, SinkMode::Buffer));
        let mut bad_z = copy_options(&opts);
        bad_z.search_zip = true;
        assert!(!can_par_explicit_roots(&bad_z, false, 4, SinkMode::Buffer));
        let mut bad_h = copy_options(&opts);
        bad_h.heading = true;
        assert!(!can_par_explicit_roots(&bad_h, false, 4, SinkMode::Buffer));
        let mut bad_o = copy_options(&opts);
        bad_o.only_matching = true;
        assert!(!can_par_explicit_roots(&bad_o, false, 4, SinkMode::Buffer));
        let mut bad_cm = copy_options(&opts);
        bad_cm.mode = Mode::CountMatches;
        assert!(!can_par_explicit_roots(&bad_cm, false, 4, SinkMode::Buffer));
        let mut bad_cs = copy_options(&opts);
        bad_cs.mode = Mode::Count;
        bad_cs.stats = true;
        assert!(!can_par_explicit_roots(&bad_cs, false, 4, SinkMode::Buffer));
        let mut bad_sep = copy_options(&opts);
        bad_sep.field_sep = FieldSep {
            custom: true,
            bytes: path_bytes(b"123456789"),
        };
        assert!(!can_par_explicit_roots(
            &bad_sep,
            false,
            4,
            SinkMode::Buffer
        ));
        let mut bad_hl = copy_options(&opts);
        bad_hl.hyperlink = HyperlinkFormat::Default;
        assert!(!can_par_explicit_roots(&bad_hl, false, 4, SinkMode::Buffer));
        let mut bad_nc = copy_options(&opts);
        bad_nc.mode = Mode::Count;
        bad_nc.null_data = true;
        assert!(!can_par_explicit_roots(&bad_nc, false, 4, SinkMode::Buffer));
        let mut bad_nl = copy_options(&opts);
        bad_nl.mode = Mode::List;
        bad_nl.null_data = true;
        assert!(!can_par_explicit_roots(&bad_nl, false, 4, SinkMode::Buffer));
        let w_opts = make_explicit_worker_opts(&opts);
        assert!(w_opts.threads == 1 && w_opts.roots.is_empty());
        let e = Engine::new(&opts).unwrap();
        let mut totals = Totals::default();
        let mut status = RunResult {
            quiet: false,
            ..RunResult::default()
        };
        let mut sink = Vec::new();
        let (dir_idxs, serial_idxs) = par_search_explicit_roots(
            &roots[..],
            &w_opts,
            &e,
            false,
            4,
            SinkMode::Buffer,
            &mut totals,
            &mut status,
            &mut sink,
        )
        .unwrap();
        assert!(status.matched && status.had_error);
        assert!(dir_idxs.len() == 2 && dir_idxs[0] == 0 && dir_idxs[1] == 23);
        assert!(serial_idxs.len() == 2 && serial_idxs[0] == 1 && serial_idxs[1] == 24);
        assert!(totals.lines == 11 && totals.searches == 21);
        // Compare sorted output lines from parallel buffer against -j1 sequential on the 21 regular small files.
        let mut par_lines = text::split(&to_str(&sink).unwrap(), "\n");
        let mut seq_sink = Vec::new();
        let mut seq_totals = Totals::default();
        let mut seq_status = RunResult {
            quiet: false,
            ..RunResult::default()
        };
        let mut sc = Vec::new();
        let mut cx = Ctx::new(0, 0);
        for ri in 2..23 {
            let _ = search_one_seq(
                &roots[ri][..],
                &opts,
                &e,
                false,
                PathOrigin::Explicit,
                &mut seq_totals,
                &mut seq_status,
                &mut sc,
                &mut seq_sink,
                &mut cx,
                SinkMode::Buffer,
            )
            .unwrap();
        }
        let mut seq_lines = text::split(&to_str(&seq_sink).unwrap(), "\n");
        par_lines.sort();
        seq_lines.sort();
        assert_eq!(par_lines, seq_lines);
        // Drain deferred operands: d1 must flush before big1, big1 before d2, d2 before big2.
        let mut def_sink = Vec::new();
        drain_explicit_deferred(
            &roots[..],
            &dir_idxs[..],
            &serial_idxs[..],
            &opts,
            &e,
            false,
            4,
            SinkMode::Buffer,
            &mut totals,
            &mut status,
            &mut sc,
            &mut def_sink,
            &mut cx,
        )
        .unwrap();
        let dv = &def_sink[..];
        let o_d1 = t_find_sub(dv, b"D1_MARK");
        let o_b1 = t_find_sub(dv, b"B1_MARK");
        let o_d2 = t_find_sub(dv, b"D2_MARK");
        let o_b2 = t_find_sub(dv, b"B2_MARK");
        assert!(o_d1 < o_b1 && o_b1 < o_d2 && o_d2 < o_b2 && o_b2 < dv.len());
    };
}

#[test]
fn par_search_explicit_roots_preserves_earlier_matches_on_pcre_match_limit_whole_file_and_m1_streaming()
 {
    {
        let _layers = layers(&["PoolTasks"]);
        let dir = os::temp_dir("/tmp", "b2_hgrep_par_pcre").unwrap();
        let _later = Defer(|| {
            let _ = os::remove_all(&dir);
        });
        let mut evil_b = Vec::with_capacity(43);
        for _ in 0..40 {
            evil_b.push(b'a');
        }
        evil_b.extend_from_slice(b"!b\n");
        let mut roots: Vec<Vec<u8>> = Vec::new();
        for i in 0..16 {
            let p = format!("{dir}/f{i}.txt");
            if i == 7 || i == 15 {
                sys::write_text(&p.clone(), &to_str(&evil_b).unwrap()).unwrap();
            } else {
                sys::write_text(&p, &format!("aabaa {i}\n")).unwrap();
            }
            roots.push(t_raw_b(&p));
        }
        for use_m1 in &[false, true] {
            let mut opts = if *use_m1 {
                argv_opts(&[
                    "-H".to_string(),
                    "-N".to_string(),
                    "-m1".to_string(),
                    "-P".to_string(),
                    "--no-messages".to_string(),
                    "((a+)+)b\\1".to_string(),
                ])
                .unwrap()
            } else {
                argv_opts(&[
                    "-H".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "--no-messages".to_string(),
                    "((a+)+)b\\1".to_string(),
                ])
                .unwrap()
            };
            opts.mode = Mode::Lines;
            let e = Engine::new(&opts).unwrap();
            assert!(is_direct_human(&opts, false, file_shape(&opts)));
            if *use_m1 {
                assert!(is_early_stream(&opts, file_shape(&opts)));
            }
            let w_opts = make_explicit_worker_opts(&opts);
            let mut totals = Totals::default();
            let mut status = RunResult {
                quiet: false,
                ..RunResult::default()
            };
            let mut sink = Vec::new();
            let _ = par_search_explicit_roots(
                &roots[..],
                &w_opts,
                &e,
                false,
                2,
                SinkMode::Buffer,
                &mut totals,
                &mut status,
                &mut sink,
            )
            .unwrap();
            assert!(status.matched && status.had_error);
            let sv = &sink[..];
            for i in 0..16 {
                if i != 7 && i != 15 {
                    let tag = format!("aabaa {i}\n");
                    assert!(t_find_sub(sv, tag.as_bytes()) < sv.len());
                }
            }
        }
        // Verify run_explicit_worker buffers non-EPIPE diagnostics into errs when no_messages is false.
        let mut e_opts = argv_opts(&[
            "-H".to_string(),
            "-N".to_string(),
            "-P".to_string(),
            "((a+)+)b\\1".to_string(),
        ])
        .unwrap();
        e_opts.mode = Mode::Lines;
        let ew_opts = make_explicit_worker_opts(&e_opts);
        let e_eng = Engine::new(&e_opts).unwrap();
        let ni = AtomicUsize::new(0);
        let sf = AtomicUsize::new(0);
        let mx = sync::Mutex::new(0);
        let wout = run_explicit_worker(
            &roots[..],
            &ew_opts,
            &e_eng,
            false,
            SinkMode::Buffer,
            16,
            &ni,
            &sf,
            &mx,
        );
        let _ = ni.into_inner();
        let _ = sf.into_inner();
        let first_err = mx.into_inner();
        assert!(first_err == 0 && wout.had_error && wout.matched && wout.errs.len() == 2);
        assert!(
            wout.errs[0].code == ERR_PCRE_MATCH_LIMIT && wout.errs[1].code == ERR_PCRE_MATCH_LIMIT
        );
    };
}

#[test]
fn try_par_pread_count_fast_counts_2_mib_file_falls_back_on_long_line_and_lets_pcre_error_override_earlier_fallback()
 {
    {
        let _layers = layers(&["PoolTasks"]);
        let dir = os::temp_dir("/tmp", "b2_hgrep_pfast").unwrap();
        let _later = Defer(|| {
            let _ = os::remove_all(&dir);
        });
        let p_ok = format!("{dir}/ok.txt");
        let mut buf = Vec::with_capacity(2_200_000);
        for _ in 0..220_000 {
            buf.extend_from_slice(b"redhot,21\n");
        }
        sys::write_text(&p_ok.clone(), &to_str(&buf).unwrap()).unwrap();
        let mut opts = Options::new();
        opts.fixed = true;
        opts.query = "hot,".to_string();
        opts.patterns = vec!["hot,".to_string()];
        opts.mode = Mode::Count;
        let e = Engine::new(&opts).unwrap();
        let fd = os::open(&p_ok, os::O_RDONLY, 0).unwrap();

        let got: Option<usize> =
            try_par_pread_count_fast(fd.borrow().raw_fd(), buf.len(), 4, &opts, &e).unwrap();
        assert_eq!(got, Some(220_000));
        // Single 2.2 MiB line with no newline forces None fallback cleanly.
        let p_long = format!("{dir}/long.txt");
        let mut lbuf = Vec::with_capacity(2_200_000);
        for _ in 0..2_200_000 {
            lbuf.push(b'a');
        }
        sys::write_text(&p_long.clone(), &to_str(&lbuf).unwrap()).unwrap();
        let lfd = os::open(&p_long, os::O_RDONLY, 0).unwrap();

        assert!(
            try_par_pread_count_fast(lfd.borrow().raw_fd(), lbuf.len(), 4, &opts, &e)
                .unwrap()
                .is_none()
        );
        // Range 0 has an interior > PAR_WINDOW line (COUNT_RANGE_FALLBACK) with short boundary lines;
        // range 3 has a PCRE match-limit line (ERR_PCRE_MATCH_LIMIT). Real error must win.
        let p_mix = format!("{dir}/mix.txt");
        let mut mbuf = Vec::with_capacity(2_200_000);
        for _ in 0..500 {
            mbuf.extend_from_slice(b"x\n");
        }
        for _ in 0..(PAR_WINDOW + 1024) {
            mbuf.push(b'x');
        }
        mbuf.push(NL);
        while mbuf.len() < 2_100_000 {
            mbuf.extend_from_slice(b"x\n");
        }
        for _ in 0..40 {
            mbuf.push(b'a');
        }
        mbuf.extend_from_slice(b"!b\n");
        while mbuf.len() < 2_200_000 {
            mbuf.extend_from_slice(b"x\n");
        }
        sys::write_text(&p_mix.clone(), &to_str(&mbuf).unwrap()).unwrap();
        let p_opts = argv_opts(&[
            "-c".to_string(),
            "-P".to_string(),
            "((a+)+)b\\1".to_string(),
        ])
        .unwrap();
        let p_eng = Engine::new(&p_opts).unwrap();
        let mfd = os::open(&p_mix, os::O_RDONLY, 0).unwrap();

        let err_code = match (|| -> Result<i32, os::Errno> {
            let _ =
                try_par_pread_count_fast(mfd.borrow().raw_fd(), mbuf.len(), 4, &p_opts, &p_eng)?;
            Ok(0)
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => code,
        };
        assert_eq!(err_code, ERR_PCRE_MATCH_LIMIT);
    };
}

pub fn t_flip_byte(src: &[u8], idx: usize, ch: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len());
    out.extend_from_slice(&src[..idx]);
    out.push(ch);
    out.extend_from_slice(&src[idx + 1..]);
    out
}

#[test]
fn count_literal_lines_simd_exhaustively_covers_offsets_lengths_0_130_needle_tiers_1_65_cross_lane_newlines_and_false_positives()
 {
    let n1 = b"q";
    let n2 = b"qr";
    let n3 = b"qrs";
    let n4 = b"qrst";
    let n5 = b"qrstu";
    let n8 = b"qrstuvwx";
    let n9 = b"qrstuvwxy";
    let n16 = b"qrstuvwxyz012345";
    let n17 = b"qrstuvwxyz0123456";
    let n32 = b"qrstuvwxyz0123456789abcdefghijkl";
    let n64 = b"qrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789abcdefgh";
    let n65 = b"qrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz0123456789abcdefghi";
    let needles: Vec<&[u8]> = vec![n1, n2, n3, n4, n5, n8, n9, n16, n17, n32, n64, n65];
    let pad: usize = 200;
    let boundary_starts: Vec<usize> =
        vec![31, 32, 33, 63, 64, 65, 95, 96, 127, 128, 129, 130, 191, 192];
    let nls: Vec<usize> = vec![31, 32, 63, 64, 95, 96, 127, 128];
    let mut empty = Vec::with_capacity(260);
    for _ in 0..260 {
        empty.push(b'Z');
    }
    let ev = &empty[..];
    for ni in 0..needles.len() {
        let nd = needles[ni];
        let pr = make_lit_probe(nd, false);
        // Reusable padded buffer: 'A'*200 + nd + 'B'*200 (neither 'A' nor 'B' occurs in any needle).
        let mut big = Vec::with_capacity(pad + nd.len() + pad);
        for _ in 0..pad {
            big.push(b'A');
        }
        big.extend_from_slice(nd);
        for _ in 0..pad {
            big.push(b'B');
        }
        let bv = &big[..];
        // Exhaustive match offsets 0..=130 across tight (starts = off + 1), +1-byte, and fixed (starts = 201) slices.
        for off in 0..=130 {
            assert_eq!(
                count_literal_lines_simd(&bv[pad - off..pad + nd.len()], nd, pr),
                1
            );
            assert_eq!(
                count_literal_lines_simd(&bv[pad - off..pad + nd.len() + 1], nd, pr),
                1
            );
            assert_eq!(
                count_literal_lines_simd(&bv[pad - off..pad + nd.len() + (pad - off)], nd, pr),
                1
            );
        }
        // Extra offsets past 128B loop boundary.
        for off in &[191, 192] {
            assert_eq!(
                count_literal_lines_simd(&bv[pad - *off..pad + nd.len()], nd, pr),
                1
            );
            assert_eq!(
                count_literal_lines_simd(&bv[pad - *off..pad + nd.len() + 1], nd, pr),
                1
            );
            assert_eq!(
                count_literal_lines_simd(&bv[pad - *off..pad + nd.len() + (pad - *off)], nd, pr),
                1
            );
        }
        // Exhaustive buffer lengths 0..=130 starting on nd (and strict suffixes shorter than nd).
        for tlen in 0..=130 {
            let want: usize = if tlen >= nd.len() { 1 } else { 0 };
            assert_eq!(count_literal_lines_simd(&bv[pad..pad + tlen], nd, pr), want);
            if tlen < nd.len() {
                assert_eq!(
                    count_literal_lines_simd(&bv[pad + nd.len() - tlen..pad + nd.len()], nd, pr),
                    0
                );
            }
        }
        // Exact boundary `starts` values with hit at start, middle, and final valid start position.
        for si in 0..boundary_starts.len() {
            let st = boundary_starts[si];
            let mid = st / 2;
            let last = st - 1;
            let blen = st + nd.len() - 1;
            assert_eq!(count_literal_lines_simd(&bv[pad..pad + blen], nd, pr), 1);
            assert_eq!(
                count_literal_lines_simd(&bv[pad - mid..pad - mid + blen], nd, pr),
                1
            );
            assert_eq!(
                count_literal_lines_simd(&bv[pad - last..pad - last + blen], nd, pr),
                1
            );
        }
        // Two hits separated by a single newline right on a 32/64/128B boundary vs no newline.
        for li in 0..nls.len() {
            let nl_at = nls[li];
            if nl_at > nd.len() {
                let mut with_nl = Vec::with_capacity(340);
                let mut no_nl = Vec::with_capacity(340);
                with_nl.extend_from_slice(nd);
                no_nl.extend_from_slice(nd);
                while with_nl.len() < nl_at {
                    with_nl.push(b'X');
                    no_nl.push(b'X');
                }
                with_nl.push(NL);
                no_nl.push(b'X');
                with_nl.extend_from_slice(nd);
                no_nl.extend_from_slice(nd);
                while with_nl.len() < 260 + nd.len() {
                    with_nl.push(b'Y');
                    no_nl.push(b'Y');
                }
                assert_eq!(count_literal_lines_simd(&with_nl[..], nd, pr), 2);
                assert_eq!(count_literal_lines_simd(&no_nl[..], nd, pr), 1);
            }
        }
        // Exhaustive zero-match buffer lengths 0..=260.
        for zlen in 0..=260 {
            assert_eq!(count_literal_lines_simd(&ev[..zlen], nd, pr), 0);
        }
    }
    // False-positive pair-probe candidates in m = 5..=17 (accum_cand64_u32, u64, long).
    let fp_needles: Vec<&[u8]> = vec![n5, n8, n9, n16, n17];
    let fp_offs: Vec<usize> = vec![0, 31, 32, 63, 64, 127, 128];
    for fi in 0..fp_needles.len() {
        let nd = fp_needles[fi];
        let pr = make_lit_probe(nd, false);
        for k in 0..nd.len() {
            let decoy = t_flip_byte(nd, k, b'*');
            let dv = &decoy[..];
            let total = 200 + nd.len();
            for oi in 0..fp_offs.len() {
                let off = fp_offs[oi];
                let mut b = Vec::with_capacity(total);
                for _ in 0..off {
                    b.push(b'A');
                }
                b.extend_from_slice(dv);
                while b.len() < total {
                    b.push(b'B');
                }
                assert_eq!(count_literal_lines_simd(&b[..], nd, pr), 0);
            }
            // Multiple decoys before a real match inside the same 64B chunk and across a newline.
            let mut same_line = Vec::with_capacity(260);
            same_line.extend_from_slice(dv);
            while same_line.len() < 31 {
                same_line.push(b'A');
            }
            same_line.extend_from_slice(dv);
            while same_line.len() < 63 {
                same_line.push(b'A');
            }
            same_line.extend_from_slice(nd);
            while same_line.len() < 260 {
                same_line.push(b'B');
            }
            assert_eq!(count_literal_lines_simd(&same_line[..], nd, pr), 1);
            let mut next_line = Vec::with_capacity(260);
            next_line.extend_from_slice(dv);
            while next_line.len() < 31 {
                next_line.push(b'A');
            }
            next_line.push(NL);
            next_line.extend_from_slice(nd);
            next_line.push(NL);
            next_line.extend_from_slice(dv);
            while next_line.len() < 260 {
                next_line.push(b'B');
            }
            assert_eq!(count_literal_lines_simd(&next_line[..], nd, pr), 1);
        }
    }
}

#[test]
fn pair_prefilter_and_2_3_way_alternation_match_across_0_130_256_320b_boundaries_short_tails_and_false_positives()
 {
    let o_pair = argv_opts(&["-c".to_string(), "k..z".to_string()]).unwrap();
    let e_pair = Engine::new(&o_pair).unwrap();
    let o_pair_i = argv_opts(&["-c".to_string(), "-i".to_string(), "k..z".to_string()]).unwrap();
    let e_pair_i = Engine::new(&o_pair_i).unwrap();
    let o_alt3 = argv_opts(&["-c".to_string(), "foo|bar|baz".to_string()]).unwrap();
    let e_alt3 = Engine::new(&o_alt3).unwrap();
    let o_pair2 = argv_opts(&["-c".to_string(), "foobar|bazqux".to_string()]).unwrap();
    let e_pair2 = Engine::new(&o_pair2).unwrap();
    let o_trip3 = argv_opts(&["-c".to_string(), "foobar|barbaz|bazqux".to_string()]).unwrap();
    let e_trip3 = Engine::new(&o_trip3).unwrap();
    let extra_offs: Vec<usize> = vec![255, 256, 257, 319, 320];
    for step in 0..136 {
        let off: usize = if step <= 130 {
            step
        } else {
            extra_offs[step - 131]
        };
        let br3 = if step % 3 == 0 {
            &b"foo"[..]
        } else if step % 3 == 1 {
            &b"bar"[..]
        } else {
            &b"baz"[..]
        };
        let br6 = if step % 3 == 0 {
            &b"foobar"[..]
        } else if step % 3 == 1 {
            &b"barbaz"[..]
        } else {
            &b"bazqux"[..]
        };
        let br2 = if step % 2 == 0 {
            &b"foobar"[..]
        } else {
            &b"bazqux"[..]
        };
        for trail in &[0, 40] {
            let mut bp = Vec::with_capacity(off + 4 + *trail);
            for _ in 0..off {
                bp.push(b'a');
            }
            bp.extend_from_slice(b"k12z");
            for _ in 0..*trail {
                bp.push(b'a');
            }
            assert_eq!(count_block(&bp[..], &o_pair, &e_pair, None).unwrap(), 1);
            let mut bi = Vec::with_capacity(off + 4 + *trail);
            for _ in 0..off {
                bi.push(b'a');
            }
            bi.extend_from_slice(b"K99Z");
            for _ in 0..*trail {
                bi.push(b'a');
            }
            assert_eq!(count_block(&bi[..], &o_pair_i, &e_pair_i, None).unwrap(), 1);
            let mut ba = Vec::with_capacity(off + 3 + *trail);
            for _ in 0..off {
                ba.push(b'm');
            }
            ba.extend_from_slice(br3);
            for _ in 0..*trail {
                ba.push(b'm');
            }
            assert_eq!(count_block(&ba[..], &o_alt3, &e_alt3, None).unwrap(), 1);
            let mut bt = Vec::with_capacity(off + 6 + *trail);
            for _ in 0..off {
                bt.push(b'm');
            }
            bt.extend_from_slice(br6);
            for _ in 0..*trail {
                bt.push(b'm');
            }
            assert_eq!(count_block(&bt[..], &o_trip3, &e_trip3, None).unwrap(), 1);
            let mut b2 = Vec::with_capacity(off + 6 + *trail);
            for _ in 0..off {
                b2.push(b'm');
            }
            b2.extend_from_slice(br2);
            for _ in 0..*trail {
                b2.push(b'm');
            }
            assert_eq!(count_block(&b2[..], &o_pair2, &e_pair2, None).unwrap(), 1);
        }
    }
    // Zero-match short buffers covering 0..=40 (all < 32-byte tails and exact 32B boundary).
    let mut fill = Vec::with_capacity(40);
    for _ in 0..40 {
        fill.push(b'm');
    }
    let fv = &fill[..];
    for zlen in 0..=40 {
        assert_eq!(count_block(&fv[..zlen], &o_pair, &e_pair, None).unwrap(), 0);
        assert_eq!(
            count_block(&fv[..zlen], &o_pair_i, &e_pair_i, None).unwrap(),
            0
        );
        assert_eq!(count_block(&fv[..zlen], &o_alt3, &e_alt3, None).unwrap(), 0);
        assert_eq!(
            count_block(&fv[..zlen], &o_pair2, &e_pair2, None).unwrap(),
            0
        );
        assert_eq!(
            count_block(&fv[..zlen], &o_trip3, &e_trip3, None).unwrap(),
            0
        );
    }
    // False-positive candidates for alt_next_trip3_exact and alt_next_pair2_exact:
    // both starts - hit < 32 (scalar tail handoff) and starts - hit >= 32 (continue loop), alone and before a real tail hit.
    let branches: Vec<&[u8]> = vec![&b"foobar"[..], &b"barbaz"[..], &b"bazqux"[..]];
    let fp_offs: Vec<usize> = vec![0, 31, 32, 63, 64, 96, 127, 128];
    for bi in 0..branches.len() {
        let br = branches[bi];
        for k in 0..br.len() {
            let decoy = t_flip_byte(br, k, b'X');
            let dv = &decoy[..];
            for oi in 0..fp_offs.len() {
                let off = fp_offs[oi];
                for trail in &[0, 10, 40] {
                    let mut b = Vec::with_capacity(off + 6 + *trail);
                    for _ in 0..off {
                        b.push(b'm');
                    }
                    b.extend_from_slice(dv);
                    for _ in 0..*trail {
                        b.push(b'm');
                    }
                    assert_eq!(count_block(&b[..], &o_trip3, &e_trip3, None).unwrap(), 0);
                    if bi != 1 {
                        assert_eq!(count_block(&b[..], &o_pair2, &e_pair2, None).unwrap(), 0);
                    }
                }
            }
            // False positive in SIMD region with real match inside the < 32B tail (starts - hit < 32 and >= 32).
            for tail_gap in &[4, 20, 36] {
                let mut b = Vec::with_capacity(120);
                for _ in 0..48 {
                    b.push(b'm');
                }
                b.extend_from_slice(dv);
                for _ in 0..*tail_gap {
                    b.push(b'm');
                }
                b.extend_from_slice(br);
                assert_eq!(count_block(&b[..], &o_trip3, &e_trip3, None).unwrap(), 1);
                if bi != 1 {
                    assert_eq!(count_block(&b[..], &o_pair2, &e_pair2, None).unwrap(), 1);
                }
            }
        }
    }
}

#[test]
fn dotpair_extraction_rejects_unsupported_patterns_and_picks_rarer_non_sk_anchor() {
    assert!(matches!(
        try_build_dot_pair("k..z", false),
        Some(DotPair {
            b1: 107,
            b2: 122,
            dots: 2,
            anchor_second: true,
            b1_sk: false,
            b2_sk: false,
            ..
        })
    ));
    assert!(matches!(
        try_build_dot_pair("z..k", false),
        Some(DotPair {
            b1: 122,
            b2: 107,
            dots: 2,
            anchor_second: false,
            b1_sk: false,
            b2_sk: false,
            ..
        })
    ));
    assert!(matches!(
        try_build_dot_pair("k..z", true),
        Some(DotPair {
            b1: 107,
            m1: 32,
            b2: 122,
            m2: 32,
            dots: 2,
            anchor_second: true,
            b1_sk: true,
            b2_sk: false,
            whole: true
        })
    ));
    assert!(matches!(
        try_build_dot_pair("z..k", true),
        Some(DotPair {
            b1: 122,
            m1: 32,
            b2: 107,
            m2: 32,
            dots: 2,
            anchor_second: false,
            b1_sk: false,
            b2_sk: true,
            whole: true
        })
    ));
    assert!(matches!(
        try_build_dot_pair("s..z", true),
        Some(DotPair {
            anchor_second: true,
            b1_sk: true,
            b2_sk: false,
            whole: true,
            ..
        })
    ));
    assert!(try_build_dot_pair("s..k", true).is_none());
    assert!(matches!(
        try_build_dot_pair("a..z", true),
        Some(DotPair {
            b1: 97,
            m1: 32,
            b2: 122,
            m2: 32,
            dots: 2,
            anchor_second: true,
            b1_sk: false,
            b2_sk: false,
            whole: true
        })
    ));
    assert!(matches!(
        try_build_dot_pair("a.k..z", false),
        Some(DotPair {
            b1: 107,
            b2: 122,
            dots: 2,
            ..
        })
    ));
    assert!(matches!(
        try_build_dot_pair("k..z+", false),
        Some(DotPair {
            b1: 107,
            b2: 122,
            dots: 2,
            ..
        })
    ));
    assert!(matches!(
        try_build_dot_pair("k..z[a|b]", false),
        Some(DotPair {
            b1: 107,
            b2: 122,
            dots: 2,
            ..
        })
    ));
    assert!(matches!(
        try_build_dot_pair("k..z[]a]", false),
        Some(DotPair {
            b1: 107,
            b2: 122,
            dots: 2,
            ..
        })
    ));
    assert!(matches!(
        try_build_dot_pair("k..z[^]a]", false),
        Some(DotPair {
            b1: 107,
            b2: 122,
            dots: 2,
            ..
        })
    ));
    assert!(matches!(
        try_build_dot_pair("k.z", false),
        Some(DotPair { dots: 1, .. })
    ));
    assert!(matches!(
        try_build_dot_pair("k........z", false),
        Some(DotPair { dots: 8, .. })
    ));
    assert!(matches!(
        try_build_dot_pair("1..2", true),
        Some(DotPair {
            b1: 49,
            m1: 0,
            b2: 50,
            m2: 0,
            dots: 2,
            ..
        })
    ));
    let reject: &[String] = &[
        "kz".to_string(),
        "k|z".to_string(),
        "k..z|x".to_string(),
        "x|k..z".to_string(),
        "k..?z".to_string(),
        "k..z?".to_string(),
        "k..z*".to_string(),
        "k..z{0,1}".to_string(),
        "k.{2}z".to_string(),
        "k.+z".to_string(),
        "k.*z".to_string(),
        "k+..z".to_string(),
        "(?s)k..z".to_string(),
        "k..z(?i)".to_string(),
        "(?-u)k..z".to_string(),
        "k\\..z".to_string(),
        "k..z[[:alpha:]]".to_string(),
        "(k..z)".to_string(),
        "k.........z".to_string(),
        "k[a]z".to_string(),
        "k..z+*".to_string(),
        "k..z+{0}".to_string(),
        "k..z+{0,1}".to_string(),
        "k..z+??".to_string(),
        "k..z+?{0}".to_string(),
        "k..z++*".to_string(),
        "k..z+?*".to_string(),
    ];
    for i in 0..reject.len() {
        assert!(try_build_dot_pair(&reject[i], false).is_none());
    }
    let e_kz = Engine::new(&argv_opts(&["k..z".to_string()]).unwrap()).unwrap();
    assert!(matches!(
        e_kz,
        Engine::Regex {
            dot_pair: Some(_),
            ..
        }
    ));
    let chained: &[String] = &[
        "k..z+*".to_string(),
        "k..z+{0}".to_string(),
        "k..z+{0,1}".to_string(),
        "k..z+??".to_string(),
        "k..z+?{0}".to_string(),
        "k..z++*".to_string(),
        "k..z+?*".to_string(),
    ];
    for i in 0..chained.len() {
        let opts_c = argv_opts(&["-a".to_string(), "-c".to_string(), chained[i].clone()]).unwrap();
        let eng_c = Engine::new(&opts_c).unwrap();
        assert!(matches!(eng_c, Engine::Regex { dot_pair: None, .. }));
        assert_eq!(count_block(b"kab\n", &opts_c, &eng_c, None).unwrap(), 1);
    }
}

#[test]
fn dotpair_and_3_4_byte_pair_skip_simd_handle_utf_8_boundaries_fold_twins_and_repeated_needles() {
    let o_kz = argv_opts(&["-a".to_string(), "-c".to_string(), "k..z".to_string()]).unwrap();
    let e_kz = Engine::new(&o_kz).unwrap();
    let o_kzi = argv_opts(&[
        "-a".to_string(),
        "-c".to_string(),
        "-i".to_string(),
        "k..z".to_string(),
    ])
    .unwrap();
    let e_kzi = Engine::new(&o_kzi).unwrap();
    let o_zk = argv_opts(&["-a".to_string(), "-c".to_string(), "z..k".to_string()]).unwrap();
    let e_zk = Engine::new(&o_zk).unwrap();
    let o_zki = argv_opts(&[
        "-a".to_string(),
        "-c".to_string(),
        "-i".to_string(),
        "z..k".to_string(),
    ])
    .unwrap();
    let e_zki = Engine::new(&o_zki).unwrap();
    let o_szi = argv_opts(&[
        "-a".to_string(),
        "-c".to_string(),
        "-i".to_string(),
        "s..z".to_string(),
    ])
    .unwrap();
    let e_szi = Engine::new(&o_szi).unwrap();
    let o_rare = argv_opts(&["-a".to_string(), "-c".to_string(), "k[a-z]+z".to_string()]).unwrap();
    let e_rare = Engine::new(&o_rare).unwrap();
    let pads: &[usize] = &[
        0, 1, 2, 30, 31, 32, 60, 61, 62, 63, 64, 65, 124, 125, 126, 127, 128, 129, 253, 255, 256,
    ];
    for pi in 0..pads.len() {
        let pad = pads[pi];
        let mut buf = Vec::with_capacity(pad + 64);
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.push(b'k');
        buf.push(0xC3);
        buf.push(0xA9);
        buf.extend_from_slice(b"az\n");
        for _ in 0..40 {
            buf.push(b'm');
        }
        assert_eq!(count_block(&buf[..], &o_kz, &e_kz, None).unwrap(), 1);
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.extend_from_slice(b"k");
        buf.push(0xF0);
        buf.push(0x9F);
        buf.push(0x98);
        buf.push(0x80);
        buf.push(0xF0);
        buf.push(0x9F);
        buf.push(0x98);
        buf.push(0x81);
        buf.push(b'z');
        for _ in 0..40 {
            buf.push(b'm');
        }
        assert_eq!(count_block(&buf[..], &o_kz, &e_kz, None).unwrap(), 1);
        // 3 UTF-8 scalars (2 emoji + ASCII) between k and z must not match.
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.extend_from_slice(b"k");
        buf.push(0xF0);
        buf.push(0x9F);
        buf.push(0x98);
        buf.push(0x80);
        buf.push(0xF0);
        buf.push(0x9F);
        buf.push(0x98);
        buf.push(0x81);
        buf.extend_from_slice(b"az");
        assert_eq!(count_block(&buf[..], &o_kz, &e_kz, None).unwrap(), 0);
        // Invalid UTF-8 bytes between k and z must not match.
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.push(b'k');
        buf.push(0xFF);
        buf.push(0xFF);
        buf.push(b'z');
        assert_eq!(count_block(&buf[..], &o_kz, &e_kz, None).unwrap(), 0);
        // Cross-newline must not match.
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.extend_from_slice(b"ka\nbz");
        assert_eq!(count_block(&buf[..], &o_kz, &e_kz, None).unwrap(), 0);
        // Kelvin sign (U+212A) + 2 emoji + z and z + 2 emoji + Kelvin sign.
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.push(0xE2);
        buf.push(0x84);
        buf.push(0xAA);
        buf.push(0xF0);
        buf.push(0x9F);
        buf.push(0x98);
        buf.push(0x80);
        buf.push(0xF0);
        buf.push(0x9F);
        buf.push(0x98);
        buf.push(0x81);
        buf.push(b'Z');
        assert_eq!(count_block(&buf[..], &o_kzi, &e_kzi, None).unwrap(), 1);
        assert_eq!(count_block(&buf[..], &o_kz, &e_kz, None).unwrap(), 0);
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.push(b'Z');
        buf.push(0xF0);
        buf.push(0x9F);
        buf.push(0x98);
        buf.push(0x80);
        buf.push(0xF0);
        buf.push(0x9F);
        buf.push(0x98);
        buf.push(0x81);
        buf.push(0xE2);
        buf.push(0x84);
        buf.push(0xAA);
        assert_eq!(count_block(&buf[..], &o_zki, &e_zki, None).unwrap(), 1);
        assert_eq!(count_block(&buf[..], &o_zk, &e_zk, None).unwrap(), 0);
        // Forward z..k with 2-byte scalar and long s (U+017F) fold twin.
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.push(b'z');
        buf.push(0xC3);
        buf.push(0xA9);
        buf.push(b'a');
        buf.push(b'k');
        assert_eq!(count_block(&buf[..], &o_zk, &e_zk, None).unwrap(), 1);
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.push(0xC5);
        buf.push(0xBF);
        buf.extend_from_slice(b"abz");
        assert_eq!(count_block(&buf[..], &o_szi, &e_szi, None).unwrap(), 1);
        // Rarer Prefilter.Byte path (k[a-z]+z).
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.extend_from_slice(b"kabcz");
        assert_eq!(count_block(&buf[..], &o_rare, &e_rare, None).unwrap(), 1);
        // Repeated 3- and 4-byte literals under pair-skip + SIMD confirm.
        for rep3 in &[&b"aaa"[..], &b"aba"[..], &b"ok!"[..]] {
            let pr = make_lit_probe(rep3, false);
            buf.clear();
            for _ in 0..pad {
                buf.push(b'x');
            }
            buf.extend_from_slice(rep3);
            buf.push(NL);
            assert_eq!(count_literal_lines_simd(&buf[..], rep3, pr), 1);
        }
        for rep4 in &[&b"aaaa"[..], &b"abba"[..], &b"WARN"[..]] {
            let pr = make_lit_probe(rep4, false);
            buf.clear();
            for _ in 0..pad {
                buf.push(b'x');
            }
            buf.extend_from_slice(rep4);
            buf.push(NL);
            assert_eq!(count_literal_lines_simd(&buf[..], rep4, pr), 1);
        }
    }
}

#[test]
fn classpair_extraction_contiguous_ranges_and_dotpair_whole_flags() {
    assert!(is_plain_ascii_regex_byte(b'a'));
    assert!(!is_plain_ascii_regex_byte(0));
    assert!(!is_plain_ascii_regex_byte(NL));
    assert!(!is_plain_ascii_regex_byte(13));
    assert!(!is_plain_ascii_regex_byte(128));
    assert!(!is_plain_ascii_regex_byte(b'['));
    assert!(!is_plain_ascii_regex_byte(92));
    assert_eq!(byteset_contiguous_range(ByteSet256::empty()), (false, 0, 0));
    assert_eq!(
        byteset_contiguous_range(ByteSet256 {
            w0: 1,
            w1: 0,
            wide: true
        }),
        (false, 0, 0)
    );
    assert!(try_build_class_pair("", false).is_none());
    assert!(try_build_class_pair("k[a-z]", false).is_none());
    assert!(try_build_class_pair("k[]z", false).is_none());
    assert!(try_build_class_pair("^k[a-z]+z", false).is_none());
    assert!(try_build_class_pair("k[a-z]+z$", false).is_none());
    assert!(try_build_class_pair("k[a-z]?z", false).is_none());
    assert!(try_build_class_pair("k[a-z]+z", true).is_none());
    assert!(try_build_class_pair("s[0-9]+k", true).is_none());
    assert!(try_build_class_pair("k[\\n]+z", false).is_none());
    assert!(try_build_class_pair("k[\\r]+z", false).is_none());
    assert!(try_build_class_pair("k[\\x00]+z", false).is_none());
    let cp_az = match try_build_class_pair("k[a-z]+z", false) {
        Some(c) => c,
        None => {
            unreachable!();
        }
    };
    assert!(
        cp_az.min_rep == 1
            && cp_az.has_range
            && cp_az.cls_lo == b'a'
            && cp_az.cls_span == 25
            && cp_az.whole
            && cp_az.anchor_second
    );
    assert!(
        cp_allows_byte(cp_az, b'a')
            && cp_allows_byte(cp_az, b'z')
            && !cp_allows_byte(cp_az, b'A')
            && !cp_allows_byte(cp_az, 0x80)
    );
    let cp_star = match try_build_class_pair("k[0-9]*?z", false) {
        Some(c) => c,
        None => {
            unreachable!();
        }
    };
    assert!(
        cp_star.min_rep == 0
            && cp_star.has_range
            && cp_star.cls_lo == b'0'
            && cp_star.cls_span == 9
    );
    let cp_fold = match try_build_class_pair("k[a-f]+z", true) {
        Some(c) => c,
        None => {
            unreachable!();
        }
    };
    assert!(!cp_fold.has_range && cp_fold.b1_sk && !cp_fold.b2_sk && cp_fold.anchor_second);
    assert!(
        cp_allows_byte(cp_fold, b'A')
            && cp_allows_byte(cp_fold, b'f')
            && !cp_allows_byte(cp_fold, b'g')
    );
    let cp_fwd = match try_build_class_pair("z[0-9]+k", true) {
        Some(c) => c,
        None => {
            unreachable!();
        }
    };
    assert!(!cp_fwd.anchor_second && !cp_fwd.b1_sk && cp_fwd.b2_sk);
    assert!(matches!(
        try_build_dot_pair("a..e", false),
        Some(DotPair { whole: true, .. })
    ));
    assert!(matches!(
        try_build_dot_pair("xa..e", false),
        Some(DotPair { whole: false, .. })
    ));
    assert!(matches!(
        try_build_dot_pair("a..e+", false),
        Some(DotPair { whole: false, .. })
    ));
    assert!(matches!(
        try_build_dot_pair("^a..e$", false),
        Some(DotPair { whole: false, .. })
    ));
}

#[test]
fn dotpair_and_classpair_bare_helpers_guard_empty_undersized_oob_and_u64_max_inputs() {
    let empty = b"";
    let tiny = b"ab";
    let big: [u8; 80] = [65; 80];
    let big_sl = &big[..80];
    let short_sl = &big[..63];
    let umax = usize::MAX;
    assert!(!sk_twin_ends_at(empty, 0, 107));
    assert!(!sk_twin_ends_at(tiny, 2, 107));
    assert!(!sk_twin_ends_at(tiny, umax, 115));
    assert!(!sk_twin_ends_at(tiny, 1, 97));
    assert!(!sk_twin_starts_at(empty, 0, 107));
    assert!(!sk_twin_starts_at(tiny, 0, 107));
    assert!(!sk_twin_starts_at(tiny, umax, 115));
    assert!(!sk_twin_starts_at(tiny, 0, 97));
    let dp_ok = match try_build_dot_pair("a..e", false) {
        Some(d) => d,
        None => {
            unreachable!();
        }
    };
    let dp_bad0 = DotPair { dots: 0, ..dp_ok };
    let dp_bad9 = DotPair { dots: 9, ..dp_ok };
    assert!(!dot_pair_ok_back(empty, 0, dp_ok));
    assert!(!dot_pair_ok_back(tiny, 1, dp_ok));
    assert!(!dot_pair_ok_back(big_sl, umax, dp_ok));
    assert!(!dot_pair_ok_back(big_sl, 5, dp_bad0));
    assert!(!dot_pair_ok_back(big_sl, 20, dp_bad9));
    assert!(!dot_pair_ok_fwd(empty, 0, dp_ok));
    assert!(!dot_pair_ok_fwd(tiny, 0, dp_ok));
    assert!(!dot_pair_ok_fwd(big_sl, umax, dp_ok));
    assert!(!dot_pair_ok_fwd(big_sl, 0, dp_bad0));
    assert!(!dot_pair_ok_fwd(big_sl, 0, dp_bad9));
    assert_eq!(drain_dot_blk64(empty, empty, empty, 0, dp_ok, false), 0);
    assert_eq!(
        drain_dot_blk64(big_sl, short_sl, short_sl, 0, dp_ok, false),
        80
    );
    assert_eq!(
        drain_dot_blk64(big_sl, &big_sl[..70], &big_sl[..69], 0, dp_ok, false),
        80
    );
    assert_eq!(
        drain_dot_blk64(big_sl, &big_sl[..70], &big_sl[..70], umax, dp_ok, false),
        80
    );
    assert_eq!(
        drain_dot_blk64(big_sl, &big_sl[..78], &big_sl[..78], 0, dp_ok, false),
        80
    );
    assert_eq!(
        drain_dot_blk64(big_sl, &big_sl[..70], &big_sl[..70], 0, dp_bad0, false),
        80
    );
    assert_eq!(scan_dot_pair_hit(empty, 0, dp_ok), 0);
    assert_eq!(scan_dot_pair_hit(big_sl, umax, dp_ok), 80);
    assert_eq!(scan_dot_pair_hit(big_sl, 0, dp_bad9), 80);
    let cp_ok = match try_build_class_pair("k[a-z]+z", false) {
        Some(c) => c,
        None => {
            unreachable!();
        }
    };
    let cp_wide = ClassPair {
        cls: ByteSet256 {
            w0: 1,
            w1: 0,
            wide: true,
        },
        ..cp_ok
    };
    let cp_rep2 = ClassPair {
        min_rep: 2,
        ..cp_ok
    };
    assert!(try_build_class_pair("k[a-z]++z", false).is_none());
    assert!(try_build_class_pair("k[a-z]*+z", false).is_none());
    assert!(!class_pair_ok_back(empty, 0, 0, cp_ok));
    assert!(!class_pair_ok_back(tiny, 1, 0, cp_ok));
    assert!(!class_pair_ok_back(big_sl, umax, 0, cp_ok));
    assert!(!class_pair_ok_back(big_sl, 10, umax, cp_ok));
    assert!(!class_pair_ok_back(big_sl, 10, 0, cp_wide));
    assert!(!class_pair_ok_fwd(empty, 0, cp_ok).0);
    assert!(!class_pair_ok_fwd(tiny, 0, cp_ok).0);
    assert!(!class_pair_ok_fwd(big_sl, umax, cp_ok).0);
    assert!(!class_pair_ok_fwd(big_sl, 0, cp_wide).0);
    assert_eq!(next_cp_blk_range(empty, empty, 0, b'z', 0, b'a', 25), 0);
    assert_eq!(
        next_cp_blk_range(short_sl, short_sl, 0, b'z', 0, b'a', 25),
        0
    );
    assert_eq!(next_cp_blk_range(big_sl, short_sl, 3, b'z', 0, b'a', 25), 3);
    assert_eq!(
        next_cp_blk_range(big_sl, big_sl, umax, b'z', 0, b'a', 25),
        umax
    );
    assert_eq!(
        drain_cp_blk64_range(empty, empty, empty, 0, 0, 0, cp_ok).0,
        0
    );
    assert_eq!(
        drain_cp_blk64_range(big_sl, short_sl, short_sl, 0, 0, 0, cp_ok).0,
        80
    );
    assert_eq!(
        drain_cp_blk64_range(big_sl, big_sl, big_sl, 0, 1, 0, cp_ok).0,
        80
    );
    assert_eq!(
        drain_cp_blk64_range(big_sl, big_sl, big_sl, umax, 0, 0, cp_ok).0,
        80
    );
    assert_eq!(
        drain_cp_blk64_range(big_sl, big_sl, big_sl, 0, umax, umax, cp_ok).0,
        80
    );
    assert_eq!(scan_class_pair_hit(empty, 0, cp_ok), 0);
    assert_eq!(scan_class_pair_hit(tiny, 0, cp_ok), 2);
    assert_eq!(scan_class_pair_hit(big_sl, umax, cp_ok), 80);
    assert_eq!(scan_class_pair_hit(big_sl, 0, cp_wide), 80);
    assert_eq!(scan_class_pair_hit(big_sl, 0, cp_rep2), 80);
    let o_cp = argv_opts(&["-a".to_string(), "-c".to_string(), "k[a-z]+z".to_string()]).unwrap();
    let e_cp = Engine::new(&o_cp).unwrap();
    assert_eq!(count_block(b"", &o_cp, &e_cp, None).unwrap(), 0);
    assert_eq!(count_block(b"k", &o_cp, &e_cp, None).unwrap(), 0);
    assert_eq!(count_block(b"kz", &o_cp, &e_cp, None).unwrap(), 0);
    assert_eq!(count_block(b"kkaz", &o_cp, &e_cp, None).unwrap(), 1);
    assert_eq!(count_block(b"kazaz\r\n", &o_cp, &e_cp, None).unwrap(), 1);
    assert_eq!(
        count_block(b"ka\x00z\nk\x80z\n", &o_cp, &e_cp, None).unwrap(),
        0
    );
    let o_cps = argv_opts(&["-a".to_string(), "-c".to_string(), "k[0-9]*z".to_string()]).unwrap();
    let e_cps = Engine::new(&o_cps).unwrap();
    assert_eq!(
        count_block(b"kz\nk9z\nk012z", &o_cps, &e_cps, None).unwrap(),
        3
    );
    let o_cpf = argv_opts(&[
        "-a".to_string(),
        "-c".to_string(),
        "-i".to_string(),
        "k[0-9]+z".to_string(),
    ])
    .unwrap();
    let e_cpf = Engine::new(&o_cpf).unwrap();
    assert_eq!(
        count_block(b"\xe2\x84\xaa42Z\nK7z", &o_cpf, &e_cpf, None).unwrap(),
        2
    );
    let o_cp_fwd = argv_opts(&[
        "-a".to_string(),
        "-c".to_string(),
        "-i".to_string(),
        "z[0-9]+k".to_string(),
    ])
    .unwrap();
    let e_cp_fwd = Engine::new(&o_cp_fwd).unwrap();
    assert_eq!(
        count_block(b"Z42\xe2\x84\xaa\nz7K", &o_cp_fwd, &e_cp_fwd, None).unwrap(),
        2
    );
    let o_ae = argv_opts(&["-a".to_string(), "-c".to_string(), "a..e".to_string()]).unwrap();
    let e_ae = Engine::new(&o_ae).unwrap();
    // Invalid UTF-8 bytes between a and e must never match a Unicode `..`.
    assert_eq!(
        count_block(
            b"a\x80xe\na\xffxe\na\xc3xe\na\xc0\xafe\n",
            &o_ae,
            &e_ae,
            None
        )
        .unwrap(),
        0
    );
    // Valid 2-, 3-, and 4-byte UTF-8 scalars.
    assert_eq!(
        count_block(
            b"a\xc3\xa9xe\na\xe2\x82\xac\xf0\x9f\x98\x80e\na\xc3\xa9e\n",
            &o_ae,
            &e_ae,
            None
        )
        .unwrap(),
        2
    );
    // Exercise lengths 1..=66 with and without trailing newline plus -i, -v, -w, -o, -n.
    let mut buf = Vec::with_capacity(128);
    let o_inv = argv_opts(&[
        "-a".to_string(),
        "-c".to_string(),
        "-v".to_string(),
        "a..e".to_string(),
    ])
    .unwrap();
    let e_inv = Engine::new(&o_inv).unwrap();
    let o_w = argv_opts(&[
        "-a".to_string(),
        "-c".to_string(),
        "-w".to_string(),
        "k[a-z]+z".to_string(),
    ])
    .unwrap();
    let e_w = Engine::new(&o_w).unwrap();
    let o_o = argv_opts(&["-a".to_string(), "-o".to_string(), "k[a-z]+z".to_string()]).unwrap();
    let e_o = Engine::new(&o_o).unwrap();
    for pad in 0..66 {
        buf.clear();
        for _ in 0..pad {
            buf.push(b'm');
        }
        buf.extend_from_slice(b"kabz");
        assert_eq!(count_block(&buf[..], &o_cp, &e_cp, None).unwrap(), 1);
        buf.push(NL);
        assert_eq!(count_block(&buf[..], &o_cp, &e_cp, None).unwrap(), 1);
    }
    assert_eq!(
        count_block(b"abce\nnope\n", &o_inv, &e_inv, None).unwrap(),
        1
    );
    assert_eq!(count_block(b"xkazx\nkaz\n", &o_w, &e_w, None).unwrap(), 1);
    let sc_o = scan_block(b"kaz kbz\n", &o_o, &e_o, None, true).unwrap();
    assert!(sc_o.lines.len() == 1 && sc_o.lines[0].matches.len() == 2);
    let o_l = argv_opts(&["-a".to_string(), "-l".to_string(), "k[a-z]+z".to_string()]).unwrap();
    let e_l = Engine::new(&o_l).unwrap();
    assert_eq!(count_block(b"kaz\nkbz\n", &o_l, &e_l, Some(1)).unwrap(), 1);
    let o_n = argv_opts(&["-a".to_string(), "-n".to_string(), "a..e".to_string()]).unwrap();
    let e_n = Engine::new(&o_n).unwrap();
    let sc_n = scan_block(b"miss\nabce\nmiss\na12e\n", &o_n, &e_n, None, false).unwrap();
    assert!(sc_n.lines.len() == 2 && sc_n.lines[0].number == 2 && sc_n.lines[1].number == 4);
    let o_f = argv_opts(&[
        "-a".to_string(),
        "-c".to_string(),
        "-F".to_string(),
        "a..e".to_string(),
    ])
    .unwrap();
    let e_f = Engine::new(&o_f).unwrap();
    assert_eq!(count_block(b"abce\na..e\n", &o_f, &e_f, None).unwrap(), 1);
    let o_ik = argv_opts(&[
        "-a".to_string(),
        "-c".to_string(),
        "-i".to_string(),
        "i[0-9]+k".to_string(),
    ])
    .unwrap();
    let e_ik = Engine::new(&o_ik).unwrap();
    assert_eq!(
        count_block(b"I7K\ni7\xe2\x84\xaa\nI7\n", &o_ik, &e_ik, None).unwrap(),
        2
    );
    assert_eq!(count_block(b"aaee\n", &o_ae, &e_ae, None).unwrap(), 1);
}

pub fn oracle_cp_first_hit(data: &[u8], cp: ClassPair) -> usize {
    let n = data.len();
    let min_r = cp.min_rep as usize;
    if n <= min_r + 1 {
        return n;
    }
    if cp.anchor_second {
        for p2 in (min_r + 1)..n {
            if (data[p2] | cp.m2) != cp.b2 {
                continue;
            }
            let mut ok_cls = true;
            let mut j = p2;
            while j > 0 && ok_cls {
                j -= 1;
                let steps = p2 - 1 - j;
                let ch = data[j];
                if steps >= min_r {
                    if (ch | cp.m1) == cp.b1 {
                        return p2;
                    }
                    if cp.b1_sk && ch >= 128 && sk_twin_ends_at(data, j, cp.b1) {
                        return p2;
                    }
                }
                if !cp_allows_byte(cp, ch) {
                    ok_cls = false;
                }
            }
        }
        return n;
    }
    let end_ex = n - min_r - 1;
    for p1 in 0..end_ex {
        if (data[p1] | cp.m1) != cp.b1 {
            continue;
        }
        let mut ok_cls = true;
        let mut j = p1 + 1;
        while j < n && ok_cls {
            let steps = j - p1 - 1;
            let ch = data[j];
            if steps >= min_r {
                if (ch | cp.m2) == cp.b2 {
                    return p1;
                }
                if cp.b2_sk && ch >= 128 && sk_twin_starts_at(data, j, cp.b2) {
                    return p1;
                }
            }
            if !cp_allows_byte(cp, ch) {
                ok_cls = false;
            }
            j += 1;
        }
    }
    n
}

pub fn cp_oracle_matches_buf(s: &[u8], cp: ClassPair, scratch: &mut Vec<u8>) -> bool {
    if scan_class_pair_hit(s, 0, cp) != oracle_cp_first_hit(s, cp) {
        return false;
    }
    // Straddle the 64-byte SIMD block boundary and follow with a full tail block.
    scratch.clear();
    for _ in 0..61 {
        scratch.push(b'!');
    }
    scratch.extend_from_slice(s);
    for _ in 0..64 {
        scratch.push(b'!');
    }
    scan_class_pair_hit(&scratch[..], 0, cp) == oracle_cp_first_hit(&scratch[..], cp)
}

pub fn check_cp_oracle_buf(s: &[u8], cp: ClassPair, scratch: &mut Vec<u8>) {
    assert!(cp_oracle_matches_buf(s, cp, scratch));
}

#[test]
fn classpair_monotonic_rejection_matches_brute_force_oracle_and_stays_linear_on_1_mib_all_z() {
    let mut scratch = Vec::with_capacity(192);
    let mut raw = Vec::with_capacity(32);
    let pats_ascii: &[String] = &[
        "k[a-z]+z".to_string(),
        "k[a-z]*z".to_string(),
        "z[a-z]+a".to_string(),
        "z[a-z]*a".to_string(),
        "z[a-z]+z".to_string(),
        "z[a-z]*z".to_string(),
        "z[a-y]+a".to_string(),
        "z[a-y]*a".to_string(),
    ];
    let alph4: [u8; 4] = *b"kza!";
    for pi in 0..pats_ascii.len() {
        let cp = match try_build_class_pair(&pats_ascii[pi], false) {
            Some(c) => c,
            None => {
                unreachable!();
            }
        };
        let mut total: usize = 1;
        for slen in 0..7 {
            for code in 0..total {
                raw.clear();
                let mut v = code;
                for _ in 0..slen {
                    raw.push(alph4[v & 3]);
                    v >>= 2;
                }
                check_cp_oracle_buf(&raw[..], cp, &mut scratch);
            }
            total *= 4;
        }
        // Long anchor run preceding a boundary suffix to hit floor/fail_j skipping across 64B blocks.
        scratch.clear();
        for _ in 0..200 {
            scratch.push(b'z');
        }
        scratch.extend_from_slice(b"ka!zzka!kzz!z!zza!k!z");
        assert_eq!(
            scan_class_pair_hit(&scratch[..], 0, cp),
            oracle_cp_first_hit(&scratch[..], cp)
        );
    }
    // Folded patterns whose anchor lies inside `cls` with U+212A (K) / U+017F (s) fold twins.
    let pats_fold: &[String] = &[
        "k[a-f]+f".to_string(),
        "k[a-f]*f".to_string(),
        "f[a-f]+k".to_string(),
        "f[a-f]*k".to_string(),
        "s[a-f]+f".to_string(),
        "f[a-f]+s".to_string(),
    ];
    let alph_k: [u8; 9] = [b'k', b'f', b'a', b'!', 0xC5, 0xBF, 0xE2, 0x84, 0xAA];
    let alph_s: [u8; 9] = [b's', b'f', b'a', b'!', 0xC5, 0xBF, 0xE2, 0x84, 0xAA];
    for pi in 0..pats_fold.len() {
        let cp = match try_build_class_pair(&pats_fold[pi], true) {
            Some(c) => c,
            None => {
                unreachable!();
            }
        };
        let use_s = pi >= 4;
        for slen in 0..5 {
            let mut total: usize = 1;
            for _ in 0..slen {
                total *= 9;
            }
            for code in 0..total {
                raw.clear();
                let mut v = code;
                for _ in 0..slen {
                    let idx = v % 9;
                    v /= 9;
                    raw.push(if use_s { alph_s[idx] } else { alph_k[idx] });
                }
                assert_eq!(
                    scan_class_pair_hit(&raw[..], 0, cp),
                    oracle_cp_first_hit(&raw[..], cp)
                );
            }
        }
        // Deterministic pseudo-random strings of lengths 5..=20 including valid/broken UTF-8 twins.
        let pat = &pats_fold[pi];
        property(
            "hgrep_class_pair_fold",
            0x9E37_79B9_7F4A_7C15 ^ pi,
            2048,
            |t| {
                let slen = t.uint_span(5, 20);
                raw.clear();
                for _ in 0..slen {
                    let idx = t.pick(9);
                    raw.push(if use_s { alph_s[idx] } else { alph_k[idx] });
                }
                t.show("pat", &format!("{:?}", pat));
                t.show("len", &format!("{:?}", slen));
                cp_oracle_matches_buf(&raw[..], cp, &mut scratch)
            },
        );
    }
    // Direct 1 MiB all-'z' non-matching scans must return `n` in linear time (no O(N^2) hang).
    let mut meg = Vec::with_capacity(1_048_576);
    for _ in 0..1_048_576 {
        meg.push(b'z');
    }
    let meg_sl = &meg[..];
    let lin_pats: &[String] = &[
        "k[a-z]+z".to_string(),
        "k[a-z]*z".to_string(),
        "z[a-z]+a".to_string(),
        "z[a-z]*a".to_string(),
    ];
    for pi in 0..lin_pats.len() {
        let cp = match try_build_class_pair(&lin_pats[pi], false) {
            Some(c) => c,
            None => {
                unreachable!();
            }
        };
        assert_eq!(scan_class_pair_hit(meg_sl, 0, cp), 1_048_576);
    }
    let cp_fa = match try_build_class_pair("z[a-z]+a", false) {
        Some(c) => c,
        None => {
            unreachable!();
        }
    };
    assert!(!cp_fa.anchor_second);
}

pub fn count_lit_matches_needles(
    t: &mut Tape,
    sl: &[u8],
    needles: &[String],
    bad_pr: LitScanProbe,
) -> bool {
    for ni in 0..needles.len() {
        let nd_v = needles[ni].as_bytes().to_vec();
        let nd = &nd_v[..];
        let want = ref_count_lines_naive(sl, nd);
        let got = count_literal_lines_simd(sl, nd, make_lit_probe(nd, false));
        let got_bad = count_literal_lines_simd(sl, nd, bad_pr);
        if got != want || got_bad != want {
            t.show("needle", &format!("{:?}", needles[ni]));
            t.show("want", &format!("{:?}", want));
            t.show("got", &format!("{:?}", got));
            t.show("got_bad", &format!("{:?}", got_bad));
            return false;
        }
    }
    true
}

pub fn count_lit_fold_matches_needles(
    t: &mut Tape,
    rsl: &[u8],
    lsl: &[u8],
    needles: &[String],
    bad_pr: LitScanProbe,
) -> bool {
    for ni in 0..needles.len() {
        let nd_v = needles[ni].as_bytes().to_vec();
        let nd = &nd_v[..];
        let want = ref_count_lines_naive(lsl, nd);
        let got = count_lit_fold_lines_simd(rsl, nd, make_lit_probe(nd, true));
        let got_bad = count_lit_fold_lines_simd(rsl, nd, bad_pr);
        if got != want || got_bad != want {
            t.show("needle", &format!("{:?}", needles[ni]));
            t.show("want", &format!("{:?}", want));
            t.show("got", &format!("{:?}", got));
            t.show("got_bad", &format!("{:?}", got_bad));
            return false;
        }
    }
    true
}

#[test]
fn w4_count_literal_lines_simd_tiers_rare_byte_prefix_bailout_and_direct_guards() {
    let empty = b"";
    let bad_pr = LitScanProbe {
        has_pair: true,
        k1: 99,
        k2: 99,
        c1: 0,
        m1: 0,
        c2: 0,
        m2: 0,
    };
    let umax = usize::MAX;
    // Direct upfront guards on every tier helper.
    assert_eq!(count_literal_lines_simd(empty, empty, bad_pr), 0);
    assert_eq!(count_literal_lines_simd(b"abc", empty, bad_pr), 0);
    assert_eq!(count_literal_lines_simd(b"ab", b"abcd", bad_pr), 0);
    assert_eq!(count_lit_tail(empty, b"a", 0, 0, 0), 0);
    assert_eq!(count_lit_tail(b"abc", empty, 0, 3, 0), 0);
    assert_eq!(count_lit_tail(b"ab", b"abcd", 0, umax, 1), 0);
    assert_eq!(count_lit_tail(b"aaa", b"a", 99, umax, 0), 0);
    let (rc0, ra0) = count_lit_rare_prefix(empty, b"!", 0, b'!');
    assert!(rc0 == 0 && ra0 == 0);
    let (rc1, ra1) = count_lit_rare_prefix(b"short!", b"!", 0, b'!');
    assert!(rc1 == 0 && ra1 == 0);
    let (rc2, ra2) = count_lit_rare_prefix(b"abc", b"abc", 3, b'c');
    assert!(rc2 == 0 && ra2 == 0);
    let (rc3, ra3) = count_lit_rare_prefix(b"abc", b"abc", 0, b'x');
    assert!(rc3 == 0 && ra3 == 0);
    let (rc4, ra4) = count_lit_rare_prefix(b"a\nb", b"a\nb", 1, b'\n');
    assert!(rc4 == 0 && ra4 == 0);
    assert_eq!(count_lit_m1(empty, b"a", b'a'), 0);
    assert_eq!(count_lit_m1(b"ab", b"ab", b'a'), 0);
    assert_eq!(count_lit_m1(b"aaaa", b"a", b'b'), 0);
    assert_eq!(count_lit_m2(b"a", b"ab"), 0);
    assert_eq!(count_lit_m2(b"abc", b"abc"), 0);
    assert_eq!(count_lit_m3(b"ab", b"abc", 0, 1), 0);
    assert_eq!(count_lit_m3(b"abc", b"abc", 1, 1), 0);
    assert_eq!(count_lit_m3(b"abc", b"abc", 3, 0), 0);
    assert_eq!(count_lit_m4(b"abc", b"abcd", 0, 1), 0);
    assert_eq!(count_lit_m4(b"abcd", b"abcd", 2, 2), 0);
    assert_eq!(count_lit_m4(b"abcd", b"abcd", 0, 4), 0);
    assert_eq!(count_lit_pair_u32(b"abc", b"abc", 0, 1), 0);
    assert_eq!(count_lit_pair_u32(b"123456789", b"123456789", 0, 1), 0);
    assert_eq!(count_lit_pair_u32(b"abcde", b"abcde", 5, 0), 0);
    assert_eq!(count_lit_pair_u64(b"1234567", b"1234567", 0, 1), 0);
    assert_eq!(
        count_lit_pair_u64(b"0123456789abcdefg", b"0123456789abcdefg", 0, 1),
        0
    );
    assert_eq!(count_lit_pair_u64(b"0123456789", b"0123456789", 0, 10), 0);
    assert_eq!(count_lit_pair_long(b"a", b"a", 0, 0), 0);
    assert_eq!(count_lit_pair_long(b"ab", b"abcd", 0, 1), 0);
    assert_eq!(count_lit_pair_long(b"abcd", b"abcd", 4, 0), 0);
    // Direct-call short-needle guard on count_lit_pair_long (m = 2, 3, 7) with starts >= 64 and
    // >= 128 and matching candidates inside the SIMD blocks, plus positive control m = 8.
    let mut lhay = Vec::with_capacity(200);
    for _ in 0..16 {
        lhay.push(b'.');
    }
    lhay.extend_from_slice(b"abcdefgh");
    for _ in 0..20 {
        lhay.push(b'.');
    }
    lhay.extend_from_slice(b"abcdefgh\n");
    for _ in 0..80 {
        lhay.push(b'.');
    }
    lhay.extend_from_slice(b"abcdefgh\n");
    for _ in 0..64 {
        lhay.push(b'.');
    }
    let lsl = &lhay[..];
    let lsl64 = &lsl[..76];
    assert_eq!(count_lit_pair_long(lsl64, b"ab", 0, 1), 0);
    assert_eq!(count_lit_pair_long(lsl64, b"abc", 0, 2), 0);
    assert_eq!(count_lit_pair_long(lsl64, b"abcdefg", 0, 6), 0);
    assert_eq!(count_lit_pair_long(lsl, b"ab", 0, 1), 0);
    assert_eq!(count_lit_pair_long(lsl, b"abc", 0, 2), 0);
    assert_eq!(count_lit_pair_long(lsl, b"abcdefg", 0, 6), 0);
    assert_eq!(count_lit_pair_long(lsl64, b"abcdefgh", 0, 7), 1);
    assert_eq!(count_lit_pair_long(lsl, b"abcdefgh", 0, 7), 2);
    // Sparse rare-byte prefix completes entire 4096-byte buffer (no bailout).
    let mut sparse = Vec::with_capacity(4096);
    for i in 0..4096 {
        if i == 500 || i == 2500 {
            sparse.push(b'!');
        } else if i % 97 == 96 {
            sparse.push(b'\n');
        } else {
            sparse.push(b'a');
        }
    }
    let (sc, sa) = count_lit_rare_prefix(&sparse[..], b"!", 0, b'!');
    assert!(sc == 2 && sa == 4096);
    assert_eq!(
        count_literal_lines_simd(&sparse[..], b"!", make_lit_probe(b"!", false)),
        2
    );
    // Dense rare-byte prefix bails out early (done_at < starts) and matches oracle with SIMD tail.
    let mut dense = Vec::with_capacity(4096);
    for i in 0..4096 {
        if i % 64 == 10 || i % 64 == 20 {
            dense.extend_from_slice(b"ok!");
        } else if i % 64 == 30 {
            dense.extend_from_slice(b"no!");
        } else if i % 64 == 63 {
            dense.push(b'\n');
        } else {
            dense.push(b'e');
        }
    }
    let (dc, da) = count_lit_rare_prefix(&dense[..], b"ok!", 2, b'!');
    assert!(da < dense.len() - 2 && dc > 0);
    let d_sl = &dense[..];
    assert_eq!(
        count_literal_lines_simd(d_sl, b"ok!", make_lit_probe(b"ok!", false)),
        ref_count_lines_naive(d_sl, b"ok!")
    );
    // All length tiers (1, 2, 3, 4, 5, 8, 10, 16, 20) across boundary sizes and bad probe fallback.
    let needles: &[String] = &[
        "!".to_string(),
        "z".to_string(),
        "ok".to_string(),
        "ok!".to_string(),
        "WARN".to_string(),
        "this".to_string(),
        "alpha".to_string(),
        "01234567".to_string(),
        "dictionary".to_string(),
        "0123456789abcdef".to_string(),
        "abcdefghijklmnopqrst".to_string(),
    ];
    let sizes: &[usize] = &[
        0, 1, 2, 3, 4, 16, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 513, 1025,
    ];
    let mut buf = Vec::new();
    for si in 0..sizes.len() {
        let target = sizes[si];
        property(
            "hgrep_count_lit_lines_simd",
            0x9e37_79b9_7f4a_7c15 ^ si,
            4,
            |t| {
                buf.clear();
                while buf.len() < target {
                    let r = t.pick(16);
                    if r == 0 {
                        buf.push(b'\n');
                    } else if r == 1 && target >= 4 {
                        buf.extend_from_slice(b"ok!WARNthis!z");
                    } else if r == 2 && target >= 16 {
                        buf.extend_from_slice(b"dictionary0123456789abcdefghijklmnopqrst");
                    } else if r == 3 {
                        buf.extend_from_slice(b"alpha01234567");
                    } else {
                        buf.push(b'a' + t.pick(26) as u8);
                    }
                }
                t.show("target", &format!("{:?}", target));
                count_lit_matches_needles(t, &buf[..target], needles, bad_pr)
            },
        );
    }
    // Multiple matches spanning 64B and 128B boundaries on a single line count once; no trailing NL works.
    let mut one = Vec::new();
    for _ in 0..40 {
        one.extend_from_slice(b"WARN....");
    }
    assert_eq!(
        count_literal_lines_simd(&one[..], b"WARN", make_lit_probe(b"WARN", false)),
        1
    );
    let no_nl = b"xxxxWARN";
    assert_eq!(
        count_literal_lines_simd(no_nl, b"WARN", make_lit_probe(b"WARN", false)),
        1
    );
}

#[test]
fn w5_count_byte_avx2_find_fold_with_probe_bound_and_count_lit_fold_lines_simd_parity() {
    // count_byte_avx2 across 8192B threshold and 255*256=65280B accumulator flush boundary.
    let cb_sizes: &[usize] = &[
        0, 1, 255, 256, 8191, 8192, 8193, 65279, 65280, 65281, 131072,
    ];
    let mut all_nl = Vec::with_capacity(131072);
    let mut mix = Vec::with_capacity(131072);
    for i in 0..131072 {
        all_nl.push(b'\n');
        mix.push(if i % 37 == 11 || i % 256 == 255 {
            b'\n'
        } else {
            b'a'
        });
    }
    let av = &all_nl[..];
    let mv = &mix[..];
    for si in 0..cb_sizes.len() {
        let k = cb_sizes[si];
        assert_eq!(count_byte_avx2(&av[..k], b'\n'), k);
        assert_eq!(
            count_byte_avx2(&mv[..k], b'\n'),
            bytes::count_byte(&mv[..k], b'\n')
        );
    }
    // find_fold_with_probe (!has_pair) must never scan or return past `to`.
    let bounded = b"aaaaaaaXbbbb";
    let single_pr = make_lit_probe(b"x", true);
    assert_eq!(find_fold_with_probe(bounded, 0, 7, b"x", single_pr), 7);
    assert_eq!(find_fold_with_probe(bounded, 0, 8, b"x", single_pr), 7);
    // count_lit_fold_lines_simd across length tiers, mixed case, boundary sizes, and bad probe.
    let bad_pr = LitScanProbe {
        has_pair: true,
        k1: 99,
        k2: 99,
        c1: 0,
        m1: 0,
        c2: 0,
        m2: 0,
    };
    let needles: &[String] = &[
        "!".to_string(),
        "z".to_string(),
        "x".to_string(),
        "ok".to_string(),
        "ok!".to_string(),
        "warn".to_string(),
        "this".to_string(),
        "alpha".to_string(),
        "handled".to_string(),
        "01234567".to_string(),
        "dictionary".to_string(),
        "0123456789abcdef".to_string(),
    ];
    let sizes: &[usize] = &[
        0, 1, 2, 3, 4, 31, 32, 63, 64, 65, 127, 128, 129, 255, 256, 257, 513, 1025,
    ];
    let mut raw = Vec::new();
    let mut low = Vec::new();
    for si in 0..sizes.len() {
        let target = sizes[si];
        property(
            "hgrep_count_lit_fold_lines_simd",
            0x517c_c1b7_2722_0a95 ^ si,
            4,
            |t| {
                raw.clear();
                low.clear();
                while raw.len() < target {
                    let r = t.pick(16);
                    let chunk = if r == 0 {
                        &b"\n"[..]
                    } else if r == 1 && target >= 4 {
                        &b"Ok!wArNThIs!Z"[..]
                    } else if r == 2 && target >= 16 {
                        &b"DiCtIoNaRy0123456789AbCdEf"[..]
                    } else if r == 3 {
                        &b"AlPhA HaNdLeD"[..]
                    } else if t.bool() {
                        &b"X"[..]
                    } else {
                        &b"e"[..]
                    };
                    for ci in 0..chunk.len() {
                        if raw.len() < target {
                            let b = chunk[ci];
                            raw.push(b);
                            low.push(ascii_lower(b));
                        }
                    }
                }
                t.show("target", &format!("{:?}", target));
                count_lit_fold_matches_needles(t, &raw[..target], &low[..target], needles, bad_pr)
            },
        );
    }
    // Multiple folded matches spanning 64B/128B boundaries on one line count once; no trailing NL.
    let mut one = Vec::new();
    for _ in 0..40 {
        one.extend_from_slice(b"hAnDlEd.");
    }
    assert_eq!(
        count_lit_fold_lines_simd(&one[..], b"handled", make_lit_probe(b"handled", true)),
        1
    );
    assert_eq!(
        count_lit_fold_lines_simd(b"xxxxWaRn", b"warn", make_lit_probe(b"warn", true)),
        1
    );
    // Sparse and dense rare-byte fold prefix both match exact oracle.
    let mut dense = Vec::with_capacity(4096);
    let mut dlow = Vec::with_capacity(4096);
    for i in 0..4096 {
        let ch = if i % 64 == 10 {
            &b"wArN"[..]
        } else if i % 64 == 24 {
            &b"WaRn"[..]
        } else if i % 64 == 40 {
            &b"ward"[..]
        } else if i % 64 == 63 {
            &b"\n"[..]
        } else {
            &b"a"[..]
        };
        for ci in 0..ch.len() {
            dense.push(ch[ci]);
            dlow.push(ascii_lower(ch[ci]));
        }
    }
    let (dc, da) = count_lit_fold_rare_prefix(&dense[..], b"warn", 0, b'w', 32);
    assert!(da < dense.len() - 3 && dc > 0);
    assert_eq!(
        count_lit_fold_lines_simd(&dense[..], b"warn", make_lit_probe(b"warn", true)),
        ref_count_lines_naive(&dlow[..], b"warn")
    );
    // Mapped-line speculative scan must not leak wrong line numbers or raw binary on PCRE2 error.
    {
        let dir = os::temp_dir("/tmp", "b2_hgrep_w5_pcre").unwrap();
        let _later = Defer(|| {
            let _ = os::remove_all(&dir);
        });
        let o_ln = argv_opts(&[
            "--mmap".to_string(),
            "-j1".to_string(),
            "-I".to_string(),
            "-n".to_string(),
            "-P".to_string(),
            "((a+)+)b\\1".to_string(),
        ])
        .unwrap();
        let o_tx = argv_opts(&[
            "--mmap".to_string(),
            "-j1".to_string(),
            "-I".to_string(),
            "-a".to_string(),
            "-n".to_string(),
            "-P".to_string(),
            "((a+)+)b\\1".to_string(),
        ])
        .unwrap();
        let e_ln = Engine::new(&o_ln).unwrap();
        let e_tx = Engine::new(&o_tx).unwrap();
        let mut evil = Vec::with_capacity(43);
        for _ in 0..40 {
            evil.push(b'a');
        }
        evil.extend_from_slice(b"!b\n");
        let ev = &evil[..];
        // 0: match before error -> relined 131073:aabaa; 1: NUL on matching line -> dropped (kept under -a);
        // 2: NUL after error line in same chunk -> dropped; 3: NUL with no match before error -> dropped.
        for kind in 0..4 {
            let p = format!("{dir}/c{kind}.bin");
            let mut buf = Vec::with_capacity(HUGE + 64);
            for _ in 0..131_072 {
                buf.extend_from_slice(b"x\n");
            }
            if kind == 1 {
                buf.extend_from_slice(b"aabaa\x00\n");
            } else if kind == 3 {
                buf.extend_from_slice(b"z\x00\n");
            } else {
                buf.extend_from_slice(b"aabaa\n");
            }
            buf.extend_from_slice(ev);
            if kind == 2 {
                buf.extend_from_slice(b"z\x00\n");
            }
            while buf.len() < HUGE {
                buf.extend_from_slice(b"x\n");
            }
            {
                let wf = sys::Fs::open(&p, sys::OpenHow::Truncate).unwrap();

                sys::Fs::write_all(&wf, &buf[..]).unwrap();
            }
            let fd = os::open(&p, os::O_RDONLY, 0).unwrap();

            let mut carry = Vec::new();
            let mut sink = Vec::new();
            sink.extend_from_slice(b"pre\n");
            let mut ctx = Ctx::new(0, 0);
            let pv = p.as_bytes().to_vec();
            let code = match (|| -> Result<i32, SearchError> {
                let _ = try_search_huge_mapped_lines(
                    &pv[..],
                    &o_ln,
                    &e_ln,
                    &fd,
                    buf.len(),
                    PathOrigin::Explicit,
                    &mut carry,
                    &mut sink,
                    &mut ctx,
                    &make_paint(&pv[..], &o_ln, false, file_shape(&o_ln)),
                    file_shape(&o_ln),
                    SinkMode::Buffer,
                )?;
                Ok(0)
            })() {
                Ok(v) => v,
                Err(SearchError::Errno(os::Errno { code: c })) => c,
                Err(e) => panic!("{e:?}"),
            };
            assert_eq!(code, ERR_PCRE_MATCH_LIMIT);
            let want = if kind == 0 {
                &b"pre\n131073:aabaa\n"[..]
            } else {
                &b"pre\n"[..]
            };
            assert!(&sink[..] == want);
            if kind == 1 {
                carry.clear();
                sink.clear();
                sink.extend_from_slice(b"pre\n");
                let tcode = match (|| -> Result<i32, SearchError> {
                    let _ = try_search_huge_mapped_lines(
                        &pv[..],
                        &o_tx,
                        &e_tx,
                        &fd,
                        buf.len(),
                        PathOrigin::Explicit,
                        &mut carry,
                        &mut sink,
                        &mut ctx,
                        &make_paint(&pv[..], &o_tx, false, file_shape(&o_tx)),
                        file_shape(&o_tx),
                        SinkMode::Buffer,
                    )?;
                    Ok(0)
                })() {
                    Ok(v) => v,
                    Err(SearchError::Errno(os::Errno { code: c })) => c,
                    Err(e) => panic!("{e:?}"),
                };
                assert_eq!(tcode, ERR_PCRE_MATCH_LIMIT);
                assert!(&sink[..] == b"pre\n131073:aabaa\x00\n");
            }
        }
    };
}
