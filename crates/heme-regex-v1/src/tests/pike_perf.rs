//! Focused tests for `CountedRun` single-set sequences, single-byte SIMD scanning,
//! and linear-time PikeVM / `Matcher` equivalence across `is_match`, `find`, `captures`,
//! `find_all`, scratch reuse, Unicode/anchors, and compile budgets.
use super::*;
use crate::*;

pub(crate) fn pp_rep(unit: &str, n: usize) -> String {
    let mut out = String::new();
    for _i in 0..n {
        out.push_str(unit);
    }
    out
}

pub(crate) fn pp_opt_seq(n: usize) -> String {
    format!("{}{}", pp_rep("a?", n), pp_rep("a", n))
}

pub(crate) fn pp_noncap_seq(n: usize) -> String {
    format!("(?:a?){{{n}}}a{{{n}}}")
}

pub(crate) fn pp_cap_seq(n: usize) -> String {
    format!("(a?){{{n}}}a{{{n}}}")
}

pub(crate) fn pp_compile_rt(pat: &str) -> Result<Matcher, Refused> {
    Matcher::compile(
        pat,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
}

pub(crate) fn pp_fmt_spans(xs: &[Span]) -> String {
    let mut out = String::new();
    for i in 0..xs.len() {
        if i > 0 {
            out.push_str(",");
        }
        let sp = xs[i];
        out.push_str(&format!("{}-{}", sp.lo, sp.hi));
    }
    out
}

pub(crate) fn pp_replace_byte(s: &str, idx: usize, ch: u8) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(s.as_bytes());
    let raw = &b[..];
    let mut out = Vec::new();
    out.extend_from_slice(&raw[..idx]);
    out.push(ch);
    if idx + 1 < raw.len() {
        out.extend_from_slice(&raw[(idx + 1)..]);
    }
    out
}

#[test]
fn pike_perf_a_n_a_n_and_a_n_a_n_match_and_non_match_semantics() {
    let ns: Vec<usize> = vec![1, 5, 8, 15, 16, 25, 30, 64, 70];
    for n in &ns {
        let exact = pp_rep("a", *n);
        let short_b = format!("{}b", pp_rep("a", *n - 1));
        let dbl = pp_rep("a", *n * 2);
        let over = pp_rep("a", *n * 2 + 1);
        let embed = format!("xx{exact}yy{dbl}zz");
        let pats: Vec<String> = vec![pp_opt_seq(*n), pp_noncap_seq(*n), pp_cap_seq(*n)];
        for pat in &pats {
            let m = pp_compile_rt(pat).unwrap();
            assert!(m.matches(&exact));
            assert!(m.matches(&dbl));
            assert!(!m.matches(""));
            assert!(!m.matches(&short_b));
            assert!(!m.matches(&over));
            assert!(is_match(&m, &exact));
            assert!(!is_match(&m, &short_b));
            assert!(
                (if let Some(Span { lo: 0, hi }) = find(&m, &exact)
                    && hi == *n
                {
                    true
                } else {
                    false
                })
            );
            assert!(
                (if let Some(Span { lo: 0, hi }) = find(&m, &dbl)
                    && hi == *n * 2
                {
                    true
                } else {
                    false
                })
            );
            assert!(
                (if let Some(Span { lo: 0, hi }) = find(&m, &over)
                    && hi == *n * 2
                {
                    true
                } else {
                    false
                })
            );
            assert!(find(&m, &short_b).is_none());
            assert!(find_at(&m, &exact, 1).is_none());
            assert!(
                (if let Some(Span { lo: 1, hi }) = find_at(&m, &over, 1)
                    && hi == *n * 2 + 1
                {
                    true
                } else {
                    false
                })
            );
            assert_eq!(
                pp_fmt_spans(&find_all(&m, &embed)),
                format!("2-{},{}-{}", 2 + *n, 4 + *n, 4 + 3 * *n)
            );
            let mut sc = m.scratch();
            let mut out: Vec<Span> = Vec::new();
            m.find_all_bytes_into_scratch(embed.as_bytes(), &mut sc, &mut out);
            assert_eq!(
                pp_fmt_spans(&out),
                format!("2-{},{}-{}", 2 + *n, 4 + *n, 4 + 3 * *n)
            );
            assert!(m.is_match_bytes_at_scratch(exact.as_bytes(), 0, &mut sc));
            assert!(!m.is_match_bytes_at_scratch(short_b.as_bytes(), 0, &mut sc));
            assert!(
                (if let Some(Span { lo: 1, hi }) =
                    m.find_bytes_at_scratch(over.as_bytes(), 1, &mut sc)
                    && hi == *n * 2 + 1
                {
                    true
                } else {
                    false
                })
            );
            let vm = pike_from_parsed(&parse_runtime(pat).unwrap()).unwrap();
            let mut w = vm.work();
            assert!(
                (if let Some(Span { lo: 0, hi }) =
                    find_first_bytes(&vm, &mut w, exact.as_bytes(), 0)
                    && hi == *n
                {
                    true
                } else {
                    false
                })
            );
            assert!(find_first_bytes(&vm, &mut w, short_b.as_bytes(), 0).is_none());
            assert_eq!(
                pp_fmt_spans(&find_all_first_bytes(&vm, &mut w, embed.as_bytes())),
                format!("2-{},{}-{}", 2 + *n, 4 + *n, 4 + 3 * *n)
            );
        }
    }
}

