use super::*;

#[test]
fn anchored_slot_oneshot_and_exact_at_match_the_scalar_anchor_oracle_on_seeded_inputs() {
    let syms = [
        Sym("a".as_bytes(), 1),
        Sym("A".as_bytes(), 1),
        Sym("s".as_bytes(), 2),
        Sym("S".as_bytes(), 2),
        Sym("k".as_bytes(), 3),
        Sym("K".as_bytes(), 3),
        Sym("/".as_bytes(), 0),
        Sym("_".as_bytes(), 0),
        Sym(" ".as_bytes(), 0),
        Sym("-".as_bytes(), 0),
        Sym("2".as_bytes(), 0),
        Sym("é".as_bytes(), 4),
        Sym("É".as_bytes(), 4),
        Sym("\u{017f}".as_bytes(), 2),
        Sym("\u{212a}".as_bytes(), 3),
        Sym("日".as_bytes(), 0),
        Sym(b"\xa9", INVALID),
        Sym(b"\xc3", INVALID),
        Sym(b"\xff", INVALID),
    ];
    seeded(|mut t| {
        for _ in 0..100 {
            let picked: Vec<Sym> = (0..t.pick(24)).map(|_| t.of(&syms)).collect();
            let line: Vec<u8> = picked.iter().flat_map(|s| s.0).copied().collect();
            let mut needle = Vec::new();
            if !picked.is_empty() && t.pick(10) < 7 {
                let n = 1 + t.pick(picked.len().min(6));
                let start = t.pick(picked.len() - n + 1);
                for sym in &picked[start..start + n] {
                    push_fold_partner(&mut t, &syms, *sym, &mut needle);
                }
            } else {
                let n = 1 + t.pick(4);
                needle.extend((0..n).flat_map(|_| t.of(&syms).0));
            }
            for folded in FOLDS {
                for anchor in ANCHORS {
                    assert_anchor_all(&needle, &line, folded, anchor);
                }
            }
        }
    });
}

