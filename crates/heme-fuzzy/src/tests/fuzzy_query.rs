//! `pkg/fuzzy/fuzzy_query_tests.blood`.
#[allow(unused_imports)]
use crate::tests_fuzzy::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_anchor::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_match::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_rank::*;
#[allow(unused_imports)]
use crate::tests_fuzzy_score::*;
use crate::*;

pub(crate) const QUERY_MODES: [QueryMode; 2] = [QueryMode::Fuzzy, QueryMode::Exact];

pub(crate) fn kind_name(k: TermKind) -> Str {
    match k {
        TermKind::Exact => Str::lit("exact"),
        TermKind::Fuzzy => Str::lit("fuzzy"),
        TermKind::Boundary => Str::lit("boundary"),
        TermKind::Prefix => Str::lit("prefix"),
        TermKind::Suffix => Str::lit("suffix"),
        TermKind::Whole => Str::lit("whole"),
    }
}

pub(crate) fn same_terms(got: &[Term], want: &[Term]) {
    assert_eq!(got.len() as u64, want.len() as u64);
    for i in 0..want.len() as u64 {
        assert_eq!(
            &*kind_name(got[i as usize].kind),
            &*kind_name(want[i as usize].kind)
        );
        assert!(got[i as usize].negate == want[i as usize].negate);
        assert_eq!(&*got[i as usize].text, &*want[i as usize].text);
    }
}

/// Look behind each separator to decide whether it belongs to the current token.
pub(crate) fn token_model(query: &str, at: u64) -> Option<QueryToken> {
    if at >= query.len() as u64 || !rt::text::is_char_boundary(query, at) {
        return None;
    }
    let mut start = at;
    while start < query.len() as u64 {
        if !rt::text::is_ascii_space(query.as_bytes()[start as usize]) {
            break;
        }
        start += 1;
    }
    if start == query.len() as u64 {
        return None;
    }
    let mut end = start + 1;
    while end < query.len() as u64 {
        let b = query.as_bytes()[end as usize];
        if rt::text::is_ascii_space(b) {
            if b != b' ' || query.as_bytes()[(end - 1) as usize] != b'\\' {
                break;
            }
        }
        end += 1;
    }
    let has_escape = query[start as usize..end as usize].contains("\\ ");
    Some(QueryToken {
        start,
        end,
        has_escape,
    })
}

pub(crate) fn check_stream(query: &str, mode: QueryMode) {
    for at in 0..(query.len() as u64 + 2) {
        let next = next_query_token(query, at);
        if let Some(expected) = token_model(query, at) {
            let Some(token) = next else {
                panic!("pattern assertion failed")
            };
            assert!(token == expected);
            assert!(token.start >= at);
            assert!(token.start < token.end);
            assert!(token.end <= query.len() as u64);
            assert!(rt::text::is_char_boundary(query, token.start));
            assert!(rt::text::is_char_boundary(query, token.end));
        } else {
            assert!(matches!(next, None));
        }
    }
    let mut at: u64 = 0;
    let mut terms: Vec<Term> = Vec::new();
    while let Some(tok) = next_query_token(query, at) {
        assert!(tok.end > at);
        if let Some(t) = parse_query_token(query, tok, mode) {
            terms.push(t);
        }
        at = tok.end;
    }
    same_terms(&terms, &parse_terms(query, mode));
}

pub(crate) fn term_wire(t: &Term, mode: QueryMode) -> Str {
    let body = rt::text::replace(&t.text, " ", "\\ ");
    let prefix = if t.negate { "!" } else { "" };
    let exact = t.negate || matches!(mode, QueryMode::Exact);
    let word = match t.kind {
        TermKind::Boundary => rt::text(&[&"'", &body, &"'"]),
        TermKind::Whole => rt::text(&[&"^", &body, &"$"]),
        TermKind::Prefix => rt::text(&[&"^", &body]),
        TermKind::Suffix => rt::text(&[&body, &"$"]),
        TermKind::Exact => {
            if exact {
                body.clone()
            } else {
                rt::text(&[&"'", &body])
            }
        }
        TermKind::Fuzzy => {
            if exact {
                rt::text(&[&"'", &body])
            } else {
                body.clone()
            }
        }
    };
    rt::text(&[&prefix, &word])
}

