//! `apps/bfzf/bfzf_tests.blood`.
use super::*;
use crate::fuzzy::Hit;
use crate::options::{MAX_THREADS, spec};
use crate::output::{line_end, paint};
use crate::plan::{Lead, Plan};
use crate::query::{Kind, Term};
use crate::records::{Search, ranked};
use heme_cli::{HelpLevel, ROOT, Shell};

const NONE: [&str; 0] = [];

fn version() -> String {
    format!("hfzf {}\n", env!("CARGO_PKG_VERSION"))
}

fn count_opt(text: &'static str) -> Option<u64> {
    parsed(["--limit", text])?.limit
}

#[test]
fn a_count_past_u64_s_ceiling_is_a_usage_error_not_an_overflow_trap() {
    assert!(count_opt("0") == Some(0));
    assert!(count_opt("42") == Some(42));
    assert!(count_opt("18446744073709551614") == Some(u64::MAX - 1));
    assert!(count_opt("18446744073709551615") == Some(u64::MAX));
    assert!(count_opt("18446744073709551616").is_none());
    assert!(count_opt("999999999999999999999999").is_none());
    assert!(count_opt("12x").is_none());
    assert!(count_opt("").is_none());
}

#[test]
fn a_crlf_candidate_drops_its_carriage_return_a_blank_line_stays_one_and_a_bare_cr_stays_content() {
    /// The lines that take part in matching, without the carriage return of a line break.
    fn spans_of(text: &str, separator: u8) -> Vec<String> {
        let query = Query::parse("!\u{1}", false, Case::Smart);
        let plan = Plan::new(query, separator, text.as_bytes());
        let search = Search {
            text: text.as_bytes(),
            plan: &plan,
            separator,
        };
        let hits = search.collect(None, 1);
        hits.iter().map(|h| text[h.start..h.end()].into()).collect()
    }
    assert!(spans_of("a\r\nb\r\n", 10) == ["a", "b"]);
    assert!(spans_of("a\r\n\r\nb\n", 10) == ["a", "", "b"]);
    assert!(spans_of("abc\r", 10) == ["abc\r"]);
    assert!(spans_of("a\r\0b\0", 0) == ["a\r", "b"]);
    assert!(spans_of("", 10).is_empty());
    // A final separator closes the line before it, and no other line follows.
    assert!(spans_of("\r\n\n", 10).len() == 2);
    assert!(spans_of("a\n\n", 10) == ["a", ""]);
}

fn groups(query: &str, exact: bool) -> Vec<Vec<Term>> {
    Query::parse(query, exact, Case::Smart).groups
}
/// How many alternatives each group has.
fn sizes(groups: &[Vec<Term>]) -> Vec<usize> {
    groups.iter().map(Vec::len).collect()
}

#[test]
fn dashdash_exact_passes_into_term_parsing_plain_words_exact_a_quoted_word_flipped_back_to_fuzzy() {
    let plain = groups("foo bar | baz", true);
    assert!(sizes(&plain) == [1, 2]);
    assert!(
        plain
            .iter()
            .flatten()
            .all(|t| t.kind == Kind::Exact && !t.negate)
    );
    let quoted: Vec<Term> = groups("'foo !foo ^foo", true)
        .into_iter()
        .flatten()
        .collect();
    assert!(quoted[0].kind == Kind::Fuzzy);
    assert!(quoted[1].kind == Kind::Exact && quoted[1].negate);
    assert!(quoted[2].kind == Kind::Prefix);
}

fn color(text: &'static str) -> Option<bool> {
    parsed(["--color", text]).map(|o| o.color)
}

#[test]
fn dashdash_color_reads_always_and_never_and_refuses_a_third_spelling() {
    assert!(color("always") == Some(true));
    assert!(color("never") == Some(false));
    assert!(color("auto").is_none());
}

#[test]
fn a_highlight_paints_a_multibyte_scalar_whole_even_when_only_its_tail_matched() {
    let painted = |at: &[usize]| {
        let mut out = Vec::new();
        paint(&mut out, "caf\u{e9}".as_bytes(), at);
        String::from_utf8(out).unwrap()
    };
    let want = "caf\x1b[1;32m\u{e9}\x1b[0m";
    assert!(painted(&[3, 4]) == want);
    assert!(painted(&[4]) == want);
}

fn emits_eq(query: &str, line: &str, want: &str) -> bool {
    run_filter(line, ["--color=always", "-f", query]) == want
}

#[test]
fn a_multi_term_query_highlights_every_positive_term_in_order_and_merges_overlaps() {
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
}

#[test]
fn anchored_suffix_prefix_and_whole_highlights_paint_their_own_anchor() {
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
}

#[test]
fn parse_raw_args_from_handles_flags_positionals_literal_and_rejects_bad_invocations() {
    let empty = [];
    let o = parsed(empty).unwrap();
    assert!(o.task == Task::Run);
    assert!(o.query.is_empty() && o.path.is_empty() && o.limit.is_none());
    assert!(o.mode == Case::Smart && o.sort && !o.score);
    assert!(!o.color && !o.exact && !o.read0 && !o.print0);
    let full = [
        "-i",
        "--exact",
        "--no-sort",
        "--score",
        "--highlight",
        "--color=never",
        "--color",
        "always",
        "--read0",
        "--print0",
        "--limit",
        "5",
        "--limit=12",
        "-f",
        "needle",
        "items.txt",
    ];
    let o = parsed(full).unwrap();
    assert!(o.mode == Case::Insensitive);
    assert!(o.exact && !o.sort && o.score && o.read0 && o.print0);
    assert!(o.color);
    assert!(o.limit == Some(12) && o.query == "needle" && o.path == "items.txt");
    let eq_forms = [
        "--query=abc",
        "--limit=18446744073709551615",
        "+i",
        "--read0",
    ];
    let o = parsed(eq_forms).unwrap();
    assert!(o.query == "abc" && o.limit == Some(u64::MAX));
    assert!(o.mode == Case::Sensitive && o.read0);
    let lit = ["--", "-i", "+i"];
    let o = parsed(lit).unwrap();
    assert!(o.mode == Case::Smart);
    assert!(o.query == "-i" && o.path == "+i");
    let want_help_long = spec().help(ROOT, HelpLevel::Long);
    let want_help_short = spec().help(ROOT, HelpLevel::Short);
    assert!(want_help_long.contains("--completions"));
    assert!(want_help_short.contains("--completions"));
    assert!(want_help_long.contains(&format!("1..={MAX_THREADS}")));
    let help = ["--help"];
    assert!(parsed(help).is_some_and(|o| matches!(o.task, Task::Print(t) if t == want_help_long)));
    let help_s = ["-h"];
    assert!(
        parsed(help_s).is_some_and(|o| matches!(o.task, Task::Print(t) if t == want_help_short))
    );
    assert!(parsed(["-j", "8"]).is_some_and(|o| o.threads == MAX_THREADS as usize));
    assert!(parsed(["-j", "0"]).is_none());
    assert!(parsed(["-j", "9"]).is_none());
    let ver = ["--version"];
    assert!(parsed(ver).is_some_and(|o| matches!(o.task, Task::Print(t) if t == version())));
    let ver_s = ["-V"];
    assert!(parsed(ver_s).is_some_and(|o| matches!(o.task, Task::Print(t) if t == version())));
    let dash = ["-"];
    assert!(parsed(dash).is_some_and(|o| o.query == "-"));
    // Bad invocations fail with Fault.Usage.
    let extra = ["q", "f1", "f2"];
    assert!(parsed(extra).is_none());
    let bad_flag = ["--bogus"];
    assert!(parsed(bad_flag).is_none());
    let miss_f = ["-f"];
    assert!(parsed(miss_f).is_none());
    let miss_n = ["--limit"];
    assert!(parsed(miss_n).is_none());
    let miss_c = ["--color"];
    assert!(parsed(miss_c).is_none());
    let bad_c = ["--color=auto"];
    assert!(parsed(bad_c).is_none());
    let ovf_n = ["--limit", "18446744073709551616"];
    assert!(parsed(ovf_n).is_none());
}

