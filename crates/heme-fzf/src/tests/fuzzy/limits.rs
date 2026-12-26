use super::*;

/// `/abc` in the middle of a line of `len` bytes, which neither the first nor the last start finds.
fn cap_window_4k(len: usize) -> Vec<u8> {
    let mut line = vec![b'x'; len];
    line[0] = b'a';
    line[2000..2004].copy_from_slice(b"/abc");
    line[4080] = b'a';
    line[4088] = b'b';
    line[len - 1] = b'c';
    line
}

#[test]
fn warm_matcher_reuse_needle_cache_dp_caps_greedy_fallback_and_scratch_stay_bounded() {
    let mut big = vec![b'x'; 5000];
    big[10] = b'a';
    big[4990] = b'b';
    let mut med = vec![b'z'; 600];
    med[120] = b'a';
    med[121] = b'b';
    let mut warm = M::new(Case::Smart);
    warm.score_only("ab", &med);
    assert_ascii_parity(&mut warm, "ab", &med, true);
    assert_ascii_parity(&mut warm, "ab", "ab", true);
    assert_ascii_parity(&mut warm, "zz", "ab", true);
    assert_ascii_parity(&mut warm, "", "ab", true);
    assert_ascii_parity(&mut warm, "", "", true);
    assert_ascii_parity(&mut warm, "a", "", true);
    assert_ascii_parity(&mut warm, "ab", &big, false);
    assert_ascii_parity(&mut warm, "ab", "x/aB", true);
    let mut m_sm = M::new(Case::Smart);
    assert_eq!(
        warm.match_indices("ab", "x/aB"),
        m_sm.match_indices("ab", "x/aB")
    );
    // Needle cache 17..32 bytes, smart-case fold cache invalidation, and requires_non_ascii fast reject.
    let mut mf = M::new(Case::Insensitive);
    let mut mc = M::new(Case::Sensitive);
    let nc_needles = [
        "ab",
        "Ab",
        "test",
        "0123456789abcdefg",
        "0123456789abcdef0123456789abcdef",
        "café",
        "CAFÉ",
    ];
    let nc_hays = [
        "xx_AB_yy_0123456789abcdef0123456789abcdef_end",
        "xx_ab_yy_0123456789abcdefg",
        "0123456789abcdef",
        "pure_ascii_haystack_for_unicode_reject_check",
        "prefix/CAFÉ/suffix_0123456789",
    ];
    for nd in nc_needles {
        for hy in nc_hays {
            warm.score_only_folded(nd, hy, false);
            let mut m_ws = M::new(Case::Smart);
            let want_s = m_ws.score_only(nd, hy);
            assert!(warm.score_only(nd, hy) == want_s);
            warm.score_only_folded(nd, hy, true);
            assert!(warm.score_only(nd, hy) == want_s);
            let mut m_wi = M::new(Case::Insensitive);
            assert!(mf.score_only(nd, hy) == m_wi.score_only(nd, hy));
            let mut m_wc = M::new(Case::Sensitive);
            assert!(mc.score_only(nd, hy) == m_wc.score_only(nd, hy));
        }
    }
    assert!(
        mf.score_only("a\u{212a}", "xx_ak_yy_0123456789abcdef")
            .is_some()
    );
    assert!(
        warm.score_only("a\u{212a}", "xx_ak_yy_0123456789abcdef")
            .is_none()
    );
    assert!(
        warm.score_only("a\u{017f}", "xx_as_yy_0123456789abcdef")
            .is_some()
    );
    // Past MAX_DP_NEEDLE and 10 KB fallback (hit and miss).
    let h10k = vec![b'a'; 10240];
    let n500 = vec![b'a'; 500];
    let s500 = mc.score_only(&n500, &h10k).unwrap();
    let m500 = mc.match_indices(&n500, &h10k).unwrap();
    assert!(m500.0 == s500);
    assert!(m500.1.len() == 500);
    assert!(
        mc.score_only(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaz",
            &h10k
        )
        .is_none()
    );
    let n256 = vec![b'a'; 256];
    let n257 = vec![b'a'; 257];
    let mut h260 = vec![b'a'; 260];
    h260[100] = b'b';
    assert_ascii_parity(&mut mc, n256, &h260, true);
    assert_ascii_parity(&mut mc, n257, &h260, false);
    // DP vs two-start greedy boundary at w=4096 vs w=4097 diverges on middle `/abc`.
    let h4096 = cap_window_4k(4096);
    let h4097 = cap_window_4k(4097);
    assert_ascii_parity(&mut mc, "abc", &h4096, false);
    assert_ascii_parity(&mut mc, "abc", &h4097, false);
    let dh = mc.match_indices("abc", &h4096).unwrap();
    let gh = mc.match_indices("abc", &h4097).unwrap();
    assert!(dh.1 == [2001, 2002, 2003]);
    assert!(dh.0 > gh.0);
    // Long lines (> 4096 B): tight window stays exact DP; wide window picks early exact hit.
    let tight = [&[b'z'; 5000], &b"aXbXY/ab"[..], &[b'z'; 5000]].concat();
    let th = warm.match_indices("ab", &tight).unwrap();
    assert!(th.1 == [5006, 5007]);
    assert!(warm.score_only("ab", &tight) == Some(th.0));
    let mut wide = "needle".to_string() + &"x".repeat(8000);
    for c in "needle".chars() {
        wide.push(c);
        wide += &"x".repeat(200);
    }
    let wh = warm.match_indices("needle", &wide).unwrap();
    assert!(wh.1 == [0, 1, 2, 3, 4, 5]);
    assert!(wh.0 == 172);
    assert!(warm.score_only("needle", &wide) == Some(172));
    let over_ab = format!(
        "a{}{}",
        repeat_str(5000, "x", "/ab"),
        repeat_str(5000, "x", "ab")
    );
    let bs = warm.score_only("ab", &over_ab).unwrap();
    let bm = warm.match_indices("ab", &over_ab).unwrap();
    assert!(bs == bm.0);
    // Wide-window dp_score and sparse dp_positions tail parity.
    let w_hays = [
        format!(
            "{}{}{}",
            repeat_str(120, "x", "m"),
            repeat_str(120, "y", "a"),
            repeat_str(120, "z", "in")
        ),
        format!("{}{}", repeat_str(80, "a", "b"), repeat_str(80, "a", "A")),
        format!("{}/{}", repeat_str(70, "a", "x"), repeat_str(70, "a", "b")),
    ];
    for hy in w_hays {
        for nd in ["main", "aaab", "axab", "AaaB", "xxb"] {
            assert_ascii_parity(&mut mf, nd, &hy, true);
        }
    }
    // Unicode scratch stays bounded on huge irrelevant tails, over-cap windows, and over-cap needles.
    let mut tail = String::from("éa") + &"z".repeat(16_000);
    assert!(mf.score_only("éa", &tail).is_some());
    tail.push('a');
    assert!(mf.score_only("éa", &tail).is_some());
    let n1000 = repeat_str(1000, "é", "");
    let h1000 = format!("É {}", repeat_str(999, "É", ""));
    let mut mu3 = M::new(Case::Insensitive);
    let us = mu3.score_only(&n1000, &h1000).unwrap();
    let ur = mu3.match_indices(&n1000, &h1000).unwrap();
    assert!(ur.0 == us);
    assert!(ur.1.len() == 2000);
    // score_unicode_greedy with trace covers both early and late winners (w > 4096).
    let mut mg_s = M::new(Case::Smart);
    let mut mg_i = M::new(Case::Insensitive);
    let early = format!("éa{}", repeat_str(4100, "x", "a"));
    assert_eq!(mg_s.match_indices("éa", &early), Some((88, vec![0, 1, 2])));
    assert!(mg_s.score_only("éa", &early) == Some(88));
    let late = format!(
        "é{}{}",
        repeat_str(2000, "x", "a"),
        repeat_str(2100, "x", "/ÉA")
    );
    assert_eq!(
        mg_i.match_indices("éa", &late),
        Some((80, vec![4104, 4105, 4106]))
    );
    assert!(mg_i.score_only("éa", &late) == Some(80));
    // A term that must not match, on a line above the limits.
    let query = format!("!'{}", "a".repeat(256));
    let lines = ["a".repeat(4096), "keep-me".into(), "aaaa".into()];
    let ranked = rank_lines(Case::Insensitive, query, &lines, 0, false);
    assert_eq!(ranked, [(2, 0), (1, 0)]);
    let ranked = rank_lines(Case::Insensitive, "!'éé", &["xxÉyÉzz", "xxÉzz"], 0, false);
    assert_eq!(ranked, [(1, 0)]);

    // The longest line that is loaded at once, and characters outside of it that have no effect.
    let text = pad_window("zz", repeat_bytes(62, b"x", b"q"), "zzz");
    assert_eq!(
        mc.score_window("q", &text, (2, 65), false),
        mc.score_only_folded("q", &text[2..65], false)
    );
    assert!(mc.score_window("w", &text, (2, 65), false).is_none());
    let wide = "\u{17f}\u{212a}";
    let mut window = |needle: &str, line: &str, before: &str| {
        let text = pad_window(before, line, wide);
        let at = (before.len(), before.len() + line.len());
        let score = warm.score_window(needle, &text, at, true);
        assert_eq!(score, warm.score_only_folded(needle, line, true));
        score.is_some()
    };
    assert!(
        window("s", "ask_s_k", wide)
            && window("sk", "ask_s_k", wide)
            && window("ask", "ask_s_k", wide)
    );
    assert!(!window("s", "abc", wide));
    assert!(window("s", &repeat_str(62, "x", "s"), "xx"));
    assert!(window("s", "a\u{17f}", "xx"));
    let text = pad_window("xx", "é", "yy");
    assert!(mc.score_window(b"\xa9", &text, (2, 4), false).is_none());
}

