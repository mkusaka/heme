//! Regression and parity tests for the v0.1.6 `pkg/regex` PCRE2, word-boundary, zero-width,
//! and Aho-Corasick fixes. Every expectation matches `rg 16.0.0 (+pcre2)`.
use super::*;
use crate::*;

pub(crate) fn v016p_spans_fmt(spans: &[Span]) -> String {
    let mut out = String::new();
    for i in 0..spans.len() {
        if i > 0 {
            out.push(44 as char);
        }
        let sp = spans[i];
        out.push_str(&format!("{}-{}", sp.lo, sp.hi));
    }
    out
}

pub(crate) fn v016p_raw(xs: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(xs.len() + 1);
    for b in xs {
        out.push(*b);
    }
    out
}

pub(crate) fn v016p_pcre_err(pat: &str) -> String {
    match (|| {
        let _ = compile_pcre(pat)?;
        Ok(String::new())
    })() {
        Ok(v) => v,
        Err(Refused { why, .. }) => why,
    }
}

// ---------------------------------------------------------------------------
// 1. Crash: short buffers across lengths 0..=64 on AltLits
// ---------------------------------------------------------------------------
#[test]
fn v016_p0_altlits_prefilter_never_traps_across_input_lengths_0_64() {
    let pats: [String; 4] = [
        "(?=x)|(?=y)".to_string(),
        "(?|e|o)".to_string(),
        "(?:a(?!b))|(?:line)".to_string(),
        "(?:alpha(?=[0-9]))|(?:beta(?=[0-9]))".to_string(),
    ];
    for pi in 0..4 {
        let m = compile_pcre(&pats[pi]).unwrap();
        assert!(m.has_buf_prefilter(false));
        assert!(m.buf_prefilter_needs_scratch());
        let mut sc = m.scratch();
        for n in 0..=64 {
            let mut buf_q = Vec::with_capacity(n + 1);
            for k in 0..n {
                buf_q.push(if (k & 3) == 3 { 10 } else { b'q' });
            }
            let d = &buf_q[..];
            let hit = m.find_buf_candidate(d, 0, false, &mut sc);
            assert_eq!(hit, n);
            assert!(!m.is_match(d));
            if n > 0 {
                let hit2 = m.find_buf_candidate(d, n >> 1, false, &mut sc);
                assert_eq!(hit2, n);
            }
        }
    }
    // Exact 8-byte and 12-byte repro payloads from the bug report.
    let m_la = compile_pcre("(?=x)|(?=y)").unwrap();
    let mut sc_la = m_la.scratch();
    assert_eq!(
        m_la.find_buf_candidate("qqq\nqqq\n".as_bytes(), 0, false, &mut sc_la),
        8
    );
    assert!(!m_la.is_match("qqq\nqqq\n".as_bytes()));
    let m_br = compile_pcre("(?|e|o)").unwrap();
    let mut sc_br = m_br.scratch();
    assert_eq!(
        m_br.find_buf_candidate("hello world\n".as_bytes(), 0, false, &mut sc_br),
        1
    );
    assert_eq!(
        m_br.find_buf_candidate("hello world\n".as_bytes(), 2, false, &mut sc_br),
        4
    );
    assert_eq!(
        m_br.find_buf_candidate("hello world\n".as_bytes(), 5, false, &mut sc_br),
        7
    );
    assert!(pcre_span_eq(m_br.find("hello world\n".as_bytes()), 1, 2));
    let m_multi = compile_pcre("(?:a(?!b))|(?:line)").unwrap();
    let mut sc_m = m_multi.scratch();
    assert_eq!(
        m_multi.find_buf_candidate("zzz\nqqq\n".as_bytes(), 0, false, &mut sc_m),
        8
    );
    assert!(!m_multi.is_match("zzz\nqqq\n".as_bytes()));
    // Hit placement sweep on lengths 8..=16 (the previously trapping window).
    for n in 8..=16 {
        let mut h = Vec::with_capacity(n + 1);
        for k in 0..n {
            h.push(if k == n - 1 { b'e' } else { b'q' });
        }
        let mut sc2 = m_br.scratch();
        assert_eq!(m_br.find_buf_candidate(&h[..], 0, false, &mut sc2), n - 1);
        assert!(pcre_span_eq(m_br.find(&h[..]), n - 1, n));
    }
}

