//! `pattern_tests.blood`: the command line, the patterns and the filters of size and time.

use super::support::*;
use crate::cli::{Expect, FLAGS, Flag, by_short, cluster, extension, long_takes_word, scan};
use crate::filter::{self, MetaFilter, SizeRange, cutoff};
use crate::out::{Sink, Style, push_colored};
use crate::walk::{ExtFilter, keeps_cwd_prefix, span_in_printed};
use crate::{resolve_changed, wants_color};
use heme_walk::excluded;

const NS: i64 = 1_000_000_000;

/// The daylight saving time of New York in 2026: UTC-4 from 8 March to 1 November.
fn new_york(utc: i64) -> i64 {
    if (1_772_953_200..1_793_512_800).contains(&utc) {
        -14_400
    } else {
        -18_000
    }
}

/// Noon of 1 July 2026 in New York.
const NEW_YORK_NOW: i64 = 1_782_921_600 * NS;

/// The daylight saving time of Berlin in 2026: UTC+2 from 29 March to 25 October.
fn berlin(utc: i64) -> i64 {
    if (1_774_746_000..1_792_890_000).contains(&utc) {
        7_200
    } else {
        3_600
    }
}

/// A zone like Havana's, where the clock goes back from 01:00 to midnight.
fn midnight_fold(utc: i64) -> i64 {
    if (1_772_949_600..1_793_509_200).contains(&utc) {
        -14_400
    } else {
        -18_000
    }
}

fn parse_date(text: &str) -> Option<i64> {
    filter::parse_date(text.as_bytes())
}

fn parse_span(text: &str) -> Option<filter::Span> {
    filter::parse_span(text.as_bytes())
}

/// The year, month and day, and the hour, minute and second of an instant in UTC.
fn utc(ns: i64) -> ([i32; 3], [i32; 3]) {
    let secs = ns.div_euclid(NS) as libc::time_t;
    // SAFETY: an all-zero `tm` is a valid value to be overwritten.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers refer to live locals, and `gmtime_r` keeps neither.
    assert!(!unsafe { libc::gmtime_r(&secs, &mut tm) }.is_null());
    (
        [tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday],
        [tm.tm_hour, tm.tm_min, tm.tm_sec],
    )
}

fn range(spec: &str) -> SizeRange {
    SizeRange::parse(spec).unwrap()
}

fn size_ok(sizes: &[SizeRange], len: u64) -> bool {
    let filter = MetaFilter {
        sizes: sizes.to_vec(),
        ..MetaFilter::default()
    };
    filter.size_ok(len)
}

fn changed(newer: Option<i64>, older: Option<i64>) -> MetaFilter {
    MetaFilter {
        newer,
        older,
        ..MetaFilter::default()
    }
}

fn resolved(mode: When) -> When {
    if wants_color(mode) {
        When::Always
    } else {
        When::Never
    }
}

fn changed_ok(mtime: i64, filter: &MetaFilter) -> bool {
    filter.time_ok(mtime)
}

fn ext_ok(exts: Words, leaf: &str) -> bool {
    ExtFilter::new(&exts).matches(leaf.as_bytes())
}

/// Whether the regex is accepted.
fn regex_ok(text: &str) -> bool {
    Pattern::new(text.as_bytes(), Kind::Regex, false, false).is_ok()
}

fn refused(text: &str, fold: bool) -> heme_regex::Refused {
    match Pattern::new(text.as_bytes(), Kind::Regex, fold, false) {
        Err(refused) => refused,
        Ok(_) => panic!("accepted"),
    }
}

/// excludes preserve trailing-slash dir_only and leading-slash root anchors
#[test]
fn excludes_preserve_trailing_slash_dir_only_and_leading_slash_root_anchors() {
    let globs = vec![Glob::parse("build/")];
    assert!(excluded(&globs, "build", EntryKind::Dir));
    assert!(excluded(&globs, "src/build", EntryKind::Dir));
    assert!(!excluded(&globs, "build", EntryKind::File));
    assert!(!excluded(&globs, "build.rs", EntryKind::Dir));
    let keep = vec![Glob::parse("build/"), Glob::parse("!build")];
    assert!(!excluded(&keep, "build", EntryKind::Dir));
    let rooted = vec![Glob::parse("/build")];
    assert!(excluded(&rooted, "build", EntryKind::Dir));
    assert!(!excluded(&rooted, "src/build", EntryKind::Dir));
}

/// a depth or result count too large for u64 is a usage error, not a trap
#[test]
fn a_depth_or_result_count_too_large_for_u64_is_a_usage_error_not_a_trap() {
    assert!(complains(words!["--max-depth", "99999999999999999999"]));
    assert!(complains(words!["--min-depth", "99999999999999999999"]));
    assert!(complains(words!["--max-results", "99999999999999999999"]));
    assert!(!complains(words!["--max-depth", "18446744073709551615"]));
}

/// literal, fixed, glob, full-path and regex patterns agree with smart case
#[test]
fn literal_fixed_glob_full_path_and_regex_patterns_agree_with_smart_case() {
    let root = fresh("b2_bfd_match");
    fixture(&root);
    assert!(search(words!["-t", "f"], "readme", &root).len() == 1);
    assert!(search(words!["-s", "-t", "f"], "readme", &root).len() == 0);
    assert!(search(words!["-t", "f"], "README", &root).len() == 1);
    assert!(search(words!["-F", "-t", "f"], "main.rs", &root).len() == 1);
    assert!(search(words!["-g", "-t", "f"], "*.md", &root).len() == 1);
    assert!(search(words!["-p", "-t", "f"], "nested", &root).len() == 1);
    assert!(search(words!["-t", "f"], "", &root).len() == 4);
    assert_same(
        search(words!["-F", "-t", "f"], ".md", &root),
        words!["README.md"],
    );
    assert!(search(words!["-t", "f"], "[a-z]+\\.rs", &root).len() == 1);
    assert!(search(words!["-E", "*.md", "-t", "f"], "", &root).len() == 3);
}

/// parsing reads short bundles, attached values, = values and long names
#[test]
fn parsing_reads_short_bundles_attached_values_values_and_long_names() {
    let o = parse(words![
        "-HIu",
        "-e",
        ".rs",
        "-d",
        "2",
        "--min-depth=1",
        "foo",
        "src"
    ]);
    assert!(o.hidden && o.no_ignore && (o.max_depth == Some(2)) && o.min_depth == 1);
    assert!(o.exts.len() == 1 && o.exts[0] == b"rs");
    assert!(o.pattern == b"foo" && o.roots.len() == 1 && o.roots[0] == b"src");
    assert!(o.kind == Kind::Literal && (o.fold));
    let g = parse(words![
        "-g",
        "-0",
        "-d",
        "9",
        "-d",
        "4",
        "--min-depth=3",
        "--min-depth=2",
        "--max-results",
        "7",
        "--max-results=3",
        "-c",
        "never",
        "-c",
        "always",
        "*.rs"
    ]);
    assert!(g.kind == Kind::Glob && g.print0 && (g.color == When::Always));
    assert!((g.max_depth == Some(4)) && g.min_depth == 2 && g.max_results == 3);
    assert!(g.roots[0] == b".");
    let r = parse(words!["^fn +[a-z]", "-t", "f"]);
    assert!(r.kind == Kind::Regex && (r.fold));
    let u = parse(words!["^Fn +[a-z]"]);
    assert!(u.kind == Kind::Regex && (!u.fold));
    let p = parse(words!["-p"]);
    assert!(p.full_path);
    assert!(
        complains(words!["--nope"])
            && complains(words!["-Z"])
            && complains(words!["-d"])
            && complains(words!["-t", "q"])
    );
}

/// boolean long flags honor =false and reject bogus inline values
#[test]
fn boolean_long_flags_honor_false_and_reject_bogus_inline_values() {
    let o = parse(words![
        "--hidden=false",
        "--no-ignore=false",
        "--quiet=false",
        "--print0=false",
        "--absolute-path=false"
    ]);
    assert!(
        !o.hidden
            && !o.no_ignore
            && !o.quiet
            && !o.print0
            && !o.absolute
            && (o.strip == When::Auto)
    );
    let toggled = parse(words![
        "-HIq",
        "--hidden=false",
        "--no-ignore=false",
        "--quiet=false",
        "--full-path",
        "--full-path=false"
    ]);
    assert!(!toggled.hidden && !toggled.no_ignore && !toggled.quiet && (!toggled.full_path));
    let unres = parse(words!["-u", "--unrestricted=false"]);
    assert!(!unres.hidden && !unres.no_ignore);
    let on = parse(words!["--hidden=true", "--quiet=true"]);
    assert!(on.hidden && on.quiet);
    assert!(
        complains(words!["--hidden=maybe"])
            && complains(words!["--help=true"])
            && complains(words!["--version=false"])
    );
}

/// resolve_color_mode honors NO_COLOR, FORCE_COLOR, and stdout TTY for auto
#[test]
fn resolve_color_mode_honors_no_color_force_color_and_stdout_tty_for_auto() {
    set_env("FORCE_COLOR", "1");
    assert!(resolved(When::Auto) == When::Always);
    assert!(resolved(When::Never) == When::Never);
    assert!(resolved(When::Always) == When::Always);
    set_env("FORCE_COLOR", "0");
    assert!(resolved(When::Auto) == When::Never);
    assert!(resolved(When::Always) == When::Always);
    unset_env("FORCE_COLOR");
    assert!(resolved(When::Auto) == When::Never);
    assert!(resolved(When::Always) == When::Always);
    set_tty(true);
    assert!(resolved(When::Auto) == When::Always);
    assert!(resolved(When::Never) == When::Never);
    set_env("NO_COLOR", "1");
    assert!(resolved(When::Auto) == When::Never);
    assert!(resolved(When::Always) == When::Always);
}

/// last-flag-wins for case and pattern kind, -- end-of-flags, and non-letter fold search
#[test]
fn last_flag_wins_for_case_and_pattern_kind_end_of_flags_and_non_letter_fold_search() {
    let ci = parse(words!["-s", "-i", "Foo"]);
    assert!(ci.fold);
    let cs = parse(words!["-i", "-s", "foo"]);
    assert!(!cs.fold);
    let back = parse(words!["-s", "-i", "--ignore-case=false", "foo"]);
    assert!(!back.fold);
    let fx = parse(words!["-g", "-F", "*.rs"]);
    assert!(fx.kind == Kind::Literal);
    let gl = parse(words!["-F", "-g", "*.rs"]);
    assert!(gl.kind == Kind::Glob);
    let dash = parse(words!["--", "-weird", "--root"]);
    assert!(dash.pattern == b"-weird" && dash.roots.len() == 1 && dash.roots[0] == b"--root");
    let help_lit = parse(words!["--", "--help"]);
    assert!(help_lit.pattern == b"--help");
    // Non-letter leading byte (`.` and `_`) under folded search scans once and finds exact span.
    let dot_pat = pattern(".md", Kind::Literal, true, false);
    assert!(matches!(dot_pat.span(b"README.MD"), Some((6, 9))));
    let under_pat = pattern("_x", Kind::Literal, true, false);
    assert!(under_pat.span(b"abc").is_none());
}

