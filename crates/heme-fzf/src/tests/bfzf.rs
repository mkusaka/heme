//! `apps/bfzf/bfzf_tests.blood`.
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
use crate::*;

pub(crate) fn bytes_of(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

pub(crate) fn raw_words(args: &[Str]) -> Vec<Bytes> {
    let mut out: Vec<Bytes> = Vec::with_capacity(args.len());
    for i in 0..args.len() as u64 {
        let mut b: Bytes = Bytes::with_capacity(args[i as usize].len());
        rt::push_bytes(&mut b, args[i as usize].as_bytes());
        out.push(b);
    }
    out
}

pub(crate) fn parse_words(args: &[Str]) -> Result<Options, RawFault> {
    let raw: Vec<Bytes> = raw_words(args);
    parse_raw_args_from(&raw)
}

pub(crate) fn exec_str_words(args: &[Str]) -> u8 {
    let raw: Vec<Bytes> = raw_words(args);
    exec_raw_words(&raw)
}

pub(crate) fn spans_of(text: &str, sep: u8) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    let mut cursor: Hits = rt::bytes::hits(sep, 0);
    let mut start: u64 = 0;
    while start < text.len() as u64 {
        let at: u64 = match cursor.next(text.as_bytes()) {
            Some(value) => value,
            None => text.len() as u64,
        };
        let end: u64 = line_end(text.as_bytes(), start, at, sep);
        out.push(Str::from(&text[start as usize..end as usize]));
        if at == text.len() as u64 {
            break;
        }
        start = at + 1;
    }
    out
}

/// Parses `--limit <text>` as `Option<u64>`, avoiding any signed sentinel that collides with `u64.MAX`.
pub(crate) fn count_opt(text: &str) -> Option<u64> {
    let args: Vec<Str> = vec![Str::lit("--limit"), rt::owned(&text)];
    match 'try_3: {
        Ok((match parse_words(&args) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        })
        .limit)
    } {
        Ok(v) => v,
        Err(RawFault::Usage) => None,
        Err(RawFault::BadUtf8(..)) => None,
    }
}

pub(crate) fn count_is(text: &str, want: u64) -> bool {
    match count_opt(text) {
        Some(n) => n == want,
        None => false,
    }
}

#[test]
fn a_count_past_u64_s_ceiling_is_a_usage_error_not_an_overflow_trap() {
    rt::testing::check(|| {
        assert!(count_is("0", 0));
        assert!(count_is("42", 42));
        assert!(count_is("18446744073709551614", u64::MAX - 1));
        assert!(count_is("18446744073709551615", u64::MAX));
        assert!(matches!(count_opt("18446744073709551616"), None));
        assert!(matches!(count_opt("999999999999999999999999"), None));
        assert!(matches!(count_opt("12x"), None));
        assert!(matches!(count_opt(""), None));
        Ok(())
    });
}

#[test]
fn a_crlf_candidate_drops_its_carriage_return_a_blank_line_stays_one_and_a_bare_cr_stays_content() {
    rt::testing::check(|| {
        let two: Vec<Str> = spans_of("a\r\nb\r\n", 10);
        assert_eq!(two.len() as u64, 2);
        assert_eq!(&*two[0], "a");
        assert_eq!(&*two[1], "b");
        let blank: Vec<Str> = spans_of("a\r\n\r\nb\n", 10);
        assert_eq!(blank.len() as u64, 3);
        assert!(blank[0] == "a" && blank[1] == "" && blank[2] == "b");
        let bare: Vec<Str> = spans_of("abc\r", 10);
        assert_eq!(bare.len() as u64, 1);
        assert_eq!(&*bare[0], "abc\r");
        let nul: Vec<Str> = spans_of("a\r\0b\0", 0);
        assert_eq!(nul.len() as u64, 2);
        assert_eq!(&*nul[0], "a\r");
        assert_eq!(spans_of("", 10).len() as u64, 0);
        // A final separator closes the record before it: no phantom record after it.
        assert_eq!(spans_of("\r\n\n", 10).len() as u64, 2);
        assert!(spans_of("a\n\n", 10).len() == 2 && spans_of("a\n\n", 10)[1] == "");
        Ok(())
    });
}

#[test]
fn exact_passes_into_term_parsing_plain_words_exact_a_quoted_word_flipped_back_to_fuzzy() {
    rt::testing::check(|| {
        let (plain, groups) = parse_query_groups("foo bar | baz", true);
        assert!(plain.len() == 3 && groups.len() == 2);
        for t in (&plain).iter() {
            assert!(matches!(t.kind, heme_fuzzy::TermKind::Exact) && !t.negate);
        }
        let (quoted, _) = parse_query_groups("'foo !foo ^foo", true);
        assert!(matches!(quoted[0].kind, heme_fuzzy::TermKind::Fuzzy));
        assert!(matches!(quoted[1].kind, heme_fuzzy::TermKind::Exact) && quoted[1].negate);
        assert!(matches!(quoted[2].kind, heme_fuzzy::TermKind::Prefix));
        Ok(())
    });
}

/// `color_of(text)` as `Option<std.sys.ColorMode>`, `None` on a usage error.
pub(crate) fn color_opt(text: &str) -> Option<ColorMode> {
    match 'try_5: {
        Ok(Some(match color_of(text) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(Fault::Usage) => None,
    }
}

#[test]
fn color_reads_always_and_never_and_refuses_a_third_spelling() {
    rt::testing::check(|| {
        assert!(matches!(color_opt("always"), Some(ColorMode::Always)));
        assert!(matches!(color_opt("never"), Some(ColorMode::Never)));
        assert!(matches!(color_opt("auto"), None));
        Ok(())
    });
}

#[test]
fn a_highlight_paints_a_multibyte_scalar_whole_even_when_only_its_tail_matched() {
    rt::testing::check(|| {
        let want: Vec<u8> = bytes_of("caf\x1b[1;32m\u{e9}\x1b[0m");
        let mut out: Bytes = Bytes::with_capacity(64);
        let positions: Vec<u64> = vec![3, 4];
        paint(&mut out, "caf\u{e9}".as_bytes(), &positions);
        assert!(&out == &want);
        let mut tail: Bytes = Bytes::with_capacity(64);
        let tail_positions: Vec<u64> = vec![4];
        paint(&mut tail, "caf\u{e9}".as_bytes(), &tail_positions);
        assert!(&tail == &want);
        Ok(())
    });
}

pub(crate) fn emits_eq(query: &str, line: &str, want: &str) -> bool {
    let o: Options = Options {
        color: ColorMode::Always,
        query: rt::owned(&query),
        task: Task::Run,
        path: Str::new(),
        raw_path: rt::OsPath::new(),
        has_file: false,
        limit: None,
        threads: MAX_JOBS,
        mode: heme_fuzzy::CaseMode::Smart,
        sort: true,
        score: false,
        exact: false,
        read0: false,
        print0: false,
    };
    let mut out: Bytes = Bytes::with_capacity(64);
    let ok: bool = {
        let _layer_6 = rt::tasks::deterministic();
        let _layer_7 = rt::sys::stdio::Null::provide();

        match filter_text(line.as_bytes(), &o, &mut out, false) {
            Ok(v) => v,
            Err(IoError { .. }) => false,
        }
    };
    let expected: Vec<u8> = bytes_of(want);
    ok && &out == &expected
}

pub(crate) fn parsed(args: &Vec<Str>) -> Option<Options> {
    match 'try_8: {
        Ok(Some(match parse_words(args) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(RawFault::Usage) => None,
        Err(RawFault::BadUtf8(..)) => None,
    }
}

#[test]
fn a_multi_term_query_highlights_every_positive_term_in_order_and_merges_overlaps() {
    rt::testing::check(|| {
        assert!(emits_eq(
            "blood test",
            "blood test",
            "\x1b[1;32mblood\x1b[0m \x1b[1;32mtest\x1b[0m\n"
        ));
        assert!(emits_eq(
            "bar foo",
            "foo bar",
            "\x1b[1;32mfoo\x1b[0m \x1b[1;32mbar\x1b[0m\n"
        ));
        assert!(emits_eq("'abc 'bcd", "abcd", "\x1b[1;32mabcd\x1b[0m\n"));
        assert!(emits_eq(
            "!skip blood",
            "blood line",
            "\x1b[1;32mblood\x1b[0m line\n"
        ));
        assert!(emits_eq("!skip", "blood", "blood\n"));
        Ok(())
    });
}

#[test]
fn anchored_suffix_prefix_and_whole_highlights_paint_their_own_anchor() {
    rt::testing::check(|| {
        assert!(emits_eq(
            "foo$",
            "foo/bar/foo",
            "foo/bar/\x1b[1;32mfoo\x1b[0m\n"
        ));
        assert!(emits_eq(
            "^foo foo$",
            "foo/foo/foo",
            "\x1b[1;32mfoo\x1b[0m/foo/\x1b[1;32mfoo\x1b[0m\n"
        ));
        assert!(emits_eq("^exact$", "exact", "\x1b[1;32mexact\x1b[0m\n"));
        assert!(emits_eq(
            "\u{e9}$",
            "caf\u{e9}/caf\u{e9}",
            "caf\u{e9}/caf\x1b[1;32m\u{e9}\x1b[0m\n"
        ));
        Ok(())
    });
}

#[test]
fn parse_raw_args_from_handles_flags_positionals_literal_and_rejects_bad_invocations() {
    rt::testing::check(|| {
        let empty: Vec<Str> = Vec::new();
        if let Some(o) = parsed(&empty) {
            assert!(matches!(o.task, Task::Run));
            assert!(o.query == "" && o.path == "" && matches!(o.limit, None));
            assert!(matches!(o.mode, heme_fuzzy::CaseMode::Smart) && o.sort && !o.score);
            assert!(matches!(o.color, ColorMode::Never) && !o.exact && !o.read0 && !o.print0);
        } else {
            assert!(false);
        }
        let full: Vec<Str> = vec![
            Str::lit("-i"),
            Str::lit("--exact"),
            Str::lit("--no-sort"),
            Str::lit("--score"),
            Str::lit("--highlight"),
            Str::lit("--color=never"),
            Str::lit("--color"),
            Str::lit("always"),
            Str::lit("--read0"),
            Str::lit("--print0"),
            Str::lit("--limit"),
            Str::lit("5"),
            Str::lit("--limit=12"),
            Str::lit("-f"),
            Str::lit("needle"),
            Str::lit("items.txt"),
        ];
        if let Some(o) = parsed(&full) {
            assert!(matches!(o.mode, heme_fuzzy::CaseMode::Insensitive));
            assert!(o.exact && !o.sort && o.score && o.read0 && o.print0);
            assert!(matches!(o.color, ColorMode::Always));
            assert!(o.limit == Some(12) && o.query == "needle" && o.path == "items.txt");
        } else {
            assert!(false);
        }
        let eq_forms: Vec<Str> = vec![
            Str::lit("--query=abc"),
            Str::lit("--limit=18446744073709551615"),
            Str::lit("+i"),
            Str::lit("--read0"),
        ];
        if let Some(o) = parsed(&eq_forms) {
            assert!(o.query == "abc" && o.limit == Some(u64::MAX));
            assert!(matches!(o.mode, heme_fuzzy::CaseMode::Sensitive) && o.read0);
        } else {
            assert!(false);
        }
        let lit: Vec<Str> = vec![Str::lit("--"), Str::lit("-i"), Str::lit("+i")];
        if let Some(o) = parsed(&lit) {
            assert!(matches!(o.mode, heme_fuzzy::CaseMode::Smart));
            assert!(o.query == "-i" && o.path == "+i");
        } else {
            assert!(false);
        }
        let want_help_long: Str =
            heme_cli::help(&bfzf_spec(), heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long);
        let want_help_short: Str =
            heme_cli::help(&bfzf_spec(), heme_cli::ROOT_CMD, heme_cli::HelpLevel::Short);
        assert!(want_help_long.contains("--completions"));
        assert!(want_help_short.contains("--completions"));
        assert!(want_help_long.contains(&*rt::text(&[&"1..=", &MAX_JOBS])));
        let help: Vec<Str> = vec![Str::lit("--help")];
        assert!(
            (if let Some(o) = parsed(&help)
                && let Task::Help(text) = &o.task
                && *text == want_help_long
            {
                true
            } else {
                false
            })
        );
        let help_s: Vec<Str> = vec![Str::lit("-h")];
        assert!(
            (if let Some(o) = parsed(&help_s)
                && let Task::Help(text) = &o.task
                && *text == want_help_short
            {
                true
            } else {
                false
            })
        );
        assert!(
            matches!(parsed(&vec![Str::lit("-j"), Str::lit("8")]), Some(o) if o.threads == MAX_JOBS)
        );
        assert!(matches!(parsed(&vec![Str::lit("-j"), Str::lit("0")]), None));
        assert!(matches!(parsed(&vec![Str::lit("-j"), Str::lit("9")]), None));
        let ver: Vec<Str> = vec![Str::lit("--version")];
        assert!(matches!(parsed(&ver), Some(o) if matches!(o.task, Task::Version)));
        let ver_s: Vec<Str> = vec![Str::lit("-V")];
        assert!(matches!(parsed(&ver_s), Some(o) if matches!(o.task, Task::Version)));
        let dash: Vec<Str> = vec![Str::lit("-")];
        assert!(matches!(parsed(&dash), Some(o) if o.query == "-"));
        // Bad invocations fail with Fault.Usage.
        let extra: Vec<Str> = vec![Str::lit("q"), Str::lit("f1"), Str::lit("f2")];
        assert!(matches!(parsed(&extra), None));
        let bad_flag: Vec<Str> = vec![Str::lit("--bogus")];
        assert!(matches!(parsed(&bad_flag), None));
        let miss_f: Vec<Str> = vec![Str::lit("-f")];
        assert!(matches!(parsed(&miss_f), None));
        let miss_n: Vec<Str> = vec![Str::lit("--limit")];
        assert!(matches!(parsed(&miss_n), None));
        let miss_c: Vec<Str> = vec![Str::lit("--color")];
        assert!(matches!(parsed(&miss_c), None));
        let bad_c: Vec<Str> = vec![Str::lit("--color=auto")];
        assert!(matches!(parsed(&bad_c), None));
        let ovf_n: Vec<Str> = vec![Str::lit("--limit"), Str::lit("18446744073709551616")];
        assert!(matches!(parsed(&ovf_n), None));
        Ok(())
    });
}

#[test]
fn filter_aliases_query_with_space_empty_i_and_last_flag_wins_semantics() {
    rt::testing::check(|| {
        let sep_f: Vec<Str> = vec![
            Str::lit("--filter"),
            Str::lit("needle"),
            Str::lit("items.txt"),
        ];
        assert!(matches!(parsed(&sep_f), Some(o) if o.query == "needle" && o.path == "items.txt"));
        let eq_f: Vec<Str> = vec![Str::lit("--filter=needle"), Str::lit("-")];
        assert!(matches!(parsed(&eq_f), Some(o) if o.query == "needle" && o.path == "-"));
        let empty_f: Vec<Str> = vec![Str::lit("--filter=")];
        assert!(matches!(parsed(&empty_f), Some(o) if o.query == ""));
        let plus_i: Vec<Str> = vec![Str::lit("--filter"), Str::lit("+i")];
        assert!(
            matches!(parsed(&plus_i), Some(o) if o.query == "+i" && matches!(o.mode, heme_fuzzy::CaseMode::Smart))
        );
        let last1: Vec<Str> = vec![
            Str::lit("-f"),
            Str::lit("first"),
            Str::lit("--filter"),
            Str::lit("second"),
        ];
        assert!(matches!(parsed(&last1), Some(o) if o.query == "second"));
        let last2: Vec<Str> = vec![Str::lit("--filter=first"), Str::lit("--query=second")];
        assert!(matches!(parsed(&last2), Some(o) if o.query == "second"));
        let miss: Vec<Str> = vec![Str::lit("--filter")];
        assert!(matches!(parsed(&miss), None));
        Ok(())
    });
}

pub(crate) fn run_filter(
    text: &str,
    args: &Vec<Str>,
) -> Result<Str, rt::OneOf3<IoError, Malformed, RawFault>> {
    let o: Options = parse_words(args).map_err(rt::OneOf3::C)?;
    let mut out: Bytes = Bytes::with_capacity(256);
    {
        let _layer_9 = rt::tasks::deterministic();
        let _layer_10 = rt::sys::stdio::Null::provide();

        let _ = filter_text(text.as_bytes(), &o, &mut out, false).map_err(rt::OneOf3::A)?;
    }
    Ok(bytes_to_str(&out).map_err(rt::OneOf3::B)?)
}

pub(crate) fn raw_spans_of(text: &str, sep: u8) -> Vec<Str> {
    let mut out: Vec<Str> = Vec::new();
    let mut cursor: Hits = rt::bytes::hits(sep, 0);
    let mut start: u64 = 0;
    while start < text.len() as u64 {
        let at: u64 = match cursor.next(text.as_bytes()) {
            Some(value) => value,
            None => text.len() as u64,
        };
        out.push(Str::from(&text[start as usize..at as usize]));
        if at == text.len() as u64 {
            break;
        }
        start = at + 1;
    }
    out
}

pub(crate) fn oracle_filter(
    text: &str,
    args: &Vec<Str>,
) -> Result<Str, rt::OneOf2<Malformed, RawFault>> {
    let o: Options = parse_words(args).map_err(rt::OneOf2::B)?;
    let sep: u8 = if o.read0 { 0 } else { 10 };
    let lines: Vec<Str> = spans_of(text, sep);
    let raw_lines: Vec<Str> = raw_spans_of(text, sep);
    let needle: Str = o.query.clone();
    let mut m: heme_fuzzy::Matcher = heme_fuzzy::Matcher::new(o.mode);
    let qmode: heme_fuzzy::QueryMode = if o.exact {
        heme_fuzzy::QueryMode::Exact
    } else {
        heme_fuzzy::QueryMode::Fuzzy
    };
    let do_sort: bool = o.sort && !heme_fuzzy::parse_terms(&needle.clone(), qmode).is_empty();
    let rank_lim: u64 = if do_sort { o.limit.unwrap_or(0) } else { 0 };
    let mut ranked: Vec<heme_fuzzy::Ranked> = if matches!(o.limit, Some(0)) {
        Vec::new()
    } else {
        m.rank_lines(&needle, &lines, rank_lim, qmode)
    };
    if !do_sort {
        rt::sure(rt::vec_::sort_by(
            &mut ranked,
            |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.index.cmp(&b.index)) },
        ));
        if let Some(lim) = o.limit
            && ranked.len() as u64 > lim
        {
            ranked.truncate(lim as usize);
        }
    }
    let mut out: Bytes = Bytes::with_capacity(256);
    let sep_out: u8 = if o.print0 { 0 } else { 10 };
    for &r in (&ranked).iter() {
        if o.score {
            rt::bytes::bytes_::push_i64(&mut out, r.score);
            rt::push_byte(&mut out, b'\t');
        }
        rt::push_bytes(&mut out, raw_lines[r.index as usize].as_bytes());
        rt::push_byte(&mut out, sep_out);
    }
    Ok(bytes_to_str(&out).map_err(rt::OneOf2::A)?)
}