#[test]
fn dashdash_filter_aliases_dashdash_query_with_space_empty_i_and_last_flag_wins_semantics() {
    let sep_f = ["--filter", "needle", "items.txt"];
    assert!(parsed(sep_f).is_some_and(|o| o.query == "needle" && o.path == "items.txt"));
    let eq_f = ["--filter=needle", "-"];
    assert!(parsed(eq_f).is_some_and(|o| o.query == "needle" && !o.has_file));
    let empty_f = ["--filter="];
    assert!(parsed(empty_f).is_some_and(|o| o.query.is_empty()));
    let plus_i = ["--filter", "+i"];
    assert!(parsed(plus_i).is_some_and(|o| o.query == "+i" && o.mode == Case::Smart));
    let last1 = ["-f", "first", "--filter", "second"];
    assert!(parsed(last1).is_some_and(|o| o.query == "second"));
    let last2 = ["--filter=first", "--query=second"];
    assert!(parsed(last2).is_some_and(|o| o.query == "second"));
    let miss = ["--filter"];
    assert!(parsed(miss).is_none());
}

#[test]
fn dashdash_no_sort_preserves_input_order_with_and_without_dashdash_score_and_stops_at_dashdash_limit()
 {
    let corpus = "x_a_y_b_z\nab\nfoo\na/b\r\n";
    assert!(run_filter(corpus, ["--no-sort", "--filter=ab"]) == "x_a_y_b_z\nab\na/b\r\n");
    assert!(
        run_filter(corpus, ["--no-sort", "--filter", "ab", "--limit", "2"]) == "x_a_y_b_z\nab\n"
    );
    assert!(
        run_filter(corpus, ["--no-sort", "--score", "--filter=ab"])
            == oracle_filter(corpus, ["--no-sort", "--score", "-f", "ab"])
    );
    assert!(run_filter(corpus, ["--no-sort", "--filter="]) == "x_a_y_b_z\nab\nfoo\na/b\r\n");
    // T4-12: explicit --limit 0 prints at most 0 matches (both sorted and --no-sort).
    assert!(run_filter("a1\na2\n", ["--limit", "0", "a"]).is_empty());
    assert!(run_filter("a1\na2\n", ["--limit=0", "--no-sort", "a"]).is_empty());
    assert!(run_filter("a1\na2\n", ["--limit", "0", "-f", ""]).is_empty());
}

#[test]
fn zero_alloc_precheck_and_ranking_match_fuzzy_matcher_rank_lines_exactly() {
    let corpus = "compiler/check/infer.blood\r\ncompiler/check/expr.blood\nCompiler/Check/Expr.blood\nsrc/foo_bar.blood\npkg/fuzzy/fuzzy.blood\nfoo/skip/blood\ncaf\u{e9}/blood\nzz[bracket]\nzz{brace}\nalpha\nbeta\nab\n";
    let cases = [
        &["--score", "-f", ""][..],
        &["--score", "--filter=chkexp"],
        &["--score", "--filter=ChkExp"],
        &["--score", "-i", "--filter=ChkExp"],
        &["--score", "+i", "--filter=chkexp"],
        &["--score", "--filter", "comp check blood"],
        &["--score", "--filter", "blood !skip"],
        &["--score", "--exact", "--filter=check/expr"],
        &["--score", "--filter=^compiler blood$"],
        &["--score", "--filter=^alpha$"],
        &["--score", "--filter=zz["],
        &["--score", "--filter=caf\u{e9}"],
        &["--score", "--limit", "3", "--filter=bl"],
        &[
            "--no-sort",
            "--score",
            "--limit",
            "3",
            "--filter=blood !skip",
        ],
        &["--filter=zzzzqxx"],
    ];
    for args in cases {
        assert!(run_filter(corpus, args) == oracle_filter(corpus, args));
    }
    // Streaming write failure with EPIPE surfaces as IoKind.BrokenPipe.
    let ran = exec_raw(&words(&["--filter=alpha"]), b"alpha\n", Some(libc::EPIPE));
    assert!(ran.code == 0 && ran.stdout.is_empty() && ran.stderr.is_empty());
}

#[test]
fn dashdash_exact_makes_plain_terms_substrings_and_a_quoted_term_flips_one_back_to_fuzzy() {
    let corpus = "foo\nf_o_o\nbar\n";
    assert!(run_filter(corpus, ["--no-sort", "--exact", "-f", "foo"]) == "foo\n");
    assert!(run_filter(corpus, ["--no-sort", "--exact", "-f", "'foo"]) == "foo\nf_o_o\n");
    assert!(run_filter(corpus, ["--no-sort", "-f", "'foo"]) == "foo\n");
    assert!(run_filter(corpus, ["--no-sort", "--exact", "-f", "^foo$"]) == "foo\n");
    assert!(run_filter(corpus, ["--no-sort", "--exact", "-f", "!bar"]) == "foo\nf_o_o\n");
}

#[test]
fn term_is_inverse_exact_so_f_o_o_survives_and_only_the_literal_foo_drops() {
    let corpus = "f_o_o\nfoo\nbar\n";
    assert!(run_filter(corpus, ["--no-sort", "-f", "!foo"]) == "f_o_o\nbar\n");
    assert!(run_filter(corpus, ["--no-sort", "-f", "!'foo"]) == "bar\n");
}

#[test]
fn blank_candidate_lines_and_empty_nul_records_are_kept_like_fzf() {
    assert!(run_filter("a\n\nb\n", ["-f", ""]) == "a\n\nb\n");
    assert!(run_filter("a\n\nb\n", ["--no-sort", "-f", "!zzz"]) == "a\n\nb\n");
    assert!(run_filter("a\0\0b\0", ["--read0", "-f", ""]) == "a\n\nb\n");
    assert!(run_filter("a\0\0b\0", ["--read0", "--print0", "-f", ""]) == "a\0\0b\0");
    assert!(run_filter("\0a\0", ["--read0", "-f", ""]) == "\na\n");
    assert!(run_filter("\n", ["-f", ""]) == "\n");
    assert!(run_filter("a\n\n", ["-f", ""]) == "a\n\n");
    assert!(run_filter("", ["-f", ""]).is_empty());
}

#[test]
fn dashdash_ignore_case_is_a_real_flag_not_a_usage_error_and_the_last_case_spelling_wins() {
    assert!(run_filter("a\nA\n", ["--no-sort", "-f", "A"]) == "A\n");
    assert!(run_filter("a\nA\n", ["--no-sort", "--ignore-case", "-f", "A"]) == "a\nA\n");
    let ic = ["--ignore-case"];
    assert!(parsed(ic).is_some_and(|o| o.mode == Case::Insensitive));
    let off = ["-i", "+i"];
    assert!(parsed(off).is_some_and(|o| o.mode == Case::Sensitive));
    let on = ["+i", "-i"];
    assert!(parsed(on).is_some_and(|o| o.mode == Case::Insensitive));
    let both = ["--ignore-case", "--case-sensitive"];
    assert!(parsed(both).is_some_and(|o| o.mode == Case::Sensitive));
}