// ---------------------------------------------------------------------------
// 2. DoS: PCRE2 nesting depth limit (249 ok, 250 refused, 50k fast-routed)
// ---------------------------------------------------------------------------
#[test]
fn v016_p1_pcre2_paren_nesting_cap_matches_rg_249_ok_250_refused_50k_o_n() {
    // Unoptimized frames need more than the 2 MiB a test thread gets.
    on_main_sized_stack(|| {
        // 249 nested parens compiles and matches (including alternations and quantified sequences).
        let mut p249 = String::new();
        for _i in 0..249 {
            p249.push_str("(");
        }
        p249.push_str("a");
        for _i in 0..249 {
            p249.push_str(")");
        }
        assert!(pcre_only_semantics(&p249));
        let m249 = compile_pcre(&p249).unwrap();
        assert!(pcre_span_eq(m249.find("xay".as_bytes()), 1, 2));
        let mut p249_alt = String::new();
        for _i in 0..249 {
            p249_alt.push_str("(");
        }
        p249_alt.push_str("a|b");
        for _i in 0..249 {
            p249_alt.push_str(")");
        }
        let m249_alt = compile_pcre(&p249_alt).unwrap();
        assert!(pcre_span_eq(m249_alt.find("xby".as_bytes()), 1, 2));
        let mut p249_seq = String::new();
        for _i in 0..249 {
            p249_seq.push_str("(");
        }
        p249_seq.push_str("ab+");
        for _i in 0..249 {
            p249_seq.push_str(")");
        }
        let m249_seq = compile_pcre(&p249_seq).unwrap();
        assert!(pcre_span_eq(m249_seq.find("xabbby".as_bytes()), 1, 5));
        // 250 nested parens is refused with PCRE2's exact message.
        let mut p250 = String::new();
        for _i in 0..250 {
            p250.push_str("(");
        }
        p250.push_str("a");
        for _i in 0..250 {
            p250.push_str(")");
        }
        assert!(pcre_only_semantics(&p250));
        assert!(needs_pcre(&p250));
        assert_eq!(v016p_pcre_err(&p250), "parentheses are too deeply nested");
        // 50,000 nested parens routes immediately and refuses in O(1) depth steps.
        let mut p50k = String::new();
        for _i in 0..50000 {
            p50k.push_str("(");
        }
        p50k.push_str("a");
        for _i in 0..50000 {
            p50k.push_str(")");
        }
        assert!(pcre_only_semantics(&p50k));
        assert!(needs_pcre(&p50k));
        assert_eq!(v016p_pcre_err(&p50k), "parentheses are too deeply nested");
    });
}

