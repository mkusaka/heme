use super::*;
use crate::fuzzy::{MAX_NEEDLE, MAX_WINDOW};

#[test]
fn ascii_scoring_matches_exhaustive_and_dp_oracles_across_modes_and_simd_widths() {
    seeded(|mut t| {
        let mut all = MODES.map(M::new);
        for _ in 0..80 {
            let (h, n) = (t.pick(16), t.pick(6));
            let mut bytes = |n: usize| (0..n).map(|_| t.of(b"abAB/_-.: \t01")).collect::<Vec<u8>>();
            let (line, needle) = (bytes(h), bytes(n));
            if h <= 10 && n <= 4 {
                for folded in FOLDS {
                    let brute = brute_ascii(&needle, &line, folded, None);
                    assert_eq!(ref_dp_ascii(&needle, &line, folded), brute);
                }
            }
            for m in &mut all {
                assert_ascii_parity(m, &needle, &line, true);
            }
        }

        // Lines around the sizes that are matched in different ways.
        let widths = [
            1, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 66, 80, 96, 127, 128, 129, 200,
        ];
        for trial in 0..120 {
            let w = widths[trial % widths.len()];
            let alphabet: &[u8] = t.of(&[&b"abcdefABCDEF01/_-. "[..], b"abAB/", b"01234567/."]);
            let line: Vec<u8> = (0..w).map(|_| t.of(alphabet)).collect();
            let n = 1 + t.pick(w.min(8));
            let mut needle = Vec::new();
            if t.pick(5) != 0 {
                let (mut at, tail, flip) = (0, t.bool(), t.bool());
                for k in 0..n {
                    let left = n - k;
                    let step = t.pick((w - at - left) / left + 1);
                    let p = if k == n - 1 && tail { w - 1 } else { at + step };
                    let b = line[p];
                    needle.push(if flip && b.is_ascii_alphabetic() {
                        b ^ 32
                    } else {
                        b
                    });
                    at = p + 1;
                }
            } else {
                needle.extend((0..n).map(|_| t.of(b"abcdABCD01/_-.")));
            }
            for m in &mut all {
                assert_ascii_parity(m, &needle, &line, true);
            }
            // The first match can be known already.
            for folded in FOLDS {
                let first = line.iter().position(|b| same(needle[0], *b, folded));
                let first = first.unwrap_or(0);
                let score = all[0].score_from(&needle, &line, folded, first);
                assert_eq!(score, ref_dp_ascii(&needle, &line, folded));
            }
            // A query of this one term, unless a byte means something else there.
            let special = |b: &u8| b" $|\\'".contains(b);
            if !b"!^".contains(&needle[0]) && !needle.iter().any(special) {
                let query = std::str::from_utf8(&needle).unwrap();
                let line = [std::str::from_utf8(&line).unwrap()];
                for m in &mut all {
                    let want = m.score_only(&needle, line[0]);
                    let got = rank_lines(m.mode, query, &line, 0, false);
                    assert_eq!(got, want.map(|s| (0, s)).into_iter().collect::<Vec<_>>());
                }
            }
        }
    });
}

fn match_of(needle: &str, line: &str) -> Option<Match> {
    M::new(Case::Smart).match_indices(needle, line)
}