#[test]
fn no_sort_preserves_input_order_with_and_without_score_and_stops_at_limit() {
    rt::testing::check(|| {
        let corpus: Str = Str::lit("x_a_y_b_z\nab\nfoo\na/b\r\n");
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![Str::lit("--no-sort"), Str::lit("--filter=ab")]
            )?,
            "x_a_y_b_z\nab\na/b\r\n"
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--filter"),
                    Str::lit("ab"),
                    Str::lit("--limit"),
                    Str::lit("2")
                ]
            )?,
            "x_a_y_b_z\nab\n"
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--score"),
                    Str::lit("--filter=ab")
                ]
            )?,
            &*oracle_filter(
                &corpus,
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--score"),
                    Str::lit("-f"),
                    Str::lit("ab")
                ]
            )?
        );
        assert_eq!(
            &*run_filter(&corpus, &vec![Str::lit("--no-sort"), Str::lit("--filter=")])?,
            "x_a_y_b_z\nab\nfoo\na/b\r\n"
        );
        // T4-12: explicit --limit 0 prints at most 0 matches (both sorted and --no-sort).
        assert_eq!(
            &*run_filter(
                "a1\na2\n",
                &vec![Str::lit("--limit"), Str::lit("0"), Str::lit("a")]
            )?,
            ""
        );
        assert_eq!(
            &*run_filter(
                "a1\na2\n",
                &vec![Str::lit("--limit=0"), Str::lit("--no-sort"), Str::lit("a")]
            )?,
            ""
        );
        assert_eq!(
            &*run_filter(
                "a1\na2\n",
                &vec![
                    Str::lit("--limit"),
                    Str::lit("0"),
                    Str::lit("-f"),
                    Str::new()
                ]
            )?,
            ""
        );
        Ok(())
    });
}

#[test]
fn zero_alloc_precheck_and_ranking_match_fuzzy_matcher_rank_lines_exactly() {
    rt::testing::check(|| {
        let corpus: Str = Str::lit(
            "compiler/check/infer.blood\r\ncompiler/check/expr.blood\nCompiler/Check/Expr.blood\nsrc/foo_bar.blood\npkg/fuzzy/fuzzy.blood\nfoo/skip/blood\ncaf\u{e9}/blood\nzz[bracket]\nzz{brace}\nalpha\nbeta\nab\n",
        );
        let cases: Vec<Vec<Str>> = vec![
            vec![Str::lit("--score"), Str::lit("-f"), Str::new()],
            vec![Str::lit("--score"), Str::lit("--filter=chkexp")],
            vec![Str::lit("--score"), Str::lit("--filter=ChkExp")],
            vec![
                Str::lit("--score"),
                Str::lit("-i"),
                Str::lit("--filter=ChkExp"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("+i"),
                Str::lit("--filter=chkexp"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--filter"),
                Str::lit("comp check blood"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--filter"),
                Str::lit("blood !skip"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--exact"),
                Str::lit("--filter=check/expr"),
            ],
            vec![Str::lit("--score"), Str::lit("--filter=^compiler blood$")],
            vec![Str::lit("--score"), Str::lit("--filter=^alpha$")],
            vec![Str::lit("--score"), Str::lit("--filter=zz[")],
            vec![Str::lit("--score"), Str::lit("--filter=caf\u{e9}")],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("3"),
                Str::lit("--filter=bl"),
            ],
            vec![
                Str::lit("--no-sort"),
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("3"),
                Str::lit("--filter=blood !skip"),
            ],
            vec![Str::lit("--filter=zzzzqxx")],
        ];
        for args in cases.iter() {
            assert_eq!(
                &*run_filter(&corpus, &rt::clone_vec(args))?,
                &*oracle_filter(&corpus, &rt::clone_vec(args))?
            );
        }
        // Streaming write failure with EPIPE surfaces as IoKind.BrokenPipe.
        let epipe_args: Vec<Str> = vec![Str::lit("--filter=alpha")];
        let o: Options = parse_words(&epipe_args)?;
        let mut out: Bytes = Bytes::with_capacity(64);
        let saw_epipe: bool = {
            let _layer_15 = rt::tasks::deterministic();
            let _layer_16 = rt::sys::stdio::BrokenPipe::provide();

            match 'try_14: {
                let _ = match filter_text(b"alpha\n", &o, &mut out, true) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => matches!(kind, IoKind::BrokenPipe),
            }
        };
        assert!(saw_epipe);
        Ok(())
    });
}

#[test]
fn exact_makes_plain_terms_substrings_and_a_quoted_term_flips_one_back_to_fuzzy() {
    rt::testing::check(|| {
        let corpus: Str = Str::lit("foo\nf_o_o\nbar\n");
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("-f"),
                    Str::lit("foo")
                ]
            )?,
            "foo\n"
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("-f"),
                    Str::lit("'foo")
                ]
            )?,
            "foo\nf_o_o\n"
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![Str::lit("--no-sort"), Str::lit("-f"), Str::lit("'foo")]
            )?,
            "foo\n"
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("-f"),
                    Str::lit("^foo$")
                ]
            )?,
            "foo\n"
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("-f"),
                    Str::lit("!bar")
                ]
            )?,
            "foo\nf_o_o\n"
        );
        Ok(())
    });
}

#[test]
fn term_is_inverse_exact_so_f_o_o_survives_and_only_the_literal_foo_drops() {
    rt::testing::check(|| {
        let corpus: Str = Str::lit("f_o_o\nfoo\nbar\n");
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![Str::lit("--no-sort"), Str::lit("-f"), Str::lit("!foo")]
            )?,
            "f_o_o\nbar\n"
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![Str::lit("--no-sort"), Str::lit("-f"), Str::lit("!'foo")]
            )?,
            "bar\n"
        );
        Ok(())
    });
}

#[test]
fn blank_candidate_lines_and_empty_nul_records_are_kept_like_fzf() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("a\n\nb\n", &vec![Str::lit("-f"), Str::new()])?,
            "a\n\nb\n"
        );
        assert_eq!(
            &*run_filter(
                "a\n\nb\n",
                &vec![Str::lit("--no-sort"), Str::lit("-f"), Str::lit("!zzz")]
            )?,
            "a\n\nb\n"
        );
        assert_eq!(
            &*run_filter(
                "a\0\0b\0",
                &vec![Str::lit("--read0"), Str::lit("-f"), Str::new()]
            )?,
            "a\n\nb\n"
        );
        assert_eq!(
            &*run_filter(
                "a\0\0b\0",
                &vec![
                    Str::lit("--read0"),
                    Str::lit("--print0"),
                    Str::lit("-f"),
                    Str::new()
                ]
            )?,
            "a\0\0b\0"
        );
        assert_eq!(
            &*run_filter(
                "\0a\0",
                &vec![Str::lit("--read0"), Str::lit("-f"), Str::new()]
            )?,
            "\na\n"
        );
        assert_eq!(&*run_filter("\n", &vec![Str::lit("-f"), Str::new()])?, "\n");
        assert_eq!(
            &*run_filter("a\n\n", &vec![Str::lit("-f"), Str::new()])?,
            "a\n\n"
        );
        assert_eq!(&*run_filter("", &vec![Str::lit("-f"), Str::new()])?, "");
        Ok(())
    });
}

#[test]
fn ignore_case_is_a_real_flag_not_a_usage_error_and_the_last_case_spelling_wins() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "a\nA\n",
                &vec![Str::lit("--no-sort"), Str::lit("-f"), Str::lit("A")]
            )?,
            "A\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nA\n",
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--ignore-case"),
                    Str::lit("-f"),
                    Str::lit("A")
                ]
            )?,
            "a\nA\n"
        );
        let ic: Vec<Str> = vec![Str::lit("--ignore-case")];
        assert!(
            matches!(parsed(&ic), Some(o) if matches!(o.mode, heme_fuzzy::CaseMode::Insensitive))
        );
        let off: Vec<Str> = vec![Str::lit("-i"), Str::lit("+i")];
        assert!(
            matches!(parsed(&off), Some(o) if matches!(o.mode, heme_fuzzy::CaseMode::Sensitive))
        );
        let on: Vec<Str> = vec![Str::lit("+i"), Str::lit("-i")];
        assert!(
            matches!(parsed(&on), Some(o) if matches!(o.mode, heme_fuzzy::CaseMode::Insensitive))
        );
        let both: Vec<Str> = vec![Str::lit("--ignore-case"), Str::lit("--case-sensitive")];
        assert!(
            matches!(parsed(&both), Some(o) if matches!(o.mode, heme_fuzzy::CaseMode::Sensitive))
        );
        Ok(())
    });
}

