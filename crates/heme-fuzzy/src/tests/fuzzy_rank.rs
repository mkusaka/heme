//! `pkg/fuzzy/fuzzy_rank_tests.blood`.
#[allow(unused_imports)]
use crate::tests_fuzzy::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_anchor::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_match::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_query::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_score::*;
use crate::*;

pub(crate) fn white(g: Glyph) -> bool {
    rt::text::is_whitespace(rt::text::Char(g.raw))
}

/// Trim the decoded edge for this term alone. Rebase the new first unit's bonus.
pub(crate) fn reference_term(term: &Term, line: &str, mode: CaseMode) -> Option<i64> {
    let fold = fold_of(mode, term.text.as_bytes());
    let ns = glyphs(term.text.as_bytes(), fold);
    let mut hs = glyphs(line.as_bytes(), fold);
    let anchor: Anchor = match term.kind {
        TermKind::Fuzzy => return optimal(&ns, &hs),
        TermKind::Exact => Anchor::Exact,
        TermKind::Boundary => Anchor::Boundary,
        TermKind::Prefix => Anchor::Prefix,
        TermKind::Suffix => Anchor::Suffix,
        TermKind::Whole => Anchor::Whole,
    };
    let mut lo: u64 = 0;
    let mut hi = hs.len() as u64;
    if matches!(anchor, Anchor::Prefix | Anchor::Whole) && !white(ns[0]) {
        while lo < hi {
            if !white(hs[lo as usize]) {
                break;
            }
            lo += 1;
        }
    }
    if matches!(anchor, Anchor::Suffix | Anchor::Whole) && !white(ns[ns.len() - 1]) {
        while hi > lo {
            if !white(hs[(hi - 1) as usize]) {
                break;
            }
            hi -= 1;
        }
    }
    if lo < hi {
        hs[lo as usize].bonus = 16;
    }
    let hit = first_anchor(&ns, &hs[lo as usize..hi as usize], anchor)?;
    Some(hit.score)
}

pub(crate) fn reference_total(terms: &[Term], line: &str, mode: CaseMode) -> Option<i64> {
    let mut sum: i64 = 0;
    for t in terms.iter() {
        let value = reference_term(t, line, mode);
        if t.negate {
            if matches!(value, Some(_)) {
                return None;
            }
        } else {
            sum += value?;
        }
    }
    Some(sum)
}

pub(crate) fn reference_rank(terms: &[Term], lines: &[Str], mode: CaseMode) -> Vec<Ranked> {
    let mut rows: Vec<Ranked> = Vec::new();
    for index in 0..lines.len() as u64 {
        if let Some(score) = reference_total(terms, &lines[index as usize], mode) {
            rows.push(Ranked { index, score });
        }
    }
    rt::sure(rt::vec_::sort_by(
        &mut rows,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            let la = lines[a.index as usize].len() as u64;
            let lb = lines[b.index as usize].len() as u64;
            if a.score != b.score {
                Ok(b.score.cmp(&a.score))
            } else if la != lb {
                Ok(la.cmp(&lb))
            } else {
                Ok(a.index.cmp(&b.index))
            }
        },
    ));
    rows
}

pub(crate) fn same_rows(got: &[Ranked], expected: &[Ranked]) {
    assert_eq!(got.len() as u64, expected.len() as u64);
    for i in 0..expected.len() as u64 {
        assert_eq!(got[i as usize].index, expected[i as usize].index);
        assert_eq!(got[i as usize].score, expected[i as usize].score);
    }
}

pub(crate) fn check_ranking(
    m: &mut Matcher,
    query: &str,
    lines: &[Str],
    mode: QueryMode,
    limits: &[u64],
) {
    let expected = reference_rank(&parse_terms(query, mode), lines, m.mode);
    for &limit in limits.iter() {
        let n = if limit == 0 || limit > expected.len() as u64 {
            expected.len() as u64
        } else {
            limit
        };
        same_rows(
            &m.rank_lines(query, lines, limit, mode),
            &expected[..n as usize],
        );
    }
}