#[test]
fn explicit_file_operand_reads_standard_input_without_touching_the_filesystem() {
    let pos = ["needle", "-"];
    let o = parsed(pos).unwrap();
    assert!(o.query == "needle" && !o.has_file);
    streams(|s| s.stdin = b"alpha\nbeta\n".to_vec());
    assert!(crate::load(None).unwrap() == b"alpha\nbeta\n");
    let flagged = ["-f", "needle", "-"];
    assert!(parsed(flagged).is_some_and(|o| o.query == "needle" && !o.has_file));
    let eq_q = ["--query=needle", "-"];
    assert!(parsed(eq_q).is_some_and(|o| o.query == "needle" && !o.has_file));
    let both_dash = ["-", "-"];
    assert!(parsed(both_dash).is_some_and(|o| o.query == "-" && !o.has_file));
    let extra = ["needle", "-", "extra"];
    assert!(parsed(extra).is_none());
}

#[test]
fn bounded_top_k_heap_and_rare_byte_skip_match_oracle_across_ties_and_limits() {
    let line = |i: usize| match i {
        _ if i.is_multiple_of(5) => "ab\n".into(),
        _ if i.is_multiple_of(3) => format!("x_ab_z_{i}\n"),
        _ if i.is_multiple_of(7) => format!("compiler/check/mod_{i}.blood\n"),
        _ => format!("zz/item_a_b_{i}\n"),
    };
    let corpus: String = (0..80)
        .map(line)
        .chain(["bare_cr\rhere\n".into()])
        .collect();
    let cases = [
        &["--score", "--limit", "1", "--filter=ab"][..],
        &["--score", "--limit", "5", "--filter=ab"],
        &["--score", "--limit", "17", "--filter=ab"],
        &["--score", "--limit", "200", "--filter=ab"],
        &["--score", "--limit", "1", "--filter="],
        &["--score", "--limit", "10", "--filter="],
        &["--score", "--limit", "5", "--filter=!zz"],
        &["--score", "--limit", "5", "--filter=k"],
        &["--score", "--limit", "4", "--filter=chkbl"],
        &["--score", "--limit", "5", "--exact", "--filter=check/mod_"],
        &["--score", "--limit", "5", "--filter=^compiler blood$"],
        &["--score", "--filter=\r"],
    ];
    for args in cases {
        assert!(
            run_filter(&corpus, args) == oracle_filter(&corpus, args),
            "{args:?}"
        );
    }
}

#[test]
fn parse_raw_args_from_handles_file_before_filter_empty_path_rejection_and_literal() {
    let file_first = ["items.txt", "--filter", "needle"];
    assert!(
        parsed(file_first)
            .is_some_and(|o| o.query == "needle" && o.path == "items.txt" && o.has_file)
    );
    let two_pos_and_flag = ["q1", "--filter", "q2", "items.txt"];
    assert!(parsed(two_pos_and_flag).is_none());
    let empty_path_extra = ["q", "", "extra.txt"];
    assert!(parsed(empty_path_extra).is_none());
    let empty_path = ["q", ""];
    assert!(parsed(empty_path).is_some_and(|o| o.has_file && o.path.is_empty()));
    let stdin_dash = ["q", "-"];
    assert!(parsed(stdin_dash).is_some_and(|o| !o.has_file));
    let lit_dash = ["--", "q", "-"];
    assert!(parsed(lit_dash).is_some_and(|o| o.has_file && o.path == "-"));
    let flag_lit_dash = ["--filter", "q", "--", "-"];
    assert!(parsed(flag_lit_dash).is_some_and(|o| o.has_file && o.path == "-"));
    let dash_before_dd = ["q", "-", "--"];
    assert!(parsed(dash_before_dd).is_some_and(|o| !o.has_file));
    let dash_query_lit_file = ["-", "--", "-"];
    assert!(
        parsed(dash_query_lit_file).is_some_and(|o| o.query == "-" && o.has_file && o.path == "-")
    );
    let bundled_plus_i = ["-if", "+i", "-"];
    assert!(
        parsed(bundled_plus_i)
            .is_some_and(|o| o.query == "+i" && o.mode == Case::Insensitive && !o.has_file)
    );
    let bundled_dd_query = ["-if", "--", "-"];
    assert!(parsed(bundled_dd_query).is_some_and(|o| o.query == "--" && !o.has_file));
}

#[test]
fn exec_raw_words_exit_codes_0_match_help_epipe_1_no_match_empty_2_bad_flags_utf_8_enospc() {
    let input = "alpha\nbeta\n";
    assert!(exec(["--filter", "alpha"], input).code == 0);
    assert!(exec(["--filter", ""], input).code == 0);
    assert!(exec(["--filter", "zzz"], input).code == 1);
    assert!(exec(["--nope"], "").code == 2);
    assert!(exec(["alpha", ""], "").code == 2);
    assert!(exec(["--filter", "a"], [0xff]).code == 1);
    let help = exec(["--help"], "");
    assert!(help.code == 0);
    assert!(help.stdout() == spec().help(ROOT, HelpLevel::Long));
    assert!(help.stdout().contains("--completions"));
    assert!(exec(["--filter", ""], "").code == 1);

    let broken = |args: &[&str], errno: i32| exec_raw(&words(args), b"", Some(errno)).code;
    assert!(broken(&["-h"], libc::EPIPE) == 0);
    assert!(broken(&["-V"], libc::EPIPE) == 0);
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), "alpha\n").unwrap();
    let path = file.path().to_str().unwrap();
    assert!(broken(&["-h"], libc::ENOSPC) == 2);
    assert!(broken(&["--filter", "alpha", path], libc::ENOSPC) == 2);
}

#[test]
fn empty_and_whitespace_only_queries_preserve_original_input_order() {
    let corpus = "very_long_first\na\nmedium_third\nbb\n";
    assert!(run_filter(corpus, ["-f", ""]) == corpus);
    assert!(run_filter(corpus, ["-f", "   \t  "]) == corpus);
    assert!(run_filter(corpus, ["-f", "", "--limit", "2"]) == "very_long_first\na\n");
    assert!(
        run_filter(corpus, ["--score", "-f", "  "])
            == "0\tvery_long_first\n0\ta\n0\tmedium_third\n0\tbb\n"
    );
    assert!(run_filter(corpus, NONE) == corpus);
}

#[test]
fn exact_contiguous_candidates_rank_first_over_delimiter_and_camelcase_scatter() {
    let c1 = "a/b/c\na-b-c\naBc\nabc\n";
    let r1 = run_filter(c1, ["abc"]);
    assert!(r1 == "abc\naBc\na/b/c\na-b-c\n" && r1 == oracle_filter(c1, ["abc"]));
    let c2 = "f_o_o_b_a_r\nfoo_bar_baz\nfoobar\n";
    let r2 = run_filter(c2, ["foobar"]);
    assert!(r2 == "foobar\nfoo_bar_baz\nf_o_o_b_a_r\n" && r2 == oracle_filter(c2, ["foobar"]));
}

