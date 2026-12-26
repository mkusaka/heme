//! Fast-path regression tests: 64-state forward DFA prefilter jumps, SIMD reverse newline
//! floor, and PikeVM dead-branch slot-copy filtering.
use super::*;
use crate::*;

pub(crate) fn l2_rfind_nl_scalar(d: &[u8], floor: usize, hit: usize) -> usize {
    debug_assert!(floor <= hit && hit <= d.len());
    let mut p = hit;
    while p > floor {
        p -= 1;
        if d[p] == 10 {
            return p + 1;
        }
    }
    floor
}

pub(crate) fn l2_span_eq(a: Option<Span>, b: Option<Span>) -> bool {
    match a {
        None => b.is_none(),
        Some(sa) => match b {
            Some(sb) => sa.lo == sb.lo && sa.hi == sb.hi,
            None => false,
        },
    }
}

#[test]
fn l2_fwd64_prefilter_jumps_match_the_slow_concurrent_oracle() {
    let pats: &[String] = &[
        "[a-z_][a-z0-9_]{12,}foo".to_string(),
        "[a-z_][a-z0-9_]{12,}".to_string(),
        "\\b[a-z_][a-z0-9_]{12,}foo\\b".to_string(),
        "\\b[a-z_]{12,}\\b".to_string(),
        "(?:[0-9]{4}-){3}[0-9]{4}".to_string(),
        "[0-9]{4}x?-[0-9]{2}".to_string(),
        "a[ab]{10}\\b".to_string(),
    ];
    let hays: &[String] = &[
        String::new(),
        "zzzzzzzzzzzzzzzzzzzz".to_string(),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
        "aaaaaaaaaaaaaafoo".to_string(),
        "x aaaaaaaaaaaaaafoo y".to_string(),
        "aaaaaaaaaaaaaa\nfoo\n".to_string(),
        "line one\naaaaaaaaaaaaaafoo tail".to_string(),
        "2024-05-03 1999-01-31 2024x-05".to_string(),
        "prefix abcdefghijklmno suffix".to_string(),
        "aaaaaaaaaaaaaaaaaaaaaaaaéfoo".to_string(),
        "é é é aaaaaaaaaaaaaafoo é".to_string(),
        "a b c d e f g h i j k l m n o p foo".to_string(),
    ];
    for pi in 0..pats.len() {
        let m = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        for hi in 0..hays.len() {
            let hay = &hays[hi];
            let data = hay.as_bytes();
            for from in 0..data.len() + 1 {
                let fast: Option<Span> =
                    if m.fwd.trans.len() > 0 && m.un.trans.len() == 0 && m.accepts.len() <= 64 {
                        bytes_search_fwd64(&m, data, from)
                    } else {
                        bytes_search_slow(&m, data, from)
                    };
                let slow: Option<Span> = bytes_search_slow(&m, data, from);
                assert!(l2_span_eq(fast, slow));
                let direct: Option<Span> = find_at(&m, hay, from);
                assert!(l2_span_eq(direct, slow));
            }
        }
    }
}

#[test]
fn l2_fwd64_overflow_prefilter_preserves_word_boundaries_and_line_anchors() {
    let m = Matcher::compile("[a-z_][a-z0-9_]{12,}foo", CompileOptions::default()).unwrap();
    assert!(m.fwd.trans.len() > 0 && m.un.trans.len() == 0 && m.accepts.len() <= 64);
    let hay = "short\n\nxxxxxxxxxxxxxxxxfoo\nword aaaaaaaaaaaaaafoo end\n".to_string();
    let got: Option<Span> = find(&m, &hay);
    assert!(matches!(got, Some(Span { lo: 7, hi: 26 })));
    assert!(matches!(
        find_at(&m, &hay, 26),
        Some(Span { lo: 32, hi: 49 })
    ));
    let wb = Matcher::compile("\\b[a-z_][a-z0-9_]{12,}foo\\b", CompileOptions::default()).unwrap();
    let why = "z aaaaaaaaaaaaaafoo\nzaaaaaaaaaaaaaaafoo b\n".to_string();
    assert!(matches!(find(&wb, &why), Some(Span { lo: 2, hi: 19 })));
    let ml = Matcher::compile("(?m)^[a-z_][a-z0-9_]{12,}foo$", CompileOptions::default()).unwrap();
    let mh = "x\n  aaaaaaaaaaaaaafoo\naaaaaaaaaaaaaafoo\nzzz".to_string();
    assert!(matches!(find(&ml, &mh), Some(Span { lo: 22, hi: 39 })));
    assert_eq!(ml.captures_all(&mh).len(), 1);
    assert!(matches!(ml.captures_all(&mh)[0].group(0), Some((22, 39))));
}

#[test]
fn l2_rfind_nl_after_simd_matches_scalar_on_every_floor_and_hit() {
    let mut data = Vec::new();
    for i in 0..140 {
        if i == 0 || i == 31 || i == 32 || i == 33 || i == 63 || i == 64 || i == 95 || i == 127 {
            data.push(10);
        } else {
            data.push((65 + (i % 26) as u8));
        }
    }
    let d = &data[..];
    for hit in 0..d.len() + 1 {
        for floor in 0..hit + 1 {
            let want = l2_rfind_nl_scalar(d, floor, hit);
            let got = rfind_nl_after(d, floor, hit);
            assert_eq!(got, want);
        }
    }
    // Newline-free buffer longer than a 32-byte block, with unaligned floor/hit.
    let mut flat = Vec::new();
    for i in 0..1031 {
        flat.push((97 + (i % 26) as u8));
    }
    let fd = &flat[..];
    for floor in &[0, 1, 31, 32, 100, 777, 999, 1030] {
        for hit in &[*floor, *floor + 1, 32, 33, 500, 1000, 1030, 1031] {
            if *floor <= *hit && *hit <= fd.len() {
                assert_eq!(rfind_nl_after(fd, *floor, *hit), *floor);
            }
        }
    }
    // A newline deep in a long line must be found at exactly the last newline + 1.
    let mut one = Vec::new();
    for _i in 0..600 {
        one.push(b'x');
    }
    one.push(10);
    for _i in 0..600 {
        one.push(b'y');
    }
    one.push(10);
    for _i in 0..47 {
        one.push(b'z');
    }
    let od = &one[..];
    assert_eq!(od.len(), 1249);
    assert_eq!(rfind_nl_after(od, 0, od.len()), 1202);
    assert_eq!(rfind_nl_after(od, 601, od.len()), 1202);
    assert_eq!(rfind_nl_after(od, 0, 1200), 601);
    assert_eq!(rfind_nl_after(od, 610, 1240), 1202);
    assert_eq!(rfind_nl_after(od, 1220, od.len()), 1220);
}

#[test]
fn l2_pike_captures_keep_leftmost_first_slots_across_failing_branches() {
    let m = Matcher::compile("(a|ab)(c|bcd)(d*)", CompileOptions::default()).unwrap();
    assert!(matches!(m.captures_all("abcd")[0].group(0), Some((0, 4))));
    assert!(matches!(m.captures_all("abcd")[0].group(1), Some((0, 1))));
    assert!(matches!(m.captures_all("abcd")[0].group(2), Some((1, 4))));
    assert!(matches!(m.captures_all("abcd")[0].group(3), Some((4, 4))));
    let lazy = Matcher::compile("(a+?)(a+?)(a+)", CompileOptions::default()).unwrap();
    let c = &lazy.captures_all("aaaaa")[0];
    assert!(matches!(c.group(0), Some((0, 5))));
    assert!(matches!(c.group(1), Some((0, 1))));
    assert!(matches!(c.group(2), Some((1, 2))));
    assert!(matches!(c.group(3), Some((2, 5))));
    let alt = Matcher::compile("(?:(x)(y|yz)|(xz))(z)?", CompileOptions::default()).unwrap();
    let ca = &alt.captures_all("xyz")[0];
    assert!(matches!(ca.group(0), Some((0, 3))));
    assert!(matches!(ca.group(1), Some((0, 1))));
    assert!(matches!(ca.group(2), Some((1, 2))));
    assert!(ca.group(3).is_none());
    assert!(matches!(ca.group(4), Some((2, 3))));
    let raw = Matcher::compile(
        "(\\xff|[a-z]+?)(b|bc)?",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let rb = &pike_captures_all_bytes(&raw, b"\xffbc")[0];
    assert!(matches!(rb.group(0), Some((0, 2))));
    assert!(matches!(rb.group(1), Some((0, 1))));
    assert!(matches!(rb.group(2), Some((1, 2))));
    // The same captures through the Unicode PikeVM path and with many repeated positions.
    let mut big = String::new();
    for _i in 0..200 {
        big.push_str("ab");
    }
    let rep = Matcher::compile("(?:ab|a)(b+?)d?", CompileOptions::default()).unwrap();
    let always = format!("{big}c");
    let cr = rep.captures_all(&always);
    assert_eq!(cr.len(), 200);
    for i in 0..cr.len() {
        let g0 = cr[i].get(0);
        if let Some(s0) = g0 {
            assert!(s0.lo == i * 2 && s0.hi == i * 2 + 2);
        } else {
            unreachable!();
        }
        let g1 = cr[i].get(1);
        if let Some(s1) = g1 {
            assert!(s1.lo == i * 2 + 1 && s1.hi == i * 2 + 2);
        } else {
            unreachable!();
        }
    }
}

#[test]
fn l2_fwd64_inner_anchor_watermark_stays_linear_on_a_long_idle_line() {
    let m = Matcher::compile("[a-z_][a-z0-9_]{12,}foo", CompileOptions::default()).unwrap();
    assert!(m.fwd.trans.len() > 0 && m.un.trans.len() == 0 && m.accepts.len() <= 64);
    let mut no = Vec::new();
    for _i in 0..262_144 {
        no.push(b' ');
    }
    no.extend_from_slice("foo".as_bytes());
    let no_bytes = &no[..];
    let no_text = from_utf8_lossy(no_bytes);
    let mut yes = Vec::new();
    for _i in 0..262_144 {
        yes.push(b' ');
    }
    yes.extend_from_slice("abcdefghijklmfoo".as_bytes());
    let yes_bytes = &yes[..];
    let yes_text = from_utf8_lossy(yes_bytes);
    let t0 = now_ns();
    assert!(bytes_search_fwd64(&m, no_bytes, 0).is_none());
    assert!(find(&m, &no_text).is_none());
    assert!(matches!(
        bytes_search_fwd64(&m, yes_bytes, 0),
        Some(Span {
            lo: 262_144,
            hi: 262_160
        })
    ));
    assert!(matches!(
        find(&m, &yes_text),
        Some(Span {
            lo: 262_144,
            hi: 262_160
        })
    ));
    let dt = now_ns() - t0;
    assert!(dt < 2_000_000_000);
}

pub(crate) fn l2_spans_eq(a: &[Span], b: &[Span]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        let sa = a[i];
        let sb = b[i];
        if sa.lo != sb.lo || sa.hi != sb.hi {
            return false;
        }
    }
    true
}

pub(crate) fn l2_oracle_find_all(m: &Matcher, d: &[u8], out: &mut Vec<Span>) {
    out.clear();
    let mut at: usize = 0;
    let mut last_end: Option<usize> = None;
    while at <= d.len() {
        match search_at(m, d, at, false) {
            Some(sp) => {
                if sp.lo == sp.hi && last_end == Some(sp.hi) {
                    at = pike_step_empty_mode(d, sp.lo, m.prog.byte_mode);
                } else {
                    out.push(sp);
                    last_end = Some(sp.hi);
                    at = pike_advance_mode(d, sp, m.prog.byte_mode);
                }
            }
            None => {
                break;
            }
        }
    }
}

#[test]
fn l2_find_all_lead_exact_into_and_rarest_byte_exact_literal_match_search_at_across_boundaries_anchors_utf_8_and_fallbacks()
 {
    let mut got: Vec<Span> = Vec::new();
    let mut want: Vec<Span> = Vec::new();
    // Exact literal prefix lengths across byte/u32/u64/std.bytes.eq cutoffs (2,3,4,7,8,11,16,17,24).
    let pats: Vec<String> = vec![
        "ab".to_string(),
        "abc".to_string(),
        "abcd".to_string(),
        "abcdefg".to_string(),
        "abcdefgh".to_string(),
        "2026-12-10T".to_string(),
        "0123456789abcdef".to_string(),
        "0123456789abcdefG".to_string(),
        "0123456789abcdef01234567".to_string(),
        "ab[0-9]+".to_string(),
        "abcd[0-9]".to_string(),
        "abcdefgh[a-z]+".to_string(),
        "2026-12-10T[0-9]{2}:[0-9]{2}:[0-9]{2}Z".to_string(),
        "0123456789abcdef[0-9]".to_string(),
        "0123456789abcdefG[0-9]".to_string(),
        "0123456789abcdef01234567[0-9]".to_string(),
        "foo$".to_string(),
        "foo(bar)?".to_string(),
        "aaab".to_string(),
        "aba".to_string(),
        "foo\\b".to_string(),
    ];
    let mut hay = Vec::new();
    hay.extend_from_slice(
        "xxab12 xxabc xxabcd9 xxabcdefg xxabcdefghzz 2026-12-10T00:59:59Z ".as_bytes(),
    );
    hay.extend_from_slice(
        "0123456789abcdef3 0123456789abcdefG7 0123456789abcdef012345679 ".as_bytes(),
    );
    hay.extend_from_slice("aaaab ababa foo foobar foo".as_bytes());
    let hd = &hay[..];
    for p in &pats {
        let m = Matcher::compile_with_unicode(p, &ascii(), CompileOptions::default()).unwrap();
        got.clear();
        m.find_all_bytes_into(hd, &mut got);
        l2_oracle_find_all(&m, hd, &mut want);
        assert!(l2_spans_eq(&got, &want));
    }
    // 1-byte mismatch at every offset of an 11-byte literal (never false-positive).
    let m11 =
        Matcher::compile_with_unicode("2026-12-10T[0-9]", &ascii(), CompileOptions::default())
            .unwrap();
    let base11 = b"2026-12-10T5";
    for k in 0..11 {
        let mut buf11 = Vec::new();
        buf11.extend_from_slice(base11);
        buf11[k] = base11[k] ^ 1;
        got.clear();
        m11.find_all_bytes_into(&buf11[..], &mut got);
        assert_eq!(got.len(), 0);
    }
    // Boundary sweep across lengths 0..270 with match ending at the final legal byte.
    let m_ts =
        Matcher::compile_with_unicode("2026-12-10T[0-9]{2}", &ascii(), CompileOptions::default())
            .unwrap();
    let lit13 = b"2026-12-10T42";
    for len in 0..=270 {
        let mut b = Vec::with_capacity(len);
        for _i in 0..len {
            b.push(b'.');
        }
        if len >= 13 {
            let p0 = len - 13;
            for j in 0..13 {
                b[p0 + j] = lit13[j];
            }
        }
        got.clear();
        m_ts.find_all_bytes_into(&b[..], &mut got);
        l2_oracle_find_all(&m_ts, &b[..], &mut want);
        assert!(l2_spans_eq(&got, &want));
    }
    // Adaptive false_hits >= 32 fallback + decay across dense rarest-byte 'T' runs.
    let mut adv_t = Vec::new();
    for _i in 0..120 {
        adv_t.push(b'T');
    }
    adv_t.extend_from_slice("2026-12-10T11".as_bytes());
    for _i in 0..120 {
        adv_t.push(b'T');
    }
    adv_t.extend_from_slice("2026-12-10T22".as_bytes());
    got.clear();
    m_ts.find_all_bytes_into(&adv_t[..], &mut got);
    l2_oracle_find_all(&m_ts, &adv_t[..], &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 2);
    // Speculative budget resume: prior match not duplicated; long match after 300-byte run found.
    let m_long =
        Matcher::compile_with_unicode("foo[a-z]*bar", &ascii(), CompileOptions::default()).unwrap();
    let mut lb = Vec::new();
    lb.extend_from_slice("fooxbar foo".as_bytes());
    for _i in 0..300 {
        lb.push(b'z');
    }
    lb.extend_from_slice(" fooybar foo".as_bytes());
    for _i in 0..300 {
        lb.push(b'q');
    }
    lb.extend_from_slice("bar".as_bytes());
    got.clear();
    m_long.find_all_bytes_into(&lb[..], &mut got);
    l2_oracle_find_all(&m_long, &lb[..], &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 3);
    // Post-accept speculative tail (`ab([ab]*Z)?`) and failed conditional accept (`ab[a-z]*$`).
    let m_f1a =
        Matcher::compile_with_unicode("ab([ab]*Z)?", &ascii(), CompileOptions::default()).unwrap();
    let m_f1b =
        Matcher::compile_with_unicode("ab[a-z]*$", &ascii(), CompileOptions::default()).unwrap();
    let mut rep_ab = Vec::with_capacity(4000);
    for _i in 0..1000 {
        rep_ab.extend_from_slice("ab".as_bytes());
    }
    rep_ab.push(b'!');
    let rd = &rep_ab[..];
    got.clear();
    m_f1a.find_all_bytes_into(rd, &mut got);
    l2_oracle_find_all(&m_f1a, rd, &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 1000);
    got.clear();
    m_f1b.find_all_bytes_into(rd, &mut got);
    l2_oracle_find_all(&m_f1b, rd, &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 0);
    // Haystack length >= lit_len (11) but < min_bytes (13).
    got.clear();
    m_ts.find_all_bytes_into(b"2026-12-10T1", &mut got);
    assert_eq!(got.len(), 0);
    // Ill-formed UTF-8 (0xff) before prefix and valid multi-byte UTF-8 after prefix.
    let m_uni = Matcher::compile("foo.", CompileOptions::default()).unwrap();
    let mut ub = Vec::new();
    ub.push(0xff);
    ub.extend_from_slice("fooé".as_bytes());
    got.clear();
    m_uni.find_all_bytes_into(&ub[..], &mut got);
    l2_oracle_find_all(&m_uni, &ub[..], &mut want);
    assert!(l2_spans_eq(&got, &want));
}

