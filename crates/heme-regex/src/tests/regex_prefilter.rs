//! Regression tests for `inner_find_hit` (`InnerSkip.Pair`) dual-probe SIMD scanning:
//! Unicode case-folding (`ſ` U+017F, `K` U+212A), non-zero `from` offsets, neighbor-mask
//! filtering, exact/folded and `pick2` combinations, and 31/32/63/64/127/128/129 B boundaries.
use super::*;
use crate::*;

pub(crate) fn pf_oracle_inner(inner: InnerSkip, d: &[u8], from: usize) -> usize {
    debug_assert!(from <= d.len());
    match inner {
        InnerSkip::None => from,
        InnerSkip::Byte {
            b,
            fold,
            min_before,
            min_after,
            prev,
            next,
            ..
        } => {
            let avail = d.len() - from;
            if min_before >= avail || avail - min_before <= min_after {
                return d.len();
            }
            let end_p = d.len() - min_after;
            let m: u8 = if fold { 32 } else { 0 };
            let mut p = from + min_before;
            while p < end_p {
                if (d[p] | m) == b
                    && (min_before == 0 || prev.allows(d[p - 1]))
                    && (min_after == 0 || next.allows(d[p + 1]))
                {
                    return p;
                }
                p += 1;
            }
            d.len()
        }
        InnerSkip::Pair {
            b1,
            fold1,
            b2,
            fold2,
            gap,
            min_before,
            min_after2,
            prev,
            next,
            prev2,
            next2,
            ..
        } => {
            let avail = d.len() - from;
            if gap == 0
                || min_before >= avail
                || avail - min_before <= gap
                || avail - min_before - gap <= min_after2
            {
                return d.len();
            }
            let end_p = d.len() - gap - min_after2;
            let m1: u8 = if fold1 { 32 } else { 0 };
            let m2: u8 = if fold2 { 32 } else { 0 };
            let mut p = from + min_before;
            while p < end_p {
                if (d[p] | m1) == b1
                    && (d[p + gap] | m2) == b2
                    && (min_before == 0 || prev.allows(d[p - 1]))
                    && next.allows(d[p + 1])
                    && prev2.allows(d[p + gap - 1])
                    && (min_after2 == 0 || next2.allows(d[p + gap + 1]))
                {
                    return p;
                }
                p += 1;
            }
            d.len()
        }
    }
}

pub(crate) fn pf_opt_span_eq(a: Option<Span>, b: Option<Span>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(sa), Some(sb)) => sa.lo == sb.lo && sa.hi == sb.hi,
        _ => false,
    }
}

pub(crate) fn pf_spans_eq(a: &[Span], b: &[Span]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        if a[i].lo != b[i].lo || a[i].hi != b[i].hi {
            return false;
        }
    }
    true
}

pub(crate) fn pf_check_matcher_all(m: &Matcher, d: &[u8], want_count: Option<usize>) {
    let mut slow: Vec<Span> = Vec::new();
    let mut at: usize = 0;
    while at <= d.len() {
        match bytes_search_slow(m, d, at) {
            None => {
                break;
            }
            Some(sp) => {
                slow.push(sp);
                at = if sp.hi > sp.lo { sp.hi } else { sp.lo + 1 };
            }
        }
    }
    let fast = find_all_bytes(m, d);
    assert!(pf_spans_eq(&fast, &slow));
    if let Some(n) = want_count {
        assert_eq!(fast.len(), n);
    }
    assert_eq!(is_match_bytes(m, d), (slow.len() > 0));
    let first_slow: Option<Span> = if slow.len() > 0 { Some(slow[0]) } else { None };
    assert!(pf_opt_span_eq(find_bytes(m, d), first_slow));
}