#[test]
fn warm_matcher_and_unicode_exists_window_perform_zero_heap_allocations() {
    let mut warm = M::new(Case::Smart);
    let line = "xx/a_yy_b_zz_c/end_abc_pad_1234567";
    let text = pad_window("", line, "");
    let wide = String::from("a") + &repeat_str(80, "x", "b") + &repeat_str(20, "y", "c");
    let longest = String::from("CAFÉ_XYZ_") + &repeat_str(40, "x", "z");
    let needles = ["abc", "café", "as", "ak"].map(|n| Needle::new(n.as_bytes(), true));
    let [abc, cafe, folds, misses] = &needles;
    let sensitive = Needle::new(b"as", false);
    let part = |text: &[u8], len| Wide::at(text, 0).within(u64::before(len));
    let m = &mut warm.m;
    assert!(m.score(abc, wide.as_bytes()).is_some());
    assert!(
        m.score_loaded(abc, line.as_bytes(), part(&text, line.len()))
            .is_some()
    );
    assert!(
        m.score(
            &Needle::new("café_xyz".as_bytes(), true),
            longest.as_bytes()
        )
        .is_some()
    );

    // Everything has its buffers now.
    let folding = "a\u{17f}".as_bytes();
    let count = allocations(|| {
        assert!(
            m.score_loaded(abc, line.as_bytes(), part(&text, line.len()))
                .is_some()
        );
        assert!(abc.is_in(line.as_bytes()));
        assert!(m.score(abc, wide.as_bytes()).is_some());
        assert!(m.score(cafe, "x/CAFÉ_y/café".as_bytes()).is_some());
        assert!(folds.is_in(folding));
        assert!(!misses.is_in(folding));
        assert!(!sensitive.is_in(folding));
    });
    assert_eq!(count, 0);

    for (needle, line) in [
        ("as", "a\u{17f}"),
        ("AS", "a\u{17f}"),
        ("k", "10\u{212a}!"),
        ("K", "10\u{212a}!"),
        ("é", "CAFÉ"),
        ("É", "café"),
    ] {
        for mode in MODES {
            let folded = fold_of(mode, needle);
            let score = warm.score_only_folded(needle, line, folded);
            assert_eq!(is_subseq(needle, line, folded), score.is_some());
        }
    }
}