/// -e / --extension handles repeatable flags, leading dots, ASCII case folding, compound exts and dotfiles
#[test]
fn e_extension_handles_repeatable_flags_leading_dots_ascii_case_folding_compound_exts_and_dotfiles()
{
    let root = fresh("b2_bfd_ext");
    fs::make_dir_all(join(&root, "sub"));
    for f in [
        "a.rs",
        "b.RS",
        "c.blood",
        "d.BLOOD",
        "e.tar.gz",
        "f.TAR.GZ",
        ".hidden.rs",
        ".rs",
        "..rs",
        ".a.tar.gz",
        ".tar.gz",
        "..tar.gz",
        "nodot",
        "café.rs",
        "foo.é",
        "café",
        "sub/g.Rs",
    ] {
        fs::write(join(&root, f), "x");
    }
    if !cfg!(windows) {
        for f in ["trailing.", ".a.", "..."] {
            fs::write(join(&root, f), "x");
        }
    }
    // Multiple -e flags + leading dots + multiple leading dots + ASCII case insensitivity (even under -s).
    let rs_all = words!["..rs", ".hidden.rs", "a.rs", "b.RS", "café.rs", "sub/g.Rs"];
    assert_same(
        search(words!["-u", "-t", "f", "-e", "rs"], "", &root),
        &rs_all,
    );
    assert_same(
        search(words!["-u", "-t", "f", "-e", "RS"], "", &root),
        &rs_all,
    );
    assert_same(
        search(words!["-u", "-t", "f", "-e", ".rs"], "", &root),
        &rs_all,
    );
    assert_same(
        search(words!["-u", "-t", "f", "-e", "..rs"], "", &root),
        &rs_all,
    );
    assert_same(
        search(words!["-u", "-t", "f", "-s", "-e", "rs"], "", &root),
        &rs_all,
    );
    assert_same(
        search(words!["-H", "-t", "f", "-e", "rs"], "", &root),
        &rs_all,
    );
    assert_same(
        search(
            words!["-u", "-t", "f", "-e", "rs", "-e", ".blood"],
            "",
            &root,
        ),
        words![
            "..rs",
            ".hidden.rs",
            "a.rs",
            "b.RS",
            "c.blood",
            "café.rs",
            "d.BLOOD",
            "sub/g.Rs"
        ],
    );
    assert_same(
        search(
            words!["-u", "-t", "f", "--extension=RS", "--extension=.BLOOD"],
            "",
            &root,
        ),
        words![
            "..rs",
            ".hidden.rs",
            "a.rs",
            "b.RS",
            "c.blood",
            "café.rs",
            "d.BLOOD",
            "sub/g.Rs"
        ],
    );
    // Compound extensions + dotfiles.
    let tgz_all = words!["..tar.gz", ".a.tar.gz", "e.tar.gz", "f.TAR.GZ"];
    assert_same(
        search(words!["-u", "-t", "f", "-e", "tar.gz"], "", &root),
        &tgz_all,
    );
    assert_same(
        search(words!["-u", "-t", "f", "-e", ".tar.gz"], "", &root),
        &tgz_all,
    );
    assert_same(
        search(words!["-u", "-t", "f", "-e", "TAR.GZ"], "", &root),
        &tgz_all,
    );
    assert_same(
        search(words!["-u", "-t", "f", "-e", "a.tar.gz"], "", &root),
        words![],
    );
    // Empty and dot-only extensions match trailing-dot names only (not "." or "..").
    if !cfg!(windows) {
        assert_same(
            search(words!["-u", "-t", "f", "-e", ""], "", &root),
            words!["...", ".a.", "trailing."],
        );
        assert_same(
            search(words!["-u", "-t", "f", "-e", "."], "", &root),
            words!["...", ".a.", "trailing."],
        );
    }
    // Non-ASCII UTF-8 extensions slice cleanly on the ASCII '.' boundary without trapping.
    assert_same(
        search(words!["-u", "-t", "f", "-e", "é"], "", &root),
        words!["foo.é"],
    );
    assert_eq!(extension("...rs".as_bytes()), "rs".as_bytes());
    assert_eq!(extension("..".as_bytes()), "".as_bytes());
    assert!(!ext_ok(words![""], "."));
    assert!(!ext_ok(words![""], ".."));
    assert!(ext_ok(words![""], "..."));
    assert!(ext_ok(words![""], ".a."));
    assert!(ext_ok(words![""], "trailing."));
    assert!(!ext_ok(words!["rs"], ".rs"));
    assert!(ext_ok(words!["rs"], "..rs"));
    assert!(ext_ok(words!["rs"], ".hidden.rs"));
    assert!(ext_ok(words!["tar.gz"], "archive.TAR.GZ"));
    assert!(!ext_ok(words!["tar.gz"], ".tar.gz"));
    assert!(!ext_ok(words!["a"], "café"));
}

/// regex error spans compensate for smart-case (?i) prefix and a file PATH is refused at every depth
#[test]
fn regex_error_spans_compensate_for_smart_case_i_prefix_and_a_file_path_is_refused_at_every_depth()
{
    let span = refused("[unclosed", true);
    assert_eq!((span.from, span.to), (0, 9));
    let root = fresh("b2_bfd_file_root");
    let file = join(&root, "one.txt");
    fs::write(&file, "x");
    // `fd 10.5.2` refuses a PATH that is a regular file (`Search path ... is not a directory`):
    // a root is a directory to search, never a single entry. bfd says why on stderr and exits
    // 1 for every depth spelling and both engines, since the check runs before any walk.
    let cases = vec![
        words!["", &file],
        words!["-j", "1", "", &file],
        words!["-d", "0", "", &file],
        words!["-j", "1", "-d", "0", "", &file],
        words!["--min-depth", "1", "", &file],
        words!["-q", "", &file],
    ];
    for args in cases {
        clear_stdout();
        clear_stderr();
        assert!(exec_words(args.clone()) == 1);
        assert!(stdout_bytes().len() == 0);
        let err = stderr_text();
        assert!(err.contains("is not a directory"));
    }
    // One bad file root beside a good directory still searches, as `fd` does: the refusal is
    // a warning when another root could run, and only "no root at all" is the exit 1 above.
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["", &root, &file]) == 0);
    assert!(stdout_text().contains("one.txt"));
    assert!(stderr_text().contains("is not a directory"));
    // A root that does not exist reports its own reason, never a placeholder message.
    let missing = join(&root, "missing.txt");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["", &missing]) == 1);
    let miss = stderr_text();
    assert!(miss.contains("missing.txt") && !miss.contains("undefined"));
}

/// a leaf-only pattern holding / is refused, and fd's ./ prefix follows the root form
#[test]
fn a_leaf_only_pattern_holding_is_refused_and_fds_prefix_follows_the_root_form() {
    let implicit = parse(words!["x"]);
    assert!(!keeps_cwd_prefix(&implicit));
    assert!(keeps_cwd_prefix(&parse(words!["x", "."])));
    assert!(keeps_cwd_prefix(&parse(words!["-0", "x"])));
    assert!(!keeps_cwd_prefix(&parse(words![
        "--strip-cwd-prefix",
        "-0",
        "x"
    ])));
    assert!(keeps_cwd_prefix(&parse(words![
        "--strip-cwd-prefix=never",
        "x"
    ])));
    assert!(!keeps_cwd_prefix(&parse(words![
        "--strip-cwd-prefix=always",
        "x"
    ])));
    // fd refuses every form of `--strip-cwd-prefix` beside an explicit path, since that path's
    // prefix is the thing that would have to go.
    assert!(complains(words!["--strip-cwd-prefix", "x", "."]));
    assert!(complains(words!["--strip-cwd-prefix=auto", "x", "."]));
    assert!(!complains(words!["--strip-cwd-prefix", "x"]));
    assert!(!complains(words!["--strip-cwd-prefix=never", "x"]));
    let root = fresh("b2_bfd_parity");
    fs::make_dir_all(join(&root, "src"));
    fs::write(join(&root, "src/main.rs"), "x");
    fs::write(join(&root, "alpha.txt"), "x");
    // A leaf-only pattern with a separator can never match, so fd refuses it and exits 1.
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["src/main", &root]) == 1);
    assert!(stdout_bytes().len() == 0);
    assert!(stderr_text().contains("holds a path separator"));
    // `-p` accepts the same pattern, and a search that finds nothing exits 0 like fd (1 only
    // for -q and its --has-results alias).
    assert!(exec_words(words!["-p", "", &root]) == 0);
    assert!(exec_words(words!["zzz_no", &root]) == 0);
    assert!(exec_words(words!["--has-results", "zzz_no", &root]) == 1);
    assert!(exec_words(words!["-q", "zzz_no", &root]) == 1);
    assert!(exec_words(words!["--has-results", "alpha", &root]) == 0);
}

/// -p reads the whole printed path, so a rooted pattern matches below it
#[test]
fn p_reads_the_whole_printed_path_so_a_rooted_pattern_matches_below_it() {
    let root = fresh("b2_bfd_fullpath");
    fs::make_dir_all(join(&root, "src/nested"));
    fs::write(join(&root, "src/main.rs"), "x");
    assert_same(
        search(words!["-p", "-t", "f"], "/src/main", &root),
        words!["src/main.rs"],
    );
    assert_same(
        search(words!["-p", "-t", "d"], "nested$", &root),
        words!["src/nested/"],
    );
    assert_same(
        search(words!["-p", "-t", "d"], "nested", &root),
        words!["src/nested/"],
    );
    assert_same(
        search(words!["-t", "d"], "nested", &root),
        words!["src/nested/"],
    );
}

/// -j / --threads and -L / --follow / --no-follow parse all flag forms cleanly
#[test]
fn j_threads_and_l_follow_no_follow_parse_all_flag_forms_cleanly() {
    let d = parse(words!["pat"]);
    assert!(d.threads == 0 && !d.follow);
    assert!(parse(words!["-j", "1", "pat"]).threads == 1);
    assert!(parse(words!["-j4", "pat"]).threads == 4);
    assert!(parse(words!["--threads", "8", "pat"]).threads == 8);
    assert!(parse(words!["--threads=12", "pat"]).threads == 12);
    assert!(parse(words!["-HIj", "3", "pat"]).threads == 3);
    assert!(parse(words!["-j", "2", "-j", "6", "pat"]).threads == 6);
    assert!(parse(words!["-L", "pat"]).follow);
    assert!(parse(words!["--follow", "pat"]).follow);
    assert!(!parse(words!["-L", "--no-follow", "pat"]).follow);
    assert!(parse(words!["--no-follow", "-L", "pat"]).follow);
    assert!(!parse(words!["-L", "--follow=false", "pat"]).follow);
    assert!(parse(words!["--no-follow=false", "pat"]).follow);
    assert!(complains(words!["-j"]));
    assert!(complains(words!["--threads"]));
    assert!(complains(words!["--threads=abc"]));
    assert!(complains(words!["--threads=99999999999999999999"]));
}

/// Windows -p normalizes separators 1-to-1 for ANSI color spans over multibyte UTF-8 without regex fallback
#[test]
fn windows_p_normalizes_separators_1_to_1_for_ansi_color_spans_over_multibyte_utf_8_without_regex_fallback()
 {
    // The parts with Windows paths are left out: `hfd` has no Windows build.
    let (body, leaf) = ("日本語/café.rs", "café.rs");
    let span = |pat: &Pattern| pat.span_in(body.as_bytes(), leaf.as_bytes());

    // A literal with a separator after multibyte UTF-8 is highlighted at its exact bytes.
    let lit = span(&pattern("語/caf", Kind::Literal, false, true)).unwrap();
    let style = Style {
        terminator: b'\n',
        color: true,
        ..Style::default()
    };
    let mut sink = Sink::new(&style, false, 0);
    sink.record(b"", body.as_bytes(), lit, false);
    assert_eq!(
        sink.pending(),
        "日本\x1b[1;32m語/caf\x1b[0mé.rs\n".as_bytes()
    );
    assert_eq!(
        span(&pattern("語/CAF", Kind::Literal, true, true)),
        Some(lit)
    );
    assert_eq!(
        span(&pattern(b"\xe8\xaa\x9e/caf", Kind::Literal, false, true)),
        Some(lit)
    );

    assert!(span(&pattern("*本語/*é.rs", Kind::Glob, false, true)).is_some());
    assert!(span(&pattern("*本語/*é.RS", Kind::Glob, true, true)).is_some());

    let re = span(&pattern("本語/café\\.rs$", Kind::Regex, false, true)).unwrap();
    sink.clear();
    sink.record(b"", body.as_bytes(), re, false);
    assert_eq!(
        sink.pending(),
        "日\x1b[1;32m本語/café.rs\x1b[0m\n".as_bytes()
    );
    assert!(span(&pattern("\\\\", Kind::Regex, false, true)).is_none());

    // POSIX never translates a backslash in the path or in a literal or glob.
    let body = "日本語\\café.rs";
    let span = |pat: &Pattern| pat.span_in(body.as_bytes(), leaf.as_bytes());
    assert!(span(&pattern("語\\caf", Kind::Literal, false, true)).is_some());
    assert!(span(&pattern("語/caf", Kind::Literal, false, true)).is_none());
}