#[test]
fn inner_pair_simd_unicode_i_sherlock_matches_long_s_kelvin_offsets_and_near_misses() {
    let m = Matcher::compile("(?i)sherlock", CompileOptions::default()).unwrap();
    assert!(matches!(m.inner, InnerSkip::Pair { .. }));
    // Empty and short haystacks.
    let shorts: [String; 8] = [
        String::new(),
        "s".to_string(),
        "sh".to_string(),
        "sherloc".to_string(),
        "ſherloc".to_string(),
        "herlock".to_string(),
        "ſherlo".to_string(),
        "K".to_string(),
    ];
    for s in &shorts {
        pf_check_matcher_all(&m, s.as_bytes(), Some(0));
        assert_eq!(
            inner_find_hit(m.inner, s.as_bytes(), 0),
            pf_oracle_inner(m.inner, s.as_bytes(), 0)
        );
    }
    // Exact match variants: ASCII, long s (U+017F = 0xC5 0xBF), Kelvin (U+212A = 0xE2 0x84 0xAA).
    assert!(pf_opt_span_eq(
        find(&m, "sherlock"),
        Some(Span { lo: 0, hi: 8 })
    ));
    assert!(pf_opt_span_eq(
        find(&m, "SHERLOCK"),
        Some(Span { lo: 0, hi: 8 })
    ));
    assert!(pf_opt_span_eq(
        find(&m, "ſherlock"),
        Some(Span { lo: 0, hi: 9 })
    ));
    assert!(pf_opt_span_eq(
        find(&m, "sherlocK"),
        Some(Span { lo: 0, hi: 10 })
    ));
    assert!(pf_opt_span_eq(
        find(&m, "ſherlocK"),
        Some(Span { lo: 0, hi: 11 })
    ));
    assert!(pf_opt_span_eq(
        find(&m, "ſHERLOCK"),
        Some(Span { lo: 0, hi: 11 })
    ));
    // Long haystack spanning 128B, 64B, 32B, and tail with dense false-positive h..c pairs
    // failing each neighbor mask (prev, next, prev2, next2) and middle bytes, plus ill-formed UTF-8.
    let mut b = Vec::with_capacity(1024);
    b.extend_from_slice(
        "the chamber watched xherlock shxrlock sherxxck sherlocx shaxxxck ".as_bytes(),
    );
    b.extend_from_slice("herloc HxxxxC hxxxxc ſherxock sherlxck which church clock ".as_bytes());
    b.extend_from_slice(b"\xc5herlock \xbfherlock sherloc\xe2\x84 \xffherlock sherloc\x80 ");
    b.extend_from_slice("ſherlock ".as_bytes());
    for _ in 0..140 {
        b.push(b'.');
    }
    b.extend_from_slice("xherlock ".as_bytes());
    b.extend_from_slice("sherlocK ".as_bytes());
    for _ in 0..70 {
        b.push(b'h');
    }
    b.extend_from_slice("ShErLoCk".as_bytes());
    for _ in 0..35 {
        b.push(b'c');
    }
    b.extend_from_slice("ſHERLOCK".as_bytes());
    let d = &b[..];
    pf_check_matcher_all(&m, d, Some(4));
    // Non-zero `from` sweep across the whole haystack (including trailing `from == d.len`).
    let mut from: usize = 0;
    while from <= d.len() {
        assert_eq!(
            inner_find_hit(m.inner, d, from),
            pf_oracle_inner(m.inner, d, from)
        );
        let slow: Option<Span> = bytes_search_slow(&m, d, from);
        assert!(pf_opt_span_eq(m.find_bytes_at(d, from), slow));
        assert_eq!(m.is_match_bytes_at(d, from), slow.is_some());
        from += 1;
    }
}