#[test]
fn pike_perf_single_byte_countedrun_simd_boundaries_and_sparse_dual_probe_skip() {
    let widths: Vec<usize> = vec![1, 2, 7, 8, 15, 16, 17, 25, 31, 32, 33, 48, 63, 64, 65, 100];
    let pad_l = pp_rep("x", 97);
    let pad_r = pp_rep("y", 41);
    for n in &widths {
        let pat = if *n >= 8 {
            pp_opt_seq(*n)
        } else if *n == 1 {
            "a+".to_string()
        } else {
            format!("a{{{n},16}}")
        };
        let m = pp_compile_rt(&pat).unwrap();
        assert!(
            (if let Some(CountedRun {
                min, single: 97, ..
            }) = &m.prog.run
                && *min == *n
            {
                true
            } else {
                false
            })
        );
        if *n == 1 {
            assert!(
                (if let Some(CountedRun {
                    min,
                    max,
                    single: 97,
                    ..
                }) = &m.prog.run
                    && *min == 1
                    && *max == usize::MAX
                {
                    true
                } else {
                    false
                })
            );
        }
        let run = pp_rep("a", *n);
        assert!(
            (if let Some(Span { lo: 0, hi }) = find(&m, &run)
                && hi == *n
            {
                true
            } else {
                false
            })
        );
        // Every single-byte corruption inside `0..n` breaks the match (including near-miss endpoints).
        let mut probes: Vec<usize> = vec![0, *n / 2, *n - 1];
        if *n > 1 {
            probes.push(1);
            probes.push(*n - 2);
        }
        if *n > 16 {
            probes.push(15);
            probes.push(16);
            probes.push(*n - 16);
        }
        if *n > 32 {
            probes.push(31);
            probes.push(32);
            probes.push(*n - 32);
        }
        for idx in &probes {
            let bad = pp_replace_byte(&run, *idx, b'b');
            assert!(find_bytes(&m, &bad[..]).is_none());
        }
        // Embedded after long sparse prefix + near-miss (`a` at both ends, `b` in middle).
        if *n >= 3 {
            let near = pp_replace_byte(&run, *n / 2, b'b');
            let mut hay = Vec::new();
            hay.extend_from_slice((&pad_l).as_bytes());
            hay.extend_from_slice(&near[..]);
            hay.extend_from_slice((&pp_rep("z", 19)).as_bytes());
            hay.extend_from_slice((&run).as_bytes());
            hay.extend_from_slice((&pad_r).as_bytes());
            let want_lo = pad_l.len() + *n + 19;
            let want_hi = want_lo + *n;
            assert!(
                (if let Some(Span { lo, hi }) = find_bytes(&m, &hay[..])
                    && lo == want_lo
                    && hi == want_hi
                {
                    true
                } else {
                    false
                })
            );
        }
        // Tail boundary just short of `need + 31` after a mismatch.
        let tail_hay = format!("z{}{run}w", pp_rep("q", 35));
        assert!(
            (if let Some(Span { lo: 36, hi }) = find(&m, &tail_hay)
                && hi == 36 + *n
            {
                true
            } else {
                false
            })
        );
    }
    let mplus = pp_compile_rt("a+").unwrap();
    assert!(
        (if let Some(CountedRun {
            min: 1,
            max,
            single: 97,
            ..
        }) = &mplus.prog.run
            && *max == usize::MAX
            && matches!(find(&mplus, "aaaa"), Some(Span { lo: 0, hi: 4 }))
        {
            true
        } else {
            false
        })
    );
    // Verify capture-free `a?^25 a^25` lowers to `CountedRun` with single-byte tag `'a'`.
    let m25 = pp_compile_rt(&pp_opt_seq(25)).unwrap();
    assert!(matches!(
        m25.prog.run,
        Some(CountedRun {
            min: 25,
            max: 50,
            single: 97,
            ..
        })
    ));
    // Verify fixed literal `a*16` and raw byte `(?-u)\xff{16}` also match accurately.
    let m16 = pp_compile_rt(&pp_rep("a", 16)).unwrap();
    assert!(matches!(
        find(&m16, &format!("{pad_l}{}{pad_r}", pp_rep("a", 16))),
        Some(Span { lo: 97, hi: 113 })
    ));
    let mff = Matcher::compile(
        "\\xff{16}",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(mff.prog.run, Some(CountedRun { single: 255, .. })));
    let mut raw = Vec::new();
    for _i in 0..40 {
        raw.push(0xfe);
    }
    for _i in 0..16 {
        raw.push(0xff);
    }
    assert!(matches!(
        find_bytes(&mff, &raw[..]),
        Some(Span { lo: 40, hi: 56 })
    ));
    // Capture-free non-single set uses `CountedRun` without single-byte tag (`single == 256`).
    let mab = pp_compile_rt(&format!("{}{}", pp_rep("[ab]?", 16), pp_rep("[ab]", 16))).unwrap();
    assert!(matches!(
        mab.prog.run,
        Some(CountedRun {
            min: 16,
            max: 32,
            single: 256,
            ..
        })
    ));
    assert!(matches!(
        find(&mab, &format!("zz{}zz", pp_rep("ab", 10))),
        Some(Span { lo: 2, hi: 22 })
    ));
}