#[test]
fn anchored_slot_oneshot_and_exact_at_pin_empty_needles_simd_lengths_and_tables() {
    for mode in MODES {
        for anc in ANCHORS {
            assert!(anchored("", "foo", mode, anc).is_none());
            assert!(anchored("", "", mode, anc).is_none());
            assert!(anchored("", "a/b", mode, anc).is_none());
        }
    }
    // SIMD edge lengths for exact_at (full-length shift, folded `ss`/`Ss` tail, and final byte).
    for len in [15, 16, 17, 31, 32, 33, 63, 64, 65] {
        let hay = String::from("a") + &repeat_str(len - 4, "x", "Ssz");
        assert!(exact_at(&hay, &hay, Case::Insensitive) == Some(0));
        assert!(exact_at("ss", &hay, Case::Insensitive) == Some(len - 3));
        assert!(exact_at("ss", &hay, Case::Sensitive).is_none());
        assert!(exact_at(&hay[len - 1..], &hay, Case::Insensitive) == Some(len - 1));
    }
    // Pinned tables and edge cases.
    for (needle, line, folded, anchor, score) in [
        ("foo", "foo", false, Anchor::Exact, Some(120)),
        ("foo", "FOO", true, Anchor::Exact, Some(117)),
        ("foo", "src/foo", false, Anchor::Exact, Some(114)),
        ("foo", "foobar", false, Anchor::Prefix, Some(120)),
        ("foo", "FOObar", true, Anchor::Prefix, Some(117)),
        ("foo", "xfoo", true, Anchor::Prefix, None),
        ("bar", "foobar", false, Anchor::Suffix, Some(104)),
        ("bar", "foo/bar", true, Anchor::Suffix, Some(114)),
        ("bar", "fooBAR", true, Anchor::Suffix, Some(110)),
        ("bar", "barx", false, Anchor::Suffix, None),
        ("foo", "FOO", true, Anchor::Whole, Some(117)),
        ("foo", "FOO", false, Anchor::Whole, None),
        ("foo", "foo ", true, Anchor::Whole, None),
        ("", "foo", true, Anchor::Exact, None),
        ("k", "10\u{212a}!", true, Anchor::Exact, Some(47)),
    ] {
        assert_eq!(
            slot_score(needle, line, folded, anchor),
            score,
            "{needle} {line}"
        );
    }
    assert!(anchored("k", "10\u{212a}!", Case::Insensitive, Anchor::Exact) == Some(47));
    for (needle, line, mode, want) in [
        ("fuzz", "src/fuzzy/fuzzy.blood", Case::Smart, Some(4)),
        ("fuzz", "src/FUZZY", Case::Smart, Some(4)),
        ("FUZZ", "src/fuzzy", Case::Smart, None),
        ("FUZZ", "src/FUZZY", Case::Smart, Some(4)),
        ("FUZZ", "src/fuzzy", Case::Insensitive, Some(4)),
        ("zzz", "src/fuzzy", Case::Smart, None),
        ("path", "a path", Case::Smart, Some(2)),
        ("", "abc", Case::Smart, None),
        ("é", "café", Case::Smart, Some(3)),
        ("aBcD", "xAbCd", Case::Insensitive, Some(1)),
        ("aBcD", "xAbCd", Case::Smart, None),
        ("cD", "aBcD", Case::Insensitive, Some(2)),
        ("{a", "[a", Case::Smart, None),
        ("[a", "{a", Case::Smart, None),
        ("{", "[", Case::Smart, None),
        ("{a", "[a{a", Case::Smart, Some(2)),
        ("{A", "[a", Case::Insensitive, None),
        ("{A", "{a", Case::Insensitive, Some(0)),
        ("@b", "`b", Case::Smart, None),
        ("`b", "@b", Case::Smart, None),
        ("@b", "`b@b", Case::Smart, Some(2)),
        ("\\x", "|x", Case::Smart, None),
        ("|x", "\\x", Case::Smart, None),
        ("\\x", "|x\\x", Case::Smart, Some(2)),
        ("éa", "\u{3042}a", Case::Smart, None),
        ("az", "AZ", Case::Smart, Some(0)),
        ("ZA", "za", Case::Insensitive, Some(0)),
    ] {
        assert_eq!(exact_at(needle, line, mode), want, "{needle} {line}");
    }
    assert!(exact_offset(b"\xc3\x61", b"\xe3\x61", true).is_none());
    assert!(exact_offset(b"\xe3\x61", b"\xc3\x61", true).is_none());
    assert!(exact_offset(b"\xc3\x61", b"\xe3\x61\xc3\x61", true) == Some(2));
    for (needle, line, folded, score, start, end) in [
        ("foo", "foo", false, Some(120), 0, 3),
        ("foo", "foo_bar", false, Some(120), 0, 3),
        ("foo", "_foo", false, Some(112), 1, 4),
        ("foo", "(foo)", false, Some(104), 1, 4),
        ("foo", "xfoo foo", false, Some(112), 5, 8),
        ("foo", "xfoo_foo", false, Some(112), 5, 8),
        ("foo", "xfoo_bar", false, None, 0, 0),
        ("foo", "foo2", false, None, 0, 0),
        ("foo", "2foo", false, None, 0, 0),
        ("foo", "FOO", true, Some(117), 0, 3),
        ("foo", "xFOO Foo", true, Some(111), 5, 8),
        ("foo", "éfoo", false, None, 0, 0),
        ("foo", "fooé", false, None, 0, 0),
        ("foo", "éfoo", true, None, 0, 0),
        ("foo", "fooé", true, None, 0, 0),
        ("foo", "éfoo foo", false, Some(112), 6, 9),
        ("foo", "foo\u{00b2}", false, None, 0, 0),
        ("foo", "foo\u{2160}", false, None, 0, 0),
        ("foo", "foo\u{0661}", false, None, 0, 0),
        ("foo", "foo\u{4e2d}", false, None, 0, 0),
        ("foo", "foo\u{0301}", false, Some(120), 0, 3),
        ("foo", "foo\u{24d0}", false, Some(120), 0, 3),
        ("foo", "foo\u{0345}", false, Some(120), 0, 3),
        ("foo", "foo\u{1df40}", false, None, 0, 0),
        ("a-a", "xa-a-a", false, Some(112), 3, 6),
        ("-", "a-b _-_ c", false, Some(56), 5, 6),
        ("a", "ba a", true, Some(56), 3, 4),
    ] {
        let span = score.map(|_| (start, end));
        assert_eq!(
            slot_score(needle, line, folded, Anchor::Word),
            score,
            "{needle} {line}"
        );
        assert_eq!(
            slot_span(needle, line, folded, Anchor::Word),
            span,
            "{needle} {line}"
        );
    }
    assert!(slot_span("k", "10\u{212a}!", true, Anchor::Exact) == Some((2, 5)));
    assert!(slot_span("k", "10\u{212a}", true, Anchor::Suffix) == Some((2, 5)));
    assert!(slot_span("k", "\u{212a}x", true, Anchor::Prefix) == Some((0, 3)));
    assert!(slot_span("k", "\u{212a}", true, Anchor::Whole) == Some((0, 3)));
    assert!(slot_span("sss", "\u{017f}", true, Anchor::Exact).is_none());
    assert!(slot_score("kkkk", "\u{212a}", true, Anchor::Exact).is_none());
    assert!(slot_score("k", "10\u{212a}!", true, Anchor::Word).is_none());
    assert!(slot_score("k", " \u{212a}!", true, Anchor::Word) == Some(55));
    assert!(slot_span("k", "10\u{212a} \u{212a}!", true, Anchor::Word) == Some((6, 9)));
    assert!(slot_span("s", "\u{017f}s \u{017f}", true, Anchor::Word) == Some((4, 6)));
    assert!(slot_span("s", "\u{017f}", true, Anchor::Prefix) == Some((0, 2)));
    assert!(slot_span("é", "xé É_b", true, Anchor::Word) == Some((4, 6)));
    assert!(slot_span("é", "xé É_b", false, Anchor::Word).is_none());
    // Malformed UTF-8 adjacent boundaries and decoded-unit isolation across both fold settings.
    for cf in FOLDS {
        assert!(slot_span("foo", b"\xa9foo\xff", cf, Anchor::Word) == Some((1, 4)));
        assert!(slot_span("foo", b"\xc3\xa9foo", cf, Anchor::Word).is_none());
        assert!(slot_span("foo", b"\xc3foo", cf, Anchor::Word) == Some((1, 4)));
        assert!(slot_span(b"\xa9", b"a\xa9_\xa9", cf, Anchor::Word) == Some((3, 4)));
        for (needle, line, want) in [
            (&b"\xa9"[..], "é".as_bytes(), [None, None, None, None, None]),
            (b"\xc3", "é".as_bytes(), [None, None, None, None, None]),
            (
                b"\xa9",
                &b"\xa9"[..],
                [
                    Some((0, 1)),
                    Some((0, 1)),
                    Some((0, 1)),
                    Some((0, 1)),
                    Some((0, 1)),
                ],
            ),
            (
                b"\xc3",
                &b"\xc3"[..],
                [
                    Some((0, 1)),
                    Some((0, 1)),
                    Some((0, 1)),
                    Some((0, 1)),
                    Some((0, 1)),
                ],
            ),
            (
                b"\xa9",
                &b"a\xa9b"[..],
                [Some((1, 2)), None, None, None, None],
            ),
            (
                b"\xc3",
                &b"a\xc3b"[..],
                [Some((1, 2)), None, None, None, None],
            ),
            (
                b"\xc3",
                &b"\xc3\xa9\xc3"[..],
                [Some((2, 3)), None, None, Some((2, 3)), None],
            ),
            (
                b"\xa9",
                &b"\xa9\xc3\xa9"[..],
                [Some((0, 1)), None, Some((0, 1)), None, None],
            ),
        ] {
            for (anchor, want) in ANCHORS.into_iter().zip(want) {
                assert_eq!(slot_span(needle, line, cf, anchor), want);
                assert_anchor_all(needle, line, cf, anchor);
            }
        }
    }
    assert!(slot_score(b"\xa9", "é", false, Anchor::Suffix).is_none());
    assert!(slot_score(b"\xa9", b"a\xa9b", false, Anchor::Exact) == Some(48));
    assert!(exact_offset(b"A\xa9", b"a\xa9", false).is_none());
    assert!(slot_span(b"A\xa9", b"a\xa9", false, Anchor::Whole).is_none());
    assert!(slot_span(b"A\xa9", b"a\xa9", true, Anchor::Whole) == Some((0, 2)));
    // Anchored bonus exceeds contiguous fuzzy match by ANCHOR_BONUS across word lengths.
    let mut ms = M::new(Case::Smart);
    for len in [1, 4, 9, 10, 20, 40] {
        let w = repeat_str(len, "a", "");
        let fz = ms.score_only(&w, &w).unwrap();
        for anc in [Anchor::Exact, Anchor::Prefix, Anchor::Suffix, Anchor::Whole] {
            assert!(anchored(&w, &w, Case::Smart, anc) == Some(fz + 32));
        }
    }
    let tl = ["test/x", "x/test"];
    let rf = rank_lines(Case::Smart, "test", &tl, 0, false);
    let re = rank_lines(Case::Smart, "'test", &tl, 0, false);
    assert!(rf.len() == 2);
    assert!(re.len() == 2);
    assert!(re[0].1 > rf[0].1);
    assert!(order("^test", &tl) == [0]);
    assert!(order("test$", &tl) == [1]);
    assert!(order("'fzz", &["f_z_z", "fzz", "/fzz"]) == [1, 2]);
    // Long line exact match at offset 16384.
    let long16 = repeat_str(16384, "a", "needle");
    assert!(exact_at("needle", &long16, Case::Smart) == Some(16384));
    assert!(exact_at("needle", &long16, Case::Insensitive) == Some(16384));
    assert!(exact_at("needles", &long16, Case::Smart).is_none());
}