#[test]
fn scoring_order_exact_baselines_negative_scores_and_into_from_entry_points_hold() {
    // The scores of the largest input that is aligned fit into 16 bits.
    let (n, w) = (MAX_NEEDLE as i64, MAX_WINDOW as i64);
    assert!(MATCH + 16 + (n - 1) * (MATCH + ADJACENT) <= i64::from(i16::MAX));
    assert!(-(GAP + w) - n >= -20_000);

    for (needle, better, worse, mode) in [
        ("abc", "abc", "/abc", Case::Smart),
        ("abc", "/abc", "xabc", Case::Smart),
        ("abc", "xabc", "aXXXXXXXXbXXXXXXXXc", Case::Smart),
        ("fb", "fooBar", "foobar", Case::Smart),
        ("vd", "cli_verdict", "clivordict", Case::Smart),
        ("abc", "abc", "aBc", Case::Smart),
        ("abc", "abc", "ABC", Case::Smart),
        ("abc", "abc", "a/b/c", Case::Smart),
        ("abc", "abc", "a-b-c", Case::Smart),
        ("abc", "src/abc", "a/b/c", Case::Smart),
        ("abc", "src/abc", "src/aBc", Case::Smart),
        ("foobar", "foobar", "fooBar", Case::Smart),
        ("foobar", "foobar", "foo_bar_baz", Case::Smart),
        ("foobar", "foobar", "f_o_o_b_a_r", Case::Smart),
        ("cd", "abCd", "abcd", Case::Smart),
        ("ABC", "ABC", "abc", Case::Insensitive),
        ("a", "a", "A", Case::Insensitive),
    ] {
        let mut m = M::new(mode);
        let (a, b) = (m.score_only(needle, better), m.score_only(needle, worse));
        assert!(b.is_some() && a > b, "{needle}: {better} > {worse}");
    }
    assert!(order("abc", &["aBc", "a/b/c", "a-b-c", "abc"])[0] == 3);
    assert!(
        order(
            "foobar",
            &["f_o_o_b_a_r", "foo_bar_baz", "fooBar", "foobar"]
        )[0] == 3
    );
    assert!(order("abc", &["aXXXXXXXXbXXXXXXXXc", "xabc", "/abc", "abc"]) == [3, 2, 1, 0]);
    assert!(score_of("foo", "FOO").is_some());
    let mut m_ci = M::new(Case::Insensitive);
    assert!(m_ci.score_only("Foo", "foo").is_some());
    let mut ms = M::new(Case::Smart);
    assert!(
        ms.score_only("a", "xxxxxxxxxxxxxxxxA")
            == ms.score_only_folded("a", "xxxxxxxxxxxxxxxxA", true)
    );
    for (needle, line, mode, score) in [
        ("", "anything", Case::Smart, Some(0)),
        ("abc", "cba", Case::Smart, None),
        ("abc", "ab", Case::Smart, None),
        ("abcdef", "abc", Case::Smart, None),
        ("Foo", "foo", Case::Smart, None),
        ("foo", "FOO", Case::Sensitive, None),
        ("abc", "a_b_c", Case::Smart, Some(74)),
        ("abc", "xabc", Case::Smart, Some(72)),
        ("/a", "//a", Case::Smart, Some(55)),
        ("/a", "///a", Case::Smart, Some(54)),
        ("ab", "axxb", Case::Sensitive, Some(44)),
        ("ab", "axxbxxxxxxxxxxxx", Case::Sensitive, Some(44)),
        ("A", "xxxxxxxxxxxxxxxxa", Case::Smart, None),
        ("00", "01234567", Case::Smart, None),
        ("000", "01123456", Case::Smart, None),
        ("dd", "index.ts", Case::Smart, None),
        ("dd", "code.txt", Case::Smart, None),
        ("idd", "index.ts", Case::Smart, None),
        ("abb", "xxxxxxabc", Case::Smart, None),
        ("/", "x/.01234", Case::Smart, Some(16)),
        ("/", "abcdefg/.", Case::Smart, Some(16)),
        ("b", "xbC01234", Case::Smart, Some(16)),
        ("ss", "src/lib.rs", Case::Smart, Some(38)),
    ] {
        assert_eq!(
            M::new(mode).score_only(needle, line),
            score,
            "{needle} in {line}"
        );
    }
    assert!(order("dd", &["index.ts", "code.txt"]).is_empty());
    // Optimal embeddings (not leftmost) and multi-byte UTF-8 positions.
    assert_eq!(match_of("ab", "aXbXY/ab").unwrap().1, [6, 7]);
    assert_eq!(match_of("abc", "a_b_c xabc"), Some((74, vec![0, 2, 4])));
    assert_eq!(match_of("fzy", "src/fuzzy/fuzzy.blood").unwrap().1.len(), 3);
    let cafe = "café";
    assert!(cafe.len() == 5);
    assert_eq!(match_of("é", cafe).unwrap().1, [3, 4]);
    // Smart case on 16..64-byte SIMD haystacks plus Unicode smart case.
    let mixed = [
        "01234_AbCd_01234",
        "01234_AbCd_012345678901234567890",
        "01234_AbCd_01234567890123456789012345678901234567890123456789012",
    ];
    for hay in mixed {
        let ex = ms.score_only("AbCd", hay);
        let fo = ms.score_only("abcd", hay);
        assert!(fo.is_some() && ex > fo, "{hay}");
        assert!(ms.score_only("ABCD", hay).is_none());
    }
    let upper = [
        "01234_ABCD_01234",
        "01234_ABCD_012345678901234567890",
        "01234_ABCD_01234567890123456789012345678901234567890123456789012",
    ];
    for hay in upper {
        let ex = ms.score_only("ABCD", hay);
        let fo = ms.score_only("abcd", hay);
        assert!(fo.is_some() && ex > fo, "{hay}");
    }
    assert!(ms.score_only("ÉAbc", "0123_ÉAbc_01234").is_some());
    assert!(ms.score_only("ÉAbc", "0123_éAbc_01234").is_none());
    assert!(ms.score_only("éabc", "0123_ÉAbc_01234").is_some());
    // Negative scores (including -1) remain distinct from None and rank above deeper negatives.
    let h47 = String::from("a") + &repeat_str(47, "x", "b");
    let h100 = String::from("a") + &repeat_str(100, "x", "b");
    assert!(ms.score_only("ab", &h47) == Some(-1));
    assert!(ms.score_only("ab", &h100) == Some(-54));
    assert_ascii_parity(&mut ms, "ab", &h47, true);
    assert_ascii_parity(&mut ms, "ab", &h100, true);
    let ranked = rank_lines(Case::Smart, "ab", &[&h100[..], &h47, "nope"], 0, false);
    assert_eq!(ranked, [(1, -1), (0, -54)]);
    // Ordered SIMD windows agree with full scoring across gaps, case, and exact path tails.
    let win_lines = [
        "x/src/controller",
        "c/controller",
        "co/controller",
        "controller",
        "a/Controller",
        "CCCONtroLler",
        "c-o-n-T-r-o-l-l-e-r",
        "ab/ab",
        "ab/aab",
        "cxxc",
        "a_b",
        "c/cc",
        "src/main",
        "a[Z]",
    ];
    for line in win_lines {
        let text = pad_window("xx", line, "c".repeat(64));
        let at = (2, 2 + line.len());
        for q in ["controller", "cc", "ab", "aab", "srcmain", "[z]", "c", "C"] {
            for fold in FOLDS {
                assert_eq!(
                    ms.score_window(q, &text, at, fold),
                    ms.score_only_folded(q, line, fold)
                );
            }
        }
    }
    // The first match can be known already.
    let mut mc = M::new(Case::Sensitive);
    let mut mi = M::new(Case::Insensitive);
    assert_eq!(
        ms.score_from("a", "Abc", true, 0),
        ms.score_only("a", "Abc")
    );
    assert_eq!(
        ms.score_from("s", "\u{17f}", true, 0),
        ms.score_only("s", "\u{17f}")
    );
    let f62 = repeat_bytes(62, b"x", b"abczzzzz");
    assert!(mi.score_from(b"abc", &f62, true, 62) == ref_dp_ascii(b"abc", &f62, true));
    let f64 = repeat_bytes(64, b"x", b"main");
    assert!(mi.score_from(b"main", &f64, true, 64) == ref_dp_ascii(b"main", &f64, true));
    for hlen in [96, 127, 128] {
        let byte = |i: usize| match i {
            _ if i == 0 || i == 62 || i == hlen - 3 => b'a',
            _ if i == 10 || i == hlen - 4 => b'm',
            63 => b'b',
            64 => b'c',
            65 => b'/',
            _ if i == hlen - 2 => b'i',
            _ if i == hlen - 1 => b'n',
            _ => b"teszzzzz"[i % 8],
        };
        let hv: Vec<u8> = (0..hlen).map(byte).collect();
        assert!(mi.score_from(b"main", &hv, true, 10) == ref_dp_ascii(b"main", &hv, true));
    }
    // Full 15-byte needle matching the entire 15-byte SWAR window across all case modes.
    assert_ascii_parity(&mut ms, b"0123456789abcde", b"0123456789abcde", true);
    assert_ascii_parity(&mut mc, b"0123456789abcde", b"0123456789abcde", true);
    assert_ascii_parity(&mut mi, b"0123456789abcde", b"0123456789abcde", true);
    // match_indices_folded_into appends without clearing, clears m.found on n=0, and leaves misses untouched.
    let mut out = Vec::new();
    assert!(
        ms.match_indices_folded_into("abc", "a_b_c", true, &mut out)
            .is_some()
    );
    assert!(out == [0, 2, 4]);
    out.clear();
    out.push(999);
    assert!(ms.match_indices_folded_into("", "anything", true, &mut out) == Some(0));
    assert!(out == [999]);
    for pad in [0, 18, 36, 70] {
        let h1 = if pad == 0 {
            "xx/a_a".into()
        } else {
            repeat_str(pad, "x", "/a_a")
        };
        let want_p = if pad == 0 { 3 } else { pad + 1 };
        out.clear();
        out.push(777);
        assert!(ms.match_indices_folded_into("a", &h1, true, &mut out) == Some(26));
        assert!(out == [777, want_p]);
    }
    for pad in [16, 36, 68] {
        let h3 = repeat_str(pad, "x", "a_b_c");
        out.clear();
        out.push(555);
        assert!(
            ms.match_indices_folded_into("abc", &h3, true, &mut out)
                == ms.score_only_folded("abc", &h3, true)
        );
        assert!(out == [555, pad, pad + 2, pad + 4]);
    }
    out.clear();
    out.push(444);
    assert!(
        ms.match_indices_folded_into("zzz", repeat_str(36, "x", "a_b_c"), true, &mut out)
            .is_none()
    );
    assert!(
        ms.match_indices_folded_into("zzz", repeat_str(68, "x", "a_b_c"), true, &mut out)
            .is_none()
    );
    assert!(out == [444]);
    // 16..=128-byte trace path reuse with base0 >= BONUS_PATH matches fresh Matcher.
    let trace_hays = [
        "main_0123456789a",
        "src/main/lib.blood",
        "///ab_01234567890123",
        "a/xyz_0123456789abcdef0123456789",
        "0123456789abcdef/parser/check_0123456789abcdef0123456789abcdef01",
        "0123456789abcdef0123456789abcdef/parser/check_0123456789abcdef012",
        "a_b_c_d_0123456789abcdef0123456789abcdef0123456789abcdef/main.rs/0123456789abcdef",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef/parser/main.rs/0123456789abcdef0123456789abcdef0123456789abcdef",
    ];
    for hy in trace_hays {
        assert!(hy.len() >= 16);
        assert!(hy.len() <= 128);
        for nd in ["main", "ab", "/a", "parser", "chk", "abc", "zzz_no_match"] {
            assert_ascii_parity(&mut ms, nd, hy, true);
            let mut fresh = M::new(Case::Smart);
            assert!(ms.score_only("parser", hy) == fresh.score_only("parser", hy));
            assert_eq!(ms.match_indices(nd, hy), fresh.match_indices(nd, hy));
        }
    }
    // 128-byte boundary and score_pair crossing byte 64.
    let p64 = bytes_with_tail(repeat_bytes(62, b"x", b"ab"), b"", 64);
    let pbuf = bytes_with_tail(b"a", p64, 0);
    assert_ascii_parity(&mut mi, b"ab", &pbuf, true);
    assert_ascii_parity(&mut mc, b"ab", &pbuf, true);
    assert_ascii_parity(&mut mi, b"b", &pbuf, true);
    assert_ascii_parity(
        &mut mi,
        b"ab",
        bytes_with_tail(repeat_bytes(64, b"x", b"///ab"), b"", 59),
        true,
    );
    assert_ascii_parity(&mut mi, b"main", repeat_bytes(124, b"x", b"main"), true);
}