#[test]
fn token_streams_agree_at_every_offset_and_marked_words_round_trip() {
    fn run(seed: u64) -> TestResult {
        let mut rng = rt::rand::seeded(seed);
        let symbols = [
            "!", "^", "'", "$", "\\", " ", "\t", "\n", "|", "é", "€", "🦀", "a",
        ];
        let kinds: [TermKind; 6] = [
            TermKind::Prefix,
            TermKind::Suffix,
            TermKind::Exact,
            TermKind::Whole,
            TermKind::Boundary,
            TermKind::Fuzzy,
        ];
        let safe = ["é", "a", " ", " ", "|", "€", "🦀", "z", "\\"];
        for n in 0u64..21 {
            let query = sample_text(&mut rng, &symbols.map(Str::from), n);
            for &mode in QUERY_MODES.iter() {
                check_stream(&query, mode);
                let mut terms: Vec<Term> = Vec::new();
                let mut wire = Str::new();
                let count = rng.below(6);
                for i in 0..count {
                    let length = 1 + rng.below(7);
                    let text = sample_text(&mut rng, &safe.map(Str::from), length);
                    let kind = kinds[rng.below(6) as usize];
                    let t = Term {
                        text,
                        kind,
                        negate: rng.below(2) == 1,
                    };
                    if i > 0 {
                        wire.push_str(if i % 2 == 0 || wire.ends_with("\\") {
                            "\t"
                        } else {
                            " "
                        });
                    }
                    wire.push_str(&term_wire(&t, mode));
                    terms.push(t);
                }
                same_terms(&parse_terms(&wire, mode), &terms);
            }
        }
        Ok(())
    }
    rt::testing::check(|| (0..8).try_for_each(run));
}

pub(crate) fn token_span(q: &str, at: u64, lo: u64, hi: u64) {
    let Some(tok) = next_query_token(q, at) else {
        panic!("pattern assertion failed")
    };
    assert_eq!(tok.start, lo);
    assert_eq!(tok.end, hi);
    assert!(tok.has_escape == q[lo as usize..hi as usize].contains("\\ "));
}