#[test]
fn explicit_file_operand_reads_standard_input_without_touching_the_filesystem() {
    rt::testing::check(|| {
        let pos: Vec<Str> = vec![Str::lit("needle"), Str::lit("-")];
        if let Some(o) = parsed(&pos) {
            assert!(o.query == "needle" && o.path == "-");
            {
                let _layer_17 = rt::tasks::deterministic();
                let _layer_18 = rt::sys::SystemFs::provide();
                let _layer_19 = rt::sys::stdio::Capture::provide();

                rt::sys::stdio::Capture::feed_text("alpha\nbeta\n");
                assert_eq!(&*bytes_to_str(&read_all_bytes(&o)?)?, "alpha\nbeta\n");
            }
        } else {
            assert!(false);
        }
        let flagged: Vec<Str> = vec![Str::lit("-f"), Str::lit("needle"), Str::lit("-")];
        assert!(matches!(parsed(&flagged), Some(o) if o.query == "needle" && o.path == "-"));
        let eq_q: Vec<Str> = vec![Str::lit("--query=needle"), Str::lit("-")];
        assert!(matches!(parsed(&eq_q), Some(o) if o.query == "needle" && o.path == "-"));
        let both_dash: Vec<Str> = vec![Str::lit("-"), Str::lit("-")];
        assert!(matches!(parsed(&both_dash), Some(o) if o.query == "-" && o.path == "-"));
        let extra: Vec<Str> = vec![Str::lit("needle"), Str::lit("-"), Str::lit("extra")];
        assert!(matches!(parsed(&extra), None));
        Ok(())
    });
}

#[test]
fn bounded_top_k_heap_and_rare_byte_skip_match_oracle_across_ties_and_limits() {
    rt::testing::check(|| {
        let mut buf: Bytes = Bytes::with_capacity(2048);
        for i in 0u64..80 {
            if i % 5 == 0 {
                rt::push_bytes(&mut buf, "ab\n".as_bytes());
            } else if i % 3 == 0 {
                rt::push_bytes(&mut buf, "x_ab_z_".as_bytes());
                rt::bytes::bytes_::push_u64(&mut buf, i);
                rt::push_bytes(&mut buf, "\n".as_bytes());
            } else if i % 7 == 0 {
                rt::push_bytes(&mut buf, "compiler/check/mod_".as_bytes());
                rt::bytes::bytes_::push_u64(&mut buf, i);
                rt::push_bytes(&mut buf, ".blood\n".as_bytes());
            } else {
                rt::push_bytes(&mut buf, "zz/item_a_b_".as_bytes());
                rt::bytes::bytes_::push_u64(&mut buf, i);
                rt::push_bytes(&mut buf, "\n".as_bytes());
            }
        }
        rt::push_bytes(&mut buf, "bare_cr\rhere\n".as_bytes());
        let corpus: Str = bytes_to_str(&buf)?;
        let cases: Vec<Vec<Str>> = vec![
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("1"),
                Str::lit("--filter=ab"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("5"),
                Str::lit("--filter=ab"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("17"),
                Str::lit("--filter=ab"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("200"),
                Str::lit("--filter=ab"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("1"),
                Str::lit("--filter="),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("10"),
                Str::lit("--filter="),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("5"),
                Str::lit("--filter=!zz"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("5"),
                Str::lit("--filter=k"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("4"),
                Str::lit("--filter=chkbl"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("5"),
                Str::lit("--exact"),
                Str::lit("--filter=check/mod_"),
            ],
            vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("5"),
                Str::lit("--filter=^compiler blood$"),
            ],
            vec![Str::lit("--score"), Str::lit("--filter=\r")],
        ];
        for i in 0..cases.len() as u64 {
            assert_eq!(
                &*run_filter(&corpus, &rt::clone_vec(&cases[i as usize]))?,
                &*oracle_filter(&corpus, &rt::clone_vec(&cases[i as usize]))?
            );
        }
        Ok(())
    });
}

#[test]
fn parse_raw_args_from_handles_file_before_filter_empty_path_rejection_and_literal() {
    rt::testing::check(|| {
        let file_first: Vec<Str> = vec![
            Str::lit("items.txt"),
            Str::lit("--filter"),
            Str::lit("needle"),
        ];
        assert!(
            matches!(parsed(&file_first), Some(o) if o.query == "needle" && o.path == "items.txt" && o.has_file)
        );
        let two_pos_and_flag: Vec<Str> = vec![
            Str::lit("q1"),
            Str::lit("--filter"),
            Str::lit("q2"),
            Str::lit("items.txt"),
        ];
        assert!(matches!(parsed(&two_pos_and_flag), None));
        let empty_path_extra: Vec<Str> = vec![Str::lit("q"), Str::new(), Str::lit("extra.txt")];
        assert!(matches!(parsed(&empty_path_extra), None));
        let empty_path: Vec<Str> = vec![Str::lit("q"), Str::new()];
        assert!(matches!(parsed(&empty_path), Some(o) if o.has_file && o.path == ""));
        let stdin_dash: Vec<Str> = vec![Str::lit("q"), Str::lit("-")];
        assert!(matches!(parsed(&stdin_dash), Some(o) if !o.has_file && o.path == "-"));
        let lit_dash: Vec<Str> = vec![Str::lit("--"), Str::lit("q"), Str::lit("-")];
        assert!(matches!(parsed(&lit_dash), Some(o) if o.has_file && o.path == "-"));
        let flag_lit_dash: Vec<Str> = vec![
            Str::lit("--filter"),
            Str::lit("q"),
            Str::lit("--"),
            Str::lit("-"),
        ];
        assert!(matches!(parsed(&flag_lit_dash), Some(o) if o.has_file && o.path == "-"));
        let dash_before_dd: Vec<Str> = vec![Str::lit("q"), Str::lit("-"), Str::lit("--")];
        assert!(matches!(parsed(&dash_before_dd), Some(o) if !o.has_file && o.path == "-"));
        let dash_query_lit_file: Vec<Str> = vec![Str::lit("-"), Str::lit("--"), Str::lit("-")];
        assert!(
            matches!(parsed(&dash_query_lit_file), Some(o) if o.query == "-" && o.has_file && o.path == "-")
        );
        let bundled_plus_i: Vec<Str> = vec![Str::lit("-if"), Str::lit("+i"), Str::lit("-")];
        assert!(
            matches!(parsed(&bundled_plus_i), Some(o) if o.query == "+i" && matches!(o.mode, heme_fuzzy::CaseMode::Insensitive) && !o.has_file && o.path == "-")
        );
        let bundled_dd_query: Vec<Str> = vec![Str::lit("-if"), Str::lit("--"), Str::lit("-")];
        assert!(
            matches!(parsed(&bundled_dd_query), Some(o) if o.query == "--" && !o.has_file && o.path == "-")
        );
        Ok(())
    });
}

#[test]
fn exec_raw_words_exit_codes_0_match_help_epipe_1_no_match_empty_2_bad_flags_utf_8_enospc() {
    rt::testing::check(|| {
        {
            let _layer_22 = rt::tasks::deterministic();
            let _layer_23 = rt::sys::SystemFs::provide();
            let _layer_24 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("alpha\nbeta\n");
            let m: Vec<Str> = vec![Str::lit("--filter"), Str::lit("alpha")];
            assert_eq!(exec_str_words(&m), 0);
            rt::sys::stdio::Capture::feed_text("alpha\nbeta\n");
            let e: Vec<Str> = vec![Str::lit("--filter"), Str::new()];
            assert_eq!(exec_str_words(&e), 0);
            rt::sys::stdio::Capture::feed_text("alpha\nbeta\n");
            let miss: Vec<Str> = vec![Str::lit("--filter"), Str::lit("zzz")];
            assert_eq!(exec_str_words(&miss), 1);
            let bad: Vec<Str> = vec![Str::lit("--nope")];
            assert_eq!(exec_str_words(&bad), 2);
            let empty_f: Vec<Str> = vec![Str::lit("alpha"), Str::new()];
            assert_eq!(exec_str_words(&empty_f), 2);
            rt::sys::stdio::Capture::feed(&[0xff]);
            let q: Vec<Str> = vec![Str::lit("--filter"), Str::lit("a")];
            assert_eq!(exec_str_words(&q), 1);
            rt::sys::stdio::Capture::clear_stdout();
            let hl: Vec<Str> = vec![Str::lit("--help")];
            assert_eq!(exec_str_words(&hl), 0);
            let got_help: Str = rt::sys::stdio::Capture::stdout_text()?;
            assert!(
                got_help
                    == heme_cli::help(&bfzf_spec(), heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long)
                    && got_help.contains("--completions")
            );
        }
        {
            let _layer_25 = rt::tasks::deterministic();
            let _layer_26 = rt::sys::SystemFs::provide();
            let _layer_27 = rt::sys::stdio::Null::provide();

            let e: Vec<Str> = vec![Str::lit("--filter"), Str::new()];
            assert_eq!(exec_str_words(&e), 1);
        }
        {
            let _layer_28 = rt::tasks::deterministic();
            let _layer_29 = rt::sys::SystemFs::provide();
            let _layer_30 = rt::sys::stdio::BrokenPipe::provide();

            let h: Vec<Str> = vec![Str::lit("-h")];
            let v: Vec<Str> = vec![Str::lit("-V")];
            assert_eq!(exec_str_words(&h), 0);
            assert_eq!(exec_str_words(&v), 0);
        }
        {
            let _layer_34 = rt::sim::SimDisk::provide();

            {
                let _layer_31 = rt::tasks::deterministic();
                let _layer_32 = rt::sys::SimFs::provide();
                let _layer_33 = rt::sys::stdio::Full::provide();

                rt::sys::write_text("in.txt", "alpha\n")?;
                let h: Vec<Str> = vec![Str::lit("-h")];
                let m: Vec<Str> = vec![Str::lit("--filter"), Str::lit("alpha"), Str::lit("in.txt")];
                assert_eq!(exec_str_words(&h), 2);
                assert_eq!(exec_str_words(&m), 2);
                Ok(())
            }
        }
    });
}

#[test]
fn empty_and_whitespace_only_queries_preserve_original_input_order() {
    rt::testing::check(|| {
        let corpus: Str = Str::lit("very_long_first\na\nmedium_third\nbb\n");
        assert_eq!(
            &*run_filter(&corpus, &vec![Str::lit("-f"), Str::new()])?,
            &*corpus
        );
        assert_eq!(
            &*run_filter(&corpus, &vec![Str::lit("-f"), Str::lit("   \t  ")])?,
            &*corpus
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("-f"),
                    Str::new(),
                    Str::lit("--limit"),
                    Str::lit("2")
                ]
            )?,
            "very_long_first\na\n"
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![Str::lit("--score"), Str::lit("-f"), Str::lit("  ")]
            )?,
            "0\tvery_long_first\n0\ta\n0\tmedium_third\n0\tbb\n"
        );
        assert_eq!(&*run_filter(&corpus, &Vec::new())?, &*corpus);
        Ok(())
    });
}

#[test]
fn exact_contiguous_candidates_rank_first_over_delimiter_and_camelcase_scatter() {
    rt::testing::check(|| {
        let c1: Str = Str::lit("a/b/c\na-b-c\naBc\nabc\n");
        let r1: Str = run_filter(&c1, &vec![Str::lit("abc")])?;
        assert!(
            r1 == "abc\naBc\na/b/c\na-b-c\n" && r1 == oracle_filter(&c1, &vec![Str::lit("abc")])?
        );
        let c2: Str = Str::lit("f_o_o_b_a_r\nfoo_bar_baz\nfoobar\n");
        let r2: Str = run_filter(&c2, &vec![Str::lit("foobar")])?;
        assert!(
            r2 == "foobar\nfoo_bar_baz\nf_o_o_b_a_r\n"
                && r2 == oracle_filter(&c2, &vec![Str::lit("foobar")])?
        );
        Ok(())
    });
}

#[test]
fn unicode_folding_smart_case_rare_byte_skip_soundness_and_width_changing_highlight() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("CAFÉ\nother\n", &vec![Str::lit("café")])?,
            "CAFÉ\n"
        );
        assert_eq!(
            &*run_filter("CAFÉ\nCafé\ncafé\n", &vec![Str::lit("café")])?,
            "café\nCafé\nCAFÉ\n"
        );
        assert_eq!(
            &*run_filter("café\ncafÉ\nCAFÉ\n", &vec![Str::lit("cafÉ")])?,
            "cafÉ\n"
        );
        assert_eq!(
            &*run_filter(
                "café\ncafÉ\nCAFÉ\n",
                &vec![Str::lit("-i"), Str::lit("cafÉ")]
            )?,
            "cafÉ\ncafé\nCAFÉ\n"
        );
        assert_eq!(
            &*run_filter("ПРИВЕТ\nмир\n", &vec![Str::lit("привет")])?,
            "ПРИВЕТ\n"
        );
        assert_eq!(&*run_filter("ΑΒΓ\nδεζ\n", &vec![Str::lit("αβγ")])?, "ΑΒΓ\n");
        assert_eq!(
            &*run_filter("xxCAFÉyy\n", &vec![Str::lit("'café")])?,
            "xxCAFÉyy\n"
        );
        assert_eq!(
            &*run_filter("CAFÉ_a\na_CAFÉ\n", &vec![Str::lit("^café")])?,
            "CAFÉ_a\n"
        );
        assert_eq!(
            &*run_filter("CAFÉ_a\na_CAFÉ\n", &vec![Str::lit("café$")])?,
            "a_CAFÉ\n"
        );
        assert_eq!(
            &*run_filter("CAFÉ\nother\n", &vec![Str::lit("!café")])?,
            "other\n"
        );
        assert_eq!(
            &*run_filter(
                "100\u{212a}!\n",
                &vec![Str::lit("--highlight"), Str::lit("'k")]
            )?,
            "100\x1b[1;32m\u{212a}\x1b[0m!\n"
        );
        assert_eq!(
            &*run_filter("\u{017f}mall\n", &vec![Str::lit("small")])?,
            "\u{017f}mall\n"
        );
        assert_eq!(&*run_filter("alpha\nbeta\n", &vec![Str::lit("café")])?, "");
        assert_eq!(
            &*run_filter("FOO\nFoo\nfoo\n", &vec![Str::lit("'foo")])?,
            "foo\nFoo\nFOO\n"
        );
        // Reject signed --limit prefix (+1).
        assert!(matches!(count_opt("+1"), None));
        Ok(())
    });
}

