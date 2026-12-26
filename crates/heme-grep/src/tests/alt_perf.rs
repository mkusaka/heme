//! Focused tests for w7 `bgrep` optimizations: `push_u64_sep_direct` / `push_u64_direct`,
//! 2/3/4/5/8-needle alternation parity (including 3-byte `quad_teddy3` seams and `best_quad_trigram_col`),
//! and bounded `par_pread_file` stripe buffer recycling (`PreadBufPool` and multi-stripe runs).
use super::*;

pub fn w7_bytes(xs: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(xs.len());
    for i in 0..xs.len() {
        v.push(xs[i]);
    }
    v
}

pub fn w7_naive_alt_all(
    data: &[u8],
    needles: &[Vec<u8>],
    fold: bool,
    word: bool,
) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut p: usize = 0;
    while p < data.len() {
        let mut matched = false;
        for i in 0..needles.len() {
            let h = &needles[i][..];
            if h.is_empty() || p + h.len() > data.len() {
                continue;
            }
            let eq = if fold {
                fold_holds(data, p, h)
            } else {
                lit_holds(data, p, h)
            };
            if eq && (!word || word_ok(data, p, p + h.len())) {
                out.push((p, p + h.len()));
                p += h.len();
                matched = true;
                break;
            }
        }
        if !matched {
            p += 1;
        }
    }
    out
}

pub fn w7_plan_alt_all(data: &[u8], plan: &AltPlan, fold: bool, word: bool) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut p: usize = 0;
    let mut mode: u8 = 0;
    let mut fp: usize = 0;
    let flags = MatchFlags {
        fold,
        word,
        spans: true,
        crlf: false,
        pike_spans: false,
        ascii_fold: false,
        anchor_hit: usize::MAX,
    };
    let mut sink = CollectSink::new();
    drive_alternation_plan(data, plan, flags, None, &mut sink);
    // Verify `alt_next_dispatch` non-overlapping spans against `CollectSink` matched line count and naive.
    while p < data.len() {
        let found: Option<Submatch> = if plan.each {
            let mut cached = vec![NO_POS; plan.needles.len()];
            alt_next_each(data, p, &plan.needles, &mut cached, fold, word)
        } else {
            alt_next_dispatch(data, p, plan, word, &mut mode, &mut fp)
        };
        match found {
            None => {
                break;
            }
            Some(sm) => {
                out.push((sm.start, sm.end));
                p = sm.end;
            }
        }
    }
    let mut cs = CountSink { count: 0 };
    drive_alternation_plan(
        data,
        plan,
        MatchFlags {
            fold,
            word,
            spans: false,
            crlf: false,
            pike_spans: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
        &mut cs,
    );
    assert_eq!(cs.count, sink.lines.len());
    w7_assert_spans_eq(&w7_collect_sink_spans(&sink), &out);
    out
}

pub fn w7_collect_sink_spans(sink: &CollectSink) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for ln in &sink.lines {
        for m in &ln.matches {
            out.push((ln.start + m.start, ln.start + m.end));
        }
    }
    out
}

pub fn w7_assert_spans_eq(got: &[(usize, usize)], want: &[(usize, usize)]) {
    assert_eq!(got.len(), want.len());
    for i in 0..want.len() {
        assert!(got[i].0 == want[i].0 && got[i].1 == want[i].1);
    }
}