#[test]
fn tokens_stop_at_separators_and_reject_invalid_byte_offsets() {
    rt::testing::check(|| {
        assert!(matches!(next_query_token("", 0), None));
        assert!(matches!(next_query_token(" \t\n\r\x0c", 0), None));
        assert!(matches!(next_query_token("abc", u64::MAX), None));
        assert!(matches!(next_query_token("é", 2), None));
        assert!(matches!(next_query_token("é foo", 1), None));
        assert!(matches!(next_query_token("€", 1), None));
        token_span("\\", 0, 0, 1);
        assert!(matches!(next_query_token("abc", 9), None));
        assert!(matches!(next_query_token("abc", 3), None));
        assert!(matches!(next_query_token("é", 1), None));
        assert!(matches!(next_query_token("€", 2), None));
        assert!(matches!(next_query_token("🦀", 3), None));
        token_span("abc", 1, 1, 3);
        token_span("  é  €", 1, 2, 4);
        token_span("  é  €", 4, 6, 9);
        token_span("🦀 a", 0, 0, 4);
        token_span("foo\\", 0, 0, 4);
        token_span("foo\\tbar", 0, 0, 8);
        token_span("foo\\ bar", 0, 0, 8);
        token_span("foo\\\\ bar", 0, 0, 9);
        token_span("  \\   ", 0, 2, 4);
        token_span("a\\\tb", 0, 0, 2);
        let zero = QueryToken {
            start: 0,
            end: 0,
            has_escape: false,
        };
        let head = QueryToken {
            start: 0,
            end: 1,
            has_escape: false,
        };
        let tail = QueryToken {
            start: 1,
            end: 2,
            has_escape: true,
        };
        assert!(matches!(
            parse_query_token("ab", zero, QueryMode::Fuzzy),
            None
        ));
        assert!(matches!(
            parse_query_token("^", head, QueryMode::Fuzzy),
            None
        ));
        assert!(matches!(
            parse_query_token("é", head, QueryMode::Exact),
            None
        ));
        assert!(matches!(
            parse_query_token("é", tail, QueryMode::Fuzzy),
            None
        ));
        let invalid: [[u64; 2]; 4] = [[0, 3], [0, u64::MAX], [2, 1], [2, 2]];
        for &range in invalid.iter() {
            let tok = QueryToken {
                start: range[0],
                end: range[1],
                has_escape: true,
            };
            assert!(matches!(
                parse_query_token("ab", tok, QueryMode::Fuzzy),
                None
            ));
        }
        for &escape in [false, true].iter() {
            let tok = QueryToken {
                start: 0,
                end: 1,
                has_escape: escape,
            };
            let Some(t) = inline_token("\\", tok) else {
                panic!("pattern assertion failed")
            };
            assert_eq!(&*t.text, "\\");
        }
        let cut = QueryToken {
            start: 0,
            end: 2,
            has_escape: true,
        };
        let Some(prefix) = inline_token("a\\ b", cut) else {
            panic!("pattern assertion failed")
        };
        assert_eq!(&*prefix.text, "a\\");
        Ok(())
    });
}

pub(crate) fn positive(kind: TermKind, text: Str) -> Term {
    Term {
        kind,
        negate: false,
        text,
    }
}

pub(crate) fn negative(kind: TermKind, text: Str) -> Term {
    Term {
        kind,
        negate: true,
        text,
    }
}

#[test]
fn negation_and_quoting_select_fzf_term_kinds_in_both_query_modes() {
    rt::testing::check(|| {
        for &mode in QUERY_MODES.iter() {
            let bare: TermKind = if matches!(mode, QueryMode::Exact) {
                TermKind::Exact
            } else {
                TermKind::Fuzzy
            };
            let quote: TermKind = if matches!(mode, QueryMode::Exact) {
                TermKind::Fuzzy
            } else {
                TermKind::Exact
            };
            let q = "foo !bar !!bar ^pre end$ ^all$ !^one$ !^p !s$ $ !$";
            same_terms(
                &parse_terms(q, mode),
                &[
                    positive(bare, Str::lit("foo")),
                    negative(TermKind::Exact, Str::lit("bar")),
                    negative(TermKind::Exact, Str::lit("!bar")),
                    positive(TermKind::Prefix, Str::lit("pre")),
                    positive(TermKind::Suffix, Str::lit("end")),
                    positive(TermKind::Whole, Str::lit("all")),
                    negative(TermKind::Whole, Str::lit("one")),
                    negative(TermKind::Prefix, Str::lit("p")),
                    negative(TermKind::Suffix, Str::lit("s")),
                    positive(bare, Str::lit("$")),
                    negative(TermKind::Exact, Str::lit("$")),
                ],
            );
            let quoted = "'foo 'foo$ 'foo' 'foo'$ !'foo !'foo$ !'foo' !'foo'$ '' ''$ '^x ^'y";
            same_terms(
                &parse_terms(quoted, mode),
                &[
                    positive(quote, Str::lit("foo")),
                    positive(quote, Str::lit("foo")),
                    positive(TermKind::Boundary, Str::lit("foo")),
                    positive(TermKind::Boundary, Str::lit("foo")),
                    negative(TermKind::Fuzzy, Str::lit("foo")),
                    negative(TermKind::Fuzzy, Str::lit("foo")),
                    negative(TermKind::Boundary, Str::lit("foo")),
                    negative(TermKind::Boundary, Str::lit("foo")),
                    positive(quote, Str::lit("'")),
                    positive(quote, Str::lit("'")),
                    positive(quote, Str::lit("^x")),
                    positive(TermKind::Prefix, Str::lit("'y")),
                ],
            );
            let single = "''' !''' '''$ !'' !''$ 'a' 'a'$ 'é' '$' '!'";
            let pairs = rt::text(&[&single, &" 'foo$' '^foo$' ''foo'' 'foo'' ^'foo'$"]);
            same_terms(
                &parse_terms(&pairs, mode),
                &[
                    positive(TermKind::Boundary, Str::lit("'")),
                    negative(TermKind::Boundary, Str::lit("'")),
                    positive(TermKind::Boundary, Str::lit("'")),
                    negative(TermKind::Fuzzy, Str::lit("'")),
                    negative(TermKind::Fuzzy, Str::lit("'")),
                    positive(TermKind::Boundary, Str::lit("a")),
                    positive(TermKind::Boundary, Str::lit("a")),
                    positive(TermKind::Boundary, Str::lit("é")),
                    positive(TermKind::Boundary, Str::lit("$")),
                    positive(TermKind::Boundary, Str::lit("!")),
                    positive(TermKind::Boundary, Str::lit("foo$")),
                    positive(TermKind::Boundary, Str::lit("^foo$")),
                    positive(TermKind::Boundary, Str::lit("'foo'")),
                    positive(TermKind::Boundary, Str::lit("foo'")),
                    positive(TermKind::Whole, Str::lit("'foo'")),
                ],
            );
            assert_eq!(
                parse_terms("! ^ ' !^ !' ^$ !^$ '$ !'$", mode).len() as u64,
                0
            );
        }
        Ok(())
    });
}