/// a Windows full-path glob matches backslash paths (the -p -g separator fold)
#[test]
fn a_windows_full_path_glob_matches_backslash_paths_the_p_g_separator_fold() {
    // The parts with Windows paths are left out: `hfd` has no Windows build.
    let p = pattern("src/**/foo.rs", Kind::Glob, false, true);
    assert!(p.span(b"src/sub/foo.rs").is_some());
    assert!(p.span(b"src/sub/deep/foo.rs").is_some());
    assert!(p.span(b"other/foo.rs").is_none());
    // A POSIX name keeps every byte: a backslash is an ordinary byte there.
    assert!(p.span(b"src\\sub\\foo.rs").is_none());
    let leaf = pattern("foo.rs", Kind::Glob, false, false);
    assert!(leaf.span(b"foo.rs").is_some());
    assert!(leaf.span(b"sub\\foo.rs").is_none());
}

/// --strip-cwd-prefix reads bare, =auto/=always/=never, and refuses every other spelling
#[test]
fn strip_cwd_prefix_reads_bare_auto_always_never_and_refuses_every_other_spelling() {
    assert!(parse(words!["--strip-cwd-prefix", "x"]).strip == When::Always);
    assert!(parse(words!["--strip-cwd-prefix=auto", "x"]).strip == When::Auto);
    assert!(parse(words!["--strip-cwd-prefix=always", "x"]).strip == When::Always);
    assert!(parse(words!["--strip-cwd-prefix=never", "x"]).strip == When::Never);
    // `fd` takes its value only inline, so the bare flag leaves the next word as the PATTERN.
    assert!(parse(words!["--strip-cwd-prefix", "x"]).pattern == b"x");
    assert!(complains(words!["--strip-cwd-prefix=false", "x"]));
    assert!(complains(words!["--strip-cwd-prefix=Always", "x"]));
    assert!(complains(words!["--strip-cwd-prefix=", "x"]));
    // Every form is refused beside an explicit PATH, whose own prefix is the one in question.
    assert!(complains(words!["--strip-cwd-prefix", "x", "."]));
    assert!(complains(words!["--strip-cwd-prefix=auto", "x", "."]));
    assert!(complains(words!["--strip-cwd-prefix=never", "x", "."]));
    // The prefix decision itself: `never` keeps `./`, `always` and the default drop it.
    assert!(keeps_cwd_prefix(&parse(words![
        "--strip-cwd-prefix=never",
        "x"
    ])));
    assert!(!keeps_cwd_prefix(&parse(words![
        "--strip-cwd-prefix=always",
        "x"
    ])));
    assert!(keeps_cwd_prefix(&parse(words![
        "-0",
        "--strip-cwd-prefix=auto",
        "x"
    ])));
    assert!(!keeps_cwd_prefix(&parse(words!["--strip-cwd-prefix", "x"])));
}

/// -1 is --max-results 1 read in argv order, with no --one-result long form
#[test]
fn t_1_is_max_results_1_read_in_argv_order_with_no_one_result_long_form() {
    assert!(parse(words!["-1", "x"]).max_results == 1);
    // The later spelling wins, exactly as `fd` reads them.
    assert!(parse(words!["-1", "--max-results", "5", "x"]).max_results == 5);
    assert!(parse(words!["--max-results", "5", "-1", "x"]).max_results == 1);
    assert!(parse(words!["--max-results=7", "-1", "x"]).max_results == 1);
    assert!(parse(words!["--max-results=5", "--max-results", "7", "x"]).max_results == 7);
    // `fd` spells this switch `-1` only, so the derived `--one-result` long is refused.
    assert!(complains(words!["--one-result", "x"]));
    assert!(complains(words!["--one-result=1", "x"]));
    let root = fresh("b2_bfd_w1_one");
    for k in 0..8 {
        fs::write(join(&root, format!("f_{k}.txt")), "x");
    }
    clear_stdout();
    assert!(exec_words(words!["-1", "-t", "f", "", &root]) == 0);
    assert!(walk_test_lines(stdout_text()) == 1);
    clear_stdout();
    assert!(exec_words(words!["-j", "8", "-1", "-t", "f", "", &root]) == 0);
    assert!(walk_test_lines(stdout_text()) == 1);
}

/// quiet conflicts with --max-results while preserving -q -1
#[test]
fn quiet_conflicts_with_max_results_while_preserving_q_1() {
    assert!(complains(words!["-q", "--max-results", "1", "x"]));
    assert!(complains(words!["--quiet", "--max-results", "5", "x"]));
    assert!(complains(words!["--quiet", "--max-results=1", "x"]));
    assert!(complains(words!["--max-results", "3", "-q", "x"]));
    assert!(complains(words!["-Hq", "--max-results", "1", "x"]));
    assert!(complains(words![
        "--has-results",
        "--max-results",
        "1",
        "x"
    ]));
    assert!(complains(words!["--max-results=0", "--has-results", "x"]));
    assert!(complains(words!["-q", "--max-results", "0", "x"]));
    assert!(complains(words!["--quiet", "-1", "--max-results=2", "x"]));
    assert!(complains(words!["-1", "-q", "--max-results", "1", "x"]));

    let conflict_msg = message(words!["-q", "--max-results", "1", "x"]);
    let t = conflict_msg;
    assert!(t == "the argument '--quiet' cannot be used with '--max-results'");

    let q_one = parse(words!["-q", "-1", "x"]);
    assert!(q_one.quiet && q_one.max_results == 1);
    assert!(parse(words!["--quiet", "-1", "x"]).quiet);
    assert!(parse(words!["--has-results", "-1", "x"]).quiet);
    assert!(parse(words!["-1", "-q", "x"]).quiet);
    assert!(parse(words!["-q1", "x"]).quiet);
    let overridden = parse(words!["-q", "--max-results=2", "-1", "x"]);
    assert!(overridden.quiet && overridden.max_results == 1);
    let unquiet = parse(words!["--quiet=false", "--max-results", "2", "x"]);
    assert!(!unquiet.quiet && unquiet.max_results == 2);

    let root = fresh("b2_bfd_quiet_cap");
    fs::write(join(&root, "hit.txt"), "x");

    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-q", "--max-results", "1", ".", &root]) == 2);
    assert!(stdout_text() == "");
    assert!(stderr_text().contains("the argument '--quiet' cannot be used with '--max-results'"));

    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-q", "-1", "hit", &root]) == 0);
    assert!(stdout_text() == "");
    assert!(exec_words(words!["-q", "-1", "no_such_match", &root]) == 1);
}

/// -S parses fd's signs, decimal and binary units, and refuses a unit-less number
#[test]
fn s_parses_fds_signs_decimal_and_binary_units_and_refuses_a_unit_less_number() {
    let exact = range("100b");
    assert!(exact.min == 100 && exact.max == 100);
    let min = range("+1k");
    assert!(min.min == 1000 && min.max == u64::MAX);
    let max = range("-1KiB");
    assert!(max.max == 1024 && max.min == 0);
    // Every `fd` spelling of a decimal/binary prefix and its optional trailing `b`.
    assert!(range("1kb").min == 1000);
    assert!(range("1K").min == 1000);
    assert!(range("1kib").min == 1024);
    assert!(range("1Mi").min == 1_048_576);
    assert!(range("2gi").min == 2_147_483_648);
    assert!(range("1t").min == 1_000_000_000_000);
    assert!(range("1Tb").min == 1_000_000_000_000);
    assert!(range("0b").min == 0);
    // `fd` requires a unit and refuses every other shape.
    assert!(SizeRange::parse("100").is_none());
    assert!(SizeRange::parse("+100").is_none());
    assert!(SizeRange::parse("").is_none());
    assert!(SizeRange::parse("+").is_none());
    assert!(SizeRange::parse("1.5k").is_none());
    assert!(SizeRange::parse("1bb").is_none());
    assert!(SizeRange::parse("1bib").is_none());
    assert!(SizeRange::parse("+50a").is_none());
    assert!(SizeRange::parse("99999999999999999999b").is_none());
}

/// -S is a conjunction: every filter must admit the file, and no filter admits everything
#[test]
fn s_is_a_conjunction_every_filter_must_admit_the_file_and_no_filter_admits_everything() {
    let both: Vec<SizeRange> = vec![range("+100b"), range("-2k")];
    assert!(size_ok(&both, 100));
    assert!(size_ok(&both, 2000));
    assert!(!size_ok(&both, 99));
    assert!(!size_ok(&both, 2001));
    let none: Vec<SizeRange> = vec![];
    assert!(size_ok(&none, 0));
    assert!(size_ok(&none, 10_000_000));
}

/// -S is read by the raw scanner at every spelling, including a leading-sign value
#[test]
fn s_is_read_by_the_raw_scanner_at_every_spelling_including_a_leading_sign_value() {
    assert!(parse(words!["-S", "+1k", "x"]).meta.sizes.len() == 1);
    assert!(parse(words!["-S", "-1k", "x"]).meta.sizes.len() == 1);
    assert!(parse(words!["-S1k", "x"]).meta.sizes.len() == 1);
    assert!(parse(words!["--size=1ki", "x"]).meta.sizes.len() == 1);
    assert!(
        parse(words!["-S", "+1k", "--size", "-2k", "x"])
            .meta
            .sizes
            .len()
            == 2
    );
    assert!(complains(words!["-S", "zz", "x"]));
    assert!(complains(words!["--size", "100", "x"]));
}

/// durations parse one or more terms with fd's units; a missing unit is refused
#[test]
fn durations_parse_one_or_more_terms_with_fds_units_a_missing_unit_is_refused() {
    let ten = parse_span("10min").unwrap();
    assert!(ten.nanos == 600_000_000_000 && ten.days == 0 && ten.months == 0);
    assert!(parse_span("2h").unwrap().nanos == 7_200_000_000_000);
    assert!(parse_span("2 hours").unwrap().nanos == 7_200_000_000_000);
    assert!(parse_span("3d").unwrap().days == 3);
    assert!(parse_span("1w").unwrap().days == 7);
    assert!(parse_span("1mo").unwrap().months == 1);
    assert!(parse_span("2months").unwrap().months == 2);
    assert!(parse_span("1y").unwrap().years == 1);
    assert!(
        parse_span("1y2mo3d").unwrap().years == 1 && parse_span("1y2mo3d").unwrap().months == 2
    );
    assert!(parse_span("1h30m").unwrap().nanos == 5_400_000_000_000);
    assert!(parse_span("30s").unwrap().nanos == 30_000_000_000);
    assert!(parse_span("5ms").unwrap().nanos == 5_000_000);
    assert!(parse_span("xyz").is_none());
    assert!(parse_span("1").is_none());
    assert!(parse_span("1M").is_none());
    assert!(parse_span("").is_none());
    assert!(parse_span("h").is_none());
}