// ---------------------------------------------------------------------------
// 3a. -P semantic: multi-digit backrefs \10..\99, PCRE2 octal, and \g
// ---------------------------------------------------------------------------
#[test]
fn v016_p1_multi_digit_backrefs_10_20_octal_fallback_and_g_forms() {
    let m10 = compile_pcre("(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\\10").unwrap();
    assert!(pcre_span_eq(m10.find("abcdefghijj".as_bytes()), 0, 11));
    assert!(!m10.is_match("abcdefghija0".as_bytes()));
    // 12 capturing groups with \12 and \10.
    let m12 = compile_pcre("(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)(k)(l)\\12\\10").unwrap();
    assert!(pcre_span_eq(m12.find("abcdefghijkllj".as_bytes()), 0, 14));
    assert!(!m12.is_match("abcdefghijkla2a0".as_bytes()));
    // Fewer than 10 groups opened: \10 falls back to octal 010 (0x08).
    let m_oct10 = compile_pcre("(a)(b)(c)(d)(e)(f)(g)(h)(i)\\10").unwrap();
    let mut h_oct = Vec::new();
    h_oct.extend_from_slice("abcdefghi".as_bytes());
    h_oct.push(8);
    assert!(pcre_span_eq(m_oct10.find(&h_oct[..]), 0, 10));
    assert!(!m_oct10.is_match("abcdefghia0".as_bytes()));
    // Octal \101 == 'A', \123456789 == "S456789", \010 == 0x08.
    let m_octA = compile_pcre("\\101").unwrap();
    assert!(pcre_span_eq(m_octA.find("xAy".as_bytes()), 1, 2));
    let m_oct_long = compile_pcre("^\\123456789$").unwrap();
    assert!(m_oct_long.is_match("S456789".as_bytes()));
    let m_oct0 = compile_pcre("\\010").unwrap();
    let h_bs = v016p_raw(&[8]);
    assert!(m_oct0.is_match(&h_bs[..]));
    // \g absolute, braced, and relative backrefs.
    assert!(needs_pcre("(a)(b)\\g-1"));
    assert!(needs_pcre("(a)(b)\\g{-1}"));
    assert!(needs_pcre("(a)(b)\\g{1}"));
    let mg10 = compile_pcre("(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\\g{10}").unwrap();
    assert!(pcre_span_eq(mg10.find("abcdefghijj".as_bytes()), 0, 11));
    assert!(!mg10.is_match("abcdefghija0".as_bytes()));
    let mg_rel = compile_pcre("(a)(b)\\g-1").unwrap();
    assert!(pcre_span_eq(mg_rel.find("abb".as_bytes()), 0, 3));
    assert!(!mg_rel.is_match("aba".as_bytes()));
    let mg_relb = compile_pcre("(a)(b)\\g{-2}").unwrap();
    assert!(pcre_span_eq(mg_relb.find("aba".as_bytes()), 0, 3));
    // Forward \g{10} resolves against final capture count, while \10 before 10th group is octal (PCRE2 10.45).
    let mfwd_g = compile_pcre("^(?:\\g{10}|(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)){2}$").unwrap();
    assert!(mfwd_g.is_match("abcdefghijj".as_bytes()));
    let mfwd_oct = compile_pcre("^(a)(b)(c)(d)(e)(f)(g)(h)(i)\\10(j)$").unwrap();
    let mut h_oct_fwd = Vec::new();
    h_oct_fwd.extend_from_slice("abcdefghi".as_bytes());
    h_oct_fwd.push(8);
    h_oct_fwd.extend_from_slice("j".as_bytes());
    assert!(mfwd_oct.is_match(&h_oct_fwd[..]));
    // Subroutine calls \g<...> / \g'...' are refused explicitly rather than miscompiled as backrefs.
    assert!(pcre_refused("(a)\\g<1>"));
    assert!(pcre_refused("(a)\\g'1'"));
    assert!(pcre_refused("(?<x>a)\\g<x>"));
    // Overflow / non-existent group refused cleanly.
    assert!(pcre_refused("\\999999999"));
    assert!(pcre_refused("(a)\\g{10}"));
    assert!(pcre_refused("(a)\\g{-2}"));
}

// ---------------------------------------------------------------------------
// 3b. -P semantic: PCRE2 character classes (no Rust &&/--/~~ or nested [)
// ---------------------------------------------------------------------------
#[test]
fn v016_p1_pcre2_character_classes_treat_as_literals_and_a_b_as_reversed_range() {
    assert!(pcre_only_semantics("[a&&b]"));
    assert!(pcre_only_semantics("[a--b]"));
    assert!(pcre_only_semantics("[a~~b]"));
    assert!(pcre_only_semantics("[a[b]"));
    let m_amp = compile_pcre("[a&&b]").unwrap();
    assert!(m_amp.is_match("a".as_bytes()));
    assert!(m_amp.is_match("&".as_bytes()));
    assert!(m_amp.is_match("b".as_bytes()));
    assert!(!m_amp.is_match("c".as_bytes()));
    let m_tilde = compile_pcre("[a~~b]").unwrap();
    assert!(m_tilde.is_match("a".as_bytes()));
    assert!(m_tilde.is_match("~".as_bytes()));
    assert!(m_tilde.is_match("b".as_bytes()));
    assert!(!m_tilde.is_match("c".as_bytes()));
    let m_lbr = compile_pcre("[a[b]").unwrap();
    assert!(m_lbr.is_match("[".as_bytes()));
    assert!(m_lbr.is_match("a".as_bytes()));
    assert!(m_lbr.is_match("b".as_bytes()));
    // [a--b], [a---b], [a--] all form reversed range 'a'..'-' (97..45) -> refused!
    assert!(pcre_refused("[a--b]"));
    assert!(pcre_refused("[a---b]"));
    assert!(pcre_refused("[a--]"));
    // Valid dash ranges and POSIX classes continue to work.
    let m_da = compile_pcre("[--a]").unwrap();
    assert!(
        m_da.is_match("-".as_bytes())
            && m_da.is_match("0".as_bytes())
            && m_da.is_match("a".as_bytes())
    );
    let m_abc = compile_pcre("[a-b-c]").unwrap();
    assert!(
        m_abc.is_match("a".as_bytes())
            && m_abc.is_match("-".as_bytes())
            && m_abc.is_match("c".as_bytes())
    );
    let m_pos = compile_pcre("[[:alpha:]]").unwrap();
    assert!(m_pos.is_match("z".as_bytes()) && !m_pos.is_match("9".as_bytes()));
    // Octal and literal \8/\9 inside PCRE character classes.
    let m_coct = compile_pcre("[\\10]").unwrap();
    let h_bs = v016p_raw(&[8]);
    assert!(m_coct.is_match(&h_bs[..]));
    let m_c8 = compile_pcre("[\\8]").unwrap();
    assert!(m_c8.is_match("8".as_bytes()));
    // pcre_literal_nl_at closes PCRE2 classes at the first non-initial ']' (treating '[' as literal).
    assert!(matches!(pcre_literal_nl_at("[a[b]\n"), Some(5)));
    assert!(matches!(pcre_literal_nl_at("[a-z&&[^aeiou]]\n"), Some(15)));
    // Default Rust regex mode STILL preserves Rust set-intersection semantics!
    let m_rust = Matcher::compile("[a-z&&[^aeiou]]", CompileOptions::default()).unwrap();
    assert!(is_match(&m_rust, "b"));
    assert!(!is_match(&m_rust, "a"));
    assert!(!is_match(&m_rust, "&"));
}