#[test]
fn only_backslash_space_decodes_and_a_pipe_stays_literal() {
    rt::testing::check(|| {
        for &mode in QUERY_MODES.iter() {
            let k: TermKind = if matches!(mode, QueryMode::Fuzzy) {
                TermKind::Fuzzy
            } else {
                TermKind::Exact
            };
            let q = "foo\\ bar foo\\\\ bar foo\\tbar foo\tbar x\\\ty end\\";
            same_terms(
                &parse_terms(q, mode),
                &[
                    positive(k, Str::lit("foo bar")),
                    positive(k, Str::lit("foo\\ bar")),
                    positive(k, Str::lit("foo\\tbar")),
                    positive(k, Str::lit("foo")),
                    positive(k, Str::lit("bar")),
                    positive(k, Str::lit("x\\")),
                    positive(k, Str::lit("y")),
                    positive(k, Str::lit("end\\")),
                ],
            );
            same_terms(
                &parse_terms("a \\| b a |\\ b", mode),
                &[
                    positive(k, Str::lit("a")),
                    positive(k, Str::lit("\\|")),
                    positive(k, Str::lit("b")),
                    positive(k, Str::lit("a")),
                    positive(k, Str::lit("| b")),
                ],
            );
            let runs = "foo\\\\\\ bar foo\\  bar foo\\ \\ bar";
            let escapes = rt::text(&[&runs, &" \\ foo foo\\  \\  '\\  '\\ ' ^\\ $ !\\ "]);
            same_terms(
                &parse_terms(&escapes, mode),
                &[
                    positive(k, Str::lit("foo\\\\ bar")),
                    positive(k, Str::lit("foo ")),
                    positive(k, Str::lit("bar")),
                    positive(k, Str::lit("foo  bar")),
                    positive(k, Str::lit(" foo")),
                    positive(k, Str::lit("foo ")),
                    positive(k, Str::lit(" ")),
                    positive(
                        if matches!(mode, QueryMode::Fuzzy) {
                            TermKind::Exact
                        } else {
                            TermKind::Fuzzy
                        },
                        Str::lit(" "),
                    ),
                    positive(TermKind::Boundary, Str::lit(" ")),
                    positive(TermKind::Whole, Str::lit(" ")),
                    negative(TermKind::Exact, Str::lit(" ")),
                ],
            );
            let lines = [
                "foo bar",
                "foo\\ bar",
                "| b",
                "$",
                "'",
                "foo",
                "foobar",
                "f_o_o",
            ];
            let mut m = Matcher::new(CaseMode::Smart);
            same_indices(
                &m.rank_lines("^foo\\ bar$", &lines.map(Str::from), 0, mode),
                &[0],
            );
            same_indices(
                &m.rank_lines("^foo\\\\ bar$", &lines.map(Str::from), 0, mode),
                &[1],
            );
            same_indices(&m.rank_lines("|\\ b", &lines.map(Str::from), 0, mode), &[2]);
            same_indices(&m.rank_lines("$", &lines.map(Str::from), 0, mode), &[3]);
            same_indices(&m.rank_lines("''", &lines.map(Str::from), 0, mode), &[4]);
            same_indices(
                &m.rank_lines("'foo' !bar", &lines.map(Str::from), 0, mode),
                &[5],
            );
            same_indices(
                &m.rank_lines("^f !foo", &lines.map(Str::from), 0, mode),
                &[7],
            );
            same_indices(
                &m.rank_lines("^f !'foo", &lines.map(Str::from), 0, mode),
                &[],
            );
            same_rows(
                &m.rank_lines("'", &lines.map(Str::from), 0, mode),
                &m.rank_lines("", &lines.map(Str::from), 0, mode),
            );
            let quoted = m.rank_lines("'foo", &lines.map(Str::from), 0, mode);
            if matches!(mode, QueryMode::Exact) {
                same_indices(&quoted, &[5, 6, 0, 1, 7]);
            } else {
                same_indices(&quoted, &[5, 6, 0, 1]);
            }
        }
        Ok(())
    });
}