#[test]
fn l2_dead_tail_checkpoint_cache_and_128b_simd_exact_scanner_match_search_at_across_edges() {
    let mut got: Vec<Span> = Vec::new();
    let mut want: Vec<Span> = Vec::new();
    // Dead-tail checkpointing: no Z, Z at end, Z in middle, and EOF anchor.
    let m_ab =
        Matcher::compile_with_unicode("ab([ab]*Z)?", &ascii(), CompileOptions::default()).unwrap();
    let m_eof =
        Matcher::compile_with_unicode("ab([ab]*$)?", &ascii(), CompileOptions::default()).unwrap();
    let mut buf_no = Vec::with_capacity(4096);
    for _i in 0..1600 {
        buf_no.extend_from_slice("ab".as_bytes());
    }
    buf_no.push(b'!');
    let dn = &buf_no[..];
    got.clear();
    m_ab.find_all_bytes_into(dn, &mut got);
    l2_oracle_find_all(&m_ab, dn, &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 1600);
    got.clear();
    m_eof.find_all_bytes_into(dn, &mut got);
    l2_oracle_find_all(&m_eof, dn, &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 1600);
    let mut buf_mid = Vec::with_capacity(4096);
    for _i in 0..800 {
        buf_mid.extend_from_slice("ab".as_bytes());
    }
    buf_mid.push(b'Z');
    for _i in 0..800 {
        buf_mid.extend_from_slice("ab".as_bytes());
    }
    buf_mid.push(b'!');
    let dm = &buf_mid[..];
    got.clear();
    m_ab.find_all_bytes_into(dm, &mut got);
    l2_oracle_find_all(&m_ab, dm, &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 801);
    // Exact 128B SIMD scanner: overlapping hits, 64/128 boundaries, long (>128B) literal, and dense rare byte.
    let m_aa = Matcher::compile_with_unicode("aa", &ascii(), CompileOptions::default()).unwrap();
    let m_aba = Matcher::compile_with_unicode("aba", &ascii(), CompileOptions::default()).unwrap();
    let m_the = Matcher::compile_with_unicode("the", &ascii(), CompileOptions::default()).unwrap();
    let mut long_s = Vec::with_capacity(140);
    for i in 0..135 {
        long_s.push((97 + (i % 23)) as u8);
    }
    let long_lit = to_str(&long_s[..]).unwrap();
    let m_long_lit =
        Matcher::compile_with_unicode(&long_lit, &ascii(), CompileOptions::default()).unwrap();
    for len in 60..=270 {
        let mut b = Vec::with_capacity(len);
        for i in 0..len {
            b.push(if (i % 5) == 0 {
                b'a'
            } else if (i % 7) == 0 {
                b'h'
            } else {
                b'x'
            });
        }
        if len >= 132 {
            b[126] = b't';
            b[127] = b'h';
            b[128] = b'e';
            b[62] = b'a';
            b[63] = b'b';
            b[64] = b'a';
            b[65] = b'b';
            b[66] = b'a';
            b[60] = b'a';
            b[61] = b'a';
        }
        let d = &b[..];
        got.clear();
        m_aa.find_all_bytes_into(d, &mut got);
        l2_oracle_find_all(&m_aa, d, &mut want);
        assert!(l2_spans_eq(&got, &want));
        got.clear();
        m_aba.find_all_bytes_into(d, &mut got);
        l2_oracle_find_all(&m_aba, d, &mut want);
        assert!(l2_spans_eq(&got, &want));
        got.clear();
        m_the.find_all_bytes_into(d, &mut got);
        l2_oracle_find_all(&m_the, d, &mut want);
        assert!(l2_spans_eq(&got, &want));
        assert_eq!(m_the.is_match_bytes_at(d, 0), (want.len() > 0));
        assert_eq!(
            m_the.is_match_bytes_at(d, 10),
            search_at(&m_the, d, 10, false).is_some()
        );
    }
    let mut ll_hay = Vec::with_capacity(600);
    for _i in 0..40 {
        ll_hay.push(b'.');
    }
    ll_hay.extend_from_slice(&long_s[..]);
    for _i in 0..150 {
        ll_hay.push(b'.');
    }
    ll_hay.extend_from_slice(&long_s[..]);
    let lld = &ll_hay[..];
    got.clear();
    m_long_lit.find_all_bytes_into(lld, &mut got);
    l2_oracle_find_all(&m_long_lit, lld, &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 2);
    assert!(m_long_lit.is_match_bytes_at(lld, 0) && m_long_lit.is_match_bytes_at(lld, 41));
    assert!(!m_long_lit.is_match_bytes_at(lld, 326));
    // Flat dense Aho-Corasick (plain, folded, <=3-first-byte skip, and word-wrapped).
    let mut needles = Vec::with_capacity(70);
    let mut skip_needles = Vec::with_capacity(70);
    for i in 0..70 {
        let p0 = (97 + (i % 10)) as u8;
        let p1 = (97 + ((i / 10) % 10)) as u8;
        let mut sb = Vec::new();
        sb.push(p0);
        sb.push(p1);
        sb.extend_from_slice("tok".as_bytes());
        needles.push(to_str(&sb[..]).unwrap());
        let mut kb = Vec::new();
        kb.push(if (i % 2) == 0 { b'q' } else { b'z' });
        kb.push(p0);
        kb.push(p1);
        kb.extend_from_slice("end".as_bytes());
        skip_needles.push(to_str(&kb[..]).unwrap());
    }
    let ac_p = match aho_build_fold(&needles.clone(), false) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    let ac_f = match aho_build_fold(&needles.clone(), true) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    let ac_s = match aho_build_fold(&skip_needles.clone(), false) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    let ah = b"........................................................................AAtok..bctok..zbcend..qaaend";
    assert!(matches!(
        ac_p.find_bytes_at(ah, 0),
        Some(Span { lo: 79, hi: 84 })
    ));
    assert!(matches!(
        ac_f.find_bytes_at(ah, 0),
        Some(Span { lo: 72, hi: 77 })
    ));
    assert!(matches!(
        ac_s.find_bytes_at(ah, 0),
        Some(Span { lo: 86, hi: 92 })
    ));
    assert!(
        ac_p.find_bytes_at(b"no matches anywhere inside this buffer at all", 0)
            .is_none()
    );
}

