//! Exhaustive unit, boundary, UTF-8, case-folding, and differential tests for `Teddy`
//! (`SlimTeddy` 2..8 buckets + `FatTeddy` 9..64 buckets) and its wiring into `Matcher` and `Pike`.
use super::*;
use crate::*;

/// Simple linear-scan reference oracle for multi-literal search (`LeftmostFirst` or `LeftmostLongest`).
pub(crate) fn oracle_eq_bytes(hay: &[u8], at: usize, needle: &[u8], fold: bool) -> bool {
    if at > hay.len() || hay.len() - at < needle.len() {
        return false;
    }
    for k in 0..needle.len() {
        let a: u8 = if fold {
            ascii_lower(hay[at + k])
        } else {
            hay[at + k]
        };
        let b: u8 = if fold {
            ascii_lower(needle[k])
        } else {
            needle[k]
        };
        if a != b {
            return false;
        }
    }
    true
}

pub(crate) fn oracle_find_strs(
    needles: &[String],
    hay: &[u8],
    from: usize,
    fold: bool,
    longest: bool,
) -> Option<MultiMatch> {
    if from >= hay.len() {
        return None;
    }
    for at in from..hay.len() {
        if !longest {
            for pi in 0..needles.len() {
                let nb = needles[pi].as_bytes();
                if nb.len() > 0 && oracle_eq_bytes(hay, at, nb, fold) {
                    return Some(MultiMatch {
                        pattern: pi,
                        lo: at,
                        hi: at + nb.len(),
                    });
                }
            }
        } else {
            let mut found = false;
            let mut best_p: usize = 0;
            let mut best_len: usize = 0;
            for pi in 0..needles.len() {
                let nb = needles[pi].as_bytes();
                if nb.len() > 0
                    && (!found || nb.len() > best_len)
                    && oracle_eq_bytes(hay, at, nb, fold)
                {
                    found = true;
                    best_p = pi;
                    best_len = nb.len();
                }
            }
            if found {
                return Some(MultiMatch {
                    pattern: best_p,
                    lo: at,
                    hi: at + best_len,
                });
            }
        }
    }
    None
}

pub(crate) fn same_mm(a: Option<MultiMatch>, b: Option<MultiMatch>) -> bool {
    match a {
        None => b.is_none(),
        Some(x) => match b {
            None => false,
            Some(y) => x.pattern == y.pattern && x.lo == y.lo && x.hi == y.hi,
        },
    }
}