#[test]
fn line_start_back_crosses_64_byte_simd_boundaries_cleanly() {
    rt::testing::check(|| {
        let mut buf: Bytes = Bytes::with_capacity(512);
        for _ in 0..63u64 {
            rt::push_byte(&mut buf, b'x');
        }
        rt::push_byte(&mut buf, b'\n');
        for _ in 0..64u64 {
            rt::push_byte(&mut buf, b'y');
        }
        rt::push_bytes(&mut buf, "Z\n".as_bytes());
        for _ in 0..130u64 {
            rt::push_byte(&mut buf, b'w');
        }
        rt::push_bytes(&mut buf, "Z\n".as_bytes());
        let out: Str = run_filter(&bytes_to_str(&buf)?, &vec![Str::lit("Z")])?;
        let mut want: Bytes = Bytes::with_capacity(256);
        for _ in 0..64u64 {
            rt::push_byte(&mut want, b'y');
        }
        rt::push_bytes(&mut want, "Z\n".as_bytes());
        for _ in 0..130u64 {
            rt::push_byte(&mut want, b'w');
        }
        rt::push_bytes(&mut want, "Z\n".as_bytes());
        assert_eq!(&*out, &*bytes_to_str(&want)?);
        Ok(())
    });
}

#[test]
fn empty_file_operand_error_surfaces_as_ioerror_with_empty_path_never_outfault_stdout() {
    rt::testing::check(|| {
        let _layer_41 = rt::tasks::deterministic();
        let _layer_42 = rt::sys::SystemFs::provide();
        let _layer_43 = rt::sys::stdio::Null::provide();

        let args: Vec<Str> = vec![Str::lit("-f"), Str::lit("a"), Str::new()];
        let raw_args: Vec<Bytes> = raw_words(&args);
        let is_file_io: bool = match 'try_40: {
            let _ = match run_raw_words(&raw_args) {
                Ok(v) => v,
                Err(e) => break 'try_40 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(rt::OneOf3::A(IoError { path, .. })) => path == "",
            Err(rt::OneOf3::B(OutFault::BrokenPipe)) => false,
            Err(rt::OneOf3::B(OutFault::Io(..))) => false,
            Err(rt::OneOf3::C(RawFault::Usage)) => false,
            Err(rt::OneOf3::C(RawFault::BadUtf8(..))) => false,
        };
        assert!(is_file_io);
        assert_eq!(exec_raw_words(&raw_args), 2);
        Ok(())
    });
}

#[test]
fn non_utf_8_candidate_lines_match_cleanly_without_exit_2_and_preserve_raw_bytes_and_highlights() {
    rt::testing::check(|| {
        {
            let _layer_44 = rt::tasks::deterministic();
            let _layer_45 = rt::sys::SystemFs::provide();
            let _layer_46 = rt::sys::stdio::Capture::provide();

            // Repro: `printf 'good main\n\xff bad\n' | bfzf main` succeeds with `good main\n`.
            rt::sys::stdio::Capture::feed(b"good main\n\xff bad\n");
            let args1: Vec<Str> = vec![Str::lit("main")];
            assert_eq!(exec_str_words(&args1), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "good main\n");
            // Matching candidate containing raw non-UTF-8 bytes (0xff, truncated 0xc3 before 'm') is kept verbatim.
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed(b"\xff_main.c\n\xc3main.h\nother.c\n");
            let args2: Vec<Str> = vec![
                Str::lit("--no-sort"),
                Str::lit("--highlight"),
                Str::lit("main"),
            ];
            assert_eq!(exec_str_words(&args2), 0);
            let got: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
            let want: [u8; 39] = *b"\xff_\x1b[1;32mmain\x1b[0m.c\n\xc3\x1b[1;32mmain\x1b[0m.h\n";
            assert!(&got == &want);
            Ok(())
        }
    });
}

#[test]
fn fzf_or_queries_a_b_support_chaining_tight_precedence_over_and_negation_exact_and_highlights() {
    rt::testing::check(|| {
        let corpus: Str = Str::lit("alpha\nbeta\ngamma\ndelta\n");
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![Str::lit("--no-sort"), Str::lit("alpha | gamma")]
            )?,
            "alpha\ngamma\n"
        );
        assert_eq!(
            &*run_filter(&corpus, &vec![Str::lit("alpha | beta | gamma")])?,
            "alpha\ngamma\nbeta\n"
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![Str::lit("--no-sort"), Str::lit("alpha | beta | gamma")]
            )?,
            "alpha\nbeta\ngamma\n"
        );
        // `|` binds tighter than whitespace `AND`, matching `fzf`:
        // `foo bar | baz` == `foo AND (bar OR baz)`; `foo | qux bar` == `(foo OR qux) AND bar`.
        let pairs: Str = Str::lit("foo bar\nfoo baz\nqux bar\nqux baz\n");
        assert_eq!(
            &*run_filter(
                &pairs,
                &vec![Str::lit("--no-sort"), Str::lit("foo bar | baz")]
            )?,
            "foo bar\nfoo baz\n"
        );
        assert_eq!(
            &*run_filter(
                &pairs,
                &vec![Str::lit("--no-sort"), Str::lit("foo | qux bar")]
            )?,
            "foo bar\nqux bar\n"
        );
        // Negation inside OR, left-to-right first-matching alternative scoring, and `--exact`.
        assert_eq!(
            &*run_filter(
                "alpha\nbeta\ngamma\n",
                &vec![Str::lit("--no-sort"), Str::lit("!alpha | beta")]
            )?,
            "beta\ngamma\n"
        );
        assert_eq!(
            &*run_filter("foo_x\nfoobar\n", &vec![Str::lit("foo | foobar")])?,
            "foo_x\nfoobar\n"
        );
        assert_eq!(
            &*run_filter("foo_x\nfoobar\n", &vec![Str::lit("foobar | foo")])?,
            "foobar\nfoo_x\n"
        );
        assert_eq!(
            &*run_filter(
                "foobar\nbazqux\nf_o_o\n",
                &vec![
                    Str::lit("--exact"),
                    Str::lit("--no-sort"),
                    Str::lit("foo | baz")
                ]
            )?,
            "foobar\nbazqux\n"
        );
        // Leading, trailing, consecutive, and glued `|` tokens match `fzf`.
        assert_eq!(&*run_filter("a|b\na\nb\n", &vec![Str::lit("|")])?, "a|b\n");
        assert_eq!(
            &*run_filter("a|b\na\nb\n", &vec![Str::lit("| b")])?,
            "a|b\n"
        );
        assert_eq!(
            &*run_filter("a|b\na\nb\n", &vec![Str::lit("--no-sort"), Str::lit("a |")])?,
            "a|b\na\n"
        );
        assert_eq!(
            &*run_filter(
                "ab\n|b\na\nb\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | | b")]
            )?,
            "ab\n|b\n"
        );
        assert_eq!(
            &*run_filter("alpha|beta\nalpha\nbeta\n", &vec![Str::lit("alpha|beta")])?,
            "alpha|beta\n"
        );
        // Highlight paints only the winning alternative of each OR-group.
        assert_eq!(
            &*run_filter(
                "alpha beta\n",
                &vec![Str::lit("--highlight"), Str::lit("alpha | beta")]
            )?,
            "\x1b[1;32malpha\x1b[0m beta\n"
        );
        Ok(())
    });
}

#[test]
fn parallel_scoring_keeps_absolute_offsets_across_crlf_long_lines_and_local_heap_ties() {
    rt::testing::check(|| {
        let mut text = Bytes::new();
        for i in 0u64..200 {
            rt::push_bytes(
                &mut text,
                rt::text(&[&"src/controller_", &i, &"\r\n"]).as_bytes(),
            );
            rt::push_bytes(
                &mut text,
                rt::text(&[&"controller_extra_", &i, &"\n"]).as_bytes(),
            );
        }
        for _ in 0u64..8_192 {
            rt::push_byte(&mut text, b'x');
        }
        rt::push_bytes(&mut text, "controller\ncontroller".as_bytes());
        let plan = compile_query(
            "controller",
            heme_fuzzy::CaseMode::Smart,
            b'\n',
            &text,
            false,
        );
        let part = Records {
            pos: 0,
            stop: text.len() as u64,
        };
        let mut serial = collect_hits(&text, &plan, heme_fuzzy::CaseMode::Smart, b'\n', part, 0);
        {
            let all = parallel_hits(
                &text,
                &plan,
                heme_fuzzy::CaseMode::Smart,
                b'\n',
                0,
                MAX_JOBS,
            );
            assert!(all.len() == serial.len() && all.len() == 402);
            for i in 0..serial.len() as u64 {
                assert!(
                    all[i as usize].start == serial[i as usize].start
                        && hit_raw_end(all[i as usize]) == hit_raw_end(serial[i as usize])
                        && all[i as usize].score == serial[i as usize].score
                );
            }
            let mut local = parallel_hits(
                &text,
                &plan,
                heme_fuzzy::CaseMode::Smart,
                b'\n',
                3,
                MAX_JOBS,
            );
            let mut expected =
                collect_hits(&text, &plan, heme_fuzzy::CaseMode::Smart, b'\n', part, 3);
            assert!(local.len() == 3 && expected.len() == 3);
            let tv = &text[..];
            sort_hits_by_rank(tv, b'\n', &mut serial);
            sort_hits_by_rank(tv, b'\n', &mut local);
            sort_hits_by_rank(tv, b'\n', &mut expected);
            for i in 0u64..3 {
                assert!(
                    local[i as usize].start == expected[i as usize].start
                        && hit_raw_end(local[i as usize]) == hit_raw_end(expected[i as usize])
                        && local[i as usize].score == expected[i as usize].score
                );
                assert!(
                    local[i as usize].start == serial[i as usize].start
                        && hit_raw_end(local[i as usize]) == hit_raw_end(serial[i as usize])
                        && local[i as usize].score == serial[i as usize].score
                );
            }
            Ok(())
        }
    });
}

pub(crate) fn sort_hits_by_rank(text: &[u8], sep: u8, hits: &mut Vec<heme_fuzzy::ScanHit>) {
    rt::sure(rt::vec_::sort_unstable_by(
        hits,
        |&a, &b| -> Result<_, std::convert::Infallible> {
            match b.score.cmp(&a.score) {
                Ordering::Equal => match hit_mlen(a).cmp(&hit_mlen(b)) {
                    Ordering::Equal => Ok(a.start.cmp(&b.start)),
                    other => Ok(other),
                },
                other => Ok(other),
            }
        },
    ));
}

pub(crate) fn assert_top_4097(buf: &[u8], got: &mut Vec<heme_fuzzy::ScanHit>) {
    assert_eq!(got.len() as u64, 4_097);
    rt::sure(rt::vec_::sort_unstable_by(
        got,
        |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.start.cmp(&b.start)) },
    ));
    for i in 0u64..4_096 {
        let s: u64 = 12_000 + i * 2;
        let h: heme_fuzzy::ScanHit = got[i as usize];
        assert!(h.start == s && hit_raw_end(h) == s + 1 && h.score == 32);
        assert!(&buf[h.start as usize..hit_raw_end(h) as usize] == b"q");
    }
    let last: heme_fuzzy::ScanHit = got[4_096];
    assert!(last.start == 20_192 && hit_raw_end(last) == 20_194 && last.score == 32);
    assert!(&buf[last.start as usize..hit_raw_end(last) as usize] == b"qa");
}

#[test]
fn crlf_candidate_bytes_are_preserved_verbatim_on_output_while_anchors_still_match_cleanly() {
    rt::testing::check(|| {
        let crlf: Str = Str::lit("alpha\r\nbeta\r\n");
        assert_eq!(&*run_filter(&crlf, &vec![Str::lit("beta")])?, "beta\r\n");
        assert_eq!(
            &*run_filter(&crlf, &vec![Str::lit("--no-sort"), Str::lit("beta")])?,
            "beta\r\n"
        );
        assert_eq!(&*run_filter(&crlf, &vec![Str::new()])?, "alpha\r\nbeta\r\n");
        assert_eq!(&*run_filter(&crlf, &vec![Str::lit("beta$")])?, "beta\r\n");
        assert_eq!(&*run_filter(&crlf, &vec![Str::lit("^beta$")])?, "beta\r\n");
        assert_eq!(&*run_filter(&crlf, &vec![Str::lit("!alpha")])?, "beta\r\n");
        assert_eq!(
            &*run_filter(&crlf, &vec![Str::lit("--highlight"), Str::lit("beta$")])?,
            "\x1b[1;32mbeta\x1b[0m\r\n"
        );
        assert_eq!(
            &*run_filter(&crlf, &vec![Str::lit("--print0"), Str::lit("beta")])?,
            "beta\r\0"
        );
        let scored: Str = run_filter(&crlf, &vec![Str::lit("--score"), Str::lit("beta")])?;
        assert!(
            scored == "116\tbeta\r\n"
                && scored == oracle_filter(&crlf, &vec![Str::lit("--score"), Str::lit("beta")])?
        );
        Ok(())
    });
}

#[test]
fn smart_case_literal_skip_does_not_drop_inverse_only_fold_targets_like_for() {
    rt::testing::check(|| {
        assert_eq!(&*run_filter("ẞ\n", &vec![Str::lit("ß")])?, "ẞ\n");
        assert_eq!(
            &*run_filter("foo\nbarẞ\nbaz\n", &vec![Str::lit("ß")])?,
            "barẞ\n"
        );
        Ok(())
    });
}