/// dates parse zone-less local, zoned RFC 3339, compact and @seconds forms
#[test]
fn dates_parse_zone_less_local_zoned_rfc_3339_compact_and_seconds_forms() {
    // 2020-01-01T00:00:00Z is 1577836800 seconds since the epoch.
    set_zone(|_| 0);
    assert!(parse_date("2020-01-01").unwrap() == 1_577_836_800_000_000_000);
    assert!(parse_date("20200101").unwrap() == 1_577_836_800_000_000_000);
    assert!(parse_date("2020-01-01T00:00:00Z").unwrap() == 1_577_836_800_000_000_000);
    assert!(
        parse_date("2020-01-01T00:00:00+02:00").unwrap()
            == 1_577_836_800_000_000_000 - 7_200_000_000_000
    );
    assert!(
        parse_date("2020-01-01 12:00:00").unwrap()
            == 1_577_836_800_000_000_000 + 43_200_000_000_000
    );
    assert_eq!(cutoff("@1000000000", 0), Some(1_000_000_000_000_000_000));
    assert!(cutoff("2020-13-01", 0).is_none());
    assert!(cutoff("2020-2-1", 0).is_none());
    assert!(cutoff("2020-02-30", 0).is_none());
    assert!(cutoff("nonsense", 0).is_none());
    // A zone-less date is local: two hours east of UTC names an instant two hours earlier.
    set_zone(|_| 7_200);
    assert!(
        parse_date("2020-01-01 00:00:00").unwrap() == 1_577_836_800_000_000_000 - 7_200_000_000_000
    );
}

/// local dates and calendar shifts use the target date's zone offset, preserving explicit zones
#[test]
fn local_dates_and_calendar_shifts_use_the_target_dates_zone_offset_preserving_explicit_zones() {
    set_zone(new_york);
    let july_now = NEW_YORK_NOW;
    let jan1_0430z = 1_767_241_800_000_000_000;
    let jan1_0500z = 1_767_243_600_000_000_000;
    let jan1_050001z = 1_767_243_601_000_000_000;
    // With a July clock (EDT -04:00), January midnight is 05:00Z (EST -05:00), not 04:00Z.
    assert!(parse_date("2026-01-01") == Some(jan1_0500z));
    assert!(cutoff("2026-01-01", july_now) == Some(jan1_0500z));
    assert!(cutoff("20260101", july_now) == Some(jan1_0500z));
    let mut opts = parse(words!["--changed-within", "2026-01-01"]);
    assert!(resolve_changed(&mut opts, july_now).is_none());
    assert!(opts.meta.newer == Some(jan1_0500z));
    let win = opts.meta;
    assert!(!changed_ok(jan1_0430z, &win));
    assert!(!changed_ok(jan1_0500z, &win));
    assert!(changed_ok(jan1_050001z, &win));
    // Explicit zones stay pinned rather than being replaced by the target local offset.
    assert!(parse_date("2026-01-01T00:00:00Z") == Some(1_767_225_600_000_000_000));
    assert!(parse_date("2026-01-01T00:00:00-04:00") == Some(1_767_240_000_000_000_000));
    assert!(parse_date("2026-01-01T00:00:00+0200") == Some(1_767_218_400_000_000_000));
    // Calendar shifts keep local wall-clock time across DST: 2026-07-01 12:00 EDT minus 6mo
    // is 2026-01-01 12:00 EST (17:00Z), and 2026-03-09 01:00 EDT minus 1d is 2026-03-08 01:00 EST (06:00Z).
    assert!(cutoff("6mo", july_now) == Some(1_767_286_800_000_000_000));
    assert!(cutoff("1d", 1_773_032_400_000_000_000) == Some(1_772_949_600_000_000_000));
    // Explicit local dates choose the later instant in both gaps and folds (matching fd's
    // AmbiguousZoned::later), while explicit offsets stay exact and calendar subtraction uses
    // compatible disambiguation (earlier occurrence in a fold, pre-transition offset in a gap).
    assert!(parse_date("2026-03-08 02:30:00") == Some(1_772_955_000_000_000_000));
    assert!(cutoff("1d", 1_773_037_800_000_000_000) == Some(1_772_955_000_000_000_000));
    assert!(parse_date("2026-11-01 01:30:00") == Some(1_793_514_600_000_000_000));
    assert!(parse_date("2026-11-01T01:30:00-04:00") == Some(1_793_511_000_000_000_000));
    assert!(parse_date("2026-11-01T01:30:00-05:00") == Some(1_793_514_600_000_000_000));
    assert!(cutoff("1d", 1_793_601_000_000_000_000) == Some(1_793_511_000_000_000_000));
    assert!(cutoff("24h", 1_793_601_000_000_000_000) == Some(1_793_514_600_000_000_000));

    let fold_file_0600z = 1_793_512_800_000_000_000;
    let mut within_fold = parse(words!["--changed-within", "2026-11-01 01:30:00"]);
    assert!(resolve_changed(&mut within_fold, fold_file_0600z).is_none());
    assert!(!changed_ok(fold_file_0600z, &within_fold.meta));
    let mut before_fold = parse(words!["--changed-before", "2026-11-01 01:30:00"]);
    assert!(resolve_changed(&mut before_fold, fold_file_0600z).is_none());
    assert!(changed_ok(fold_file_0600z, &before_fold.meta));
}

/// DST fold disambiguation covers positive-offset zones, midnight date-only folds, and window edges
#[test]
fn dst_fold_disambiguation_covers_positive_offset_zones_midnight_date_only_folds_and_window_edges()
{
    // Europe/Berlin fall-back on 2026-10-25: 02:30 occurs at 00:30Z (CEST +02:00) and 01:30Z (CET +01:00).
    set_zone(berlin);
    let fold_earlier = 1_792_888_200 * 1_000_000_000;
    let file_0100z = 1_792_890_000 * 1_000_000_000;
    let fold_later = 1_792_891_800 * 1_000_000_000;
    let next_day_0230_cet = 1_792_978_200 * 1_000_000_000;
    assert!(parse_date("2026-10-25 02:30:00") == Some(fold_later));
    assert!(parse_date("2026-10-25T02:30:00+02:00") == Some(fold_earlier));
    assert!(parse_date("2026-10-25T02:30:00+01:00") == Some(fold_later));

    let mut within_opts = parse(words!["--changed-within", "2026-10-25 02:30:00"]);
    assert!(resolve_changed(&mut within_opts, file_0100z).is_none());
    assert!(!changed_ok(file_0100z, &within_opts.meta));

    let mut before_opts = parse(words!["--changed-before", "2026-10-25 02:30:00"]);
    assert!(resolve_changed(&mut before_opts, file_0100z).is_none());
    assert!(changed_ok(file_0100z, &before_opts.meta));

    // Calendar 1d back from 2026-10-26 02:30 CET (01:30Z) picks the earlier fold (00:30Z).
    assert!(cutoff("1d", next_day_0230_cet) == Some(fold_earlier));
    assert!(cutoff("24h", next_day_0230_cet) == Some(fold_later));

    // Midnight fall-back fold: date-only `2026-11-01` and compact `20261101` choose the later midnight (05:00Z).
    set_zone(midnight_fold);
    let mid_earlier = 1_793_505_600 * 1_000_000_000;
    let mid_later = 1_793_509_200 * 1_000_000_000;
    let next_mid_cst = 1_793_595_600 * 1_000_000_000;
    assert!(parse_date("2026-11-01") == Some(mid_later));
    assert!(parse_date("20261101") == Some(mid_later));
    assert!(cutoff("1d", next_mid_cst) == Some(mid_earlier));
}

/// 1677 and 2262 boundary instants combine days, time and offset before narrowing to i64
#[test]
fn t_1677_and_2262_boundary_instants_combine_days_time_and_offset_before_narrowing_to_i64() {
    set_zone(|_| 0);
    assert!(parse_date("1677-09-21T12:00:00Z") == Some(-9_223_329_600_000_000_000));
    assert!(cutoff("1677-09-21T12:00:00Z", 0) == Some(-9_223_329_600_000_000_000));
    assert!(parse_date("1677-09-21 12:00:00") == Some(-9_223_329_600_000_000_000));
    assert!(parse_date("1677-09-21T00:12:43.145224192Z") == Some(i64::MIN));
    assert!(parse_date("1677-09-21T00:12:43.145224191Z").is_none());
    assert!(parse_date("1677-09-21T00:00:00Z").is_none());
    assert!(parse_date("1677-09-20T23:00:00-02:00") == Some(-9_223_369_200_000_000_000));
    assert!(parse_date("2262-04-11T23:47:16.854775807Z") == Some(i64::MAX));
    assert!(parse_date("2262-04-11T23:47:16.854775808Z").is_none());
    assert!(parse_date("2262-04-12T00:00:00+02:00") == Some(9_223_365_600_000_000_000));
    // A calendar shift landing on 1677-09-21T12:00:00Z stays exact instead of saturating to i64::MIN.
    assert!(cutoff("106752d", 43_200_000_000_000) == Some(-9_223_329_600_000_000_000));
    assert!(cutoff("106752d 47min 16.9s", 3_600_500_000_000) == Some(-9_223_372_036_400_000_000));
    // Midnight 1677-09-21 in EST (-05:00) is 1677-09-21T05:00:00Z, which fits i64.
    set_zone(new_york);
    assert!(parse_date("1677-09-21") == Some(-9_223_354_800_000_000_000));
}

/// a duration is now minus its span, a calendar month shifts the local civil date
#[test]
fn a_duration_is_now_minus_its_span_a_calendar_month_shifts_the_local_civil_date() {
    let now: i64 = 1_600_000_000_000_000_000;
    set_zone(|_| 0);
    assert_eq!(cutoff("2h", now), Some(now - 7_200_000_000_000));
    // 2020-09-13T12:26:40Z on a UTC clock: a calendar month back is 2020-08-13T12:26:40Z, keeping
    // the day of month and the time of day.
    let month_ago = cutoff("1mo", now).unwrap();
    assert_eq!(utc(month_ago), ([2020, 8, 13], [12, 26, 40]));
    let span = parse_span("1mo").unwrap();
    let month_ago = filter::before_now(&span, now).unwrap();
    assert_eq!(utc(month_ago).0[1..], [8, 13]);
}

/// changed_ok keeps fd's strict edges: newer than within, older than before
#[test]
fn changed_ok_keeps_fds_strict_edges_newer_than_within_older_than_before() {
    let w = changed(Some(5), Some(10));
    assert!(changed_ok(6, &w));
    assert!(!changed_ok(5, &w));
    assert!(changed_ok(9, &w));
    assert!(!changed_ok(10, &w));
    let only_after = changed(Some(5), None);
    assert!(changed_ok(5, &only_after) == false);
    let open = changed(None, None);
    assert!(changed_ok(0, &open));
}

/// resolve_changed fills both cutoffs in place and reports the first bad spec
#[test]
fn resolve_changed_fills_both_cutoffs_in_place_and_reports_the_first_bad_spec() {
    let mut opts = parse(words!["--changed-within", "1h", "--changed-before", "2h"]);
    let now = 1_600_000_000_000_000_000;
    set_zone(|_| 0);
    let bad = resolve_changed(&mut opts, now);
    assert!(bad.is_none());
    assert!(opts.meta.newer.is_some());
    assert!(opts.meta.older.is_some());
    assert!(opts.meta.newer.unwrap() > opts.meta.older.unwrap());
    let mut bad_opts = parse(words!["--changed-within", "nope"]);
    let bad = resolve_changed(&mut bad_opts, now);
    assert_eq!(bad.as_deref(), Some("nope"));
}

/// --changed-within/--changed-before filter a fresh tree exactly as fd does
#[test]
fn changed_within_changed_before_filter_a_fresh_tree_exactly_as_fd_does() {
    let root = fresh("b2_bfd_w2_time");
    fs::write(join(&root, "fresh.txt"), "x");
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, "sub/inner.txt"), "y");
    assert_same(
        filter_test_search(words!["--changed-within", "1h", "-t", "f"], "", &root),
        words!["fresh.txt", "sub/inner.txt"],
    );
    assert_same(
        filter_test_search(words!["--changed-before", "1h", "-t", "f"], "", &root),
        words![],
    );
    assert_same(
        filter_test_search(
            words!["--changed-within", "2000-01-01", "-t", "f"],
            "",
            &root,
        ),
        words!["fresh.txt", "sub/inner.txt"],
    );
    assert_same(
        filter_test_search(
            words!["--changed-before", "2000-01-01", "-t", "f"],
            "",
            &root,
        ),
        words![],
    );
    // Directories carry a modification time too, and `fd` filters them by it.
    assert_same(
        filter_test_search(words!["--changed-within", "1h", "-t", "d"], "", &root),
        words!["sub/"],
    );
    assert_same(
        filter_test_par_search(
            words!["--changed-within", "1h", "-t", "f", "-j", "4"],
            "",
            &root,
        ),
        words!["fresh.txt", "sub/inner.txt"],
    );
}