pub(crate) fn same_spans(a: &[Span], b: &[Span]) -> bool {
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

pub(crate) fn td_fuzz_check(
    ms: &[Matcher],
    pats_len: usize,
    dv: &[u8],
    mid: usize,
    t: &mut Tape,
) -> bool {
    let mut ok = true;
    for pi in 0..pats_len {
        let ma = find_all_bytes(&ms[pi], dv);
        let pa = pike_find_all_bytes(&ms[pi], dv);
        let matched = is_match_bytes(&ms[pi], dv);
        if matched != (ma.len() > 0) || matched != (pa.len() > 0) {
            t.show("pi", &format!("{:?}", pi));
            ok = false;
        }
        if ma.len() > 0 && pa.len() > 0 && ma[0].lo != pa[0].lo {
            t.show("pi", &format!("{:?}", pi));
            t.show("ma_lo", &format!("{:?}", ma[0].lo));
            t.show("pa_lo", &format!("{:?}", pa[0].lo));
            ok = false;
        }
        if pi != 2 && !same_spans(&ma, &pa) {
            t.show("pi", &format!("{:?}", pi));
            t.show("ma_len", &format!("{:?}", ma.len()));
            t.show("pa_len", &format!("{:?}", pa.len()));
            ok = false;
        }
        let f_at: Option<Span> = search(&ms[pi], dv, mid);
        let p_at: Option<Span> = {
            let mut w = pike_work_for(&ms[pi].prog);
            pike_find_first_bytes(&ms[pi].prog, &ms[pi].alphabet, &mut w, dv, mid)
        };
        match f_at {
            None => {
                if let Some(sp) = p_at {
                    t.show("pi", &format!("{:?}", pi));
                    t.show("p_at_lo", &format!("{:?}", sp.lo));
                    ok = false;
                }
            }
            Some(sf) => match p_at {
                None => {
                    t.show("pi", &format!("{:?}", pi));
                    t.show("f_at_lo", &format!("{:?}", sf.lo));
                    ok = false;
                }
                Some(sp) => {
                    if sf.lo != sp.lo || (pi != 2 && sf.hi != sp.hi) {
                        t.show("pi", &format!("{:?}", pi));
                        t.show("f_at_lo", &format!("{:?}", sf.lo));
                        t.show("p_at_lo", &format!("{:?}", sp.lo));
                        ok = false;
                    }
                }
            },
        }
    }
    ok
}

pub(crate) fn must_teddy(o: Option<Teddy>) -> Teddy {
    match &o {
        Some(t) => t.clone(),
        None => {
            unreachable!();
            Teddy {
                tbl: TeddyTables {
                    c0: 0,
                    c1: 0,
                    c2: 0,
                    c3: 0,
                    two_byte: false,
                    has_c2: false,
                    inline_c2: false,
                    has_c3: false,
                    lo0a: [0; 32],
                    hi0a: [0; 32],
                    lo1a: [0; 32],
                    hi1a: [0; 32],
                    lo2a: [0; 32],
                    hi2a: [0; 32],
                    lo0b: [0; 32],
                    hi0b: [0; 32],
                    lo1b: [0; 32],
                    hi1b: [0; 32],
                    lo2b: [0; 32],
                    hi2b: [0; 32],
                    lo3a: [0; 32],
                    hi3a: [0; 32],
                    lo3b: [0; 32],
                    hi3b: [0; 32],
                },
                fat: false,
                fold: false,
                count: 0,
                min_len: 1,
                blob: Vec::new(),
                off: Vec::new(),
                len: Vec::new(),
                first_off: [0; 257],
                first_idx: Vec::new(),
                first_mask: [0; 256],
            }
        }
    }
}

pub(crate) fn must_mm(o: Option<MultiMatch>) -> MultiMatch {
    match o {
        Some(m) => m,
        None => {
            unreachable!();
            MultiMatch {
                pattern: 0,
                lo: 0,
                hi: 0,
            }
        }
    }
}

pub(crate) fn must_span(o: Option<Span>) -> Span {
    match o {
        Some(s) => s,
        None => {
            unreachable!();
            Span { lo: 0, hi: 0 }
        }
    }
}

pub(crate) fn must_cap(o: Option<Captures>) -> Captures {
    match &o {
        Some(c) => c.clone(),
        None => {
            unreachable!();
            Captures::span(0, 0)
        }
    }
}

pub(crate) fn make_n_needles(n: usize, prefix: &str, suffix: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let hex = "0123456789abcdef".to_string();
    for i in 0..n {
        let mut s = String::new();
        s.push_str(prefix);
        s.push_str(&from_scalar(hex.as_bytes()[(i >> 4) & 15] as u32));
        s.push_str(&from_scalar(hex.as_bytes()[i & 15] as u32));
        s.push_str(suffix);
        out.push(s);
    }
    out
}

pub(crate) fn join_alt(needles: &[String]) -> String {
    let mut out = String::new();
    for i in 0..needles.len() {
        if i > 0 {
            out.push_str("|");
        }
        out.push_str(&needles[i]);
    }
    out
}

#[test]
fn teddy_constructor_bounds_0_1_2_64_65_empty_and_slim_vs_fat_selection() {
    let empty_list: &[String] = &[];
    assert!(Teddy::from_strs(empty_list, false).is_none());
    assert!(Teddy::from_strs(&["only_one".to_string()], false).is_none());
    assert!(Teddy::from_strs(&["foo".to_string(), String::new()], false).is_none());
    assert!(Teddy::from_strs(&[String::new(), "bar".to_string()], false).is_none());
    let td2 = must_teddy(Teddy::from_strs(
        &["aa".to_string(), "bb".to_string()],
        false,
    ));
    assert!(td2.len() == 2 && td2.min_len() == 2 && !td2.is_fat() && !td2.is_folded());
    // Case-folded constructor
    let ml = must_teddy(Teddy::from_strs(
        &[
            "error".to_string(),
            "warning".to_string(),
            "fatal".to_string(),
        ],
        true,
    ));
    assert!(ml.len() == 3 && ml.min_len() == 5 && !ml.is_fat() && ml.is_folded());
    // 8 literals -> SlimTeddy; 9 literals -> FatTeddy; 64 literals -> FatTeddy; 65 -> None.
    let n8 = make_n_needles(8, "k_", "_x");
    let td8 = must_teddy(Teddy::from_strs(&n8[..], false));
    assert!(td8.len() == 8 && !td8.is_fat());
    let n9 = make_n_needles(9, "k_", "_x");
    let td9 = must_teddy(Teddy::from_strs(&n9[..], false));
    assert!(td9.len() == 9 && td9.is_fat());
    let n64 = make_n_needles(64, "tok_", "_end");
    let td64 = must_teddy(Teddy::from_strs(&n64[..], false));
    assert!(td64.len() == 64 && td64.is_fat() && td64.min_len() == 10);
    let n65 = make_n_needles(65, "tok_", "_end");
    assert!(Teddy::from_strs(&n65[..], false).is_none());
    // Regex fallback for 65 literals (still compiles/matches via DFA/slow path, just without Teddy).
    let m65 = Matcher::compile(&join_alt(&n65[..]), CompileOptions::default()).unwrap();
    assert!(!m65.has_teddy());
    assert!(matches!(
        find(&m65, "xxx tok_3f_end yyy"),
        Some(Span { lo: 4, hi: 14 })
    ));
}

#[test]
fn teddy_1_byte_2_byte_3_byte_and_long_literals_across_every_haystack_length_0_135() {
    // 1-byte Slim (2 literals)
    let slim1: &[String] = &["#".to_string(), "@".to_string()];
    let t_slim1 = must_teddy(Teddy::from_strs(slim1, false));
    assert!(!t_slim1.is_fat() && t_slim1.min_len() == 1);
    // 2-byte Slim (4 literals)
    let slim2: &[String] = &[
        "ab".to_string(),
        "cd".to_string(),
        "ef".to_string(),
        "gh".to_string(),
    ];
    let t_slim2 = must_teddy(Teddy::from_strs(slim2, false));
    assert!(!t_slim2.is_fat() && t_slim2.min_len() == 2);
    // 3-byte + long Slim (8 literals, mixed lengths 3..16)
    let slim_long: &[String] = &[
        "err".to_string(),
        "warn".to_string(),
        "fatal".to_string(),
        "panic".to_string(),
        "timeout".to_string(),
        "refused".to_string(),
        "corrupted_block".to_string(),
        "deadlock_detected".to_string(),
    ];
    let t_slim_long = must_teddy(Teddy::from_strs(slim_long, false));
    assert!(!t_slim_long.is_fat() && t_slim_long.min_len() == 3);
    // 1-byte Fat (12 literals)
    let fat1: &[String] = &[
        "!".to_string(),
        "@".to_string(),
        "#".to_string(),
        "$".to_string(),
        "%".to_string(),
        "^".to_string(),
        "&".to_string(),
        "*".to_string(),
        "?".to_string(),
        "~".to_string(),
        "+".to_string(),
        "=".to_string(),
    ];
    let t_fat1 = must_teddy(Teddy::from_strs(fat1, false));
    assert!(t_fat1.is_fat() && t_fat1.min_len() == 1);
    // 2-byte Fat (12 literals, mixed lengths 2..12)
    let fat2: &[String] = &[
        "er".to_string(),
        "wa".to_string(),
        "fa".to_string(),
        "pa".to_string(),
        "ti".to_string(),
        "re".to_string(),
        "co".to_string(),
        "ov".to_string(),
        "de".to_string(),
        "ab".to_string(),
        "in".to_string(),
        "missing_key".to_string(),
    ];
    let t_fat2 = must_teddy(Teddy::from_strs(fat2, false));
    assert!(t_fat2.is_fat() && t_fat2.min_len() == 2);
    // 32-literal Fat (inline_c2 + has_c3, min_len >= 4)
    let v32 = make_n_needles(32, "key_", "_val");
    let fat32 = &v32[..];
    let t_fat32 = must_teddy(Teddy::from_strs(fat32, false));
    assert!(t_fat32.is_fat() && t_fat32.min_len() == 10);
    // 64-literal Fat (max capacity, 3-byte needles)
    let v64 = make_n_needles(64, "z", "");
    let fat64 = &v64[..];
    let t_fat64 = must_teddy(Teddy::from_strs(fat64, false));
    assert!(t_fat64.is_fat() && t_fat64.min_len() == 3);
    // Empty haystack
    let empty = "".as_bytes();
    assert!(!t_slim1.is_match(empty) && t_slim1.find(empty).is_none());
    assert!(!t_slim2.is_match(empty) && t_slim2.find(empty).is_none());
    assert!(!t_slim_long.is_match(empty) && t_fat1.find(empty).is_none());
    assert!(
        !t_fat2.is_match(empty) && t_fat32.find(empty).is_none() && t_fat64.find(empty).is_none()
    );
    // Sweep every haystack length 1..=135 with match placed at start, middle, and exact end-of-buffer.
    for hlen in 1..136 {
        let mut base = Vec::with_capacity(hlen);
        for _i in 0..hlen {
            base.push(b'.');
        }
        let bview = &base[..];
        assert!(!t_slim1.is_match(bview));
        assert!(!t_slim2.is_match(bview));
        assert!(!t_slim_long.is_match(bview));
        assert!(!t_fat1.is_match(bview));
        assert!(!t_fat2.is_match(bview));
        assert!(!t_fat32.is_match(bview));
        assert!(!t_fat64.is_match(bview));
        // Exact end-of-buffer placement for each scanner
        let targets: &[String] = &[
            "@".to_string(),
            "gh".to_string(),
            "deadlock_detected".to_string(),
            "=".to_string(),
            "missing_key".to_string(),
            "key_1f_val".to_string(),
            "z3f".to_string(),
        ];
        for ti in 0..targets.len() {
            let needle = targets[ti].as_bytes();
            if needle.len() > hlen {
                continue;
            }
            let pos = hlen - needle.len();
            let mut buf_b = Vec::with_capacity(hlen);
            for _j in 0..pos {
                buf_b.push(b'_');
            }
            for k in 0..needle.len() {
                buf_b.push(needle[k]);
            }
            let dv = &buf_b[..];
            if ti == 0 {
                assert!(same_mm(
                    t_slim1.find(dv),
                    oracle_find_strs(slim1, dv, 0, false, false)
                ));
            } else if ti == 1 {
                assert!(same_mm(
                    t_slim2.find(dv),
                    oracle_find_strs(slim2, dv, 0, false, false)
                ));
            } else if ti == 2 {
                assert!(same_mm(
                    t_slim_long.find(dv),
                    oracle_find_strs(slim_long, dv, 0, false, false)
                ));
            } else if ti == 3 {
                assert!(same_mm(
                    t_fat1.find(dv),
                    oracle_find_strs(fat1, dv, 0, false, false)
                ));
            } else if ti == 4 {
                assert!(same_mm(
                    t_fat2.find(dv),
                    oracle_find_strs(fat2, dv, 0, false, false)
                ));
            } else if ti == 5 {
                assert!(same_mm(
                    t_fat32.find(dv),
                    oracle_find_strs(fat32, dv, 0, false, false)
                ));
            } else {
                assert!(same_mm(
                    t_fat64.find(dv),
                    oracle_find_strs(fat64, dv, 0, false, false)
                ));
            }
        }
    }
}

#[test]
fn teddy_overlapping_needles_leftmost_first_vs_leftmost_longest_and_find_at_find_all() {
    let needles1: &[String] = &[
        "a".to_string(),
        "ab".to_string(),
        "abc".to_string(),
        "bc".to_string(),
    ];
    let t1 = must_teddy(Teddy::from_strs(needles1, false));
    let hay1 = "xxabcyy".as_bytes();
    // Leftmost-first picks pattern 0 ("a", 2..3); leftmost-longest picks pattern 2 ("abc", 2..5).
    assert!(matches!(
        t1.find(hay1),
        Some(MultiMatch {
            pattern: 0,
            lo: 2,
            hi: 3
        })
    ));
    assert!(matches!(
        t1.find_longest_at(hay1, 0),
        Some(MultiMatch {
            pattern: 2,
            lo: 2,
            hi: 5
        })
    ));
    assert!(matches!(
        t1.find_with_kind(hay1, 0, MatchKind::LeftmostFirst),
        Some(MultiMatch {
            pattern: 0,
            lo: 2,
            hi: 3
        })
    ));
    assert!(matches!(
        t1.find_with_kind(hay1, 0, MatchKind::LeftmostLongest),
        Some(MultiMatch {
            pattern: 2,
            lo: 2,
            hi: 5
        })
    ));
    // find_all (leftmost-first): "a" (2..3), then "bc" (3..5)
    let all_lf = t1.find_all(hay1);
    assert_eq!(all_lf.len(), 2);
    assert!(all_lf[0].pattern == 0 && all_lf[0].lo == 2 && all_lf[0].hi == 3);
    assert!(all_lf[1].pattern == 3 && all_lf[1].lo == 3 && all_lf[1].hi == 5);
    // find_all_longest: "abc" (2..5)
    let all_ll = t1.find_all_longest(hay1);
    assert_eq!(all_ll.len(), 1);
    assert!(all_ll[0].pattern == 2 && all_ll[0].lo == 2 && all_ll[0].hi == 5);
    // Reversed order ("abc" before "a"): leftmost-first picks pattern 0 ("abc", 2..5) too.
    let needles2: &[String] = &["abc".to_string(), "ab".to_string(), "a".to_string()];
    let t2 = must_teddy(Teddy::from_strs(needles2, false));
    assert!(matches!(
        t2.find(hay1),
        Some(MultiMatch {
            pattern: 0,
            lo: 2,
            hi: 5
        })
    ));
    assert!(matches!(
        t2.find_longest_at(hay1, 0),
        Some(MultiMatch {
            pattern: 0,
            lo: 2,
            hi: 5
        })
    ));
    // Verify Matcher (leftmost-longest) vs Pike (leftmost-first) parity on overlapping alternations!
    let m_ov = Matcher::compile("foo|foobar|bar", CompileOptions::default()).unwrap();
    let p_ov = pike_unicode("foo|foobar|bar").unwrap();
    assert!(m_ov.has_teddy() && m_ov.teddy_is_full());
    let mut w = p_ov.work();
    assert!(matches!(
        find(&m_ov, "xxfoobarzz"),
        Some(Span { lo: 2, hi: 8 })
    ));
    assert!(matches!(
        find_first_bytes(&p_ov, &mut w, "xxfoobarzz".as_bytes(), 0),
        Some(Span { lo: 2, hi: 5 })
    ));
    let ma = find_all(&m_ov, "foobar foo bar");
    assert!(ma.len() == 3 && ma[0].lo == 0 && ma[0].hi == 6);
    let pa = find_all_first_bytes(&p_ov, &mut w, "foobar foo bar".as_bytes());
    assert!(pa.len() == 4 && pa[0].lo == 0 && pa[0].hi == 3 && pa[1].lo == 3 && pa[1].hi == 6);
    // Captures on overlapping alternation still return leftmost-first via pike_captures_exact_at!
    let m_cap = Matcher::compile("(a|ab)", CompileOptions::default()).unwrap();
    assert!(m_cap.has_teddy() && m_cap.teddy_is_full());
    assert!(matches!(find(&m_cap, "zzab"), Some(Span { lo: 2, hi: 4 })));
    let c0 = must_cap(m_cap.captures("zzab"));
    assert!(matches!(c0.get(0), Some(Span { lo: 2, hi: 3 })));
    assert!(matches!(c0.get(1), Some(Span { lo: 2, hi: 3 })));
}

#[test]
fn teddy_utf_8_multi_byte_scalars_and_raw_high_bit_bytes_0x00_0x80_0xff() {
    // Multi-byte UTF-8 alternation through regex Matcher + Pike
    let pat_utf8 = "café|naïve|über|日本語|🚀🔥|Ωmega|Привет|مرحبا|∑∏∫".to_string();
    let m_u = Matcher::compile(&pat_utf8, CompileOptions::default()).unwrap();
    let p_u = pike_unicode(&pat_utf8).unwrap();
    assert!(m_u.has_teddy() && m_u.teddy_is_full());
    let mut hay_u = String::new();
    for _i in 0..5 {
        hay_u.push_str("ordinary ascii padding line with numbers 1234567890 ");
    }
    let p_cafe = hay_u.len();
    hay_u.push_str("café");
    hay_u.push_str("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
    let p_jp = hay_u.len();
    hay_u.push_str("日本語");
    hay_u.push_str("yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy");
    let p_emoji = hay_u.len();
    hay_u.push_str("🚀🔥");
    hay_u.push_str("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz");
    let p_math = hay_u.len();
    hay_u.push_str("∑∏∫");
    let spans_m = find_all(&m_u, &hay_u);
    let spans_p = pike_find_all_bytes(&m_u, hay_u.as_bytes());
    assert!(same_spans(&spans_m, &spans_p));
    assert_eq!(spans_m.len(), 4);
    assert!(spans_m[0].lo == p_cafe && spans_m[1].lo == p_jp);
    assert!(spans_m[2].lo == p_emoji && spans_m[3].lo == p_math);
    let mut pw = p_u.work();
    assert!(same_spans(
        &spans_m,
        &find_all_first_bytes(&p_u, &mut pw, hay_u.as_bytes())
    ));
    // Raw binary needles with 0x00 and 0x80..0xFF via Teddy.from_bytes and Teddy.from_vecs
    let mut b0 = Vec::new();
    b0.push(0x00);
    b0.push(0xff);
    b0.push(0x80);
    let mut b1 = Vec::new();
    b1.push(0xfe);
    b1.push(0xed);
    b1.push(0xab);
    let mut b2 = Vec::new();
    b2.push(0x81);
    b2.push(0x92);
    b2.push(0xa3);
    let mut b3 = Vec::new();
    b3.push(0xf0);
    b3.push(0x00);
    b3.push(0x0f);
    let tb = must_teddy(Teddy::from_bytes(&[b0, b1, b2, b3], false));
    let mut bin = Vec::with_capacity(200);
    for i in 0..100 {
        bin.push(((i * 7 + 1) & 127) as u8);
    }
    let hit_off = bin.len();
    bin.push(0x00);
    bin.push(0xff);
    bin.push(0x80);
    for i in 0..40 {
        bin.push(0x55);
    }
    let hit_off2 = bin.len();
    bin.push(0xfe);
    bin.push(0xed);
    bin.push(0xab);
    let bv = &bin[..];
    let mm1 = must_mm(tb.find(bv));
    assert!(mm1.pattern == 0 && mm1.lo == hit_off && mm1.hi == hit_off + 3);
    let mm2 = must_mm(tb.find_at(bv, mm1.hi));
    assert!(mm2.pattern == 1 && mm2.lo == hit_off2 && mm2.hi == hit_off2 + 3);
    // Teddy.from_vecs (bgrep-compatible signature) with 12 raw byte vectors (FatTeddy)
    let mut vecs: Vec<Vec<u8>> = Vec::new();
    for i in 0..12 {
        let mut v: Vec<u8> = Vec::new();
        v.push((0x80 + i) as u8);
        v.push((0xf0 + (i & 7)) as u8);
        v.push(0xff);
        vecs.push(v);
    }
    let tv = must_teddy(Teddy::from_vecs(&vecs, false));
    assert!(tv.is_fat() && tv.len() == 12 && tv.min_len() == 3);
    let mut hbin = Vec::new();
    for _i in 0..70 {
        hbin.push(0x41);
    }
    hbin.push(0x8b);
    hbin.push(0xf3);
    hbin.push(0xff);
    let mfv = must_mm(tv.find(&hbin[..]));
    assert!(mfv.pattern == 11 && mfv.lo == 70 && mfv.hi == 73);
}

#[test]
fn teddy_case_folding_i_u_unicode_s_k_soundness_and_mixed_fold_prefilter() {
    // 1. ASCII case-insensitive Teddy direct API
    let needles: &[String] = &[
        "error".to_string(),
        "warning".to_string(),
        "fatal".to_string(),
        "panic".to_string(),
        "timeout".to_string(),
        "refused".to_string(),
        "corrupt".to_string(),
        "overflow".to_string(),
        "deadlock".to_string(),
        "aborted".to_string(),
    ];
    let tf = must_teddy(Teddy::from_strs(needles, true));
    assert!(tf.is_fat() && tf.is_folded());
    let hay = "........................................................................TiMeOuT...DEADLOCK".as_bytes();
    let m1 = must_mm(tf.find(hay));
    assert!(m1.pattern == 4 && m1.lo == 72 && m1.hi == 79);
    let m2 = must_mm(tf.find_at(hay, m1.hi));
    assert!(m2.pattern == 8 && m2.lo == 82 && m2.hi == 90);
    // 2. Regex (?i) without s/k -> full folded Teddy
    let m_ic = Matcher::compile(
        "(?i)error|warning|fatal|panic|timeout",
        CompileOptions::default(),
    )
    .unwrap();
    assert!(m_ic.has_teddy() && m_ic.teddy_is_full());
    assert!(same_spans(
        &find_all(&m_ic, "ok ERROR warn WARNING FaTaL"),
        &pike_find_all_bytes(&m_ic, "ok ERROR warn WARNING FaTaL".as_bytes())
    ));
    assert!(m_ic.matches("TiMeOuT") && !m_ic.matches("timeout!"));
    // 3. Unicode (?i) containing `s` (`ſ` U+017F) or `k` (`K` U+212A) expands its 3-way fold orbits cleanly into Teddy!
    let m_sk = Matcher::compile("(?i)error|missing|kernel", CompileOptions::default()).unwrap();
    assert!(m_sk.has_teddy() && m_sk.teddy_is_full());
    assert!(is_match(&m_sk, "xx Kernel yy"));
    assert!(is_match(&m_sk, "xx miſsing yy"));
    assert!(is_match(&m_sk, "xx miſſing yy"));
    let m_ms = Matcher::compile("(?i)error|missing", CompileOptions::default()).unwrap();
    assert!(m_ms.has_teddy() && m_ms.teddy_is_full());
    assert!(is_match(
        &m_ms,
        "..................................................................miſsing"
    ));
    assert!(same_spans(
        &find_all(&m_ms, "aa ERROR bb miſsing cc MISSING dd"),
        &pike_find_all_bytes(&m_ms, "aa ERROR bb miſsing cc MISSING dd".as_bytes())
    ));
    // 4. ASCII mode (?i-u) allows full Teddy even with `s` and `k`!
    let m_au = Matcher::compile(
        "(?i-u)error|missing|kernel|socket",
        CompileOptions::default(),
    )
    .unwrap();
    assert!(m_au.has_teddy() && m_au.teddy_is_full());
    assert!(!is_match(&m_au, "miſsing"));
    assert!(is_match(
        &m_au,
        "........................................................SOCKET"
    ));
    // 5. Mixed case-sensitive & case-insensitive branches -> prefilter mode (full == false), exact DFA verification!
    let m_mix = Matcher::compile("(?i:error)|WARNING", CompileOptions::default()).unwrap();
    assert!(m_mix.has_teddy() && !m_mix.teddy_is_full());
    assert!(is_match(
        &m_mix,
        "........................................................ErRoR"
    ));
    assert!(is_match(
        &m_mix,
        "........................................................WARNING"
    ));
    assert!(!is_match(
        &m_mix,
        "........................................................warning"
    ));
    assert!(same_spans(
        &find_all(&m_mix, "warning ErRoR WARNING error"),
        &pike_find_all_bytes(&m_mix, "warning ErRoR WARNING error".as_bytes())
    ));
}

#[test]
fn teddy_prefix_prefilter_for_general_regexes_word_boundaries_multiline_mixed_anchors_and_64_lit_dfa_bypass()
 {
    // 1. Alternation + regex suffix (including 12-literal where unanchored DFA overflows -> search_teddy_fwd!)
    let p12_re = "(?:error|warning|fatal|panic|timeout|refused|corrupt|overflow|deadlock|aborted|invalid|missing): [0-9]+".to_string();
    let m12 = Matcher::compile(&p12_re, CompileOptions::default()).unwrap();
    assert!(m12.has_teddy() && !m12.teddy_is_full());
    let hay12 = "..................................................................error: abc warning: 42 missing: 999".to_string();
    let s12_m = find_all(&m12, &hay12);
    let s12_p = pike_find_all_bytes(&m12, hay12.as_bytes());
    assert!(same_spans(&s12_m, &s12_p));
    assert_eq!(s12_m.len(), 2);
    // 2. Whole-word boundaries via Matcher.compile(..., word: true) and explicit \b
    let mw = Matcher::compile(
        "error|warning|fatal|panic",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(mw.has_teddy() && !mw.teddy_is_full());
    let hw = "..................................................................errors error_1 error fatal! panicking panic".to_string();
    assert!(same_spans(
        &find_all(&mw, &hw),
        &pike_find_all_bytes(&mw, hw.as_bytes())
    ));
    assert_eq!(find_all(&mw, &hw).len(), 3);
    // 3. Multiline (?m)^ and mixed anchors ^foo|bar routed via Pike with Teddy prefilter
    let mm = Matcher::compile(
        "(?m)^(?:error|warning|fatal|panic)",
        CompileOptions::default(),
    )
    .unwrap();
    assert!(mm.has_teddy() && !mm.teddy_is_full());
    let hm = "ok error\n........................................................\nwarning: 1\nx fatal\npanic!".to_string();
    let sm = find_all(&mm, &hm);
    assert_eq!(sm.len(), 2);
    assert_eq!(&hm[sm[0].lo..sm[0].hi], "warning");
    assert_eq!(&hm[sm[1].lo..sm[1].hi], "panic");
    let mx = Matcher::compile("^error|warning|fatal", CompileOptions::default()).unwrap();
    assert!(mx.has_teddy() && !mx.teddy_is_full());
    assert!(matches!(
        find(&mx, "xx error yy fatal"),
        Some(Span { lo: 12, hi: 17 })
    ));
    assert!(matches!(
        find(&mx, "error yy fatal"),
        Some(Span { lo: 0, hi: 5 })
    ));
    // 4. Captures on prefix-prefiltered and full-Teddy patterns
    let mc = Matcher::compile(
        "(error|warning|fatal|panic|timeout|refused|corrupt|overflow|deadlock): ([0-9]+)",
        CompileOptions::default(),
    )
    .unwrap();
    assert!(mc.has_teddy());
    let caps = mc.captures_all(
        "pad...................................................error: 7 and deadlock: 42!",
    );
    assert_eq!(caps.len(), 2);
    assert!(
        caps[0]
            .text(
                "pad...................................................error: 7 and deadlock: 42!",
                1
            )
            .as_deref()
            == Some("error")
    );
    assert!(
        caps[0]
            .text(
                "pad...................................................error: 7 and deadlock: 42!",
                2
            )
            .as_deref()
            == Some("7")
    );
    assert!(
        caps[1]
            .text(
                "pad...................................................error: 7 and deadlock: 42!",
                1
            )
            .as_deref()
            == Some("deadlock")
    );
    assert!(
        caps[1]
            .text(
                "pad...................................................error: 7 and deadlock: 42!",
                2
            )
            .as_deref()
            == Some("42")
    );
    // 5. 64 long literals (>1024 DFA states if lowered to DFA!) still compile & match via full Teddy!
    let v64_long = make_n_needles(64, "subsystem_event_kind_", "_payload_marker");
    let m64_long = Matcher::compile(&join_alt(&v64_long[..]), CompileOptions::default()).unwrap();
    assert!(m64_long.has_teddy() && m64_long.teddy_is_full());
    let h64 = "..................................................................subsystem_event_kind_3e_payload_marker...end".to_string();
    let sp64 = must_span(find(&m64_long, &h64));
    assert!(sp64.lo == 66 && &h64[sp64.lo..sp64.hi] == "subsystem_event_kind_3e_payload_marker");
    assert!(m64_long.matches("subsystem_event_kind_00_payload_marker"));
    assert!(!m64_long.matches("subsystem_event_kind_00_payload_marke"));
    // 6. Common prefix + alternation + suffix distribution: `err_(?:timeout|refused|corrupt)_v2`
    let mdist = Matcher::compile(
        "err_(?:timeout|refused|corrupt)_v2",
        CompileOptions::default(),
    )
    .unwrap();
    assert!(mdist.has_teddy() && mdist.teddy_is_full());
    assert!(matches!(
        find(&mdist, "err_ok err_refused_v2"),
        Some(Span { lo: 7, hi: 21 })
    ));
    assert!(!is_match(&mdist, "err_refused_v1"));
    // 7. Pathological false-positive prefix (both failed-check budget and FwdStep.Overflow budget) stays fast and exact!
    let m_fp = Matcher::compile(
        "(?:aa|bb|cc|dd|ee|ff|gg|hh|ii|jj)[0-9]+X",
        CompileOptions::default(),
    )
    .unwrap();
    assert!(m_fp.has_teddy() && !m_fp.teddy_is_full());
    let mut h_fp = String::new();
    for _i in 0..200 {
        h_fp.push_str("aa ");
    }
    h_fp.push_str("jj42X");
    assert!(same_spans(
        &find_all(&m_fp, &h_fp),
        &pike_find_all_bytes(&m_fp, h_fp.as_bytes())
    ));
    assert_eq!(find_all(&m_fp, &h_fp).len(), 1);
    let m_redos = Matcher::compile(
        "(?:aa|bb|cc|dd|ee|ff|gg|hh|ii|jj).*Z",
        CompileOptions::default(),
    )
    .unwrap();
    assert!(m_redos.has_teddy() && !m_redos.teddy_is_full());
    let mut h_re = String::new();
    for _i in 0..120 {
        h_re.push_str("aa");
    }
    assert!(!is_match(&m_redos, &h_re));
    h_re.push_str("Z");
    assert!(same_spans(
        &find_all(&m_redos, &h_re),
        &pike_find_all_bytes(&m_redos, h_re.as_bytes())
    ));
    assert_eq!(find_all(&m_redos, &h_re).len(), 1);
}

#[test]
fn teddy_differential_fuzz_parity_against_non_teddy_pikevm_across_ascii_utf_8_and_invalid_utf_8() {
    let pats: &[String] = &["error|warning|fatal|panic".to_string(), "error|warning|fatal|panic|timeout|refused|corrupt|overflow|deadlock|aborted|invalid|missing".to_string(), "a|ab|abc|bc|cd|de|ef|fg|gh|hi".to_string(), "(?:http|https)://(?:api|www|cdn)".to_string(), "(?i)error|warning|fatal|panic|timeout".to_string(), "(?:foo|bar|baz|qux)[0-9]+".to_string(), "\\b(?:cat|dog|fox|owl|bee|ant|elk|yak|emu|cod)\\b".to_string(), "café|naïve|über|日本語".to_string()];
    let mut ms: Vec<Matcher> = Vec::new();
    for i in 0..pats.len() {
        let m = Matcher::compile(&pats[i], CompileOptions::default()).unwrap();
        assert!(m.has_teddy());
        ms.push(m);
    }
    let tokens: &[String] = &[
        "error".to_string(),
        "WARNING".to_string(),
        "fatal".to_string(),
        "panic".to_string(),
        "timeout".to_string(),
        "missing".to_string(),
        "abc".to_string(),
        "ab".to_string(),
        "a".to_string(),
        "gh".to_string(),
        "hi".to_string(),
        "https://api".to_string(),
        "http://cdn".to_string(),
        "foo42".to_string(),
        "bar".to_string(),
        "qux9".to_string(),
        "cat".to_string(),
        "cats".to_string(),
        "dog".to_string(),
        "yak".to_string(),
        "café".to_string(),
        "naïve".to_string(),
        "über".to_string(),
        "日本語".to_string(),
        " ".to_string(),
        "\n".to_string(),
        ".".to_string(),
        "x".to_string(),
        "0".to_string(),
        "z".to_string(),
    ];
    let pats_len = pats.len();
    property(
        "teddy_differential_fuzz_pikevm",
        0x1234_5678_9abc_def1,
        50,
        |t| {
            let target = t.uint_span(1, 180);
            let mut hb = Vec::with_capacity(target + 32);
            while hb.len() < target {
                let r = t.pick(36);
                if r < tokens.len() {
                    hb.extend_from_slice((&tokens[r]).as_bytes());
                } else if r == 30 {
                    hb.push(0x00);
                } else if r == 31 {
                    hb.push(0x80);
                // stray continuation
                } else if r == 32 {
                    hb.push(0xff);
                // invalid UTF-8
                } else if r == 33 {
                    hb.push(0xc3);
                // truncated 2-byte lead
                } else if r == 34 {
                    hb.push(0xe2);
                    hb.push(0x82);
                // truncated 3-byte
                } else {
                    hb.extend_from_slice("..........".as_bytes());
                }
            }
            let dv = &hb[..];
            // Check find_at at a mid-buffer offset too (including potential mid-UTF-8 byte).
            let mid = t.uint_span(0, dv.len());
            t.show("hay_len", &format!("{:?}", dv.len()));
            t.show("mid", &format!("{:?}", mid));
            // Skip pat index 2 ("a|ab|abc|...") for find_all length parity because Matcher is
            // leftmost-longest while Pike is leftmost-first; verify start offset + is_match parity.
            td_fuzz_check(&ms[..], pats_len, dv, mid, t)
        },
    );
}

#[test]
fn next_candidate_is_sound_across_teddy_and_ast_prefilters() {
    let pats: &[String] = &[
        "error|warning|fatal|panic".to_string(),
        "(?:foo|bar|baz|qux)[0-9]+".to_string(),
        "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string(),
        "\\w+@\\w+\\.\\w+".to_string(),
        "(?i)[0-9]+foo[0-9]+".to_string(),
        "a*".to_string(),
    ];
    let hays: &[String] = &[
        String::new(),
        "no matches here".to_string(),
        "xx2024-05-03yy".to_string(),
        "mail a@b.co trailing".to_string(),
        "xxFOOBAR42yy".to_string(),
        "error then warning".to_string(),
        "foo42 and baz9".to_string(),
        "aaaa".to_string(),
    ];
    for pi in 0..pats.len() {
        let m = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        for hi in 0..hays.len() {
            let data = hays[hi].as_bytes();
            for to in 0..data.len() + 1 {
                for from in 0..to + 1 {
                    let got = m.next_candidate(data, from, to);
                    assert!(got >= from && got <= to);
                    let reference: Option<Span> = search(&m, data, from);
                    if let Some(span) = reference {
                        assert!(got <= span.hi);
                    }
                }
            }
        }
    }
    let exact_teddy = Matcher::compile("error|warning", CompileOptions::default()).unwrap();
    assert_eq!(exact_teddy.next_candidate("xxerror".as_bytes(), 0, 7), 2);
    let exact_pair =
        Matcher::compile("[0-9]{4}-[0-9]{2}-[0-9]{2}", CompileOptions::default()).unwrap();
    assert_eq!(
        exact_pair.next_candidate("xx2024-05-03".as_bytes(), 0, 12),
        6
    );
    let mut long_data = Vec::new();
    for _i in 0..70 {
        long_data.push(b'x');
    }
    long_data.extend_from_slice("2024-05-03".as_bytes());
    assert_eq!(
        exact_pair.next_candidate(&long_data[..], 0, long_data.len()),
        74
    );
    let exact_byte = Matcher::compile("\\w+@\\w+\\.\\w+", CompileOptions::default()).unwrap();
    assert_eq!(exact_byte.next_candidate("a@b.co".as_bytes(), 0, 6), 1);
    let m = Matcher::compile("error|warning", CompileOptions::default()).unwrap();
    let mut raw = Vec::new();
    raw.extend_from_slice("xx".as_bytes());
    raw.push(0xff);
    raw.extend_from_slice("error".as_bytes());
    let hit = m.next_candidate(&raw[..], 0, raw.len());
    let reference: Option<Span> = search(&m, &raw[..], 0);
    assert!(reference.is_some());
    if let Some(span) = reference {
        assert!(hit <= span.hi);
    }
    assert_eq!(hit, 3);
}

pub(crate) fn td_matches_eq(got: &[Span], want: &[MultiMatch]) -> bool {
    if got.len() != want.len() {
        return false;
    }
    for i in 0..got.len() {
        let g = got[i];
        let w = want[i];
        if g.lo != w.lo || g.hi != w.hi {
            return false;
        }
    }
    true
}

#[test]
fn teddy_single_pass_find_all_spans_into_matches_scalar_find_all_across_slim_fat_merged_12_fat_2col_13_16_fold_boundaries_and_overlaps()
 {
    let lits6: Vec<String> = vec![
        "alpha".to_string(),
        "beta".to_string(),
        "gamma".to_string(),
        "delta".to_string(),
        "svc-07".to_string(),
        "svc-19".to_string(),
    ];
    let lits10: Vec<String> = vec![
        "ERROR".to_string(),
        "WARN".to_string(),
        "NEEDLE_A".to_string(),
        "svc-07".to_string(),
        "svc-19".to_string(),
        "alpha".to_string(),
        "omega".to_string(),
        "theta".to_string(),
        "lambda".to_string(),
        "delta".to_string(),
    ];
    let lits12: Vec<String> = vec![
        "ERROR".to_string(),
        "WARN".to_string(),
        "NEEDLE_A".to_string(),
        "svc-07".to_string(),
        "svc-19".to_string(),
        "alpha".to_string(),
        "omega".to_string(),
        "theta".to_string(),
        "lambda".to_string(),
        "delta".to_string(),
        "gamma".to_string(),
        "sigma".to_string(),
    ];
    let lits13: Vec<String> = vec![
        "ERROR".to_string(),
        "WARN".to_string(),
        "NEEDLE_A".to_string(),
        "svc-07".to_string(),
        "svc-19".to_string(),
        "alpha".to_string(),
        "omega".to_string(),
        "theta".to_string(),
        "lambda".to_string(),
        "delta".to_string(),
        "gamma".to_string(),
        "sigma".to_string(),
        "kappa".to_string(),
    ];
    let lits_ov: Vec<String> = vec![
        "svc-0".to_string(),
        "svc-07".to_string(),
        "svc-079".to_string(),
        "ab".to_string(),
        "abc".to_string(),
        "abcd".to_string(),
        "abcdefg".to_string(),
        "abcdefgh".to_string(),
        "abcdefghi".to_string(),
        "0123456789abcdef0123456789abcdef01234567".to_string(),
    ];
    let t6 = must_teddy(Teddy::from_strs(&lits6[..], false));
    let t10 = must_teddy(Teddy::from_strs(&lits10[..], false));
    let t12 = must_teddy(Teddy::from_strs(&lits12[..], false));
    let t13 = must_teddy(Teddy::from_strs(&lits13[..], false));
    let t10f = must_teddy(Teddy::from_strs(&lits10[..], true));
    let tov = must_teddy(Teddy::from_strs(&lits_ov[..], false));
    assert!(!t6.is_fat() && t10.is_fat() && t12.is_fat() && t13.is_fat() && t10f.is_fat());
    let mut got: Vec<Span> = Vec::new();
    // Sweep haystack lengths 0..270 with chunk-straddling hits at 32/64 and raw high-bit padding.
    for len in 0..=270 {
        let mut b = Vec::with_capacity(len);
        for i in 0..len {
            let v: u8 = if (i % 17) == 0 {
                0xff
            } else if (i % 13) == 0 {
                0x00
            } else {
                b'x'
            };
            b.push(v);
        }
        if len >= 38 {
            let w1 = b"NEEDLE_A";
            for j in 0..8 {
                b[30 + j] = w1[j];
            }
        }
        if len >= 70 {
            let w2 = b"svc-07";
            for j in 0..6 {
                b[62 + j] = w2[j];
            }
        }
        if len >= 10 {
            let w3 = b"lambda";
            for j in 0..6 {
                b[len - 6 + j] = w3[j];
            }
        }
        let d = &b[..];
        got.clear();
        teddy_find_all_spans_into(&t6, d, true, &mut got);
        assert!(td_matches_eq(&got, &t6.find_all_longest(d)));
        got.clear();
        teddy_find_all_spans_into(&t10, d, true, &mut got);
        assert!(td_matches_eq(&got, &t10.find_all_longest(d)));
        got.clear();
        teddy_find_all_spans_into(&t12, d, true, &mut got);
        assert!(td_matches_eq(&got, &t12.find_all_longest(d)));
        got.clear();
        teddy_find_all_spans_into(&t13, d, true, &mut got);
        assert!(td_matches_eq(&got, &t13.find_all_longest(d)));
        got.clear();
        teddy_find_all_spans_into(&t10f, d, true, &mut got);
        assert!(td_matches_eq(&got, &t10f.find_all_longest(d)));
        // Directly exercise both u16 and u32 merged-3col variants on every host OS.
        if len >= 36 {
            let w10 = t10.find_all_longest(d);
            let inline_longest = BatchInlineSink {
                kind: MatchKind::LeftmostLongest,
            };
            let cold_longest = BatchColdSink {
                kind: MatchKind::LeftmostLongest,
            };
            got.clear();
            assert!(scan_fat3_merged_u16(&inline_longest, &t10, d, &mut got).is_none());
            assert!(td_matches_eq(&got, &w10));
            got.clear();
            assert!(scan_fat3_merged_u32(&cold_longest, &t10, d, &mut got).is_none());
            assert!(td_matches_eq(&got, &w10));
            let w13 = t13.find_all_longest(d);
            got.clear();
            assert!(scan_fat2_u16(&inline_longest, &t13, d, &mut got).is_none());
            assert!(td_matches_eq(&got, &w13));
            got.clear();
            assert!(scan_fat2_u32(&cold_longest, &t13, d, &mut got).is_none());
            assert!(td_matches_eq(&got, &w13));
        }
    }
    // Overlapping prefix needles (longest vs first) + 40-byte literal forcing min_start skip past chunk boundary.
    let mut ov = Vec::new();
    for _i in 0..28 {
        ov.push(b'.');
    }
    ov.extend_from_slice("0123456789abcdef0123456789abcdef01234567".as_bytes());
    ov.extend_from_slice("svc-079 svc-07 svc-0 abcdefghi abcdefgh abcdefg abcd abc ab ".as_bytes());
    ov.extend_from_slice("svc-079".as_bytes());
    let ovd = &ov[..];
    got.clear();
    teddy_find_all_spans_into(&tov, ovd, true, &mut got);
    assert!(td_matches_eq(&got, &tov.find_all_longest(ovd)));
    got.clear();
    teddy_find_all_spans_into(&tov, ovd, false, &mut got);
    assert!(td_matches_eq(&got, &tov.find_all(ovd)));
    if ovd.len() >= 40 {
        let wt = tov.find_all_longest(ovd);
        let wf = tov.find_all(ovd);
        got.clear();
        assert!(
            scan_fat2_u16(
                &BatchInlineSink {
                    kind: MatchKind::LeftmostLongest
                },
                &tov,
                ovd,
                &mut got
            )
            .is_none()
        );
        assert!(td_matches_eq(&got, &wt));
        got.clear();
        assert!(
            scan_fat2_u32(
                &BatchColdSink {
                    kind: MatchKind::LeftmostLongest
                },
                &tov,
                ovd,
                &mut got
            )
            .is_none()
        );
        assert!(td_matches_eq(&got, &wt));
        got.clear();
        assert!(
            scan_fat2_u16(
                &BatchInlineSink {
                    kind: MatchKind::LeftmostFirst
                },
                &tov,
                ovd,
                &mut got
            )
            .is_none()
        );
        assert!(td_matches_eq(&got, &wf));
        got.clear();
        assert!(
            scan_fat2_u32(
                &BatchColdSink {
                    kind: MatchKind::LeftmostFirst
                },
                &tov,
                ovd,
                &mut got
            )
            .is_none()
        );
        assert!(td_matches_eq(&got, &wf));
    }
    // Folded case-insensitive matching across chunk boundaries.
    let mut fd = Vec::new();
    for _i in 0..30 {
        fd.push(b'_');
    }
    fd.extend_from_slice("eRrOr wArN nEeDlE_a sVc-07 LaMbDa DeLtA ".as_bytes());
    for _i in 0..30 {
        fd.push(b'_');
    }
    let fdv = &fd[..];
    got.clear();
    teddy_find_all_spans_into(&t10f, fdv, true, &mut got);
    assert!(td_matches_eq(&got, &t10f.find_all_longest(fdv)));
    assert_eq!(got.len(), 6);
}

#[test]
fn teddy_adaptive_wide_slim_escalation_fat_inline_c2_single_pass_and_small_ascii_class_expansion() {
    let mut got: Vec<Span> = Vec::new();
    // 1. Small strictly-ASCII class expansion -> full Teddy on regex-redux DNA pattern.
    let m_dna = Matcher::compile_with_unicode(
        "[cgt]gggtaaa|tttaccc[acg]",
        &ascii(),
        CompileOptions::default(),
    )
    .unwrap();
    assert!(m_dna.has_teddy() && m_dna.teddy_is_full());
    let mut dna = Vec::with_capacity(4200);
    let mut x: usize = 12345;
    for i in 0..4000 {
        x = (x * 1103515245 + 12345) & 0x7fffffff;
        let r = (x >> 16) & 3;
        dna.push(if r == 0 {
            b'a'
        } else if r == 1 {
            b'c'
        } else if r == 2 {
            b'g'
        } else {
            b't'
        });
        if i == 500 {
            dna.extend_from_slice("cgggtaaa".as_bytes());
        }
        if i == 1500 {
            dna.extend_from_slice("agggtaaa".as_bytes());
        }
        if i == 2500 {
            dna.extend_from_slice("tttacccg".as_bytes());
        }
        if i == 3500 {
            dna.extend_from_slice("tttacccg".as_bytes());
        }
    }
    let dd = &dna[..];
    got.clear();
    m_dna.find_all_bytes_into(dd, &mut got);
    let pw = pike_find_all_bytes(&m_dna, dd);
    assert_eq!(got.len(), pw.len());
    for i in 0..got.len() {
        assert!(got[i].lo == pw[i].lo && got[i].hi == pw[i].hi);
    }
    // Mixed case-sensitive class + folded literal stays sound (prefilter, not full).
    let m_mix_cls = Matcher::compile("(?i:foo)[ab]|bar", CompileOptions::default()).unwrap();
    assert!(m_mix_cls.has_teddy() && !m_mix_cls.teddy_is_full());
    assert!(
        is_match(&m_mix_cls, "FOOa")
            && !is_match(&m_mix_cls, "FOOA")
            && is_match(&m_mix_cls, "bar")
    );
    // 2. Adaptive 3-col (min_len == 3, folded) and 4-col (min_len >= 4) Slim escalation.
    let lits_f3: Vec<String> = vec![
        "Twain".to_string(),
        "Sherlock".to_string(),
        "Huck".to_string(),
        "Tom".to_string(),
    ];
    let tf3 = must_teddy(Teddy::from_strs(&lits_f3[..], true));
    let mut fhay = Vec::with_capacity(6000);
    for _i in 0..250 {
        fhay.extend_from_slice("to stone into auto total ".as_bytes());
    }
    fhay.extend_from_slice("Tom sherlock tWaIn hUcK ".as_bytes());
    for _i in 0..250 {
        fhay.extend_from_slice("to stop ".as_bytes());
    }
    let fhd = &fhay[..];
    got.clear();
    teddy_find_all_spans_into(&tf3, fhd, true, &mut got);
    assert!(td_matches_eq(&got, &tf3.find_all_longest(fhd)));
    let lits_t4: Vec<String> = vec!["agggtaaa".to_string(), "tttaccct".to_string()];
    let t4 = must_teddy(Teddy::from_strs(&lits_t4[..], false));
    got.clear();
    teddy_find_all_spans_into(&t4, dd, true, &mut got);
    assert!(td_matches_eq(&got, &t4.find_all_longest(dd)));
    // 3. Fat inline_c2 single-pass (24 literals guarantees inline_c2 = true).
    let lits24: Vec<String> = vec![
        "alpha".to_string(),
        "beta".to_string(),
        "gamma".to_string(),
        "delta".to_string(),
        "epsilon".to_string(),
        "zeta".to_string(),
        "etaa".to_string(),
        "theta".to_string(),
        "iota".to_string(),
        "kappa".to_string(),
        "lambda".to_string(),
        "muuu".to_string(),
        "nuuu".to_string(),
        "xiii".to_string(),
        "omicron".to_string(),
        "piii".to_string(),
        "rhoo".to_string(),
        "sigma".to_string(),
        "tauu".to_string(),
        "upsilon".to_string(),
        "phii".to_string(),
        "chii".to_string(),
        "psii".to_string(),
        "omega".to_string(),
    ];
    let t24 = must_teddy(Teddy::from_strs(&lits24[..], false));
    assert!(t24.is_fat());
    let mut h24 = Vec::with_capacity(1024);
    for _i in 0..10 {
        h24.extend_from_slice("xx alpha yy omega zz lambda ww theta ".as_bytes());
    }
    let h24d = &h24[..];
    got.clear();
    teddy_find_all_spans_into(&t24, h24d, true, &mut got);
    assert!(td_matches_eq(&got, &t24.find_all_longest(h24d)));
    got.clear();
    let cold_first = BatchColdSink {
        kind: MatchKind::LeftmostFirst,
    };
    assert!(scan_fat3_inline_u32(&cold_first, &t24, h24d, &mut got).is_none());
    assert!(td_matches_eq(&got, &t24.find_all(h24d)));
}

#[test]
fn fast_paths_twin_teddy_inner_pair_before_mask_one_pass_captures_pike_loop_accel() {
    // 1. Twin expansion ordering & >64 budget cap
    let mk = Matcher::compile("(?i)k|kelvin", CompileOptions::default()).unwrap();
    let h_k = "Kelvin Kelvin k".to_string();
    assert!(same_spans(
        &find_all(&mk, &h_k),
        &find_all_bytes_raw(&mk, h_k.as_bytes())
    ));
    assert!(matches!(find(&mk, &h_k), Some(Span { lo: 0, hi: 8 })));
    let m_over = Matcher::compile("(?i)sssssss|aaaaaaa", CompileOptions::default()).unwrap();
    assert!(!m_over.has_teddy());
    assert!(is_match(&m_over, "xx sſsſsſs yy"));
    let m_cap64 = Matcher::compile("(?i)sssss|aaaaaaa", CompileOptions::default()).unwrap();
    assert!(m_cap64.has_teddy() && m_cap64.teddy_is_full());
    assert!(is_match(&m_cap64, "xx sſSſs yy"));
    // 2. InnerSkip.Pair AVX2 + before_mask with non-ASCII and dead short prefix
    let m_em = Matcher::compile("[\\w.+-]+@[\\w-]+\\.[\\w.-]+", CompileOptions::default()).unwrap();
    let h_em = "café.u@ex.io xxxxxxxxxx a@b.c".to_string();
    assert!(same_spans(
        &find_all(&m_em, &h_em),
        &pike_find_all_bytes(&m_em, h_em.as_bytes())
    ));
    let m_ing = Matcher::compile("[a-zA-Z]+ing\\b", CompileOptions::default()).unwrap();
    let h_ing = "caféing walking ing running".to_string();
    assert!(same_spans(
        &find_all(&m_ing, &h_ing),
        &pike_find_all_bytes(&m_ing, h_ing.as_bytes())
    ));
    // 3. One-pass anchored captures (present/absent optional, ambiguous fallback, non-ASCII)
    let m_iso = Matcher::compile(
        "(\\d{4})-(\\d{2})(?:\\.(\\d+))?(Z|[+-]\\d{2})",
        CompileOptions::default(),
    )
    .unwrap();
    let cs = m_iso.captures_all("2026-12Z 2026-01.99+02");
    assert_eq!(cs.len(), 2);
    assert!(cs[0].get(3).is_none() && matches!(cs[1].get(3), Some(Span { lo: 17, hi: 19 })));
    let m_amb = Matcher::compile("(a|ab)(c|bc)", CompileOptions::default()).unwrap();
    let ca: Option<Captures> = m_amb.captures("abc");
    assert!(ca.is_some());
    if let Some(c) = &ca {
        assert!(
            matches!(c.get(1), Some(Span { lo: 0, hi: 1 }))
                && matches!(c.get(2), Some(Span { lo: 1, hi: 3 }))
        );
    }
    // 4. Pike loop accel: greedy .*$, lazy .*?lit, fallback arm, CRLF, invalid UTF-8
    let m_alt = Matcher::compile("(?s)BEGIN.*?END|WARN", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_alt, "BEGIN WARN"),
        Some(Span { lo: 6, hi: 10 })
    ));
    assert!(matches!(
        find(&m_alt, "BEGIN WARN END"),
        Some(Span { lo: 0, hi: 14 })
    ));
    let m_nl = Matcher::compile("BEGIN.*?END", CompileOptions::default()).unwrap();
    assert!(find(&m_nl, "BEGIN\nEND").is_none());
    let m_ml = Matcher::compile("(?m)^ERROR.*$", CompileOptions::default()).unwrap();
    let bad: [u8; 9] = [69, 82, 82, 79, 82, 0xff, 10, 120, 10];
    assert_eq!(find_all_bytes(&m_ml, &bad).len(), 0);
    // Linear-time guard when dotstar accel fails on missing literal or trailing non-ASCII.
    let m_lazy_miss = Matcher::compile("(?s)^.*?X", CompileOptions::default()).unwrap();
    let big_a = vec![97; 65536];
    assert!(find_bytes(&m_lazy_miss, &big_a[..]).is_none());
    let mut big_line = Vec::with_capacity(65544);
    big_line.push(69);
    big_line.push(82);
    big_line.push(82);
    big_line.push(79);
    big_line.push(82);
    for _ in 0..65530 {
        big_line.push(97);
    }
    big_line.push(0xc3);
    big_line.push(0xa9);
    big_line.push(10);
    assert!(matches!(
        find_bytes(&m_ml, &big_line[..]),
        Some(Span { lo: 0, hi: 65537 })
    ));
    // 5. Greedy StartLine dotstar accel must still seed a new line after a cross-line prefix.
    let m_cross = Matcher::compile(
        "(?m)^(?:a\\n.*x|c)",
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&m_cross, "a\nc"),
        Some(Span { lo: 2, hi: 3 })
    ));
    assert!(matches!(
        find(&m_cross, "a\nxx"),
        Some(Span { lo: 0, hi: 4 })
    ));
    // 6. Unicode case-insensitive multi-literal Teddy expansion + raw-byte exclusion.
    let m_uci = Matcher::compile(
        "(?i)café|naïve|résumé|über|straße",
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_uci.has_teddy() && m_uci.teddy_is_full());
    assert_eq!(
        find_all_bytes(&m_uci, "CAFÉ NaÏve RÉSUMÉ ÜBER STRAẞE cafe".as_bytes()).len(),
        5
    );
    let m_raw_u = Matcher::compile(
        "(?-u)[\\x80\\x81]foo|bar",
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find_bytes(&m_raw_u, &[0x80, 0x66, 0x6f, 0x6f]),
        Some(Span { lo: 0, hi: 4 })
    ));
    assert!(matches!(
        find_bytes(&m_raw_u, &[0xc2, 0x80, 0x66, 0x6f, 0x6f]),
        Some(Span { lo: 1, hi: 5 })
    ));
}