#[test]
fn negated_fuzzy_terms_filter_by_existence_without_allocating_dp_rows() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let query = rt::text(&[&"!'", &rt::text::repeat("a", 256)]);
        let lines = [
            rt::text::repeat("a", 4096),
            Str::lit("keep-me"),
            Str::lit("aaaa"),
        ];
        let ascii = m.rank_lines(&query, &lines, 0, QueryMode::Fuzzy);
        same_indices(&ascii, &[2, 1]);
        for &row in ascii.iter() {
            assert_eq!(row.score, 0);
        }
        let spread = rt::text::repeat("ax", 2048);
        same_indices(
            &m.rank_lines(&query, &[spread, Str::lit("keep")], 0, QueryMode::Fuzzy),
            &[1],
        );
        no_rows(&m);
        let mixed = ["xxÉyÉzz", "xxÉzz"];
        let unicode = m.rank_lines("!'éé", &mixed.map(Str::from), 0, QueryMode::Fuzzy);
        same_indices(&unicode, &[1]);
        assert_eq!(unicode[0].score, 0);
        same_rows(
            &m.rank_lines("!'éé !missing", &mixed.map(Str::from), 0, QueryMode::Exact),
            &unicode,
        );
        no_rows(&m);
        assert_eq!(m.u_nr.len() as u64, 0);
        assert_eq!(m.u_nf.len() as u64, 0);
        assert_eq!(m.u_nw.len() as u64, 0);
        bounded_hay(&m, 0);
        Ok(())
    });
}