/// -p matches the absolute path, exactly as fd 10.5.2 does
#[test]
fn p_matches_the_absolute_path_exactly_as_fd_10_5_2_does() {
    let root = fresh("b2_bfd_fullpath_abs");
    fs::make_dir_all(join(&root, "src/nested"));
    fs::write(join(&root, "src/main.rs"), "x");
    fs::write(join(&root, "note.txt"), "x");
    // An absolute root is printed absolutely, so its record and its subject agree.
    probe_expect(
        words!["-j", "1", "-p", "-g", format!("{root}/*/*.rs"), &root],
        format!("{root}/src/main.rs\n"),
    );
    probe_expect(
        words!["-j", "4", "-p", "-g", format!("{root}/*/*.rs"), &root],
        format!("{root}/src/main.rs\n"),
    );
    // The default root prints its records relative, while the subject `-p` matches is
    // `$PWD/rel`: only a pattern rooted at the current directory reaches it. This is the
    // shape `fd 10.5.2` answers (verified live), and the one the printed path cannot fit.
    let cwd = fs::resolve(".");
    let (_, plain1, _) = probe_run(words!["-j", "1", "-d", "1", "-t", "f"]);
    let (_, plain4, _) = probe_run(words!["-j", "4", "-d", "1", "-t", "f"]);
    assert!(plain1.len() > 0);
    let (rc1, out1, err1) = probe_run(words![
        "-j",
        "1",
        "-d",
        "1",
        "-t",
        "f",
        "-p",
        "-F",
        format!("{cwd}/")
    ]);
    assert!(rc1 == 0 && err1 == "" && same(probe_lines_sorted(&out1), probe_lines_sorted(&plain1)));
    let (rc4, out4, err4) = probe_run(words![
        "-j",
        "4",
        "-d",
        "1",
        "-t",
        "f",
        "-p",
        "-F",
        format!("{cwd}/")
    ]);
    assert!(rc4 == 0 && err4 == "" && same(probe_lines_sorted(&out4), probe_lines_sorted(&plain4)));
    // A relative anchor that only the printed path could hold selects nothing.
    probe_expect(words!["-j", "1", "-d", "1", "-t", "f", "-p", "^\\."], "");
    probe_expect(words!["-j", "4", "-d", "1", "-t", "f", "-p", "^\\."], "");
    // The `**` spelling reaches the same file through the absolute prefix.
    assert_same(
        search(words!["-p", "-g"], "**/src/*.rs", &root),
        words!["src/main.rs"],
    );
    // A leaf search is untouched: `-p` alone changes the reach.
    assert_same(search(words!["-g"], "*.rs", &root), words!["src/main.rs"]);
    // Rooting the walk at a subdirectory walks from there; every record keeps that root.
    // The records are compared as a set: no engine promises a listing order for a directory
    // (bfd sorts only the parallel engine's single-worker pass), and the record's own text is
    // what this assertion is about.
    let sub = join(&root, "src");
    clear_stdout();
    assert!(exec_words(words!["-p", "-F", &sub, sub]) == 0);
    assert_same(
        probe_lines_sorted(stdout_text()),
        words![format!("{root}/src/main.rs"), format!("{root}/src/nested/")],
    );
}

/// a -p span maps onto a record longer than its subject, and never colours the ./ it kept
#[test]
fn a_p_span_maps_onto_a_record_longer_than_its_subject_and_never_colours_the_it_kept() {
    // `cwd` is `/`, so `-p`'s subject for `./-dash` is `/-dash` (6 bytes) while the record keeps
    // the `./` a dash guard prints (7 bytes). Subtracting the two lengths panics on `u64`; the
    // shared tail past `./` is what the span shifts by instead.
    let kept = b"./-dash";
    let matched = span_in_printed((1, 6), 6, kept);
    assert!(matched.0 == 2 && matched.1 == 7);
    // The same record under a deeper current directory maps by that same tail.
    let deeper = span_in_printed((10, 15), 15, kept);
    assert!(deeper.0 == 2 && deeper.1 == 7);
    // A match that reached into the current directory's own prefix, which the record does not
    // print, colours nothing rather than the `./`.
    let crossing = span_in_printed((0, 3), 6, kept);
    assert!(crossing.0 == 0 && crossing.1 == 0);
    // A record that is the subject itself (`-a`) maps every match onto itself.
    let absolute = b"/tmp/x/-dash";
    let identity = span_in_printed((7, 12), absolute.len(), absolute);
    assert!(identity.0 == 7 && identity.1 == 12);
}

/// regex, glob and -p patterns match raw non-UTF-8 names, never skipping a file
#[test]
fn regex_glob_and_p_patterns_match_raw_non_utf_8_names_never_skipping_a_file() {
    let root = fresh("b2_bfd_v012_rawpat");
    let t = join(&root, "t");
    fs::make_dir_all(&t);
    fs::write(join(&t, "ok.txt"), "");
    let bare = mk_raw_path(&t, "", 0xffu8, ".txt");
    let prefixed = mk_raw_path(&t, "a", 0xffu8, ".txt");
    if raw_write_file(&bare, b"") && raw_write_file(&prefixed, b"") {
        // Every pattern kind over the same three-file tree: fd prints all three, so a raw
        // 0xff name may never be dropped because a UTF-8 decode failed.
        let cases = vec![
            words![".", &t],
            words!["^", &t],
            words!["-g", "*.txt", &t],
            words!["-p", ".", &t],
            // `-p` matches the absolute path, so a glob needs `**` to cross its separators
            // (fd prints nothing for `-p -g '*.txt'`, and bfd agrees).
            words!["-p", "-g", "**/*.txt", &t],
            words!["-g", "*", &t],
        ];
        for args in cases {
            clear_stdout();
            clear_stderr();
            assert!(exec_words(args.clone()) == 0);
            let out = stdout_bytes();
            assert!(line_count_in(&out) == 3);
            assert!(count_byte_in(&out, 0xffu8) == 2);
        }
    }
}

/// --base-directory searches from the named directory and restores the caller's
#[test]
fn base_directory_searches_from_the_named_directory_and_restores_the_callers() {
    let root = fresh("b2_bfd_v012_base");
    let sub = join(&root, "sub");
    fs::make_dir_all(&sub);
    fs::write(join(&sub, "one.txt"), "");
    fs::write(join(&root, "outside.txt"), "");
    let cwd_before = fs::resolve(".");
    clear_stdout();
    clear_stderr();
    // No PATH: the search runs in the base directory, and its records are relative to it.
    assert!(exec_words(words!["--base-directory", &sub, "one"]) == 0);
    let out = stdout_bytes();
    assert!(holds_bytes(&out, b"one.txt"));
    assert!(!holds_bytes(&out, b"sub/"));
    // An explicit `.` keeps the `./` fd prints, while the implicit root above prints bare names.
    clear_stdout();
    assert!(exec_words(words!["--base-directory", &sub, "", "."]) == 0);
    let dot_out = stdout_bytes();
    assert!(holds_bytes(&dot_out, b"./one.txt"));
    // The caller's own directory is exactly where it was: a run never leaks its chdir.
    let cwd_after = fs::resolve(".");
    assert!(cwd_before == cwd_after);
}

/// --and requires every extra pattern, in every matching mode
#[test]
fn and_requires_every_extra_pattern_in_every_matching_mode() {
    let root = fresh("b2_bfd_v012_and");
    fs::write(join(&root, "one.txt"), "");
    fs::write(join(&root, "two.md"), "");
    fs::write(join(&root, "two.txt"), "");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--and", "two", "", &root]) == 0);
    let one = stdout_bytes();
    assert!(line_count_in(&one) == 2);
    assert!(holds_bytes(&one, b"two.md"));
    assert!(holds_bytes(&one, b"two.txt"));
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--and", "two", "--and", "md", "", &root]) == 0);
    let two = stdout_bytes();
    assert!(line_count_in(&two) == 1);
    assert!(holds_bytes(&two, b"two.md"));
}

/// -i folds Unicode case, so CAFÉ finds café.txt
#[test]
fn i_folds_unicode_case_so_caf_finds_caf_txt() {
    let root = fresh("b2_bfd_v012_fold");
    fs::write(join(&root, "café.txt"), "");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-i", "CAFÉ", "", &root]) == 0);
    let out = stdout_bytes();
    assert!(line_count_in(&out) == 1);
    assert!(holds_bytes(&out, "café.txt"));
}

/// a bad flag value and an unknown flag are named in the error line
#[test]
fn a_bad_flag_value_and_an_unknown_flag_are_named_in_the_error_line() {
    let root = fresh("b2_bfd_v012_badarg");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-S", "10x", "", &root]) == 2);
    let size_err = stderr_bytes();
    assert!(holds_bytes(&size_err, b"invalid value '10x'"));
    assert!(holds_bytes(&size_err, b"--size"));
    clear_stderr();
    assert!(exec_words(words!["-d", "abc", "", &root]) == 2);
    let depth_err = stderr_bytes();
    assert!(holds_bytes(&depth_err, b"invalid value 'abc'"));
    assert!(holds_bytes(&depth_err, b"--max-depth"));
    clear_stderr();
    assert!(exec_words(words!["--bogus-flag", "", &root]) == 2);
    let flag_err = stderr_bytes();
    assert!(holds_bytes(&flag_err, b"unexpected argument"));
    assert!(holds_bytes(&flag_err, b"--bogus-flag"));
}

/// -p reads the absolute subject for --and when the pattern is empty
#[test]
fn p_reads_the_absolute_subject_for_and_when_the_pattern_is_empty() {
    let root = fresh("b2_bfd_v012_andabs");
    fs::make_dir_all(join(&root, "sub"));
    fs::write(join(&root, "sub/one.txt"), "");
    fs::write(join(&root, "top.txt"), "");
    // The root's own name appears in the absolute subject and in no relative path, so only the
    // absolute read can match it: an empty primary pattern narrows nothing on its own.
    let leaf = file_name(&root);
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-p", "-F", "--and", &leaf, "", &root]) == 0);
    let out = stdout_bytes();
    assert!(line_count_in(&out) == 3);
    assert!(holds_bytes(&out, b"top.txt") && holds_bytes(&out, b"one.txt"));
    // A leaf that only the relative path holds still finds it: --and reads one subject.
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-p", "-F", "--and", "sub", "", &root]) == 0);
    let sub_out = stdout_bytes();
    assert!(line_count_in(&sub_out) == 2);
}

/// -i folds the Kelvin sign and the long s into a folded literal
#[test]
fn i_folds_the_kelvin_sign_and_the_long_s_into_a_folded_literal() {
    let root = fresh("b2_bfd_v012_widefold");
    // U+212A KELVIN SIGN folds to k, U+017F LATIN SMALL LETTER LONG S folds to s: a needle
    // that starts with an ASCII letter must still find them.
    fs::write(join(&root, "\u{212A}\u{e9}.txt"), "");
    fs::write(join(&root, "\u{17F}\u{e9}.txt"), "");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-i", "K\u{e9}", "", &root]) == 0);
    let kelvin = stdout_bytes();
    assert!(line_count_in(&kelvin) == 1);
    assert!(holds_bytes(&kelvin, "\u{212A}\u{e9}.txt"));
    clear_stdout();
    assert!(exec_words(words!["-i", "s\u{e9}", "", &root]) == 0);
    let long_s = stdout_bytes();
    assert!(line_count_in(&long_s) == 1);
    assert!(holds_bytes(&long_s, "\u{17F}\u{e9}.txt"));
}

