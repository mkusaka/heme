use super::*;

#[test]
fn unicode_scoring_case_folding_and_malformed_utf_8_match_the_scalar_oracle_on_seeded_inputs() {
    let syms = [
        Sym("a".as_bytes(), 1),
        Sym("A".as_bytes(), 1),
        Sym("s".as_bytes(), 2),
        Sym("S".as_bytes(), 2),
        Sym("k".as_bytes(), 3),
        Sym("K".as_bytes(), 3),
        Sym("/".as_bytes(), 0),
        Sym("_".as_bytes(), 0),
        Sym("-".as_bytes(), 0),
        Sym(" ".as_bytes(), 0),
        Sym("é".as_bytes(), 4),
        Sym("É".as_bytes(), 4),
        Sym("ß".as_bytes(), 5),
        Sym("ẞ".as_bytes(), 5),
        Sym("\u{017f}".as_bytes(), 2),
        Sym("\u{212a}".as_bytes(), 3),
        Sym("α".as_bytes(), 6),
        Sym("Α".as_bytes(), 6),
        Sym("\u{0130}".as_bytes(), 0),
        Sym("\u{0131}".as_bytes(), 0),
        Sym("\u{03D2}".as_bytes(), 0),
        Sym("日".as_bytes(), 0),
        Sym("🦀".as_bytes(), 0),
        Sym(b"\x80", INVALID),
        Sym(b"\xc3", INVALID),
        Sym(b"\xff", INVALID),
    ];
    seeded(|mut t| {
        let mut all = MODES.map(M::new);
        for _ in 0..120 {
            let picked: Vec<Sym> = (0..1 + t.pick(12)).map(|_| t.of(&syms)).collect();
            let line: Vec<u8> = picked.iter().flat_map(|s| s.0).copied().collect();
            let h = picked.len();
            let mut needle = Vec::new();
            let n;
            if t.pick(5) != 0 && h >= 2 {
                n = 2 + t.pick(h.min(4) - 1);
                let mut at = 0;
                for k in 0..n {
                    let left = n - k;
                    let p = at + t.pick((h - at - left) / left + 1);
                    push_fold_partner(&mut t, &syms, picked[p], &mut needle);
                    at = p + 1;
                }
            } else {
                n = t.pick(5);
                needle.extend((0..n).flat_map(|_| t.of(&syms).0));
            }
            for m in &mut all {
                assert_unicode_parity(m, &needle, &line, h <= 8 && n <= 3);
            }
        }
    });
}