#[test]
fn bounded_top_k_stays_active_past_4096_in_serial_and_parallel_paths_and_caps_initial_reserve_for_u64_max()
 {
    rt::testing::check(|| {
        let mut buf: Bytes = Bytes::with_capacity(40_960);
        for _ in 0..3_000u64 {
            rt::push_bytes(&mut buf, "qaa\n".as_bytes());
        }
        for _ in 0..4_096u64 {
            rt::push_bytes(&mut buf, "q\n".as_bytes());
        }
        rt::push_bytes(&mut buf, "qa\n".as_bytes());
        for _ in 0..3_000u64 {
            rt::push_bytes(&mut buf, "qaa\n".as_bytes());
        }
        let corpus: Str = bytes_to_str(&buf)?;
        let total: u64 = 10_097;
        let mut want: Bytes = Bytes::with_capacity(8_195);
        for _ in 0..4_096u64 {
            rt::push_bytes(&mut want, "q\n".as_bytes());
        }
        rt::push_bytes(&mut want, "qa\n".as_bytes());
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("-j"),
                    Str::lit("1"),
                    Str::lit("--limit"),
                    Str::lit("4097"),
                    Str::lit("q")
                ]
            )?,
            &*bytes_to_str(&want)?
        );
        let plan: QueryPlan = compile_query("q", heme_fuzzy::CaseMode::Smart, b'\n', &buf, false);
        let part: Records = Records {
            pos: 0,
            stop: buf.len() as u64,
        };
        let mut serial: Vec<heme_fuzzy::ScanHit> =
            collect_hits(&buf, &plan, heme_fuzzy::CaseMode::Smart, b'\n', part, 4_097);
        assert_top_4097(&buf, &mut serial);
        // `cap > 0` returns unsorted heap order (concatenated per-worker heaps when `size <= cap`);
        // `filter_text` sorts before emitting.
        let mut serial_all: Vec<heme_fuzzy::ScanHit> =
            collect_hits(&buf, &plan, heme_fuzzy::CaseMode::Smart, b'\n', part, 0);
        assert_eq!(serial_all.len() as u64, total);
        sort_hits_by_rank(&buf, b'\n', &mut serial_all);
        let mut serial_max: Vec<heme_fuzzy::ScanHit> = collect_hits(
            &buf,
            &plan,
            heme_fuzzy::CaseMode::Smart,
            b'\n',
            part,
            u64::MAX,
        );
        assert_eq!(serial_max.len() as u64, total);
        sort_hits_by_rank(&buf, b'\n', &mut serial_max);
        {
            let mut par: Vec<heme_fuzzy::ScanHit> =
                parallel_hits(&buf, &plan, heme_fuzzy::CaseMode::Smart, b'\n', 4_097, 2);
            assert_top_4097(&buf, &mut par);
            let mut par_max: Vec<heme_fuzzy::ScanHit> =
                parallel_hits(&buf, &plan, heme_fuzzy::CaseMode::Smart, b'\n', u64::MAX, 2);
            assert_eq!(par_max.len() as u64, total);
            sort_hits_by_rank(&buf, b'\n', &mut par_max);
            for i in 0u64..total {
                assert!(
                    par_max[i as usize].start == serial_max[i as usize].start
                        && hit_raw_end(par_max[i as usize]) == hit_raw_end(serial_max[i as usize])
                        && par_max[i as usize].score == serial_max[i as usize].score
                );
                assert!(
                    serial_max[i as usize].start == serial_all[i as usize].start
                        && hit_raw_end(serial_max[i as usize])
                            == hit_raw_end(serial_all[i as usize])
                        && serial_max[i as usize].score == serial_all[i as usize].score
                );
            }
        }
        assert_eq!(
            &*run_filter(
                "qaa\nq\n",
                &vec![
                    Str::lit("-j"),
                    Str::lit("1"),
                    Str::lit("--limit"),
                    Str::lit("18446744073709551615"),
                    Str::lit("q")
                ]
            )?,
            "q\nqaa\n"
        );
        assert_eq!(
            &*run_filter(
                "qaa\nq\n",
                &vec![
                    Str::lit("-j"),
                    Str::lit("4"),
                    Str::lit("--limit"),
                    Str::lit("18446744073709551615"),
                    Str::lit("q")
                ]
            )?,
            "q\nqaa\n"
        );
        Ok(())
    });
}

#[test]
fn bfzf_completions_emits_the_generated_shell_script_verbatim_and_rejects_bad_or_missing_shells() {
    rt::testing::check(|| {
        let want_bash: Str = heme_cli::complete(&bfzf_spec(), heme_cli::Shell::Bash);
        let want_zsh: Str = heme_cli::complete(&bfzf_spec(), heme_cli::Shell::Zsh);
        let want_fish: Str = heme_cli::complete(&bfzf_spec(), heme_cli::Shell::Fish);
        let want_help: Str =
            heme_cli::help(&bfzf_spec(), heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long);
        assert!(want_help.contains("--completions"));
        assert!(want_bash != want_help && want_bash.starts_with("# bash completion for hfzf"));
        assert!(
            (if let Some(o) = parsed(&vec![Str::lit("--completions"), Str::lit("bash")])
                && let Task::Completion(script) = &o.task
                && *script == want_bash
            {
                true
            } else {
                false
            })
        );
        assert!(
            (if let Some(o) = parsed(&vec![Str::lit("--completions=bash")])
                && let Task::Completion(script) = &o.task
                && *script == want_bash
            {
                true
            } else {
                false
            })
        );
        assert!(matches!(parsed(&vec![Str::lit("--completions")]), None));
        assert!(matches!(
            parsed(&vec![Str::lit("--completions"), Str::lit("bogus")]),
            None
        ));
        assert!(matches!(
            parsed(&vec![Str::lit("--completions=bogus")]),
            None
        ));
        {
            let _layer_57 = rt::tasks::deterministic();
            let _layer_58 = rt::sys::SystemFs::provide();
            let _layer_59 = rt::sys::stdio::Capture::provide();

            let sep_bash: Vec<Str> = vec![Str::lit("--completions"), Str::lit("bash")];
            assert_eq!(exec_str_words(&sep_bash), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want_bash);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            let eq_bash: Vec<Str> = vec![Str::lit("--completions=bash")];
            assert_eq!(exec_str_words(&eq_bash), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want_bash);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            let sep_zsh: Vec<Str> = vec![Str::lit("--completions"), Str::lit("zsh")];
            assert_eq!(exec_str_words(&sep_zsh), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want_zsh);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::clear_stderr();
            let eq_fish: Vec<Str> = vec![Str::lit("--completions=fish")];
            assert_eq!(exec_str_words(&eq_fish), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, &*want_fish);
            assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "");
        }
        {
            let _layer_60 = rt::tasks::deterministic();
            let _layer_61 = rt::sys::SystemFs::provide();
            let _layer_62 = rt::sys::stdio::BrokenPipe::provide();

            let sep_bash: Vec<Str> = vec![Str::lit("--completions"), Str::lit("bash")];
            assert_eq!(exec_str_words(&sep_bash), 0);
        }
        {
            let _layer_66 = rt::sim::SimDisk::provide();

            {
                let _layer_63 = rt::tasks::deterministic();
                let _layer_64 = rt::sys::SimFs::provide();
                let _layer_65 = rt::sys::stdio::Full::provide();

                let sep_bash: Vec<Str> = vec![Str::lit("--completions"), Str::lit("bash")];
                assert_eq!(exec_str_words(&sep_bash), 2);
                Ok(())
            }
        }
    });
}

#[test]
fn or_preserves_pending_state_across_discarded_marker_tokens_without_merging_consecutive_bars_fzf_0_75_0()
 {
    rt::testing::check(|| {
        let tri: Str = Str::lit("a\nb\na b\n");
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ^ b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ! b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ' b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(
                &tri,
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("a | ^ b")
                ]
            )?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ^ | b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ! | b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ' | b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ^ ^ b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(
                &tri,
                &vec![Str::lit("--no-sort"), Str::lit("a | ^ | ^ | b")]
            )?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ^$ b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | !^$ b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | '$ b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | !'$ b")])?,
            &*tri
        );
        // Lone `$` stays a literal `$` term, so `a | $ b` is `(a OR '$') AND b`, while `a | $ | b` is `a OR '$' OR b`.
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | $ b")])?,
            "a b\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\n$ b\na b\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | $ b")]
            )?,
            "$ b\na b\n"
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | $ | b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(
                "a\nb\n$\nx\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | $ | b")]
            )?,
            "a\nb\n$\n"
        );
        // Consecutive `|` turns the second bar literal; a discarded marker before a second `|` separates the two bars.
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | | b")])?,
            "a b\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\na b\n| b\n|\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | | b")]
            )?,
            "a b\n| b\n"
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ^ | | b")])?,
            "a b\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\na b\n| b\n|\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | ^ | | b")]
            )?,
            "a b\n| b\n"
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | | | b")])?,
            &*tri
        );
        assert_eq!(
            &*run_filter(
                "a\nb\n|\nx\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | | | b")]
            )?,
            "a\nb\n|\n"
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | | ^ b")])?,
            "a b\n"
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | | ^ | b")])?,
            &*tri
        );
        // Leading, trailing, and marker-before-bar edge cases.
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("| a")])?,
            ""
        );
        assert_eq!(
            &*run_filter(
                "a\na |\n| b\n",
                &vec![Str::lit("--no-sort"), Str::lit("| a")]
            )?,
            "a |\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\n|\na |\n",
                &vec![Str::lit("--no-sort"), Str::lit("| | a")]
            )?,
            "a\n|\na |\n"
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a |")])?,
            "a\na b\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\n|\na |\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | |")]
            )?,
            "a\n|\na |\n"
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ^")])?,
            "a\na b\n"
        );
        assert_eq!(
            &*run_filter(&tri, &vec![Str::lit("--no-sort"), Str::lit("a | ^ |")])?,
            "a\na b\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\na b\n| b\n",
                &vec![Str::lit("--no-sort"), Str::lit("^ | b")]
            )?,
            "| b\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\na b\n| b\n",
                &vec![Str::lit("--no-sort"), Str::lit("| ^ b")]
            )?,
            "| b\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\n|\n| b\n",
                &vec![Str::lit("--no-sort"), Str::lit("| ^ | b")]
            )?,
            "b\n|\n| b\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\nc\na b\na c\nb c\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | ^ b c")]
            )?,
            "a c\nb c\n"
        );
        assert_eq!(
            &*run_filter(
                "a\nb\nc\na b\na c\nb c\n",
                &vec![Str::lit("--no-sort"), Str::lit("a b | ^ c")]
            )?,
            "a b\na c\n"
        );
        let (t_or, g_or) = parse_query_groups("a | ^ b", false);
        assert!(t_or.len() == 2 && g_or.len() == 1 && g_or[0].len == 2);
        let (t_or2, g_or2) = parse_query_groups("a | ^ | b", false);
        assert!(t_or2.len() == 2 && g_or2.len() == 1 && g_or2[0].len == 2);
        let (t_dbl, g_dbl) = parse_query_groups("a | | b", false);
        assert!(t_dbl.len() == 3 && g_dbl.len() == 2 && g_dbl[0].len == 2 && g_dbl[1].len == 1);
        let (t_mix, g_mix) = parse_query_groups("a | ^ | | b", false);
        assert!(t_mix.len() == 3 && g_mix.len() == 2 && g_mix[0].len == 2 && g_mix[1].len == 1);
        let (t_dol, g_dol) = parse_query_groups("a | $ b", false);
        assert!(t_dol.len() == 3 && g_dol.len() == 2 && g_dol[0].len == 2 && g_dol[1].len == 1);
        Ok(())
    });
}