pub(crate) fn inline_token(query: &str, tok: QueryToken) -> Option<Term> {
    let _budget = AllocBudget::new(0);
    parse_query_token(query, tok, QueryMode::Fuzzy)
}

pub(crate) fn heap_token(query: &str, tok: QueryToken, mode: QueryMode) -> Option<Term> {
    let _budget = AllocBudget::new(1);
    parse_query_token(query, tok, mode)
}

pub(crate) fn check_decode(raw: &str, expected: &Term) {
    let Some(tok) = next_query_token(raw, 0) else {
        panic!("pattern assertion failed")
    };
    assert_eq!(tok.end, raw.len() as u64);
    let before = heap_allocs();
    let result = if expected.text.len() <= 23 {
        inline_token(raw, tok)
    } else {
        heap_token(raw, tok, QueryMode::Fuzzy)
    };
    let used = heap_allocs() - before;
    if expected.text.len() <= 23 {
        assert_eq!(used, 0);
    } else {
        assert_eq!(used, 1);
    }
    let Some(term) = &result else {
        panic!("pattern assertion failed")
    };
    assert_eq!(&*term.text, &*expected.text);
    assert!(term.negate == expected.negate);
    assert_eq!(&*kind_name(term.kind), &*kind_name(expected.kind));
}

#[test]
fn escaped_tokens_through_23_decoded_bytes_stay_inline() {
    rt::testing::check(|| {
        check_decode(
            "foo\\ bar\\ baz",
            &positive(TermKind::Fuzzy, Str::lit("foo bar baz")),
        );
        check_decode("'€\\ é'", &positive(TermKind::Boundary, Str::lit("€ é")));
        check_decode("é\\ x$", &positive(TermKind::Suffix, Str::lit("é x")));
        let raw = "1234567\\ 1234567\\ 1234567";
        assert_eq!(raw.len() as u64, 25);
        check_decode(
            raw,
            &positive(TermKind::Fuzzy, Str::lit("1234567 1234567 1234567")),
        );
        let spaces = rt::text::repeat("\\ ", 23);
        assert_eq!(spaces.len() as u64, 46);
        check_decode(
            &spaces,
            &positive(TermKind::Fuzzy, rt::text::repeat(" ", 23)),
        );
        for &marker in ["^$", "!'$"].iter() {
            let tok = QueryToken {
                start: 0,
                end: marker.len() as u64,
                has_escape: true,
            };
            assert!(matches!(inline_token(marker, tok), None));
        }
        for &marker in ["!", "^", "!^$", "'"].iter() {
            let Some(tok) = next_query_token(marker, 0) else {
                panic!("pattern assertion failed")
            };
            assert!(matches!(inline_token(marker, tok), None));
        }
        Ok(())
    });
}