#[test]
fn inner_pair_simd_boundary_sweep_across_31_32_63_64_127_128_129_b_and_end_of_input() {
    let m = Matcher::compile("(?i)sherlock", CompileOptions::default()).unwrap();
    assert!(matches!(m.inner, InnerSkip::Pair { .. }));
    let variants: [String; 4] = [
        "Sherlock".to_string(),
        "ſherlock".to_string(),
        "sherlocK".to_string(),
        "ſherlocK".to_string(),
    ];
    let lens: [usize; 18] = [
        0, 7, 8, 9, 10, 11, 15, 31, 32, 33, 63, 64, 65, 95, 96, 127, 128, 129,
    ];
    for vi in 0..4 {
        let tok = &variants[vi];
        let tlen = tok.len();
        for li in 0..18 {
            let n = lens[li];
            // Empty-match haystack filled with common `h` to stress false-positive rejection.
            let mut no_hit = Vec::with_capacity(n);
            for _ in 0..n {
                no_hit.push(b'h');
            }
            let dn = &no_hit[..];
            assert_eq!(
                inner_find_hit(m.inner, dn, 0),
                pf_oracle_inner(m.inner, dn, 0)
            );
            pf_check_matcher_all(&m, dn, Some(0));
            if n >= tlen {
                // Match at start.
                let mut bs = Vec::with_capacity(n);
                bs.extend_from_slice(tok.as_bytes());
                for _ in tlen..n {
                    bs.push(b'.');
                }
                pf_check_matcher_all(&m, &bs[..], Some(1));
                // Match at exact end.
                let mut be = Vec::with_capacity(n);
                for _ in 0..(n - tlen) {
                    be.push(b'.');
                }
                be.extend_from_slice(tok.as_bytes());
                let de = &be[..];
                pf_check_matcher_all(&m, de, Some(1));
                assert!(pf_opt_span_eq(
                    find_bytes(&m, de),
                    Some(Span {
                        lo: n - tlen,
                        hi: n
                    })
                ));
            }
        }
        // Sweep every `starts` placement crossing 31/32/63/64/95/96/127/128/129 inside a 260 B buffer.
        let total_len: usize = 260;
        let positions: [usize; 17] = [
            0, 1, 29, 30, 31, 32, 33, 61, 62, 63, 64, 65, 94, 95, 125, 126, 127,
        ];
        for pi in 0..17 {
            let pos = positions[pi];
            let mut b = Vec::with_capacity(total_len);
            for _ in 0..pos {
                b.push(b'.');
            }
            b.extend_from_slice(tok.as_bytes());
            for _ in (pos + tlen)..total_len {
                b.push(b'.');
            }
            let d = &b[..];
            assert!(pf_opt_span_eq(
                find_bytes(&m, d),
                Some(Span {
                    lo: pos,
                    hi: pos + tlen
                })
            ));
            assert_eq!(
                inner_find_hit(m.inner, d, 0),
                pf_oracle_inner(m.inner, d, 0)
            );
            assert_eq!(
                inner_find_hit(m.inner, d, pos),
                pf_oracle_inner(m.inner, d, pos)
            );
            assert_eq!(
                inner_find_hit(m.inner, d, pos + 1),
                pf_oracle_inner(m.inner, d, pos + 1)
            );
        }
        // Also place match right at 128, 129, 130, 191, 192, and 260 - tlen.
        let tail_pos: [usize; 6] = [128, 129, 130, 191, 192, total_len - tlen];
        for pi in 0..6 {
            let pos = tail_pos[pi];
            let mut b = Vec::with_capacity(total_len);
            for _ in 0..pos {
                b.push(b'.');
            }
            b.extend_from_slice(tok.as_bytes());
            for _ in (pos + tlen)..total_len {
                b.push(b'.');
            }
            let d = &b[..];
            assert!(pf_opt_span_eq(
                find_bytes(&m, d),
                Some(Span {
                    lo: pos,
                    hi: pos + tlen
                })
            ));
            assert_eq!(
                inner_find_hit(m.inner, d, 0),
                pf_oracle_inner(m.inner, d, 0)
            );
        }
    }
    // Exact `starts` = 31, 32, 33, 63, 64, 65, 95, 96, 97, 127, 128, 129 (for min_before=1, gap=5, min_after2=1,
    // overhead = 7 bytes so len = starts + 7).
    let starts_vals: [usize; 12] = [31, 32, 33, 63, 64, 65, 95, 96, 97, 127, 128, 129];
    for si in 0..12 {
        let n = starts_vals[si] + 7;
        let mut b = Vec::with_capacity(n);
        for _ in 0..(n - 8) {
            b.push(b'.');
        }
        b.extend_from_slice("SHERLOCK".as_bytes());
        let d = &b[..];
        assert!(pf_opt_span_eq(
            find_bytes(&m, d),
            Some(Span { lo: n - 8, hi: n })
        ));
        assert_eq!(inner_find_hit(m.inner, d, 0), n - 7);
    }
}