#[test]
fn l2_direct_256_entry_ascii_dfa_table_matches_fallback_across_ascii_utf_8_and_ill_formed_bytes() {
    let u = ascii();
    let mut got: Vec<Span> = Vec::new();
    let mut want: Vec<Span> = Vec::new();
    // Compact (direct table built) vs over-cap (direct table skipped) and word_mask 0/1.
    let m_whole =
        Matcher::compile_with_unicode("[a-z0-9]+(_[a-z0-9]+)*", &u, CompileOptions::default())
            .unwrap();
    let m_anch =
        Matcher::compile_with_unicode("^[a-zA-Z_]+[0-9]{2,4}$", &u, CompileOptions::default())
            .unwrap();
    let m_plain1 =
        Matcher::compile_with_unicode("[a-zA-Z_]{3}[0-9]{2,3}", &u, CompileOptions::default())
            .unwrap();
    let m_plain2 =
        Matcher::compile_with_unicode("\\b\\w{4,6}\\b", &u, CompileOptions::default()).unwrap();
    let m_plain2_u = Matcher::compile("\\b\\w{4,6}\\b", CompileOptions::default()).unwrap();
    let m_range =
        Matcher::compile_with_unicode("[a-z]{3}[0-9]{2}", &u, CompileOptions::default()).unwrap();
    let m_email = Matcher::compile_with_unicode(
        "[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\\.[a-zA-Z]{2,}",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let m_empty = Matcher::compile_with_unicode("a*", &u, CompileOptions::default()).unwrap();
    let m_b63 = Matcher::compile_with_unicode("[ab]{62}", &u, CompileOptions::default()).unwrap();
    let m_b65 = Matcher::compile_with_unicode("[ab]{65}", &u, CompileOptions::default()).unwrap();
    assert!(m_whole.fwd.direct.len() >= 512);
    assert!(m_plain1.un.direct.len() >= 512);
    assert!(m_plain2.un.direct.len() >= 512);
    assert!(m_plain2_u.un.direct.len() >= 512);
    assert!(m_range.un.direct.len() >= 512);
    assert!(m_email.un.direct.len() >= 512);
    assert!(m_empty.un.direct.len() >= 512);
    assert_eq!(m_b65.fwd.direct.len(), 0);
    // Direct vs cloned-without-direct (forces trans fallback on identical pattern).
    let inputs: &[&[u8]] = &[
        b"",
        b"a",
        b"abc12_def34",
        b"alpha_beta_99_end",
        b"alpha_beta_99_!",
        b"abc99 xyz1234 hello world! caf\xc3\xa912 na\xc3\xafve r\xc3\xa9sum\xc3\xa9",
        b"caf\xc3\xa9 ok \xffbad \x80\x81word12 a\xe2\x80\x94word \xf0\x9f\x98\x80test",
        b"line1\ncontact user+1@ex-ample.org and bad@x or a.b@c.co.uk\n\xff@foo.bar\n",
        b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        b"ababababababababababababababababababababababababababababababababab",
    ];
    let ms: &[Matcher] = &[
        m_whole,
        m_anch,
        m_plain1,
        m_plain2,
        m_plain2_u,
        m_range,
        m_email,
        m_empty,
        m_b63.clone(),
        m_b65,
    ];
    for m in ms {
        let mut fb = m.clone();
        fb.fwd.direct = Vec::new();
        fb.un.direct = Vec::new();
        for d in inputs {
            assert_eq!(matches_bytes(m, d), matches_bytes(&fb, d));
            assert_eq!(m.is_match_bytes_at(d, 0), fb.is_match_bytes_at(d, 0));
            if d.len() > 3 {
                assert_eq!(m.is_match_bytes_at(d, 3), fb.is_match_bytes_at(d, 3));
            }
            got.clear();
            m.find_all_bytes_into(d, &mut got);
            want.clear();
            fb.find_all_bytes_into(d, &mut want);
            assert!(l2_spans_eq(&got, &want));
        }
    }
    // Verify `b63` direct-cap boundary matches 62-byte run and rejects 61-byte run.
    let mut s61 = Vec::with_capacity(61);
    let mut s62 = Vec::with_capacity(62);
    for _ in 0..61 {
        s61.push(b'a');
    }
    for _ in 0..62 {
        s62.push(b'a');
    }
    assert!(!matches_bytes(&m_b63, &s61[..]) && matches_bytes(&m_b63, &s62[..]));
}

#[test]
fn l2_word_boundary_find_all_lead_exact_into_and_cached_probes_match_oracle() {
    let u = ascii();
    let mut got: Vec<Span> = Vec::new();
    let mut want: Vec<Span> = Vec::new();
    let m_wb =
        Matcher::compile_with_unicode("\\bSherlock\\b", &u, CompileOptions::default()).unwrap();
    let m_wbu = Matcher::compile("\\bSherlock\\b", CompileOptions::default()).unwrap();
    let m_cw = Matcher::compile(
        "Sherlock",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let m_nwb = Matcher::compile_with_unicode("\\Bfoo\\B", &u, CompileOptions::default()).unwrap();
    let m_end = Matcher::compile_with_unicode("ab\\b", &u, CompileOptions::default()).unwrap();
    let m_tail =
        Matcher::compile_with_unicode("\\bfoo([ab]*Z)?", &u, CompileOptions::default()).unwrap();
    assert!(matches!(m_wb.lead, LeadSkip::Exact { full: false, .. }));
    assert!(matches!(m_wbu.lead, LeadSkip::Exact { full: false, .. }));
    assert!(matches!(m_nwb.lead, LeadSkip::Exact { full: false, .. }));
    let hays: &[&[u8]] = &[b"Sherlock", b"Sherlock Sherlock!", b"xSherlock Sherlockx _Sherlock Sherlock_ Sherlock", b"xfooxfoox foo foox xfoo xfooy", b"ab abab xab abx", b"\xc3\xa9Sherlock Sherlock\xc3\xa9 \xe2\x80\x94Sherlock\xe2\x80\x94 \xffSherlock abc\x80Sherlock Sherlock\x80"];
    for m in &[m_wb.clone(), m_wbu, m_cw, m_nwb, m_end, m_tail.clone()] {
        for d in hays {
            got.clear();
            m.find_all_bytes_into(d, &mut got);
            l2_oracle_find_all(m, d, &mut want);
            assert!(l2_spans_eq(&got, &want));
            assert_eq!(m.is_match_bytes_at(d, 0), (want.len() > 0));
        }
    }
    // 64/128 B SIMD boundary sweep + speculative >256 B bailout.
    for len in 60..=270 {
        let mut b = Vec::with_capacity(len);
        for _ in 0..len {
            b.push(b'.');
        }
        if len >= 16 {
            let p0 = b"Sherlock";
            for k in 0..8 {
                b[k] = p0[k];
                b[len - 8 + k] = p0[k];
            }
        }
        if len >= 140 {
            let p0 = b"Sherlock";
            for k in 0..8 {
                b[60 + k] = p0[k];
                b[125 + k] = p0[k];
            }
            b[59] = b'a';
            b[133] = b'b';
        }
        let d = &b[..];
        got.clear();
        m_wb.find_all_bytes_into(d, &mut got);
        l2_oracle_find_all(&m_wb, d, &mut want);
        assert!(l2_spans_eq(&got, &want));
        assert_eq!(
            m_wb.is_match_bytes_at(d, 10),
            search_at(&m_wb, d, 10, false).is_some()
        );
    }
    let mut tb = Vec::with_capacity(700);
    tb.extend_from_slice("...foo".as_bytes());
    for _ in 0..200 {
        tb.extend_from_slice("ab".as_bytes());
    }
    tb.extend_from_slice(" fooZ end".as_bytes());
    let td = &tb[..];
    got.clear();
    m_tail.find_all_bytes_into(td, &mut got);
    l2_oracle_find_all(&m_tail, td, &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 2);
}

#[test]
fn l2_fused_teddy_prefilter_find_all_and_128b_folded_64b_merged_fat_scanners_match_oracle() {
    let u = ascii();
    let mut got: Vec<Span> = Vec::new();
    let mut want: Vec<Span> = Vec::new();
    let m_slim = Matcher::compile_with_unicode(
        "\\b(Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade)\\b",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let m_slim_u = Matcher::compile(
        "\\b(Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade)\\b",
        CompileOptions::default(),
    )
    .unwrap();
    let m_fat10 = Matcher::compile_with_unicode(
        "\\b(Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade|Twain|Hudson|Mycroft|Gregson)\\b",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let m_fat10_full = Matcher::compile_with_unicode(
        "Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade|Twain|Hudson|Mycroft|Gregson",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let m_fat16 = Matcher::compile_with_unicode("\\b(Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade|Twain|Hudson|Mycroft|Gregson|Baskerville|Stapleton|Milverton|Morstan|Sholto|Hopkins)\\b", &u, CompileOptions::default()).unwrap();
    let m_fold_pf = Matcher::compile_with_unicode(
        "(?i)\\b(sherlock|holmes|watson|adler)\\b",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let m_ov =
        Matcher::compile_with_unicode("(foo|foobar)[0-9]?", &u, CompileOptions::default()).unwrap();
    let m_bail =
        Matcher::compile_with_unicode("(foo|bar)([ab]*Z)?", &u, CompileOptions::default()).unwrap();
    let m_lit_fold =
        Matcher::compile_with_unicode("(?i)sherlock", &u, CompileOptions::default()).unwrap();
    let m_cw = Matcher::compile(
        "Sherlock|Watson",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_slim.has_teddy() && !m_slim.teddy_is_full());
    assert!(m_fat10.has_teddy() && !m_fat10.teddy_is_full());
    assert!(m_fat16.has_teddy() && !m_fat16.teddy_is_full());
    let mut b = Vec::with_capacity(2048);
    b.extend_from_slice("Sherlock Holmes! xWatson Mycroft123 ".as_bytes());
    for _ in 0..80 {
        b.extend_from_slice("... ".as_bytes());
    }
    b.extend_from_slice(
        "Adler Moriarty Lestrade Twain Hudson Mycroft Gregson Baskerville Hopkins ".as_bytes(),
    );
    b.extend_from_slice("SHERLOCK holmes WaTsOn foobar7 foo foo3 foobar ".as_bytes());
    b.extend_from_slice(
        b"\xc3\xa9Sherlock Watson\xc3\xa9 \xffWatson \xe2\x80\x94Holmes\xe2\x80\x94 ",
    );
    b.extend_from_slice("foo".as_bytes());
    for _ in 0..180 {
        b.extend_from_slice("ab".as_bytes());
    }
    b.extend_from_slice(" barabZ! Sherlock".as_bytes());
    let d = &b[..];
    for m in &[
        m_slim,
        m_slim_u,
        m_fat10.clone(),
        m_fat10_full.clone(),
        m_fat16,
        m_fold_pf,
        m_ov,
        m_bail,
        m_lit_fold.clone(),
        m_cw,
    ] {
        got.clear();
        m.find_all_bytes_into(d, &mut got);
        l2_oracle_find_all(m, d, &mut want);
        assert!(l2_spans_eq(&got, &want));
    }
    // Sweep 64/128 B boundaries for 128B lead_fold_next and 64B scan_fat3_merged_u32.
    for len in 60..=270 {
        let mut s = Vec::with_capacity(len);
        for _ in 0..len {
            s.push(b'.');
        }
        if len >= 200 {
            let p1 = b"ShErLoCk";
            let p2 = b"Gregson";
            for k in 0..8 {
                s[62 + k] = p1[k];
                s[126 + k] = p1[k];
            }
            for k in 0..7 {
                s[len - 7 + k] = p2[k];
            }
        }
        let sd = &s[..];
        got.clear();
        m_lit_fold.find_all_bytes_into(sd, &mut got);
        l2_oracle_find_all(&m_lit_fold, sd, &mut want);
        assert!(l2_spans_eq(&got, &want));
        got.clear();
        m_fat10_full.find_all_bytes_into(sd, &mut got);
        l2_oracle_find_all(&m_fat10_full, sd, &mut want);
        assert!(l2_spans_eq(&got, &want));
        got.clear();
        m_fat10.find_all_bytes_into(sd, &mut got);
        l2_oracle_find_all(&m_fat10, sd, &mut want);
        assert!(l2_spans_eq(&got, &want));
    }
    // match_dfa lazy-gate / take_n==0 / take_n==1 / lookahead + EOF assertions.
    let m_la =
        Matcher::compile_with_unicode("foo(?!b)[a-z]*$", &u, CompileOptions::default()).unwrap();
    assert!(
        matches_bytes(&m_la, b"foocaz")
            && !matches_bytes(&m_la, b"foobar")
            && !matches_bytes(&m_la, b"foobaz")
    );
    let m_nil = Matcher::compile_with_unicode("^$", &u, CompileOptions::default()).unwrap();
    assert!(matches_bytes(&m_nil, b"") && !matches_bytes(&m_nil, b"a"));
    let m_one = Matcher::compile_with_unicode("abcd", &u, CompileOptions::default()).unwrap();
    assert!(matches_bytes(&m_one, b"abcd") && !matches_bytes(&m_one, b"abce"));
    let m_blow_ok = match (|| {
        let _ = Matcher::compile_with_unicode("(a|b)*a(a|b){20}", &u, CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(m_blow_ok);
}

#[test]
fn l2_lead_exact_fast_path_matches_longest_endpoint_oracle_across_alternatives_boundaries_word_edges_and_256b_bail()
 {
    let u = ascii();
    let mut got: Vec<Span> = Vec::new();
    let mut want: Vec<Span> = Vec::new();
    // 1. Exact-lead fast path is leftmost-longest like every flat DFA (README): alternative order
    // cannot change the DFA span. Ordered Pike keeps leftmost-first priority on the same patterns.
    let m_ab1 = Matcher::compile_with_unicode("ab(.|.a)", &u, CompileOptions::default()).unwrap();
    let m_ab2 = Matcher::compile_with_unicode("ab(.a|.)", &u, CompileOptions::default()).unwrap();
    assert!(matches!(m_ab1.lead, LeadSkip::Exact { full: false, .. }));
    assert!(matches!(m_ab2.lead, LeadSkip::Exact { full: false, .. }));
    assert!(!m_ab1.uses_pike() && !m_ab1.has_teddy());
    assert!(!m_ab2.uses_pike() && !m_ab2.has_teddy());
    let mut base = Vec::with_capacity(69);
    for _ in 0..63 {
        base.push(b'.');
    }
    base.extend_from_slice("ab1ab2".as_bytes());
    let dbase = &base[..];
    got.clear();
    m_ab1.find_all_bytes_into(dbase, &mut got);
    l2_oracle_find_all(&m_ab1, dbase, &mut want);
    assert!(l2_spans_eq(&got, &want));
    assert!(got.len() == 1 && got[0].lo == 63 && got[0].hi == 67);
    assert!(m_ab1.is_match_bytes_at(dbase, 63));
    assert!(!m_ab1.is_match_bytes_at(dbase, 67));
    got.clear();
    m_ab2.find_all_bytes_into(dbase, &mut got);
    l2_oracle_find_all(&m_ab2, dbase, &mut want);
    assert!(l2_spans_eq(&got, &want));
    assert!(got.len() == 1 && got[0].lo == 63 && got[0].hi == 67);
    let pspans1 = pike_find_all_bytes(&m_ab1, dbase);
    assert_eq!(pspans1.len(), 2);
    assert!(pspans1[0].lo == 63 && pspans1[0].hi == 66);
    assert!(pspans1[1].lo == 66 && pspans1[1].hi == 69);
    let pspans2 = pike_find_all_bytes(&m_ab2, dbase);
    assert!(pspans2.len() == 1 && pspans2[0].lo == 63 && pspans2[0].hi == 67);
    // 2. `starts` = 63/64/65 boundary sweep for the 64-byte SIMD gate (`need = max(min_bytes, lit_len)`).
    let ab1 = b"ab1";
    for starts in 63..=65 {
        let hlen = starts + 2;
        let mut b = Vec::with_capacity(hlen);
        for _ in 0..hlen {
            b.push(b'.');
        }
        let d_abs = &b[..];
        got.clear();
        m_ab1.find_all_bytes_into(d_abs, &mut got);
        l2_oracle_find_all(&m_ab1, d_abs, &mut want);
        assert!(l2_spans_eq(&got, &want) && got.len() == 0);
        assert!(!m_ab1.is_match_bytes_at(d_abs, 0));
        l2_write_bytes(&mut b, hlen - 3, ab1);
        let d_hit = &b[..];
        got.clear();
        m_ab1.find_all_bytes_into(d_hit, &mut got);
        l2_oracle_find_all(&m_ab1, d_hit, &mut want);
        assert!(l2_spans_eq(&got, &want));
        assert!(got.len() == 1 && got[0].lo == hlen - 3 && got[0].hi == hlen);
        assert!(m_ab1.is_match_bytes_at(d_hit, 0));
        assert!(m_ab1.is_match_bytes_at(d_hit, hlen - 3));
    }
    // 3. Match straddling byte 64 in the SIMD slice.
    let m_cross =
        Matcher::compile_with_unicode("0123456789abcdef[0-9]", &u, CompileOptions::default())
            .unwrap();
    assert!(matches!(m_cross.lead, LeadSkip::Exact { full: false, .. }));
    let cross_lit = b"0123456789abcdef7";
    let mut cb = Vec::with_capacity(128);
    for _ in 0..128 {
        cb.push(b'.');
    }
    l2_write_bytes(&mut cb, 60, cross_lit);
    let dc = &cb[..];
    got.clear();
    m_cross.find_all_bytes_into(dc, &mut got);
    l2_oracle_find_all(&m_cross, dc, &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 1);
    assert!(got[0].lo == 60 && got[0].hi == 77);
    // 4. Word-boundary exact-lead (`has_w` word/non-word pre-stepped lanes), including a word
    // predecessor byte that must reject the start.
    let wb1 =
        Matcher::compile_with_unicode("\\bab(.|.a)\\b", &u, CompileOptions::default()).unwrap();
    let wb2 =
        Matcher::compile_with_unicode("\\bab(.a|.)\\b", &u, CompileOptions::default()).unwrap();
    assert!(matches!(wb1.lead, LeadSkip::Exact { full: false, .. }));
    assert!(matches!(wb2.lead, LeadSkip::Exact { full: false, .. }));
    let mut wbb = Vec::with_capacity(70);
    for _ in 0..63 {
        wbb.push(b'.');
    }
    wbb.extend_from_slice("ab1 ab2".as_bytes());
    let dwb = &wbb[..];
    for mm in &[wb1.clone(), wb2.clone()] {
        got.clear();
        mm.find_all_bytes_into(dwb, &mut got);
        l2_oracle_find_all(mm, dwb, &mut want);
        assert!(l2_spans_eq(&got, &want));
        assert_eq!(got.len(), 2);
        assert!(got[0].lo == 63 && got[0].hi == 66);
        assert!(got[1].lo == 67 && got[1].hi == 70);
        assert!(mm.is_match_bytes_at(dwb, 0));
    }
    wbb[62] = b'x';
    let dwb2 = &wbb[..];
    for mm in &[wb1.clone(), wb2] {
        got.clear();
        mm.find_all_bytes_into(dwb2, &mut got);
        l2_oracle_find_all(mm, dwb2, &mut want);
        assert!(l2_spans_eq(&got, &want));
        assert!(got.len() == 1 && got[0].lo == 67 && got[0].hi == 70);
    }
    // 5. Speculative 256-byte bail from `lead_exact_step` resumes at the candidate without
    // losing or duplicating matches (both no-accept and post-accept tails).
    let m_bail =
        Matcher::compile_with_unicode("ab[a-z]*bar", &u, CompileOptions::default()).unwrap();
    assert!(matches!(m_bail.lead, LeadSkip::Exact { full: false, .. }));
    let mut bb = Vec::with_capacity(368);
    for _ in 0..63 {
        bb.push(b'.');
    }
    bb.extend_from_slice("ab".as_bytes());
    for _ in 0..300 {
        bb.push(b'a');
    }
    bb.extend_from_slice("bar".as_bytes());
    let db = &bb[..];
    got.clear();
    m_bail.find_all_bytes_into(db, &mut got);
    l2_oracle_find_all(&m_bail, db, &mut want);
    assert!(l2_spans_eq(&got, &want));
    assert!(got.len() == 1 && got[0].lo == 63 && got[0].hi == 368);
    let fields = match m_bail.lead {
        LeadSkip::Exact { o1, c1, o2, c2, .. } => (o1, c1, o2, c2),
        _ => {
            unreachable!();
            (0, 0, 0, 0)
        }
    };
    let (o1, c1, o2, c2) = fields;
    let mut nb = Vec::with_capacity(366);
    for _ in 0..63 {
        nb.push(b'.');
    }
    nb.extend_from_slice("ab".as_bytes());
    for _ in 0..300 {
        nb.push(b'a');
    }
    nb.push(b'!');
    let dnb = &nb[..];
    let mut direct: Vec<Span> = Vec::new();
    let resume = find_all_lead_exact_into(&m_bail, dnb, o1, c1, o2, c2, &mut direct);
    assert!(resume == 63 && direct.len() == 0);
    got.clear();
    m_bail.find_all_bytes_into(dnb, &mut got);
    l2_oracle_find_all(&m_bail, dnb, &mut want);
    assert!(l2_spans_eq(&got, &want) && got.len() == 0);
    let m_bail2 =
        Matcher::compile_with_unicode("ab([a-z]*Z)?", &u, CompileOptions::default()).unwrap();
    assert!(matches!(m_bail2.lead, LeadSkip::Exact { full: false, .. }));
    let mut bb2 = Vec::with_capacity(366);
    for _ in 0..63 {
        bb2.push(b'.');
    }
    bb2.extend_from_slice("ab".as_bytes());
    for _ in 0..300 {
        bb2.push(b'a');
    }
    bb2.push(b'!');
    let db2 = &bb2[..];
    got.clear();
    m_bail2.find_all_bytes_into(db2, &mut got);
    l2_oracle_find_all(&m_bail2, db2, &mut want);
    assert!(l2_spans_eq(&got, &want));
    assert!(got.len() == 1 && got[0].lo == 63 && got[0].hi == 65);
}

pub(crate) fn l2_teddy_shape(m: &Matcher) -> (bool, bool, usize, bool) {
    match &m.teddy {
        Some(td) => (td.fat, td.tbl.has_c2, td.count, td.fold),
        None => (false, false, 0, false),
    }
}

pub(crate) fn l2_teddy_inline_c2(m: &Matcher) -> bool {
    match &m.teddy {
        Some(td) => td.tbl.inline_c2,
        None => false,
    }
}

#[test]
fn l2_inline_c2_fatteddy_simd_full_scan_and_prefilter_match_oracle_across_chunk_boundaries() {
    let u = ascii();
    let mut got: Vec<Span> = Vec::new();
    let mut want: Vec<Span> = Vec::new();
    let pat = "ERROR|WARN|NEEDLE_A|svc-07|svc-19|alpha|omega|theta|lambda|delta".to_string();
    let m = Matcher::compile_with_unicode(&pat, &u, CompileOptions::default()).unwrap();
    let m_wb = Matcher::compile_with_unicode(
        "\\b(ERROR|WARN|NEEDLE_A|svc-07|svc-19|alpha|omega|theta|lambda|delta)\\b",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    assert!(m.has_teddy() && m.teddy_is_full());
    assert!(m_wb.has_teddy() && !m_wb.teddy_is_full());
    let (fat10, c2_10, n10, fold10) = l2_teddy_shape(&m);
    assert!(fat10 && c2_10 && !fold10 && n10 == 10);
    let (fat10w, c2_10w, n10w, fold10w) = l2_teddy_shape(&m_wb);
    assert!(fat10w && c2_10w && !fold10w && n10w == 10);
    let mut b = Vec::with_capacity(1500);
    b.extend_from_slice(
        "xERROR WARNx NEEDLE_A svc-07 svc-19 alpha omega theta lambda delta ".as_bytes(),
    );
    for _ in 0..30 {
        b.extend_from_slice("....".as_bytes());
    }
    b.extend_from_slice(
        "ERRORWARN NEEDLE_A! svc-19 alpha-beta omega_theta lambda delta".as_bytes(),
    );
    for _ in 0..20 {
        b.extend_from_slice("z".as_bytes());
    }
    b.extend_from_slice(b"\xc3\xa9alpha\xc3\xa9 \xffomega \xe2\x80\x94theta\xe2\x80\x94 ");
    b.extend_from_slice("deltaWARN".as_bytes());
    let d = &b[..];
    for mm in &[m.clone(), m_wb.clone()] {
        got.clear();
        mm.find_all_bytes_into(d, &mut got);
        l2_oracle_find_all(mm, d, &mut want);
        assert!(l2_spans_eq(&got, &want));
    }
    let p24 = "aa0|aa1|aa2|aa3|ab0|ab1|ab2|ab3|ac0|ac1|ac2|ac3|ad0|ad1|ad2|ad3|ae0|ae1|ae2|ae3|af0|af1|ag0|ag1".to_string();
    let m24 = Matcher::compile_with_unicode(&p24, &u, CompileOptions::default()).unwrap();
    let m24_wb = Matcher::compile_with_unicode("\\b(aa0|aa1|aa2|aa3|ab0|ab1|ab2|ab3|ac0|ac1|ac2|ac3|ad0|ad1|ad2|ad3|ae0|ae1|ae2|ae3|af0|af1|ag0|ag1)\\b", &u, CompileOptions::default()).unwrap();
    assert!(m24.has_teddy() && m24.teddy_is_full());
    assert!(m24_wb.has_teddy() && !m24_wb.teddy_is_full());
    let (fat24, c2_24, n24, fold24) = l2_teddy_shape(&m24);
    assert!(fat24 && c2_24 && !fold24 && n24 == 24 && l2_teddy_inline_c2(&m24));
    let (fat24w, c2_24w, n24w, fold24w) = l2_teddy_shape(&m24_wb);
    assert!(fat24w && c2_24w && !fold24w && n24w == 24 && l2_teddy_inline_c2(&m24_wb));
    let mut b24 = Vec::with_capacity(400);
    b24.extend_from_slice("xx aa0 aa1 ab2 ac3 ad0 ae1 af1 ag1 aa9 xaa0 ab3 ac9 ".as_bytes());
    for _ in 0..50 {
        b24.extend_from_slice("....".as_bytes());
    }
    b24.extend_from_slice("ae3 af0 ag0 aa0".as_bytes());
    let d24 = &b24[..];
    for mm in &[m24.clone(), m24_wb.clone()] {
        got.clear();
        mm.find_all_bytes_into(d24, &mut got);
        l2_oracle_find_all(mm, d24, &mut want);
        assert!(l2_spans_eq(&got, &want));
    }
    let err = b"ERROR";
    for mm in &[m.clone(), m_wb.clone()] {
        for len in 0..=260 {
            let mut s = Vec::with_capacity(len);
            for i in 0..len {
                let ch: u8 = if (i % 11) == 0 {
                    b'E'
                } else if (i % 17) == 0 {
                    b'a'
                } else {
                    b'.'
                };
                s.push(ch);
            }
            if len >= 5 {
                for k in 0..5 {
                    s[len - 5 + k] = err[k];
                }
            }
            let sd = &s[..];
            got.clear();
            mm.find_all_bytes_into(sd, &mut got);
            l2_oracle_find_all(mm, sd, &mut want);
            assert!(l2_spans_eq(&got, &want));
        }
    }
    // Repeat the boundary sweep with the confirmed inline_c2 24-literal set and an in-set suffix.
    let suf = b"ag1";
    for mm in &[m24.clone(), m24_wb.clone()] {
        for len in 0..=260 {
            let mut s = Vec::with_capacity(len);
            for i in 0..len {
                let ch: u8 = if (i % 13) == 0 {
                    b'a'
                } else if (i % 19) == 0 {
                    b'c'
                } else {
                    b'.'
                };
                s.push(ch);
            }
            if len >= 3 {
                for k in 0..3 {
                    s[len - 3 + k] = suf[k];
                }
            }
            let sd = &s[..];
            got.clear();
            mm.find_all_bytes_into(sd, &mut got);
            l2_oracle_find_all(mm, sd, &mut want);
            assert!(l2_spans_eq(&got, &want));
        }
    }
}

#[test]
fn l2_fat_non_inline_teddy_prefilter_simd_scan_matches_oracle_across_32_64_128_boundaries() {
    let u = ascii();
    let mut got: Vec<Span> = Vec::new();
    let mut want: Vec<Span> = Vec::new();
    let pat = "\\b(aa|ab|ac|ad|ae|af|ag|ah|ai|aj|ak|al|am|an|ao|ap)\\b".to_string();
    let m = Matcher::compile_with_unicode(&pat, &u, CompileOptions::default()).unwrap();
    assert!(m.has_teddy() && !m.teddy_is_full());
    let (fat, c2, n, fold) = l2_teddy_shape(&m);
    assert!(fat && !c2 && !fold && n == 16 && !l2_teddy_inline_c2(&m));
    for len in 0..=160 {
        let mut s = Vec::with_capacity(len);
        for _ in 0..len {
            s.push(b'.');
        }
        if len >= 2 {
            s[len - 2] = b'a';
            s[len - 1] = b'k';
        }
        let sd = &s[..];
        got.clear();
        m.find_all_bytes_into(sd, &mut got);
        l2_oracle_find_all(&m, sd, &mut want);
        assert!(l2_spans_eq(&got, &want));
    }
    let units: &[String] = &[
        "ak".to_string(),
        "ap".to_string(),
        "xak".to_string(),
        "akx".to_string(),
        "akak".to_string(),
        "aa".to_string(),
        "ac".to_string(),
    ];
    let mut b = Vec::with_capacity(360);
    for _ in 0..120 {
        b.push(b'.');
    }
    for ui in 0..units.len() {
        b.extend_from_slice((&units[ui]).as_bytes());
        b.push(b'.');
    }
    for _ in 0..40 {
        b.push(b'.');
    }
    for _ in 0..30 {
        b.extend_from_slice("ab.".as_bytes());
    }
    let d = &b[..];
    got.clear();
    m.find_all_bytes_into(d, &mut got);
    l2_oracle_find_all(&m, d, &mut want);
    assert!(l2_spans_eq(&got, &want));
}

pub(crate) fn l2_zero_alloc_find_all(m: &Matcher, hay: &[u8], out: &mut Vec<Span>) -> usize {
    heap_budget(0, || {
        out.clear();
        m.find_all_bytes_into(hay, out);
        out.len()
    })
}

pub(crate) fn l2_write_bytes(dst: &mut Vec<u8>, off: usize, src: &[u8]) {
    if off + src.len() > dst.len() {
        return;
    }
    for k in 0..src.len() {
        dst[off + k] = src[k];
    }
}

#[test]
fn l2_exact_simd_tail_resume_guards_at_starts_across_32_64_128_256_boundaries() {
    let u = ascii();
    let mut got: Vec<Span> = Vec::new();
    let mut want: Vec<Span> = Vec::new();
    // Direct at == starts (110 + 20 == 130) and at > starts (125 + 20 == 145 > 130) cases
    // where find_all_exact_rare_into exits the 128 B loop past `starts`.
    let lit20 = "abcdefghijklmnopqrst".to_string();
    let lit20_b = b"abcdefghijklmnopqrst";
    let m20 = Matcher::compile_with_unicode(&lit20, &u, CompileOptions::default()).unwrap();
    let m20_fold =
        Matcher::compile_with_unicode("(?i)abcdefghijklmnopqrst", &u, CompileOptions::default())
            .unwrap();
    let m20_lead =
        Matcher::compile_with_unicode("abcdefghijklmnopqrst[a-z]*", &u, CompileOptions::default())
            .unwrap();
    for pos in &[108, 110, 120, 125, 127, 128, 129] {
        let mut b = Vec::with_capacity(149);
        for _ in 0..149 {
            b.push(b'.');
        }
        l2_write_bytes(&mut b, *pos, lit20_b);
        let d = &b[..];
        got.clear();
        m20.find_all_bytes_into(d, &mut got);
        assert!(got.len() == 1 && got[0].lo == *pos && got[0].hi == *pos + 20);
        assert!(m20.is_match_bytes_at(d, 0));
        assert!(m20.is_match_bytes_at(d, *pos));
        assert!(!m20.is_match_bytes_at(d, *pos + 1));
        assert!(m20_fold.is_match_bytes_at(d, 0));
        assert!(!m20_fold.is_match_bytes_at(d, *pos + 1));
        got.clear();
        m20_lead.find_all_bytes_into(d, &mut got);
        l2_oracle_find_all(&m20_lead, d, &mut want);
        assert!(l2_spans_eq(&got, &want));
    }
    // Sweep literal lengths (including overlapping and long literals) across exact boundary `starts`.
    let lits: [String; 7] = [
        "aa".to_string(),
        "aba".to_string(),
        "xyz1234".to_string(),
        "0123456789abcdef".to_string(),
        "abcdefghijklmnopqrst".to_string(),
        "0123456789abcdefghijklmnopqrstuv".to_string(),
        "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKL".to_string(),
    ];
    let start_grid: [usize; 16] = [
        31, 32, 33, 63, 64, 65, 127, 128, 129, 130, 191, 192, 193, 255, 256, 257,
    ];
    for li in 0..7 {
        let lit = &lits[li];
        let lb = lit.as_bytes();
        let n = lb.len();
        let m = Matcher::compile_with_unicode(lit, &u, CompileOptions::default()).unwrap();
        let mut mut_fold_b = Vec::with_capacity(n + 4);
        mut_fold_b.extend_from_slice("(?i)".as_bytes());
        mut_fold_b.extend_from_slice(lit.as_bytes());
        let mf = Matcher::compile_with_unicode(
            &to_str(&mut_fold_b[..]).unwrap(),
            &u,
            CompileOptions::default(),
        )
        .unwrap();
        for si in 0..16 {
            let starts = start_grid[si];
            let hlen = starts + n - 1;
            let mut b = Vec::with_capacity(hlen);
            for _ in 0..hlen {
                b.push(b'_');
            }
            // Absent hit: exercises exact `at == starts` exit without scalar tail.
            let d0 = &b[..];
            got.clear();
            m.find_all_bytes_into(d0, &mut got);
            assert_eq!(got.len(), 0);
            assert!(!m.is_match_bytes_at(d0, 0));
            assert!(!mf.is_match_bytes_at(d0, 0));
            // Place a hit at the very last valid start (`starts - 1`) and straddling the 128 B boundary.
            if starts > 128 {
                l2_write_bytes(&mut b, 127, lb);
                let ds = &b[..];
                got.clear();
                m.find_all_bytes_into(ds, &mut got);
                l2_oracle_find_all(&m, ds, &mut want);
                assert!(l2_spans_eq(&got, &want));
                assert!(m.is_match_bytes_at(ds, 0));
            }
            l2_write_bytes(&mut b, starts - 1, lb);
            if starts >= 64 {
                l2_write_bytes(&mut b, 63, lb);
            }
            let d1 = &b[..];
            got.clear();
            m.find_all_bytes_into(d1, &mut got);
            l2_oracle_find_all(&m, d1, &mut want);
            assert!(l2_spans_eq(&got, &want));
            assert!(m.is_match_bytes_at(d1, 0));
            assert!(mf.is_match_bytes_at(d1, 0));
        }
    }
    // All-overlapping `'a'` run across exact 128..=132 start counts for `"aa"` and `"aba"`.
    let m_aa = Matcher::compile_with_unicode("aa", &u, CompileOptions::default()).unwrap();
    let m_aba = Matcher::compile_with_unicode("aba", &u, CompileOptions::default()).unwrap();
    for hlen in 128..=136 {
        let mut ba = Vec::with_capacity(hlen);
        let mut bb = Vec::with_capacity(hlen);
        for i in 0..hlen {
            ba.push(b'a');
            bb.push(if (i & 1) == 0 { b'a' } else { b'b' });
        }
        let da = &ba[..];
        got.clear();
        m_aa.find_all_bytes_into(da, &mut got);
        assert_eq!(got.len(), hlen / 2);
        let db = &bb[..];
        got.clear();
        m_aba.find_all_bytes_into(db, &mut got);
        l2_oracle_find_all(&m_aba, db, &mut want);
        assert!(l2_spans_eq(&got, &want));
    }
}

#[test]
fn l2_match_dfa_intern_grows_before_each_insertion_on_single_row_fan_out_and_bounds_probing() {
    let u = ascii();
    let arms = "a9|b9|c9|d9|e9|f9|g9|h9|i9|j9|k9|l9|m9|n9|o9|p9|q9|r9|s9|t9|u9|v9|w9|x9|y9|z9|A9|B9|C9|D9|E9|F9|G9|H9|I9|J9|K9|L9|M9|N9|O9|P9|Q9|R9|S9|T9|U9|V9|W9|X9".to_string();
    // Prefix lengths 25..=35 hit `states.len() == 32` (`32 * 2 == 64`, still in the initial
    // 64-slot index) immediately before inserting 50 distinct successor states in one row.
    for pref in 25..=35 {
        let mut pb = Vec::with_capacity(200);
        for _ in 0..pref {
            pb.push(b'0');
        }
        pb.push(b'(');
        pb.extend_from_slice((&arms).as_bytes());
        pb.push(b')');
        let pat = to_str(&pb[..]).unwrap();
        let m = Matcher::compile_with_unicode(&pat, &u, CompileOptions::default()).unwrap();
        assert!(m.accepts.len() > 64);
        let mut ok1 = Vec::with_capacity(pref + 2);
        for _ in 0..pref {
            ok1.push(b'0');
        }
        ok1.extend_from_slice("a9".as_bytes());
        let mut ok2 = Vec::with_capacity(pref + 2);
        for _ in 0..pref {
            ok2.push(b'0');
        }
        ok2.extend_from_slice("X9".as_bytes());
        let mut bad = Vec::with_capacity(pref + 2);
        for _ in 0..pref {
            bad.push(b'0');
        }
        bad.extend_from_slice("Y9".as_bytes());
        assert!(matches_bytes(&m, &ok1[..]));
        assert!(matches_bytes(&m, &ok2[..]));
        assert!(!matches_bytes(&m, &bad[..]));
    }
    // Direct `intern_cloned` / `intern` growth from a 64-slot table across 120 distinct states,
    // plus empty and saturated tables verifying bounded probing never spins.
    let mut states: Vec<Vec<usize>> = Vec::new();
    let mut index = vec![0; 64];
    for i in 0..120 {
        let item = vec![i];
        let id: usize = if (i & 1) == 0 {
            intern_cloned(&mut states, &mut index, &item)
        } else {
            intern(&mut states, &mut index, item)
        };
        assert_eq!(id, i);
    }
    assert!(index.len() >= 256);
    for i in 0..120 {
        let item = vec![i];
        assert_eq!(intern_cloned(&mut states, &mut index, &item), i);
    }
    let mut st_empty: Vec<Vec<usize>> = Vec::new();
    let mut idx_empty: Vec<usize> = Vec::new();
    assert_eq!(intern_cloned(&mut st_empty, &mut idx_empty, &vec![7]), 0);
    let mut idx_full = vec![1; 8];
    assert_eq!(intern_cloned(&mut st_empty, &mut idx_full, &vec![9]), 1);
    assert_eq!(st_empty.len(), 2);
}

#[test]
fn l2_find_all_bytes_into_dead_tail_cache_allocates_zero_and_keeps_adv_ab_exact_and_fast() {
    let u = ascii();
    let m_a = Matcher::compile_with_unicode("a(b*Z)?", &u, CompileOptions::default()).unwrap();
    let m_ab = Matcher::compile_with_unicode("ab([ab]*Z)?", &u, CompileOptions::default()).unwrap();
    let mut out: Vec<Span> = Vec::new();
    out.reserve(20000);
    let mut want: Vec<Span> = Vec::new();
    // Exact trigger boundary: `a` + 512 `b`s (and with trailing `Z`, plus 2048 `b`s).
    let mut ab512 = Vec::with_capacity(513);
    ab512.push(b'a');
    for _ in 0..512 {
        ab512.push(b'b');
    }
    let d512 = &ab512[..];
    let a0 = heap_allocs();
    assert_eq!(l2_zero_alloc_find_all(&m_a, d512, &mut out), 1);
    assert_eq!(heap_allocs(), a0);
    assert!(out[0].lo == 0 && out[0].hi == 1);
    let mut sc = m_a.scratch();
    let a1 = heap_allocs();
    out.clear();
    m_a.find_all_bytes_into_scratch(d512, &mut sc, &mut out);
    assert!(heap_allocs() == a1 && out.len() == 1);
    let mut ab512z = Vec::with_capacity(514);
    ab512z.extend_from_slice(d512);
    ab512z.push(b'Z');
    let d512z = &ab512z[..];
    assert_eq!(l2_zero_alloc_find_all(&m_a, d512z, &mut out), 1);
    assert!(out[0].lo == 0 && out[0].hi == 514);
    // `ab([ab]*Z)?` vs 8 KiB (`ab` x 4096) and 32 KiB (`ab` x 16384, adaptive stride > 16).
    let mut h8k = Vec::with_capacity(8192);
    for _ in 0..4096 {
        h8k.extend_from_slice("ab".as_bytes());
    }
    let d8k = &h8k[..];
    let a2 = heap_allocs();
    assert_eq!(l2_zero_alloc_find_all(&m_ab, d8k, &mut out), 4096);
    assert_eq!(heap_allocs(), a2);
    assert!(out[0].lo == 0 && out[0].hi == 2);
    assert!(out[4095].lo == 8190 && out[4095].hi == 8192);
    l2_oracle_find_all(&m_ab, d8k, &mut want);
    assert!(l2_spans_eq(&out, &want));
    let mut h32k = Vec::with_capacity(32768);
    for _ in 0..16384 {
        h32k.extend_from_slice("ab".as_bytes());
    }
    let d32k = &h32k[..];
    let a3 = heap_allocs();
    assert_eq!(l2_zero_alloc_find_all(&m_ab, d32k, &mut out), 16384);
    assert_eq!(heap_allocs(), a3);
    assert!(out[0].lo == 0 && out[0].hi == 2);
    assert!(out[16383].lo == 32766 && out[16383].hi == 32768);
}

pub(crate) fn l2_zero_alloc_un_window(m: &Matcher, d: &[u8], from: usize) -> FwdStep {
    heap_budget(0, || str_un_window(m, d, from))
}

#[test]
fn l2_match_un__and_fwdstep_distinguish_nomatch_match_0_empty_zero_width_std_u64_max_and_overflow()
{
    let u = ascii();
    let empty = b"";
    // 1. Empty haystack & zero-width matches across plain (direct + compact), range, skip, lead, inner, teddy.
    let m_plain = Matcher::compile_with_unicode("a*b?", &u, CompileOptions::default()).unwrap();
    let mut m_plain_fb = m_plain.clone();
    m_plain_fb.un.direct = Vec::new();
    let m_need = Matcher::compile_with_unicode("ab[0-9]+", &u, CompileOptions::default()).unwrap();
    let m_range =
        Matcher::compile_with_unicode("[a-z]{3}[0-9]{2}", &u, CompileOptions::default()).unwrap();
    let mut m_range_fb = m_range.clone();
    m_range_fb.un.direct = Vec::new();
    let m_skip = Matcher::compile_with_unicode("q[0-9]{2}", &u, CompileOptions::default()).unwrap();
    let m_inner = Matcher::compile_with_unicode(
        "[a-z0-9._%+-]+@[a-z0-9.-]+\\.[a-z]{2,}",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let m_teddy =
        Matcher::compile_with_unicode("(alpha|beta)[0-9]+", &u, CompileOptions::default()).unwrap();
    let m_wb =
        Matcher::compile_with_unicode("\\b\\w{3,5}\\b", &u, CompileOptions::default()).unwrap();
    let mut m_wb_fb = m_wb.clone();
    m_wb_fb.un.direct = Vec::new();
    // Zero-width match at start == 0 on empty haystack -> Match(0), never NoMatch.
    assert_eq!(str_un_window(&m_plain, empty, 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_plain_fb, empty, 0), FwdStep::Match(0));
    assert_eq!(match_un_plain(&m_plain, empty, 0, true), FwdStep::Match(0));
    assert_eq!(
        match_un_plain(&m_plain_fb, empty, 0, true),
        FwdStep::Match(0)
    );
    assert_eq!(
        str_fwd_longest(&m_plain, empty, 0, usize::MAX),
        FwdStep::Match(0)
    );
    // Non-empty match on empty haystack and from > d.len (including std.u64.MAX) -> NoMatch.
    assert_eq!(str_un_window(&m_need, empty, 0), FwdStep::NoMatch);
    assert_eq!(str_un_window(&m_range, empty, 0), FwdStep::NoMatch);
    assert_eq!(str_un_window(&m_range_fb, empty, 0), FwdStep::NoMatch);
    assert_eq!(str_un_window(&m_skip, empty, 0), FwdStep::NoMatch);
    assert_eq!(str_un_window(&m_inner, empty, 0), FwdStep::NoMatch);
    assert_eq!(str_un_window(&m_teddy, empty, 0), FwdStep::NoMatch);
    assert_eq!(str_un_window(&m_wb, empty, 0), FwdStep::NoMatch);
    assert_eq!(str_un_window(&m_wb_fb, empty, 0), FwdStep::NoMatch);
    assert_eq!(
        str_un_window(&m_plain, b"xyz", usize::MAX),
        FwdStep::NoMatch
    );
    assert_eq!(
        str_un_window(&m_need, b"ab12", usize::MAX),
        FwdStep::NoMatch
    );
    assert_eq!(str_un_window(&m_need, b"ab12", 5), FwdStep::NoMatch);
    assert_eq!(str_un_window(&m_plain, b"xyz", 3), FwdStep::Match(3));
    assert_eq!(str_un_window(&m_plain, b"xyz", 0), FwdStep::Match(0));
    // Match starting strictly at 0 -> Match(0) (distinct from NoMatch and Overflow).
    assert_eq!(str_un_window(&m_need, b"ab99", 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_range, b"abc12", 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_range_fb, b"abc12", 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_skip, b"q42", 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_inner, b"a@b.co", 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_teddy, b"alpha1", 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_wb, b"cat!", 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_wb_fb, b"cat!", 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_wb, b"abcdef", 0), FwdStep::NoMatch);
    assert_eq!(str_un_window(&m_wb_fb, b"abcdef", 0), FwdStep::NoMatch);
    // Misses across all prefilter kinds.
    assert_eq!(str_un_window(&m_need, b"zzzzzz", 0), FwdStep::NoMatch);
    assert_eq!(
        str_un_window(&m_range, b"123456789012345678901234567890", 0),
        FwdStep::NoMatch
    );
    assert_eq!(
        str_un_window(&m_range_fb, b"123456789012345678901234567890", 0),
        FwdStep::NoMatch
    );
    assert_eq!(str_un_window(&m_skip, b"pppppp", 0), FwdStep::NoMatch);
    assert_eq!(
        str_un_window(&m_inner, b"no-at-sign-here-at-all-0123456789abcdef", 0),
        FwdStep::NoMatch
    );
    assert_eq!(
        str_un_window(&m_teddy, b"gamma1 delta2", 0),
        FwdStep::NoMatch
    );
    // 2. Invalid table guard: bool mode returns NoMatch, window mode returns Overflow.
    let mut m_bad_compact = m_skip.clone();
    m_bad_compact.un.direct = Vec::new();
    m_bad_compact.un.trans = Vec::new();
    assert_eq!(
        match_un_plain(&m_bad_compact, b"q42", 0, false),
        FwdStep::Overflow
    );
    assert_eq!(
        match_un_plain(&m_bad_compact, b"q42", 0, true),
        FwdStep::NoMatch
    );
    assert_eq!(
        match_un_skip(&m_bad_compact, b"q42", 0, false),
        FwdStep::Overflow
    );
    assert_eq!(
        match_un_skip(&m_bad_compact, b"q42", 0, true),
        FwdStep::NoMatch
    );
    let mut m_bad_direct = m_range.clone();
    m_bad_direct.un.direct = vec![0; 513];
    assert_eq!(
        match_un_plain(&m_bad_direct, b"abc12", 0, false),
        FwdStep::Overflow
    );
    assert_eq!(
        match_un_plain(&m_bad_direct, b"abc12", 0, true),
        FwdStep::NoMatch
    );
    assert_eq!(
        match_un_range(&m_bad_direct, b"abc12", 0, b'a', 25, false),
        FwdStep::Overflow
    );
    assert_eq!(
        match_un_range(&m_bad_direct, b"abc12", 0, b'a', 25, true),
        FwdStep::NoMatch
    );
    assert_eq!(
        match_un_lead(&m_bad_compact, b"ab99", 0, false),
        FwdStep::Overflow
    );
    assert_eq!(
        match_un_lead(&m_bad_compact, b"ab99", 0, true),
        FwdStep::NoMatch
    );
    assert_eq!(
        match_un_inner_seeded(&m_bad_compact, b"a@b.co", 0, 1, false),
        FwdStep::Overflow
    );
    assert_eq!(
        match_un_inner_seeded(&m_bad_compact, b"a@b.co", 0, 1, true),
        FwdStep::NoMatch
    );
    assert_eq!(
        match_un_inner_seeded(&m_bad_direct, b"a@b.co", 0, 1, false),
        FwdStep::Overflow
    );
    assert_eq!(
        match_un_inner_seeded(&m_bad_direct, b"a@b.co", 0, 1, true),
        FwdStep::NoMatch
    );
    if let Some(td) = &m_teddy.teddy {
        assert_eq!(
            match_un_teddy(&m_bad_compact, td, b"alpha1", 0, false),
            FwdStep::Overflow
        );
        assert_eq!(
            match_un_teddy(&m_bad_compact, td, b"alpha1", 0, true),
            FwdStep::NoMatch
        );
    } else {
        unreachable!();
    }
    // Trigger inner_ready (>= 32B) with both direct and compact inner-seeded scans.
    let mut m_inner_fb = m_inner.clone();
    m_inner_fb.un.direct = Vec::new();
    let inner_hit = b"a@b.co                                  ";
    assert_eq!(str_un_window(&m_inner, inner_hit, 0), FwdStep::Match(0));
    assert_eq!(str_un_window(&m_inner_fb, inner_hit, 0), FwdStep::Match(0));
    let inner_mid = b"                                  a@b.co";
    assert!(matches!(
        str_un_window(&m_inner, inner_mid, 0),
        FwdStep::Match(_)
    ));
    assert!(matches!(
        str_un_window(&m_inner_fb, inner_mid, 0),
        FwdStep::Match(_)
    ));
    let mut m_bad_win2 = m_wb.clone();
    m_bad_win2.un.accepts = vec![0; 2];
    assert_eq!(
        match_un_plain_direct_win2(&m_bad_win2, b"cat", 0),
        FwdStep::Overflow
    );
    // 3. Forward step-budget and Teddy 256-byte speculative-budget Overflow vs NoMatch vs Match.
    let m_long = Matcher::compile_with_unicode("a+Z", &u, CompileOptions::default()).unwrap();
    let mut as80 = Vec::with_capacity(81);
    for _ in 0..80 {
        as80.push(b'a');
    }
    let d80 = &as80[..];
    assert_eq!(str_fwd_longest(&m_long, d80, 0, 16), FwdStep::Overflow);
    assert_eq!(
        str_fwd_longest(&m_long, d80, 0, usize::MAX),
        FwdStep::NoMatch
    );
    as80.push(b'Z');
    assert_eq!(
        str_fwd_longest(&m_long, &as80[..], 0, usize::MAX),
        FwdStep::Match(81)
    );
    let m_tlong =
        Matcher::compile_with_unicode("(alpha|beta)[a-z]+Z", &u, CompileOptions::default())
            .unwrap();
    let mut t_buf = Vec::with_capacity(270);
    t_buf.extend_from_slice("alpha".as_bytes());
    for _ in 0..10 {
        t_buf.push(b'a');
    }
    assert_eq!(
        teddy_pf_verify_fwd(&m_tlong, &t_buf[..], 0),
        FwdStep::NoMatch
    );
    for _ in 0..255 {
        t_buf.push(b'a');
    }
    assert_eq!(
        teddy_pf_verify_fwd(&m_tlong, &t_buf[..], 0),
        FwdStep::Overflow
    );
    assert_eq!(
        teddy_pf_verify_fwd(&m_tlong, b"alphaaaaaaZ", 0),
        FwdStep::Match(11)
    );
    let empty_ck: &[usize] = &[];
    let mut saw_dead = false;
    let mut m_bad_fwd = m_long.clone();
    m_bad_fwd.fwd.trans = Vec::new();
    assert_eq!(
        str_fwd_longest_cached(
            &m_bad_fwd,
            b"aZ",
            0,
            empty_ck,
            DEAD_CK_MIN_SHIFT,
            &mut saw_dead
        ),
        FwdStep::Overflow
    );
    assert_eq!(
        str_fwd_longest_cached(
            &m_long,
            b"aaa",
            0,
            empty_ck,
            DEAD_CK_MIN_SHIFT,
            &mut saw_dead
        ),
        FwdStep::NoMatch
    );
    assert_eq!(
        str_fwd_longest_cached(
            &m_long,
            b"aaaZ",
            0,
            empty_ck,
            DEAD_CK_MIN_SHIFT,
            &mut saw_dead
        ),
        FwdStep::Match(4)
    );
    // 4. Zero heap allocations across str_un_window returning FwdStep.
    let a0 = heap_allocs();
    assert_eq!(
        l2_zero_alloc_un_window(&m_range, b"11111abc12", 0),
        FwdStep::Match(5)
    );
    assert_eq!(
        l2_zero_alloc_un_window(&m_range, b"1111199999", 0),
        FwdStep::NoMatch
    );
    assert_eq!(
        l2_zero_alloc_un_window(&m_bad_compact, b"q42", 0),
        FwdStep::Overflow
    );
    assert_eq!(heap_allocs(), a0);
}

pub(crate) fn l2_scalar_run_eq(
    d: &[u8],
    lo_a: &[u8; 32],
    lo_b: &[u8; 32],
    same_ab: bool,
    min_run: usize,
    got: &[Span],
) -> bool {
    let mut want: Vec<Span> = Vec::new();
    let mut open = usize::MAX;
    for i in 0..d.len() {
        let in_a = ascii_nib_hit(&*lo_a, d[i]);
        let in_b = if same_ab {
            in_a
        } else {
            ascii_nib_hit(&*lo_b, d[i])
        };
        if open != usize::MAX {
            if !in_b {
                if i - open >= min_run {
                    want.push(Span { lo: open, hi: i });
                }
                open = if in_a { i } else { usize::MAX };
            }
        } else if in_a {
            open = i;
        }
    }
    if open != usize::MAX && d.len() - open >= min_run {
        want.push(Span {
            lo: open,
            hi: d.len(),
        });
    }
    l2_spans_eq(got, &want)
}

#[test]
fn w1_ascii_nibble_run_pike_sole_line_lazy_accel_aho_nibble_skip_and_scanner_walk_parity() {
    // 1. ASCII nibble run & skip_idle_nib_wide across 32..=128 boundaries, overlaps, and non-ASCII/ill-formed bytes.
    let mut lo_d: [u8; 32] = [0; 32];
    let mut lo_u: [u8; 32] = [0; 32];
    let mut lo_l: [u8; 32] = [0; 32];
    for b in 48..58 {
        ascii_nib_add(&mut lo_d, b as u8);
    }
    for b in 65..91 {
        ascii_nib_add(&mut lo_u, b as u8);
    }
    for b in 97..123 {
        ascii_nib_add(&mut lo_l, b as u8);
    }
    let mut got: Vec<Span> = Vec::new();
    let mut b = Vec::with_capacity(140);
    for n in 32..=128 {
        b.clear();
        for i in 0..n {
            let m = (i * 7 + n) % 19;
            if m < 4 {
                b.push((48 + (i % 10)) as u8);
            } else if m < 6 {
                b.push((65 + (i % 26)) as u8);
            } else if m < 10 {
                b.push((97 + (i % 26)) as u8);
            } else if m == 10 {
                b.push(0xc3);
            } else if m == 11 {
                b.push(0xa9);
            } else if m == 12 {
                b.push(0xff);
            } else {
                b.push(46);
            }
        }
        let d = &b[..];
        got.clear();
        find_all_ascii_run_masks_into(d, &lo_d, &lo_d, true, 1, &mut got);
        assert!(l2_scalar_run_eq(d, &lo_d, &lo_d, true, 1, &got));
        got.clear();
        find_all_ascii_run_masks_into(d, &lo_d, &lo_d, true, 3, &mut got);
        assert!(l2_scalar_run_eq(d, &lo_d, &lo_d, true, 3, &got));
        got.clear();
        find_all_ascii_run_masks_into(d, &lo_u, &lo_l, false, 2, &mut got);
        assert!(l2_scalar_run_eq(d, &lo_u, &lo_l, false, 2, &got));
        let sk = skip_idle_nib_wide(d, 0, &lo_d);
        let mut exp = d.len();
        for i in 0..d.len() {
            if d[i] >= 128 || ascii_nib_hit(&lo_d, d[i]) {
                exp = i;
                break;
            }
        }
        assert_eq!(sk, exp);
    }
    // 2. PikeVM lazy/greedy accel_kind 6/7 & accel_sole_line: alternation, LF, UTF-8, ill-formed bytes, (?s).
    let p_lazy = pike_unicode("a.*?bc[0-9]+").unwrap();
    let p_alt = pike_unicode("a.*?bc[0-9]+|a").unwrap();
    let p_dotall = pike_unicode("(?s)a.*?bc[0-9]+").unwrap();
    assert!(p_lazy.prog.accel_kind == 6 && p_lazy.prog.accel_sole_line);
    assert!(p_alt.prog.accel_kind == 6 && !p_alt.prog.accel_sole_line);
    assert!(p_dotall.prog.accel_kind == 7 && !p_dotall.prog.accel_sole_line);
    let mut wl = p_lazy.work();
    let mut wa = p_alt.work();
    let mut wd = p_dotall.work();
    let s1 = "xx a 1234567890123456789012345678901234567890\nbc9 a bc7".to_string();
    assert!(matches!(
        find_first_bytes(&p_lazy, &mut wl, s1.as_bytes(), 0),
        Some(Span { lo: 50, hi: 55 })
    ));
    assert!(matches!(
        find_first_bytes(&p_alt, &mut wa, s1.as_bytes(), 0),
        Some(Span { lo: 3, hi: 4 })
    ));
    assert!(matches!(
        find_first_bytes(&p_dotall, &mut wd, s1.as_bytes(), 0),
        Some(Span { lo: 3, hi: 49 })
    ));
    let mut bad = Vec::new();
    bad.extend_from_slice("a".as_bytes());
    bad.push(0xff);
    bad.extend_from_slice("bc1 abc2".as_bytes());
    assert!(matches!(
        find_first_bytes(&p_lazy, &mut wl, &bad[..], 0),
        Some(Span { lo: 6, hi: 10 })
    ));
    // 3. Aho-Corasick ASCII nibble skip (plain + folded) and non-ASCII disable.
    let mut ns: Vec<String> = Vec::new();
    for k in 0..70 {
        ns.push(format!("q{k}x"));
    }
    ns.push("m_hit".to_string());
    ns.push("n_hit".to_string());
    ns.push("p_hit".to_string());
    ns.push("r_hit".to_string());
    let ac_p = match aho_build(&ns) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    let ac_f = match aho_build_fold(&ns, true) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(ac_p.first_nib_ok && ac_f.first_nib_ok);
    let pad = "........................................".to_string();
    assert!(matches!(
        ac_p.find_bytes_at(format!("{pad}m_hit..").as_bytes(), 0),
        Some(Span { lo: 40, hi: 45 })
    ));
    assert!(
        ac_p.find_bytes_at(format!("{pad}M_HIT..").as_bytes(), 0)
            .is_none()
    );
    assert!(matches!(
        ac_f.find_bytes_at(format!("{pad}M_HIT..").as_bytes(), 0),
        Some(Span { lo: 40, hi: 45 })
    ));
    let u_ns: Vec<String> = vec![
        "a1".to_string(),
        "b1".to_string(),
        "c1".to_string(),
        "d1".to_string(),
        "é1".to_string(),
    ];
    let ac_u = match aho_build(&u_ns) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(!ac_u.first_nib_ok);
    assert!(matches!(
        ac_u.find_bytes_at(format!("{pad}é1").as_bytes(), 0),
        Some(Span { lo: 40, hi: 43 })
    ));
    // 4. Scanner walk ASCII fast path vs UTF-8, truncated open piece, and ill-formed byte.
    let sc = pattern_unicode("\\p{L}+|[\\s\\S]").unwrap();
    assert_eq!(pieces(&sc, "abc_é東😀!"), "abc|_|é東|😀|!");
    let mut tr = Vec::new();
    tr.extend_from_slice("hi".as_bytes());
    tr.push(0xc3);
    assert_eq!(end(&scanner(&sc), &tr[..], 0), 2);
    assert!(matches!(end_open(&scanner(&sc), &tr[..], 2), Cut::Pending));
}

#[test]
fn w2_aho_flat_fold_mirror_nib_freq_gate_and_4x_unroll_boundaries() {
    // 26-letter alphabet exceeds nib_freq (1200), disabling nibble skip and hitting the 4x unroll.
    let alpha: [String; 26] = [
        "a_0".to_string(),
        "b_1".to_string(),
        "c_2".to_string(),
        "d_3".to_string(),
        "e_4".to_string(),
        "f_5".to_string(),
        "g_6".to_string(),
        "h_7".to_string(),
        "i_8".to_string(),
        "j_9".to_string(),
        "k_0".to_string(),
        "l_1".to_string(),
        "m_2".to_string(),
        "n_3".to_string(),
        "o_4".to_string(),
        "p_5".to_string(),
        "q_6".to_string(),
        "r_7".to_string(),
        "s_8".to_string(),
        "t_9".to_string(),
        "u_0".to_string(),
        "v_1".to_string(),
        "w_2".to_string(),
        "x_3".to_string(),
        "y_4".to_string(),
        "z_5".to_string(),
    ];
    let mut ns = Vec::with_capacity(26);
    for i in 0..26 {
        ns.push(alpha[i].clone());
    }
    let ac_p = match aho_build_fold(&ns, false) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    let ac_f = match aho_build_fold(&ns, true) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(!ac_p.first_nib_ok && !ac_f.first_nib_ok);
    // Match at every offset 0..=11 (all mod-4 phases) plus lengths 0..=2.
    assert!(ac_f.find_bytes_at("".as_bytes(), 0).is_none());
    assert!(ac_f.find_bytes_at("A_".as_bytes(), 0).is_none());
    let mut b = Vec::new();
    for off in 0..12 {
        b.clear();
        for _k in 0..off {
            b.push(46);
        }
        b.extend_from_slice("M_2..".as_bytes());
        assert!(ac_p.find_bytes_at(&b[..], 0).is_none());
        match ac_f.find_bytes_at(&b[..], 0) {
            Some(sp) => {
                assert!(sp.lo == off && sp.hi == off + 3);
            }
            None => {
                unreachable!();
            }
        }
    }
    // Single-letter folded prefix (first_n == 0 when fold) routes through AhoCorasick.find_plain with A..Z mirrored.
    let ps: Vec<String> = vec!["alpha".to_string(), "anchor".to_string()];
    let ac_pf = match aho_build_fold(&ps, true) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(ac_pf.fold && ac_pf.first_n == 0 && ac_pf.first_nib_ok);
    assert!(matches!(
        ac_pf.find_bytes_at(
            "........................................AnChOr!".as_bytes(),
            0
        ),
        Some(Span { lo: 40, hi: 46 })
    ));
    // Leftmost-first tie-breaking preserved under 4x unroll and folding.
    let mut ov = Vec::with_capacity(28);
    for i in 0..26 {
        ov.push(alpha[i].clone());
    }
    ov.push("ab".to_string());
    ov.push("abc".to_string());
    let ac_ov = match aho_build_fold(&ov, true) {
        Some(v) => v,
        None => {
            unreachable!();
            return;
        }
    };
    assert!(matches!(
        ac_ov.find_bytes_at("....ABC".as_bytes(), 0),
        Some(Span { lo: 4, hi: 6 })
    ));
    // Direct Pure coverage of find_all_ascii_run_range_into (hi_bail, max_run, from > 0) and ascii_run_chain_ok.
    let mut lo_w: [u8; 32] = [0; 32];
    for c in 97..123 {
        ascii_nib_add(&mut lo_w, c as u8);
    }
    let mut out: Vec<Span> = Vec::new();
    let mut rb = Vec::new();
    for _i in 0..27 {
        rb.push(32);
    }
    rb.extend_from_slice("abcde".as_bytes());
    rb.push(0xc3);
    rb.push(0xa9);
    assert!(
        find_all_ascii_run_range_into(&rb[..], 0, &lo_w, &lo_w, true, 5, 5, true, &mut out) == 27
            && out.len() == 0
    );
    let r2 = "................................ ab abcd abcdef".to_string();
    out.clear();
    assert_eq!(
        find_all_ascii_run_range_into(r2.as_bytes(), 4, &lo_w, &lo_w, true, 2, 4, true, &mut out),
        r2.len() + 1
    );
    assert!(out.len() == 2 && out[0].lo == 33 && out[1].hi == 40);
    let mut ft: [u16; 768] = [DDEAD_ENTRY; 768];
    for c in 97..123 {
        ft[512 + c] = 0xc200;
    }
    assert!(ascii_run_chain_ok(
        &ft[..768],
        &lo_w,
        2,
        3,
        2,
        0xc000,
        0xc200
    ));
    ft[512 + 97] = 0x8200;
    assert!(!ascii_run_chain_ok(
        &ft[..768],
        &lo_w,
        2,
        3,
        2,
        0xc000,
        0xc200
    ));
}

#[test]
fn w2_ascii_unicode_run_simd_word_bounds_utf8_bail_and_guard_discrimination() {
    let opts_u = CompileOptions {
        budget: BudgetMode::Runtime,
        ..CompileOptions::default()
    };
    let opts_a = CompileOptions {
        unicode: false,
        budget: BudgetMode::Runtime,
        ..CompileOptions::default()
    };
    let m_d = Matcher::compile("\\d+", opts_u).unwrap();
    let m_w5 = Matcher::compile("\\b\\w{5}\\b", opts_u).unwrap();
    let m_w24 = Matcher::compile("\\b\\w{2,4}\\b", opts_u).unwrap();
    let m_a5 = Matcher::compile("[a-z]{5,}", opts_u).unwrap();
    let m_l5 = Matcher::compile("\\p{L}{5,}", opts_u).unwrap();
    let m_ti = Matcher::compile("\\p{Lu}\\p{Ll}+", opts_u).unwrap();
    let m_eol = Matcher::compile("(?m)[a-z]{5,}$", opts_u).unwrap();
    let m_sub = Matcher::compile("\\b[a-z]{5}\\b", opts_a).unwrap();
    let mut out: Vec<Span> = Vec::new();
    // 1. \b\w{5}\b: exact 5 at byte 27..32 immediately followed by multi-byte UTF-8 word char (6 chars -> miss).
    let mut b = Vec::new();
    for _i in 0..27 {
        b.push(32);
    }
    b.extend_from_slice("abcde".as_bytes());
    b.push(0xc3);
    b.push(0xa9);
    // "abcdeé"
    b.extend_from_slice(" 12345 héllo 123456 xy".as_bytes());
    let d1 = &b[..];
    out.clear();
    m_w5.find_all_bytes_into(d1, &mut out);
    // Expect "12345" (35..40) and "héllo" (41..47); NOT "abcde", NOT "123456".
    assert!(
        out.len() == 2
            && (out[0].lo == 35 && out[0].hi == 40)
            && (out[1].lo == 41 && out[1].hi == 47)
    );
    // 2. \d+ across 32-byte boundary with ill-formed byte and Arabic-Indic digit (U+0661 = D9 A1).
    let mut b2 = Vec::new();
    for _i in 0..30 {
        b2.push(46);
    }
    b2.extend_from_slice("12".as_bytes());
    b2.push(0xff);
    b2.extend_from_slice("34 ".as_bytes());
    b2.push(0xd9);
    b2.push(0xa1);
    for _i in 0..160 {
        b2.push(46);
    }
    b2.extend_from_slice("99".as_bytes());
    out.clear();
    m_d.find_all_bytes_into(&b2[..], &mut out);
    assert!(
        out.len() == 4
            && (out[0].lo == 30 && out[0].hi == 32)
            && (out[1].lo == 33 && out[1].hi == 35)
    );
    assert!((out[2].lo == 36 && out[2].hi == 38) && (out[3].lo == 198 && out[3].hi == 200));
    // 3. \p{L}{5,} vs [a-z]{5,}: "abcdé" matches \p{L}{5,} (6 bytes) and not [a-z]{5,}.
    let s3 = "................................ abcd abcdé abcde abcdef".to_string();
    out.clear();
    m_a5.find_all_bytes_into(s3.as_bytes(), &mut out);
    assert!(
        out.len() == 2
            && (out[0].lo == 45 && out[0].hi == 50)
            && (out[1].lo == 51 && out[1].hi == 57)
    );
    out.clear();
    m_l5.find_all_bytes_into(s3.as_bytes(), &mut out);
    assert!(out.len() == 3 && (out[0].lo == 38 && out[0].hi == 44));
    // 4. \p{Lu}\p{Ll}+ dense UTF-8 bailout to direct DFA and ASCII re-match.
    let s4 = "ééé Aé ééé Éa ééé Hello ................................ World".to_string();
    out.clear();
    m_ti.find_all_bytes_into(s4.as_bytes(), &mut out);
    assert!(
        out.len() == 4
            && (out[0].lo == 7 && out[0].hi == 10)
            && (out[3].lo == 68 && out[3].hi == 73)
    );
    // 5. \b\w{2,4}\b bounds.
    let s5 = "................................ a ab abc abcd abcde 99".to_string();
    out.clear();
    m_w24.find_all_bytes_into(s5.as_bytes(), &mut out);
    assert!(
        out.len() == 4
            && (out[0].lo == 35 && out[0].hi == 37)
            && (out[3].lo == 53 && out[3].hi == 55)
    );
    // 6. Negative guards: (?m)[a-z]{5,}$ must not match mid-line; \b[a-z]{5}\b must not match 1abcde.
    let s6 = "................................ hello world\n1abcde abcde".to_string();
    out.clear();
    m_eol.find_all_bytes_into(s6.as_bytes(), &mut out);
    assert!(
        out.len() == 2
            && (out[0].lo == 39 && out[0].hi == 44)
            && (out[1].lo == 52 && out[1].hi == 57)
    );
    out.clear();
    m_sub.find_all_bytes_into(s6.as_bytes(), &mut out);
    assert!(out.len() == 3 && (out[2].lo == 52 && out[2].hi == 57));
    // 7. 128 B backoff re-entry + 2-bail handoff (start_at > 0) + left-adjacent "éabcde" for \b\w{5}\b and \p{Lu}\p{Ll}+.
    let mut bw = Vec::new();
    for _i in 0..10 {
        bw.push(32);
    }
    bw.push(0xc3);
    bw.push(0xa9);
    bw.extend_from_slice(" hello ".as_bytes());
    for _i in 0..120 {
        bw.push(32);
    }
    bw.extend_from_slice("world  delta ".as_bytes());
    for _i in 0..25 {
        bw.push(32);
    }
    bw.push(0xc3);
    bw.push(0xa9);
    bw.extend_from_slice("abcde ".as_bytes());
    bw.push(0xc3);
    bw.push(0xa9);
    bw.extend_from_slice("1234 apple ".as_bytes());
    for _i in 0..200 {
        bw.push(32);
    }
    bw.extend_from_slice("zebra".as_bytes());
    out.clear();
    m_w5.find_all_bytes_into(&bw[..], &mut out);
    assert!(
        out.len() == 6
            && out[0].lo == 13
            && out[0].hi == 18
            && out[1].lo == 139
            && out[1].hi == 144
    );
    assert!(out[2].lo == 146 && out[2].hi == 151 && out[3].lo == 185 && out[3].hi == 191);
    assert!(out[4].lo == 192 && out[4].hi == 197 && out[5].lo == 398 && out[5].hi == 403);
    let mut bt = Vec::new();
    for _i in 0..10 {
        bt.push(32);
    }
    bt.push(0xc3);
    bt.push(0xa9);
    bt.extend_from_slice(" First ".as_bytes());
    for _i in 0..120 {
        bt.push(32);
    }
    bt.extend_from_slice("Second  Third ".as_bytes());
    for _i in 0..25 {
        bt.push(32);
    }
    bt.push(0xc3);
    bt.push(0xa9);
    bt.extend_from_slice("Hello ".as_bytes());
    bt.push(0xc3);
    bt.push(0x89);
    bt.extend_from_slice("abcde ".as_bytes());
    bt.push(0xc3);
    bt.push(0xa9);
    bt.extend_from_slice("abcde ".as_bytes());
    for _i in 0..200 {
        bt.push(32);
    }
    bt.extend_from_slice("World".as_bytes());
    assert!(m_w5.un.direct.len() >= 512 && m_ti.un.direct.len() >= 512);
    out.clear();
    m_ti.find_all_bytes_into(&bt[..], &mut out);
    assert!(
        out.len() == 6
            && out[0].lo == 13
            && out[0].hi == 18
            && out[1].lo == 139
            && out[1].hi == 145
    );
    assert!(out[2].lo == 147 && out[2].hi == 152 && out[3].lo == 180 && out[3].hi == 185);
    assert!(out[4].lo == 186 && out[4].hi == 193 && out[5].lo == 402 && out[5].hi == 407);
    // 8. Left-adjacent "éabcde" directly at a 32-byte block boundary.
    let mut bl = Vec::new();
    for _i in 0..32 {
        bl.push(32);
    }
    bl.push(0xc3);
    bl.push(0xa9);
    bl.extend_from_slice("abcde abcde".as_bytes());
    out.clear();
    m_w5.find_all_bytes_into(&bl[..], &mut out);
    assert!(out.len() == 1 && out[0].lo == 40 && out[0].hi == 45);
    out.clear();
    m_l5.find_all_bytes_into(&bl[..], &mut out);
    assert!(
        out.len() == 2 && out[0].lo == 32 && out[0].hi == 39 && out[1].lo == 40 && out[1].hi == 45
    );
}

#[test]
fn w2_lead_byte_lead_fold_dead_tail_bailout_and_slow_2_thread_parity() {
    let opts_u = CompileOptions {
        budget: BudgetMode::Runtime,
        ..CompileOptions::default()
    };
    let opts_a = CompileOptions {
        unicode: false,
        budget: BudgetMode::Runtime,
        ..CompileOptions::default()
    };
    let mut out: Vec<Span> = Vec::new();
    // 1. <[^>]{1,20}> builds fwd.direct even when unanchored flat DFA blew budget.
    let m_tag = Matcher::compile("<[^>]{1,20}>", opts_u).unwrap();
    assert!(!m_tag.has_flat_dfa() && m_tag.fwd.direct.len() >= 512);
    let st = "x <> <a1> <café> <<ok> <12345678901234567890> <123456789012345678901> <unclosed"
        .to_string();
    out.clear();
    m_tag.find_all_bytes_into(st.as_bytes(), &mut out);
    assert!(
        out.len() == 4
            && (out[0].lo == 5 && out[0].hi == 9)
            && (out[1].lo == 10 && out[1].hi == 17)
    );
    assert!((out[2].lo == 18 && out[2].hi == 23) && (out[3].lo == 24 && out[3].hi == 46));
    // 2. Single-letter folded lead vs non-folded 2-byte lead and #hex with inner prefilter.
    let m_f1 = Matcher::compile("[aA][0-9]+", opts_a).unwrap();
    let m_2b = Matcher::compile("[ab][0-9]+", opts_a).unwrap();
    let m_hex = Matcher::compile("#[0-9a-fA-F]{6}", opts_u).unwrap();
    out.clear();
    m_f1.find_all_bytes_into("x a1 A2 b3 B4".as_bytes(), &mut out);
    assert_eq!(out.len(), 2);
    out.clear();
    m_2b.find_all_bytes_into("x a1 A2 b3 B4".as_bytes(), &mut out);
    assert!(out.len() == 2 && (out[1].lo == 8 && out[1].hi == 10));
    out.clear();
    m_hex.find_all_bytes_into("no #12345 #1a2B3c #g00000".as_bytes(), &mut out);
    assert!(out.len() == 1 && (out[0].lo == 10 && out[0].hi == 17));
    // 3. DEAD_CK_TRIGGER bailout after an earlier match, at cand == 0, and with un-emitted pending best.
    let m_bail = Matcher::compile("a(?:x|y)*c", opts_a).unwrap();
    assert!(
        matches!(m_bail.lead, LeadSkip::None)
            && m_bail.fwd.direct.len() >= 512
            && m_bail.un.direct.len() >= 512
    );
    let mut bb = Vec::new();
    bb.extend_from_slice("ac a".as_bytes());
    for _j in 0..600 {
        bb.push(120);
    }
    bb.extend_from_slice("b axc".as_bytes());
    out.clear();
    m_bail.find_all_bytes_into(&bb[..], &mut out);
    assert!(
        out.len() == 2
            && (out[0].lo == 0 && out[0].hi == 2)
            && (out[1].lo == 606 && out[1].hi == 609)
    );
    let mut bb0 = Vec::new();
    bb0.extend_from_slice("a".as_bytes());
    for _j in 0..600 {
        bb0.push(120);
    }
    bb0.extend_from_slice("b axc".as_bytes());
    out.clear();
    m_bail.find_all_bytes_into(&bb0[..], &mut out);
    assert!(out.len() == 1 && out[0].lo == 603 && out[0].hi == 606);
    let m_best = Matcher::compile("a(?:x+c)?", opts_a).unwrap();
    assert!(matches!(m_best.lead, LeadSkip::None) && m_best.fwd.direct.len() >= 512);
    let mut bp = Vec::new();
    bp.extend_from_slice("z a".as_bytes());
    for _j in 0..600 {
        bp.push(120);
    }
    bp.extend_from_slice("b axc".as_bytes());
    out.clear();
    m_best.find_all_bytes_into(&bp[..], &mut out);
    assert!(
        out.len() == 2 && out[0].lo == 2 && out[0].hi == 3 && out[1].lo == 605 && out[1].hi == 608
    );
    // 4. LeadSkip.Fold { full: false }: [Tt]he\b, (?-u)(?i)foo[0-9]+, and folded DEAD_CK_TRIGGER bailout.
    let m_the = Matcher::compile("[Tt]he\\b", opts_u).unwrap();
    out.clear();
    m_the.find_all_bytes_into("The the THE them theé the".as_bytes(), &mut out);
    assert!(
        out.len() == 3
            && (out[0].lo == 0 && out[0].hi == 3)
            && (out[1].lo == 4 && out[1].hi == 7)
            && (out[2].lo == 23 && out[2].hi == 26)
    );
    let m_foo = Matcher::compile("(?-u)(?i)foo[0-9]+", opts_u).unwrap();
    assert!(
        matches!(m_foo.lead, LeadSkip::Fold { full: false, .. }) && m_foo.fwd.direct.len() >= 512
    );
    out.clear();
    m_foo.find_all_bytes_into(".. foo1 FOO23 fOo bar Foo9".as_bytes(), &mut out);
    assert!(
        out.len() == 3
            && out[0].lo == 3
            && out[0].hi == 7
            && out[1].lo == 8
            && out[1].hi == 13
            && out[2].lo == 22
            && out[2].hi == 26
    );
    let m_fb = Matcher::compile("(?-u)(?i)foo(?:x|y)*c", opts_u).unwrap();
    assert!(
        matches!(m_fb.lead, LeadSkip::Fold { full: false, .. }) && m_fb.fwd.direct.len() >= 512
    );
    let mut bf = Vec::new();
    bf.extend_from_slice("fooc Foo".as_bytes());
    for _j in 0..600 {
        bf.push(120);
    }
    bf.extend_from_slice("b fOoxc".as_bytes());
    out.clear();
    m_fb.find_all_bytes_into(&bf[..], &mut out);
    assert!(
        out.len() == 2 && out[0].lo == 0 && out[0].hi == 4 && out[1].lo == 610 && out[1].hi == 615
    );
    // 5. Slow 2-thread shifted ftrans path: 70-arm (?i) alternation (younger-only accept, 3-thread break, !use_ft).
    let mut pat = "(?i)abcd|bcd|cd|ab".to_string();
    for k in 0..68 {
        pat.push_str(&format!("|zz{k}q"));
    }
    let m_slow = Matcher::compile(&pat, opts_a).unwrap();
    let ss =
        "................................................................ xx AB abcd BCD cD xx"
            .to_string();
    out.clear();
    m_slow.find_all_bytes_into(ss.as_bytes(), &mut out);
    assert!(
        out.len() == 4
            && (out[0].lo == 68 && out[0].hi == 70)
            && (out[1].lo == 71 && out[1].hi == 75)
    );
    assert!((out[2].lo == 76 && out[2].hi == 79) && (out[3].lo == 80 && out[3].hi == 82));
    // Younger-only match (pqrx|qr on PQRz vs PQRX) and 3-thread break (abcdz|bcdy|cd on ABCD/ABCDZ/ABCDY).
    let mut pat2 = "(?i)pqrx|qr|abcdz|bcdy|cd".to_string();
    for k in 0..68 {
        pat2.push_str(&format!("|zz{k}q"));
    }
    let m_ov = Matcher::compile(&pat2, opts_a).unwrap();
    assert!(
        m_ov.accepts.len() > 64
            && m_ov.un.trans.len() == 0
            && m_ov.fwd.trans.len() > 0
            && matches!(m_ov.lead, LeadSkip::None)
            && matches!(m_ov.inner, InnerSkip::None)
            && m_ov.teddy.is_none()
    );
    let s_ov = "................................................................ PQRz PQRX ABCD ABCDZ ABCDY xxxx".to_string();
    out.clear();
    m_ov.find_all_bytes_into(s_ov.as_bytes(), &mut out);
    assert!(
        out.len() == 5 && out[0].lo == 66 && out[0].hi == 68 && out[1].lo == 70 && out[1].hi == 74
    );
    assert!(
        out[2].lo == 77
            && out[2].hi == 79
            && out[3].lo == 80
            && out[3].hi == 85
            && out[4].lo == 87
            && out[4].hi == 91
    );
    // Single-shot find / find_at and d.len() < 64 exercise the restored !use_ft 1-thread next_sl path.
    assert!(l2_span_eq(
        find(&m_ov, &s_ov),
        Some(Span { lo: 66, hi: 68 })
    ));
    assert!(l2_span_eq(
        find_at(&m_ov, &s_ov, 68),
        Some(Span { lo: 70, hi: 74 })
    ));
    assert!(l2_span_eq(
        find_at(&m_ov, &s_ov, 74),
        Some(Span { lo: 77, hi: 79 })
    ));
    assert!(l2_span_eq(find_at(&m_ov, &s_ov, 92), None));
    assert!(l2_span_eq(
        find(&m_ov, "....PQRz.."),
        Some(Span { lo: 5, hi: 7 })
    ));
    out.clear();
    m_ov.find_all_bytes_into(".. PQRz PQRX ABCD ABCDY ..".as_bytes(), &mut out);
    assert!(
        out.len() == 4 && out[0].lo == 4 && out[0].hi == 6 && out[1].lo == 8 && out[1].hi == 12
    );
    assert!(out[2].lo == 15 && out[2].hi == 17 && out[3].lo == 19 && out[3].hi == 23);
}

#[test]
fn find_all_reuses_prog_lead_when_unanchored_dfa_overflows_and_matches_find_all_slow_into() {
    let opts_rt = CompileOptions {
        budget: BudgetMode::Runtime,
        ..CompileOptions::default()
    };
    let mut out_fast: Vec<Span> = Vec::new();
    let mut out_slow: Vec<Span> = Vec::new();
    // 1. Forward-only exact-lead DFA whose unanchored table overflowed while `fwd` stayed flat.
    let m_bd = Matcher::compile("Sherlock.{0,20}Holmes", opts_rt).unwrap();
    assert!(!m_bd.has_flat_dfa() && m_bd.un.trans.len() == 0 && m_bd.fwd.trans.len() > 0);
    assert!(
        matches!(m_bd.lead, LeadSkip::None)
            && matches!(m_bd.prog.lead, LeadSkip::Exact { full: false, .. })
    );
    let mut hb = Vec::with_capacity(400);
    for _ in 0..40 {
        hb.push(b'.');
    }
    hb.extend_from_slice("S k SS kk S.".as_bytes());
    for _ in 0..68 {
        hb.push(b'.');
    }
    hb.extend_from_slice("Sherlock Holmes".as_bytes());
    // 120..135, straddles the 128-byte chunk edge
    for _ in 0..20 {
        hb.push(b'.');
    }
    hb.extend_from_slice("Sherlock".as_bytes());
    for _ in 0..25 {
        hb.push(b'x');
    }
    hb.extend_from_slice("Holmes".as_bytes());
    // too far (> 20), no match
    for _ in 0..10 {
        hb.push(b'.');
    }
    hb.extend_from_slice("Sherlock".as_bytes());
    for _ in 0..15 {
        hb.push(b'a');
    }
    hb.extend_from_slice("Sherlock Holmes".as_bytes());
    // first misses, second matches
    for _ in 0..22 {
        hb.push(b'.');
    }
    hb.extend_from_slice("Sherlock ".as_bytes());
    hb.push(0xc3);
    hb.push(0xa9);
    // "é", one scalar inside .{0,20}
    hb.extend_from_slice(" Holmes".as_bytes());
    for _ in 0..16 {
        hb.push(b'.');
    }
    hb.extend_from_slice("Sherlock ".as_bytes());
    hb.push(0xff);
    hb.extend_from_slice(" Holmes".as_bytes());
    // invalid UTF-8, no match
    for _ in 0..55 {
        hb.push(b'.');
    }
    hb.extend_from_slice("Sherlock Holmes".as_bytes());
    // trailing tail match
    for _ in 0..5 {
        hb.push(b'.');
    }
    let hay = &hb[..];
    assert_eq!(hay.len(), 390);
    m_bd.find_all_bytes_into(hay, &mut out_fast);
    find_all_slow_into(&m_bd, hay, false, &mut out_slow);
    assert!(out_fast.len() == 4 && out_slow.len() == 4);
    for i in 0..out_fast.len() {
        let sf = out_fast[i];
        let ss = out_slow[i];
        assert!(sf.lo == ss.lo && sf.hi == ss.hi);
    }
    assert!(out_fast[0].lo == 120 && out_fast[0].hi == 135);
    assert!(out_fast[1].lo == 227 && out_fast[1].hi == 242);
    assert!(out_fast[2].lo == 264 && out_fast[2].hi == 282);
    assert!(out_fast[3].lo == 370 && out_fast[3].hi == 385);
    let fields = match m_bd.prog.lead {
        LeadSkip::Exact { o1, c1, o2, c2, .. } => (o1, c1, o2, c2),
        _ => {
            unreachable!();
            (0, 0, 0, 0)
        }
    };
    let (o1, c1, o2, c2) = fields;
    let mut direct: Vec<Span> = Vec::new();
    let resume = find_all_lead_exact_into(&m_bd, hay, o1, c1, o2, c2, &mut direct);
    assert!(resume > hay.len());
    assert_eq!(direct.len(), out_fast.len());
    for i in 0..direct.len() {
        assert!(direct[i].lo == out_fast[i].lo && direct[i].hi == out_fast[i].hi);
    }
    // 2. Word-boundary forward-only exact lead (`word_start == 2` lanes).
    let m_wb = Matcher::compile("\\bSherlock.{0,20}Holmes\\b", opts_rt).unwrap();
    assert!(
        !m_wb.has_flat_dfa()
            && m_wb.un.trans.len() == 0
            && m_wb.fwd.trans.len() > 0
            && m_wb.word_start == 2
    );
    assert!(
        matches!(m_wb.lead, LeadSkip::None)
            && matches!(m_wb.prog.lead, LeadSkip::Exact { full: false, .. })
    );
    let mut wb = Vec::with_capacity(240);
    for _ in 0..40 {
        wb.push(b'.');
    }
    let r1 = wb.len();
    wb.extend_from_slice("xSherlock Holmes .. ".as_bytes());
    // rejects: preceded by word byte
    let r2 = wb.len();
    wb.extend_from_slice("Sherlock Holmesx .. ".as_bytes());
    // rejects: followed by word byte
    let pos_good = wb.len();
    wb.extend_from_slice("Sherlock Holmes .. ".as_bytes());
    let pos_hyph = wb.len();
    wb.extend_from_slice("Sherlock-and-Holmes! .. ".as_bytes());
    wb.push(0xff);
    wb.extend_from_slice("Sherlock Holmes".as_bytes());
    wb.push(0xff);
    for _ in 0..24 {
        wb.push(b'.');
    }
    let whay = &wb[..];
    assert_eq!(whay.len(), 164);
    out_fast.clear();
    out_slow.clear();
    m_wb.find_all_bytes_into(whay, &mut out_fast);
    find_all_slow_into(&m_wb, whay, false, &mut out_slow);
    assert_eq!(out_fast.len(), out_slow.len());
    let mut hit_good = false;
    let mut hit_hyph = false;
    for i in 0..out_fast.len() {
        let sf = out_fast[i];
        let ss = out_slow[i];
        assert!(sf.lo == ss.lo && sf.hi == ss.hi);
        assert!(sf.lo != r1 + 1 && sf.lo != r2);
        if sf.lo == pos_good && sf.hi == pos_good + 15 {
            hit_good = true;
        }
        if sf.lo == pos_hyph && sf.hi == pos_hyph + 19 {
            hit_hyph = true;
        }
    }
    assert!(hit_good && hit_hyph);
    // Plain `\b` has `ill_prev_word == false` — only `-w` / `\b{start-half}` sets it — so
    // the stray `0xff` acts as a non-word byte and `0xff Sherlock Holmes 0xff` matches
    // identically in both `find_all_bytes_into` and `find_all_slow_into`.
    assert_eq!(out_fast.len(), 3);
    // 3. 256-byte speculative bail-out resumes both at cand == 0 and cand > 0.
    let m_bail = Matcher::compile("Sherlock.{0,20}Holmes[a-z]*!", opts_rt).unwrap();
    assert!(matches!(m_bail.lead, LeadSkip::None));
    assert!(!m_bail.has_flat_dfa() && m_bail.un.trans.len() == 0 && m_bail.fwd.trans.len() > 0);
    assert!(matches!(
        m_bail.prog.lead,
        LeadSkip::Exact { full: false, .. }
    ));
    let bfields = match m_bail.prog.lead {
        LeadSkip::Exact { o1, c1, o2, c2, .. } => (o1, c1, o2, c2),
        _ => {
            unreachable!();
            (0, 0, 0, 0)
        }
    };
    let (bo1, bc1, bo2, bc2) = bfields;
    let mut b0 = Vec::with_capacity(320);
    b0.extend_from_slice("Sherlock Holmes".as_bytes());
    for _ in 0..280 {
        b0.push(b'a');
    }
    b0.push(b'!');
    let h0 = &b0[..];
    out_fast.clear();
    out_slow.clear();
    m_bail.find_all_bytes_into(h0, &mut out_fast);
    find_all_slow_into(&m_bail, h0, false, &mut out_slow);
    assert!(out_fast.len() == 1 && out_slow.len() == 1);
    assert!(out_fast[0].lo == out_slow[0].lo && out_fast[0].hi == out_slow[0].hi);
    assert!(out_fast[0].lo == 0 && out_fast[0].hi == 296);
    direct.clear();
    assert_eq!(
        find_all_lead_exact_into(&m_bail, h0, bo1, bc1, bo2, bc2, &mut direct),
        0
    );
    let mut b140 = Vec::with_capacity(460);
    for _ in 0..140 {
        b140.push(b'.');
    }
    b140.extend_from_slice("Sherlock Holmes".as_bytes());
    for _ in 0..280 {
        b140.push(b'a');
    }
    b140.push(b'!');
    let h140 = &b140[..];
    out_fast.clear();
    out_slow.clear();
    m_bail.find_all_bytes_into(h140, &mut out_fast);
    find_all_slow_into(&m_bail, h140, false, &mut out_slow);
    assert!(out_fast.len() == 1 && out_slow.len() == 1);
    assert!(out_fast[0].lo == out_slow[0].lo && out_fast[0].hi == out_slow[0].hi);
    assert!(out_fast[0].lo == 140 && out_fast[0].hi == 436);
    direct.clear();
    assert_eq!(
        find_all_lead_exact_into(&m_bail, h140, bo1, bc1, bo2, bc2, &mut direct),
        140
    );
    // 4. Folded forward-only lead parity on the same overflow shape (<= 64 forward states).
    let m_fold = Matcher::compile("(?i)ab.{0,20}f", opts_rt).unwrap();
    assert!(
        !m_fold.has_flat_dfa()
            && m_fold.un.trans.len() == 0
            && m_fold.fwd.direct.len() >= 512
            && m_fold.accepts.len() <= 64
            && matches!(m_fold.lead, LeadSkip::None)
            && matches!(m_fold.prog.lead, LeadSkip::Fold { full: false, .. })
    );
    let mut fb = Vec::with_capacity(200);
    for _ in 0..60 {
        fb.push(b'.');
    }
    fb.extend_from_slice("AB f".as_bytes());
    for _ in 0..60 {
        fb.push(b'.');
    }
    fb.extend_from_slice("Ab ".as_bytes());
    fb.push(0xc3);
    fb.push(0xa9);
    fb.extend_from_slice(" F".as_bytes());
    for _ in 0..40 {
        fb.push(b'.');
    }
    fb.extend_from_slice("ab 123456789012345678901 f".as_bytes());
    let fhay = &fb[..];
    assert_eq!(fhay.len(), 197);
    out_fast.clear();
    out_slow.clear();
    m_fold.find_all_bytes_into(fhay, &mut out_fast);
    find_all_slow_into(&m_fold, fhay, false, &mut out_slow);
    assert_eq!(out_fast.len(), out_slow.len());
    for i in 0..out_fast.len() {
        let sf = out_fast[i];
        let ss = out_slow[i];
        assert!(sf.lo == ss.lo && sf.hi == ss.hi);
    }
    assert_eq!(out_fast.len(), 2);
    assert!(out_fast[0].lo == 60 && out_fast[0].hi == 64);
    assert!(out_fast[1].lo == 124 && out_fast[1].hi == 131);
    let ffields = match m_fold.prog.lead {
        LeadSkip::Fold {
            o1,
            c1,
            m1,
            o2,
            c2,
            m2,
            fmask,
            ..
        } => (o1, c1, m1, o2, c2, m2, fmask),
        _ => {
            unreachable!();
            (0, 0, 0, 0, 0, 0, 0)
        }
    };
    let (fo1, fc1, fm1, fo2, fc2, fm2, ffmask) = ffields;
    direct.clear();
    let fresume = find_all_lead_fold_into(
        &m_fold,
        fhay,
        fo1,
        fc1,
        fm1,
        fo2,
        fc2,
        fm2,
        ffmask,
        &mut direct,
    );
    assert!(fresume > fhay.len());
    assert_eq!(direct.len(), out_fast.len());
    for i in 0..direct.len() {
        assert!(direct[i].lo == out_fast[i].lo && direct[i].hi == out_fast[i].hi);
    }
    // 5. Folded <= 64-state forward-only DEAD_CK_TRIGGER bailout at cand == 0 and cand > 0.
    let m_fbail = Matcher::compile("(?i)ab.{0,16}f[0-9]*!", opts_rt).unwrap();
    assert!(
        !m_fbail.has_flat_dfa()
            && m_fbail.un.trans.len() == 0
            && m_fbail.fwd.direct.len() >= 512
            && m_fbail.accepts.len() <= 64
            && matches!(m_fbail.lead, LeadSkip::None)
            && matches!(m_fbail.prog.lead, LeadSkip::Fold { full: false, .. })
    );
    let fbfields = match m_fbail.prog.lead {
        LeadSkip::Fold {
            o1,
            c1,
            m1,
            o2,
            c2,
            m2,
            fmask,
            ..
        } => (o1, c1, m1, o2, c2, m2, fmask),
        _ => {
            unreachable!();
            (0, 0, 0, 0, 0, 0, 0)
        }
    };
    let (fbo1, fbc1, fbm1, fbo2, fbc2, fbm2, fbfmask) = fbfields;
    let mut fa = Vec::with_capacity(540);
    fa.extend_from_slice("AB f".as_bytes());
    for _ in 0..520 {
        fa.push(b'7');
    }
    fa.push(b'!');
    let fha = &fa[..];
    assert_eq!(fha.len(), 525);
    direct.clear();
    assert_eq!(
        find_all_lead_fold_into(
            &m_fbail,
            fha,
            fbo1,
            fbc1,
            fbm1,
            fbo2,
            fbc2,
            fbm2,
            fbfmask,
            &mut direct
        ),
        0
    );
    out_fast.clear();
    out_slow.clear();
    m_fbail.find_all_bytes_into(fha, &mut out_fast);
    find_all_slow_into(&m_fbail, fha, false, &mut out_slow);
    assert!(out_fast.len() == 1 && out_slow.len() == 1);
    assert!(out_fast[0].lo == out_slow[0].lo && out_fast[0].hi == out_slow[0].hi);
    assert!(out_fast[0].lo == 0 && out_fast[0].hi == 525);
    let mut fc = Vec::with_capacity(560);
    fc.extend_from_slice(".ABf!\n".as_bytes());
    fc.extend_from_slice("Ab f".as_bytes());
    for _ in 0..520 {
        fc.push(b'7');
    }
    fc.push(b'!');
    let fhc = &fc[..];
    assert_eq!(fhc.len(), 531);
    direct.clear();
    assert_eq!(
        find_all_lead_fold_into(
            &m_fbail,
            fhc,
            fbo1,
            fbc1,
            fbm1,
            fbo2,
            fbc2,
            fbm2,
            fbfmask,
            &mut direct
        ),
        6
    );
    assert!(direct.len() == 1 && direct[0].lo == 1 && direct[0].hi == 5);
    out_fast.clear();
    out_slow.clear();
    m_fbail.find_all_bytes_into(fhc, &mut out_fast);
    find_all_slow_into(&m_fbail, fhc, false, &mut out_slow);
    assert!(out_fast.len() == 2 && out_slow.len() == 2);
    assert!(out_fast[0].lo == out_slow[0].lo && out_fast[0].hi == out_slow[0].hi);
    assert!(out_fast[1].lo == out_slow[1].lo && out_fast[1].hi == out_slow[1].hi);
    assert!(out_fast[0].lo == 1 && out_fast[0].hi == 5);
    assert!(out_fast[1].lo == 6 && out_fast[1].hi == 531);
}

#[test]
fn match_un_plain_bool_exits_early_on_idle_tail_past_min_bytes_without_dropping_matches() {
    let pats: &[String] = &[
        "\\w{3}\\s+\\w{3}".to_string(),
        "\\b\\w{3}\\b".to_string(),
        "\\B\\w{3}\\b".to_string(),
        "\\w{3}$".to_string(),
        "[a-z]?[0-9]{3}".to_string(),
        "[a-z]*[0-9]{3}".to_string(),
        "\\w{2}".to_string(),
        "[é]{2}".to_string(),
        "\\w*".to_string(),
        "\\w".to_string(),
    ];
    let hays: &[&[u8]] = &[
        b"",
        b"a",
        b"ab",
        b"abc",
        b"abcd",
        b"x abc",
        b"xabc",
        b"xxxx ab",
        b"abc def",
        b"  abc def",
        b"  abc de",
        b"abc  def",
        b"ab cdef",
        b"z123",
        b"zz12",
        b"123",
        b"  123",
        b"  12",
        b"\xc3\xa9",
        b"\xc3\xa9a",
        b"a\xc3\xa9",
        b" \xc3\xa9\xc3\xa9",
        b" \xc3\xa9",
        b"x\xffabc",
        b"x\xffab",
        b"abc\xffdef",
        b"abc def\xff",
        b"  \xffabc def",
        b"  \xffabc de",
    ];
    for pat in pats {
        let m = Matcher::compile(pat, CompileOptions::default()).unwrap();
        if m.un.trans.len() == 0 {
            continue;
        }
        let mut m_compact = m.clone();
        m_compact.un.direct = Vec::new();
        let has_direct = m.un.direct.len() >= 512;
        for hay in hays {
            if needs_unicode_pike(&m, hay) {
                continue;
            }
            let froms: &[usize] = &[0, 1, 2, hay.len()];
            for from in froms {
                if *from > hay.len() {
                    continue;
                }
                let aligned = align_utf8_ceil(hay, *from);
                if aligned != *from {
                    continue;
                }
                let expect = pike_search(&m, hay, *from).is_some();
                let got_c = matches!(
                    match_un_plain(&m_compact, hay, *from, true),
                    FwdStep::Match(_)
                );
                assert_eq!(got_c, expect);
                if has_direct {
                    let got_d = match_un_plain_direct_bool(&m, hay, *from);
                    assert_eq!(got_d, expect);
                    assert_eq!(
                        matches!(match_un_plain(&m, hay, *from, true), FwdStep::Match(_)),
                        expect
                    );
                }
            }
            assert_eq!(
                match_un_plain(&m_compact, hay, hay.len() + 1, true),
                FwdStep::NoMatch
            );
            assert_eq!(
                match_un_plain(&m_compact, hay, usize::MAX, true),
                FwdStep::NoMatch
            );
            if has_direct {
                assert!(!match_un_plain_direct_bool(&m, hay, hay.len() + 1));
                assert!(!match_un_plain_direct_bool(&m, hay, usize::MAX));
            }
        }
    }
    // Confirm the direct and compact paths actually ran on a multi-byte min_bytes pattern.
    let mw = Matcher::compile("\\w{3}\\s+\\w{3}", CompileOptions::default()).unwrap();
    assert!(mw.prog.min_bytes == 7 && mw.un.direct.len() >= 512);
    assert!(match_un_plain_direct_bool(&mw, b"foo bar", 0));
    assert!(!match_un_plain_direct_bool(&mw, b"foo ba", 0));
    assert!(!match_un_plain_direct_bool(&mw, b"xx foo ba", 0));
    assert!(match_un_plain_direct_bool(&mw, b"xx foo bar", 0));
    let mwb = Matcher::compile("\\B\\w{3}\\b", CompileOptions::default()).unwrap();
    assert!(mwb.word_mask != 0 && mwb.prog.min_bytes == 3);
    assert!(matches!(
        match_un_plain(&mwb, b"abcd", 0, true),
        FwdStep::Match(_)
    ));
    assert_eq!(match_un_plain(&mwb, b"abc", 0, true), FwdStep::NoMatch);
}

#[test]
fn match_un_plain_direct_bool_4x_unroll_handles_all_lane_alignments_and_special_transitions() {
    let pats: &[String] = &[
        "\\w{4}\\s+\\w{4}".to_string(),
        "\\b\\w{4}\\b".to_string(),
        "\\w{3}$".to_string(),
        "[a-z]{2}[0-9]{2}".to_string(),
        "\\w{2}".to_string(),
        "\\w".to_string(),
        "\\w*".to_string(),
    ];
    let cores: &[&[u8]] = &[
        b"abcd efgh",
        b"abcd efg",
        b"ab12",
        b"ab1",
        b"xyz",
        b"\xc3\xa9bcd efgh",
        b"ab\xc3\xa9d efgh",
        b"abcd \xe2\x82\xac efgh",
        b"\xf0\x9f\x98\x80ab12",
        b"ab\xffcd efgh",
        b"ab\xff12",
        b"\xff\xff\xff\xff",
        b"x\xc3\xa9",
    ];
    let prefixes: &[&[u8]] = &[
        b"", b".", b"..", b"...", b"....", b".....", b"......", b".......",
    ];
    let suffixes: &[&[u8]] = &[b"", b".", b"..", b"...", b"...."];
    for pat in pats {
        let m = Matcher::compile(pat, CompileOptions::default()).unwrap();
        if m.un.direct.len() < 512 {
            continue;
        }
        let mut m_compact = m.clone();
        m_compact.un.direct = Vec::new();
        for pre in prefixes {
            for core in cores {
                for suf in suffixes {
                    let mut buf = Vec::with_capacity(pre.len() + core.len() + suf.len());
                    buf.extend_from_slice(pre);
                    buf.extend_from_slice(core);
                    buf.extend_from_slice(suf);
                    let hay = &buf[..];
                    if needs_unicode_pike(&m, hay) {
                        continue;
                    }
                    let from_lim: usize = if hay.len() < 4 { hay.len() } else { 4 };
                    for from in 0..=from_lim {
                        if align_utf8_ceil(hay, from) != from {
                            continue;
                        }
                        let expect = pike_search(&m, hay, from).is_some();
                        assert_eq!(match_un_plain_direct_bool(&m, hay, from), expect);
                        assert_eq!(
                            matches!(
                                match_un_plain(&m_compact, hay, from, true),
                                FwdStep::Match(_)
                            ),
                            expect
                        );
                    }
                }
            }
        }
    }
    // Also exercise a 4-byte-aligned multi-byte UTF-8 scalar straddling `stop` and a long ASCII run.
    let mw = Matcher::compile("\\w{4}\\s+\\w{4}", CompileOptions::default()).unwrap();
    assert!(mw.un.direct.len() >= 512);
    assert_eq!(mw.prog.min_bytes, 9);
    assert!(match_un_plain_direct_bool(
        &mw,
        b"........\xc3\xa9bcd efgh",
        0
    ));
    assert!(!match_un_plain_direct_bool(
        &mw,
        b"........\xc3\xa9bcd efg",
        0
    ));
    assert!(match_un_plain_direct_bool(
        &mw,
        b"................................abcd efgh",
        0
    ));
    assert!(!match_un_plain_direct_bool(
        &mw,
        b"................................abcd efg",
        0
    ));
}