#[test]
fn long_token_decoding_fits_one_allocation_from_24_bytes_onward() {
    rt::testing::check(|| {
        let raw = "1234567\\ 1234567\\ 12345678";
        assert_eq!(raw.len() as u64, 26);
        check_decode(
            raw,
            &positive(TermKind::Fuzzy, Str::lit("1234567 1234567 12345678")),
        );
        let spaces = rt::text(&[&rt::text::repeat("\\ ", 23), &"a"]);
        assert_eq!(spaces.len() as u64, 47);
        check_decode(
            &spaces,
            &positive(
                TermKind::Fuzzy,
                rt::text(&[&rt::text::repeat(" ", 23), &"a"]),
            ),
        );
        check_decode(
            &rt::text(&[&"!^", &spaces, &"$"]),
            &negative(
                TermKind::Whole,
                rt::text(&[&rt::text::repeat(" ", 23), &"a"]),
            ),
        );
        check_decode(
            &rt::text(&[&"'", &raw, &"'"]),
            &positive(TermKind::Boundary, Str::lit("1234567 1234567 12345678")),
        );
        check_decode(
            &rt::text(&[&"!^", &raw, &"$"]),
            &negative(TermKind::Whole, Str::lit("1234567 1234567 12345678")),
        );
        check_decode(
            &rt::text::repeat("\\ ", 24),
            &positive(TermKind::Fuzzy, rt::text::repeat(" ", 24)),
        );
        let plain = rt::text::repeat("€", 20);
        let forced = QueryToken {
            start: 0,
            end: plain.len() as u64,
            has_escape: true,
        };
        let Some(no_escape) = heap_token(&plain, forced, QueryMode::Fuzzy) else {
            panic!("pattern assertion failed")
        };
        assert_eq!(&*no_escape.text, &*plain);
        let offset = rt::text(&[&"xx\\ ", &plain, &"\\ "]);
        let tok = QueryToken {
            start: 2,
            end: offset.len() as u64,
            has_escape: true,
        };
        let Some(decoded) = heap_token(&offset, tok, QueryMode::Exact) else {
            panic!("pattern assertion failed")
        };
        assert!(matches!(decoded.kind, TermKind::Exact));
        assert_eq!(&*decoded.text, &*rt::text(&[&" ", &plain, &" "]));
        check_decode(&plain, &positive(TermKind::Fuzzy, plain.clone()));
        check_decode(
            &rt::text(&[&plain, &"\\ \\t\\"]),
            &positive(TermKind::Fuzzy, rt::text(&[&plain, &" \\t\\"])),
        );
        check_decode(
            &rt::text(&[&plain, &"\\\\ "]),
            &positive(TermKind::Fuzzy, rt::text(&[&plain, &"\\ "])),
        );
        Ok(())
    });
}

pub(crate) fn same_indices(got: &[Ranked], want: &[u64]) {
    assert_eq!(got.len() as u64, want.len() as u64);
    for i in 0..want.len() as u64 {
        assert_eq!(got[i as usize].index, want[i as usize]);
    }
}