#[test]
fn teddy_rejects_empty_needles_and_u32_slab_length_boundaries_without_wrapping() {
    let max32 = u32::MAX as usize;
    assert!(!teddy_fits_u32(0, 0));
    assert!(teddy_fits_u32(0, 1));
    assert!(teddy_fits_u32(0, max32));
    assert!(!teddy_fits_u32(0, max32 + 1));
    assert!(!teddy_fits_u32(1, max32));
    assert!(teddy_fits_u32(max32 - 1, 1));
    assert!(!teddy_fits_u32(max32 - 1, 2));
    assert!(!teddy_fits_u32(max32, 1));
    assert!(!teddy_fits_u32(usize::MAX, 1));
    assert!(!teddy_fits_u32(1, usize::MAX));
    let mut b1 = Vec::new();
    b1.extend_from_slice("Ab".as_bytes());
    let mut b2 = Vec::new();
    b2.extend_from_slice("Cd".as_bytes());
    let b_empty = Vec::new();
    assert!(Teddy::from_bytes(&[b1.clone(), b_empty], false).is_none());
    let tb = must_teddy(Teddy::from_bytes(&[b1, b2], true));
    assert!(
        tb.len() == 2 && tb.matches_whole("ab".as_bytes()) && tb.matches_whole("cd".as_bytes())
    );
    let v1: Vec<u8> = vec![65, 66];
    let v2: Vec<u8> = vec![67, 68];
    let v_empty: Vec<u8> = Vec::new();
    assert!(Teddy::from_vecs(&vec![v1.clone(), v_empty], false).is_none());
    let tv = must_teddy(Teddy::from_vecs(&vec![v1, v2], true));
    assert!(
        tv.len() == 2 && tv.matches_whole("ab".as_bytes()) && tv.matches_whole("cd".as_bytes())
    );
}