#[test]
fn bfzf_decodes_escaped_spaces_and_preserves_literal_backslashes_and_pipes_like_fzf_0_75_0() {
    rt::testing::check(|| {
        {
            let _layer_67 = rt::tasks::deterministic();
            let _layer_68 = rt::sys::SystemFs::provide();
            let _layer_69 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("foo bar\n");
            let q: Vec<Str> = vec![Str::lit("foo\\ bar")];
            assert_eq!(exec_str_words(&q), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "foo bar\n");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text("a\nb\na b\n");
            let miss_bar: Vec<Str> = vec![Str::lit("| a")];
            assert_eq!(exec_str_words(&miss_bar), 1);
        }
        assert_eq!(
            &*run_filter(
                "foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n",
                &vec![Str::lit("--no-sort"), Str::lit("foo\\ bar")]
            )?,
            "foo bar\nfxoxo bxaxr\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n",
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("foo\\ bar")
                ]
            )?,
            "foo bar\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\nfxoxo bxaxr\nfoo\\ bar\nbar foo\n",
                &vec![Str::lit("--no-sort"), Str::lit("'foo\\ bar")]
            )?,
            "foo bar\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\nfxoxo bxaxr\nbar foo\n",
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("'foo\\ bar")
                ]
            )?,
            "foo bar\nfxoxo bxaxr\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\nx foo bar y\nxfoo bar\nfoo barx\n_foo bar_\n",
                &vec![Str::lit("--no-sort"), Str::lit("'foo\\ bar'")]
            )?,
            "foo bar\nx foo bar y\n_foo bar_\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n",
                &vec![Str::lit("--no-sort"), Str::lit("!foo\\ bar")]
            )?,
            "bar foo\nfoobar\nfxoxo bxaxr\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n",
                &vec![Str::lit("--no-sort"), Str::lit("!'foo\\ bar")]
            )?,
            "bar foo\nfoobar\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\nxfoo bar\nfoo barx\nfoo\\ bar\n",
                &vec![Str::lit("--no-sort"), Str::lit("^foo\\ bar$")]
            )?,
            "foo bar\n"
        );
        assert_eq!(
            &*run_filter(
                "foo\\ bar\nfoo bar\nbar foo\\\n",
                &vec![Str::lit("--no-sort"), Str::lit("foo\\\\ bar")]
            )?,
            "foo\\ bar\n"
        );
        assert_eq!(
            &*run_filter(
                "foo\\ bar\nfoo bar\nbar foo\\\n",
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("foo\\\\ bar")
                ]
            )?,
            "foo\\ bar\n"
        );
        assert_eq!(
            &*run_filter(
                "foo\\tbar\nfoo\tbar\nfootbar\n",
                &vec![Str::lit("--no-sort"), Str::lit("foo\\tbar")]
            )?,
            "foo\\tbar\n"
        );
        assert_eq!(
            &*run_filter(
                "foo\\\nfoo\nfoo \n",
                &vec![Str::lit("--no-sort"), Str::lit("foo\\")]
            )?,
            "foo\\\n"
        );
        assert_eq!(
            &*run_filter(
                "a \\| b\na | b\na\nb\n\\| a b\n",
                &vec![Str::lit("--no-sort"), Str::lit("a \\| b")]
            )?,
            "a \\| b\n\\| a b\n"
        );
        assert_eq!(
            &*run_filter(
                "a | b\na |\\ b\n| b a\na\nb\na b\n",
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("a |\\ b")
                ]
            )?,
            "a | b\n| b a\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\nbar foo\nbaz qux\nqux baz\nfoo qux\n",
                &vec![Str::lit("--no-sort"), Str::lit("foo\\ bar | baz\\ qux")]
            )?,
            "foo bar\nbaz qux\n"
        );
        assert_eq!(
            &*run_filter(
                "a b\n b\nb\na\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | \\  b")]
            )?,
            "a b\n b\n"
        );
        assert_eq!(
            &*run_filter(
                "a \na b\na\nb\n",
                &vec![Str::lit("--no-sort"), Str::lit("a\\  | b")]
            )?,
            "a \na b\nb\n"
        );
        assert_eq!(
            &*run_filter(
                " \na b\nab\n",
                &vec![Str::lit("--no-sort"), Str::lit("\\ ")]
            )?,
            " \na b\n"
        );
        assert_eq!(
            &*run_filter(
                " \na b\nab\n",
                &vec![Str::lit("--no-sort"), Str::lit("'\\ ")]
            )?,
            " \na b\n"
        );
        assert_eq!(
            &*run_filter(
                " \na b\na  b\na   b\n",
                &vec![Str::lit("--no-sort"), Str::lit("'\\ '")]
            )?,
            " \na   b\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\nfoo  bar\nbar foo \nfoobar\n",
                &vec![Str::lit("--no-sort"), Str::lit("foo\\  bar")]
            )?,
            "foo bar\nfoo  bar\nbar foo \n"
        );
        assert_eq!(
            &*run_filter(
                "a\n| b\nb\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | |\\ b")]
            )?,
            "a\n| b\n"
        );
        assert_eq!(
            &*run_filter(
                "a\n b\nb\n",
                &vec![Str::lit("--no-sort"), Str::lit("a | \\ b")]
            )?,
            "a\n b\n"
        );
        assert_eq!(
            &*run_filter(
                "café bar\ncafé\\ bar\nbar café\n",
                &vec![
                    Str::lit("--no-sort"),
                    Str::lit("--exact"),
                    Str::lit("café\\ bar")
                ]
            )?,
            "café bar\n"
        );
        assert_eq!(
            &*run_filter(
                "foo bar\n",
                &vec![Str::lit("--highlight"), Str::lit("foo\\ bar")]
            )?,
            "\x1b[1;32mfoo bar\x1b[0m\n"
        );
        let (t_bs, g_bs) = parse_query_groups("a |\\ b", false);
        assert!(t_bs.len() == 2 && g_bs.len() == 2 && t_bs[0].text == "a" && t_bs[1].text == "| b");
        let (t_or, g_or) = parse_query_groups("foo\\ bar | baz\\ qux", false);
        assert!(
            t_or.len() == 2
                && g_or.len() == 1
                && t_or[0].text == "foo bar"
                && t_or[1].text == "baz qux"
        );
        Ok(())
    });
}

#[test]
fn folded_ascii_s_k_query_scoring_and_highlight_stay_independent_of_unrelated_non_ascii_records() {
    rt::testing::check(|| {
        let mut long_buf: Bytes = Bytes::with_capacity(4_200);
        rt::push_byte(&mut long_buf, b's');
        for _ in 0u64..2_048 {
            rt::push_bytes(&mut long_buf, "\u{00e9}".as_bytes());
        }
        rt::push_bytes(&mut long_buf, "/skxsxk".as_bytes());
        let long_line: Str = bytes_to_str(&long_buf)?;
        let two: Str = rt::text(&[&long_line, &"\nxsk\n"]);
        let three: Str = rt::text(&[&long_line, &"\nxsk\n\u{017f}\n"]);
        let want_top: Str = rt::text(&[&"54\t", &long_line, &"\n"]);
        let got_two: Str = run_filter(
            &two,
            &vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("1"),
                Str::lit("sk"),
            ],
        )?;
        let got_three: Str = run_filter(
            &three,
            &vec![
                Str::lit("--score"),
                Str::lit("--limit"),
                Str::lit("1"),
                Str::lit("sk"),
            ],
        )?;
        assert_eq!(&*got_two, &*want_top);
        assert_eq!(&*got_three, &*want_top);
        assert_eq!(
            &*got_two,
            &*oracle_filter(
                &two,
                &vec![
                    Str::lit("--score"),
                    Str::lit("--limit"),
                    Str::lit("1"),
                    Str::lit("sk")
                ]
            )?
        );
        assert_eq!(
            &*got_three,
            &*oracle_filter(
                &three,
                &vec![
                    Str::lit("--score"),
                    Str::lit("--limit"),
                    Str::lit("1"),
                    Str::lit("sk")
                ]
            )?
        );
        let mut hl_buf: Bytes = Bytes::with_capacity(4_220);
        rt::push_bytes(&mut hl_buf, "54\ts".as_bytes());
        for _ in 0u64..2_048 {
            rt::push_bytes(&mut hl_buf, "\u{00e9}".as_bytes());
        }
        rt::push_bytes(&mut hl_buf, "/\x1b[1;32msk\x1b[0mxsxk\n".as_bytes());
        let want_hl: Str = bytes_to_str(&hl_buf)?;
        assert_eq!(
            &*run_filter(
                &two,
                &vec![
                    Str::lit("--score"),
                    Str::lit("--highlight"),
                    Str::lit("--limit"),
                    Str::lit("1"),
                    Str::lit("sk")
                ]
            )?,
            &*want_hl
        );
        assert_eq!(
            &*run_filter(
                &three,
                &vec![
                    Str::lit("--score"),
                    Str::lit("--highlight"),
                    Str::lit("--limit"),
                    Str::lit("1"),
                    Str::lit("sk")
                ]
            )?,
            &*want_hl
        );
        Ok(())
    });
}

#[test]
fn long_case_sensitive_exact_query_past_64_bytes_reuses_cached_matcher_kmp_slot_across_records() {
    rt::testing::check(|| {
        let mut nb: Bytes = Bytes::with_capacity(65);
        for _ in 0u64..65 {
            rt::push_byte(&mut nb, b'a');
        }
        let needle: Str = bytes_to_str(&nb)?;
        let mut miss_b: Bytes = Bytes::with_capacity(64);
        for _ in 0u64..64 {
            rt::push_byte(&mut miss_b, b'a');
        }
        let miss: Str = bytes_to_str(&miss_b)?;
        let hit: Str = rt::text(&[&"xx", &needle, &"yy"]);
        let corpus: Str = rt::text(&[&miss, &"\n", &hit, &"\n", &needle, &"\n", &miss, &"b\n"]);
        let want_scored: Str = oracle_filter(
            &corpus,
            &vec![
                Str::lit("+i"),
                Str::lit("--exact"),
                Str::lit("--score"),
                needle.clone(),
            ],
        )?;
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("+i"),
                    Str::lit("--exact"),
                    Str::lit("--score"),
                    needle.clone()
                ]
            )?,
            &*want_scored
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("+i"),
                    Str::lit("--exact"),
                    Str::lit("--no-sort"),
                    needle.clone()
                ]
            )?,
            &*rt::text(&[&hit, &"\n", &needle, &"\n"])
        );
        assert_eq!(
            &*run_filter(
                &corpus,
                &vec![
                    Str::lit("+i"),
                    Str::lit("--exact"),
                    Str::lit("--no-sort"),
                    Str::lit("--highlight"),
                    needle.clone()
                ]
            )?,
            &*rt::text(&[
                &"xx\x1b[1;32m",
                &needle,
                &"\x1b[0myy\n\x1b[1;32m",
                &needle,
                &"\x1b[0m\n"
            ])
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[&needle, &"\n"]),
                &vec![
                    Str::lit("+i"),
                    Str::lit("--exact"),
                    Str::lit("--no-sort"),
                    rt::text(&[&"!", &needle])
                ]
            )?,
            ""
        );
        Ok(())
    });
}

#[test]
fn anchored_terms_trim_unicode_whitespace_like_fzf_0_75_0_while_preserving_raw_output_and_highlight_offsets()
 {
    rt::testing::check(|| {
        let padded: Str =
            Str::lit(" foo \n\tfoo\t\n\u{00a0}foo\u{00a0}\n foo bar \n  foo\n foo  \nfoo\n   \n");
        assert_eq!(
            &*run_filter(&padded, &vec![Str::lit("--no-sort"), Str::lit("^foo")])?,
            " foo \n\tfoo\t\n\u{00a0}foo\u{00a0}\n foo bar \n  foo\n foo  \nfoo\n"
        );
        assert_eq!(
            &*run_filter(&padded, &vec![Str::lit("--no-sort"), Str::lit("foo$")])?,
            " foo \n\tfoo\t\n\u{00a0}foo\u{00a0}\n  foo\n foo  \nfoo\n"
        );
        assert_eq!(
            &*run_filter(&padded, &vec![Str::lit("--no-sort"), Str::lit("^foo$")])?,
            " foo \n\tfoo\t\n\u{00a0}foo\u{00a0}\n  foo\n foo  \nfoo\n"
        );
        assert_eq!(
            &*run_filter(&padded, &vec![Str::lit("--no-sort"), Str::lit("!^foo$")])?,
            " foo bar \n   \n"
        );
        assert_eq!(
            &*run_filter(
                &padded,
                &vec![Str::lit("--no-sort"), Str::lit("^foo\\ bar$")]
            )?,
            " foo bar \n"
        );
        // Leading/trailing whitespace in the term itself disables trimming on that edge only.
        assert_eq!(
            &*run_filter(&padded, &vec![Str::lit("--no-sort"), Str::lit("^\\ foo")])?,
            " foo \n foo bar \n foo  \n"
        );
        assert_eq!(
            &*run_filter(
                " foo \n foo  \nfoo \nfoo  \nfoo\n",
                &vec![Str::lit("--no-sort"), Str::lit("^foo\\ $")]
            )?,
            " foo \nfoo \n"
        );
        assert_eq!(
            &*run_filter(
                "foo \nfoo  \n foo \nfoo\n",
                &vec![Str::lit("--no-sort"), Str::lit("foo\\ $")]
            )?,
            "foo \n foo \n"
        );
        assert_eq!(
            &*run_filter(
                " \n  \n\t\n",
                &vec![Str::lit("--no-sort"), Str::lit("^\\ $")]
            )?,
            " \n"
        );
        assert_eq!(
            &*run_filter(
                "\u{00a0}foo\n \u{00a0}foo\nfoo\n",
                &vec![Str::lit("--no-sort"), Str::lit("^\u{00a0}foo")]
            )?,
            "\u{00a0}foo\n"
        );
        // Other Unicode White_Space scalars (VT, FF, CR, EM SPACE, IDEOGRAPHIC SPACE, embedded LF under --read0).
        assert_eq!(
            &*run_filter(
                "\u{000b}foo\u{000c}\n\rfoo\r\n\u{2003}foo\u{3000}\n",
                &vec![Str::lit("--no-sort"), Str::lit("^foo$")]
            )?,
            "\u{000b}foo\u{000c}\n\rfoo\r\n\u{2003}foo\u{3000}\n"
        );
        assert_eq!(
            &*run_filter(
                "\nfoo\n\0 foo\0",
                &vec![
                    Str::lit("--read0"),
                    Str::lit("--print0"),
                    Str::lit("--no-sort"),
                    Str::lit("^foo$")
                ]
            )?,
            "\nfoo\n\0 foo\0"
        );
        // Non-White_Space characters (U+001C, U+FEFF) are not trimmed.
        assert_eq!(
            &*run_filter(
                "\u{001c}foo\n\u{feff}foo\n",
                &vec![Str::lit("--no-sort"), Str::lit("^foo$")]
            )?,
            ""
        );
        // Sorted mode also trims anchors, preserves raw output bytes, and breaks score ties by record length.
        assert_eq!(
            &*run_filter(" foo  \nfoo\n foo \n", &vec![Str::lit("^foo$")])?,
            "foo\n foo \n foo  \n"
        );
        // Highlight spans map back into the original untrimmed record (including multibyte padding and Kelvin fold).
        assert!(emits_eq("^foo$", " foo \n", " \x1b[1;32mfoo\x1b[0m \n"));
        assert!(emits_eq("^foo$", "\tfoo\t\n", "\t\x1b[1;32mfoo\x1b[0m\t\n"));
        assert!(emits_eq(
            "^foo$",
            "\u{00a0}foo\u{00a0}\n",
            "\u{00a0}\x1b[1;32mfoo\x1b[0m\u{00a0}\n"
        ));
        assert!(emits_eq(
            "^foo",
            " foo bar \n",
            " \x1b[1;32mfoo\x1b[0m bar \n"
        ));
        assert!(emits_eq(
            "bar$",
            " foo bar \n",
            " foo \x1b[1;32mbar\x1b[0m \n"
        ));
        assert!(emits_eq("^\\ foo", " foo \n", "\x1b[1;32m foo\x1b[0m \n"));
        assert!(emits_eq("^foo\\ $", " foo \n", " \x1b[1;32mfoo \x1b[0m\n"));
        assert!(emits_eq(
            "^k$",
            "\u{00a0}\u{212a}\u{00a0}\n",
            "\u{00a0}\x1b[1;32m\u{212a}\x1b[0m\u{00a0}\n"
        ));
        assert!(emits_eq("^foo$", "\rfoo\r\n", "\r\x1b[1;32mfoo\x1b[0m\r\n"));
        // Invalid UTF-8 stops trimming on both edges instead of being skipped; all-miss exits 1.
        {
            let _layer_74 = rt::tasks::deterministic();
            let _layer_75 = rt::sys::SystemFs::provide();
            let _layer_76 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed(b" \xfffoo\n \tfoo\n");
            let qp: Vec<Str> = vec![Str::lit("--no-sort"), Str::lit("^foo")];
            assert_eq!(exec_str_words(&qp), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, " \tfoo\n");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed(b"foo\xff \nfoo \n");
            let qs: Vec<Str> = vec![Str::lit("--no-sort"), Str::lit("foo$")];
            assert_eq!(exec_str_words(&qs), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "foo \n");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed(b"foo\xc2\xa0\x80\nfoo\xc2\xa0\n");
            assert_eq!(exec_str_words(&qs), 0);
            assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "foo\u{00a0}\n");
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text("   \n");
            let qw: Vec<Str> = vec![Str::lit("^foo$")];
            assert_eq!(exec_str_words(&qw), 1);
            Ok(())
        }
    });
}