/// -C keeps one root per PATH, even when a root's own bytes are not UTF-8
#[test]
fn c_keeps_one_root_per_path_even_when_a_roots_own_bytes_are_not_utf_8() {
    let root = fresh("b2_bfd_v012_croots");
    fs::make_dir_all(join(&root, "plain"));
    fs::write(join(&root, "plain/a.txt"), "");
    let raw_dir = mk_raw_path(&root, "raw", 0xffu8, "");
    if raw_mkdir(&raw_dir) {
        clear_stdout();
        clear_stderr();
        // A text PATH beside a PATH whose own bytes are not UTF-8: the root set holds each
        // one once, so the text PATH is searched once and its record printed once.
        assert!(exec_words(words!["-C", &root, "-t", "f", "", "plain"]) == 0);
        let out = stdout_bytes();
        assert!(line_count_in(&out) == 1);
        assert!(holds_bytes(&out, b"plain/a.txt"));
    }
}

/// a dangling -S or -e refuses with exit 2 and a named line
#[test]
fn a_dangling_s_or_e_refuses_with_exit_2_and_a_named_line() {
    let root = fresh("b2_bfd_v012_dangling");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-S"]) == 2);
    let size_err = stderr_bytes();
    assert!(holds_bytes(
        &size_err,
        b"a value is required for '--size <size>'"
    ));
    clear_stderr();
    assert!(exec_words(words!["-e"]) == 2);
    let ext_err = stderr_bytes();
    assert!(holds_bytes(
        &ext_err,
        b"a value is required for '--extension <ext>'"
    ));
    clear_stderr();
    assert!(exec_words(words!["-e", "-x", "echo", ";", "", &root]) == 2);
    let bundle_err = stderr_bytes();
    assert!(holds_bytes(
        &bundle_err,
        b"a value is required for '--extension <ext>'"
    ));
    clear_stderr();
    assert!(exec_words(words!["-E", "--size", "1k", "", &root]) == 2);
    let excl_err = stderr_bytes();
    assert!(holds_bytes(
        &excl_err,
        b"a value is required for '--exclude <glob>'"
    ));
}

/// huge --changed-* durations and @ timestamps reject cleanly without trapping
#[test]
fn huge_changed_durations_and_timestamps_reject_cleanly_without_trapping() {
    let now = 1_765_400_000_000_000_000;
    // Days/weeks/years past i64 nanosecond range must return None instead of trapping in
    // std.time.civil_from_days; overflowing or bare @ timestamps must return None instead of
    // trapping in date_number or silently becoming epoch 0.
    set_zone(|_| 0);
    assert!(cutoff("999999999999d", now).is_none());
    assert!(cutoff("9223372036854775807d", now).is_none());
    assert!(cutoff("999999999999w", now).is_none());
    assert!(cutoff("999999999999y", now).is_none());
    assert!(cutoff("@99999999999999999999999", now).is_none());
    assert!(cutoff("@", now).is_none());
    assert!(cutoff("@0", now) == Some(0));
    let root = fresh("b2_bfd_v012_changed_ovf");
    fs::write(join(&root, "a.txt"), "x");
    clear_stderr();
    assert!(exec_words(words!["--changed-within", "999999999999d", "", &root]) == 1);
    let e1 = stderr_bytes();
    assert!(holds_bytes(&e1, b"not a valid date or duration"));
    clear_stderr();
    assert!(exec_words(words!["--changed-before", "999999999999d", "", &root]) == 1);
    let e2 = stderr_bytes();
    assert!(holds_bytes(&e2, b"not a valid date or duration"));
    clear_stderr();
    assert!(
        exec_words(words![
            "--changed-within",
            "@99999999999999999999999",
            "",
            &root
        ]) == 1
    );
    let e3 = stderr_bytes();
    assert!(holds_bytes(&e3, b"not a valid date or duration"));
}

/// --strip-cwd-prefix with explicit PATH and -x with caps emit named Fault.Message
#[test]
fn strip_cwd_prefix_with_explicit_path_and_x_with_caps_emit_named_fault_message() {
    let msg1 = message(words!["--strip-cwd-prefix=always", "x", "."]);
    let t = msg1;
    assert!(t.contains("--strip-cwd-prefix"));
    let msg2 = message(words!["-1", "-x", "echo"]);
    let t = msg2;
    assert!(t.contains("--exec"));
}

/// a duration no civil date can name is refused, never trapped in the calendar
#[test]
fn a_duration_no_civil_date_can_name_is_refused_never_trapped_in_the_calendar() {
    let now = 1_700_000_000_000_000_000;
    // `fd 10.5.2` answers these with "'X' is not a valid date or duration" and exit 1. A span of
    // 999999999999 days is a representable number and an unrepresentable date, so the cutoff is
    // refused here instead of being handed to a civil conversion that contracts on it.
    set_zone(|_| 0);
    assert!(cutoff("999999999999d", now).is_none());
    assert!(cutoff("999999999999w", now).is_none());
    assert!(cutoff("999999999999mo", now).is_none());
    assert!(cutoff("999999999999y", now).is_none());
    assert!(cutoff("999999999999999999999d", now).is_none());
    assert!(cutoff("@99999999999999999999", now).is_none());
    // The span itself still parses: what is refused is the date it would name.
    assert!(parse_span("999999999999d").is_some());
    // fd accepts 10000y (year -7977) and 400y (year 1626), both before an `i64` of nanoseconds
    // can hold: the cutoff saturates at that side, so every file is newer than it, as in fd.
    assert!(cutoff("10000y", now) == Some(i64::MIN));
    assert!(cutoff("400y", now) == Some(i64::MIN));
    // A shift past jiff's own years (-9999..9999) is no duration fd accepts either.
    assert!(cutoff("20000y", now).is_none());
    assert!(cutoff("999999y", now).is_none());
    // `@<seconds>` past the nanosecond range saturates at the far side rather than refusing.
    assert!(cutoff("@99999999999", now) == Some(i64::MAX));
    // 4,000,000 days is year -8935 (inside jiff's window, so it saturates); 4,500,000 days is
    // year -10297, past the window, and is no duration fd accepts either.
    assert!(cutoff("4000000d", now) == Some(i64::MIN));
    assert!(cutoff("4500000d", now).is_none());
}

/// Unix cutoffs accept a single leading plus and reject malformed signs or overflow
#[test]
fn unix_cutoffs_accept_a_single_leading_plus_and_reject_malformed_signs_or_overflow() {
    set_zone(|_| 0);
    assert!(cutoff("@+1", 0) == Some(1_000_000_000));
    assert!(cutoff("@+0", 0) == Some(0));
    assert!(cutoff("@+000", 0) == cutoff("@0", 0));
    assert!(cutoff("@+1700000000", 0) == cutoff("@1700000000", 0));
    assert!(cutoff("  @+42  ", 0) == Some(42_000_000_000));
    assert!(cutoff("@+99999999999", 0) == Some(i64::MAX));
    assert!(cutoff("@", 0).is_none());
    assert!(cutoff("@+", 0).is_none());
    assert!(cutoff("@-", 0).is_none());
    assert!(cutoff("@++1", 0).is_none());
    assert!(cutoff("@-1", 0).is_none());
    assert!(cutoff("@+-1", 0).is_none());
    assert!(cutoff("@-+1", 0).is_none());
    assert!(cutoff("@+ 1", 0).is_none());
    assert!(cutoff("@+1s", 0).is_none());
    assert!(cutoff("@+1.5", 0).is_none());
    assert!(cutoff("@+9223372036854775808", 0).is_none());
    assert!(cutoff("@+99999999999999999999", 0).is_none());

    let root = fresh("b2_bfd_unix_plus");
    fs::write(join(&root, "recent.txt"), "x");

    clear_stdout();
    assert!(exec_words(words!["--changed-within", "@1", "-t", "f", "", &root]) == 0);
    let within_plain = stdout_text();
    assert!(walk_test_lines(&within_plain) == 1);

    clear_stdout();
    assert!(exec_words(words!["--changed-within", "@+1", "-t", "f", "", &root]) == 0);
    assert!(stdout_text() == within_plain);

    clear_stdout();
    assert!(exec_words(words!["--changed-before", "@+1", "-t", "f", "", &root]) == 0);
    assert!(stdout_text() == "");

    for bad in ["@++1", "@+", "@-", "@+-1", "@+99999999999999999999"] {
        clear_stderr();
        assert!(exec_words(words!["--changed-within", &bad, "-t", "f", "", &root]) == 1);
        assert!(stderr_text().contains("is not a valid date or duration"));
        clear_stderr();
        assert!(exec_words(words!["--changed-before", &bad, "-t", "f", "", &root]) == 1);
        assert!(stderr_text().contains("is not a valid date or duration"));
    }
}

/// fractional durations follow fd (a time unit's, the last term's, exact to a nanosecond)
#[test]
fn fractional_durations_follow_fd_a_time_units_the_last_terms_exact_to_a_nanosecond() {
    let now = 1_700_000_000_000_000_000;
    set_zone(|_| 0);
    assert!(cutoff("1.5h", now) == Some(now - 5_400_000_000_000));
    assert!(cutoff("0.5s", now) == Some(now - 500_000_000));
    assert!(cutoff("1.25min", now) == Some(now - 75_000_000_000));
    assert!(cutoff("1.23456789s", now) == Some(now - 1_234_567_890));
    assert!(cutoff("2.5ms", now) == Some(now - 2_500_000));
    // A whole duration beside a fraction-free term keeps parsing as it always did.
    assert!(cutoff("1h30m", now) == Some(now - 5_400_000_000_000));
    // `jiff` (what `fd` reads) refuses a fractional calendar unit, a fraction past the last
    // term, a fraction finer than a nanosecond, and a missing digit on either side of the dot.
    assert!(cutoff("1.5d", now).is_none());
    assert!(cutoff("1.5w", now).is_none());
    assert!(cutoff("1.5mo", now).is_none());
    assert!(cutoff("1.5y", now).is_none());
    assert!(cutoff("1.5h30m", now).is_none());
    assert!(cutoff("1.2345678901s", now).is_none());
    assert!(cutoff("0.1ns", now).is_none());
    assert!(cutoff(".5h", now).is_none());
    assert!(cutoff("1.h", now).is_none());
}

/// `--changed-within`/`--changed-before` with a huge span exit 1 with fd's words
#[test]
fn changed_within_changed_before_with_a_huge_span_exit_1_with_fds_words() {
    let root = fresh("b2_bfd_v013_span");
    fs::write(join(&root, "a.txt"), "");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--changed-within", "999999999999d", "", &root]) == 1);
    assert!(stderr_text().contains("'999999999999d' is not a valid date or duration"));
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--changed-before", "999999999999d", "", &root]) == 1);
    assert!(stderr_text().contains("'999999999999d' is not a valid date or duration"));
    // The fractional form fd accepts searches the tree it names.
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--changed-within", "1.5h", "", &root]) == 0);
    assert!(stdout_text().contains("a.txt"));
}

/// lookaround is refused as fd refuses it, never quietly matching everything
#[test]
fn lookaround_is_refused_as_fd_refuses_it_never_quietly_matching_everything() {
    // `fd 10.5.2`: "[fd error]: regex parse error ... look-around ... is not supported". This
    // dialect can parse `(?!X)`, and as a bare pattern it matched every entry at offset 0.
    assert_eq!(refused("(?!a)", false).from, 0);
    // The `(?!` bytes are not an assertion when a class or an escape merely spells them: `fd`
    // accepts `[(?!]` and `\(?!a`, and a raw byte scan must never refuse those valid regexes.
    assert!(regex_ok("[(?!]"));
    assert!(regex_ok("\\(?!a"));
    // Both lookaround spellings stay refused: `(?!a)` parses as the assertion this dialect
    // knows (refused by its recorded fact), and `(?=a)` the parser refuses itself.
    assert!(!regex_ok("(?!a)"));
    assert!(!regex_ok("(?=a)"));
    let root = fresh("b2_bfd_v013_look");
    fs::write(join(&root, "a.txt"), "");
    fs::write(join(&root, "ba.txt"), "");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["(?!a)", &root]) == 2);
    assert!(stderr_text().contains("lookaround is not supported"));
    // `--and` reads the same compilers, so it refuses the same text.
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--and", "(?!a)", "a", &root]) == 2);
    assert!(stderr_text().contains("lookaround is not supported"));
    // A glob and a fixed string are literal text, where `(?!a)` is just the four bytes it
    // spells: the search runs (exit 0) and matches nothing, as fd's `-g`/`-F` do.
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-g", "(?!a)", &root]) == 0);
    assert!(stdout_bytes().len() == 0);
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-F", "(?!a)", &root]) == 0);
    assert!(stdout_bytes().len() == 0);
}