// ---------------------------------------------------------------------------
// 4c. Zero-width byte-stepping on [u8] APIs (vs scalar on str APIs)
// ---------------------------------------------------------------------------
#[test]
fn v016_p1_u8_apis_step_zero_width_matches_per_byte_while_str_apis_keep_scalar_step() {
    let hay = "xßy".to_string();
    let mut hb = Vec::new();
    hb.extend_from_slice((&hay).as_bytes());
    let dv = &hb[..];
    // Raw-byte APIs match rg: offsets 0, 1, 2, 3, 4 on "xßy" (len 4).
    let m_emp = Matcher::compile("", CompileOptions::default()).unwrap();
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes_raw(&m_emp, dv)),
        "0-0,1-1,2-2,3-3,4-4"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes_raw(&m_emp, dv)),
        "0-0,1-1,2-2,3-3,4-4"
    );
    assert_eq!(pike_captures_all_bytes_raw(&m_emp, dv).len(), 5);
    let m_alt = Matcher::compile("a|", CompileOptions::default()).unwrap();
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes_raw(&m_alt, dv)),
        "0-0,1-1,2-2,3-3,4-4"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes_raw(&m_alt, dv)),
        "0-0,1-1,2-2,3-3,4-4"
    );
    assert_eq!(pike_captures_all_bytes_raw(&m_alt, dv).len(), 5);
    // Scalar-aligned `find_all_bytes` / `pike_find_all_bytes` / `find_all` keep UTF-8 scalar stepping (0, 1, 3, 4)
    // so replacement callers like `blood-sd` never split multibyte UTF-8 characters.
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes(&m_emp, dv)),
        "0-0,1-1,3-3,4-4"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes(&m_emp, dv)),
        "0-0,1-1,3-3,4-4"
    );
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes(&m_alt, dv)),
        "0-0,1-1,3-3,4-4"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes(&m_alt, dv)),
        "0-0,1-1,3-3,4-4"
    );
    assert_eq!(v016p_spans_fmt(&find_all(&m_emp, &hay)), "0-0,1-1,3-3,4-4");
    assert_eq!(v016p_spans_fmt(&find_all(&m_alt, &hay)), "0-0,1-1,3-3,4-4");
    // PCRE count_all steps per byte matching `rg -P --count-matches`.
    let p_alt = compile_pcre("a|").unwrap();
    assert_eq!(p_alt.count_all("xßy\n".as_bytes(), true), 5);
    assert_eq!(p_alt.count_all("xßy".as_bytes(), false), 5);
    // O(1) anchored `matches_empty_at` checks empty acceptance at offset 2 without forward scan.
    let m_ml = Matcher::compile("(?m)\\w*\\s*$", CompileOptions::default()).unwrap();
    assert!(matches_empty_at(&m_ml, "x\n\ny\n".as_bytes(), 2));
    assert!(!matches_empty_at(&m_ml, "x\nyz\n".as_bytes(), 2));
    let m_ne = Matcher::compile("x\n", CompileOptions::default()).unwrap();
    assert!(!matches_empty_at(&m_ne, "x\n\ny\n".as_bytes(), 2));
}