#[test]
fn pike_perf_anchors_captures_empty_matches_and_epsilon_cycles() {
    // Anchored single-set sequences must keep anchor semantics.
    let ma = pp_compile_rt(&format!("^{}", pp_opt_seq(25))).unwrap();
    assert!(!ma.matches("baaaaaaaaaaaaaaaaaaaaaaaaa"));
    assert!(find(&ma, "baaaaaaaaaaaaaaaaaaaaaaaaa").is_none());
    assert!(matches!(
        find(&ma, &pp_rep("a", 25)),
        Some(Span { lo: 0, hi: 25 })
    ));
    let me = pp_compile_rt(&format!("{}$", pp_opt_seq(25))).unwrap();
    assert!(find(&me, &format!("{}b", pp_rep("a", 25))).is_none());
    assert!(matches!(
        find(&me, &format!("b{}", pp_rep("a", 25))),
        Some(Span { lo: 1, hi: 26 })
    ));
    // Overlapping leftmost-first captures.
    let ov = Matcher::compile("(a|ab)(c|bc)", CompileOptions::default()).unwrap();
    let ovc = ov.captures_all("abc");
    assert_eq!(ovc.len(), 1);
    assert!(matches!(ovc[0].group(0), Some((0, 3))));
    assert!(matches!(ovc[0].group(1), Some((0, 1))));
    assert!(matches!(ovc[0].group(2), Some((1, 3))));
    let c3 = Matcher::compile("(a?){3}(a{3})", CompileOptions::default()).unwrap();
    let c3_4 = c3.captures_all("aaaa");
    assert!(matches!(c3_4[0].group(0), Some((0, 4))));
    assert!(matches!(c3_4[0].group(1), Some((1, 1))));
    assert!(matches!(c3_4[0].group(2), Some((1, 4))));
    let c3_6 = c3.captures_all("aaaaaa");
    assert!(matches!(c3_6[0].group(1), Some((2, 3))));
    assert!(matches!(c3_6[0].group(2), Some((3, 6))));
    let c64 = pp_compile_rt("((a?){64})(a{64})").unwrap();
    let c64_h = format!("!aa{}", pp_rep("a", 64));
    let c64_m = c64.captures_all(&c64_h);
    assert!(matches!(c64_m[0].group(1), Some((1, 3))));
    assert!(matches!(c64_m[0].group(2), Some((3, 3))));
    assert!(matches!(c64_m[0].group(3), Some((3, 67))));
    // Empty matches and adjacent-empty suppression.
    let m_star = Matcher::compile("a*", CompileOptions::default()).unwrap();
    assert_eq!(pp_fmt_spans(&find_all(&m_star, "aba")), "0-1,2-3");
    assert_eq!(pp_fmt_spans(&find_all(&m_star, "")), "0-0");
    // Alternation epsilon cycles and neighboring pathological patterns.
    let cyc1 = Matcher::compile("(a*)*b", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&cyc1, &format!("{}b", pp_rep("a", 25))),
        Some(Span { lo: 0, hi: 26 })
    ));
    assert!(find(&cyc1, &pp_rep("a", 25)).is_none());
    let cyc2 = Matcher::compile("(a|)*", CompileOptions::default()).unwrap();
    assert!(matches!(find(&cyc2, "aa"), Some(Span { lo: 0, hi: 2 })));
    let cyc3 = Matcher::compile("(|a)*", CompileOptions::default()).unwrap();
    assert!(matches!(find(&cyc3, "aa"), Some(Span { lo: 0, hi: 2 })));
    let cyc3_vm = pike_unicode("(|a)*").unwrap();
    let mut cyc3_w = cyc3_vm.work();
    assert!(matches!(
        find_first_bytes(&cyc3_vm, &mut cyc3_w, "aa".as_bytes(), 0),
        Some(Span { lo: 0, hi: 0 })
    ));
    let cyc4 = Matcher::compile("(a|aa)+b", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&cyc4, &format!("{}b", pp_rep("a", 25))),
        Some(Span { lo: 0, hi: 26 })
    ));
    assert!(find(&cyc4, &pp_rep("a", 25)).is_none());
    let nfa20 = pp_compile_rt("(a|b)*a(a|b){20}").unwrap();
    assert!(matches!(
        find(&nfa20, &pp_rep("a", 25)),
        Some(Span { lo: 0, hi: 25 })
    ));
    assert!(find(&nfa20, &format!("{}", pp_rep("b", 25))).is_none());
}