#[test]
fn unicode_folding_smart_case_rare_byte_skip_soundness_and_width_changing_highlight() {
    assert!(run_filter("CAFÉ\nother\n", ["café"]) == "CAFÉ\n");
    assert!(run_filter("CAFÉ\nCafé\ncafé\n", ["café"]) == "café\nCafé\nCAFÉ\n");
    assert!(run_filter("café\ncafÉ\nCAFÉ\n", ["cafÉ"]) == "cafÉ\n");
    assert!(run_filter("café\ncafÉ\nCAFÉ\n", ["-i", "cafÉ"]) == "cafÉ\ncafé\nCAFÉ\n");
    assert!(run_filter("ПРИВЕТ\nмир\n", ["привет"]) == "ПРИВЕТ\n");
    assert!(run_filter("ΑΒΓ\nδεζ\n", ["αβγ"]) == "ΑΒΓ\n");
    assert!(run_filter("xxCAFÉyy\n", ["'café"]) == "xxCAFÉyy\n");
    assert!(run_filter("CAFÉ_a\na_CAFÉ\n", ["^café"]) == "CAFÉ_a\n");
    assert!(run_filter("CAFÉ_a\na_CAFÉ\n", ["café$"]) == "a_CAFÉ\n");
    assert!(run_filter("CAFÉ\nother\n", ["!café"]) == "other\n");
    assert!(
        run_filter("100\u{212a}!\n", ["--highlight", "'k"]) == "100\x1b[1;32m\u{212a}\x1b[0m!\n"
    );
    assert!(run_filter("\u{017f}mall\n", ["small"]) == "\u{017f}mall\n");
    assert!(run_filter("alpha\nbeta\n", ["café"]).is_empty());
    assert!(run_filter("FOO\nFoo\nfoo\n", ["'foo"]) == "foo\nFoo\nFOO\n");
    // Reject signed --limit prefix (+1).
    assert!(count_opt("+1").is_none());
}

#[test]
fn line_start_back_crosses_64_byte_simd_boundaries_cleanly() {
    let (x, y, w) = ("x".repeat(63), "y".repeat(64), "w".repeat(130));
    let out = run_filter(format!("{x}\n{y}Z\n{w}Z\n"), ["Z"]);
    assert!(out == format!("{y}Z\n{w}Z\n"));
}

#[test]
fn empty_file_operand_error_surfaces_as_ioerror_with_empty_path_never_outfault_stdout() {
    let ran = exec(["-f", "a", ""], "");
    assert!(ran.code == 2);
    assert!(ran.stderr == format!("hfzf: : {}\n", crate::sys::message(libc::ENOENT)));
}

#[test]
fn non_utf_8_candidate_lines_match_cleanly_without_exit_2_and_preserve_raw_bytes_and_highlights() {
    let ran = exec(["main"], b"good main\n\xff bad\n");
    assert!(ran.code == 0 && ran.stdout() == "good main\n");
    // The input has a byte that never starts a character, and a character that breaks off.
    let args = ["--no-sort", "--highlight", "main"];
    let ran = exec(args, b"\xff_main.c\n\xc3main.h\nother.c\n");
    assert!(ran.code == 0);
    assert!(ran.stdout == b"\xff_\x1b[1;32mmain\x1b[0m.c\n\xc3\x1b[1;32mmain\x1b[0m.h\n");
}

#[test]
fn fzf_or_queries_a_b_support_chaining_tight_precedence_over_and_negation_exact_and_highlights() {
    let corpus = "alpha\nbeta\ngamma\ndelta\n";
    assert!(run_filter(corpus, ["--no-sort", "alpha | gamma"]) == "alpha\ngamma\n");
    assert!(run_filter(corpus, ["alpha | beta | gamma"]) == "alpha\ngamma\nbeta\n");
    assert!(run_filter(corpus, ["--no-sort", "alpha | beta | gamma"]) == "alpha\nbeta\ngamma\n");
    // `|` binds tighter than whitespace `AND`, matching `fzf`:
    // `foo bar | baz` == `foo AND (bar OR baz)`; `foo | qux bar` == `(foo OR qux) AND bar`.
    let pairs = "foo bar\nfoo baz\nqux bar\nqux baz\n";
    assert!(run_filter(pairs, ["--no-sort", "foo bar | baz"]) == "foo bar\nfoo baz\n");
    assert!(run_filter(pairs, ["--no-sort", "foo | qux bar"]) == "foo bar\nqux bar\n");
    // Negation inside OR, left-to-right first-matching alternative scoring, and `--exact`.
    assert!(run_filter("alpha\nbeta\ngamma\n", ["--no-sort", "!alpha | beta"]) == "beta\ngamma\n");
    assert!(run_filter("foo_x\nfoobar\n", ["foo | foobar"]) == "foo_x\nfoobar\n");
    assert!(run_filter("foo_x\nfoobar\n", ["foobar | foo"]) == "foobar\nfoo_x\n");
    assert!(
        run_filter(
            "foobar\nbazqux\nf_o_o\n",
            ["--exact", "--no-sort", "foo | baz"]
        ) == "foobar\nbazqux\n"
    );
    // Leading, trailing, consecutive, and glued `|` tokens match `fzf`.
    assert!(run_filter("a|b\na\nb\n", ["|"]) == "a|b\n");
    assert!(run_filter("a|b\na\nb\n", ["| b"]) == "a|b\n");
    assert!(run_filter("a|b\na\nb\n", ["--no-sort", "a |"]) == "a|b\na\n");
    assert!(run_filter("ab\n|b\na\nb\n", ["--no-sort", "a | | b"]) == "ab\n|b\n");
    assert!(run_filter("alpha|beta\nalpha\nbeta\n", ["alpha|beta"]) == "alpha|beta\n");
    // Highlight paints only the winning alternative of each OR-group.
    assert!(
        run_filter("alpha beta\n", ["--highlight", "alpha | beta"])
            == "\x1b[1;32malpha\x1b[0m beta\n"
    );
}

fn plan(query: &str, text: &str, exact: bool) -> Plan {
    let query = Query::parse(query, exact, Case::Smart);
    Plan::new(query, b'\n', text.as_bytes())
}
fn search<'a>(text: &'a str, plan: &'a Plan) -> Search<'a> {
    Search {
        text: text.as_bytes(),
        plan,
        separator: b'\n',
    }
}
/// The start, the whole length and the score of each hit.
fn rows(hits: &[Hit]) -> Vec<(usize, usize, i64)> {
    hits.iter()
        .map(|h| (h.start, h.raw_len(), h.score))
        .collect()
}

#[test]
fn parallel_scoring_keeps_absolute_offsets_across_crlf_long_lines_and_local_heap_ties() {
    let mut text = String::new();
    for i in 0..200 {
        text += &format!("src/controller_{i}\r\ncontroller_extra_{i}\n");
    }
    text += &format!("{}controller\ncontroller", "x".repeat(8192));
    let plan = plan("controller", &text, false);
    let search = search(&text, &plan);
    let serial = search.collect_part(0, text.len(), None);
    let all = search.collect_parts(None, 8);
    assert!(all.len() == 402 && rows(&all) == rows(&serial));
    let best = |mut hits: Vec<Hit>| {
        crate::records::sort(&mut hits, false);
        rows(&hits)
    };
    let local = search.collect_parts(Some(3), 8);
    let expected = search.collect_part(0, text.len(), Some(3));
    assert!(local.len() == 3 && expected.len() == 3);
    let local = best(local);
    assert!(local == best(expected) && local == best(serial)[..3]);
}