pub fn w7_check_alt_lines_parity(data: &[u8], needles: &[Vec<u8>], fold: bool, word: bool) {
    let plan = AltPlan::build(needles, fold);
    let want = w7_naive_alt_all(data, needles, fold, word);
    let got = w7_plan_alt_all(data, &plan, fold, word);
    w7_assert_spans_eq(&got, &want);
    // Count distinct lines holding at least one match in `want`.
    let mut want_lines: usize = 0;
    let mut last_nl = usize::MAX;
    for i in 0..want.len() {
        let s = want[i].0;
        let lb: usize = if s == 0 { 0 } else { line_begin(data, s) };
        if lb != last_nl {
            want_lines += 1;
            last_nl = lb;
        }
    }
    let mut cs = CountSink { count: 0 };
    drive_alternation_plan(
        data,
        &plan,
        MatchFlags {
            fold,
            word,
            spans: false,
            crlf: false,
            pike_spans: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
        &mut cs,
    );
    assert_eq!(cs.count, want_lines);
}

pub fn w7_huge_search(
    path: &str,
    args: &[String],
    threads: usize,
) -> Result<(FileHit, Vec<u8>), Failure> {
    let mut opts = t_opts(args)?;
    opts.threads = threads;
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let shape = file_shape(&opts);
    let mut carry = Vec::new();
    let load = read_lean(path.as_bytes(), &mut carry, ReadPolicy::default());
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let paint = make_paint(path.as_bytes(), &opts, color, shape);
    match load {
        Load::Huge { fd, size } => {
            let hit = search_huge(
                path.as_bytes(),
                &opts,
                &e,
                fd,
                size,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                shape,
                SinkMode::Buffer,
            )?;
            Ok((hit, sink))
        }
        Load::HugeBom { fd, .. } => {
            os::close_quiet(fd);
            Err(NotFound {}.into())
        }
        Load::Binary { .. } | Load::Whole | Load::Failed { .. } => Err(NotFound {}.into()),
    }
}

pub fn w7_bytes_eq(a: &[u8], b: &[u8]) -> bool {
    a[..] == b[..]
}

#[test]
fn w7_push_u64_sep_direct_and_push_u64_direct_cover_boundaries_prefixes_and_spare_caps() {
    let vals: &[usize] = &[
        0,
        1,
        9,
        10,
        99,
        100,
        9_999_999,
        10_000_000,
        99_999_999,
        100_000_000,
        1_234_567_890,
        usize::MAX,
    ];
    let seps: &[u8] = &[b":"[0], b"-"[0], 0, b"\t"[0]];
    for vi in 0..vals.len() {
        let x = vals[vi];
        let mut expected = Vec::new();
        push_u64(&mut expected, x);
        // Without separator (both helpers), across tiny initial capacities exercising growth and truncate.
        for cap in 0..=12 {
            let mut a = Vec::with_capacity(cap);
            a.extend_from_slice(b"pre|");
            push_u64_sep_direct(&mut a, x, b":"[0], false);
            let mut b = Vec::with_capacity(cap);
            b.extend_from_slice(b"pre|");
            push_u64_direct(&mut b, x);
            let mut want = Vec::new();
            want.extend_from_slice(b"pre|");
            want.extend_from_slice(&expected[..]);
            assert!(w7_bytes_eq(&a, &want));
            assert!(w7_bytes_eq(&b, &want));
        }
        // With single-byte separator including NUL.
        for si in 0..seps.len() {
            let sep = seps[si];
            let mut got = Vec::new();
            got.push(b"["[0]);
            push_u64_sep_direct(&mut got, x, sep, true);
            let mut want = Vec::new();
            want.push(b"["[0]);
            want.extend_from_slice(&expected[..]);
            want.push(sep);
            assert!(w7_bytes_eq(&got, &want));
        }
    }
    // Single-file human emission with and without -n and with/without trailing newline.
    let opts_n = t_opts(&["-H".to_string(), "-n".to_string(), "hit".to_string()]).unwrap();
    let eng_n = Engine::new(&opts_n).unwrap();
    let (hn, on) = scan_human_block(
        b"no\nhit1\nno\nhit2",
        b"f",
        10,
        &opts_n,
        &eng_n,
        None,
        Vec::new(),
    )
    .unwrap();
    assert!(hn.matched_lines == 2 && &on[..] == b"f:11:hit1\nf:13:hit2\n");
    let opts_p = t_opts(&["-I".to_string(), "-N".to_string(), "hit".to_string()]).unwrap();
    let eng_p = Engine::new(&opts_p).unwrap();
    let (hp, op) = scan_human_block(
        b"no\nhit1\nhit2",
        b"f",
        1,
        &opts_p,
        &eng_p,
        Some(1),
        Vec::new(),
    )
    .unwrap();
    assert!(hp.matched_lines == 1 && &op[..] == b"hit1\n");
}

#[test]
fn w7_alternation_parity_for_2_3_4_5_8_needles_short_haystacks_simd_seams_i_w_overlaps_non_ascii() {
    let sets: Vec<Vec<Vec<u8>>> = vec![
        vec![w7_bytes(b"fn "), w7_bytes(b"struct ")],
        vec![w7_bytes(b"fn "), w7_bytes(b"struct "), w7_bytes(b"enum ")],
        vec![
            w7_bytes(b"fn "),
            w7_bytes(b"type "),
            w7_bytes(b"struct "),
            w7_bytes(b"enum "),
        ],
        vec![
            w7_bytes(b"if "),
            w7_bytes(b"for "),
            w7_bytes(b"while "),
            w7_bytes(b"match "),
        ],
        vec![
            w7_bytes(b"const "),
            w7_bytes(b"static "),
            w7_bytes(b"pub "),
            w7_bytes(b"priv "),
        ],
        vec![
            w7_bytes(b"if"),
            w7_bytes(b"fn"),
            w7_bytes(b"do"),
            w7_bytes(b"in"),
        ],
        vec![
            w7_bytes(b"foo"),
            w7_bytes(b"foobar"),
            w7_bytes(b"baz"),
            w7_bytes(b"qux"),
        ],
        vec![
            w7_bytes(b"fn "),
            w7_bytes(b"fn "),
            w7_bytes(b"type "),
            w7_bytes(b"type "),
        ],
        vec![
            w7_bytes(b"std_aaa"),
            w7_bytes(b"std_bbb"),
            w7_bytes(b"std_ccc"),
            w7_bytes(b"std_ddd"),
        ],
        vec![
            w7_bytes(b""),
            w7_bytes(b"fn "),
            w7_bytes(b"type "),
            w7_bytes(b"struct "),
            w7_bytes(b"enum "),
        ],
        vec![
            w7_bytes(b"fn "),
            w7_bytes(b"type "),
            w7_bytes(b"struct "),
            w7_bytes(b"enum "),
            w7_bytes(b"trait "),
        ],
        vec![
            w7_bytes(b"fn "),
            w7_bytes(b"type "),
            w7_bytes(b"struct "),
            w7_bytes(b"enum "),
            w7_bytes(b"trait "),
            w7_bytes(b"impl "),
            w7_bytes(b"const "),
            w7_bytes(b"let "),
        ],
    ];
    // Shared prefix picks trigram offset > 0.
    assert!(best_quad_trigram_col(b"std_aaa", b"std_bbb", b"std_ccc", b"std_ddd", 7) > 0);
    // Rich haystack containing near-misses (`str`, `typ`, `enu`, `fn_`), matches, and upper-case.
    let base_hay = b"str typ enu fn_ FN type struct enum foobar baz std_ccc xif for while match const pub priv trait impl let do in\n";
    let mut rich = Vec::new();
    for _ in 0..4 {
        rich.extend_from_slice(base_hay);
    }
    rich.extend_from_slice(b"end-fn ");
    for si in 0..sets.len() {
        let ns = &sets[si];
        w7_check_alt_lines_parity(b"", ns, false, false);
        w7_check_alt_lines_parity(
            b"zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
            ns,
            false,
            false,
        );
        w7_check_alt_lines_parity(&rich[..], ns, false, false);
        w7_check_alt_lines_parity(&rich[..], ns, true, false);
        w7_check_alt_lines_parity(&rich[..], ns, false, true);
    }
    // Short haystacks 0..=65 B plus 32B/64B alignr seam placements for 4-needle exact alternation.
    let q4: Vec<Vec<u8>> = vec![
        w7_bytes(b"fn "),
        w7_bytes(b"type "),
        w7_bytes(b"struct "),
        w7_bytes(b"enum "),
    ];
    let mut hay = Vec::new();
    for n in 0..=65 {
        hay.clear();
        for j in 0..n {
            hay.push(if j % 5 == 0 { b"\n"[0] } else { b"."[0] });
        }
        w7_check_alt_lines_parity(&hay[..], &q4, false, false);
        if n >= 3 {
            hay.clear();
            for _ in 0..(n - 3) {
                hay.push(b"."[0]);
            }
            hay.extend_from_slice(b"fn ");
            w7_check_alt_lines_parity(&hay[..], &q4, false, false);
        }
    }
    let seam_offs: &[usize] = &[0, 1, 2, 29, 30, 31, 32, 33, 61, 62, 63, 64, 65, 94, 95, 96];
    let tail_lens: &[usize] = &[0, 1, 2, 31, 32, 33, 34];
    for oi in 0..seam_offs.len() {
        for ti in 0..tail_lens.len() {
            hay.clear();
            for _ in 0..seam_offs[oi] {
                hay.push(b"."[0]);
            }
            hay.extend_from_slice(b"fn ");
            for _ in 0..tail_lens[ti] {
                hay.push(b"."[0]);
            }
            w7_check_alt_lines_parity(&hay[..], &q4, false, false);
        }
    }
    // Raw non-ASCII high-bit bytes (0x80..0xff) exercise swizzle nibble masking (no >=16 index).
    let raw_ns: Vec<Vec<u8>> = vec![
        w7_bytes(&[0x80, 0xff, 0xfe]),
        w7_bytes(&[0xc3, 0xa9, 0x20]),
        w7_bytes(&[0xf0, 0x9f, 0x94, 0xa5]),
        w7_bytes(&[0xa1, 0xb2, 0xc3]),
    ];
    let mut raw_hay = Vec::new();
    for _ in 0..31 {
        raw_hay.push(0x7f);
    }
    raw_hay.extend_from_slice(&[0x80, 0xff, 0xfe]);
    for _ in 0..28 {
        raw_hay.push(0xee);
    }
    raw_hay.extend_from_slice(&[0xf0, 0x9f, 0x94, 0xa5]);
    for _ in 0..40 {
        raw_hay.push(0x0a);
    }
    raw_hay.extend_from_slice(&[0xa1, 0xb2, 0xc3]);
    w7_check_alt_lines_parity(&raw_hay[..], &raw_ns, false, false);
    w7_check_alt_lines_parity(
        "café alpha βγδ\n".as_bytes(),
        &[
            "café".as_bytes().to_vec(),
            "βγδ".as_bytes().to_vec(),
            "εζη".as_bytes().to_vec(),
            "θικ".as_bytes().to_vec(),
        ],
        false,
        false,
    );
    // Guarded limit = 0 and limit = 2 on drive_small_quad.
    let qplan = AltPlan::build(&q4, false);
    let Some(sq) = qplan.small_quad else {
        unreachable!();
    };
    let mut c0 = CountSink { count: 0 };
    drive_small_quad(
        &rich[..],
        sq,
        &qplan,
        MatchFlags {
            fold: false,
            word: false,
            spans: false,
            crlf: false,
            pike_spans: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        Some(0),
        &mut c0,
    );
    assert_eq!(c0.count, 0);
    let mut c2 = CountSink { count: 0 };
    drive_small_quad(
        &rich[..],
        sq,
        &qplan,
        MatchFlags {
            fold: false,
            word: false,
            spans: false,
            crlf: false,
            pike_spans: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        Some(2),
        &mut c2,
    );
    assert_eq!(c2.count, 2);
}

#[test]
fn w7_drive_quad_teddy3_covers_trigram_col_0_mixed_high_bit_bytes_exact_spans_and_o_output() {
    // 1. Common ASCII prefixes so `!sq.rare_c0`, `common_pair is .None`, and `trigram_col > 0`.
    let ns_col: Vec<Vec<u8>> = vec![
        w7_bytes(b"etadlp"),
        w7_bytes(b"taeluc"),
        w7_bytes(b"oanscm"),
        w7_bytes(b"inrdpf"),
    ];
    let plan_col = AltPlan::build(&ns_col, false);
    assert!(plan_col.common_pair.is_none() && plan_col.min_len == 6);
    let Some(sq_col) = plan_col.small_quad else {
        unreachable!();
    };
    assert!(!sq_col.rare_c0);
    assert!(best_quad_trigram_col(b"etadlp", b"taeluc", b"oanscm", b"inrdpf", 6) > 0);
    let hay_col_s = "etadlp..eta...dlp..taeluc oanscm__xetadlpy__................................inrdpf..taeluc\n..................................oanscm..inrdpf!..........................etadlp".to_string();
    let hay_col = hay_col_s.as_bytes().to_vec();
    assert!(hay_col.len() >= plan_col.min_len + 32);
    w7_check_alt_lines_parity(&hay_col[..], &ns_col, false, false);
    w7_check_alt_lines_parity(&hay_col[..], &ns_col, false, true);
    let mut qs_col = CollectSink::new();
    assert!(drive_quad_teddy3(
        &hay_col[..],
        &plan_col,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            crlf: false,
            pike_spans: false,
            ascii_fold: false,
            anchor_hit: usize::MAX
        },
        None,
        &mut qs_col
    ));
    w7_assert_spans_eq(
        &w7_collect_sink_spans(&qs_col),
        &w7_naive_alt_all(&hay_col[..], &ns_col, false, false),
    );
    assert_eq!(
        whole_out(
            &hay_col_s,
            &t_opts(&[
                "-I".to_string(),
                "-o".to_string(),
                "etadlp|taeluc|oanscm|inrdpf".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "etadlp\ntaeluc\noanscm\netadlp\ninrdpf\ntaeluc\noanscm\ninrdpf\netadlp\n"
    );
    assert_eq!(
        whole_out(
            &hay_col_s,
            &t_opts(&[
                "-I".to_string(),
                "-o".to_string(),
                "-w".to_string(),
                "etadlp|taeluc|oanscm|inrdpf".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "etadlp\ntaeluc\ninrdpf\ntaeluc\noanscm\ninrdpf\netadlp\n"
    );
    // Seam placements around 32B/64B boundaries with `trigram_col > 0` and `len >= min_len + 32`.
    let mut seam = Vec::new();
    for off in &[0, 1, 2, 3, 27, 28, 29, 30, 31, 32, 33, 60, 61, 62, 63, 64] {
        for tail in &[0, 1, 3, 31, 32, 33, 40] {
            seam.clear();
            for _ in 0..*off {
                seam.push(b"."[0]);
            }
            seam.extend_from_slice(b"oanscm");
            for _ in 0..*tail {
                seam.push(b"."[0]);
            }
            w7_check_alt_lines_parity(&seam[..], &ns_col, false, false);
        }
    }
    // 2. Mixed raw 0x80..0xff bytes inside the active Teddy trigram while keeping `!sq.rare_c0`.
    let ns_mix: Vec<Vec<u8>> = vec![
        w7_bytes(&[0x80, b"e"[0], b"t"[0], b"a"[0], 0xff]),
        w7_bytes(&[b"e"[0], 0xfe, b"a"[0], b"t"[0], b"o"[0]]),
        w7_bytes(&[b"t"[0], b"a"[0], 0xff, b"o"[0], b"i"[0]]),
        w7_bytes(&[b"a"[0], b"o"[0], b"i"[0], 0xc3, b"n"[0]]),
    ];
    let plan_mix = AltPlan::build(&ns_mix, false);
    assert!(plan_mix.common_pair.is_none() && plan_mix.min_len == 5);
    let Some(sq_mix) = plan_mix.small_quad else {
        unreachable!();
    };
    assert!(!sq_mix.rare_c0);
    let mut hay_mix = Vec::new();
    for _ in 0..16 {
        hay_mix.push(0x7f);
    }
    // High-bit-flipped near-misses (`0x00`, `0x7e`, `0x7f`) must not match.
    hay_mix.extend_from_slice(&[0x00, b"e"[0], b"t"[0], b"a"[0], 0x7f]);
    hay_mix.extend_from_slice(&[b"e"[0], 0x7e, b"a"[0], b"t"[0], b"o"[0]]);
    hay_mix.extend_from_slice(&[0x80, b"e"[0], b"t"[0], b"a"[0], 0xff]);
    for _ in 0..29 {
        hay_mix.push(0x81);
    }
    hay_mix.extend_from_slice(&[b"e"[0], 0xfe, b"a"[0], b"t"[0], b"o"[0]]);
    hay_mix.push(b"\n"[0]);
    for _ in 0..32 {
        hay_mix.push(0x01);
    }
    hay_mix.extend_from_slice(&[b"t"[0], b"a"[0], 0xff, b"o"[0], b"i"[0]]);
    hay_mix.extend_from_slice(&[b"a"[0], b"o"[0], b"i"[0], 0xc3, b"n"[0]]);
    assert!(hay_mix.len() >= plan_mix.min_len + 32);
    w7_check_alt_lines_parity(&hay_mix[..], &ns_mix, false, false);
    let mut qs_mix = CollectSink::new();
    assert!(drive_quad_teddy3(
        &hay_mix[..],
        &plan_mix,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            crlf: false,
            pike_spans: false,
            ascii_fold: false,
            anchor_hit: usize::MAX
        },
        None,
        &mut qs_mix
    ));
    w7_assert_spans_eq(
        &w7_collect_sink_spans(&qs_mix),
        &w7_naive_alt_all(&hay_mix[..], &ns_mix, false, false),
    );
    // 3. Valid UTF-8 mixed high-bit bytes with `!sq.rare_c0` and `trigram_col > 0`, verified via `-o`.
    let ns_u8: Vec<Vec<u8>> = vec![
        "étai".as_bytes().to_vec(),
        "téoan".as_bytes().to_vec(),
        "aoéir".as_bytes().to_vec(),
        "inréa".as_bytes().to_vec(),
    ];
    let plan_u8 = AltPlan::build(&ns_u8, false);
    assert!(plan_u8.common_pair.is_none() && plan_u8.min_len == 5);
    let Some(sq_u8) = plan_u8.small_quad else {
        unreachable!();
    };
    assert!(!sq_u8.rare_c0);
    assert!(
        best_quad_trigram_col(
            &ns_u8[0][..],
            &ns_u8[1][..],
            &ns_u8[2][..],
            &ns_u8[3][..],
            5
        ) > 0
    );
    let hay_u8_s = "................................étai--etai--téoan................................aoéir\n..................................inréa".to_string();
    let hay_u8 = hay_u8_s.as_bytes().to_vec();
    assert!(hay_u8.len() >= plan_u8.min_len + 32);
    w7_check_alt_lines_parity(&hay_u8[..], &ns_u8, false, false);
    let mut qs_u8 = CollectSink::new();
    assert!(drive_quad_teddy3(
        &hay_u8[..],
        &plan_u8,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            crlf: false,
            pike_spans: false,
            ascii_fold: false,
            anchor_hit: usize::MAX
        },
        None,
        &mut qs_u8
    ));
    w7_assert_spans_eq(
        &w7_collect_sink_spans(&qs_u8),
        &w7_naive_alt_all(&hay_u8[..], &ns_u8, false, false),
    );
    assert_eq!(
        whole_out(
            &hay_u8_s,
            &t_opts(&[
                "-I".to_string(),
                "-o".to_string(),
                "étai|téoan|aoéir|inréa".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "étai\ntéoan\naoéir\ninréa\n"
    );
}

#[test]
fn w7_preadbufpool_enforces_single_buffer_and_aggregate_capacity_caps() {
    let mut pool = PreadBufPool::new();
    assert_eq!(pool.len(), 0);
    assert_eq!(pool.take().capacity(), 0);
    // Zero-capacity buffer is ignored.
    pool.give(Vec::new());
    assert_eq!(pool.len(), 0);
    // Within-cap buffer is cleared and returned.
    let mut ok_buf = Vec::with_capacity(4096);
    ok_buf.extend_from_slice(b"stale data");
    pool.give(ok_buf);
    assert_eq!(pool.len(), 1);
    let reused = pool.take();
    assert!(reused.is_empty() && reused.capacity() >= 4096);
    assert_eq!(pool.len(), 0);
    // Oversize buffer (> PREAD_MAX_RECYCLE_CAP) is dropped instead of retained.
    let huge_buf = Vec::with_capacity(PREAD_MAX_RECYCLE_CAP + 4096);
    pool.give(huge_buf);
    assert_eq!(pool.len(), 0);
    // Aggregate cap stops admitting once full, then admits again after take.
    let max_items = PREAD_MAX_POOL_BYTES / PREAD_MAX_RECYCLE_CAP;
    for _ in 0..(max_items + 3) {
        pool.give(Vec::with_capacity(PREAD_MAX_RECYCLE_CAP));
    }
    assert_eq!(pool.len(), max_items);
    let _popped = pool.take();
    assert_eq!(pool.len(), max_items - 1);
    pool.give(Vec::with_capacity(PREAD_MAX_RECYCLE_CAP));
    assert_eq!(pool.len(), max_items);
    // `clear` drops all retained buffers and resets aggregate capacity accounting.
    pool.clear();
    assert_eq!(pool.len(), 0);
    assert_eq!(pool.take().capacity(), 0);
    for _ in 0..max_items {
        pool.give(Vec::with_capacity(PREAD_MAX_RECYCLE_CAP));
    }
    assert_eq!(pool.len(), max_items);
}

#[test]
fn w7_par_pread_file_multi_stripe_recycling_parity_ordering_dense_empty_n_c_l_m_nul_long_line() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_w7_pread").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 1. ~3 MiB mixed file: alternating dense matching stripes and completely empty stripes.
        let p_mix = path::join(&root, "mix.txt");
        let mut mix = Vec::with_capacity(3_400_000);
        let pad = "............................................................\n".to_string();
        for blk in 0..10 {
            let dense = blk == 0 || blk == 2 || blk == 5 || blk == 9;
            let target = mix.len() + 320_000;
            let mut li: usize = 0;
            while mix.len() < target {
                if dense {
                    mix.extend_from_slice("row ".as_bytes());
                    push_u64(&mut mix, blk);
                    mix.push(b":"[0]);
                    push_u64(&mut mix, li);
                    mix.extend_from_slice(" needle_ok\n".as_bytes());
                } else {
                    mix.extend_from_slice(pad.as_bytes());
                }
                li += 1;
            }
        }
        mix.extend_from_slice("final needle_ok no_nl".as_bytes());
        let fm = sys::Fs::open(&p_mix, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&fm, &mix[..]).unwrap();
        let cases: Vec<Vec<String>> = vec![
            vec!["-N".to_string(), "needle_ok".to_string()],
            vec!["-N".to_string(), "-n".to_string(), "needle_ok".to_string()],
            vec!["-N".to_string(), "-o".to_string(), "needle_ok".to_string()],
            vec!["-N".to_string(), "-c".to_string(), "needle_ok".to_string()],
            vec!["-l".to_string(), "needle_ok".to_string()],
            vec![
                "-N".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "needle_ok".to_string(),
            ],
            vec![
                "-N".to_string(),
                "-m".to_string(),
                "5".to_string(),
                "needle_ok".to_string(),
            ],
            vec!["-N".to_string(), "ZZZ_NO_MATCH".to_string()],
            vec![
                "-N".to_string(),
                "-n".to_string(),
                "ZZZ_NO_MATCH".to_string(),
            ],
            vec![
                "-N".to_string(),
                "-c".to_string(),
                "ZZZ_NO_MATCH".to_string(),
            ],
        ];
        for ci in 0..cases.len() {
            let av = &cases[ci][..];
            let (h1, o1) = w7_huge_search(&p_mix, av, 1).unwrap();
            let (h4, o4) = w7_huge_search(&p_mix, av, 4).unwrap();
            let (h8, o8) = w7_huge_search(&p_mix, av, 8).unwrap();
            assert!(h4.matched == h1.matched && h4.matched_lines == h1.matched_lines);
            assert!(h8.matched == h1.matched && h8.matched_lines == h1.matched_lines);
            assert!(w7_bytes_eq(&o4, &o1) && w7_bytes_eq(&o8, &o1));
        }
        // 2. Late NUL past PAR_HUGE_MIN triggers identical binary handling vs -j1.
        let p_nul = path::join(&root, "nul.txt");
        let mut nb = Vec::with_capacity(PAR_HUGE_MIN + 262_144);
        for _ in 0..4000 {
            nb.extend_from_slice("alpha line filler for pread wave\n".as_bytes());
        }
        while nb.len() < PAR_HUGE_MIN + 131_072 {
            nb.extend_from_slice(pad.as_bytes());
        }
        nb.extend_from_slice("before_nul alpha\n".as_bytes());
        nb.push(0);
        nb.extend_from_slice("after_nul alpha\n".as_bytes());
        let fnul = sys::Fs::open(&p_nul, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&fnul, &nb[..]).unwrap();
        let (hn1, on1) =
            w7_huge_search(&p_nul, &["-N".to_string(), "alpha".to_string()], 1).unwrap();
        let (hn4, on4) =
            w7_huge_search(&p_nul, &["-N".to_string(), "alpha".to_string()], 4).unwrap();
        assert!(
            hn4.matched == hn1.matched
                && hn4.matched_lines == hn1.matched_lines
                && w7_bytes_eq(&on4, &on1)
        );
        // 3. Very long line (> PREAD_MAX_RECYCLE_CAP) followed by normal matching stripes.
        let p_long = path::join(&root, "long.txt");
        let mut lb = Vec::with_capacity(PREAD_MAX_RECYCLE_CAP + 400_000);
        lb.extend_from_slice("lead_hit\n".as_bytes());
        for _ in 0..(PREAD_MAX_RECYCLE_CAP / 64 + 1024) {
            lb.extend_from_slice(
                "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx".as_bytes(),
            );
        }
        lb.extend_from_slice("MID_HIT\n".as_bytes());
        while lb.len() < PREAD_MAX_RECYCLE_CAP + 350_000 {
            lb.extend_from_slice(pad.as_bytes());
        }
        lb.extend_from_slice("trail_hit\n".as_bytes());
        let fl = sys::Fs::open(&p_long, sys::OpenHow::Truncate).unwrap();

        sys::Fs::write_all(&fl, &lb[..]).unwrap();
        let (hl1, ol1) = w7_huge_search(
            &p_long,
            &[
                "-N".to_string(),
                "-n".to_string(),
                "lead_hit|MID_HIT|trail_hit|none".to_string(),
            ],
            1,
        )
        .unwrap();
        let (hl4, ol4) = w7_huge_search(
            &p_long,
            &[
                "-N".to_string(),
                "-n".to_string(),
                "lead_hit|MID_HIT|trail_hit|none".to_string(),
            ],
            4,
        )
        .unwrap();
        assert!(
            hl4.matched_lines == 3
                && hl4.matched_lines == hl1.matched_lines
                && w7_bytes_eq(&ol4, &ol1)
        );
    };
}