#[test]
fn conflicting_0_and_n_short_flags_fail_closed_with_exit_2_while_read0_and_limit_work() {
    rt::testing::check(|| {
        assert!(matches!(parsed(&vec![Str::lit("-0"), Str::lit("a")]), None));
        assert!(matches!(
            parsed(&vec![Str::lit("-n"), Str::lit("1"), Str::lit("a")]),
            None
        ));
        assert!(matches!(
            parsed(&vec![Str::lit("-n1"), Str::lit("a")]),
            None
        ));
        assert!(matches!(
            parsed(&vec![Str::lit("-i0"), Str::lit("a")]),
            None
        ));
        let usage: Str = Str::lit("hfzf: bad arguments; see hfzf --help\n");
        // Stdio.Capture.feed appends and has no clear_stdin; give each rejected call a fresh tape
        // because exit 2 returns before reading stdin.
        {
            let _layer_77 = rt::tasks::deterministic();
            let _layer_78 = rt::sys::SystemFs::provide();
            let _layer_79 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed(b"a\x00b\x00");
            let bad0: Vec<Str> = vec![Str::lit("-0"), Str::lit("a")];
            assert_eq!(exec_str_words(&bad0), 2);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == ""
                    && rt::sys::stdio::Capture::stderr_text()? == usage
            );
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 4);
        }
        {
            let _layer_80 = rt::tasks::deterministic();
            let _layer_81 = rt::sys::SystemFs::provide();
            let _layer_82 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("a\nab\n");
            let badn: Vec<Str> = vec![Str::lit("-n"), Str::lit("1"), Str::lit("a")];
            assert_eq!(exec_str_words(&badn), 2);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == ""
                    && rt::sys::stdio::Capture::stderr_text()? == usage
            );
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 5);
        }
        {
            let _layer_83 = rt::tasks::deterministic();
            let _layer_84 = rt::sys::SystemFs::provide();
            let _layer_85 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("a\nab\n");
            let badn1: Vec<Str> = vec![Str::lit("-n1"), Str::lit("a")];
            assert_eq!(exec_str_words(&badn1), 2);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == ""
                    && rt::sys::stdio::Capture::stderr_text()? == usage
            );
            assert_eq!(rt::sys::stdio::Capture::stdin_left(), 5);
        }
        {
            let _layer_86 = rt::tasks::deterministic();
            let _layer_87 = rt::sys::SystemFs::provide();
            let _layer_88 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed(b"a\x00b\x00");
            let ok0: Vec<Str> = vec![Str::lit("--read0"), Str::lit("a")];
            assert_eq!(exec_str_words(&ok0), 0);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == "a\n"
                    && rt::sys::stdio::Capture::stderr_text()? == ""
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text("a\nab\n");
            let okn: Vec<Str> = vec![Str::lit("--limit"), Str::lit("1"), Str::lit("a")];
            assert_eq!(exec_str_words(&okn), 0);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == "a\n"
                    && rt::sys::stdio::Capture::stderr_text()? == ""
            );
            rt::sys::stdio::Capture::clear_stdout();
            rt::sys::stdio::Capture::feed_text("a\nab\n");
            let okn_eq: Vec<Str> = vec![Str::lit("--limit=1"), Str::lit("a")];
            assert_eq!(exec_str_words(&okn_eq), 0);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == "a\n"
                    && rt::sys::stdio::Capture::stderr_text()? == ""
            );
        }
        assert_eq!(
            &*run_filter(
                "-0\n-n\nx\n",
                &vec![Str::lit("--no-sort"), Str::lit("--"), Str::lit("-0")]
            )?,
            "-0\n"
        );
        assert_eq!(
            &*run_filter(
                "-0\n-n\nx\n",
                &vec![Str::lit("--no-sort"), Str::lit("--"), Str::lit("-n")]
            )?,
            "-n\n"
        );
        Ok(())
    });
}

#[test]
fn removed_0_and_n_before_fail_closed_under_help_and_version_while_values_and_literals_succeed() {
    rt::testing::check(|| {
        let usage: Str = Str::lit("hfzf: bad arguments; see hfzf --help\n");
        let help0: Vec<Str> = vec![Str::lit("--help"), Str::lit("-0")];
        let helpn: Vec<Str> = vec![Str::lit("-h"), Str::lit("-n")];
        let vern1: Vec<Str> = vec![Str::lit("-V"), Str::lit("-n1")];
        let veri0: Vec<Str> = vec![Str::lit("--version"), Str::lit("-i0")];
        assert!(matches!(parsed(&help0), None));
        assert!(matches!(parsed(&helpn), None));
        assert!(matches!(parsed(&vern1), None));
        assert!(matches!(parsed(&veri0), None));
        let lit_help: Vec<Str> = vec![Str::lit("--help"), Str::lit("--"), Str::lit("-0")];
        let lit_ver: Vec<Str> = vec![Str::lit("-V"), Str::lit("--"), Str::lit("-n1")];
        assert!(
            (if let Some(o) = parsed(&lit_help)
                && let Task::Help(text) = &o.task
                && *text
                    == heme_cli::help(&bfzf_spec(), heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long)
            {
                true
            } else {
                false
            })
        );
        assert!(matches!(parsed(&lit_ver), Some(o) if matches!(o.task, Task::Version)));
        let f_val: Vec<Str> = vec![Str::lit("-f"), Str::lit("-0")];
        assert!(matches!(parsed(&f_val), Some(o) if o.query == "-0"));
        let long_val: Vec<Str> = vec![Str::lit("--query"), Str::lit("-n")];
        assert!(matches!(parsed(&long_val), Some(o) if o.query == "-n"));
        {
            let _layer_89 = rt::tasks::deterministic();
            let _layer_90 = rt::sys::SystemFs::provide();
            let _layer_91 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("alpha\n");
            let a: Vec<Str> = vec![Str::lit("--help"), Str::lit("-0")];
            assert_eq!(exec_str_words(&a), 2);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == ""
                    && rt::sys::stdio::Capture::stderr_text()? == usage
            );
        }
        {
            let _layer_92 = rt::tasks::deterministic();
            let _layer_93 = rt::sys::SystemFs::provide();
            let _layer_94 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("alpha\n");
            let a: Vec<Str> = vec![Str::lit("-h"), Str::lit("-n")];
            assert_eq!(exec_str_words(&a), 2);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == ""
                    && rt::sys::stdio::Capture::stderr_text()? == usage
            );
        }
        {
            let _layer_95 = rt::tasks::deterministic();
            let _layer_96 = rt::sys::SystemFs::provide();
            let _layer_97 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("alpha\n");
            let a: Vec<Str> = vec![Str::lit("-V"), Str::lit("-n1")];
            assert_eq!(exec_str_words(&a), 2);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == ""
                    && rt::sys::stdio::Capture::stderr_text()? == usage
            );
        }
        {
            let _layer_98 = rt::tasks::deterministic();
            let _layer_99 = rt::sys::SystemFs::provide();
            let _layer_100 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed_text("alpha\n");
            let a: Vec<Str> = vec![Str::lit("--version"), Str::lit("-i0")];
            assert_eq!(exec_str_words(&a), 2);
            assert!(
                rt::sys::stdio::Capture::stdout_text()? == ""
                    && rt::sys::stdio::Capture::stderr_text()? == usage
            );
        }
        {
            let _layer_101 = rt::tasks::deterministic();
            let _layer_102 = rt::sys::SystemFs::provide();
            let _layer_103 = rt::sys::stdio::Capture::provide();

            let a: Vec<Str> = vec![Str::lit("--help"), Str::lit("--"), Str::lit("-0")];
            assert_eq!(exec_str_words(&a), 0);
            assert!(
                rt::sys::stdio::Capture::stderr_text()? == ""
                    && rt::sys::stdio::Capture::stdout_text()?
                        == heme_cli::help(
                            &bfzf_spec(),
                            heme_cli::ROOT_CMD,
                            heme_cli::HelpLevel::Long
                        )
            );
        }
        {
            let _layer_104 = rt::tasks::deterministic();
            let _layer_105 = rt::sys::SystemFs::provide();
            let _layer_106 = rt::sys::stdio::Capture::provide();

            let a: Vec<Str> = vec![Str::lit("-V"), Str::lit("--"), Str::lit("-n1")];
            assert_eq!(exec_str_words(&a), 0);
            assert!(
                rt::sys::stdio::Capture::stderr_text()? == ""
                    && rt::sys::stdio::Capture::stdout_text()? == VERSION
            );
            Ok(())
        }
    });
}

#[test]
fn help_x0_exits_0_because_unknown_short_unit_x_stops_the_cluster_scan() {
    rt::testing::check(|| {
        let a: Vec<Str> = vec![Str::lit("--help"), Str::lit("-x0")];
        assert_eq!(
            {
                let _layer_107 = rt::tasks::deterministic();
                let _layer_108 = rt::sys::SystemFs::provide();
                let _layer_109 = rt::sys::stdio::Capture::provide();

                exec_str_words(&a)
            },
            0
        );
        Ok(())
    });
}

#[test]
fn v_xn_exits_0_because_unknown_short_unit_x_stops_the_cluster_scan() {
    rt::testing::check(|| {
        let a: Vec<Str> = vec![Str::lit("-V"), Str::lit("-xn")];
        assert_eq!(
            {
                let _layer_110 = rt::tasks::deterministic();
                let _layer_111 = rt::sys::SystemFs::provide();
                let _layer_112 = rt::sys::stdio::Capture::provide();

                exec_str_words(&a)
            },
            0
        );
        Ok(())
    });
}