#[test]
fn pike_perf_unicode_multiline_word_boundaries_scratch_reuse_and_budgets() {
    let ml = Matcher::compile("(?m)^a+$", CompileOptions::default()).unwrap();
    assert_eq!(pp_fmt_spans(&find_all(&ml, "aa\nbb\na\n")), "0-2,6-7");
    let wb = Matcher::compile(
        &format!("\\b{}\\b", pp_opt_seq(16)),
        CompileOptions::default(),
    )
    .unwrap();
    assert!(matches!(
        find(&wb, &format!(" {} ", pp_rep("a", 16))),
        Some(Span { lo: 1, hi: 17 })
    ));
    assert!(find(&wb, &format!("x{}x", pp_rep("a", 16))).is_none());
    // Unicode case-fold `k` includes U+212A (non-ASCII), so it must keep scalar matching.
    let mk = pp_compile_rt(&format!("{}", pp_rep("(?i)k", 16))).unwrap();
    assert!(mk.matches(&format!("{}KK", pp_rep("kK", 7))));
    // Mid-UTF-8-scalar `find_at` skips continuation bytes safely on ASCII single-byte runs.
    let m16 = pp_compile_rt(&pp_opt_seq(16)).unwrap();
    let u_hay = format!("é{}", pp_rep("a", 16));
    assert!(matches!(
        find_at(&m16, &u_hay, 1),
        Some(Span { lo: 2, hi: 18 })
    ));
    // Reusable Scratch and PikeWork across alternating matchers (small and large).
    let mut sc = Scratch::new();
    let mut out: Vec<Span> = Vec::new();
    let m_pike = pp_compile_rt("(a|b)*a(a|b){12}").unwrap();
    for _r in 0..8 {
        out.clear();
        m16.find_all_bytes_into_scratch(
            format!("x{}y", pp_rep("a", 16)).as_bytes(),
            &mut sc,
            &mut out,
        );
        assert_eq!(pp_fmt_spans(&out), "1-17");
        out.clear();
        m_pike.find_all_bytes_into_scratch(pp_rep("a", 20).as_bytes(), &mut sc, &mut out);
        assert_eq!(pp_fmt_spans(&out), "0-20");
        out.clear();
        ml.find_all_bytes_into_scratch("a\nb\naa".as_bytes(), &mut sc, &mut out);
        assert_eq!(pp_fmt_spans(&out), "0-1,4-6");
    }
    // ConstBounded budget still refuses giant patterns while Runtime accepts them.
    let huge = format!("{}{}", pp_rep("a?", 5000), pp_rep("a", 5000));
    let const_err = match (|| {
        let _ = Matcher::compile(
            &huge,
            CompileOptions {
                budget: BudgetMode::ConstBounded,
                ..CompileOptions::default()
            },
        )?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(const_err);
}

#[test]
fn pike_perf_run_skip_pair_boundaries_lanes_byte_extremes_captured_cutoff_and_single_lead() {
    // Exact `starts` boundaries for `run_skip_pair` (`need = 4`, `d.len = starts + 3`).
    let s31 = vec![b'x'; 34];
    assert_eq!(run_skip_pair(b'a', &s31[..], 0, 4), 0);
    let mut s32 = vec![b'x'; 35];
    assert_eq!(run_skip_pair(b'a', &s32[..], 0, 4), 32);
    s32[31] = b'a';
    s32[34] = b'a';
    assert_eq!(run_skip_pair(b'a', &s32[..], 0, 4), 31);
    let mut s127 = vec![b'x'; 130];
    assert_eq!(run_skip_pair(b'a', &s127[..], 0, 4), 96);
    s127[126] = b'a';
    s127[129] = b'a';
    assert_eq!(run_skip_pair(b'a', &s127[..], 0, 4), 96);
    let mut s127b = vec![b'x'; 130];
    s127b[95] = b'a';
    s127b[98] = b'a';
    assert_eq!(run_skip_pair(b'a', &s127b[..], 0, 4), 95);
    let mut s128 = vec![b'x'; 131];
    assert_eq!(run_skip_pair(b'a', &s128[..], 0, 4), 128);
    s128[127] = b'a';
    s128[130] = b'a';
    assert_eq!(run_skip_pair(b'a', &s128[..], 0, 4), 127);
    // Gate fires on `s1` decoys while `s2` misses across all four SIMD lanes.
    let mut decoys = vec![b'x'; 260];
    for pos in &[5, 40, 70, 110] {
        decoys[*pos] = b'a';
    }
    assert_eq!(run_skip_pair(b'a', &decoys[..], 0, 5), 256);
    decoys[140] = b'a';
    decoys[144] = b'a';
    assert_eq!(run_skip_pair(b'a', &decoys[..], 0, 5), 140);
    // Exercises `c0..c3` lanes with `s1`-only decoys ahead of the true pair.
    let positions: Vec<usize> = vec![0, 17, 31, 32, 45, 63, 64, 81, 95, 96, 113, 127];
    for pos in &positions {
        let mut lanes = vec![b'x'; 163];
        if *pos >= 10 {
            lanes[2] = b'a';
        }
        if *pos >= 70 {
            lanes[38] = b'a';
        }
        lanes[*pos] = b'a';
        lanes[*pos + 3] = b'a';
        assert_eq!(run_skip_pair(b'a', &lanes[..], 0, 4), *pos);
    }
    let mut from7 = vec![b'x'; 163];
    from7[0] = b'a';
    from7[3] = b'a';
    from7[77] = b'a';
    from7[80] = b'a';
    assert_eq!(run_skip_pair(b'a', &from7[..], 7, 4), 77);
    // Byte extremes across `run_skip_pair`, `CountedRun` tagging, and `find_bytes`.
    for (ch, fill, pat) in &[
        (0, 1, "\\x00{16}".to_string()),
        (127, 126, "\\x7f{16}".to_string()),
        (128, 129, "\\x80{16}".to_string()),
        (255, 254, "\\xff{16}".to_string()),
    ] {
        let mut skip = vec![*fill; 163];
        skip[100] = *ch;
        skip[103] = *ch;
        assert_eq!(run_skip_pair(*ch, &skip[..], 0, 4), 100);
        let mx = Matcher::compile(
            pat,
            CompileOptions {
                unicode: false,
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(
            (if let Some(CountedRun { single, .. }) = &mx.prog.run
                && *single == *ch as u16
            {
                true
            } else {
                false
            })
        );
        let mut raw = vec![*fill; 60];
        for i in 40..56 {
            raw[i] = *ch;
        }
        assert!(matches!(
            find_bytes(&mx, &raw[..]),
            Some(Span { lo: 40, hi: 56 })
        ));
    }
    // Captured variable-length sequence lowers to `CountedRun` and keeps exact group spans.
    let c25 = pp_compile_rt("(a?){25}(a{25})").unwrap();
    assert!(matches!(
        c25.prog.run,
        Some(CountedRun {
            min: 25,
            max: 50,
            single: 97,
            ..
        })
    ));
    let c25_25 = c25.captures_all(&format!("!{}!", pp_rep("a", 25)));
    assert_eq!(c25_25.len(), 1);
    assert!(
        matches!(c25_25[0].group(1), Some((1, 1))) && matches!(c25_25[0].group(2), Some((1, 26)))
    );
    let c25_49 = c25.captures_all(&format!("!{}!", pp_rep("a", 49)));
    assert_eq!(c25_49.len(), 1);
    assert!(
        matches!(c25_49[0].group(1), Some((25, 25)))
            && matches!(c25_49[0].group(2), Some((25, 50)))
    );
    let c25_50 = c25.captures_all(&format!("!{}!", pp_rep("a", 50)));
    assert_eq!(c25_50.len(), 1);
    assert!(
        matches!(c25_50[0].group(1), Some((25, 26)))
            && matches!(c25_50[0].group(2), Some((26, 51)))
    );
    // Unbounded `max == u64.MAX` with `required >= 8` lowers; `required < 8` stays on the DFA/PikeVM.
    let mu8 = pp_compile_rt("a*a{8}").unwrap();
    assert!(
        (if let Some(CountedRun {
            min: 8,
            max,
            single: 97,
            ..
        }) = &mu8.prog.run
            && *max == usize::MAX
        {
            true
        } else {
            false
        })
    );
    let mu7 = pp_compile_rt("a*a{7}").unwrap();
    assert!(mu7.prog.run.is_none());
    // Cached `single_lead` avoids rescanning `fwd.direct` on every `find_all`.
    let opts_u = CompileOptions {
        budget: BudgetMode::Runtime,
        ..CompileOptions::default()
    };
    let opts_a = CompileOptions {
        unicode: false,
        budget: BudgetMode::Runtime,
        ..CompileOptions::default()
    };
    let mut m_tag = Matcher::compile("<[^>]{1,20}>", opts_u).unwrap();
    assert!(matches!(m_tag.single_lead, SingleLead::Exact { byte: 60 }));
    let m_fold = Matcher::compile("[aA][^>]{1,20}>", opts_u).unwrap();
    assert!(
        matches!(m_fold.lead, LeadSkip::None)
            && matches!(m_fold.single_lead, SingleLead::Fold { lower: 97 })
    );
    let mut fold_out: Vec<Span> = Vec::new();
    m_fold.find_all_bytes_into("x a1> A2> b3>".as_bytes(), &mut fold_out);
    assert_eq!(pp_fmt_spans(&fold_out), "2-5,6-9");
    let m_fold_skip = Matcher::compile("[aA][0-9]+", opts_a).unwrap();
    assert!(
        matches!(m_fold_skip.lead, LeadSkip::Fold { full: false, .. })
            && matches!(m_fold_skip.single_lead, SingleLead::None)
    );
    let m_ab = Matcher::compile("[ab][0-9]+", opts_a).unwrap();
    assert!(matches!(m_ab.single_lead, SingleLead::None));
    let m_hash = Matcher::compile("#[0-9a-fA-F]{6}", opts_u).unwrap();
    assert!(matches!(m_hash.single_lead, SingleLead::Exact { byte: 35 }));
    let m_anch = Matcher::compile("^<[a-z]+>", opts_u).unwrap();
    assert!(matches!(m_anch.single_lead, SingleLead::None));
    // Dead DFA yields `SingleLead.Empty`; `find_all_lead_byte_into` bails with `d.len + 1`.
    let mut dead_fwd = match_no_dfa();
    dead_fwd.direct = vec![DDEAD_ENTRY; 512];
    dead_fwd.accepts = vec![0; 2];
    let dead_next = vec![0; m_tag.next.len()];
    let empty_lead = match_single_lead(
        &m_tag.alphabet,
        &dead_fwd,
        &m_tag.accepts,
        &m_tag.inv,
        &dead_next,
        m_tag.stride,
        m_tag.word_start,
        m_tag.has_uni_nwb,
    );
    assert!(matches!(empty_lead, SingleLead::Empty));
    m_tag.single_lead = SingleLead::Empty;
    let abc = b"abc";
    let mut empty_out: Vec<Span> = Vec::new();
    assert_eq!(find_all_lead_byte_into(&m_tag, abc, &mut empty_out), 4);
    assert_eq!(empty_out.len(), 0);
}