#[test]
fn unicode_scoring_pins_multi_script_cross_width_reverse_fold_and_malformed_utf_8_cases() {
    let mut ms = M::new(Case::Smart);
    let mut mc = M::new(Case::Sensitive);
    let mut mi = M::new(Case::Insensitive);
    // Pinned multi-script, cross-width, reverse-fold, and mixed-case pairs.
    let pairs = [
        ("éa", "É日A"),
        ("éa", "É日éa"),
        ("ÉA", "É日A"),
        ("Éa", "é日A"),
        ("ßx", "ẞ日X"),
        ("ßx", "ẞx/ßx"),
        ("ẞX", "ẞ日X"),
        ("ẞx", "ßx/ẞx"),
        ("αβ", "Α🦀Β/αβ"),
        ("ΑΒ", "Α🦀Β/αβ"),
        ("sk", "ſk/sK/SK"),
        ("ſK", "sk/ſk/ſK"),
        ("Ks", "kſ/KS"),
        ("ab", "aééb/ab"),
        ("café", "x日CAFÉy"),
        ("CAFÉ", "x日CAFÉy"),
        ("прв", "ПРИВЕТ/прв"),
        ("éa", "cafÉ日a"),
    ];
    for c in pairs {
        assert_unicode_parity(&mut mi, c.0, c.1, true);
        assert_unicode_parity(&mut ms, c.0, c.1, true);
        assert_unicode_parity(&mut mc, c.0, c.1, true);
    }
    assert_eq!(mi.match_indices("éa", "É日A"), Some((69, vec![0, 1, 5])));
    assert_eq!(mi.match_indices("ßx", "ẞ日X"), Some((69, vec![0, 1, 2, 6])));
    // Independent 3- and 4-byte UTF-8 score pins (not derived through production unit_base_score).
    for mode in MODES {
        let mut mm = M::new(mode);
        assert!(mm.score_only("あ", "日本語/あいう") == Some(82));
        assert_eq!(
            mm.match_indices("あ", "日本語/あいう"),
            Some((82, vec![10, 11, 12]))
        );
        assert!(mm.score_only("🦀", "rust🦀/🦀") == Some(110));
        assert_eq!(
            mm.match_indices("🦀", "rust🦀/🦀"),
            Some((110, vec![9, 10, 11, 12]))
        );
    }
    // Smart-case folding across scripts, uppercase-only U+03D2, and exact-case preference.
    assert!(ms.score_only("café", "CAFÉ").is_some());
    assert!(mc.score_only("café", "CAFÉ").is_none());
    assert!(ms.score_only("über", "ÜBER").is_some());
    assert!(ms.score_only("привет", "ПРИВЕТ").is_some());
    assert!(ms.score_only("αβγ", "ΑΒΓ").is_some());
    assert!(ms.score_only("cafÉ", "café").is_none());
    assert!(ms.score_only("cafÉ", "cafÉ").is_some());
    assert!(mi.score_only("cafÉ", "café").is_some());
    assert!(ms.score_only("Привет", "привет").is_none());
    assert!(ms.score_only("Привет", "Привет").is_some());
    assert!(ms.score_only("\u{03D2}a", "\u{03D2}a").is_some());
    assert!(ms.score_only("\u{03D2}a", "\u{03D2}A").is_none());
    assert!(ms.score_only("ß", "ẞ").is_some());
    assert!(order("café", &["CAFÉ", "Café", "café"]) == [2, 1, 0]);
    assert!(order("'café", &["CAFÉ", "Café", "café"]) == [2, 1, 0]);
    assert!(order("'foo", &["FOO", "Foo", "foo"]) == [2, 1, 0]);
    assert!(order("^foo", &["FOObar", "Foobar", "foobar"]) == [2, 1, 0]);
    // Width-changing folds (U+212A <-> k, U+017F <-> s) and lazy ASCII check on 32-byte haystacks.
    let kh = ms.match_indices("k", "10\u{212a}!").unwrap();
    assert!(kh.1 == [2, 3, 4]);
    assert!(ms.score_only("k", "10\u{212a}!") == Some(kh.0));
    assert!(mi.score_only("\u{212a}elvin", "kelvin").is_some());
    assert!(ms.score_only("small", "\u{017f}mall").is_some());
    let u32 = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\u{212a}";
    assert!(ms.score_only("k", u32).is_some());
    assert!(ms.score_only("xk", u32).is_some());
    assert!(ms.score_only("zk", u32).is_none());
    let a32k = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxk";
    assert!(ms.score_only("\u{212a}", a32k).is_none());
    assert!(mi.score_only("\u{212a}", a32k).is_some());
    assert!(mi.score_only("z\u{212a}", a32k).is_none());
    let a32s = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxs";
    assert!(ms.score_only("\u{017f}", a32s).is_some());
    assert!(ms.score_only("z\u{017f}", a32s).is_none());
    assert!(ms.score_only_folded("s", "\u{017f}", true) == ms.score_only("s", "\u{017f}"));
    assert!(ms.score_only_folded("k", "\u{212a}", true) == ms.score_only("k", "\u{212a}"));
    assert!(ms.score_only_folded("é", "É", true) == ms.score_only("é", "É"));
    let mut k_pos = Vec::new();
    assert!(
        ms.match_indices_folded_into("k", "10\u{212a}!", true, &mut k_pos)
            .is_some()
    );
    assert!(k_pos == [2, 3, 4]);
    // Cross-scalar isolation and Unicode camelCase bonus after non-ASCII lowercase.
    assert!(ms.score_only("é", "à©").is_none());
    assert!(mc.score_only("é", "à©").is_none());
    assert!(ms.score_only("é", "à\u{0129}").is_none());
    assert!(mc.score_only("é", "à\u{0129}").is_none());
    assert!(ms.score_only("B", "ßB") == Some(25));
    assert!(ms.score_only("B", "éB") == Some(25));
    assert!(ms.score_only("B", "1B") == Some(16));
    assert_eq!(ms.match_indices("B", "éB"), Some((25, vec![2])));
    assert!(mi.score_only("b", "éB") == Some(24));
    assert_eq!(ms.match_indices("B", "1B_xéB"), Some((25, vec![6])));
    let a = ms.score_only("Bar", "éBar").unwrap();
    let b = ms.score_only("Bar", "1Bar").unwrap();
    assert!(a == b + 9);
    let dc = ms.score_only("aB", "a_xéB").unwrap();
    let du = ms.score_only("aB", "a_xÉB").unwrap();
    let dd = ms.score_only("aB", "a_x1B").unwrap();
    assert!(dc == du + 9);
    assert!(dc > dd);
    assert!(ms.score_only("B", "ÉB") == Some(16));
    assert!(ms.score_only("b", "éb") == Some(16));
    // Invalid UTF-8 and NUL bytes never panic, never bit-5 fold, and obey decoded-unit boundaries.
    let raw_hay = b"\x00\xff\x80\xc0\xaf/aB\xe0\xf0\xfe";
    let rn1 = b"\xffab\xfe";
    let rn2 = b"\xdf";
    let rn3 = b"\x00\x80\xf0";
    assert_unicode_parity(&mut ms, rn1, raw_hay, true);
    assert_unicode_parity(&mut mi, rn1, raw_hay, true);
    assert_unicode_parity(&mut ms, rn3, raw_hay, true);
    assert!(ms.score_only(rn2, raw_hay).is_none());
    assert!(mi.score_only(rn2, raw_hay).is_none());
    assert!(exact_offset(rn2, raw_hay, true).is_none());
    assert!(exact_offset(b"/Ab", raw_hay, true) == Some(5));
    assert!(mc.score_only(b"\xa9", "é").is_none());
    assert!(mi.score_only(b"\xa9", "é").is_none());
    assert!(mc.score_only(b"\xc3", "é").is_none());
    assert!(mi.score_only(b"\xc3", "é").is_none());
    assert!(mc.score_only(b"\xa9", b"a\xa9b") == Some(16));
    assert!(mi.score_only(b"\xa9", b"a\xa9b") == Some(16));
    assert!(mc.score_only(b"\xc3", b"a\xc3b") == Some(16));
    assert!(mi.score_only(b"\xc3", b"a\xc3b") == Some(16));
    // 8..15 B SWAR check_sk bailout and s/k lead-byte bypass against forced Unicode DP.
    let sk_short = [
        "\u{017f}abcdef",
        "abc\u{212a}de",
        "te\u{017f}t_1234",
        "10\u{212a}_01234",
        "0123456789\u{017f}ab",
        "012345\u{212a}789012",
    ];
    for hy in sk_short {
        assert!(hy.len() >= 8);
        assert!(hy.len() <= 15);
        for nd in ["s", "k", "S", "K", "sk", "test", "as", "ak", "0k"] {
            assert_unicode_parity(&mut mi, nd, hy, false);
            assert_unicode_parity(&mut mc, nd, hy, false);
        }
    }
    assert!(mi.score_only("s", "\u{017f}abcdef").is_some());
    assert!(mc.score_only("s", "\u{017f}abcdef").is_none());
    assert!(mi.score_only("k", "abc\u{212a}de").is_some());
    assert!(mc.score_only("k", "abc\u{212a}de").is_none());
    let sk_hays = [
        &b"caf\xc3\xa9/test_kit"[..],
        b"caf\xc3\xa9B/test_kit",
        b"\xc4\xb0/\xc4\xb1/test",
        b"\xe6\x97\xa5\xe6\x9c\xac\xe8\xaa\x9e/skip",
        b"te\xc5\xbft/\xe2\x84\xaait",
        b"bad\xc5 test",
        b"bad\xe2 kit",
    ];
    for base in sk_hays {
        let long70 = bytes_with_tail(base, b"", 64);
        let fk = bytes_with_tail(base, b"\xe2\x84\xaa", 0);
        let fs = bytes_with_tail(base, b"\xc5\xbf", 0);
        let fk70 = bytes_with_tail(&long70, b"\xe2\x84\xaa", 0);
        let fs70 = bytes_with_tail(&long70, b"\xc5\xbf", 0);
        assert!(
            mi.score_only_folded(b"test", base, true) == mi.score_only_folded(b"test", &fk, true)
        );
        assert!(mi.score_only_folded(b"s", base, true) == mi.score_only_folded(b"s", &fk, true));
        assert!(
            mi.score_only_folded(b"kit", base, true) == mi.score_only_folded(b"kit", &fs, true)
        );
        assert!(mi.score_only_folded(b"k", base, true) == mi.score_only_folded(b"k", &fs, true));
        assert!(
            mi.score_only_folded(b"test", &long70, true)
                == mi.score_only_folded(b"test", &fk70, true)
        );
        assert!(
            mi.score_only_folded(b"kit", &long70, true)
                == mi.score_only_folded(b"kit", &fs70, true)
        );
        assert!(
            mi.score_window(b"test", &long70, (0, base.len()), true)
                == mi.score_only_folded(b"test", &fk, true)
        );
        let mut idx = Vec::new();
        assert!(
            mi.match_indices_folded_into(b"test", &long70, true, &mut idx)
                == mi.score_only_folded(b"test", &fk70, true)
        );
    }
    assert!(
        mi.score_only_folded(b"sk", b"te\xc5\xbft/\xe2\x84\xaait", true)
            .is_some()
    );
    let has_sk = |text: &str| Needle::new(text.as_bytes(), true).folds_wide;
    assert!(has_sk("aKb") && has_sk("xs") && !has_sk("xyz"));
    let wide = |text: &str, folded: bool| Needle::new(text.as_bytes(), folded).needs_wide;
    assert!(wide("é", true) && !wide("k", true) && !wide("abc", false));
    assert!(is_subseq("ab", "xAyB", true));
    assert!(!is_subseq("ab", "xAyB", false));
    let sk_long_s = repeat_bytes(70, b"a", b"\xc5\xbf");
    let sk_long_k = repeat_bytes(70, b"a", b"\xe2\x84\xaa");
    assert!(is_subseq("s", b"x\xc5\xbf", true));
    assert!(!is_subseq("s", b"x\xc5\xbf", false));
    assert!(is_subseq("k", b"x\xe2\x84\xaa", true));
    assert!(!is_subseq("k", b"x\xe2\x84\xaa", false));
    assert!(is_subseq("s", &sk_long_s, true));
    assert!(!is_subseq("s", &sk_long_s, false));
    assert!(is_subseq("k", &sk_long_k, true));
    assert!(!is_subseq("k", &sk_long_k, false));
}