/// -i folds \\D/\\S/\\W and \\w/\\d over Unicode, as fd 10.5.2's regex crate
#[test]
fn i_folds_d_s_w_and_w_d_over_unicode_as_fd_10_5_2s_regex_crate() {
    let root = fresh("b2_bfd_v013_unicode");
    let names = words!["café", "CAFÉ", "αβγ", "１２３", "plain", "hello world"];
    for name in &names {
        fs::write([root.as_bytes(), b"/", name].concat(), "");
    }
    let nbsp = join(&root, "\u{00a0}");
    fs::write(&nbsp, "");
    let cafe = "café";
    let alpha = "αβγ";
    let full = "１２３";
    let nbsp_b = "\u{00a0}";

    // `\w` and `\d` are Unicode: café/αβγ/１２３ are words, and １２３ is all digits.
    clear_stdout();
    assert!(exec_words(words!["^\\w+$", "", &root]) == 0);
    let w = stdout_bytes();
    assert!(holds_bytes(&w, cafe) && holds_bytes(&w, alpha));
    assert!(holds_bytes(&w, full));
    let spaced = "hello world";
    assert!(!holds_bytes(&w, spaced));
    clear_stdout();
    assert!(exec_words(words!["^\\d+$", "", &root]) == 0);
    let d = stdout_bytes();
    assert!(holds_bytes(&d, full) && !holds_bytes(&d, cafe));

    // `-i` must fold whole negated classes: a Unicode digit is not `\D`, and a Unicode word
    // is not `\W`; `\S` excludes the NBSP-only name (Unicode White_Space).
    clear_stdout();
    assert!(exec_words(words!["-i", "\\D", "", &root]) == 0);
    let nd = stdout_bytes();
    assert!(holds_bytes(&nd, cafe) && !holds_bytes(&nd, full));
    clear_stdout();
    assert!(exec_words(words!["-i", "\\W", "", &root]) == 0);
    let nw = stdout_bytes();
    assert!(holds_bytes(&nw, spaced));
    assert!(!holds_bytes(&nw, cafe) && !holds_bytes(&nw, alpha));
    assert!(!holds_bytes(&nw, full));
    clear_stdout();
    assert!(exec_words(words!["-i", "\\S", "", &root]) == 0);
    let ns = stdout_bytes();
    let plain_b = "plain";
    assert!(holds_bytes(&ns, plain_b) && !holds_bytes(&ns, nbsp_b));
}

/// a malformed -g glob fails with fd's reason and exit 1 instead of printing nothing
#[test]
fn a_malformed_g_glob_fails_with_fds_reason_and_exit_1_instead_of_printing_nothing() {
    let root = fresh("b2_bfd_v013_glob");
    fs::write(join(&root, "["), "");
    fs::write(join(&root, "a"), "");
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-g", "[", "", &root]) == 1);
    let err = stderr_text();
    assert!(err.contains("unclosed character class") && err.contains("'['"));
    assert!(stdout_bytes().len() == 0);
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-g", "[z-a]", "", &root]) == 1);
    assert!(stderr_text().contains("invalid range"));
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-g", "{", "", &root]) == 1);
    assert!(stderr_text().contains("unclosed alternate group"));
    // A valid class still runs; `[[]` matches the literal `[` name.
    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["-g", "[[]", "", &root]) == 0);
    let got = stdout_bytes();
    assert!(holds_bytes(&got, b"["));
}

/// fd 10.5.2: every added option parses, and its inverse follows argv order
#[test]
fn fd_10_5_2_every_added_option_parses_and_its_inverse_follows_argv_order() {
    let o = parse(words!["--search-path", "x", "-t", "f"]);
    assert!(o.roots.len() == 1 && o.roots[0] == b"x");
    assert!(
        parse(words!["--path-separator", ":", ""])
            .path_separator
            .is_some()
    );
    assert!(parse(words!["--exact", "foo"]).kind == Kind::Exact);
    assert!(parse(words!["--regex", "foo"]).kind == Kind::Regex);
    assert!(parse(words!["-g", "--regex", "foo"]).kind == Kind::Regex);
    assert!(parse(words!["--regex", "-g", "foo"]).kind == Kind::Glob);
    assert!(parse(words!["--format", "{/}", ""]).format.is_some());
    assert!(
        parse(words!["--ignore-file", "a.gitignore", "--ignore-file", "b"])
            .ignore_files
            .len()
            == 2
    );
    assert!(
        parse(words!["--ignore-contain", "CACHEDIR.TAG"])
            .ignore_contain
            .len()
            == 1
    );
    assert!(parse(words!["--batch-size", "2", "-X", "echo"]).batch_size == 2);
    assert!(parse(words!["--hyperlink"]).hyperlink == When::Auto);
    assert!(parse(words!["--hyperlink=always"]).hyperlink == When::Always);
    assert!(parse(words!["--hyper=never"]).hyperlink == When::Never);
    assert!(parse(words!["--no-hidden", "-H", ""]).hidden);
    assert!(!parse(words!["-H", "--no-hidden", ""]).hidden);
    assert!(!parse(words!["-a", "--relative-path", ""]).absolute);
    assert!(parse(words!["--relative-path", "-a", ""]).absolute);
    assert!(!parse(words!["--no-ignore-vcs", ""]).ignore_vcs);
    assert!(parse(words!["--no-ignore-vcs", "--ignore-vcs", ""]).ignore_vcs);
    assert!(!parse(words!["--no-ignore-parent", ""]).ignore_parent);
    assert!(parse(words!["--no-ignore-parent", "--ignore-parent", ""]).ignore_parent);
    assert!(!parse(words!["--no-require-git", ""]).require_git);
    assert!(parse(words!["--no-require-git", "--require-git", ""]).require_git);
    assert!(parse(words!["--show-errors", ""]).show_errors);
    assert_eq!(parse(words!["--newer", "2h"]).newer.as_deref(), Some("2h"));
    assert_eq!(parse(words!["--older", "2h"]).older.as_deref(), Some("2h"));
    assert_eq!(
        parse(words!["--change-newer-than", "2020-01-01"])
            .newer
            .as_deref(),
        Some("2020-01-01")
    );
    assert_eq!(
        parse(words!["--changed-after", "1d"]).newer.as_deref(),
        Some("1d")
    );
    assert_eq!(
        parse(words!["--change-older-than", "1d"]).older.as_deref(),
        Some("1d")
    );
    assert_eq!(
        parse(words!["-o", "1000:1000", ""]).owner.as_deref(),
        Some("1000:1000")
    );
}

/// fd 10.5.2: contradictory spellings are refused with exit 2 and a naming line
#[test]
fn fd_10_5_2_contradictory_spellings_are_refused_with_exit_2_and_a_naming_line() {
    let bad = vec![
        words!["--exact", "-g", "x"],
        words!["--exact", "-F", "x"],
        words!["--batch-size", "2", ""],
        words!["--search-path", "a", "", "b"],
        words!["--strip-cwd-prefix", "--search-path", "a", ""],
        words!["-E", "[", ""],
    ];
    for i in 0..bad.len() {
        assert!(complains(bad[i].clone()))
    }
}

/// fd 10.5.2: -E with a malformed glob exits 2 with the offending pattern named
#[test]
fn fd_10_5_2_e_with_a_malformed_glob_exits_2_with_the_offending_pattern_named() {
    let root = fresh("b2_bfd_p14_excl");
    fs::write(join(&root, "a.txt"), "");
    let (rc, _out, err) = cli_test_capture(words!["-E", "[", "", &root]);
    assert!(rc == 2);
    assert!(holds_bytes(&err, b"error parsing glob '['"));
}

/// fd 10.5.2: --exact matches the whole name, -F a substring, --regex undoes -g
#[test]
fn fd_10_5_2_exact_matches_the_whole_name_f_a_substring_regex_undoes_g() {
    let root = fresh("b2_bfd_p14_exact");
    for n in ["foo", "foobar", "foo.txt"] {
        fs::write(join(&root, n), "");
    }
    let (_rc, exact, _e) = cli_test_capture(words!["-C", &root, "--exact", "foo"]);
    assert!(line_count_in(&exact) == 1);
    assert!(holds_bytes(&exact, b"foo"));
    let (_rc2, fixed, _e2) = cli_test_capture(words!["-C", &root, "-F", "foo"]);
    assert!(line_count_in(&fixed) == 3);
    let (_rc3, re, _e3) = cli_test_capture(words!["-C", &root, "-g", "--regex", "fo+bar"]);
    assert!(line_count_in(&re) == 1);
    assert!(holds_bytes(&re, b"foobar"));
    let (_rc4, glob, _e4) = cli_test_capture(words!["-C", &root, "--regex", "-g", "fo+bar"]);
    assert!(line_count_in(&glob) == 0);
}

/// fd 10.5.2: --and requires every extra pattern
#[test]
fn fd_10_5_2_and_requires_every_extra_pattern() {
    let root = fresh("b2_bfd_p14_and");
    for n in ["a", "b", "ab", "ac"] {
        fs::write(join(&root, n), "");
    }
    let (rc, out, _err) = cli_test_capture(words!["-C", &root, "--and", "b", "a"]);
    assert!(rc == 0);
    assert!(line_count_in(&out) == 1);
    assert!(holds_bytes(&out, b"ab"));
}

/// fd 10.5.2: changed-date aliases filter exactly like the flags they name
#[test]
fn fd_10_5_2_changed_date_aliases_filter_exactly_like_the_flags_they_name() {
    let root = fresh("b2_bfd_p14_dates");
    fs::write(join(&root, "fresh.txt"), "x");
    let (rc, newer, _err) = cli_test_capture(words!["-C", &root, "--newer", "1h", ""]);
    assert!(rc == 0);
    assert!(holds_bytes(&newer, b"fresh.txt"));
    let (_rc2, older, _e2) = cli_test_capture(words!["-C", &root, "--older", "1h", ""]);
    assert!(line_count_in(&older) == 0);
    let (_rc3, after, _e3) = cli_test_capture(words!["-C", &root, "--changed-after", "1h", ""]);
    assert!(holds_bytes(&after, b"fresh.txt"));
}

/// fd 10.5.2: --regex keeps --and on the regex engine
#[test]
fn fd_10_5_2_regex_keeps_and_on_the_regex_engine() {
    assert!(parse(words!["-g", "--regex", "--and", "b+", "a"]).and_kind == Kind::Regex);
    let root = fresh("b2_bfd_p14_andrx");
    fs::write(join(&root, "ab"), "");
    fs::write(join(&root, "aq"), "");
    let (rc, out, _err) =
        cli_test_capture(words!["-C", &root, "-g", "--regex", "--and", "b+", "a"]);
    assert!(rc == 0);
    assert!(line_count_in(&out) == 1);
    assert!(holds_bytes(&out, b"ab"));
}