// ---------------------------------------------------------------------------
// 4d. \b on invalid UTF-8 matching rg / regex-automata decode_last
// ---------------------------------------------------------------------------
#[test]
fn v016_p1_unicode_b_on_invalid_utf_8_matches_rg_decode_last_across_dfa_and_pikevm() {
    let mb = Matcher::compile("\\b", CompileOptions::default()).unwrap();
    let mnb = Matcher::compile("\\B", CompileOptions::default()).unwrap();
    // abc\x80def -> 0, 3, 7 (no extra boundary at 4!)
    let d1 = v016p_raw(&[97, 98, 99, 0x80, 100, 101, 102]);
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes(&mb, &d1[..])),
        "0-0,3-3,7-7"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes(&mb, &d1[..])),
        "0-0,3-3,7-7"
    );
    // ab\x80cd -> 0, 2, 5
    let d2 = v016p_raw(&[97, 98, 0x80, 99, 100]);
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes(&mb, &d2[..])),
        "0-0,2-2,5-5"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes(&mb, &d2[..])),
        "0-0,2-2,5-5"
    );
    // ab\x80\x80cd -> 0, 2, 3, 6
    let d3 = v016p_raw(&[97, 98, 0x80, 0x80, 99, 100]);
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes(&mb, &d3[..])),
        "0-0,2-2,3-3,6-6"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes(&mb, &d3[..])),
        "0-0,2-2,3-3,6-6"
    );
    // \x80abc -> 1, 4
    let d4 = v016p_raw(&[0x80, 97, 98, 99]);
    assert_eq!(v016p_spans_fmt(&find_all_bytes(&mb, &d4[..])), "1-1,4-4");
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes(&mb, &d4[..])),
        "1-1,4-4"
    );
    // a\xc3b (truncated lead) -> 0, 1, 2, 3
    let d5 = v016p_raw(&[97, 0xc3, 98]);
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes(&mb, &d5[..])),
        "0-0,1-1,2-2,3-3"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes(&mb, &d5[..])),
        "0-0,1-1,2-2,3-3"
    );
    // a\x80b -> \b at 0, 1, 3 and \B at 2
    let d6 = v016p_raw(&[97, 0x80, 98]);
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes(&mb, &d6[..])),
        "0-0,1-1,3-3"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes(&mb, &d6[..])),
        "0-0,1-1,3-3"
    );
    assert_eq!(v016p_spans_fmt(&find_all_bytes(&mnb, &d6[..])), "2-2");
    assert_eq!(v016p_spans_fmt(&pike_find_all_bytes(&mnb, &d6[..])), "2-2");
    // 4 stray continuation bytes exceed decode_last's 3-byte lookback window:
    // abc\x80\x80\x80\x80def -> 0, 3, 4, 5, 6, 7, 10
    let d7 = v016p_raw(&[97, 98, 99, 0x80, 0x80, 0x80, 0x80, 100, 101, 102]);
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes(&mb, &d7[..])),
        "0-0,3-3,4-4,5-5,6-6,7-7,10-10"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes(&mb, &d7[..])),
        "0-0,3-3,4-4,5-5,6-6,7-7,10-10"
    );
    // Unicode \B fails on invalid UTF-8 / mid-codepoint bytes (matches regex-automata is_word_unicode_negate).
    let mut dxby = Vec::new();
    dxby.extend_from_slice("xßy".as_bytes());
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes_raw(&mnb, &dxby[..])),
        "1-1,3-3"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes_raw(&mnb, &dxby[..])),
        "1-1,3-3"
    );
    let d_bad2 = v016p_raw(&[0x80, 0x80]);
    assert_eq!(v016p_spans_fmt(&find_all_bytes_raw(&mnb, &d_bad2[..])), "");
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes_raw(&mnb, &d_bad2[..])),
        ""
    );
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes_raw(&mnb, &d1[..])),
        "1-1,2-2,4-4,5-5,6-6"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes_raw(&mnb, &d1[..])),
        "1-1,2-2,4-4,5-5,6-6"
    );
    let d_bang = v016p_raw(&[33, 0x80, 33]);
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes_raw(&mnb, &d_bang[..])),
        "0-0,2-2,3-3"
    );
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes_raw(&mnb, &d_bang[..])),
        "0-0,2-2,3-3"
    );
    let d_b0 = v016p_raw(&[0x80, 33]);
    assert_eq!(v016p_spans_fmt(&find_all_bytes_raw(&mnb, &d_b0[..])), "2-2");
    assert_eq!(
        v016p_spans_fmt(&pike_find_all_bytes_raw(&mnb, &d_b0[..])),
        "2-2"
    );
    // PCRE \B under Unicode rejects continuation/mid-codepoint positions matching rg 16.0.0 -P:
    // xßy -> 1, 3 (2 matches); \x80\x80 -> 0, 2 (2 matches); abc\x80def -> 1, 2, 5, 6 (4 matches);
    // !\x80\x80! -> 0, 1, 3, 4 (4 matches); x中y -> 1, 4 (2 matches); x😀y -> 0 matches.
    let p_nwb = compile_pcre("\\B").unwrap();
    assert_eq!(p_nwb.count_all(&dxby[..], false), 2);
    assert!(pcre_span_eq(p_nwb.find_at(&dxby[..], 0), 1, 1));
    assert!(pcre_span_eq(p_nwb.find_at(&dxby[..], 2), 3, 3));
    assert_eq!(p_nwb.count_all(&d_bad2[..], false), 2);
    assert!(pcre_span_eq(p_nwb.find_at(&d_bad2[..], 0), 0, 0));
    assert!(pcre_span_eq(p_nwb.find_at(&d_bad2[..], 1), 2, 2));
    assert_eq!(p_nwb.count_all(&d1[..], false), 4);
    let d_b2 = v016p_raw(&[33, 0x80, 0x80, 33]);
    assert_eq!(p_nwb.count_all(&d_b2[..], false), 4);
    let mut d_han = Vec::new();
    d_han.extend_from_slice("x中y".as_bytes());
    assert_eq!(p_nwb.count_all(&d_han[..], false), 2);
    let mut d_emo = Vec::new();
    d_emo.extend_from_slice("x😀y".as_bytes());
    assert_eq!(p_nwb.count_all(&d_emo[..], false), 0);
    // Non-Unicode PCRE (?-u)\B treats byte 2 inside xßy as raw non-word when probed at byte 2.
    let p_nwb_a = compile_pcre("(?-u)\\B").unwrap();
    assert!(pcre_span_eq(p_nwb_a.find_at(&dxby[..], 2), 2, 2));
    // ASCII \b preserves per-byte semantics: abc\x80def -> 0, 3, 4, 7.
    let mb_ascii =
        Matcher::compile_with_unicode("\\b", &ascii(), CompileOptions::default()).unwrap();
    assert_eq!(
        v016p_spans_fmt(&find_all_bytes(&mb_ascii, &d1[..])),
        "0-0,3-3,4-4,7-7"
    );
    // `-w` still disqualifies stray invalid UTF-8 next to word match.
    let mw = Matcher::compile(
        "def",
        CompileOptions {
            word: true,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(find_bytes(&mw, &d1[..]).is_none());
}

// ---------------------------------------------------------------------------
// 5. Aho-Corasick depth-bounded lookahead & deep BFS dense rows correctness
// ---------------------------------------------------------------------------
#[test]
fn v016_p2_aho_corasick_depth_bounded_lookahead_preserves_leftmost_first_with_long_outliers() {
    let mut needles: Vec<String> = Vec::new();
    let mut long200 = String::new();
    for _i in 0..200 {
        long200.push_str("z");
    }
    needles.push(long200);
    needles.push("bc".to_string());
    needles.push("abcd".to_string());
    needles.push("ab".to_string());
    needles.push("abc".to_string());
    for k in 0..70 {
        needles.push(format!("kw_{k}_end"));
    }
    let ac = match aho_build(&needles) {
        Some(value) => value,
        None => {
            unreachable!();
            return;
        }
    };
    // "abcd" must beat "bc" (earlier start 0 < 1) and beat "ab"/"abc" (earlier arm idx 2 < 3,4).
    assert!(matches!(
        ac.find_bytes_at("xxabcdyy".as_bytes(), 0),
        Some(Span { lo: 2, hi: 6 })
    ));
    // "abx" stops immediately after 'x' fails to depth 0, returning "ab" (idx 3).
    assert!(matches!(
        ac.find_bytes_at("xxabxyy".as_bytes(), 0),
        Some(Span { lo: 2, hi: 4 })
    ));
    // "abcx" matches "ab" (idx 3 < idx 4 "abc") at start 2.
    assert!(matches!(
        ac.find_bytes_at("xxabcxyy".as_bytes(), 0),
        Some(Span { lo: 2, hi: 4 })
    ));
    // Deep keyword beyond depth 2 matches cleanly.
    assert!(matches!(
        ac.find_bytes_at("--kw_42_end--".as_bytes(), 0),
        Some(Span { lo: 2, hi: 11 })
    ));
}