#[test]
fn inner_pair_simd_direct_oracle_across_fold_pick2_gap_multi_hit_chunks_and_overflow_guards() {
    let any_mask = MASK_ANY;
    let only_x = mask_from_byte(b'x');
    let only_y = mask_from_byte(b'y');
    let only_z = mask_from_byte(b'z');
    let only_w = mask_from_byte(b'w');
    // Multiple pair hits inside the same 32B lane where earlier ones fail neighbor masks and
    // a later one passes, spanning all 4 lanes of a 128B block, 64B step, 32B step, and tail.
    let mut b = Vec::with_capacity(280);
    for _ in 0..280 {
        b.push(b'.');
    }
    // False positives: x h . c . (bad next/prev2/next2) at offsets 3, 35, 67, 99, 131, 195, 227.
    let bad_offs: [usize; 7] = [3, 35, 67, 99, 131, 195, 227];
    for bi in 0..7 {
        let p = bad_offs[bi];
        b[p - 1] = b'x';
        b[p] = b'h';
        b[p + 1] = b'!';
        b[p + 4] = b'z';
        b[p + 5] = b'c';
        b[p + 6] = b'w';
    }
    // True hit at offset 235 (in tail) and also test with true hits placed in h0/h1/h2/h3/64B/32B.
    let good_offs: [usize; 7] = [10, 42, 74, 106, 140, 200, 235];
    for gi in 0..7 {
        let gp = good_offs[gi];
        let mut cur = Vec::with_capacity(280);
        cur.extend_from_slice(&b[..]);
        cur[gp - 1] = b'x';
        cur[gp] = if gi % 2 == 0 { b'h' } else { b'H' };
        cur[gp + 1] = b'y';
        cur[gp + 4] = b'z';
        cur[gp + 5] = if gi % 3 == 0 { b'c' } else { b'C' };
        cur[gp + 6] = b'w';
        let d = &cur[..];
        for f1i in 0..2 {
            for f2i in 0..2 {
                for p2i in 0..2 {
                    let inner = InnerSkip::Pair {
                        b1: b'h',
                        fold1: f1i == 1,
                        b2: b'c',
                        fold2: f2i == 1,
                        gap: 5,
                        pick2: p2i == 1,
                        min_before: 1,
                        max_before: 2,
                        min_after2: 1,
                        prev: only_x,
                        next: only_y,
                        prev2: only_z,
                        next2: only_w,
                        line_bound: false,
                        before: only_x,
                        use_before: false,
                    };
                    assert_eq!(inner_find_hit(inner, d, 0), pf_oracle_inner(inner, d, 0));
                    assert_eq!(
                        inner_find_hit(inner, d, gp - 1),
                        pf_oracle_inner(inner, d, gp - 1)
                    );
                    assert_eq!(inner_find_hit(inner, d, gp), pf_oracle_inner(inner, d, gp));
                }
            }
        }
    }
    // gap=1, min_before=0, min_after2=0 (boundary-free edges).
    let mut g1 = Vec::with_capacity(200);
    for _ in 0..198 {
        g1.push(b'a');
    }
    g1.extend_from_slice("AB".as_bytes());
    let dg1 = &g1[..];
    let in_g1 = InnerSkip::Pair {
        b1: b'a',
        fold1: true,
        b2: b'b',
        fold2: true,
        gap: 1,
        pick2: true,
        min_before: 0,
        max_before: 0,
        min_after2: 0,
        prev: any_mask,
        next: any_mask,
        prev2: any_mask,
        next2: any_mask,
        line_bound: false,
        before: only_x,
        use_before: false,
    };
    assert_eq!(inner_find_hit(in_g1, dg1, 0), 198);
    assert_eq!(inner_find_hit(in_g1, dg1, 198), 198);
    assert_eq!(inner_find_hit(in_g1, dg1, 199), 200);
    assert_eq!(inner_find_hit(in_g1, dg1, 200), 200);
    // Overflow-safe bounds (u64.MAX min_before / gap / min_after2) and gap == 0 guard.
    let huge_mb = InnerSkip::Pair {
        b1: b'a',
        fold1: false,
        b2: b'b',
        fold2: false,
        gap: 1,
        pick2: false,
        min_before: usize::MAX,
        max_before: usize::MAX,
        min_after2: 0,
        prev: any_mask,
        next: any_mask,
        prev2: any_mask,
        next2: any_mask,
        line_bound: false,
        before: only_x,
        use_before: false,
    };
    let huge_ma = InnerSkip::Pair {
        b1: b'a',
        fold1: false,
        b2: b'b',
        fold2: false,
        gap: 1,
        pick2: false,
        min_before: 0,
        max_before: 0,
        min_after2: usize::MAX,
        prev: any_mask,
        next: any_mask,
        prev2: any_mask,
        next2: any_mask,
        line_bound: false,
        before: only_x,
        use_before: false,
    };
    let huge_gap = InnerSkip::Pair {
        b1: b'a',
        fold1: false,
        b2: b'b',
        fold2: false,
        gap: usize::MAX,
        pick2: false,
        min_before: 0,
        max_before: 0,
        min_after2: 0,
        prev: any_mask,
        next: any_mask,
        prev2: any_mask,
        next2: any_mask,
        line_bound: false,
        before: only_x,
        use_before: false,
    };
    let zero_gap = InnerSkip::Pair {
        b1: b'a',
        fold1: false,
        b2: b'a',
        fold2: false,
        gap: 0,
        pick2: false,
        min_before: 0,
        max_before: 0,
        min_after2: 0,
        prev: any_mask,
        next: any_mask,
        prev2: any_mask,
        next2: any_mask,
        line_bound: false,
        before: only_x,
        use_before: false,
    };
    assert_eq!(inner_find_hit(huge_mb, dg1, 0), dg1.len());
    assert_eq!(inner_find_hit(huge_ma, dg1, 0), dg1.len());
    assert_eq!(inner_find_hit(huge_gap, dg1, 0), dg1.len());
    assert_eq!(inner_find_hit(zero_gap, dg1, 0), dg1.len());
    // Other real InnerSkip.Pair patterns (exact & folded, pick2 true/false).
    let m_svc = Matcher::compile("(?i)service", CompileOptions::default()).unwrap();
    let m_kel = Matcher::compile("(?i)kelvin", CompileOptions::default()).unwrap();
    let m_dt = Matcher::compile("[0-9]{4}-[0-9]{2}-[0-9]{2}", CompileOptions::default()).unwrap();
    let mut pad = String::new();
    for _ in 0..10 {
        pad.push_str("zzzz 0123456789 _=- ");
    }
    let mut mixed = pad.clone();
    mixed.push_str("ſervice ");
    mixed.push_str(&pad);
    mixed.push_str("KELVIN 2026-12-20");
    pf_check_matcher_all(&m_svc, mixed.as_bytes(), Some(1));
    pf_check_matcher_all(&m_kel, mixed.as_bytes(), Some(1));
    pf_check_matcher_all(&m_dt, mixed.as_bytes(), Some(1));
}