#[test]
fn crlf_candidate_bytes_are_preserved_verbatim_on_output_while_anchors_still_match_cleanly() {
    let crlf = "alpha\r\nbeta\r\n";
    assert!(run_filter(crlf, ["beta"]) == "beta\r\n");
    assert!(run_filter(crlf, ["--no-sort", "beta"]) == "beta\r\n");
    assert!(run_filter(crlf, [""]) == "alpha\r\nbeta\r\n");
    assert!(run_filter(crlf, ["beta$"]) == "beta\r\n");
    assert!(run_filter(crlf, ["^beta$"]) == "beta\r\n");
    assert!(run_filter(crlf, ["!alpha"]) == "beta\r\n");
    assert!(run_filter(crlf, ["--highlight", "beta$"]) == "\x1b[1;32mbeta\x1b[0m\r\n");
    assert!(run_filter(crlf, ["--print0", "beta"]) == "beta\r\0");
    let scored = run_filter(crlf, ["--score", "beta"]);
    assert!(scored == "116\tbeta\r\n" && scored == oracle_filter(crlf, ["--score", "beta"]));
}

#[test]
fn smart_case_literal_skip_does_not_drop_inverse_only_fold_targets_like_for() {
    assert!(run_filter("ẞ\n", ["ß"]) == "ẞ\n");
    assert!(run_filter("foo\nbarẞ\nbaz\n", ["ß"]) == "barẞ\n");
}

#[test]
fn bounded_top_k_stays_active_past_4096_in_serial_and_parallel_paths_and_caps_initial_reserve_for_u64_max()
 {
    let (many, best) = ("qaa\n".repeat(3000), "q\n".repeat(4096) + "qa\n");
    let text = format!("{many}{best}{many}");
    let total = 10_097;
    assert!(run_filter(&text, ["-j", "1", "--limit", "4097", "q"]) == best);

    let plan = plan("q", &text, false);
    let search = search(&text, &plan);
    let check = |mut hits: Vec<Hit>| {
        hits.sort_by_key(|h| h.start);
        let short = (0..4096).map(|i| (12_000 + i * 2, 1, 32));
        assert!(rows(&hits) == short.chain([(20_192, 2, 32)]).collect::<Vec<_>>());
    };
    let serial = |limit| search.collect_part(0, text.len(), limit);
    check(serial(Some(4097)));
    check(search.collect_parts(Some(4097), 2));
    let sorted = |mut hits: Vec<Hit>| {
        crate::records::sort(&mut hits, false);
        rows(&hits)
    };
    let all = sorted(serial(None));
    assert!(all.len() == total);
    assert!(sorted(serial(Some(usize::MAX))) == all);
    assert!(sorted(search.collect_parts(Some(usize::MAX), 2)) == all);
    for threads in ["1", "4"] {
        let args = ["-j", threads, "--limit", "18446744073709551615", "q"];
        assert!(run_filter("qaa\nq\n", args) == "q\nqaa\n");
    }
}

#[test]
fn bfzf_completions_emits_the_generated_shell_script_verbatim_and_rejects_bad_or_missing_shells() {
    let want_bash = spec().complete(Shell::Bash);
    let want_zsh = spec().complete(Shell::Zsh);
    let want_fish = spec().complete(Shell::Fish);
    let want_help = spec().help(ROOT, HelpLevel::Long);
    assert!(want_help.contains("--completions"));
    assert!(want_bash != want_help && want_bash.starts_with("# bash completion for hfzf"));
    assert!(
        parsed(["--completions", "bash"])
            .is_some_and(|o| matches!(o.task, Task::Print(t) if t == want_bash))
    );
    assert!(
        parsed(["--completions=bash"])
            .is_some_and(|o| matches!(o.task, Task::Print(t) if t == want_bash))
    );
    assert!(parsed(["--completions"]).is_none());
    assert!(parsed(["--completions", "bogus"]).is_none());
    assert!(parsed(["--completions=bogus"]).is_none());
    for (args, want) in [
        (&["--completions", "bash"][..], &want_bash),
        (&["--completions=bash"], &want_bash),
        (&["--completions", "zsh"], &want_zsh),
        (&["--completions=fish"], &want_fish),
    ] {
        let ran = exec(args, "");
        assert!(ran.code == 0 && ran.stdout() == want && ran.stderr.is_empty());
    }
    let broken = |errno| exec_raw(&words(&["--completions", "bash"]), b"", Some(errno)).code;
    assert!(broken(libc::EPIPE) == 0);
    assert!(broken(libc::ENOSPC) == 2);
}