#[test]
fn fast_scan_helpers_nth_record_end_packed_bucket_order_mode_anchors_or_screen_driver_and_paint() {
    rt::testing::check(|| {
        // nth_record_end across exact, past-EOF, missing trailing sep, >64B SIMD boundary, and NUL sep.
        assert_eq!(nth_record_end(b"a\nb\nc\n", b'\n', 1), 2);
        assert_eq!(nth_record_end(b"a\nb\nc", b'\n', 2), 4);
        assert_eq!(nth_record_end(b"a\nb", b'\n', 9), 3);
        let mut long_sep: Bytes = Bytes::new();
        for _ in 0u64..80 {
            rt::push_bytes(&mut long_sep, "x\0".as_bytes());
        }
        assert_eq!(nth_record_end(&long_sep, 0, 40), 80);
        assert_eq!(nth_record_end(&long_sep, 0, 80), 160);
        // format_score_tab: zero, positive, negative, i64.MIN.
        let mut fbuf: [u8; 32] = [0u8; 32];
        let p0: u64 = format_score_tab(0, &mut fbuf);
        assert!(&fbuf[p0 as usize..32] == b"0\t");
        let pn: u64 = format_score_tab(-42, &mut fbuf);
        assert!(&fbuf[pn as usize..32] == b"-42\t");
        let pm: u64 = format_score_tab(i64::MIN, &mut fbuf);
        assert!(&fbuf[pm as usize..32] == b"-9223372036854775808\t");
        // bucket_order_mode: packed mode 2 decodes (score, start, raw_len) in stable rank order, including CRLF & negatives.
        let mut hits: Vec<heme_fuzzy::ScanHit> = Vec::with_capacity(260);
        for i in 0u64..260 {
            let sc: i64 = (i % 5) as i64 - 2;
            let ml: u64 = 10 + (i % 3);
            let cr: u64 = i & 1;
            hits.push(heme_fuzzy::ScanHit {
                start: i * 100 + 7,
                len_cr: (ml << 1u64) | cr,
                score: sc,
            });
        }
        let mut hi: i64 = 0;
        let Some(ord) = bucket_order_mode(&hits, 2, &mut hi) else {
            assert!(false);
            return Ok(());
        };
        assert!(hi == 2 && ord.len() == 260);
        let mut prev_sc: i64 = 100;
        let mut prev_ml: u64 = 0;
        let mut prev_st: u64 = 0;
        for i in 0u64..ord.len() as u64 {
            let pk: u64 = ord[i as usize];
            let sc: i64 = hi - (pk >> 51u64) as i64;
            let st: u64 = (pk >> 11u64) & 0xFF_FFFF_FFFF;
            let rl: u64 = pk & 0x7FF;
            let idx: u64 = (st - 7) / 100;
            let ml: u64 = rl - (idx & 1);
            assert!(sc <= prev_sc && ml == 10 + (idx % 3) && st == idx * 100 + 7);
            if i > 0 && sc == prev_sc {
                assert!((ml > prev_ml || (ml == prev_ml && st > prev_st)));
            }
            prev_sc = sc;
            prev_ml = ml;
            prev_st = st;
        }
        assert!(matches!(
            bucket_order_mode(&(&hits)[..10], 2, &mut hi),
            None
        ));
        // Exact delta boundary: 8_191 accepted, 8_192 rejected (longest == 0, n == 1_024 => size 8_192 <= n*8).
        let mut dh: Vec<heme_fuzzy::ScanHit> = Vec::with_capacity(1_024);
        for i in 0u64..1_024 {
            dh.push(heme_fuzzy::ScanHit {
                start: i,
                len_cr: 0,
                score: 0,
            });
        }
        dh[0].score = 8_191;
        assert!(matches!(bucket_order_mode(&dh, 2, &mut hi), Some(_)));
        dh[0].score = 8_192;
        assert!(matches!(bucket_order_mode(&dh, 2, &mut hi), None));
        // Exact longest boundary: 1_024 with CRLF (rlen == 1_025) accepted, 1_025 rejected.
        let mut lh: Vec<heme_fuzzy::ScanHit> = Vec::with_capacity(256);
        for i in 0u64..256 {
            lh.push(heme_fuzzy::ScanHit {
                start: i,
                len_cr: (1_024u64 << 1u64) | 1,
                score: 5,
            });
        }
        let Some(lord) = bucket_order_mode(&lh, 2, &mut hi) else {
            assert!(false);
            return Ok(());
        };
        assert_eq!((lord[0] & 0x7FF), 1_025);
        lh[0].len_cr = 1_025u64 << 1u64;
        assert!(matches!(bucket_order_mode(&lh, 2, &mut hi), None));
        // SIMD Prefix/Suffix (CRLF + block boundary) and Exact n==1 (rare & frequent) + n>=2 across 64B.
        let mut buf: Bytes = Bytes::new();
        for _ in 0u64..10 {
            rt::push_bytes(&mut buf, "  src/mod.blood\r\nother.rs\r\n".as_bytes());
        }
        rt::push_bytes(
            &mut buf,
            "zzzz_tail_line_without_newline_longer_than_sixty_four_bytes_for_exact_scan_a"
                .as_bytes(),
        );
        // Consecutive newlines right at a 64-byte SIMD block boundary, plus '\r' at byte 63 / '\n' at byte 64.
        let mut cr63: Bytes = Bytes::new();
        for _ in 0u64..54 {
            rt::push_byte(&mut cr63, b'x');
        }
        rt::push_bytes(&mut cr63, "foo.blood\r\nbar.rs\r\n".as_bytes());
        let cp: QueryPlan =
            compile_query(".blood$", heme_fuzzy::CaseMode::Smart, b'\n', &cr63, false);
        let cs: Vec<heme_fuzzy::AnchorSlot> = prepare_anchor_slots(&cp);
        let mut cm: heme_fuzzy::Matcher = heme_fuzzy::Matcher::new(heme_fuzzy::CaseMode::Smart);
        let mut cout: Vec<heme_fuzzy::ScanHit> = Vec::new();
        let cnp: u64 = scan_single_anchor_ascii(
            &mut cm,
            cp.specs[0],
            &cs[0],
            &cp.raw,
            &cp.lo,
            &cp.alpha,
            &cr63,
            0,
            cr63.len() as u64,
            b'\n',
            true,
            0,
            &mut cout,
        );
        let mut ccur: Records = Records {
            pos: cnp,
            stop: cr63.len() as u64,
        };
        while let Some(h) = ccur.next_hit(
            &cr63,
            &cp,
            b'\n',
            heme_fuzzy::MatchGoal::Score,
            &cs,
            &mut cm,
        ) {
            cout.push(h);
        }
        assert_eq!(cout.len() as u64, 1);
        let mut blk: Bytes = Bytes::new();
        for _ in 0u64..55 {
            rt::push_byte(&mut blk, b'x');
        }
        rt::push_bytes(&mut blk, "foo.blood\n\nfoo.blood\n\r\ny".as_bytes());
        let bp: QueryPlan =
            compile_query(".blood$", heme_fuzzy::CaseMode::Smart, b'\n', &blk, false);
        let bs: Vec<heme_fuzzy::AnchorSlot> = prepare_anchor_slots(&bp);
        let mut bm: heme_fuzzy::Matcher = heme_fuzzy::Matcher::new(heme_fuzzy::CaseMode::Smart);
        let mut bout: Vec<heme_fuzzy::ScanHit> = Vec::new();
        let bnp: u64 = scan_single_anchor_ascii(
            &mut bm,
            bp.specs[0],
            &bs[0],
            &bp.raw,
            &bp.lo,
            &bp.alpha,
            &blk,
            0,
            blk.len() as u64,
            b'\n',
            true,
            0,
            &mut bout,
        );
        assert!(bout.len() == 2 && bnp <= blk.len() as u64);
        let tv = &buf[..];
        let mut m: heme_fuzzy::Matcher = heme_fuzzy::Matcher::new(heme_fuzzy::CaseMode::Smart);
        let cases: [(Str, bool, u64); 5] = [
            (Str::lit("^src/"), false, 10),
            (Str::lit(".blood$"), false, 10),
            (Str::lit("a"), true, 1),
            (Str::lit("z"), true, 1),
            (Str::lit("blood"), true, 10),
        ];
        for i in 0u64..5 {
            let (q, ex, want) = &cases[i as usize];
            let pl: QueryPlan = compile_query(q, heme_fuzzy::CaseMode::Smart, b'\n', tv, *ex);
            let sl: Vec<heme_fuzzy::AnchorSlot> = prepare_anchor_slots(&pl);
            let mut out: Vec<heme_fuzzy::ScanHit> = Vec::new();
            let np: u64 = scan_single_anchor_ascii(
                &mut m,
                pl.specs[0],
                &sl[0],
                &pl.raw,
                &pl.lo,
                &pl.alpha,
                tv,
                0,
                tv.len() as u64,
                b'\n',
                true,
                0,
                &mut out,
            );
            let mut cur: Records = Records {
                pos: np,
                stop: tv.len() as u64,
            };
            while let Some(h) =
                cur.next_hit(tv, &pl, b'\n', heme_fuzzy::MatchGoal::Score, &sl, &mut m)
            {
                out.push(h);
            }
            assert_eq!(out.len() as u64, *want);
        }
        // Multi-term driver selection and OR-group SIMD screening.
        let p_neg: QueryPlan =
            compile_query("main !test", heme_fuzzy::CaseMode::Smart, b'\n', tv, false);
        assert!(p_neg.driver_gi == 0 && p_neg.driver_score);
        let p_and: QueryPlan = compile_query(
            "src main blood",
            heme_fuzzy::CaseMode::Smart,
            b'\n',
            tv,
            false,
        );
        assert!(p_and.driver_gi != u64::MAX && !p_and.driver_score);
        let p_or: QueryPlan = compile_query(
            "alpha | beta",
            heme_fuzzy::CaseMode::Smart,
            b'\n',
            tv,
            false,
        );
        assert_eq!(p_or.driver_gi, u64::MAX);
        let hay: &[u8] =
            b"hello world alpha\n012345678901234567890123456789012345678901234567890123456789";
        assert_eq!(
            screen_compiled_64(
                &p_or.groups,
                &p_or.specs,
                &p_or.lo,
                &p_or.alpha,
                hay,
                0,
                17,
                u64::MAX,
                p_or.has_any_sk
            ),
            2
        );
        assert_eq!(
            screen_compiled_64(
                &p_or.groups,
                &p_or.specs,
                &p_or.lo,
                &p_or.alpha,
                hay,
                0,
                11,
                u64::MAX,
                p_or.has_any_sk
            ),
            0
        );
        // Frequent exact-1 SIMD branch (every line matches 'o').
        let mut freq: Bytes = Bytes::new();
        for _ in 0u64..64 {
            rt::push_bytes(&mut freq, "oo\n".as_bytes());
        }
        let fp: QueryPlan = compile_query("o", heme_fuzzy::CaseMode::Smart, b'\n', &freq, true);
        let fs: Vec<heme_fuzzy::AnchorSlot> = prepare_anchor_slots(&fp);
        let mut fout: Vec<heme_fuzzy::ScanHit> = Vec::new();
        let fnp: u64 = scan_single_anchor_ascii(
            &mut m,
            fp.specs[0],
            &fs[0],
            &fp.raw,
            &fp.lo,
            &fp.alpha,
            &freq,
            0,
            freq.len() as u64,
            b'\n',
            true,
            0,
            &mut fout,
        );
        let mut fcur: Records = Records {
            pos: fnp,
            stop: freq.len() as u64,
        };
        while let Some(h) =
            fcur.next_hit(&freq, &fp, b'\n', heme_fuzzy::MatchGoal::Score, &fs, &mut m)
        {
            fout.push(h);
        }
        assert_eq!(fout.len() as u64, 64);
        // Negation and Unicode long-s / Kelvin (U+017F, U+212A) under screen_compiled_64.
        let uhay: [u8; 71] = *b"\xc5\xbfky_\xe2\x84\xaaey_012345678901234567890123456789012345678901234567890123456789";
        let ps: QueryPlan = compile_query(
            "s | z",
            heme_fuzzy::CaseMode::Insensitive,
            b'\n',
            &uhay,
            false,
        );
        assert!(
            ps.has_any_sk
                && screen_compiled_64(
                    &ps.groups,
                    &ps.specs,
                    &ps.lo,
                    &ps.alpha,
                    &uhay,
                    0,
                    9,
                    u64::MAX,
                    true
                ) != 0
        );
        let pkq: QueryPlan = compile_query(
            "k | z",
            heme_fuzzy::CaseMode::Insensitive,
            b'\n',
            &uhay,
            false,
        );
        assert!(
            pkq.has_any_sk
                && screen_compiled_64(
                    &pkq.groups,
                    &pkq.specs,
                    &pkq.lo,
                    &pkq.alpha,
                    &uhay,
                    0,
                    9,
                    u64::MAX,
                    true
                ) != 0
        );
        let pno: QueryPlan = compile_query(
            "!world | nope",
            heme_fuzzy::CaseMode::Smart,
            b'\n',
            hay,
            false,
        );
        assert!(
            screen_compiled_64(
                &pno.groups,
                &pno.specs,
                &pno.lo,
                &pno.alpha,
                hay,
                0,
                11,
                u64::MAX,
                pno.has_any_sk
            ) != 0
        );
        // paint ASCII skip preserves multibyte & invalid UTF-8 tail.
        let mut po: Bytes = Bytes::new();
        let bad: [u8; 4] = [0xFF, 0x80, b'a', b'b'];
        let pos: Vec<u64> = vec![2];
        paint(&mut po, &bad, &pos);
        assert!(
            &po == &[
                0xFF, 0x80, 0x1B, b'[', b'1', b';', b'3', b'2', b'm', b'a', 0x1B, b'[', b'0', b'm',
                b'b'
            ]
        );
        Ok(())
    });
}

#[test]
fn streamed_filter_text_matches_buffered_output_for_packed_unpacked_score_empty_query_and_64b_copies()
 {
    rt::testing::check(|| {
        let mut lines: Bytes = Bytes::new();
        for i in 0u64..270 {
            if i % 3 == 0 {
                rt::push_bytes(&mut lines, "src/a_very_long_path_segment_exceeding_sixty_four_bytes_for_copy_line_stage_main.blood\r\n".as_bytes());
            } else if i % 3 == 1 {
                rt::push_bytes(&mut lines, "pkg/main_exact_thirty_two_bytes!\n".as_bytes());
            } else {
                rt::push_bytes(
                    &mut lines,
                    "main/tail_line_no_pad_45_bytes_overlapping_32\n".as_bytes(),
                );
            }
        }
        let arg_sets: [Vec<Str>; 6] = [
            vec![Str::lit("--score"), Str::lit("main")],
            vec![Str::lit("--no-sort"), Str::lit("--score"), Str::lit("main")],
            vec![Str::lit("--score"), Str::lit("--limit=5"), Str::lit("main")],
            vec![Str::lit("--limit=5"), Str::lit("src"), Str::lit("main")],
            vec![Str::new()],
            vec![Str::lit("--score"), Str::new()],
        ];
        for a in 0u64..6 {
            let o: Options = parse_words(&arg_sets[a as usize])?;
            let mut ref_out: Bytes = Bytes::new();
            let mut scr_out: Bytes = Bytes::new();
            // Run on the native pool: the streamed filter cases together exceed the 64 MiB VM byte cap.
            {
                let _layer_128 = rt::sys::stdio::Capture::provide();

                let r1: bool = filter_text(&lines, &o, &mut ref_out, false)?;
                rt::sys::stdio::Capture::clear_stdout();
                let r2: bool = filter_text(&lines, &o, &mut scr_out, true)?;
                assert!(r1 == r2);
                assert!(&rt::sys::stdio::Capture::stdout_bytes() == &ref_out);
            }
        }
        // Empty query with --read0/--print0/--limit/missing trailing sep across >64B SIMD translation.
        let mut nul_in: Bytes = Bytes::new();
        for _ in 0u64..20 {
            rt::push_bytes(&mut nul_in, "row\nwith\nlf\0".as_bytes());
        }
        rt::push_bytes(&mut nul_in, "last_no_nul".as_bytes());
        let e_sets: [Vec<Str>; 4] = [
            vec![Str::lit("--read0"), Str::new()],
            vec![Str::lit("--read0"), Str::lit("--print0"), Str::new()],
            vec![Str::lit("--read0"), Str::lit("--limit=3"), Str::new()],
            vec![Str::lit("--print0"), Str::new()],
        ];
        for a in 0u64..4 {
            let inp = if a == 3 { &lines[..] } else { &nul_in[..] };
            let o: Options = parse_words(&e_sets[a as usize])?;
            let mut ref_out: Bytes = Bytes::new();
            let mut scr_out: Bytes = Bytes::new();
            {
                let _layer_131 = rt::sys::stdio::Capture::provide();

                let r1: bool = filter_text(inp, &o, &mut ref_out, false)?;
                rt::sys::stdio::Capture::clear_stdout();
                let r2: bool = filter_text(inp, &o, &mut scr_out, true)?;
                assert!(r1 == r2);
                assert!(&rt::sys::stdio::Capture::stdout_bytes() == &ref_out);
            }
        }
        Ok(())
    });
}