/// Scalar byte-by-byte literal match at `at` reading `teddy.blob`, `off`, and `len` directly.
pub(crate) fn ref_teddy_match_at(teddy: &Teddy, data: &[u8], at: usize, kind: MatchKind) -> usize {
    if at >= data.len() {
        return 0;
    }
    let remaining = data.len() - at;
    let mut best_len = 0;
    for pattern in 0..teddy.count {
        let needle_len = teddy.len[pattern] as usize;
        if needle_len == 0 || needle_len > remaining || needle_len <= best_len {
            continue;
        }
        let base = teddy.off[pattern] as usize;
        if oracle_eq_bytes(data, at, &teddy.blob[base..base + needle_len], teddy.fold) {
            if matches!(kind, MatchKind::LeftmostFirst) {
                return needle_len;
            }
            best_len = needle_len;
        }
    }
    best_len
}

/// Independent scalar byte-by-byte reference oracle for `Teddy` batch `find_all`.
pub(crate) fn ref_teddy_find_all(teddy: &Teddy, data: &[u8], kind: MatchKind) -> Vec<Span> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let matched = ref_teddy_match_at(teddy, data, at, kind);
        if matched > 0 {
            out.push(Span {
                lo: at,
                hi: at + matched,
            });
            at += matched;
        } else {
            at += 1;
        }
    }
    out
}