/// `pairs` times `a` and `b`, with `b` at `flip` as well, and one more `a` for an odd length.
fn repeat_pair(len: usize, a: char, b: char, flip: usize) -> String {
    let pair = |i: usize| if i % 2 == 1 || i == flip { b } else { a };
    (0..len).map(pair).collect()
}
/// The text inside of a word, and as a word.
fn mid_and_word(text: &str) -> String {
    format!("A{text} {text}")
}

#[test]
fn anchored_kmp_fallback_exact_kmp_cut_and_anchorslot_ownership_hold() {
    let word = |needle: &str, line: &str, folded| slot_span(needle, line, folded, Anchor::Word);
    let exact = |needle: &str, line: &str, folded| slot_span(needle, line, folded, Anchor::Exact);

    // Repetitive texts, for which a search that starts over at every place takes too long.
    let needle = repeat_str(8192, "a", "ba");
    assert_eq!(
        exact_offset(&needle, repeat_str(32768, "a", "Ba"), true),
        Some(24576)
    );
    assert_eq!(exact_offset(&needle, "a".repeat(32768), true), None);
    let mut multi = vec![b'a'; 900];
    multi[400] = b'B';
    multi[700] = b'b';
    assert_eq!(
        exact_offset(repeat_str(100, "a", "ba"), &multi, true),
        Some(300)
    );
    let (needle, line) = (repeat_str(100, "É", "Ü"), repeat_str(800, "é", "ü"));
    assert_eq!(exact_offset(needle, line, true), Some(1400));
    let line = ["é".repeat(200).as_bytes(), &[0xa9; 200], b"\xc3"].concat();
    let needle = repeat_bytes(50, b"\xa9", b"\xc3");
    for folded in FOLDS {
        assert_eq!(
            slot_span(&needle, &line, folded, Anchor::Exact),
            Some((550, 601))
        );
    }

    // The search for a word goes on after matches inside of words.
    let (needle, miss) = ("a".repeat(40), "a".repeat(400));
    let hit = format!("{miss} {needle}");
    for folded in FOLDS {
        assert_eq!(word(&needle, &miss, folded), None);
        assert_eq!(word(&needle, &hit, folded), Some((401, 441)));
    }
    assert_eq!(order(format!("'{needle}'"), &[&miss, &hit]), [1]);
    let (needle, miss) = ("é".repeat(40), "é".repeat(300));
    let hit = format!("{miss} {}", "É".repeat(40));
    assert_eq!(word(&needle, &miss, true), None);
    assert_eq!(word(&needle, &hit, true), Some((601, 681)));
    assert_eq!(word(&needle, &hit, false), None);
    assert_eq!(order(format!("'{needle}'"), &[&miss, &hit]), [1]);

    // A long text that nearly matches at every second place.
    let long = repeat_pair(65_536, 'A', 'B', 65_520);
    let miss = repeat_pair(131_072, 'A', 'B', 131_072);
    let hit = mid_and_word(&long);
    for anchor in [Anchor::Exact, Anchor::Word] {
        assert_eq!(slot_span(&long, &miss, false, anchor), None);
        assert_eq!(slot_score(&long, &miss, false, anchor), None);
    }
    assert_eq!(exact(&long, &hit, false), Some((1, 65_537)));
    assert_eq!(word(&long, &hit, false), Some((65_538, 131_074)));
    assert_eq!(exact_at(&long, &hit, Case::Sensitive), Some(1));
    let lines = [&miss, &miss, &hit];
    let rank = |query: String| rank_lines(Case::Sensitive, query, &lines, 0, false);
    let (words, all) = (rank(format!("'{long}'")), rank(format!("'{long}")));
    assert!(words.len() == 1 && words[0].0 == 2);
    assert!(all.len() == 1 && all[0].0 == 2);
    assert!(words[0].1 > all[0].1);

    // 64 bytes are searched directly at first, and 65 bytes never.
    let (n64, n65) = (repeat_pair(64, 'A', 'B', 48), repeat_pair(65, 'A', 'B', 48));
    let (short, miss) = (
        repeat_pair(64, 'A', 'B', 64),
        repeat_pair(256, 'A', 'B', 256),
    );
    let (hit64, hit65) = (mid_and_word(&n64), mid_and_word(&n65));
    for find in [word, exact] {
        assert_eq!(find(&n64, &miss, false), None);
        assert_eq!(find(&n65, &miss, false), None);
        assert_eq!(find(&n65, &short, false), None);
    }
    assert_eq!(exact(&n64, &hit64, false), Some((1, 65)));
    assert_eq!(word(&n64, &hit64, false), Some((66, 130)));
    let indices = |query: String, lines: &[&String]| {
        let ranked = rank_lines(Case::Sensitive, query, lines, 0, false);
        ranked.iter().map(|r| r.0).collect::<Vec<_>>()
    };
    assert_eq!(indices(format!("'{n64}'"), &[&miss, &hit64]), [1]);
    assert_eq!(indices(format!("'{n64}"), &[&miss, &hit64]), [1]);
    assert!(indices(format!("'{n65}'"), &[&short]).is_empty());
    assert!(indices(format!("'{n65}"), &[&short]).is_empty());
    let (lower, inside) = (n65.to_lowercase(), format!("A{n65}B"));
    let lines = [&miss, &lower, &inside, &hit65];
    assert_eq!(indices(format!("'{n65}'"), &lines), [3]);
    assert_eq!(indices(format!("'{n65}"), &lines), [2, 3]);

    // The prepared text of a term can be used again and again.
    let needle = Needle::new(n65.as_bytes(), false);
    let text = Text::new(&needle);
    let want = slot_score(&n65, &inside, false, Anchor::Exact);
    assert!(want.is_some());
    for _ in 0..8 {
        assert_eq!(text.score(&needle, inside.as_bytes(), Anchor::Exact), want);
    }
    let (a65, a67, line) = ("a".repeat(65), "a".repeat(67), repeat_str(66, "a", "b"));
    assert_eq!(exact(&a65, &line, false), Some((0, 65)));
    assert_eq!(exact(&a67, &line, false), None);
    assert_eq!(exact(&a67, &a67, false), Some((0, 67)));
    assert_eq!(
        exact(&repeat_str(64, "a", "b"), &line, false),
        Some((2, 67))
    );
    assert_eq!(exact(&repeat_str(64, "a", "b"), &a65, false), None);
    assert_eq!(exact(&a65, &"A".repeat(65), false), None);
    assert_eq!(exact(&a65, &"A".repeat(65), true), Some((0, 65)));
    assert_eq!(exact("", &line, false), None);
    for n in [5, 21, 22, 64] {
        assert_eq!(exact(&a65, &"a".repeat(n), true), None);
    }

    // Characters that fold to ASCII.
    let k65 = "k".repeat(65);
    let (end, miss) = (
        repeat_str(64, "k", "\u{212a}"),
        repeat_str(130, "k", "\u{212a}x"),
    );
    assert_eq!(exact(&k65, &"a".repeat(64), true), None);
    assert_eq!(exact(&k65, &end, true), Some((0, 67)));
    assert_eq!(word(&k65, &miss, true), None);
    assert_eq!(word(&k65, &format!("{miss} {end}"), true), Some((135, 202)));
    assert_eq!(
        slot_span("\u{212a}", "k", true, Anchor::Whole),
        Some((0, 1))
    );
    assert_eq!(exact("\u{212a}", "", true), None);
    assert_eq!(exact("\u{212a}\u{212a}", "k", true), None);
    assert_eq!(exact("\u{212a}\u{212a}", "kk", true), Some((0, 2)));
    assert_eq!(exact("\u{212a}", "k", false), None);
    assert_eq!(exact("\u{17f}", "s", true), Some((0, 1)));
    assert_eq!(exact("xxx", "xx", true), None);

    let (a16, a200) = ("a".repeat(16), "a".repeat(200));
    assert_eq!(word(&a16, &a200, true), None);
    assert_eq!(word(&a16, &format!("{a200} {a16}"), true), Some((201, 217)));
    let (u65, u67) = (repeat_str(64, "é", "日"), repeat_str(66, "é", "z"));
    let (miss, hit) = (repeat_str(130, "é", "x"), repeat_str(130, "é", "日"));
    assert_eq!(exact(&u65, &miss, true), None);
    assert_eq!(exact(&u67, &miss, true), None);
    assert_eq!(exact(&u67, &u67, true), Some((0, u67.len())));
    assert_eq!(exact(&u65, &hit, true), Some((132, 263)));

    let (needle, line) = (repeat_str(20, "é", "b"), "É".repeat(80));
    let lines = [&line, &format!("{line}B"), &line];
    let ranked = rank_lines(Case::Insensitive, needle, &lines, 0, true);
    assert!(ranked.len() == 1 && ranked[0].0 == 1);
    let lines = ["xxÉA", "xxÉAx", "éa"];
    assert_eq!(
        rank_lines(Case::Insensitive, "éa$", &lines, 0, false).len(),
        2
    );
}
