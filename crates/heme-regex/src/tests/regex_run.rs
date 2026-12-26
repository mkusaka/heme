use super::*;
use crate::*;

#[test]
fn a_counted_byte_run_crosses_simd_blocks_but_never_a_broken_byte() {
    let m = Matcher::from_parsed(
        &parse_runtime("a{1000}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let block = i250_rep("a", 1000);
    let mut d = Vec::new();
    d.extend_from_slice((&block[..999]).as_bytes());
    d.push(0xff);
    d.extend_from_slice(block.as_bytes());
    d.extend_from_slice(block.as_bytes());
    d.push(0x80);
    assert!(m.matches(&block));
    assert!(!m.matches(&block[..999]));
    assert!(!m.matches(&format!("{block}{block}")));
    assert!(matches!(
        find_bytes(&m, &d[..]),
        Some(Span { lo: 1000, hi: 2000 })
    ));
    let hits = find_all_bytes_raw(&m, &d[..]);
    assert_eq!(hits.len(), 2);
    assert_eq!(span_of(Some(hits[1])), "2000-3000");
    assert_eq!(pike_find_all_bytes_raw(&m, &d[..]).len(), 2);
    assert!(find_at(&m, &format!("{block}{block}"), 1001).is_none());
}

#[test]
fn a_repeated_literal_can_overlap_a_failed_unit_and_captures_the_last_whole_unit() {
    let p = parse_runtime("(?P<all>(?P<unit>aba){16,20})").unwrap();
    let m = Matcher::from_parsed(
        &p,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let hay = format!("ab{}ab", i250_rep("aba", 18));
    assert_eq!(span_of(find(&m, &hay)), "2-56");
    let caps = m.captures_all(&hay);
    assert_eq!(caps.len(), 1);
    assert!(matches!(caps[0].named("all"), Some((2, 56))));
    assert!(matches!(caps[0].named("unit"), Some((53, 56))));
    let vm = pike_from_parsed(&p).unwrap();
    let mut w = vm.work();
    let raw = captures_all_bytes(&vm, &mut w, hay.as_bytes());
    assert!(matches!(raw[0].named("unit"), Some((53, 56))));
    assert!(matches!(
        find_first_bytes(&vm, &mut w, hay.as_bytes(), 3),
        Some(Span { lo: 5, hi: 56 })
    ));
    let lazy = Matcher::compile("(ab){16,100}?", CompileOptions::default()).unwrap();
    let many = i250_rep("ab", 100);
    assert!(lazy.matches(&many));
    assert_eq!(span_of(find(&lazy, &many)), "0-32");
    assert!(!lazy.matches(&format!("{many}!ab")));
    let partial = Matcher::compile("(éx){16,}", CompileOptions::default()).unwrap();
    assert_eq!(
        span_of(find(&partial, &format!("{}é", i250_rep("éx", 18)))),
        "0-54"
    );
}

#[test]
fn class_runs_count_scalars_and_retain_utf_8_byte_offsets_and_case_fold_twins() {
    let letters = i250_rep("a", 200);
    let m = Matcher::compile("[a-z]{200,203}", CompileOptions::default()).unwrap();
    let h = format!("{}!{letters}abcde", &letters[..199]);
    assert_eq!(span_of(find(&m, &h)), "200-403");
    assert!(!m.matches(&h));
    let greek = Matcher::compile("(\\p{Greek}){16,18}", CompileOptions::default()).unwrap();
    let g = i250_rep("α", 17);
    assert!(greek.matches(&g));
    assert!(!greek.matches(&i250_rep("α", 19)));
    assert_eq!(span_of(find_at(&greek, &g, 1)), "2-34");
    assert!(matches!(
        greek.captures_all(&format!("!{g}"))[0].group(1),
        Some((33, 35))
    ));
    let folded = Matcher::compile("(?i)(k){20}", CompileOptions::default()).unwrap();
    let mixed = format!("{}KK", i250_rep("Kk", 9));
    assert!(folded.matches(&mixed));
    assert!(matches!(
        folded.captures_all(&mixed)[0].group(1),
        Some((21, 24))
    ));
    let word = Matcher::compile("(\\w){16,}", CompileOptions::default()).unwrap();
    let value = format!("{}é𝟟", i250_rep("a", 14));
    assert!(word.matches(&value));
    assert!(matches!(
        word.captures_all(&value)[0].group(1),
        Some((16, 20))
    ));
    assert!(!is_match_bytes(&word, b"aaaaaaaaaaaaaaa\xffaaaaa"));
}

#[test]
fn a_long_sequence_of_optionals_reserves_its_mandatory_suffix_without_backtracking() {
    let all = i250_rep("a", 4096);
    let p = format!("{}{all}", i250_rep("a?", 4096));
    let m = Matcher::from_parsed(
        &parse_runtime(&p).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m.matches(&all));
    assert!(!m.matches(&all[1..4096]));
    assert_eq!(
        span_of(find(&m, &format!("{}!{all}", &all[1..4096]))),
        "4096-8192"
    );
    let chain = Matcher::from_parsed(
        &parse_runtime("((a?){4096})a{4096}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let few = chain.captures_all(&format!("!aa{all}"));
    assert!(matches!(few[0].group(1), Some((1, 3))));
    assert!(matches!(few[0].group(2), Some((3, 3))));
    let full = chain.captures_all(&format!("{all}{all}"));
    assert!(matches!(full[0].group(2), Some((4095, 4096))));
    // Variable-width units can leave gaps in the accepted lengths.
    assert!(
        !Matcher::compile("(aa)?a{64}", CompileOptions::default())
            .unwrap()
            .matches(&i250_rep("a", 65))
    );
}

#[test]
fn an_overflowing_unanchored_table_keeps_later_starts_and_respects_mandatory_byte_filters() {
    let block = i250_rep("a", 1000);
    let text = format!("{block}x{block}");
    for pat in &[
        "a{1000}b".to_string(),
        "[a-z]{1000}b".to_string(),
        "a{999}ab".to_string(),
        "(aa){500}b".to_string(),
    ] {
        let m = Matcher::from_parsed(
            &parse_runtime(pat).unwrap(),
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(!is_match(&m, &text));
        let hit = format!("{text}b");
        assert_eq!(span_of(find(&m, &hit)), "1001-2002");
        assert!(m.next_candidate(hit.as_bytes(), 1001, 2002) < 2002);
        assert_eq!(
            span_of(Some(pike_find_all_bytes(&m, hit.as_bytes())[0])),
            "1001-2002"
        );
    }
    let m = Matcher::from_parsed(
        &parse_runtime("[a-z]{200}(A|AB)").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let h = format!("{}AB", i250_rep("a", 201));
    assert_eq!(span_of(find(&m, &h)), "1-203");
    assert_eq!(
        span_of(Some(pike_find_all_bytes(&m, h.as_bytes())[0])),
        "1-202"
    );
    assert!(matches!(m.captures_all(&h)[0].group(1), Some((201, 202))));
}

#[test]
fn a_nullable_plus_cannot_erase_the_last_consuming_capture_at_the_same_byte() {
    for pat in &[
        "(a*)+".to_string(),
        "(a*){1,}".to_string(),
        "((a)*)+".to_string(),
        "(a*)+b".to_string(),
        "(?-u:([^b]*)+)b".to_string(),
    ] {
        let m = Matcher::compile(pat, CompileOptions::default()).unwrap();
        assert!(matches!(m.captures_all("aab")[0].group(1), Some((0, 2))));
    }
    let raw = Matcher::compile(
        "([^b]*)+b",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        pike_captures_all_bytes(&raw, b"a\xffb")[0].group(1),
        Some((0, 2))
    ));
    let twice = Matcher::compile("(a*){2,}", CompileOptions::default()).unwrap();
    assert!(matches!(twice.captures_all("aa")[0].group(1), Some((2, 2))));
    let opt = Matcher::compile("(a?)+b", CompileOptions::default()).unwrap();
    assert!(matches!(opt.captures_all("ab")[0].group(1), Some((0, 1))));
    assert!(matches!(opt.captures_all("b")[0].group(1), Some((0, 0))));
}

#[test]
fn a_large_alphabet_falls_back_without_changing_scalar_boundaries_or_capture_priority() {
    let abc = "0123456789_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz".to_string();
    let p = parse_runtime(&format!("({abc})|(é)")).unwrap();
    let m = Matcher::from_parsed(
        &p,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let hay = format!("é{abc}");
    assert!(m.matches(&abc));
    assert!(matches!(m.captures_all(&hay)[1].group(1), Some((2, 65))));
    let vm = pike_from_parsed(&p).unwrap();
    let mut w = vm.work();
    assert!(matches!(
        find_first_bytes(&vm, &mut w, hay.as_bytes(), 1),
        Some(Span { lo: 2, hi: 65 })
    ));
    let opt = Matcher::from_parsed(
        &parse_runtime(&format!("({abc})?")).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert_eq!(find_all(&opt, "é").len(), 2);
    assert_eq!(find_all_bytes_raw(&opt, "é".as_bytes()).len(), 3);
    assert_eq!(span_of(find_at(&opt, "é", 1)), "2-2");
}

#[test]
fn r_keeps_crlf_together_for_scoped_line_anchors_dot_and_raw_byte_searches() {
    assert_eq!(found_all("(?mR)^a$", "a\r\na\rb\na"), "0-1,3-4,7-8");
    assert!(!is_match(
        &Matcher::compile("(?mR)^\\n", CompileOptions::default()).unwrap(),
        "\r\n"
    ));
    assert!(!is_match(
        &Matcher::compile("(?mR)\\r$", CompileOptions::default()).unwrap(),
        "\r\n"
    ));
    assert!(
        !Matcher::compile("(?R).", CompileOptions::default())
            .unwrap()
            .matches("\r")
    );
    assert!(
        Matcher::compile("(?Rs).", CompileOptions::default())
            .unwrap()
            .matches("\r")
    );
    assert!(
        Matcher::compile("(?R:.).", CompileOptions::default())
            .unwrap()
            .matches("a\r")
    );
    let raw = Matcher::compile(
        "(?mR)^[^x\\r\\n]$",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert_eq!(span_of(find_bytes(&raw, b"x\r\n\xff\r\n")), "3-4");
}

#[test]
fn capture_names_use_unicode_syntax_and_braced_replacement_references() {
    let m = Matcher::compile("(?P<値.年[2]>a+)(?<x①>b)", CompileOptions::default()).unwrap();
    let cs = m.captures_all("aaab");
    assert!(matches!(cs[0].named("値.年[2]"), Some((0, 3))));
    let fmt = "${x①}:${値.年[2]}".to_string();
    assert!(template_needs_captures(&fmt));
    validate_template(&fmt, m.capture_names(), 2).unwrap();
    assert_eq!(
        to_str(&expand_template(&fmt, "aaab".as_bytes(), &cs[0])).unwrap(),
        "b:aaa"
    );
    for bad in &[
        "(?P<.x>a)".to_string(),
        "(?<1x>a)".to_string(),
        "(?<x😀>a)".to_string(),
        "(?<値>a)(?<値>b)".to_string(),
    ] {
        assert!(parse_runtime(bad).is_err());
    }
}

#[test]
fn bound_whitespace_duplicate_flags_class_endpoints_and_stacked_quantifier_limits() {
    assert!(
        Matcher::compile("a{ 2 , 3 }", CompileOptions::default())
            .unwrap()
            .matches("aaa")
    );
    assert!(
        Matcher::compile("a{ 2 }", CompileOptions::default())
            .unwrap()
            .matches("aa")
    );
    assert!(
        Matcher::compile("(?x)a{1 2}", CompileOptions::default())
            .unwrap()
            .matches(&i250_rep("a", 12))
    );
    assert!(
        Matcher::compile("(?x)a{2, }", CompileOptions::default())
            .unwrap()
            .matches("aaa")
    );
    assert!(
        Matcher::compile("[\\w-]", CompileOptions::default())
            .unwrap()
            .matches("-")
    );
    assert!(
        Matcher::compile("[\\w--\\d]", CompileOptions::default())
            .unwrap()
            .matches("a")
    );
    for bad in &[
        "a{2, }".to_string(),
        "(?ii)a".to_string(),
        "(?i-i)a".to_string(),
        "(?uu:a)".to_string(),
        "[\\w-z]".to_string(),
        "[\\pL-z]".to_string(),
    ] {
        assert!(parse_runtime(bad).is_err());
    }
    let deep = i250_rep("*", 126);
    assert!(parse_runtime(&format!("(a{deep}){deep}")).is_err());
    assert!(parse_runtime(&format!("a{}", i250_rep("*", 5000))).is_err());
}

#[test]
fn a_raw_byte_class_counts_high_bytes_separately_even_inside_utf_8() {
    let m = Matcher::compile(
        "([\\x80-\\xff]){16,17}",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let eight = i250_rep("é", 8);
    assert!(m.matches(&eight));
    let two = format!("{eight}{eight}");
    let hits = find_all_bytes(&m, two.as_bytes());
    assert!(hits.len() == 1 && span_of(Some(hits[0])) == "0-17");
    assert!(matches!(m.captures_all(&two)[0].group(1), Some((16, 17))));
    let dot = Matcher::compile(
        "(?s)(.){16}",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let raw = b"\x80\x81\x82\x83\x84\x85\x86\x87\x88\x89\n\x8b\x8c\x8d\x8e\xff";
    assert!(matches!(
        pike_captures_all_bytes(&dot, raw)[0].group(1),
        Some((15, 16))
    ));
    let nested = Matcher::from_parsed(
        &parse_runtime("((a{64}){16}){4}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let cs = nested.captures_all(&i250_rep("a", 4096));
    assert!(matches!(cs[0].group(1), Some((3072, 4096))));
    assert!(matches!(cs[0].group(2), Some((4032, 4096))));
}

#[test]
fn runtime_extended_mode_skips_unicode_space_and_comments_between_class_property_and_hex_tokens() {
    assert!(
        Matcher::from_parsed(
            &parse_runtime("(?x)[ a - c && [^ b ] ]+").unwrap(),
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("ac")
    );
    assert!(
        !Matcher::from_parsed(
            &parse_runtime("(?x)[ a b ]+").unwrap(),
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches(" a ")
    );
    assert!(
        Matcher::from_parsed(
            &parse_runtime("(?x)[ a # b\n c ]+\\ \\#").unwrap(),
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("ac #")
    );
    assert!(
        Matcher::from_parsed(
            &parse_runtime("(?x)[ \\w - ]").unwrap(),
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("-")
    );
    assert!(
        Matcher::from_parsed(
            &parse_runtime("(?x)\\p {Gr# comment\neek}\\x 6 1\\U { 1 F600 }").unwrap(),
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("Ωa😀")
    );
    assert!(
        Matcher::from_parsed(
            &parse_runtime("(?x:a b) c").unwrap(),
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("ab c")
    );
    assert!(
        analyze_runtime("(?x)[a\nb]")
            .unwrap()
            .literal_newline_at
            .is_none()
    );
    for bad in &[
        "(?x)[ \\d - a ]".to_string(),
        "(?x)\\x { }".to_string(),
        "(?x)[ ]".to_string(),
        "\\U{D800}".to_string(),
    ] {
        assert!(parse_runtime(bad).is_err());
    }
}

pub(crate) fn required_at(h: &[u8], at: usize, a: ReqByte) -> bool {
    if at < a.min_before || h.len() - at <= a.min_after {
        return false;
    }
    if a.min_before > 0 && !a.prev.allows(h[at - 1]) {
        return false;
    }
    if a.min_after > 0 && !a.next.allows(h[at + 1]) {
        return false;
    }
    (if a.fold { h[at] | 32 } else { h[at] }) == a.b
}

/// Search by the public contract, independently of any SIMD candidate finder.
pub(crate) fn admits_match(pf: Prefilter, h: &[u8]) -> bool {
    match pf {
        Prefilter::None => {
            return true;
        }
        Prefilter::Byte {
            anchor,
            has_after,
            after_b,
            after_fold,
            after_gap,
        } => {
            for at in 0..h.len() {
                if !required_at(h, at, anchor) {
                    continue;
                }
                if !has_after {
                    return true;
                }
                for i in at + after_gap..h.len() {
                    if (if after_fold { h[i] | 32 } else { h[i] }) == after_b {
                        return true;
                    }
                }
            }
        }
        Prefilter::Pair {
            first,
            b2,
            fold2,
            gap,
            min_after2,
            prev2,
            next2,
        } => {
            let second = ReqByte {
                b: b2,
                fold: fold2,
                min_before: first.min_before + gap,
                min_after: min_after2,
                prev: prev2,
                next: next2,
            };
            for at in 0..h.len() {
                if at + gap < h.len()
                    && required_at(h, at, first)
                    && required_at(h, at + gap, second)
                {
                    return true;
                }
            }
        }
    }
    false
}

#[test]
fn required_bytes_gaps_and_neighbor_masks_admit_every_known_complete_match() {
    let run = i250_rep("a", 1000);
    let pad = i250_rep("-", 255);
    let cases: Vec<(String, String)> = vec![
        ("a{1000}b".to_string(), format!("{run}b")),
        ("[a-z]{1000}X".to_string(), format!("{run}X")),
        (
            "(ab){100}Z".to_string(),
            format!("{}Z", i250_rep("ab", 100)),
        ),
        (
            "(?i)(?:ab){100}z".to_string(),
            format!("{}Z", i250_rep("aB", 100)),
        ),
        ("(aa){16,90}z".to_string(), format!("{}z", &run[..64])),
        (
            "q(?:[ab]c){90}!".to_string(),
            format!("q{}!", i250_rep("bc", 90)),
        ),
        (
            "q(?:[ab]c){16,}!".to_string(),
            format!("q{}!", i250_rep("ac", 35)),
        ),
        (
            "(?s:.{65})Z".to_string(),
            format!("{}Z", i250_rep("\n", 65)),
        ),
        ("[a-z]+e[a-z]+".to_string(), format!("{run}eb")),
        ("[a-z]+o[a-z]+".to_string(), format!("{run}ob")),
        ("\\w+@\\w+".to_string(), "文@字".to_string()),
        ("\\w{100}X".to_string(), format!("{}X", i250_rep("é", 100))),
        ("[a-z]+Z".to_string(), "xyzZ".to_string()),
        ("q.*@".to_string(), "qαα@".to_string()),
        ("q.{1,7}Z".to_string(), "qαZ".to_string()),
        ("(?i)k[^0-9]+X".to_string(), "Kaax".to_string()),
        ("(?i:foo)\\d+!".to_string(), "FoO99!".to_string()),
        (
            "(one|two|three)[a-z]{1000}".to_string(),
            format!("two{run}"),
        ),
        ("[a-z]{180}(A|AB)".to_string(), format!("{}AB", &run[..180])),
        (
            "(?:ab|cd){64}X!".to_string(),
            format!("{}X!", i250_rep("cd", 64)),
        ),
    ];
    for (pat, word) in &cases {
        let m = Matcher::from_parsed(
            &parse_runtime(pat).unwrap(),
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(m.matches(word));
        assert!(admits_match(m.prefilter, word.as_bytes()));
        let h = format!("{pad}{word}{pad}");
        assert!(
            m.next_candidate(h.as_bytes(), pad.len(), pad.len() + word.len())
                < pad.len() + word.len()
        );
        assert_eq!(span_of(find(&m, &h)), format!("255-{}", 255 + word.len()));
    }
}

#[test]
fn a_live_loop_at_the_entry_outranks_new_starts_and_keeps_the_winning_group_zero() {
    let vm = pike_from_parsed(&parse_runtime("[ab]*(a)([ab]{13})").unwrap()).unwrap();
    let mut work = vm.work();
    let prefix = i250_rep("b", 8192);
    let tail = i250_rep("a", 14);
    let h = format!("!{prefix}{tail}!{tail}");
    let cs = captures_all_bytes(&vm, &mut work, h.as_bytes());
    assert_eq!(cs.len(), 2);
    assert!(matches!(cs[0].group(0), Some((1, 8207))));
    assert!(matches!(cs[0].group(1), Some((8193, 8194))));
    assert!(matches!(cs[1].group(0), Some((8208, 8222))));
    assert!(matches!(cs[1].group(2), Some((8209, 8222))));
    assert_eq!(
        span_of(find_first_bytes(&vm, &mut work, h.as_bytes(), 8000)),
        "8000-8207"
    );
    let raw = pike_from_parsed(&parse_runtime_bytes("[^!]*(a)(b+|$)").unwrap()).unwrap();
    let mut w = raw.work();
    let hits = captures_all_bytes(&raw, &mut w, b"!b\xffaabbb!a");
    assert_eq!(hits.len(), 2);
    assert!(matches!(hits[0].group(0), Some((1, 8))));
    assert!(matches!(hits[0].group(1), Some((4, 5))));
    assert!(matches!(hits[1].group(0), Some((9, 10))));
    assert!(matches!(hits[1].group(2), Some((10, 10))));
}