/// Independent scalar reference oracle for fused `Teddy` prefilter `find_all`.
pub(crate) fn ref_teddy_prefilter_find_all(
    matcher: &Matcher,
    teddy: &Teddy,
    data: &[u8],
    out: &mut Vec<Span>,
) -> Option<usize> {
    let mut at = 0;
    while at < data.len() {
        if ref_teddy_match_at(teddy, data, at, MatchKind::LeftmostFirst) == 0 {
            at += 1;
            continue;
        }
        match teddy_pf_verify_fwd(matcher, data, at) {
            FwdStep::Overflow => {
                return Some(at);
            }
            FwdStep::Match(hi) => {
                out.push(Span { lo: at, hi });
                at = hi;
            }
            FwdStep::NoMatch => {
                let width = match_utf8(data, at);
                at += if width == 0 { 1 } else { width };
            }
        }
    }
    None
}

pub(crate) fn filled_bytes(len: usize, fill: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        out.push(fill);
    }
    out
}

pub(crate) fn stamp_at(target: &mut Vec<u8>, at: usize, bytes: &[u8]) {
    if at <= target.len() && bytes.len() <= target.len() - at {
        for k in 0..bytes.len() {
            target[at + k] = bytes[k];
        }
    }
}

pub(crate) fn assert_batch_plans_match(teddy: &Teddy, data: &[u8], kind: MatchKind) {
    let want = ref_teddy_find_all(teddy, data, kind);
    let longest = matches!(kind, MatchKind::LeftmostLongest);
    let mut got = Vec::new();
    teddy_find_all_spans_into(teddy, data, longest, &mut got);
    assert!(same_spans(&got, &want));
    got.clear();
    teddy_find_all_spans_into_pure(teddy, data, longest, &mut got);
    assert!(same_spans(&got, &want));
    if data.len() >= teddy.min_len {
        let starts = data.len() - teddy.min_len + 1;
        let narrow = select_scan_plan(teddy, starts, MergePolicy::AllowInlineMerge);
        got.clear();
        assert!(
            run_narrow_plan(narrow, &BatchInlineSink { kind }, teddy, data, &mut got).is_none()
        );
        assert!(same_spans(&got, &want));
        let wide = select_scan_plan(teddy, starts, MergePolicy::KeepInlineDual);
        got.clear();
        assert!(run_wide_plan(wide, &BatchColdSink { kind }, teddy, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
    }
}

pub(crate) fn assert_pf_plans_match(matcher: &Matcher, teddy: &Teddy, data: &[u8]) {
    let mut want = Vec::new();
    let want_bail = ref_teddy_prefilter_find_all(matcher, teddy, data, &mut want);
    assert!(want_bail.is_none());
    let mut full = Vec::new();
    matcher.find_all_bytes_into(data, &mut full);
    assert!(same_spans(&want, &full));
    let mut got = Vec::new();
    assert_eq!(
        teddy_find_all_pf_into(matcher, teddy, data, &mut got),
        data.len() + 1
    );
    assert!(same_spans(&got, &want));
    if data.len() >= teddy.min_len {
        let starts = data.len() - teddy.min_len + 1;
        let narrow = select_scan_plan(teddy, starts, MergePolicy::AllowInlineMerge);
        got.clear();
        assert!(run_narrow_plan(narrow, matcher, teddy, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
        let wide = select_scan_plan(teddy, starts, MergePolicy::KeepInlineDual);
        got.clear();
        assert!(run_wide_plan(wide, matcher, teddy, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
    }
}

pub(crate) fn make_dna_haystack(len: usize, needle: &[u8]) -> Vec<u8> {
    let alphabet = b"ACGT";
    let mut out = Vec::with_capacity(len);
    let mut state: usize = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..len {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        out.push(alphabet[(state >> 62) & 3]);
    }
    stamp_at(&mut out, 12, needle);
    stamp_at(&mut out, 300, needle);
    if len > 900 {
        stamp_at(&mut out, 820, needle);
    }
    if len > needle.len() + 8 {
        stamp_at(&mut out, len - needle.len() - 3, needle);
    }
    out
}

pub(crate) fn make_overflow_haystack(
    len: usize,
    prior_at: Option<usize>,
    prior: &[u8],
    spill_at: usize,
    lead: &[u8],
) -> Vec<u8> {
    let mut out = filled_bytes(len, b'.');
    if let Some(at) = prior_at {
        stamp_at(&mut out, at, prior);
    }
    stamp_at(&mut out, spill_at, lead);
    let start = spill_at + lead.len();
    for k in 0..260 {
        if start + k < len {
            out[start + k] = b'x';
        }
    }
    out
}

pub(crate) static TEDDY_BOUNDARIES: [usize; 18] = [
    31, 32, 33, 63, 64, 65, 95, 96, 97, 127, 128, 129, 191, 192, 193, 223, 224, 225,
];

pub(crate) static TEDDY_HIGH_OFFSETS: [usize; 3] = [20, 44, 88];

pub(crate) static TEDDY_WORDS_10: [&'static str; 10] = [
    "alpha", "bravo", "delta", "gamma", "kappa", "omega", "sigma", "theta", "zebra", "quark",
];

pub(crate) static TEDDY_WORDS_13: [&'static str; 13] = [
    "alpha", "bravo", "delta", "gamma", "KAPPA", "omega", "SIGMA", "theta", "zebra", "quark",
    "FJORD", "GLYPH", "NYMPH",
];

pub(crate) static TEDDY_WORDS_24: [&'static str; 24] = [
    "alpha", "bravo", "delta", "gamma", "kappa", "omega", "sigma", "theta", "zebra", "quark",
    "fjord", "glyph", "nymph", "pixel", "quartz", "vortex", "waltz", "xenon", "yacht", "bison",
    "cedar", "ember", "flint", "hazel",
];

#[test]
fn teddy_batch_scanners_match_ref_teddy_find_all() {
    let t10 = must_teddy(Teddy::from_strs(&TEDDY_WORDS_10.map(str::to_string), false));
    assert!(t10.fat && !t10.tbl.inline_c2 && t10.tbl.has_c2 && t10.count == 10 && !t10.fold);
    assert_eq!(t10.min_len, 5);
    let t13 = must_teddy(Teddy::from_strs(&TEDDY_WORDS_13.map(str::to_string), false));
    assert!(t13.fat && !t13.tbl.inline_c2 && t13.tbl.has_c2 && t13.count == 13 && !t13.fold);
    let t24 = must_teddy(Teddy::from_strs(&TEDDY_WORDS_24.map(str::to_string), false));
    assert!(t24.fat && t24.tbl.inline_c2 && t24.tbl.has_c2 && t24.tbl.has_c3 && t24.count == 24);
    let t10_fold = must_teddy(Teddy::from_strs(&TEDDY_WORDS_10.map(str::to_string), true));
    assert!(t10_fold.fat && t10_fold.fold && t10_fold.count == 10);
    let mut got = Vec::new();
    let inline_first = BatchInlineSink {
        kind: MatchKind::LeftmostFirst,
    };
    let cold_first = BatchColdSink {
        kind: MatchKind::LeftmostFirst,
    };
    let inline_longest = BatchInlineSink {
        kind: MatchKind::LeftmostLongest,
    };
    let cold_longest = BatchColdSink {
        kind: MatchKind::LeftmostLongest,
    };
    for starts in &TEDDY_BOUNDARIES {
        let len = *starts + t10.min_len - 1;
        let mut hay = filled_bytes(len, b'.');
        // Cross half boundaries (16, 32, 64, 128) and place hits in high halves and tail.
        stamp_at(&mut hay, 14, b"alpha");
        stamp_at(&mut hay, 30, b"bravo");
        stamp_at(&mut hay, 62, b"delta");
        stamp_at(&mut hay, 90, b"gamma");
        stamp_at(&mut hay, 126, b"omega");
        stamp_at(&mut hay, 188, b"quark");
        stamp_at(&mut hay, *starts - 1, b"zebra");
        let data = &hay[..];
        assert_batch_plans_match(&t10, data, MatchKind::LeftmostFirst);
        assert_batch_plans_match(&t13, data, MatchKind::LeftmostLongest);
        assert_batch_plans_match(&t24, data, MatchKind::LeftmostFirst);
        let w10 = ref_teddy_find_all(&t10, data, MatchKind::LeftmostFirst);
        got.clear();
        assert!(scan_fat3_merged_u16(&inline_first, &t10, data, &mut got).is_none());
        assert!(same_spans(&got, &w10));
        got.clear();
        assert!(scan_fat3_merged_u32(&cold_first, &t10, data, &mut got).is_none());
        assert!(same_spans(&got, &w10));
        let w13 = ref_teddy_find_all(&t13, data, MatchKind::LeftmostLongest);
        got.clear();
        assert!(scan_fat2_u16(&inline_longest, &t13, data, &mut got).is_none());
        assert!(same_spans(&got, &w13));
        got.clear();
        assert!(scan_fat2_u32(&cold_longest, &t13, data, &mut got).is_none());
        assert!(same_spans(&got, &w13));
        let w24 = ref_teddy_find_all(&t24, data, MatchKind::LeftmostFirst);
        got.clear();
        assert!(scan_fat3_inline_u16(&inline_first, &t24, data, &mut got).is_none());
        assert!(same_spans(&got, &w24));
        got.clear();
        assert!(scan_fat3_inline_u32(&cold_first, &t24, data, &mut got).is_none());
        assert!(same_spans(&got, &w24));
    }
    // High-half-only hits: 16..32, 32..64, and 64..128.
    for offset in &TEDDY_HIGH_OFFSETS {
        let mut hay = filled_bytes(160, b'.');
        stamp_at(&mut hay, *offset, b"theta");
        let data = &hay[..];
        let w10 = ref_teddy_find_all(&t10, data, MatchKind::LeftmostFirst);
        assert_eq!(w10.len(), 1);
        got.clear();
        assert!(scan_fat3_merged_u16(&inline_first, &t10, data, &mut got).is_none());
        assert!(same_spans(&got, &w10));
        got.clear();
        assert!(scan_fat3_merged_u32(&cold_first, &t10, data, &mut got).is_none());
        assert!(same_spans(&got, &w10));
        let w13 = ref_teddy_find_all(&t13, data, MatchKind::LeftmostFirst);
        assert_eq!(w13.len(), 1);
        got.clear();
        assert!(scan_fat2_u16(&inline_first, &t13, data, &mut got).is_none());
        assert!(same_spans(&got, &w13));
        let w24 = ref_teddy_find_all(&t24, data, MatchKind::LeftmostFirst);
        assert_eq!(w24.len(), 1);
        got.clear();
        assert!(scan_fat3_inline_u16(&inline_first, &t24, data, &mut got).is_none());
        assert!(same_spans(&got, &w24));
    }
    // Long literal starting in 0..64 and spanning past 128, with an inner literal in 64..128.
    let mut long_lit = filled_bytes(140, b'q');
    stamp_at(&mut long_lit, 0, b"longp");
    stamp_at(&mut long_lit, 70, b"alpha");
    let mut long_words: Vec<Vec<u8>> = vec![long_lit.clone()];
    for i in 0..9 {
        let mut item = Vec::new();
        item.extend_from_slice((&TEDDY_WORDS_10[i]).as_bytes());
        long_words.push(item);
    }
    let t_long = must_teddy(Teddy::from_bytes(&long_words[..], false));
    assert!(t_long.fat && t_long.tbl.has_c2 && t_long.count == 10 && !t_long.fold);
    let mut long_hay = filled_bytes(220, b'.');
    stamp_at(&mut long_hay, 10, &long_lit[..]);
    stamp_at(&mut long_hay, 160, b"bravo");
    let long_data = &long_hay[..];
    let w_long = ref_teddy_find_all(&t_long, long_data, MatchKind::LeftmostFirst);
    assert!(w_long.len() == 2 && w_long[0].lo == 10 && w_long[0].hi == 150);
    got.clear();
    assert!(scan_fat3_merged_u16(&inline_first, &t_long, long_data, &mut got).is_none());
    assert!(same_spans(&got, &w_long));
    got.clear();
    assert!(scan_fat3_merged_u32(&cold_first, &t_long, long_data, &mut got).is_none());
    assert!(same_spans(&got, &w_long));
    assert_batch_plans_match(&t_long, long_data, MatchKind::LeftmostLongest);
    // ASCII case-folded literals across chunk boundaries.
    let mut fold_hay = filled_bytes(160, b'_');
    stamp_at(&mut fold_hay, 14, b"AlPhA");
    stamp_at(&mut fold_hay, 63, b"BrAvO");
    stamp_at(&mut fold_hay, 125, b"ZeBrA");
    assert_batch_plans_match(&t10_fold, &fold_hay[..], MatchKind::LeftmostFirst);
    assert_batch_plans_match(&t10_fold, &fold_hay[..], MatchKind::LeftmostLongest);
    // Overlapping literals: LeftmostFirst vs LeftmostLongest.
    let overlap_words: Vec<String> = vec![
        "cat".to_string(),
        "cater".to_string(),
        "caterpillar".to_string(),
        "dog".to_string(),
        "dogma".to_string(),
        "fox".to_string(),
        "owl".to_string(),
        "elk".to_string(),
        "ant".to_string(),
        "bat".to_string(),
    ];
    let t_ov = must_teddy(Teddy::from_strs(&overlap_words[..], false));
    assert!(t_ov.fat && t_ov.count == 10 && t_ov.min_len == 3);
    let mut ov_hay = filled_bytes(160, b'.');
    stamp_at(&mut ov_hay, 15, b"caterpillar");
    stamp_at(&mut ov_hay, 62, b"dogma");
    stamp_at(&mut ov_hay, 126, b"cater");
    assert_batch_plans_match(&t_ov, &ov_hay[..], MatchKind::LeftmostFirst);
    assert_batch_plans_match(&t_ov, &ov_hay[..], MatchKind::LeftmostLongest);
    // Slim2: 3-column (min_len == 3) and 4-column (min_len == 5) escalation vs non-escalating.
    let slim3_words: Vec<String> = vec![
        "ACG".to_string(),
        "ACT".to_string(),
        "AGT".to_string(),
        "CGT".to_string(),
    ];
    let t_slim3 = must_teddy(Teddy::from_strs(&slim3_words[..], false));
    assert!(!t_slim3.fat && !t_slim3.tbl.inline_c2 && t_slim3.min_len == 3 && t_slim3.count == 4);
    let dna3 = make_dna_haystack(1_024, b"ACG");
    let w_slim3 = ref_teddy_find_all(&t_slim3, &dna3[..], MatchKind::LeftmostFirst);
    got.clear();
    assert!(scan_slim2(&cold_first, &t_slim3, &dna3[..], &mut got).is_none());
    assert!(same_spans(&got, &w_slim3));
    got.clear();
    assert!(scan_slim2(&inline_first, &t_slim3, &dna3[..], &mut got).is_none());
    assert!(same_spans(&got, &w_slim3));
    got.clear();
    assert!(scan_slim_wide(&cold_first, &t_slim3, &dna3[..], 0, 0, &mut got).is_none());
    assert!(same_spans(&got, &w_slim3));
    let slim4_words: Vec<String> = vec![
        "ACGTA".to_string(),
        "ACGTC".to_string(),
        "ACGTG".to_string(),
        "ACGTT".to_string(),
    ];
    let t_slim4 = must_teddy(Teddy::from_strs(&slim4_words[..], false));
    assert!(!t_slim4.fat && !t_slim4.tbl.inline_c2 && t_slim4.min_len >= 4 && t_slim4.count == 4);
    let dna4 = make_dna_haystack(1_024, b"ACGTA");
    let w_slim4 = ref_teddy_find_all(&t_slim4, &dna4[..], MatchKind::LeftmostLongest);
    got.clear();
    assert!(scan_slim2(&cold_longest, &t_slim4, &dna4[..], &mut got).is_none());
    assert!(same_spans(&got, &w_slim4));
    got.clear();
    assert!(scan_slim2(&inline_longest, &t_slim4, &dna4[..], &mut got).is_none());
    assert!(same_spans(&got, &w_slim4));
    got.clear();
    assert!(scan_slim_wide(&cold_longest, &t_slim4, &dna4[..], 0, 0, &mut got).is_none());
    assert!(same_spans(&got, &w_slim4));
    assert!(cold_first.should_escalate(16, 16 * 2_048, 128));
    assert!(!cold_first.should_escalate(15, 15 * 2_048, 128));
    assert!(!cold_first.should_escalate(16, 16 * 2_048 + 1, 128));
    assert!(!cold_first.should_escalate(16, 16 * 2_048, 127));
    assert!(!inline_first.should_escalate(1_024, 64, 65_536));
    // Dense <= 12 exact literals hitting inline_c2 via best_score > 600_000.
    let dense_words: Vec<String> = vec![
        "   ".to_string(),
        "  e".to_string(),
        " e ".to_string(),
        "e  ".to_string(),
        " ee".to_string(),
        "e e".to_string(),
        "ee ".to_string(),
        "  t".to_string(),
        " t ".to_string(),
        "t  ".to_string(),
    ];
    let t_dense = must_teddy(Teddy::from_strs(&dense_words[..], false));
    assert!(t_dense.fat && t_dense.tbl.inline_c2 && t_dense.tbl.has_c2);
    assert!(t_dense.count == 10 && !t_dense.fold);
    assert!(matches!(
        select_scan_plan(&t_dense, 64, MergePolicy::AllowInlineMerge),
        ScanPlan::Fat3Merged
    ));
    assert!(matches!(
        select_scan_plan(&t_dense, 64, MergePolicy::KeepInlineDual),
        ScanPlan::Fat3Inline
    ));
    let mut dense_hay = filled_bytes(160, b'z');
    stamp_at(&mut dense_hay, 15, b" e ");
    stamp_at(&mut dense_hay, 70, b"  t");
    stamp_at(&mut dense_hay, 130, b"ee ");
    assert_batch_plans_match(&t_dense, &dense_hay[..], MatchKind::LeftmostFirst);
    assert_batch_plans_match(&t_dense, &dense_hay[..], MatchKind::LeftmostLongest);
}

#[test]
fn teddy_prefilter_scanners_match_scalar_reference() {
    let u = ascii();
    let p10 = format!("({})[0-9]+", join_alt(&TEDDY_WORDS_10.map(str::to_string)));
    let p13 = format!("({})[0-9]+", join_alt(&TEDDY_WORDS_13.map(str::to_string)));
    let p24 = format!("({})[0-9]+", join_alt(&TEDDY_WORDS_24.map(str::to_string)));
    let m10 = Matcher::compile_with_unicode(&p10, &u, CompileOptions::default()).unwrap();
    let m13 = Matcher::compile_with_unicode(&p13, &u, CompileOptions::default()).unwrap();
    let m24 = Matcher::compile_with_unicode(&p24, &u, CompileOptions::default()).unwrap();
    assert!(m10.has_teddy() && !m10.teddy_is_full());
    assert!(m13.has_teddy() && !m13.teddy_is_full());
    assert!(m24.has_teddy() && !m24.teddy_is_full());
    let t10 = must_teddy(m10.teddy.clone());
    let t13 = must_teddy(m13.teddy.clone());
    let t24 = must_teddy(m24.teddy.clone());
    assert!(t10.fat && !t10.tbl.inline_c2 && t10.tbl.has_c2 && t10.count == 10 && !t10.fold);
    assert!(t13.fat && !t13.tbl.inline_c2 && t13.tbl.has_c2 && t13.count == 13 && !t13.fold);
    assert!(t24.fat && t24.tbl.inline_c2 && t24.tbl.has_c2 && t24.tbl.has_c3 && t24.count == 24);
    // Short buffer below min_len returns data.len() + 1 immediately.
    let mut got = Vec::new();
    let mut want = Vec::new();
    let short_data = b"alp";
    assert!(short_data.len() < t10.min_len);
    assert_eq!(
        teddy_find_all_pf_into(&m10, &t10, short_data, &mut got),
        short_data.len() + 1
    );
    assert_eq!(got.len(), 0);
    for starts in &TEDDY_BOUNDARIES {
        let len = *starts + t10.min_len - 1;
        let mut hay = filled_bytes(len, b'.');
        stamp_at(&mut hay, 14, b"alpha7");
        stamp_at(&mut hay, 30, b"bravo!");
        stamp_at(&mut hay, 62, b"delta42");
        stamp_at(&mut hay, 90, b"gamma9");
        stamp_at(&mut hay, 126, b"omega3");
        stamp_at(&mut hay, 188, b"quark8");
        if len >= 6 {
            stamp_at(&mut hay, len - 6, b"zebra1");
        }
        let data = &hay[..];
        assert_pf_plans_match(&m10, &t10, data);
        assert_pf_plans_match(&m13, &t13, data);
        assert_pf_plans_match(&m24, &t24, data);
        want.clear();
        assert!(ref_teddy_prefilter_find_all(&m10, &t10, data, &mut want).is_none());
        got.clear();
        assert!(scan_fat3_merged_u16(&m10, &t10, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
        got.clear();
        assert!(scan_fat3_merged_u32(&m10, &t10, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
        want.clear();
        assert!(ref_teddy_prefilter_find_all(&m13, &t13, data, &mut want).is_none());
        got.clear();
        assert!(scan_fat2_u16(&m13, &t13, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
        got.clear();
        assert!(scan_fat2_u32(&m13, &t13, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
        want.clear();
        assert!(ref_teddy_prefilter_find_all(&m24, &t24, data, &mut want).is_none());
        got.clear();
        assert!(scan_fat3_inline_u16(&m24, &t24, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
        got.clear();
        assert!(scan_fat3_inline_u32(&m24, &t24, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
    }
    // High-half-only hits (16..32, 32..64, 64..128).
    for offset in &TEDDY_HIGH_OFFSETS {
        let mut hay = filled_bytes(160, b'.');
        stamp_at(&mut hay, *offset, b"theta5");
        let data = &hay[..];
        want.clear();
        assert!(ref_teddy_prefilter_find_all(&m10, &t10, data, &mut want).is_none());
        assert_eq!(want.len(), 1);
        got.clear();
        assert!(scan_fat3_merged_u16(&m10, &t10, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
        want.clear();
        assert!(ref_teddy_prefilter_find_all(&m13, &t13, data, &mut want).is_none());
        assert_eq!(want.len(), 1);
        got.clear();
        assert!(scan_fat2_u16(&m13, &t13, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
        want.clear();
        assert!(ref_teddy_prefilter_find_all(&m24, &t24, data, &mut want).is_none());
        assert_eq!(want.len(), 1);
        got.clear();
        assert!(scan_fat3_inline_u16(&m24, &t24, data, &mut got).is_none());
        assert!(same_spans(&got, &want));
    }
    // Match starting in 0..64 and ending past 128, covering an inner candidate in 64..128.
    let p_span = format!("({})[a-z]+!", join_alt(&TEDDY_WORDS_10.map(str::to_string)));
    let m_span = Matcher::compile_with_unicode(&p_span, &u, CompileOptions::default()).unwrap();
    let t_span = must_teddy(m_span.teddy.clone());
    let mut span_hay = filled_bytes(220, b'.');
    stamp_at(&mut span_hay, 10, b"alpha");
    for k in 15..150 {
        span_hay[k] = b'q';
    }
    stamp_at(&mut span_hay, 80, b"bravo");
    span_hay[150] = b'!';
    stamp_at(&mut span_hay, 165, b"deltaq!");
    let span_data = &span_hay[..];
    assert_pf_plans_match(&m_span, &t_span, span_data);
    want.clear();
    assert!(ref_teddy_prefilter_find_all(&m_span, &t_span, span_data, &mut want).is_none());
    assert!(want.len() == 2 && want[0].lo == 10 && want[0].hi == 151);
    got.clear();
    assert!(scan_fat3_merged_u16(&m_span, &t_span, span_data, &mut got).is_none());
    assert!(same_spans(&got, &want));
    // Folded (case-insensitive) prefilter literals.
    let p_fold = format!(
        "(?i)({})[0-9]",
        join_alt(&TEDDY_WORDS_10.map(str::to_string))
    );
    let m_fold = Matcher::compile_with_unicode(&p_fold, &u, CompileOptions::default()).unwrap();
    let t_fold = must_teddy(m_fold.teddy.clone());
    assert!(t_fold.fold && t_fold.fat);
    let mut fold_hay = filled_bytes(160, b'.');
    stamp_at(&mut fold_hay, 15, b"AlPhA1");
    stamp_at(&mut fold_hay, 63, b"OmEgA2");
    stamp_at(&mut fold_hay, 126, b"QuArK9");
    assert_pf_plans_match(&m_fold, &t_fold, &fold_hay[..]);
    // Slim2 prefilter with 3-col and 4-col adaptive escalation on high-FP DNA-like input.
    let m_slim3 =
        Matcher::compile_with_unicode("(ACG|ACT|AGT|CGT)[0-9]", &u, CompileOptions::default())
            .unwrap();
    let t_slim3 = must_teddy(m_slim3.teddy.clone());
    assert!(!t_slim3.fat && t_slim3.min_len == 3);
    let dna3 = make_dna_haystack(1_024, b"ACG7");
    want.clear();
    assert!(ref_teddy_prefilter_find_all(&m_slim3, &t_slim3, &dna3[..], &mut want).is_none());
    got.clear();
    assert!(scan_slim2(&m_slim3, &t_slim3, &dna3[..], &mut got).is_none());
    assert!(same_spans(&got, &want));
    got.clear();
    assert!(scan_slim_wide(&m_slim3, &t_slim3, &dna3[..], 0, 0, &mut got).is_none());
    assert!(same_spans(&got, &want));
    assert_pf_plans_match(&m_slim3, &t_slim3, &dna3[..]);
    let m_slim4 = Matcher::compile_with_unicode(
        "(ACGTA|ACGTC|ACGTG|ACGTT)[0-9]",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let t_slim4 = must_teddy(m_slim4.teddy.clone());
    assert!(!t_slim4.fat && t_slim4.min_len >= 4);
    let dna4 = make_dna_haystack(1_024, b"ACGTA5");
    want.clear();
    assert!(ref_teddy_prefilter_find_all(&m_slim4, &t_slim4, &dna4[..], &mut want).is_none());
    got.clear();
    assert!(scan_slim2(&m_slim4, &t_slim4, &dna4[..], &mut got).is_none());
    assert!(same_spans(&got, &want));
    got.clear();
    assert!(scan_slim_wide(&m_slim4, &t_slim4, &dna4[..], 0, 0, &mut got).is_none());
    assert!(same_spans(&got, &want));
    assert_pf_plans_match(&m_slim4, &t_slim4, &dna4[..]);
    assert!(m_slim3.should_escalate(16, 16 * 1_024, 64));
    assert!(!m_slim3.should_escalate(15, 15 * 1_024, 64));
    assert!(!m_slim3.should_escalate(16, 16 * 1_024 + 1, 64));
    assert!(!m_slim3.should_escalate(16, 16 * 1_024, 63));
}

#[test]
fn teddy_prefilter_handles_word_start_rejection_lazy_refinement_and_utf_8_tail() {
    let u = ascii();
    let mut got = Vec::new();
    let mut want = Vec::new();
    // Dead word-start rejection: offset 0, ASCII word/non-word prefix, and non-ASCII UTF-8 prefix.
    let m_word = Matcher::compile_with_unicode(
        "\\b(alpha|bravo|delta|gamma)\\b",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    assert!(m_word.word_start == 2 && m_word.has_teddy() && !m_word.teddy_is_full());
    let t_word = must_teddy(m_word.teddy.clone());
    let mut wh = filled_bytes(160, b' ');
    stamp_at(&mut wh, 0, b"alpha");
    stamp_at(&mut wh, 10, b"xbravo");
    stamp_at(&mut wh, 20, b"!delta!");
    stamp_at(&mut wh, 30, b"_gamma");
    stamp_at(&mut wh, 40, b"\xc3\xa9alpha");
    stamp_at(&mut wh, 52, b"\xe2\x80\x94bravo");
    stamp_at(&mut wh, 80, b"9delta");
    stamp_at(&mut wh, 90, b" gamma ");
    assert_pf_plans_match(&m_word, &t_word, &wh[..]);
    // Lazy c2 (fat2_u32) and c3 (fat3_inline_u32) refinement with decoys matching earlier columns.
    let m13 = Matcher::compile_with_unicode(
        &format!("({})[0-9]", join_alt(&TEDDY_WORDS_13.map(str::to_string))),
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let t13 = must_teddy(m13.teddy.clone());
    assert!(t13.fat && !t13.tbl.inline_c2 && t13.tbl.has_c2);
    let mut decoy13 = Vec::new();
    decoy13.extend_from_slice("alpha".as_bytes());
    decoy13[t13.tbl.c2] = b'Z';
    let mut h13 = filled_bytes(128, b'.');
    stamp_at(&mut h13, 4, &decoy13[..]);
    stamp_at(&mut h13, 18, b"alpha3");
    stamp_at(&mut h13, 40, &decoy13[..]);
    stamp_at(&mut h13, 72, b"FJORD7");
    want.clear();
    assert!(ref_teddy_prefilter_find_all(&m13, &t13, &h13[..], &mut want).is_none());
    assert_eq!(want.len(), 2);
    got.clear();
    assert!(scan_fat2_u32(&m13, &t13, &h13[..], &mut got).is_none());
    assert!(same_spans(&got, &want));
    let m24 = Matcher::compile_with_unicode(
        &format!("({})[0-9]", join_alt(&TEDDY_WORDS_24.map(str::to_string))),
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let t24 = must_teddy(m24.teddy.clone());
    assert!(t24.fat && t24.tbl.inline_c2 && t24.tbl.has_c3);
    let mut decoy24 = Vec::new();
    decoy24.extend_from_slice("alpha".as_bytes());
    decoy24[t24.tbl.c3] = b'Z';
    let mut h24 = filled_bytes(128, b'.');
    stamp_at(&mut h24, 4, &decoy24[..]);
    stamp_at(&mut h24, 18, b"alpha4");
    stamp_at(&mut h24, 40, &decoy24[..]);
    stamp_at(&mut h24, 72, b"hazel8");
    want.clear();
    assert!(ref_teddy_prefilter_find_all(&m24, &t24, &h24[..], &mut want).is_none());
    assert_eq!(want.len(), 2);
    got.clear();
    assert!(scan_fat3_inline_u32(&m24, &t24, &h24[..], &mut got).is_none());
    assert!(same_spans(&got, &want));
    // Multi-byte UTF-8 advance on .NoMatch in scan_prefilter_tail.
    let m_utf8 = Matcher::compile("(élan|über|naïf)[0-9]", CompileOptions::default()).unwrap();
    assert!(m_utf8.has_teddy() && !m_utf8.teddy_is_full());
    let t_utf8 = must_teddy(m_utf8.teddy.clone());
    let utf8_tail = b"\xc3\xa9lan! \xc3\xbcber7 \xe2\x82\xac \xc3\xa9lan9";
    want.clear();
    assert!(ref_teddy_prefilter_find_all(&m_utf8, &t_utf8, utf8_tail, &mut want).is_none());
    assert_eq!(want.len(), 2);
    got.clear();
    assert!(scan_prefilter_tail(&m_utf8, &t_utf8, utf8_tail, 0, &mut got).is_none());
    assert!(same_spans(&got, &want));
    assert_pf_plans_match(&m_utf8, &t_utf8, utf8_tail);
}

#[test]
fn teddy_prefilter_scanners_report_exact_overflow_offsets_and_preserve_prior_spans() {
    let u = ascii();
    let m10 = Matcher::compile_with_unicode(
        &format!("({})x+y", join_alt(&TEDDY_WORDS_10.map(str::to_string))),
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let m13 = Matcher::compile_with_unicode(
        &format!("({})x+y", join_alt(&TEDDY_WORDS_13.map(str::to_string))),
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let m24 = Matcher::compile_with_unicode(
        &format!("({})x+y", join_alt(&TEDDY_WORDS_24.map(str::to_string))),
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let t10 = must_teddy(m10.teddy.clone());
    let t13 = must_teddy(m13.teddy.clone());
    let t24 = must_teddy(m24.teddy.clone());
    let mut got = Vec::new();
    let mut want = Vec::new();
    // First-half overflow (offset 10) with prior match at offset 0.
    let h_first = make_overflow_haystack(320, Some(0), b"alphaxy", 10, b"bravo");
    let d_first = &h_first[..];
    assert_eq!(
        ref_teddy_prefilter_find_all(&m10, &t10, d_first, &mut want),
        Some(10)
    );
    assert!(want.len() == 1 && want[0].lo == 0 && want[0].hi == 7);
    assert_eq!(
        scan_fat3_merged_u16(&m10, &t10, d_first, &mut got),
        Some(10)
    );
    assert!(same_spans(&got, &want));
    got.clear();
    assert_eq!(
        scan_fat3_merged_u32(&m10, &t10, d_first, &mut got),
        Some(10)
    );
    assert!(same_spans(&got, &want));
    got.clear();
    assert_eq!(teddy_find_all_pf_into(&m10, &t10, d_first, &mut got), 10);
    assert!(same_spans(&got, &want));
    // Second-half overflow in 64..128 of scan_fat3_merged_u16 (offset 80), prior match at 4.
    let h_second = make_overflow_haystack(380, Some(4), b"alphaxy", 80, b"delta");
    let d_second = &h_second[..];
    want.clear();
    assert_eq!(
        ref_teddy_prefilter_find_all(&m10, &t10, d_second, &mut want),
        Some(80)
    );
    assert!(want.len() == 1 && want[0].lo == 4 && want[0].hi == 11);
    got.clear();
    assert_eq!(
        scan_fat3_merged_u16(&m10, &t10, d_second, &mut got),
        Some(80)
    );
    assert!(same_spans(&got, &want));
    got.clear();
    assert_eq!(teddy_find_all_pf_into(&m10, &t10, d_second, &mut got), 80);
    assert!(same_spans(&got, &want));
    // Overflow in 16..32 (offset 20) for scan_fat2 and scan_fat3_inline (u16 and u32).
    let h_hi16 = make_overflow_haystack(320, Some(2), b"alphaxy", 20, b"gamma");
    let d_hi16 = &h_hi16[..];
    want.clear();
    assert_eq!(
        ref_teddy_prefilter_find_all(&m13, &t13, d_hi16, &mut want),
        Some(20)
    );
    assert!(want.len() == 1 && want[0].lo == 2 && want[0].hi == 9);
    got.clear();
    assert_eq!(scan_fat2_u16(&m13, &t13, d_hi16, &mut got), Some(20));
    assert!(same_spans(&got, &want));
    got.clear();
    assert_eq!(scan_fat2_u32(&m13, &t13, d_hi16, &mut got), Some(20));
    assert!(same_spans(&got, &want));
    want.clear();
    assert_eq!(
        ref_teddy_prefilter_find_all(&m24, &t24, d_hi16, &mut want),
        Some(20)
    );
    assert!(want.len() == 1 && want[0].lo == 2 && want[0].hi == 9);
    got.clear();
    assert_eq!(scan_fat3_inline_u16(&m24, &t24, d_hi16, &mut got), Some(20));
    assert!(same_spans(&got, &want));
    got.clear();
    assert_eq!(scan_fat3_inline_u32(&m24, &t24, d_hi16, &mut got), Some(20));
    assert!(same_spans(&got, &want));
    // Slim2 (64 B SIMD chunk) and 3-column / 4-column scan_slim_wide overflow after prior match.
    let m_slim3 =
        Matcher::compile_with_unicode("(ACG|ACT|AGT|CGT)[a-z]+y", &u, CompileOptions::default())
            .unwrap();
    let t_slim3 = must_teddy(m_slim3.teddy.clone());
    assert!(!t_slim3.fat && !t_slim3.tbl.inline_c2 && t_slim3.tbl.two_byte && t_slim3.min_len == 3);
    let h_slim3 = make_overflow_haystack(320, Some(2), b"ACGxy", 20, b"ACT");
    let d_slim3 = &h_slim3[..];
    assert!(d_slim3.len() - t_slim3.min_len + 1 >= 64);
    want.clear();
    assert_eq!(
        ref_teddy_prefilter_find_all(&m_slim3, &t_slim3, d_slim3, &mut want),
        Some(20)
    );
    assert!(want.len() == 1 && want[0].lo == 2 && want[0].hi == 7);
    got.clear();
    assert_eq!(scan_slim2(&m_slim3, &t_slim3, d_slim3, &mut got), Some(20));
    assert!(same_spans(&got, &want));
    got.clear();
    assert_eq!(
        scan_slim_wide(&m_slim3, &t_slim3, d_slim3, 0, 0, &mut got),
        Some(20)
    );
    assert!(same_spans(&got, &want));
    let m_slim4 = Matcher::compile_with_unicode(
        "(ACGTA|ACGTC|ACGTG|ACGTT)x+y",
        &u,
        CompileOptions::default(),
    )
    .unwrap();
    let t_slim4 = must_teddy(m_slim4.teddy.clone());
    assert!(!t_slim4.fat && !t_slim4.tbl.inline_c2 && t_slim4.tbl.two_byte && t_slim4.min_len >= 4);
    let h_slim4 = make_overflow_haystack(320, Some(2), b"ACGTAxy", 20, b"ACGTC");
    let d_slim4 = &h_slim4[..];
    assert!(d_slim4.len() - t_slim4.min_len + 1 >= 64);
    want.clear();
    assert_eq!(
        ref_teddy_prefilter_find_all(&m_slim4, &t_slim4, d_slim4, &mut want),
        Some(20)
    );
    assert!(want.len() == 1 && want[0].lo == 2 && want[0].hi == 9);
    got.clear();
    assert_eq!(
        scan_slim_wide(&m_slim4, &t_slim4, d_slim4, 0, 0, &mut got),
        Some(20)
    );
    assert!(same_spans(&got, &want));
    // Direct tail overflow preserving a real prior match.
    got.clear();
    assert_eq!(
        scan_prefilter_tail(&m10, &t10, d_first, 0, &mut got),
        Some(10)
    );
    assert!(got.len() == 1 && got[0].lo == 0 && got[0].hi == 7);
    // 260-byte literal Teddy keeps `starts` small enough to trigger real >= 256-byte DFA
    // overflow inside the 64 B remainder, 32 B remainder, and tail of the SIMD scanners.
    let mut long_needles: Vec<Vec<u8>> = Vec::new();
    for i in 0..10 {
        let mut item = Vec::with_capacity(260);
        item.extend_from_slice((&TEDDY_WORDS_10[i]).as_bytes());
        for _ in 0..255 {
            item.push(b'x');
        }
        long_needles.push(item);
    }
    let t_long = must_teddy(Teddy::from_bytes(&long_needles[..], false));
    assert!(t_long.fat && !t_long.tbl.inline_c2 && t_long.tbl.has_c2 && t_long.min_len == 260);
    // 64 B remainder of scan_fat3_merged_u16: starts = 200 (128 + 64 + 8), hit at 140.
    let h_rem64 = make_overflow_haystack(200 + 259, None, b"", 140, b"alpha");
    got.clear();
    got.push(Span { lo: 0, hi: 3 });
    assert_eq!(
        scan_fat3_merged_u16(&m10, &t_long, &h_rem64[..], &mut got),
        Some(140)
    );
    assert!(got.len() == 1 && got[0].lo == 0 && got[0].hi == 3);
    // 32 B remainder of scan_fat3_merged_u16 (starts = 232, hit at 200) and u32 (starts = 100, 70).
    let h_rem32_16 = make_overflow_haystack(232 + 259, None, b"", 200, b"bravo");
    got.clear();
    got.push(Span { lo: 1, hi: 4 });
    assert_eq!(
        scan_fat3_merged_u16(&m10, &t_long, &h_rem32_16[..], &mut got),
        Some(200)
    );
    assert!(got.len() == 1 && got[0].lo == 1 && got[0].hi == 4);
    let h_rem32_32 = make_overflow_haystack(100 + 259, None, b"", 70, b"delta");
    got.clear();
    got.push(Span { lo: 2, hi: 5 });
    assert_eq!(
        scan_fat3_merged_u32(&m10, &t_long, &h_rem32_32[..], &mut got),
        Some(70)
    );
    assert!(got.len() == 1 && got[0].lo == 2 && got[0].hi == 5);
    // Tail after 32 B remainder: starts = 40, hit at 35 (35 + 260 = 295 <= 299).
    let h_tail = make_overflow_haystack(40 + 259, None, b"", 35, b"omega");
    got.clear();
    got.push(Span { lo: 3, hi: 6 });
    assert_eq!(
        scan_fat3_merged_u32(&m10, &t_long, &h_tail[..], &mut got),
        Some(35)
    );
    assert!(got.len() == 1 && got[0].lo == 3 && got[0].hi == 6);
    got.clear();
    assert_eq!(
        teddy_find_all_pf_into(&m10, &t_long, &h_tail[..], &mut got),
        35
    );
    assert_eq!(got.len(), 0);
    // Completion returns data.len() + 1.
    let mut h_ok = filled_bytes(160, b'.');
    stamp_at(&mut h_ok, 12, b"alphaxy");
    got.clear();
    assert_eq!(
        teddy_find_all_pf_into(&m10, &t10, &h_ok[..], &mut got),
        h_ok.len() + 1
    );
    assert!(got.len() == 1 && got[0].lo == 12 && got[0].hi == 19);
}

#[test]
fn slim_scan2_overlapping_32_byte_tail_matches_scalar_reference() {
    let t_no_c2 = must_teddy(Teddy::from_strs(
        &[
            "status\"".to_string(),
            "status=".to_string(),
            "status:".to_string(),
        ],
        false,
    ));
    assert!(!t_no_c2.fat && t_no_c2.tbl.two_byte && !t_no_c2.tbl.has_c2);
    // High-frequency ASCII letters push 8-bucket SlimTeddy past the `has_c2` score threshold.
    let t_c2 = must_teddy(Teddy::from_strs(
        &[
            "eee".to_string(),
            "eet".to_string(),
            "ete".to_string(),
            "tee".to_string(),
            "eea".to_string(),
            "eae".to_string(),
            "aee".to_string(),
            "tte".to_string(),
        ],
        true,
    ));
    assert!(!t_c2.fat && t_c2.tbl.two_byte && t_c2.tbl.has_c2);
    assert!(t_c2.tbl.c0 == 0 && t_c2.tbl.c1 == 1 && t_c2.tbl.c2 == 2);
    let t_long = must_teddy(Teddy::from_strs(
        &[
            "alpha".to_string(),
            "alphabet".to_string(),
            "bravo".to_string(),
        ],
        false,
    ));
    assert!(!t_long.fat && t_long.tbl.two_byte);
    let sizes: &[usize] = &[32, 33, 34, 47, 48, 49, 63, 64, 65, 95, 96, 97, 127];
    let froms: &[usize] = &[0, 5];
    for from in froms {
        for starts in sizes {
            // 1. No-c2 exact: miss with dense first-byte 's' noise, plus hits at every tail seam.
            let total1 = *from + *starts + t_no_c2.min_len - 1;
            let h_miss = filled_bytes(total1, b's');
            assert!(same_mm(
                slim_scan2(&t_no_c2, &h_miss[..], *from, false),
                teddy_scan_scalar(&t_no_c2, &h_miss[..], *from, *from + *starts, false)
            ));
            let aligned = (*starts / 32) * 32;
            let probes: &[usize] = &[
                aligned - 1,
                if aligned < *starts {
                    aligned
                } else {
                    *starts - 1
                },
                *starts - 1,
            ];
            for rel in probes {
                let mut h = filled_bytes(total1, b's');
                // Stamp a non-matching pair-collision decoy inside the overlap [starts - 32, aligned).
                if aligned < *starts {
                    let decoy = *from + (*starts - 32);
                    if decoy + 7 <= *from + *rel {
                        stamp_at(&mut h, decoy, b"sxatux:");
                    }
                }
                stamp_at(&mut h, *from + *rel, b"status:");
                assert!(same_mm(
                    slim_scan2(&t_no_c2, &h[..], *from, false),
                    teddy_scan_scalar(&t_no_c2, &h[..], *from, *from + *starts, false)
                ));
            }
            // 2. has_c2 + case-folded: decoys matching c0/c1 (0, 1) and failing c2 (2), plus true hit at last start.
            let total2 = *from + *starts + t_c2.min_len - 1;
            let mut h2_miss = filled_bytes(total2, b'.');
            if aligned < *starts {
                stamp_at(&mut h2_miss, *from + *starts - 1, b"ETZ");
                assert!(same_mm(
                    slim_scan2(&t_c2, &h2_miss[..], *from, false),
                    teddy_scan_scalar(&t_c2, &h2_miss[..], *from, *from + *starts, false)
                ));
            }
            let mut h2_hit = filled_bytes(total2, b'.');
            if aligned < *starts {
                stamp_at(&mut h2_hit, *from + (*starts - 32), b"EEZ");
            }
            stamp_at(&mut h2_hit, *from + *starts - 1, b"TeE");
            assert!(same_mm(
                slim_scan2(&t_c2, &h2_hit[..], *from, false),
                teddy_scan_scalar(&t_c2, &h2_hit[..], *from, *from + *starts, false)
            ));
            // 3. Leftmost-first vs leftmost-longest near the end (inside the overlapping tail when starts - aligned >= 4).
            let total3 = *from + *starts + t_long.min_len - 1;
            let mut h3 = filled_bytes(total3, b'.');
            stamp_at(&mut h3, *from + *starts - 4, b"alphabet");
            assert!(same_mm(
                slim_scan2(&t_long, &h3[..], *from, false),
                teddy_scan_scalar(&t_long, &h3[..], *from, *from + *starts, false)
            ));
            assert!(same_mm(
                slim_scan2(&t_long, &h3[..], *from, true),
                teddy_scan_scalar(&t_long, &h3[..], *from, *from + *starts, true)
            ));
        }
    }
}