#[test]
fn or_preserves_pending_state_across_discarded_marker_tokens_without_merging_consecutive_bars_fzf_0_75_0()
 {
    let tri = "a\nb\na b\n";
    assert!(run_filter(tri, ["--no-sort", "a | ^ b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | ! b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | ' b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "--exact", "a | ^ b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | ^ | b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | ! | b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | ' | b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | ^ ^ b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | ^ | ^ | b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | ^$ b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | !^$ b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | '$ b"]) == tri);
    assert!(run_filter(tri, ["--no-sort", "a | !'$ b"]) == tri);
    // Lone `$` stays a literal `$` term, so `a | $ b` is `(a OR '$') AND b`, while `a | $ | b` is `a OR '$' OR b`.
    assert!(run_filter(tri, ["--no-sort", "a | $ b"]) == "a b\n");
    assert!(run_filter("a\nb\n$ b\na b\n", ["--no-sort", "a | $ b"]) == "$ b\na b\n");
    assert!(run_filter(tri, ["--no-sort", "a | $ | b"]) == tri);
    assert!(run_filter("a\nb\n$\nx\n", ["--no-sort", "a | $ | b"]) == "a\nb\n$\n");
    // Consecutive `|` turns the second bar literal; a discarded marker before a second `|` separates the two bars.
    assert!(run_filter(tri, ["--no-sort", "a | | b"]) == "a b\n");
    assert!(run_filter("a\nb\na b\n| b\n|\n", ["--no-sort", "a | | b"]) == "a b\n| b\n");
    assert!(run_filter(tri, ["--no-sort", "a | ^ | | b"]) == "a b\n");
    assert!(run_filter("a\nb\na b\n| b\n|\n", ["--no-sort", "a | ^ | | b"]) == "a b\n| b\n");
    assert!(run_filter(tri, ["--no-sort", "a | | | b"]) == tri);
    assert!(run_filter("a\nb\n|\nx\n", ["--no-sort", "a | | | b"]) == "a\nb\n|\n");
    assert!(run_filter(tri, ["--no-sort", "a | | ^ b"]) == "a b\n");
    assert!(run_filter(tri, ["--no-sort", "a | | ^ | b"]) == tri);
    // Leading, trailing, and marker-before-bar edge cases.
    assert!(run_filter(tri, ["--no-sort", "| a"]).is_empty());
    assert!(run_filter("a\na |\n| b\n", ["--no-sort", "| a"]) == "a |\n");
    assert!(run_filter("a\nb\n|\na |\n", ["--no-sort", "| | a"]) == "a\n|\na |\n");
    assert!(run_filter(tri, ["--no-sort", "a |"]) == "a\na b\n");
    assert!(run_filter("a\nb\n|\na |\n", ["--no-sort", "a | |"]) == "a\n|\na |\n");
    assert!(run_filter(tri, ["--no-sort", "a | ^"]) == "a\na b\n");
    assert!(run_filter(tri, ["--no-sort", "a | ^ |"]) == "a\na b\n");
    assert!(run_filter("a\nb\na b\n| b\n", ["--no-sort", "^ | b"]) == "| b\n");
    assert!(run_filter("a\nb\na b\n| b\n", ["--no-sort", "| ^ b"]) == "| b\n");
    assert!(run_filter("a\nb\n|\n| b\n", ["--no-sort", "| ^ | b"]) == "b\n|\n| b\n");
    assert!(run_filter("a\nb\nc\na b\na c\nb c\n", ["--no-sort", "a | ^ b c"]) == "a c\nb c\n");
    assert!(run_filter("a\nb\nc\na b\na c\nb c\n", ["--no-sort", "a b | ^ c"]) == "a b\na c\n");
    assert!(sizes(&groups("a | ^ b", false)) == [2]);
    assert!(sizes(&groups("a | ^ | b", false)) == [2]);
    assert!(sizes(&groups("a | | b", false)) == [2, 1]);
    assert!(sizes(&groups("a | ^ | | b", false)) == [2, 1]);
    assert!(sizes(&groups("a | $ b", false)) == [2, 1]);
}

/// The texts of all terms.
fn needles(query: &str) -> Vec<Vec<String>> {
    let text = |t: &Term| String::from_utf8(t.needle.text().to_vec()).unwrap();
    let all = groups(query, false);
    all.iter().map(|g| g.iter().map(text).collect()).collect()
}

#[test]
fn bfzf_decodes_escaped_spaces_and_preserves_literal_backslashes_and_pipes_like_fzf_0_75_0() {
    let ran = exec(["foo\\ bar"], "foo bar\n");
    assert!(ran.code == 0 && ran.stdout() == "foo bar\n");
    assert!(exec(["| a"], "a\nb\na b\n").code == 1);
    assert!(
        run_filter(
            "foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n",
            ["--no-sort", "foo\\ bar"]
        ) == "foo bar\nfxoxo bxaxr\n"
    );
    assert!(
        run_filter(
            "foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n",
            ["--no-sort", "--exact", "foo\\ bar"]
        ) == "foo bar\n"
    );
    assert!(
        run_filter(
            "foo bar\nfxoxo bxaxr\nfoo\\ bar\nbar foo\n",
            ["--no-sort", "'foo\\ bar"]
        ) == "foo bar\n"
    );
    assert!(
        run_filter(
            "foo bar\nfxoxo bxaxr\nbar foo\n",
            ["--no-sort", "--exact", "'foo\\ bar"]
        ) == "foo bar\nfxoxo bxaxr\n"
    );
    assert!(
        run_filter(
            "foo bar\nx foo bar y\nxfoo bar\nfoo barx\n_foo bar_\n",
            ["--no-sort", "'foo\\ bar'"]
        ) == "foo bar\nx foo bar y\n_foo bar_\n"
    );
    assert!(
        run_filter(
            "foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n",
            ["--no-sort", "!foo\\ bar"]
        ) == "bar foo\nfoobar\nfxoxo bxaxr\n"
    );
    assert!(
        run_filter(
            "foo bar\nbar foo\nfoobar\nfxoxo bxaxr\n",
            ["--no-sort", "!'foo\\ bar"]
        ) == "bar foo\nfoobar\n"
    );
    assert!(
        run_filter(
            "foo bar\nxfoo bar\nfoo barx\nfoo\\ bar\n",
            ["--no-sort", "^foo\\ bar$"]
        ) == "foo bar\n"
    );
    assert!(
        run_filter(
            "foo\\ bar\nfoo bar\nbar foo\\\n",
            ["--no-sort", "foo\\\\ bar"]
        ) == "foo\\ bar\n"
    );
    assert!(
        run_filter(
            "foo\\ bar\nfoo bar\nbar foo\\\n",
            ["--no-sort", "--exact", "foo\\\\ bar"]
        ) == "foo\\ bar\n"
    );
    assert!(
        run_filter("foo\\tbar\nfoo\tbar\nfootbar\n", ["--no-sort", "foo\\tbar"]) == "foo\\tbar\n"
    );
    assert!(run_filter("foo\\\nfoo\nfoo \n", ["--no-sort", "foo\\"]) == "foo\\\n");
    assert!(
        run_filter("a \\| b\na | b\na\nb\n\\| a b\n", ["--no-sort", "a \\| b"])
            == "a \\| b\n\\| a b\n"
    );
    assert!(
        run_filter(
            "a | b\na |\\ b\n| b a\na\nb\na b\n",
            ["--no-sort", "--exact", "a |\\ b"]
        ) == "a | b\n| b a\n"
    );
    assert!(
        run_filter(
            "foo bar\nbar foo\nbaz qux\nqux baz\nfoo qux\n",
            ["--no-sort", "foo\\ bar | baz\\ qux"]
        ) == "foo bar\nbaz qux\n"
    );
    assert!(run_filter("a b\n b\nb\na\n", ["--no-sort", "a | \\  b"]) == "a b\n b\n");
    assert!(run_filter("a \na b\na\nb\n", ["--no-sort", "a\\  | b"]) == "a \na b\nb\n");
    assert!(run_filter(" \na b\nab\n", ["--no-sort", "\\ "]) == " \na b\n");
    assert!(run_filter(" \na b\nab\n", ["--no-sort", "'\\ "]) == " \na b\n");
    assert!(run_filter(" \na b\na  b\na   b\n", ["--no-sort", "'\\ '"]) == " \na   b\n");
    assert!(
        run_filter(
            "foo bar\nfoo  bar\nbar foo \nfoobar\n",
            ["--no-sort", "foo\\  bar"]
        ) == "foo bar\nfoo  bar\nbar foo \n"
    );
    assert!(run_filter("a\n| b\nb\n", ["--no-sort", "a | |\\ b"]) == "a\n| b\n");
    assert!(run_filter("a\n b\nb\n", ["--no-sort", "a | \\ b"]) == "a\n b\n");
    assert!(
        run_filter(
            "café bar\ncafé\\ bar\nbar café\n",
            ["--no-sort", "--exact", "café\\ bar"]
        ) == "café bar\n"
    );
    assert!(run_filter("foo bar\n", ["--highlight", "foo\\ bar"]) == "\x1b[1;32mfoo bar\x1b[0m\n");
    assert!(needles("a |\\ b") == [&["a"][..], &["| b"]]);
    assert!(needles("foo\\ bar | baz\\ qux") == [&["foo bar", "baz qux"][..]]);
}

#[test]
fn folded_ascii_s_k_query_scoring_and_highlight_stay_independent_of_unrelated_non_ascii_records() {
    let long_line = format!("s{}/skxsxk", "\u{e9}".repeat(2048));
    let two = format!("{}\nxsk\n", long_line);
    let three = format!("{}\nxsk\n\u{017f}\n", long_line);
    let want_top = format!("54\t{}\n", long_line);
    let got_two = run_filter(&two, ["--score", "--limit", "1", "sk"]);
    let got_three = run_filter(&three, ["--score", "--limit", "1", "sk"]);
    assert!(got_two == want_top);
    assert!(got_three == want_top);
    assert!(got_two == oracle_filter(&two, ["--score", "--limit", "1", "sk"]));
    assert!(got_three == oracle_filter(&three, ["--score", "--limit", "1", "sk"]));
    let want_hl = format!("54\ts{}/\x1b[1;32msk\x1b[0mxsxk\n", "\u{e9}".repeat(2048));
    assert!(run_filter(&two, ["--score", "--highlight", "--limit", "1", "sk"]) == want_hl);
    assert!(run_filter(&three, ["--score", "--highlight", "--limit", "1", "sk"]) == want_hl);
}

#[test]
fn long_case_sensitive_exact_query_past_64_bytes_reuses_cached_matcher_kmp_slot_across_records() {
    let (needle, miss) = ("a".repeat(65), "a".repeat(64));
    let hit = format!("xx{}yy", needle);
    let corpus = format!("{}\n{}\n{}\n{}b\n", miss, hit, needle, miss);
    let want_scored = oracle_filter(&corpus, ["+i", "--exact", "--score", &needle]);
    assert!(run_filter(&corpus, ["+i", "--exact", "--score", &needle]) == want_scored);
    assert!(
        run_filter(&corpus, ["+i", "--exact", "--no-sort", &needle])
            == format!("{}\n{}\n", hit, needle)
    );
    assert!(
        run_filter(
            &corpus,
            ["+i", "--exact", "--no-sort", "--highlight", &needle]
        ) == format!(
            "xx\x1b[1;32m{}\x1b[0myy\n\x1b[1;32m{}\x1b[0m\n",
            needle, needle
        )
    );
    assert!(
        run_filter(
            format!("{}\n", needle),
            ["+i", "--exact", "--no-sort", &format!("!{needle}")]
        )
        .is_empty()
    );
}

#[test]
fn anchored_terms_trim_unicode_whitespace_like_fzf_0_75_0_while_preserving_raw_output_and_highlight_offsets()
 {
    let padded = " foo \n\tfoo\t\n\u{00a0}foo\u{00a0}\n foo bar \n  foo\n foo  \nfoo\n   \n";
    assert!(
        run_filter(padded, ["--no-sort", "^foo"])
            == " foo \n\tfoo\t\n\u{00a0}foo\u{00a0}\n foo bar \n  foo\n foo  \nfoo\n"
    );
    assert!(
        run_filter(padded, ["--no-sort", "foo$"])
            == " foo \n\tfoo\t\n\u{00a0}foo\u{00a0}\n  foo\n foo  \nfoo\n"
    );
    assert!(
        run_filter(padded, ["--no-sort", "^foo$"])
            == " foo \n\tfoo\t\n\u{00a0}foo\u{00a0}\n  foo\n foo  \nfoo\n"
    );
    assert!(run_filter(padded, ["--no-sort", "!^foo$"]) == " foo bar \n   \n");
    assert!(run_filter(padded, ["--no-sort", "^foo\\ bar$"]) == " foo bar \n");
    // Leading/trailing whitespace in the term itself disables trimming on that edge only.
    assert!(run_filter(padded, ["--no-sort", "^\\ foo"]) == " foo \n foo bar \n foo  \n");
    assert!(
        run_filter(
            " foo \n foo  \nfoo \nfoo  \nfoo\n",
            ["--no-sort", "^foo\\ $"]
        ) == " foo \nfoo \n"
    );
    assert!(run_filter("foo \nfoo  \n foo \nfoo\n", ["--no-sort", "foo\\ $"]) == "foo \n foo \n");
    assert!(run_filter(" \n  \n\t\n", ["--no-sort", "^\\ $"]) == " \n");
    assert!(
        run_filter(
            "\u{00a0}foo\n \u{00a0}foo\nfoo\n",
            ["--no-sort", "^\u{00a0}foo"]
        ) == "\u{00a0}foo\n"
    );
    // Other Unicode White_Space scalars (VT, FF, CR, EM SPACE, IDEOGRAPHIC SPACE, embedded LF under --read0).
    assert!(
        run_filter(
            "\u{000b}foo\u{000c}\n\rfoo\r\n\u{2003}foo\u{3000}\n",
            ["--no-sort", "^foo$"]
        ) == "\u{000b}foo\u{000c}\n\rfoo\r\n\u{2003}foo\u{3000}\n"
    );
    assert!(
        run_filter(
            "\nfoo\n\0 foo\0",
            ["--read0", "--print0", "--no-sort", "^foo$"]
        ) == "\nfoo\n\0 foo\0"
    );
    // Non-White_Space characters (U+001C, U+FEFF) are not trimmed.
    assert!(run_filter("\u{001c}foo\n\u{feff}foo\n", ["--no-sort", "^foo$"]).is_empty());
    // Sorted mode also trims anchors, preserves raw output bytes, and breaks score ties by record length.
    assert!(run_filter(" foo  \nfoo\n foo \n", ["^foo$"]) == "foo\n foo \n foo  \n");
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
    // Trimming stops at a byte that is no character.
    let lines = |args: [&'static str; 2], input: &[u8]| {
        let ran = exec(args, input);
        assert!(ran.code == 0);
        ran.stdout().to_string()
    };
    let (start, end) = (["--no-sort", "^foo"], ["--no-sort", "foo$"]);
    assert!(lines(start, b" \xfffoo\n \tfoo\n") == " \tfoo\n");
    assert!(lines(end, b"foo\xff \nfoo \n") == "foo \n");
    assert!(lines(end, b"foo\xc2\xa0\x80\nfoo\xc2\xa0\n") == "foo\u{a0}\n");
    assert!(exec(["^foo$"], "   \n").code == 1);
}

pub const USAGE: &str = "hfzf: bad arguments; see hfzf --help\n";

#[test]
fn conflicting_0_and_n_short_flags_fail_closed_with_exit_2_while_read0_and_limit_work() {
    assert!(parsed(["-0", "a"]).is_none());
    assert!(parsed(["-n", "1", "a"]).is_none());
    assert!(parsed(["-n1", "a"]).is_none());
    assert!(parsed(["-i0", "a"]).is_none());
    for (args, input) in [
        (&["-0", "a"][..], "a\0b\0"),
        (&["-n", "1", "a"], "a\nab\n"),
        (&["-n1", "a"], "a\nab\n"),
    ] {
        let ran = exec(args, input);
        assert!(ran.code == 2 && ran.stdout.is_empty() && ran.stderr == USAGE);
        assert!(ran.left == input.len());
    }
    for (args, input) in [
        (&["--read0", "a"][..], "a\0b\0"),
        (&["--limit", "1", "a"], "a\nab\n"),
        (&["--limit=1", "a"], "a\nab\n"),
    ] {
        let ran = exec(args, input);
        assert!(ran.code == 0 && ran.stdout() == "a\n" && ran.stderr.is_empty());
    }
    assert!(run_filter("-0\n-n\nx\n", ["--no-sort", "--", "-0"]) == "-0\n");
    assert!(run_filter("-0\n-n\nx\n", ["--no-sort", "--", "-n"]) == "-n\n");
}

#[test]
fn removed_0_and_n_before_fail_closed_under_help_and_version_while_values_and_literals_succeed() {
    let help0 = ["--help", "-0"];
    let helpn = ["-h", "-n"];
    let vern1 = ["-V", "-n1"];
    let veri0 = ["--version", "-i0"];
    assert!(parsed(help0).is_none());
    assert!(parsed(helpn).is_none());
    assert!(parsed(vern1).is_none());
    assert!(parsed(veri0).is_none());
    let lit_help = ["--help", "--", "-0"];
    let lit_ver = ["-V", "--", "-n1"];
    assert!(parsed(lit_help).is_some_and(
        |o| matches!(o.task, Task::Print(t) if t == spec().help(ROOT, HelpLevel::Long))
    ));
    assert!(parsed(lit_ver).is_some_and(|o| matches!(o.task, Task::Print(t) if t == version())));
    let f_val = ["-f", "-0"];
    assert!(parsed(f_val).is_some_and(|o| o.query == "-0"));
    let long_val = ["--query", "-n"];
    assert!(parsed(long_val).is_some_and(|o| o.query == "-n"));
    for args in [
        ["--help", "-0"],
        ["-h", "-n"],
        ["-V", "-n1"],
        ["--version", "-i0"],
    ] {
        let ran = exec(args, "alpha\n");
        assert!(ran.code == 2 && ran.stdout.is_empty() && ran.stderr == USAGE);
    }
    for (args, want) in [
        (["--help", "--", "-0"], spec().help(ROOT, HelpLevel::Long)),
        (["-V", "--", "-n1"], version()),
    ] {
        let ran = exec(args, "");
        assert!(ran.code == 0 && ran.stdout() == want && ran.stderr.is_empty());
    }
}

#[test]
fn dashdash_help_x0_exits_0_because_unknown_short_unit_x_stops_the_cluster_scan() {
    let a = ["--help", "-x0"];
    assert!(exec(a, "").code == 0);
}

#[test]
fn v_xn_exits_0_because_unknown_short_unit_x_stops_the_cluster_scan() {
    let a = ["-V", "-xn"];
    assert!(exec(a, "").code == 0);
}

#[test]
fn fast_scan_helpers_nth_record_end_packed_bucket_order_mode_anchors_or_screen_driver_and_paint() {
    assert!(line_end(b"a\nb\nc\n", b'\n', 1) == 1);
    assert!(line_end(b"a\nb\nc", b'\n', 2) == 3);
    assert!(line_end(b"a\nb", b'\n', 9) == 3);
    let long = "x\0".repeat(80);
    assert!(line_end(long.as_bytes(), 0, 40) == 79);
    assert!(line_end(long.as_bytes(), 0, 80) == 159);

    // Hits of few scores and lengths are only counted, and come out in the order of the ranking.
    let mut hits: Vec<Hit> = (0..260)
        .map(|i| Hit::new(i * 100 + 7, 10 + i % 3, i % 2 == 1, (i % 5) as i64 - 2))
        .collect();
    let counted = ranked(&hits).unwrap();
    assert!(ranked(&hits[..10]).is_none());
    hits.sort_by_key(|h| (-h.score, h.len(), h.start));
    assert!(rows(&counted) == rows(&hits));
    // 8,192 different scores of 1,024 hits are accepted, and one more is not.
    let spread = |score| {
        let mut hits = vec![Hit::new(0, 0, false, 0); 1024];
        hits[0].score = score;
        ranked(&hits).is_some()
    };
    assert!(spread(8191) && !spread(8192));
    let long = |len| {
        let mut hits = vec![Hit::new(0, 1024, true, 5); 256];
        hits[0] = Hit::new(0, len, len == 1024, 5);
        ranked(&hits)
    };
    assert!(long(1024).is_some_and(|hits| hits[0].raw_len() == 1025));
    assert!(long(1025).is_none());

    // Line breaks at the edges of the 64 bytes that are looked at together.
    let found = |query: &str, text: &str, exact: bool| {
        let plan = plan(query, text, exact);
        search(text, &plan).collect(None, 1).len()
    };
    let break_at_63 = format!("{}foo.blood\r\nbar.rs\r\n", "x".repeat(54));
    assert!(found(".blood$", &break_at_63, false) == 1);
    let double_break = format!("{}foo.blood\n\nfoo.blood\n\r\ny", "x".repeat(55));
    assert!(found(".blood$", &double_break, false) == 2);
    let text = "  src/mod.blood\r\nother.rs\r\n".repeat(10)
        + "zzzz_tail_line_without_newline_longer_than_sixty_four_bytes_for_exact_scan_a";
    for (query, exact, want) in [
        ("^src/", false, 10),
        (".blood$", false, 10),
        ("a", true, 1),
        ("z", true, 1),
        ("blood", true, 10),
    ] {
        assert!(found(query, &text, exact) == want, "{query}");
    }
    assert!(found("o", &"oo\n".repeat(64), true) == 64);

    let lead = |query: &str| plan(query, &text, false).lead;
    assert!(
        lead("main !test")
            == Lead::Group {
                group: 0,
                scored: true
            }
    );
    assert!(matches!(
        lead("src main blood"),
        Lead::Group { scored: false, .. }
    ));
    assert!(lead("alpha | beta") == Lead::None);
    // A line below 64 bytes is looked at once for all alternatives.
    let filler = "0123456789".repeat(6);
    let matches = |query: &str, line: &str| found(query, &format!("{line}\n{filler}"), false) == 1;
    assert!(matches("alpha | beta", "hello world alpha"));
    assert!(!matches("alpha | beta", "hello world"));
    // The digits match as well.
    let negated = |line: &str| {
        found(
            "!world | nope",
            &format!(
                "{line}
{filler}"
            ),
            false,
        )
    };
    assert!(negated("hello") == 2 && negated("hello world") == 1);
    for query in ["s | z", "k | z"] {
        let line = "\u{17f}ky_\u{212a}ey_";
        let query = Query::parse(query, false, Case::Insensitive);
        let text = format!("{line}\n{filler}");
        let plan = Plan::new(query, b'\n', text.as_bytes());
        assert!(search(&text, &plan).collect(None, 1).len() == 1);
    }

    let mut out = Vec::new();
    paint(&mut out, b"\xff\x80ab", &[2]);
    assert!(out == b"\xff\x80\x1b[1;32ma\x1b[0mb");
}

#[test]
fn streamed_filter_text_matches_buffered_output_for_packed_unpacked_score_empty_query_and_64b_copies()
 {
    let kinds = [
        "src/a_very_long_path_segment_exceeding_sixty_four_bytes_for_copy_line_stage_main.blood\r\n",
        "pkg/main_exact_thirty_two_bytes!\n",
        "main/tail_line_no_pad_45_bytes_overlapping_32\n",
    ];
    let lines: String = (0..270).map(|i| kinds[i % 3]).collect();
    let rows = "row\nwith\nlf\0".repeat(20) + "last_no_nul";
    for (text, args) in [
        (&lines, &["--score", "main"][..]),
        (&lines, &["--no-sort", "--score", "main"]),
        (&lines, &["--score", "--limit=5", "main"]),
        (&lines, &["--limit=5", "src main"]),
        (&lines, &[""]),
        (&lines, &["--score", ""]),
        (&rows, &["--read0", ""]),
        (&rows, &["--read0", "--print0", ""]),
        (&rows, &["--read0", "--limit=3", ""]),
        (&lines, &["--print0", ""]),
    ] {
        assert!(
            run_filter(text, args) == oracle_filter(text, args),
            "{args:?}"
        );
    }
}