/// fast paired literal matcher and push_mapped_colored agree with exact spans
#[test]
fn fast_paired_literal_matcher_and_push_mapped_colored_agree_with_exact_spans() {
    let needles = [
        "x",
        "aa",
        ".h",
        "abc",
        "test",
        "hello",
        "12345678",
        "123456789",
        "CMakeLists.txt",
    ];
    let hays = [
        "",
        "x",
        "a",
        "aa",
        "baa",
        "foo.h",
        "foo.c",
        "mod_test_1.c",
        "12345678",
        "0123456789z",
        "CMakeLists.txt",
        "prefix_CMakeLists.txt_suffix",
        "abc",
        "zabc",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaCMakeLists.txt",
        "0123456789012345678901234567890123456789012345678901234567890123456789_test_end.h",
    ];
    for needle in needles {
        let exact = pattern(needle, Kind::Literal, false, false);
        let folded = pattern(needle, Kind::Literal, true, false);
        for hay in hays {
            let want = hay.find(needle).map(|at| (at, at + needle.len()));
            assert_eq!(exact.is_match(hay.as_bytes()), want.is_some());
            assert_eq!(exact.span(hay.as_bytes()), want);
            if want.is_some() {
                assert!(folded.is_match(hay.as_bytes()));
            }
        }
    }
    let cased = pattern("TeSt", Kind::Literal, true, false);
    assert!(cased.is_match(b"mod_test_1.c"));
    assert!(cased.is_match(b"MOD_TEST_1.C"));
    assert!(!cased.is_match(b"mod_tes_1.c"));

    let colored = |span, color| {
        let mut out = Vec::new();
        push_colored(&mut out, b"hello", span, None, color);
        out
    };
    assert_eq!(colored((0, 0), false), b"hello");
    assert_eq!(colored((1, 4), true), b"h\x1b[1;32mell\x1b[0mo");
    assert_eq!(colored((0, 5), true), b"\x1b[1;32mhello\x1b[0m");
    assert_eq!(colored((2, 9), true), b"he\x1b[1;32mllo\x1b[0m");
}

/// raw argv preserves short bundles, attached values, and literal words after --
#[test]
fn raw_argv_preserves_short_bundles_attached_values_and_literal_words_after() {
    let basic = parse(words!["-j", "8", "-HI", "-t", "f", "-0sF", "", "src"]);
    assert!(basic.threads == 8 && basic.hidden && basic.no_ignore && basic.print0);
    assert!(basic.wants.len() == 1 && basic.wants[0] == Want::File);
    assert!(basic.kind == Kind::Literal && !basic.fold);
    assert!(basic.pattern == b"" && basic.roots_given && basic.roots[0] == b"src");

    let glob = parse(words![
        "-j08", "-tf", "-d2", "-e.rs", "-ig", "*.rs", "a", "b"
    ]);
    assert!(glob.threads == 8 && glob.max_depth == Some(2));
    assert!(glob.exts.len() == 1 && glob.exts[0] == b"rs");
    assert!(glob.fold && glob.kind == Kind::Glob);
    assert!(glob.roots.len() == 2 && glob.roots[0] == b"a" && glob.roots[1] == b"b");

    let flags = parse(words!["-usiFgpLaq1", "--", "-H", "-I"]);
    assert!(flags.hidden && flags.no_ignore && flags.follow && flags.absolute);
    assert!(flags.quiet && flags.max_results == 1 && flags.full_path);
    assert!(flags.kind == Kind::Glob && flags.fold);
    assert!(flags.pattern == b"-H" && flags.roots[0] == b"-I");
}

/// root pre-open matches stat stderr on file, file/, and file/sub
#[test]
fn root_pre_open_matches_stat_stderr_on_file_file_and_file_sub() {
    let root = fresh("b2_bfd_root_enotdir");
    let file = join(&root, "plain.txt");
    fs::write(&file, "x");
    let paths = words![&file, format!("{file}/"), format!("{file}/sub")];
    for p in paths {
        let (rc_open, out_open, err_open) = cli_test_capture(words!["-HI", "", &p]);
        let (rc_stat, out_stat, err_stat) = cli_test_capture(words!["-HI", "-d", "0", "", &p]);
        assert!(rc_open == 1 && rc_stat == 1);
        assert!(out_open.len() == 0 && out_stat.len() == 0);
        assert!(err_open == err_stat);
    }
}

/// raw-argv scanner derives every long and short option arity from Cli
#[test]
fn raw_argv_scanner_derives_every_long_and_short_option_arity_from_cli() {
    // `hfd` reads its flags from one table, so each long and short option is looked up there.
    let takes = |flag: &Flag| flag.value.is_some();
    let (mut long_values, mut long_flags) = (0, 0);
    for flag in FLAGS {
        for name in std::iter::once(&flag.long).chain(flag.aliases) {
            let token = format!("--{name}");
            assert_eq!(long_takes_word(token.as_bytes()), takes(flag), "{token}");
        }
        let token = format!("--{}", flag.long);
        if token != "--one-result" {
            assert!(crate::USAGE.contains(&token), "{token}");
        }
        if token == "--hyperlink" {
            continue;
        }
        let words = if takes(flag) {
            long_values += 1;
            words![token, "VAL", "PAT"]
        } else {
            long_flags += 1;
            words![token, "PAT"]
        };
        assert_eq!(scan(&words).unwrap().pattern.unwrap(), b"PAT", "{token}");
    }
    assert!(long_values >= 20 && long_flags >= 20);

    // Aliases that take values are consumed without mistaking the value for the pattern.
    let aliases = [
        "--change-newer-than",
        "--newer",
        "--changed-after",
        "--change-older-than",
        "--older",
    ];
    for alias in aliases {
        assert!(long_takes_word(alias.as_bytes()));
        let line = scan(&words![alias, "1h", "PAT"]).unwrap();
        assert_eq!(line.pattern.unwrap(), b"PAT");
    }

    // Every short option waits for a value exactly when the table says so. `-S` is not in the
    // table, because the first pass reads it itself.
    let mut short_values = 0;
    for c in 33..127u8 {
        let table = by_short(char::from(c)).is_some_and(takes);
        let (expect, _) = cluster(&[b'-', c]);
        assert_eq!(expect != Expect::Nothing, table, "-{}", char::from(c));
        if table {
            short_values += 1;
            assert!(cluster(&[b'-', b'H', c]).0 != Expect::Nothing);
            assert!(cluster(&[b'-', c, b'v']).0 == Expect::Nothing);
        }
    }
    assert_eq!(short_values, 8);

    let pattern_of = |words: Words| scan(&words).unwrap().pattern.unwrap();
    assert_eq!(pattern_of(words!["--hyperlink", "PAT"]), b"PAT");
    assert_eq!(pattern_of(words!["--hyperlink=always", "PAT"]), b"PAT");
    assert_eq!(pattern_of(words!["--strip-cwd-prefix", "PAT"]), b"PAT");
    assert_eq!(pattern_of(words!["--format", "-{/}", "PAT"]), b"PAT");
    assert_eq!(pattern_of(words!["--size", "-1k", "PAT"]), b"PAT");
    // A cluster that is not UTF-8 is malformed at `-E`, and only a bad flag at `-C` and `-o`, even
    // with an `E` in their inline value.
    assert!(matches!(scan(&words![b"-HE\xff"]), Err(Fault::NotText)));
    assert!(matches!(scan(&words![b"-CE\xff"]), Err(Fault::Usage)));
    assert!(matches!(scan(&words![b"-oE\xff"]), Err(Fault::Usage)));
}

/// prune rejects size and exact-depth while permitting type and independent depth bounds
#[test]
fn prune_rejects_size_and_exact_depth_while_permitting_type_and_independent_depth_bounds() {
    assert!(complains(words!["--prune", "--size", "+1b"]));
    assert!(complains(words!["--size", "+1b", "--prune"]));
    assert!(complains(words!["--prune", "--size=+1b"]));
    assert!(complains(words!["--size=+1b", "--prune"]));
    assert!(complains(words!["--prune", "-S", "+1b"]));
    assert!(complains(words!["-S", "+1b", "--prune"]));
    assert!(complains(words!["--prune", "-S+1b"]));
    assert!(complains(words!["-S+1b", "--prune"]));
    assert!(complains(words!["--prune", "-S", "+1b", "-S", "-10k"]));
    assert!(complains(words!["--prune=true", "--size", "+1b"]));
    assert!(complains(words!["--prune", "--exact-depth", "1"]));
    assert!(complains(words!["--exact-depth", "1", "--prune"]));
    assert!(complains(words!["--prune", "--exact-depth", "2"]));
    assert!(complains(words!["--exact-depth", "2", "--prune"]));
    assert!(complains(words!["--prune", "--exact-depth=0"]));
    assert!(complains(words!["--exact-depth=0", "--prune"]));
    assert!(complains(words!["--prune=true", "--exact-depth", "1"]));

    let size_msg = message(words!["--prune", "-S", "+1b"]);
    let t = size_msg;
    assert!(t == "the argument '--prune' cannot be used with '--size'");
    let size_rev_msg = message(words!["-S+1b", "--prune"]);
    let t = size_rev_msg;
    assert!(t == "the argument '--prune' cannot be used with '--size'");
    let depth_msg = message(words!["--prune", "--exact-depth", "1"]);
    let t = depth_msg;
    assert!(t == "the argument '--prune' cannot be used with '--exact-depth'");
    let depth_rev_msg = message(words!["--exact-depth=0", "--prune"]);
    let t = depth_rev_msg;
    assert!(t == "the argument '--prune' cannot be used with '--exact-depth'");

    let with_type = parse(words!["--prune", "-t", "d"]);
    assert!(with_type.prune && with_type.wants.len() == 1);
    let with_short_d = parse(words!["--prune", "-d", "2"]);
    assert!(with_short_d.prune && with_short_d.max_depth == Some(2));
    let with_max = parse(words!["--prune", "--max-depth", "2"]);
    assert!(with_max.prune && with_max.max_depth == Some(2));
    let with_min = parse(words!["--min-depth", "1", "--prune"]);
    assert!(with_min.prune && with_min.min_depth == 1);
    let with_both = parse(words!["--prune", "--min-depth", "1", "--max-depth", "1"]);
    assert!(with_both.prune && with_both.min_depth == 1 && with_both.max_depth == Some(1));
    let unpruned_size = parse(words!["--prune=false", "--size", "+1b"]);
    assert!(!unpruned_size.prune && unpruned_size.meta.sizes.len() == 1);
    let unpruned_depth = parse(words!["--prune=false", "--exact-depth", "1"]);
    assert!(!unpruned_depth.prune && unpruned_depth.min_depth == 1);

    let root = fresh("bfd_prune_conflicts");
    fs::make_dir_all(join(&root, "a/b"));
    fs::write(join(&root, "a/file"), "abc");
    fs::write(join(&root, "a/b/deep"), "x");

    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--prune", "-S", "+1b", ".", &root]) == 2);
    assert!(stdout_text() == "");
    assert!(stderr_text().contains("the argument '--prune' cannot be used with '--size'"));

    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--size=+1b", "--prune", ".", &root]) == 2);
    assert!(stdout_text() == "");
    assert!(stderr_text().contains("the argument '--prune' cannot be used with '--size'"));

    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--prune", "--exact-depth", "2", ".", &root]) == 2);
    assert!(stdout_text() == "");
    assert!(stderr_text().contains("the argument '--prune' cannot be used with '--exact-depth'"));

    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--exact-depth=1", "--prune", ".", &root]) == 2);
    assert!(stdout_text() == "");
    assert!(stderr_text().contains("the argument '--prune' cannot be used with '--exact-depth'"));

    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--prune", "-t", "d", ".", &root]) == 0);
    assert!(stderr_text() == "");
    assert!(walk_test_lines(stdout_text()) == 1);

    clear_stdout();
    clear_stderr();
    assert!(exec_words(words!["--prune", "--max-depth", "2", ".", &root]) == 0);
    assert!(stderr_text() == "");
    assert!(walk_test_lines(stdout_text()) == 1);

    clear_stdout();
    clear_stderr();
    assert!(
        exec_words(words![
            "--prune",
            "--min-depth",
            "1",
            "--max-depth",
            "1",
            ".",
            &root
        ]) == 0
    );
    assert!(stderr_text() == "");
    assert!(walk_test_lines(stdout_text()) == 1);
}