#[test]
fn ranked_prefixes_agree_with_filter_score_and_sort_on_generated_corpora() {
    fn run(seed: u64) -> TestResult {
        let mut r = rt::rand::seeded(seed);
        let alphabet = [
            "a", "A", "é", "É", "s", "ſ", "k", "\u{212a}", "b", " ", "/", "_",
        ];
        let prefixes = ["", "'", "^", "!", "!^", "!'", "'"];
        for trial in 0u64..30 {
            let count = r.below(41);
            let mut lines: Vec<Str> = Vec::new();
            for _ in 0..count {
                let n = r.below(17);
                lines.push(sample_text(&mut r, &alphabet.map(Str::from), n));
            }
            let mut query = Str::new();
            for _ in 0..(trial % 5) {
                let prefix = prefixes[r.below(prefixes.len() as u64) as usize];
                let n = 1 + r.below(3);
                let body = rt::text::replace(
                    &sample_text(&mut r, &alphabet.map(Str::from), n),
                    " ",
                    "\\ ",
                );
                let close = if !prefix.contains("'") || r.below(2) != 0 {
                    ""
                } else {
                    "'"
                };
                let suffix = if r.below(3) == 0 { "$" } else { "" };
                query.push_str(&rt::text(&[&" ", &prefix, &body, &close, &suffix]));
            }
            for &mode in MODES.iter() {
                let mut m = Matcher::new(mode);
                for &qm in QUERY_MODES.iter() {
                    check_ranking(&mut m, &query, &lines, qm, &[0, 1, 2, 5, count, count + 3]);
                }
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn ties_use_length_then_input_order_and_term_permutations_preserve_sums() {
    rt::testing::check(|| {
        let lines = [
            "foo2", "foo", "foo1", "foo", "a foo", "xfoo", "foo bar", "bar foo",
        ];
        let mut m = Matcher::new(CaseMode::Smart);
        same_indices(
            &m.rank_lines("", &lines.map(Str::from), 0, QueryMode::Fuzzy),
            &[1, 3, 0, 2, 5, 4, 6, 7],
        );
        same_indices(
            &m.rank_lines(
                "",
                &[Str::lit("xx"), Str::lit("aa"), Str::lit("bb")],
                0,
                QueryMode::Exact,
            ),
            &[0, 1, 2],
        );
        same_indices(
            &m.rank_lines("foo", &lines.map(Str::from), 0, QueryMode::Fuzzy),
            &[1, 3, 0, 2, 6, 4, 7, 5],
        );
        same_indices(
            &m.rank_lines(
                "'foo' !^bar !bar$",
                &lines.map(Str::from),
                0,
                QueryMode::Fuzzy,
            ),
            &[1, 3, 4],
        );
        same_indices(
            &m.rank_lines("^foo !1 !bar$", &lines.map(Str::from), 0, QueryMode::Fuzzy),
            &[1, 3, 0],
        );
        for &q in ["", "foo", "'foo' !^bar !bar$", "fo !'br ^f", "^f fo !'br"].iter() {
            check_ranking(
                &mut m,
                q,
                &lines.map(Str::from),
                QueryMode::Fuzzy,
                &[0, 2, 5, 8, 9],
            );
        }
        let a = m.rank_lines("fo !'br ^f", &lines.map(Str::from), 0, QueryMode::Fuzzy);
        same_indices(&a, &[1, 3, 0, 2]);
        same_rows(
            &m.rank_lines("^f fo !'br", &lines.map(Str::from), 0, QueryMode::Fuzzy),
            &a,
        );
        Ok(())
    });
}

#[test]
fn counting_sort_and_heap_prefixes_preserve_every_index_across_score_and_length_ties() {
    rt::testing::check(|| {
        let paths = [
            Str::lit("a"),
            Str::lit("a_b"),
            Str::lit("ba"),
            Str::lit("ab"),
            Str::lit("Axxb"),
            Str::lit("app/src/abstract.ts"),
            Str::lit("lib/Alpha/beta/abstract.blood"),
            rt::text(&[&"src/", &rt::text::repeat("a", 42), &"/abstract.ts"]),
            rt::text(&[&"app/", &rt::text::repeat("dir/", 20), &"abstract.ts"]),
        ];
        let mut lines: Vec<Str> = Vec::new();
        for i in 0u64..160 {
            lines.push(paths[(i % paths.len() as u64) as usize].clone());
        }
        let mut m = Matcher::new(CaseMode::Smart);
        for &query in [
            "",
            "a",
            "ab",
            "abs",
            "abstract",
            "^app",
            "ts$",
            "'a",
            "'abstract",
            "!z",
        ]
        .iter()
        {
            check_ranking(
                &mut m,
                query,
                &lines,
                QueryMode::Fuzzy,
                &[0, 1, 3, 10, 40, 100],
            );
        }
        lines.truncate(70);
        let indices: [u64; 3] = [7, 18, 59];
        for &i in indices.iter() {
            lines[i as usize] = rt::text(&[&"a", &rt::text::repeat("x", 1099)]);
        }
        assert_eq!(lines[7].len() as u64, 1100);
        let all = m.rank_lines("a", &lines, 0, QueryMode::Fuzzy);
        assert_eq!(all.len() as u64, 70);
        same_rows(&m.rank_lines("a", &lines, 69, QueryMode::Fuzzy), &all[..69]);
        check_ranking(&mut m, "a", &lines, QueryMode::Fuzzy, &[0, 69, 70]);
        Ok(())
    });
}

#[test]
fn minimum_lengths_reject_short_lines_but_admit_shrinking_unicode_folds() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let n = rt::text::repeat("k", 1024);
        let short = rt::text::repeat("k", 1023);
        let lines = [
            short.clone(),
            rt::text(&[&"é", &rt::text::repeat("k", 1021)]),
            rt::text(&[&"é", &rt::text::repeat("k", 1022)]),
            n.clone(),
        ];
        same_indices(
            &m.rank_lines(&rt::text(&[&"^", &n]), &lines, 0, QueryMode::Fuzzy),
            &[3],
        );
        same_indices(
            &m.rank_lines(&rt::text(&[&"!^", &n]), &lines, 0, QueryMode::Fuzzy),
            &[0, 1, 2],
        );
        assert_eq!(m.q_lps.len() as u64, 0);
        assert_eq!(m.q_nf.len() as u64, 0);
        no_rows(&m);
        for q in [rt::text(&[&"^", &n]), rt::text(&[&"!^", &n])].iter() {
            let terms = parse_terms(q, QueryMode::Fuzzy);
            let mut tp = make_term_prep(terms[0].text.as_bytes(), true);
            tp.trim = edge_trim_of(terms[0].kind, terms[0].text.as_bytes());
            assert!(tp.is_ascii);
            assert!(tp.need_hay_ascii);
            let mut preps: Vec<TermPrep> = vec![tp];
            let score = rank_one(&mut m, &terms, &[0], &mut preps, lines[1].as_bytes());
            if terms[0].negate {
                assert!(matches!(score, Some(0)));
            } else {
                assert!(matches!(score, None));
            }
            assert_eq!(m.q_lps.len() as u64, 0);
            assert_eq!(m.q_nf.len() as u64, 0);
        }
        assert_eq!(
            m.rank_lines("^kk", &[Str::lit("\u{212a}")], 0, QueryMode::Fuzzy)
                .len() as u64,
            0
        );
        let unicode = rt::text::repeat("é", 8192);
        let mut hay: Vec<Str> = vec![Str::lit("É"); 200];
        hay.push(rt::text::repeat("É", 8192));
        same_indices(
            &m.rank_lines(&rt::text(&[&unicode, &"$"]), &hay, 0, QueryMode::Fuzzy),
            &[200],
        );
        let kelvin = rt::text::repeat("\u{212a}", 5);
        let tp = make_term_prep(kelvin.as_bytes(), true);
        assert_eq!(folded_min_len(tp, 0), 0);
        assert_eq!(
            folded_min_len(make_term_prep(kelvin.as_bytes(), false), 15),
            15
        );
        assert_eq!(folded_min_len(tp, 15), 5);
        assert_eq!(folded_min_len(tp, 16), 6);
        assert_eq!(folded_min_len(tp, 17), 6);
        assert_eq!(
            folded_min_len(make_term_prep(n.as_bytes(), true), 1024),
            1024
        );
        let rows = ["kkkk", "kkkkk", "\u{212a}kkkk"];
        assert_eq!(
            m.rank_lines(
                &rt::text(&[&"^", &kelvin, &"$"]),
                &rows.map(Str::from),
                0,
                QueryMode::Fuzzy
            )
            .len() as u64,
            0
        );
        let mut folded = Matcher::new(CaseMode::Insensitive);
        let suffix = "\u{212a}\u{212a}\u{212a}$";
        same_indices(
            &folded.rank_lines(
                suffix,
                &[Str::lit("kk"), Str::lit("kkk"), Str::lit("xxkkk")],
                0,
                QueryMode::Fuzzy,
            ),
            &[1, 2],
        );
        same_indices(
            &folded.rank_lines(
                &rt::text(&[&"^", &kelvin, &"$"]),
                &rows.map(Str::from),
                0,
                QueryMode::Fuzzy,
            ),
            &[2, 1],
        );
        same_indices(
            &folded.rank_lines(
                &rt::text(&[&"^", &kelvin, &"$ !x"]),
                &rows.map(Str::from),
                0,
                QueryMode::Fuzzy,
            ),
            &[2, 1],
        );
        Ok(())
    });
}

#[test]
fn edge_only_ascii_checks_leave_later_folded_terms_free_to_inspect_the_whole_line() {
    rt::testing::check(|| {
        let mut m = Matcher::new(CaseMode::Smart);
        let best = m.rank_lines(
            "src",
            &[Str::lit("/src"), Str::lit("ſrc_pad")],
            1,
            QueryMode::Fuzzy,
        );
        same_rows(
            &best,
            &[Ranked {
                index: 1,
                score: 87,
            }],
        );
        let top = m.rank_lines(
            "k",
            &[Str::lit("/k"), Str::lit("\u{212a}")],
            1,
            QueryMode::Fuzzy,
        );
        same_rows(
            &top,
            &[Ranked {
                index: 1,
                score: 31,
            }],
        );
        let widths: [u64; 2] = [20, 40];
        for &width in widths.iter() {
            let pad = rt::text::repeat("x", width - 4);
            let pair = [rt::text(&[&pad, &"abſs"]), rt::text(&[&pad, &"ſsab"])];
            check_ranking(&mut m, "abss", &pair, QueryMode::Fuzzy, &[0, 1]);
            let rows = [
                rt::text(&[&pad, &"/teſt"]),
                rt::text(&[&pad, &"/foo\u{212a}"]),
                rt::text(&[&pad, &"\u{212a}a"]),
                rt::text(&[&pad, &"\u{212a}ſ"]),
                rt::text(&[&pad, &"é"]),
                rt::text(&[&"ſ", &pad]),
                rt::text(&[&pad, &"ſ"]),
                rt::text(&[&pad, &"téEt"]),
                rt::text(&[&pad, &"foOk"]),
                Str::lit("\u{212a}"),
                Str::lit("ſ"),
                rt::text(&[&pad, &"_é_test"]),
                rt::text(&[&pad, &"/étest"]),
            ];
            for &q in [
                "'test", "'test'", "'fook", "k$", "s$", "ka$", "ks$", "^s", "^k$",
            ]
            .iter()
            {
                check_ranking(&mut m, q, &rows, QueryMode::Fuzzy, &[0, 1]);
                let term = parse_terms(q, QueryMode::Fuzzy);
                for row in rows.iter() {
                    check_anchors(term[0].text.as_bytes(), row.as_bytes(), CaseMode::Smart);
                }
            }
        }
        let pad = rt::text::repeat("z", 4096);
        let lines = [
            rt::text(&[&"ſrc", &pad]),
            rt::text(&[&pad, &"ſrc"]),
            rt::text(&[&"src", &pad, &"/\u{212a}"]),
            Str::lit("ſrc"),
            rt::text(&[&"\u{212a}", &pad]),
            rt::text(&[&"src", &pad, &"ſ"]),
        ];
        same_indices(
            &m.rank_lines("^src", &lines, 0, QueryMode::Fuzzy),
            &[5, 2, 3, 0],
        );
        same_indices(&m.rank_lines("src$", &lines, 0, QueryMode::Fuzzy), &[3, 1]);
        same_indices(&m.rank_lines("^src$", &lines, 0, QueryMode::Fuzzy), &[3]);
        same_indices(
            &m.rank_lines("^src z", &lines, 0, QueryMode::Fuzzy),
            &[5, 2, 0],
        );
        same_indices(&m.rank_lines("^src k", &lines, 0, QueryMode::Fuzzy), &[2]);
        same_indices(&m.rank_lines("^src ss", &lines, 0, QueryMode::Fuzzy), &[5]);
        same_indices(
            &m.rank_lines(
                "src$ k",
                &[
                    rt::text(&[&"\u{212a}/", &pad, &"src"]),
                    rt::text(&[&"z/", &pad, &"src"]),
                ],
                0,
                QueryMode::Fuzzy,
            ),
            &[0],
        );
        same_indices(
            &m.rank_lines(
                "src$ ss",
                &[
                    rt::text(&[&"ſ", &pad, &"src"]),
                    rt::text(&[&"z", &pad, &"src"]),
                ],
                0,
                QueryMode::Fuzzy,
            ),
            &[0],
        );
        same_indices(&m.rank_lines("^k", &lines, 0, QueryMode::Fuzzy), &[4]);
        for line in lines.iter() {
            check_anchors(b"src", line.as_bytes(), CaseMode::Smart);
            check_anchors(b"k", line.as_bytes(), CaseMode::Smart);
        }
        Ok(())
    });
}

#[test]
fn tier_order_is_stable_within_five_groups_even_for_twenty_thousand_terms() {
    rt::testing::check(|| {
        let empty = parse_terms("", QueryMode::Fuzzy);
        assert_eq!(term_order_by_tier(&empty).len() as u64, 0);
        let q = "a !'b !c 'd ^e f !'g !^h 'i' j$ 'k ^l$";
        let order = term_order_by_tier(&parse_terms(q, QueryMode::Fuzzy));
        same_positions(&order, &[4, 9, 11, 3, 8, 10, 2, 7, 1, 6, 0, 5]);
        let many = rt::text(&[
            &rt::text::repeat("a ", 10000),
            &rt::text::repeat("^b ", 10000),
        ]);
        let terms = parse_terms(&many, QueryMode::Fuzzy);
        assert_eq!(terms.len() as u64, 20000);
        let permutation = term_order_by_tier(&terms);
        assert_eq!(permutation.len() as u64, 20000);
        for i in 0u64..10000 {
            assert_eq!(permutation[i as usize], i + 10000);
            assert_eq!(permutation[(i + 10000) as usize], i);
        }
        let mut m = Matcher::new(CaseMode::Smart);
        assert_eq!(
            m.rank_lines(&many, &[], 0, QueryMode::Fuzzy).len() as u64,
            0
        );
        assert_eq!(
            m.rank_lines(&many, &[Str::lit("ab")], 0, QueryMode::Fuzzy)
                .len() as u64,
            0
        );
        let rows = m.rank_lines(&many, &[Str::lit("ba")], 0, QueryMode::Fuzzy);
        same_indices(&rows, &[0]);
        assert_eq!(rows[0].score, 800000);
        Ok(())
    });
}

#[test]
fn edge_anchors_trim_unicode_whitespace_while_ties_use_original_byte_lengths() {
    rt::testing::check(|| {
        // #3051
        let mut m = Matcher::new(CaseMode::Smart);
        let fruit = ["  apple", "apple ", "pear apple", "apple pie", " pear "];
        for &q in [
            "^apple", "apple$", "^apple$", "!^apple", "!apple$", "!^apple$",
        ]
        .iter()
        {
            check_ranking(&mut m, q, &fruit.map(Str::from), QueryMode::Fuzzy, &[0, 2]);
        }
        let tied = ["\u{3000}apple", " apple", "apple"];
        let sorted = m.rank_lines("^apple", &tied.map(Str::from), 0, QueryMode::Fuzzy);
        same_indices(&sorted, &[2, 1, 0]);
        for &row in sorted.iter() {
            assert_eq!(row.score, 176);
        }
        let pads = [
            " ", "\t", "\x0b", "\x0c", "\r", "\n", "\u{00a0}", "\u{2003}", "\u{3000}", "\u{001c}",
            "\u{feff}",
        ];
        for i in 0..pads.len() as u64 {
            let pad = pads[i as usize];
            let padded = [rt::text(&[&pad, &"x", &pad])];
            let rows = m.rank_lines("^x$", &padded, 0, QueryMode::Fuzzy);
            if i < 9 {
                same_indices(&rows, &[0]);
                assert_eq!(rows[0].score, 64);
            } else {
                assert_eq!(rows.len() as u64, 0);
                assert_eq!(
                    m.rank_lines("^x", &[rt::text(&[&pad, &"x"])], 0, QueryMode::Fuzzy)
                        .len() as u64,
                    0
                );
                assert_eq!(
                    m.rank_lines("x$", &[rt::text(&[&"x", &pad])], 0, QueryMode::Fuzzy)
                        .len() as u64,
                    0
                );
            }
        }
        let blanks = ["", " ", "\t", "\u{3000}"];
        assert_eq!(
            m.rank_lines("^x$", &blanks.map(Str::from), 0, QueryMode::Fuzzy)
                .len() as u64,
            0
        );
        same_indices(
            &m.rank_lines("!^x$", &blanks.map(Str::from), 0, QueryMode::Fuzzy),
            &[0, 1, 2, 3],
        );
        for &q in ["^x", "x$"].iter() {
            assert_eq!(
                m.rank_lines(q, &blanks.map(Str::from), 0, QueryMode::Fuzzy)
                    .len() as u64,
                0
            );
            same_indices(
                &m.rank_lines(
                    &rt::text(&[&"!", &q]),
                    &blanks.map(Str::from),
                    0,
                    QueryMode::Fuzzy,
                ),
                &[0, 1, 2, 3],
            );
        }
        same_indices(
            &m.rank_lines(
                "^\\ $",
                &[Str::new(), Str::lit(" "), Str::lit("  "), Str::lit("\t")],
                0,
                QueryMode::Fuzzy,
            ),
            &[1],
        );
        let ws = "\u{00a0}";
        let left = [
            rt::text(&[&ws, &"foo"]),
            rt::text(&[&" ", &ws, &"foo"]),
            rt::text(&[&ws, &"foo "]),
        ];
        let right = [
            rt::text(&[&"foo", &ws]),
            rt::text(&[&"foo", &ws, &" "]),
            rt::text(&[&" foo", &ws]),
        ];
        for q in [
            rt::text(&[&"^", &ws, &"foo"]),
            rt::text(&[&"^", &ws, &"foo$"]),
        ]
        .iter()
        {
            same_indices(&m.rank_lines(q, &left, 0, QueryMode::Fuzzy), &[0, 2]);
        }
        for q in [
            rt::text(&[&"foo", &ws, &"$"]),
            rt::text(&[&"^foo", &ws, &"$"]),
        ]
        .iter()
        {
            same_indices(&m.rank_lines(q, &right, 0, QueryMode::Fuzzy), &[0, 2]);
        }
        let both = [
            rt::text(&[&ws, &"src", &ws]),
            rt::text(&[&ws, &"ſrc", &ws]),
            Str::lit("x"),
        ];
        same_indices(
            &m.rank_lines("^src$ s", &both, 0, QueryMode::Fuzzy),
            &[0, 1],
        );
        let excluded = [
            rt::text(&[&ws, &"sxx", &ws]),
            rt::text(&[&ws, &"ſa", &ws]),
            Str::lit("abc"),
        ];
        same_indices(
            &m.rank_lines("!^sxx$ s", &excluded, 0, QueryMode::Fuzzy),
            &[1],
        );
        let spaces = ["foo", " foo", "foo ", " foo ", "  foo  "];
        same_indices(
            &m.rank_lines("^\\ foo$", &spaces.map(Str::from), 0, QueryMode::Fuzzy),
            &[1, 3],
        );
        same_indices(
            &m.rank_lines("^foo\\ $", &spaces.map(Str::from), 0, QueryMode::Fuzzy),
            &[2, 3],
        );
        same_indices(
            &m.rank_lines("^\\ foo\\ $", &spaces.map(Str::from), 0, QueryMode::Fuzzy),
            &[3],
        );
        let code = [
            "\u{00a0}src/É.ts\u{3000}",
            "src/é.ts",
            "src/é.js",
            "src/x.ts",
            "src/é.tmp.ts",
        ];
        check_ranking(
            &mut m,
            "^src é ts$ !tmp",
            &code.map(Str::from),
            QueryMode::Fuzzy,
            &[0, 1],
        );
        assert!(matches!(
            whitespace_width_before(b"foo\xc2\xa0", 0, 4),
            None
        ));
        let extra = *b"foo\xc2\xa0\x80";
        assert!(trim_anchor_line(&extra, EdgeTrim::Right) == &extra);
        assert!(trim_anchor_line(b" \xc2\xa0foo\xc2\xa0 ", EdgeTrim::Both) == b"foo");
        assert!(trim_anchor_line(b" foo ", EdgeTrim::Keep) == b" foo ");
        assert!(trim_anchor_line(b" \xfffoo", EdgeTrim::Left) == b"\xfffoo");
        assert!(trim_anchor_line(b"foo\xff ", EdgeTrim::Right) == b"foo\xff");
        let stray = *b"\x80\xc2\xa0foo";
        assert!(trim_anchor_line(&stray, EdgeTrim::Left) == &stray);
        let invalid: [u8; 8] = [32, 255, 32, 120, 32, 0xe2, 0x80, 32];
        let trimmed = trim_anchor_line(&invalid, EdgeTrim::Both);
        assert_eq!(trimmed.len() as u64, 6);
        assert_eq!(trimmed[0], 255);
        assert_eq!(trimmed[5], 0x80);
        assert!(matches!(whitespace_width_at(&invalid, 1, 8), None));
        assert!(matches!(whitespace_width_before(&invalid, 0, 7), None));
        assert!(matches!(
            whitespace_width_at("\u{3000}".as_bytes(), 0, 2),
            None
        ));
        assert!(matches!(
            whitespace_width_at("\u{3000}".as_bytes(), 0, 3),
            Some(3)
        ));
        assert!(matches!(
            whitespace_width_before("\u{3000}".as_bytes(), 1, 3),
            None
        ));
        assert!(matches!(
            whitespace_width_before("\u{3000}".as_bytes(), 0, 3),
            Some(3)
        ));
        Ok(())
    });
}

#[test]
fn single_term_ranking_agrees_with_rank_one_while_direct_anchors_keep_padding() {
    rt::testing::check(|| {
        // #3051
        let lines = ["", "   ", "  src  ", "\u{00a0}ſrc\t", "src", " src", "src "];
        let queries = [
            "^src", "src$", "^src$", "^\\ src", "src\\ $", "^\\ src$", "^src\\ $", "^s", "c$",
            "'src", "'src'", "src", "!^src$",
        ];
        let mut m = Matcher::new(CaseMode::Smart);
        for &q in queries.iter() {
            let terms = parse_terms(q, QueryMode::Fuzzy);
            assert_eq!(terms.len() as u64, 1);
            let t = &terms[0];
            let mut tp = make_term_prep(
                t.text.as_bytes(),
                matches!(fold_of(CaseMode::Smart, t.text.as_bytes()), CaseFold::Fold),
            );
            tp.trim = edge_trim_of(t.kind, t.text.as_bytes());
            let mut preps: Vec<TermPrep> = vec![tp];
            for &line in lines.iter() {
                let score = rank_one(&mut m, &terms, &[0], &mut preps, line.as_bytes());
                same_score(score, reference_total(&terms, line, CaseMode::Smart));
            }
            check_ranking(&mut m, q, &lines.map(Str::from), QueryMode::Fuzzy, &[0, 2]);
        }
        let slot = AnchorSlot::new(b"foo", CaseFold::Fold);
        for &a in [Anchor::Prefix, Anchor::Suffix, Anchor::Whole].iter() {
            let line = if matches!(a, Anchor::Prefix) {
                " foo"
            } else if matches!(a, Anchor::Suffix) {
                "foo "
            } else {
                " foo "
            };
            assert!(matches!(m.anchored_span(&slot, line.as_bytes(), a), None));
            assert!(matches!(m.anchored_score(&slot, line.as_bytes(), a), None));
            assert!(matches!(anchored("foo", line, CaseMode::Smart, a), None));
        }
        Ok(())
    });
}
