//! Literal and regex plans, Unicode folding, line scanning and streaming parity.
use super::*;

/// Test walk filter matching `pkg/walk` regular-file & `--glob` selection.
pub fn entry_allowed(e: &walker::Entry, globs: &[walker::Glob]) -> bool {
    if !matches!(e.kind, sys::FileKind::File) {
        return false;
    }
    e.depth == 0 || globs.is_empty() || walker::allowed(globs, &e.rel, walker::EntryKind::File)
}

/// Collects every allowed file under `root` via `pkg/walk`, returning the first unreadable path.
pub fn collect_files(
    root: &str,
    opts: &Options,
    gitignore: walker::GitIgnorePolicy,
    out: &mut Vec<String>,
) -> Option<String> {
    let mut w = walker::Walk::new(&walk_opts(&[root.to_string()], opts, gitignore));
    loop {
        match w.next() {
            Some(e) => {
                if entry_allowed(&e, &opts.globs) {
                    out.push(e.path.clone());
                }
            }
            None => {
                break;
            }
        }
    }
    w.bad
}

pub fn text(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

/// Denies read access on `path` via `icacls` on Windows (for unreadable-file tests where POSIX uses `fchmod(0)`).
pub fn t_win_deny_read(path: &str) -> Result<(), sys::IoError> {
    let mut cmd = sys::command("icacls");
    sys::arg(&mut cmd, path);
    sys::arg(&mut cmd, "/deny");
    sys::arg(&mut cmd, "*S-1-1-0:(R)");
    let outs = sys::run_batch(&[cmd], 1)?;
    if outs.len() != 1 || !matches!(outs[0].status, sys::Exit::Code { code: 0 }) {
        return Err(sys::IoError {
            kind: sys::IoKind::Other { code: 1 },
            path: path.to_string(),
        });
    }
    Ok(())
}

/// Removes the Windows deny-read ACE added by `t_win_deny_read`.
pub fn t_win_restore_read(path: &str) {
    let mut cmd = sys::command("icacls");
    sys::arg(&mut cmd, path);
    sys::arg(&mut cmd, "/remove:d");
    sys::arg(&mut cmd, "*S-1-1-0");
    let _ = (|| -> Result<bool, sys::IoError> {
        let _ = sys::run_batch(&[cmd], 1)?;
        Ok(true)
    })()
    .unwrap_or(false);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadTag {
    Binary { at: usize },
    Whole,
    Huge,
    Failed { code: i32 },
}

pub fn close_load(load: Load) -> LoadTag {
    match load {
        Load::Binary { at, .. } => LoadTag::Binary { at },
        Load::Whole => LoadTag::Whole,
        Load::Huge { fd, .. } => {
            os::close_quiet(fd);
            LoadTag::Huge
        }
        Load::HugeBom { fd, .. } => {
            os::close_quiet(fd);
            LoadTag::Huge
        }
        Load::Failed { code } => LoadTag::Failed { code },
    }
}

pub fn scan_literal(data: &[u8], needle: &[u8], flags: MatchFlags, limit: Option<usize>) -> Scan {
    let mut s = CollectSink::new();
    drive_literal_with(data, needle, None, flags, limit, &mut s);
    Scan {
        lines: s.lines,
        binary: false,
    }
}

pub fn scan_alternation_plan(
    data: &[u8],
    plan: &AltPlan,
    flags: MatchFlags,
    limit: Option<usize>,
) -> Scan {
    let mut s = CollectSink::new();
    drive_alternation_plan(data, plan, flags, limit, &mut s);
    Scan {
        lines: s.lines,
        binary: false,
    }
}

pub fn count_alternation_plan(
    data: &[u8],
    plan: &AltPlan,
    flags: MatchFlags,
    limit: Option<usize>,
) -> usize {
    let mut s = CountSink { count: 0 };
    drive_alternation_plan(data, plan, flags, limit, &mut s);
    s.count
}

pub fn literal_hints(query: &str) -> Result<Vec<String>, heme_regex::Refused> {
    Ok(heme_regex::analyze(query)?.lead_literals)
}

pub fn scan_regex_prefix(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    hint: &[u8],
    anchored: bool,
    flags: MatchFlags,
    limit: Option<usize>,
) -> Scan {
    let mut s = CollectSink::new();
    let slice = if anchored {
        LineSlice::Anchored
    } else if flags.word {
        LineSlice::FullLine
    } else {
        LineSlice::Tail
    };
    drive_regex_prefix(
        data, m, ascii_m, None, hint, slice, flags, limit, &mut s, None,
    );
    Scan {
        lines: s.lines,
        binary: false,
    }
}

pub fn scan_regex_prefilter(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    pf: heme_regex::Prefilter,
    flags: MatchFlags,
    limit: Option<usize>,
) -> Scan {
    let mut s = CollectSink::new();
    drive_regex_prefilter(data, m, ascii_m, None, pf, flags, limit, &mut s);
    Scan {
        lines: s.lines,
        binary: false,
    }
}

pub fn scan_regex_all(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    flags: MatchFlags,
    limit: Option<usize>,
) -> Scan {
    let mut s = CollectSink::new();
    drive_regex_all(data, m, ascii_m, None, flags, limit, &mut s);
    Scan {
        lines: s.lines,
        binary: false,
    }
}

pub fn scan_regex_lines(
    data: &[u8],
    m: &heme_regex::Matcher,
    ascii_m: Option<&heme_regex::Matcher>,
    hints: &[Vec<u8>],
    hint_plan: Option<&AltPlan>,
    tail_ok: bool,
    flags: MatchFlags,
    limit: Option<usize>,
) -> Scan {
    let mut s = CollectSink::new();
    drive_regex_lines(
        data, m, ascii_m, None, hints, hint_plan, tail_ok, flags, limit, &mut s,
    );
    Scan {
        lines: s.lines,
        binary: false,
    }
}

/// The literal scan of a whole file: binary detection plus the SIMD search with no `-w` or `-m`.
pub fn search_whole(
    path: &str,
    opts: &Options,
    e: &Engine,
    color: bool,
    scratch: &[u8],
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    paint: &Paint,
    shape: Shape,
) -> Result<FileHit, SearchError> {
    search_slice(
        path.as_bytes(),
        opts,
        e,
        color,
        scratch,
        BinaryCheck::Needed,
        sink,
        ctx,
        paint,
        shape,
    )
}

pub fn lit_scan(data: &[u8], needle: &[u8], fold: bool) -> Scan {
    let none: Option<usize> = None;
    let out: Vec<LineMatch> = Vec::new();
    if is_binary(data) {
        return Scan {
            lines: out,
            binary: true,
        };
    }
    scan_literal(
        data,
        needle,
        MatchFlags {
            fold,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        none,
    )
}

/// The human rendering of one whole-file scan.
pub fn t_fmt(color: bool, show_path: bool, show_line: bool) -> Format {
    Format {
        color,
        show_path,
        show_line,
        null_sep: false,
        show_col: false,
        show_offset: false,
        max_columns: None,
        crlf: false,
        term: NL,
        trim: false,
        max_columns_preview: false,
        colors: ColorSpecs::default(),
        hyperlink: HyperlinkFormat::None,
    }
}

pub fn t_paint(
    path: &str,
    field_sep: &str,
    color: bool,
    json: bool,
    only_matching: bool,
    show_path: bool,
    show_line: bool,
) -> Paint {
    Paint {
        path: path_bytes(path.as_bytes()),
        field_sep: FieldSep {
            custom: true,
            bytes: path_bytes(field_sep.as_bytes()),
        },
        fmt: t_fmt(color, show_path, show_line),
        json,
        only_matching,
        heading: false,
        replace: None,
        raw_path: Vec::new(),
        ctx_field_sep: FieldSep::default(),
        vimgrep: false,
        ctx_sep_on: true,
        ctx_sep: "--".to_string(),
        with_filename: false,
        invert: false,
        word: false,
        ignore_case: false,
        fixed: false,
        no_unicode: false,
        query: String::new(),
        patterns: Vec::new(),
    }
}

pub fn t_empty_engine() -> Engine {
    Engine::Literal {
        needle: Vec::new(),
        fold: false,
        fold_needle: None,
        probe: None,
        has_nl: false,
    }
}

pub fn human_of(data: &[u8], scan: &Scan, sep: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    render_human(
        &mut out,
        "a.txt".as_bytes(),
        data,
        scan,
        1,
        0,
        sep.as_bytes(),
        t_fmt(false, true, true),
        None,
        &t_empty_engine(),
    );
    out
}

/// The complete `--json` records of one whole-file scan.
pub fn json_of(data: &[u8], scan: &Scan) -> Vec<u8> {
    let mut out = Vec::with_capacity(512);
    json_begin(&mut out, "a.txt".as_bytes());
    render_json_matches(
        &mut out,
        "a.txt".as_bytes(),
        true,
        data,
        scan,
        1,
        0,
        None,
        &t_empty_engine(),
    );
    json_end_stats(
        &mut out,
        "a.txt".as_bytes(),
        data.len(),
        scan.lines.len(),
        submatch_total(scan),
        None,
        0,
        0,
        true,
    );
    out
}

/// The context rendering of one whole-file scan, as `feed_lines` writes it into a fresh window.
pub fn context_of(
    data: &[u8],
    scan: &Scan,
    before: usize,
    after: usize,
    last_line: usize,
) -> Result<Vec<u8>, NotFound> {
    let mut out = Vec::with_capacity(256);
    let mut ctx = Ctx::new(before, after);
    ctx.begin_file();
    let paint = t_paint("a.txt", ":", false, false, false, true, true);
    feed_lines(
        &mut ctx,
        &mut out,
        &paint,
        &t_empty_engine(),
        data,
        scan,
        1,
        0,
        last_line,
    )?;
    ctx.finish_with(&mut out, &paint, &t_empty_engine())?;
    Ok(out)
}

#[test]
fn scan_reports_one_line_per_hit_with_relative_submatches_and_byte_offsets() {
    let data = text("zero\nfoo bar foo\nfoo\n");
    let needle = text("foo");
    let got = lit_scan(&data[..], &needle[..], false);
    assert_eq!(got.lines.len(), 2);
    assert_eq!(got.lines[0].number, 2);
    assert_eq!(got.lines[0].start, 5);
    assert_eq!(got.lines[0].matches.len(), 2);
    assert_eq!(got.lines[0].matches[1].start, 8);
    assert_eq!(got.lines[1].number, 3);
    assert_eq!(submatch_total(&got), 3);
}

#[test]
fn scan_folds_ascii_case_only_when_asked() {
    let data = text("Foo fOO FOO\n");
    let needle = text("foo");
    assert_eq!(lit_scan(&data[..], &needle[..], false).lines.len(), 0);
    let folded = lit_scan(&data[..], &needle[..], true);
    assert_eq!(folded.lines.len(), 1);
    assert_eq!(folded.lines[0].matches.len(), 3);
}

#[test]
fn scan_handles_empty_files_and_a_last_line_without_a_newline() {
    let empty: Vec<u8> = Vec::new();
    let needle_x = text("x");
    assert_eq!(lit_scan(&empty[..], &needle_x[..], false).lines.len(), 0);
    let data = text("foo\nbar");
    let needle_bar = text("bar");
    let got = lit_scan(&data[..], &needle_bar[..], false);
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].number, 2);
    assert_eq!(got.lines[0].start, 4);
    assert_eq!(got.lines[0].text_end, 7);
    assert_eq!(got.lines[0].full_end, 7);
}

#[test]
fn scan_counts_the_lines_a_skipped_file_body_passed() {
    let data = text("a\nb\nc\nd\ne\ntarget\nf\n");
    let needle = text("target");
    let got = lit_scan(&data[..], &needle[..], false);
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].number, 6);
    assert_eq!(got.lines[0].start, 10);
    assert_eq!(got.lines[0].text_end, 16);
}

#[test]
fn scan_reports_one_line_per_hit_even_when_the_needle_appears_twice_on_it() {
    let data = text("x\nfn a fn b fn c\nfn d\n");
    let needle = text("fn ");
    let got = lit_scan(&data[..], &needle[..], false);
    assert_eq!(got.lines.len(), 2);
    assert_eq!(got.lines[0].matches.len(), 3);
    assert_eq!(got.lines[0].matches[2].start, 10);
    assert_eq!(got.lines[1].number, 3);
    assert_eq!(submatch_total(&got), 4);
}

#[test]
fn an_empty_line_matches_a_regex_like_any_other_line() {
    let star = regex_scan("\n\nx\n", ".*").unwrap();
    assert_eq!(star.lines.len(), 3);
    assert!(star.lines[0].number == 1 && star.lines[0].start == 0);
    assert_eq!(star.lines[1].number, 2);
    assert_eq!(star.lines[2].number, 3);
    let empty = regex_scan("\n\nx\n", "^$").unwrap();
    assert!(empty.lines.len() >= 2);
    assert_eq!(empty.lines[0].number, 1);
    assert!(empty.lines[0].matches[0].start == 0 && empty.lines[0].matches[0].end == 0);
    assert_eq!(empty.lines[1].number, 2);
}

#[test]
fn a_metacharacter_inside_a_class_does_not_hide_an_alternation() {
    let paren = literal_hints("a[(]b|c").unwrap();
    assert!(paren.len() == 2 && paren[0] == "a(b" && paren[1] == "c");
    let bracket = literal_hints("a[\\[]b|c").unwrap();
    assert!(bracket.len() == 2 && bracket[0] == "a[b" && bracket[1] == "c");
    let got = regex_scan("c\na[(]b\n", "a[(]b|c").unwrap();
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].number, 1);
    assert_eq!(got.lines[0].matches[0].start, 0);
}

#[test]
fn an_inline_i_keeps_the_case_sensitive_prefilter_out_of_the_way() {
    assert_eq!(literal_hints("foo(?i)|bar").unwrap().len(), 0);
    assert_eq!(
        literal_hints("foo(?i:bar)").unwrap(),
        vec!["foo".to_string()]
    );
    assert_eq!(
        literal_hints("fn [a-z_]+\\(").unwrap(),
        vec!["fn ".to_string()]
    );
    let got = regex_scan("BAR\nbar\nfoo\n", "foo(?i)|bar").unwrap();
    assert_eq!(got.lines.len(), 3);
    assert_eq!(got.lines[0].number, 1);
}

#[test]
fn invert_matches_every_line_the_pattern_does_not() {
    let data = text("foo\nbar\n\nbaz");
    let needle = text("foo");
    let none: Option<usize> = None;
    let found = lit_scan(&data[..], &needle[..], false);
    let got = invert(&data[..], &found, none);
    assert_eq!(got.lines.len(), 3);
    assert!(got.lines[0].number == 2 && got.lines[0].matches.is_empty());
    assert_eq!(got.lines[1].number, 3);
    assert_eq!(got.lines[2].number, 4);
    assert_eq!(got.lines[2].full_end, data.len());
    let empty_data: Vec<u8> = Vec::new();
    let empty_found = lit_scan(&empty_data[..], &needle[..], false);
    assert_eq!(invert(&empty_data[..], &empty_found, none).lines.len(), 0);
}

#[test]
fn word_matching_keeps_only_matches_whose_word_edges_are_bounded() {
    let data = text("foo foobar x_foo _foo_ -foo- a-foo-b foo-foo\n");
    let needle = text("foo");
    let none: Option<usize> = None;
    let loose = lit_scan(&data[..], &needle[..], false);
    let strict = scan_literal(
        &data[..],
        &needle[..],
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        none,
    );
    assert_eq!(submatch_total(&loose), 8);
    assert_eq!(submatch_total(&strict), 5);
    assert_eq!(strict.lines.len(), 1);
    assert!(!word_ok(&data[..], 4, 7));
    assert!(word_ok(&data[..], 0, 3));
}

#[test]
fn a_max_count_budget_stops_at_the_nth_matching_line_but_keeps_its_submatches() {
    let data = text("foo foo foo\nbar\nfoo\nbaz\n");
    let needle = text("foo");
    let one: Option<usize> = Some(1);
    let got = scan_literal(
        &data[..],
        &needle[..],
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        one,
    );
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].number, 1);
    assert_eq!(got.lines[0].matches.len(), 3);
    let zero: Option<usize> = Some(0);
    assert_eq!(
        scan_literal(
            &data[..],
            &needle[..],
            MatchFlags {
                fold: false,
                word: false,
                spans: false,
                pike_spans: false,
                crlf: false,
                ascii_fold: false,
                anchor_hit: usize::MAX
            },
            zero
        )
        .lines
        .len(),
        0
    );
}

/// `s` scanned with regex pattern `p` through the production `Engine.new` / `AltPlan` path.
pub fn regex_scan(s: &str, p: &str) -> Result<Scan, Failure> {
    regex_scan_flags(
        s,
        p,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
}

/// Whether `p` is refused by the regex parser.
pub fn refused(p: &str) -> bool {
    (|| -> Result<bool, heme_regex::Refused> {
        heme_regex::Matcher::compile_with_unicode(
            p,
            &heme_regex::ascii(),
            heme_regex::CompileOptions::default(),
        )?;
        Ok(false)
    })()
    .unwrap_or(true)
}

#[test]
fn regex_scans_find_exact_byte_spans_for_a_class_pattern() {
    let got = regex_scan("fn foo(x)\nfn _bar_(\nstruct S {}\n", "fn [a-z_]+\\(").unwrap();
    assert_eq!(got.lines.len(), 2);
    assert_eq!(got.lines[0].number, 1);
    assert_eq!(got.lines[0].matches.len(), 1);
    assert_eq!(got.lines[0].matches[0].start, 0);
    assert_eq!(got.lines[0].matches[0].end, 7);
    assert_eq!(got.lines[1].number, 2);
    assert_eq!(got.lines[1].matches[0].start, 0);
    assert_eq!(got.lines[1].matches[0].end, 9);
}

#[test]
fn regex_alternation_matches_either_branch() {
    let got = regex_scan("struct S {}\nenum E {}\nfn structish()\n", "struct|enum").unwrap();
    assert_eq!(got.lines.len(), 3);
    assert_eq!(got.lines[0].matches[0].start, 0);
    assert_eq!(got.lines[0].matches[0].end, 6);
    assert_eq!(got.lines[1].matches[0].start, 0);
    assert_eq!(got.lines[1].matches[0].end, 4);
    assert_eq!(got.lines[2].matches[0].start, 3);
    assert_eq!(got.lines[2].matches[0].end, 9);
}

#[test]
fn line_anchors_keep_at_line_starts_and_at_line_ends() {
    let data = "fn a\nx fn b\nfn c;\n".to_string();
    let start = regex_scan(&data, "^fn ").unwrap();
    assert_eq!(start.lines.len(), 2);
    assert_eq!(start.lines[0].number, 1);
    assert_eq!(start.lines[1].number, 3);
    assert_eq!(start.lines[1].matches[0].start, 0);
    assert_eq!(start.lines[1].matches[0].end, 3);
    let finish = regex_scan(&data, ";$").unwrap();
    assert_eq!(finish.lines.len(), 1);
    assert_eq!(finish.lines[0].number, 3);
    assert_eq!(finish.lines[0].matches[0].start, 4);
    assert_eq!(finish.lines[0].matches[0].end, 5);
}

#[test]
fn fixed_strings_treat_regex_syntax_literally() {
    let data = text("x[abc]z\nabc\n");
    let needle = text("[abc]");
    let got = lit_scan(&data[..], &needle[..], false);
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].matches[0].start, 1);
    assert_eq!(got.lines[0].matches[0].end, 6);
}

#[test]
fn unsupported_regex_syntax_is_refused_instead_of_mismatched() {
    assert!(refused("(?<=a)b"));
    assert!(refused("(a)\\1"));
    let emoji = argv_opts(&["\\p{NotAProperty}".to_string()]).unwrap();
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&emoji)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    assert!(!refused("a*?"));
    assert!(!refused("fn [a-z_]+\\("));
    // Lazy quantifiers route through PikeVM and return shortest leftmost-first spans under -o.
    assert_eq!(
        whole_out(
            "\"one\" and \"two\"\n",
            &argv_opts(&["-o".to_string(), "\".*?\"".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:\"one\"\na.txt:1:\"two\"\n"
    );
    assert_eq!(
        whole_out(
            "axb ayb\n",
            &argv_opts(&["-o".to_string(), "a.+?b".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:axb\na.txt:1:ayb\n"
    );
    assert_eq!(
        whole_out(
            "aab ab\n",
            &argv_opts(&["-o".to_string(), "a*?b".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:aab\na.txt:1:ab\n"
    );
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&["-o".to_string(), "a*?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:\na.txt:1:\na.txt:1:\n"
    );
    assert_eq!(
        whole_out(
            "\"x\" \"y\"\n",
            &argv_opts(&["-o".to_string(), "(?U)\".*\"".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:\"x\"\na.txt:1:\"y\"\n"
    );
}

#[test]
fn regex_reports_every_non_overlapping_match_on_a_line() {
    let got = regex_scan("fn a( fn b(\n", "fn [a-z_]+\\(").unwrap();
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].matches.len(), 2);
    assert_eq!(got.lines[0].matches[0].start, 0);
    assert_eq!(got.lines[0].matches[0].end, 5);
    assert_eq!(got.lines[0].matches[1].start, 6);
    assert_eq!(got.lines[1 - 1].matches[1].end, 11);
}

/// The rendered output of searching `s` as one whole file under `opts`.
pub fn whole_out(s: &str, opts: &Options) -> Result<String, Failure> {
    let data = text(s);
    let mut scratch = Vec::with_capacity(s.len() + 1);
    scratch.extend_from_slice(&data[..]);
    let e = Engine::new(opts)?;
    let mut sink = Vec::with_capacity(256);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let paint = make_paint("a.txt".as_bytes(), opts, false, file_shape(opts));
    let _hit = search_whole(
        "a.txt",
        opts,
        &e,
        false,
        &scratch,
        &mut sink,
        &mut ctx,
        &paint,
        file_shape(opts),
    )?;
    Ok(to_str(&sink)?)
}

#[test]
fn after_max_count_pcre2_context_crosses_a_read_boundary_without_counting_hits() {
    {
        let mut first = vec![b'x'; READ_BLOCK - 8];
        first.extend_from_slice(b"\nimport\n");
        assert_eq!(first.len(), READ_BLOCK);
        let rest = b"import\nimport\nimport\n";
        let (hit, st, out) = stream_two(
            &[
                "-I".to_string(),
                "-P".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A2".to_string(),
                "import".to_string(),
            ],
            &first[..],
            rest,
        )
        .unwrap();
        assert_eq!(out, "2:import\n3-import\n4-import\n");
        assert!(st.done && hit.matched_lines == 1);
        let (stats, _, _) = stream_two(
            &[
                "-I".to_string(),
                "-P".to_string(),
                "--stats".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A2".to_string(),
                "import".to_string(),
            ],
            &first[..],
            rest,
        )
        .unwrap();
        assert!(
            stats.matched_lines == 1 && stats.matches == 1 && stats.searched == READ_BLOCK + 14
        );
        let (count, _, summary) = stream_two(
            &[
                "-I".to_string(),
                "-P".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A2".to_string(),
                "import".to_string(),
            ],
            &first[..],
            rest,
        )
        .unwrap();
        assert!(count.matched_lines == 1 && summary == "1\n");
    };
}

/// The options of a fixed-string search for `query`.
pub fn fixed_query(query: &str) -> Options {
    let mut o = Options::new();
    o.query = query.to_string();
    o.fixed = true;
    o
}

/// `s` scanned with pattern `p` under `flags` through the production `Engine.new` path.
pub fn regex_scan_flags(s: &str, p: &str, flags: MatchFlags) -> Result<Scan, Failure> {
    let data = text(s);
    let mut o = Options::new();
    o.query = p.to_string();
    o.ignore_case = flags.fold;
    o.word = flags.word;
    let e = Engine::new(&o)?;
    let none: Option<usize> = None;
    Ok(scan_block(&data[..], &o, &e, none, flags.spans)?)
}

#[test]
fn i_folds_the_required_literal_filter_too() {
    let mut o = Options::new();
    o.query = "fn main\\(req\\)".to_string();
    o.ignore_case = true;
    assert_eq!(
        whole_out("FN MAIN(REQ)\nFN MAIN(OTHER)\n", &o).unwrap(),
        "a.txt:1:FN MAIN(REQ)\n"
    );
}

#[test]
fn word_matching_steps_whole_scalars_and_keeps_at_the_line_start() {
    // Under default Unicode semantics, `é` is a word scalar, so `éx` has no 1-scalar `-w` match.
    let uni_word = regex_scan_flags(
        "éx\n",
        ".",
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
    .unwrap();
    assert_eq!(uni_word.lines.len(), 0);
    // Em-dash `—` (3-byte UTF-8) is non-word; `-w` steps the whole scalar and matches `x` at 3..4.
    let wide = regex_scan_flags(
        "—x\n",
        ".",
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
    .unwrap();
    assert_eq!(wide.lines.len(), 1);
    assert_eq!(wide.lines[0].matches.len(), 1);
    assert_eq!(wide.lines[0].matches[0].start, 3);
    assert_eq!(wide.lines[0].matches[0].end, 4);
    let anchored = regex_scan_flags(
        "abc ab\n",
        "^.{2}",
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
    .unwrap();
    assert_eq!(anchored.lines.len(), 0);
    let once = regex_scan_flags(
        "foo foo\n",
        "^foo",
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
    .unwrap();
    assert_eq!(once.lines.len(), 1);
    assert_eq!(once.lines[0].matches.len(), 1);
}

#[test]
fn a_literal_probes_two_distinct_rare_bytes_never_one_byte_twice() {
    let needle = text("\"status\":500");
    let (k1, k2) = find_pair_offsets(&needle[..]);
    assert!(needle[k1] != needle[k2]);
    let data = text("{\"status\":200}\n{\"status\":500}\n{\"status\":500}\n");
    assert_eq!(find_run(&data[..], 0, data.len(), &needle[..]), 16);
    let got = lit_scan(&data[..], &needle[..], false);
    assert_eq!(got.lines.len(), 2);
    assert_eq!(got.lines[0].number, 2);
    assert_eq!(got.lines[0].matches.len(), 1);
    assert_eq!(got.lines[0].matches[0].start, 1);
    assert_eq!(got.lines[0].matches[0].end, 13);
    let missing = text("\"status\":501");
    assert_eq!(find_run(&data[..], 0, data.len(), &missing[..]), data.len());
}

#[test]
fn the_distinct_pair_scan_finds_a_needle_past_its_first_mask_block() {
    let mut data = vec![120; 300];
    data.push(10);
    let tail = text("\"status\":500\n");
    data.extend_from_slice(&tail[..]);
    let needle = text("\"status\":500");
    assert_eq!(find_run(&data[..], 0, data.len(), &needle[..]), 301);
    let got = lit_scan(&data[..], &needle[..], false);
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].number, 2);
    // a probe at a later offset must still keep its block inside the buffer
    let mut big = vec![120; 700000];
    let hit = text("nn{\"status\":500}\n");
    big.extend_from_slice(&hit[..]);
    let found = text("{\"status\":500}");
    assert_eq!(find_run(&big[..], 0, big.len(), &found[..]), 700002);
    let counted = lit_scan(&big[..], &found[..], false);
    assert_eq!(counted.lines.len(), 1);
    assert_eq!(counted.lines[0].number, 1);
}

#[test]
fn a_needle_of_one_repeated_byte_still_matches_once_per_run() {
    let data = text("xxaaaaxx\n");
    let needle = text("aaaa");
    assert!(lit_probe_fold(&needle[..]).is_none());
    let got = lit_scan(&data[..], &needle[..], false);
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].matches[0].start, 2);
    assert_eq!(got.lines[0].matches[0].end, 6);
    let once = text("xa\n");
    let single = text("a");
    assert_eq!(lit_scan(&once[..], &single[..], false).lines.len(), 1);
}

#[test]
fn an_eight_way_alternation_is_swept_once_and_reports_every_branch() {
    let got = regex_scan("INFO ok\nWARN low\nERROR bad\nFATAL dead\nPANIC now\nTIMEOUT slow\nREFUSED no\nCORRUPT bits\nDENIED sure\nplain\n", "ERR|WARN|FATAL|PANIC|TIMEOUT|REFUSED|CORRUPT|DENIED").unwrap();
    assert_eq!(got.lines.len(), 8);
    assert_eq!(got.lines[0].number, 2);
    assert_eq!(got.lines[0].matches[0].start, 0);
    assert_eq!(got.lines[0].matches[0].end, 4);
    assert_eq!(got.lines[4].number, 6);
    assert_eq!(got.lines[4].matches[0].end, 7);
    assert_eq!(got.lines[7].number, 9);
}

#[test]
fn an_alternation_takes_the_leftmost_first_branch_at_one_start() {
    let got = regex_scan("foobar\nfoo\n", "foo|foobar").unwrap();
    assert_eq!(got.lines.len(), 2);
    assert_eq!(got.lines[0].matches.len(), 1);
    assert_eq!(got.lines[0].matches[0].end, 3);
    assert_eq!(got.lines[1].matches[0].end, 3);
    let rev = regex_scan("foobar\nfoo\n", "foobar|foo").unwrap();
    assert_eq!(rev.lines[0].matches[0].end, 6);
    assert_eq!(rev.lines[1].matches[0].end, 3);
}

#[test]
fn one_line_reports_every_branch_occurrence() {
    let got = regex_scan("WARN then ERR\n", "ERR|WARN").unwrap();
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].matches.len(), 2);
    assert_eq!(got.lines[0].matches[0].start, 0);
    assert_eq!(got.lines[0].matches[0].end, 4);
    assert_eq!(got.lines[0].matches[1].start, 10);
    assert_eq!(got.lines[0].matches[1].end, 13);
}

#[test]
fn an_alternation_folds_both_cases_under_i() {
    let got = regex_scan_flags(
        "warn\nWARN\nError\nok\n",
        "err|warn",
        MatchFlags {
            fold: true,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
    .unwrap();
    assert_eq!(got.lines.len(), 3);
    assert_eq!(got.lines[0].number, 1);
    assert_eq!(got.lines[0].matches[0].end, 4);
    assert_eq!(got.lines[2].number, 3);
    assert_eq!(got.lines[2].matches[0].end, 3);
}

#[test]
fn an_alternation_drops_a_branch_whose_edge_sits_inside_a_word() {
    let got = regex_scan_flags(
        "error\nwarned\nthe warn\nERROR\n",
        "err|warn",
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
    .unwrap();
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].number, 3);
    assert_eq!(got.lines[0].matches[0].start, 4);
}

#[test]
fn an_alternation_sweeps_past_its_first_mask_block() {
    let mut s = String::with_capacity(200);
    let mut i: usize = 0;
    while i < 10 {
        s.push_str("0123456789");
        i += 1;
    }
    s.push_str("\nWARN here\n");
    let got = regex_scan(&s, "ERR|WARN").unwrap();
    assert_eq!(got.lines.len(), 1);
    assert_eq!(got.lines[0].number, 2);
    assert_eq!(got.lines[0].matches[0].start, 0);
}

#[test]
fn an_alternation_stops_at_its_max_count_budget() {
    let mut o = Options::new();
    o.query = "ERR|WARN".to_string();
    o.limit = Some(1);
    assert_eq!(
        whole_out("WARN one\nERR two\nWARN three\n", &o).unwrap(),
        "a.txt:1:WARN one\n"
    );
}

#[test]
fn a_pair_sitting_at_the_end_of_a_block_is_still_found() {
    let mut data = vec![120; 320000];
    let needle = text("needle");
    data[0] = 110;
    data[1] = 101;
    data[2] = 101;
    data[3] = 100;
    data[4] = 108;
    data[5] = 101;
    data[32000] = 110;
    data[32001] = 101;
    data[32002] = 101;
    data[32003] = 100;
    data[32004] = 108;
    data[32005] = 101;
    assert_eq!(find_run(&data[..], 0, data.len(), &needle[..]), 0);
    assert_eq!(find_run(&data[..], 6, data.len(), &needle[..]), 32000);
}

#[test]
fn streamed_m_a_matches_whole_file_when_post_limit_lines_also_match_across_a_chunk_boundary() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_mctx").unwrap();
        let path = path::join(&root, "big.log");
        let mut filler = vec![120; 63];
        filler.push(10);
        let mut hit_line = text("hit here");
        for _i in 0..55 {
            hit_line.push(32);
        }
        hit_line.push(10);
        let mut body = Vec::with_capacity(5000000);
        for _i in 0..65663 {
            body.extend_from_slice(&filler[..]);
        }
        body.extend_from_slice(&hit_line[..]);
        let ctx_hits = text("hit here c1\nhit here c2\nhit here c3\n");
        body.extend_from_slice(&ctx_hits[..]);
        while body.len() < 4500000 {
            body.extend_from_slice(&filler[..]);
        }
        sys::Fs::write(&path, &body).unwrap();
        let mut opts = fixed_query("hit here");
        opts.limit = Some(1);
        opts.after = 2;
        let e = Engine::new(&opts).unwrap();
        let mut scratch = Vec::with_capacity(65536);
        let mut sink = Vec::with_capacity(65536);
        let mut ctx = Ctx::new(opts.before, opts.after);
        let hit = search_file(
            path.as_bytes(),
            &opts,
            &e,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let streamed = to_str(&sink).unwrap();
        assert_eq!(hit.matched_lines, 3);
        assert!(streamed.contains(":65664:hit here"));
        assert!(streamed.contains(":65665:hit here c1"));
        assert!(streamed.contains(":65666:hit here c2"));
        assert!(!streamed.contains("c3"));
        let data = sys::Fs::read(&path).unwrap();
        let mut want_scratch = Vec::with_capacity(data.len() + 1);
        want_scratch.extend_from_slice(&data[..]);
        let mut want = Vec::with_capacity(65536);
        let mut want_ctx = Ctx::new(opts.before, opts.after);
        let paint = t_paint(&path, ":", false, false, false, true, true);
        let whole = search_whole(
            &path,
            &opts,
            &e,
            false,
            &want_scratch,
            &mut want,
            &mut want_ctx,
            &paint,
            file_shape(&opts),
        )
        .unwrap();
        assert_eq!(streamed, to_str(&want).unwrap());
        assert_eq!(whole.matched_lines, 3);
        os::remove_all(&root).unwrap()
    };
}

#[test]
fn read_lean_loops_on_short_head_reads_until_8_kib_or_true_eof() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_short").unwrap();
        let big = path::join(&root, "big.txt");
        let mut body = vec![65; 12000];
        body[11999] = 90;
        sys::Fs::write(&big, &body).unwrap();
        let mut into = Vec::with_capacity(64);
        let load = read_lean_step(big.as_bytes(), &mut into, 100, ReadPolicy::default());
        assert!(matches!(close_load(load), LoadTag::Whole));
        assert_eq!(into.len(), 12000);
        assert_eq!(into[11999], 90);
        let small = path::join(&root, "small.txt");
        let mut sbody = vec![66; 250];
        sbody[249] = 89;
        sys::Fs::write(&small, &sbody).unwrap();
        let sload = read_lean_step(small.as_bytes(), &mut into, 100, ReadPolicy::default());
        assert!(matches!(close_load(sload), LoadTag::Whole));
        assert_eq!(into.len(), 250);
        assert_eq!(into[249], 89);
        let bin = path::join(&root, "late.bin");
        let mut bbody = vec![67; 20000];
        bbody[5000] = 0;
        sys::Fs::write(&bin, &bbody).unwrap();
        let bload = read_lean_step(bin.as_bytes(), &mut into, 1000, ReadPolicy::default());
        assert!(matches!(close_load(bload), LoadTag::Binary { .. }));
        assert_eq!(into.len(), 8192);
        os::remove_all(&root).unwrap()
    };
}

/// Whether operand `i` of `o` is exactly text `want` (operands are raw bytes now).
pub fn root_is(o: &Options, i: usize, want: &str) -> bool {
    &o.roots[i][..] == want.as_bytes()
}

/// Whole-file output with colour control for `-o` tests.
pub fn whole_out_color(s: &str, opts: &Options, color: bool) -> Result<String, Failure> {
    let data = text(s);
    let mut scratch = Vec::with_capacity(s.len() + 1);
    scratch.extend_from_slice(&data[..]);
    let e = Engine::new(opts)?;
    let mut sink = Vec::with_capacity(256);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let paint = make_paint("a.txt".as_bytes(), opts, color, file_shape(opts));
    let _hit = search_whole(
        "a.txt",
        opts,
        &e,
        color,
        &scratch,
        &mut sink,
        &mut ctx,
        &paint,
        file_shape(opts),
    )?;
    Ok(to_str(&sink)?)
}

#[test]
fn inner_literal_prefilter_matches_exact_spans_o_w_v_m_crlf_and_early_short_anchors() {
    // Fixed-gap pair `[0-9]{4}-[0-9]{2}-[0-9]{2}`: early short anchor `12-2026-01-01`, markdown
    // dashed rules `|---|---|`, multiple dates on one line, CRLF, and non-matching line.
    let body =
        "|---|---|---|\n12-2026-01-01 and 2025-12-31\r\nno date 99-99-99\n2024-02-29".to_string();
    let o_plain = argv_opts(&["[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string()]).unwrap();
    assert_eq!(
        whole_out(&body, &o_plain).unwrap(),
        "a.txt:2:12-2026-01-01 and 2025-12-31\r\na.txt:4:2024-02-29\n"
    );
    let o_only = argv_opts(&["-o".to_string(), "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string()]).unwrap();
    assert_eq!(
        whole_out(&body, &o_only).unwrap(),
        "a.txt:2:2026-01-01\na.txt:2:2025-12-31\na.txt:4:2024-02-29\n"
    );
    let o_inv = argv_opts(&["-v".to_string(), "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string()]).unwrap();
    assert_eq!(
        whole_out(&body, &o_inv).unwrap(),
        "a.txt:1:|---|---|---|\na.txt:3:no date 99-99-99\n"
    );
    let o_lim = argv_opts(&[
        "-m".to_string(),
        "1".to_string(),
        "-o".to_string(),
        "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out(&body, &o_lim).unwrap(),
        "a.txt:2:2026-01-01\na.txt:2:2025-12-31\n"
    );
    let o_cnt = argv_opts(&[
        "-c".to_string(),
        "-o".to_string(),
        "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out(&body, &o_cnt).unwrap(), "a.txt:3\n");
    let o_word = argv_opts(&[
        "-w".to_string(),
        "-o".to_string(),
        "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("x2026-01-01 2026-01-02 2026-01-03y\n", &o_word).unwrap(),
        "a.txt:1:2026-01-02\n"
    );
    // Rare single byte + trailing byte `\w+@\w+\.\w+`: skips decorator `@inline`, rejects `a@b`
    // without dot, finds second `@` on a line when first has no dot (`foo@bar x@y.z`).
    let emails = "@inline\nfn f() {}\nfoo@bar\nfoo@bar x@y.z\ncafé a_1@b2.io end\n".to_string();
    let e_only = argv_opts(&["-o".to_string(), "\\w+@\\w+\\.\\w+".to_string()]).unwrap();
    assert_eq!(
        whole_out(&emails, &e_only).unwrap(),
        "a.txt:4:x@y.z\na.txt:5:a_1@b2.io\n"
    );
    // Adjacent-class guarded single byte `[a-f0-9]{8}-[a-f0-9]{4}`: rejects `->` and `--`.
    let uuids = "fn go() -> u64 { 1 - 2 }\nlet id = \"deadbeef-cafe\";\n1234567-1234\n".to_string();
    let u_only = argv_opts(&["-o".to_string(), "[a-f0-9]{8}-[a-f0-9]{4}".to_string()]).unwrap();
    assert_eq!(
        whole_out(&uuids, &u_only).unwrap(),
        "a.txt:2:deadbeef-cafe\n"
    );
    // Case-insensitive inner-literal prefilter and optional byte before anchor (`[0-9]{4}x?-[0-9]{2}`).
    let fold_in = "nope\n123FOO456\n789foo012\n".to_string();
    let f_only = argv_opts(&[
        "-i".to_string(),
        "-o".to_string(),
        "[0-9]+foo[0-9]+".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out(&fold_in, &f_only).unwrap(),
        "a.txt:2:123FOO456\na.txt:3:789foo012\n"
    );
    let opt_in = "2026-12\n2026x-12\n2026y-12\n".to_string();
    let opt_o = argv_opts(&["-o".to_string(), "[0-9]{4}x?-[0-9]{2}".to_string()]).unwrap();
    assert_eq!(
        whole_out(&opt_in, &opt_o).unwrap(),
        "a.txt:1:2026-12\na.txt:2:2026x-12\n"
    );
    // Valid UTF-8 span on a line containing invalid UTF-8 matches cleanly (T1.6 ripgrep parity).
    let mut bad = text("2026-12-07 ");
    bad.push(0xff);
    bad.push(10);
    let m = heme_regex::Matcher::compile_with_unicode(
        "[0-9]{4}-[0-9]{2}-[0-9]{2}",
        &heme_regex::ascii(),
        heme_regex::CompileOptions::default(),
    )
    .unwrap();
    let none: Option<usize> = None;
    assert_eq!(
        scan_regex_prefilter(
            &bad[..],
            &m,
            None,
            m.prefilter(),
            MatchFlags {
                fold: false,
                word: false,
                spans: false,
                pike_spans: false,
                crlf: false,
                ascii_fold: false,
                anchor_hit: usize::MAX
            },
            none
        )
        .lines
        .len(),
        1
    );
}

#[test]
fn inner_literal_prefilter_scans_past_256_byte_simd_block_boundaries() {
    let mut buf_s = Vec::with_capacity(1200);
    for _i in 0..300 {
        buf_s.push(120);
    }
    buf_s.extend_from_slice("\n2026-12-07\n".as_bytes());
    for _i in 0..300 {
        buf_s.extend_from_slice("-> ".as_bytes());
    }
    buf_s.extend_from_slice("\n0123abcd-ef45\n".as_bytes());
    for _i in 0..300 {
        buf_s.extend_from_slice("@tag ".as_bytes());
    }
    buf_s.extend_from_slice("\nhi user@example.org\n".as_bytes());
    let data = to_str(&buf_s).unwrap();
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&["-o".to_string(), "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:2026-12-07\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&["-o".to_string(), "[a-f0-9]{8}-[a-f0-9]{4}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:4:0123abcd-ef45\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&["-o".to_string(), "\\w+@\\w+\\.\\w+".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:6:user@example.org\n"
    );
}

#[test]
fn find_fold_distinct_pair_search_matches_across_256_byte_blocks_mixed_case_digits_and_utf_8() {
    let mut b = Vec::with_capacity(800);
    for _i in 0..270 {
        b.extend_from_slice("café ".as_bytes());
    }
    b.extend_from_slice("WaRnInG: ok\n".as_bytes());
    for _i in 0..70 {
        b.push(119);
    }
    b.extend_from_slice("status:500\nAAA\n".as_bytes());
    let d = &b[..];
    let n1 = text("warning");
    let p1 = find_fold(d, 0, d.len(), &n1[..]);
    assert!(p1 < d.len() && d[p1] == 87);
    let n2 = text("STATUS:500");
    let p2 = find_fold(d, 0, d.len(), &n2[..]);
    assert!(p2 < d.len() && d[p2] == 115);
    let n3 = text("aaa");
    let p3 = find_fold(d, 0, d.len(), &n3[..]);
    assert!(p3 < d.len() && d[p3] == 65);
}

#[test]
fn adaptive_multi_literal_alternation_matches_past_info_heavy_utf_8_blocks_and_shared_first_bytes()
{
    let mut b = Vec::with_capacity(4096);
    for _i in 0..24 {
        b.extend_from_slice(
            "{\"ts\":\"2026-12-07T12:00:00Z\",\"level\":\"INFO\",\"msg\":\"café — ok\"}\n"
                .as_bytes(),
        );
    }
    b.extend_from_slice("{\"level\":\"FATAL\",\"msg\":\"REFUSED\"}\n".as_bytes());
    b.extend_from_slice("{\"level\":\"WARN\",\"msg\":\"DENIED\"}\n".as_bytes());
    let data = to_str(&b).unwrap();
    let o_only = argv_opts(&[
        "-o".to_string(),
        "ERR|WARN|FATAL|PANIC|TIMEOUT|REFUSED|CORRUPT|DENIED".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out(&data, &o_only).unwrap(),
        "a.txt:25:FATAL\na.txt:25:REFUSED\na.txt:26:WARN\na.txt:26:DENIED\n"
    );
    let o_cnt = argv_opts(&[
        "-c".to_string(),
        "ERR|WARN|FATAL|PANIC|TIMEOUT|REFUSED|CORRUPT|DENIED".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out(&data, &o_cnt).unwrap(), "a.txt:2\n");
    // Shared first bytes (`FA`, `FE`, `FO`, `FI`, `FU` + `BA`) exercise slot sentinel 255.
    let shared = argv_opts(&[
        "-o".to_string(),
        "FALL|FELL|FILL|FOLL|FULL|BALL".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("ok FULL and FALL and BALL\n", &shared).unwrap(),
        "a.txt:1:FULL\na.txt:1:FALL\na.txt:1:BALL\n"
    );
}

/// Compares two `Scan` results line-for-line (and span-for-span when `check_spans` is true).
pub fn scans_equal(a: &Scan, b: &Scan, check_spans: bool) -> bool {
    if a.binary != b.binary || a.lines.len() != b.lines.len() {
        return false;
    }
    for i in 0..a.lines.len() {
        let la = &a.lines[i];
        let lb = &b.lines[i];
        if la.number != lb.number
            || la.start != lb.start
            || la.text_end != lb.text_end
            || la.full_end != lb.full_end
        {
            return false;
        }
        if check_spans {
            if la.matches.len() != lb.matches.len() {
                return false;
            }
            for k in 0..la.matches.len() {
                if la.matches[k].start != lb.matches[k].start
                    || la.matches[k].end != lb.matches[k].end
                {
                    return false;
                }
            }
        }
    }
    true
}

#[test]
fn p0_2_p0_3_and_class_repeat_patterns_never_suffer_string_scraped_false_negatives() {
    // P0-2: \x41 must match 'A', not require literal "41".
    assert_eq!(
        whole_out("aA\na41\n", &argv_opts(&["a\\x41".to_string()]).unwrap()).unwrap(),
        "a.txt:1:aA\n"
    );
    assert_eq!(
        whole_out(
            "aA\na41\n",
            &argv_opts(&["-o".to_string(), "a\\x41".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:aA\n"
    );
    // P0-3: ')' inside [^)] must not close the outer group and promote optional "bar" to required.
    assert_eq!(
        whole_out(
            "foo\nfoo(xbar)\nbar\n",
            &argv_opts(&["foo([^)]+bar)?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\na.txt:2:foo(xbar)\n"
    );
    assert_eq!(
        whole_out(
            "foo\nfoo(xbar)\n",
            &argv_opts(&["-o".to_string(), "foo([^)]+bar)?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\na.txt:2:foo(xbar\n"
    );
    // Non-nested '[' inside character class and bounded repeat.
    assert_eq!(
        whole_out("[\na\nb\n", &argv_opts(&["[a\\[]".to_string()]).unwrap()).unwrap(),
        "a.txt:1:[\na.txt:2:a\n"
    );
    assert_eq!(
        whole_out(
            "a\naa\naaa\nb\n",
            &argv_opts(&["-o".to_string(), "a{1,2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:a\na.txt:2:aa\na.txt:3:aa\na.txt:3:a\n"
    );
}

#[test]
fn p1_12_w_alternation_picks_the_longest_word_valid_branch_instead_of_skipping_shorter_valid_ones()
{
    // Small alternation (alt_next_each, <= 3 branches), both branch orders.
    assert_eq!(
        whole_out(
            "foo-bar\n",
            &argv_opts(&["-w".to_string(), "foo|foo-".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo-bar\n"
    );
    assert_eq!(
        whole_out(
            "foo-bar\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "foo|foo-".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\n"
    );
    assert_eq!(
        whole_out(
            "foo-bar\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "foo-|foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\n"
    );
    assert_eq!(
        whole_out(
            "foo- bar\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "foo|foo-".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\n"
    );
    assert_eq!(
        whole_out(
            "foo- bar\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "foo-|foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo-\n"
    );
    assert_eq!(
        whole_out(
            "xfoo-bar\n",
            &argv_opts(&["-w".to_string(), "foo|foo-".to_string()]).unwrap()
        )
        .unwrap(),
        ""
    );
    // Larger alternation (alt_next_dispatch -> alt_at, >= 4 branches, shared 'f' slot = 255).
    assert_eq!(
        whole_out(
            "foo-bar\n",
            &argv_opts(&[
                "-w".to_string(),
                "-o".to_string(),
                "foo|foo-|bar|baz|qux|quux".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\na.txt:1:bar\n"
    );
    assert_eq!(
        whole_out(
            "foo- bar\n",
            &argv_opts(&[
                "-w".to_string(),
                "-o".to_string(),
                "foo|foo-|bar|baz|qux|quux".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\na.txt:1:bar\n"
    );
    assert_eq!(
        whole_out(
            "foo- bar\n",
            &argv_opts(&[
                "-w".to_string(),
                "-o".to_string(),
                "foo-|foo|bar|baz|qux|quux".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:foo-\na.txt:1:bar\n"
    );
    assert_eq!(
        whole_out(
            "foo-nope\n",
            &argv_opts(&[
                "-w".to_string(),
                "-o".to_string(),
                "foo|foo-|bar|baz|qux|quux".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\n"
    );
    // Case-folded -i -w alternation across both orders.
    assert_eq!(
        whole_out(
            "FOO-bar\n",
            &argv_opts(&[
                "-i".to_string(),
                "-w".to_string(),
                "-o".to_string(),
                "foo|foo-".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:FOO\n"
    );
}

#[test]
fn smart_case_decodes_hex_escapes_xhh_and_x_h_instead_of_checking_hex_digit_case() {
    assert!(
        argv_opts(&["-S".to_string(), "\\x6A".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-S".to_string(), "\\x{6A}".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "\\x4A".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "\\x4a".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "\\x{4A}".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "-F".to_string(), "\\x6A".to_string()])
            .unwrap()
            .ignore_case
    );
    // Malformed hex escapes are refused by regex.analyze, keeping -S case-sensitive so Engine.new reports exact byte offsets.
    assert!(
        !argv_opts(&["-S".to_string(), "\\x4G".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "\\x{6G}".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "\\x{4g}".to_string()])
            .unwrap()
            .ignore_case
    );
    let bad_hex = argv_opts(&["-S".to_string(), "\\x{4g}".to_string()]).unwrap();
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&bad_hex)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    // Note: pkg/regex does not case-fold \xHH atoms themselves, so pair with literal 'a' to verify
    // that -S keeps folding enabled for \x6A and disables it for \x4A.
    assert_eq!(
        whole_out(
            "jA\nja\n",
            &argv_opts(&["-S".to_string(), "\\x6Aa".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:jA\na.txt:2:ja\n"
    );
    assert_eq!(
        whole_out(
            "JA\nJa\n",
            &argv_opts(&["-S".to_string(), "\\x4Aa".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:Ja\n"
    );
}

#[test]
fn folded_next_byte_hit_after_fold_and_altplan_set_range_mode_2_promotion_across_256b_blocks() {
    // 1. Folded single-byte prefilter (anchor.fold == true) and after_fold == true past 256B blocks.
    let mq = heme_regex::Matcher::compile_with_unicode(
        "(?i)[0-9]+q[0-9]+",
        &heme_regex::ascii(),
        heme_regex::CompileOptions::default(),
    )
    .unwrap();
    match mq.prefilter() {
        heme_regex::Prefilter::Byte { anchor, .. } => {
            assert!(anchor.fold);
        }
        _ => {
            unreachable!();
        }
    }
    let ma = heme_regex::Matcher::compile_with_unicode(
        "(?i)[0-9]+@[0-9]+z",
        &heme_regex::ascii(),
        heme_regex::CompileOptions::default(),
    )
    .unwrap();
    match ma.prefilter() {
        heme_regex::Prefilter::Byte {
            has_after,
            after_fold,
            ..
        } => {
            assert!(has_after && after_fold);
        }
        _ => {
            unreachable!();
        }
    }
    let mut b = Vec::with_capacity(1400);
    for _i in 0..300 {
        b.push(120);
    }
    b.extend_from_slice("\n9Q8\n".as_bytes());
    for _i in 0..270 {
        b.extend_from_slice("a@b ".as_bytes());
    }
    b.extend_from_slice("\n1@2Z\n3@4z\n5@6w\n".as_bytes());
    let d = &b[..];
    let none: Option<usize> = None;
    let fl = MatchFlags {
        fold: true,
        word: false,
        spans: true,
        pike_spans: false,
        crlf: false,
        ascii_fold: false,
        anchor_hit: usize::MAX,
    };
    assert!(scans_equal(
        &scan_regex_prefilter(d, &mq, None, mq.prefilter(), fl, none),
        &scan_regex_all(d, &mq, None, fl, none),
        true
    ));
    assert!(scans_equal(
        &scan_regex_prefilter(d, &ma, None, ma.prefilter(), fl, none),
        &scan_regex_all(d, &ma, None, fl, none),
        true
    ));
    assert_eq!(
        scan_regex_prefilter(d, &mq, None, mq.prefilter(), fl, none)
            .lines
            .len(),
        1
    );
    assert_eq!(
        scan_regex_prefilter(d, &ma, None, ma.prefilter(), fl, none)
            .lines
            .len(),
        2
    );
    // 2. AltPlan 2-column (block_set5_range, has_rng2 == false) and 3-column (block_set5_range2,
    // has_rng2 == true) flooded past 16 x 256B false-positive blocks to trigger mode 0 -> 1 -> 2.
    let p2 = AltPlan::build(
        &[
            text("QA"),
            text("QB"),
            text("QC"),
            text("QD"),
            text("RA"),
            text("RB"),
        ],
        false,
    );
    match p2.set_range {
        Some(sr) => {
            assert!(!sr.has_rng2);
        }
        None => {
            unreachable!();
        }
    }
    let p3 = AltPlan::build(
        &[
            text("ERR"),
            text("WARN"),
            text("FATAL"),
            text("PANIC"),
            text("TIMEOUT"),
            text("REFUSED"),
            text("CORRUPT"),
            text("DENIED"),
        ],
        false,
    );
    match p3.set_range {
        Some(sr) => {
            assert!(sr.has_rng2);
        }
        None => {
            unreachable!();
        }
    }
    let mut flood = Vec::with_capacity(6000);
    // Repeated "QE" collides with set {Q,R} + range [A..D]? Use "QD" avoided via "Q@" / "RC" (R in {Q,R}, C in [A..D] but RC not a needle!)
    for _i in 0..1600 {
        flood.extend_from_slice("RC ".as_bytes());
    }
    flood.extend_from_slice("\nhit QA and RB\n".as_bytes());
    let fd = &flood[..];
    let r2 = scan_alternation_plan(
        fd,
        &p2,
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        none,
    );
    assert!(r2.lines.len() == 1 && r2.lines[0].matches.len() == 2);
    let mut flood3 = Vec::with_capacity(6000);
    for _i in 0..80 {
        flood3.extend_from_slice(
            "INFO AAA BBB CCC DDD EEE FFF GGG HHH III JJJ KKK LLL MMM NNN OOO\n".as_bytes(),
        );
    }
    flood3.extend_from_slice("end FATAL and DENIED!\n".as_bytes());
    let fd3 = &flood3[..];
    let r3 = scan_alternation_plan(
        fd3,
        &p3,
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        none,
    );
    assert!(r3.lines.len() == 1 && r3.lines[0].matches.len() == 2);
}

#[test]
fn differential_scan_regex_prefilter_and_engine_match_scan_regex_all_on_256b_haystacks() {
    let mut hb = Vec::with_capacity(4096);
    for _i in 0..64 {
        hb.push(97);
    }
    hb.extend_from_slice("\naA a41 foo foo(xbar) foo(x)bar foo-bar foo- bar\r\n".as_bytes());
    for _i in 0..90 {
        hb.extend_from_slice("café -> @tag ".as_bytes());
    }
    hb.extend_from_slice("\n12-2026-01-01 x2026-01-02y 2025-12-31\n".as_bytes());
    for _i in 0..120 {
        hb.extend_from_slice("INFO RC ".as_bytes());
    }
    hb.extend_from_slice(
        "\nuser@example.org a@b 9Q8 1q2 7@8Z 7@8z 123FOO456 789foo012\n".as_bytes(),
    );
    hb.extend_from_slice(
        "deadbeef-cafe xdeadbeef-cafey QA RB FATAL DENIED J j [ a aa aaa".as_bytes(),
    );
    let data = &hb[..];
    let pats: [String; 12] = [
        "a\\x41".to_string(),
        "foo([^)]+bar)?".to_string(),
        "foo|foo-".to_string(),
        "foo-|foo".to_string(),
        "foo|foo-|bar|baz|qux|quux".to_string(),
        "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string(),
        "\\w+@\\w+\\.\\w+".to_string(),
        "[a-f0-9]{8}-[a-f0-9]{4}".to_string(),
        "[0-9]+foo[0-9]+".to_string(),
        "[0-9]+q[0-9]+".to_string(),
        "[0-9]+@[0-9]+z".to_string(),
        "ERR|WARN|FATAL|PANIC|TIMEOUT|REFUSED|CORRUPT|DENIED".to_string(),
    ];
    let none: Option<usize> = None;
    for pi in 0..12 {
        let pat = &pats[pi];
        for fi in 0..2 {
            let fold = fi == 1;
            for wi in 0..2 {
                let word = wi == 1;
                let m = if fold {
                    heme_regex::Matcher::compile_with_unicode(
                        &format!("(?i){pat}"),
                        &heme_regex::ascii(),
                        heme_regex::CompileOptions {
                            word,
                            ..heme_regex::CompileOptions::default()
                        },
                    )
                    .unwrap()
                } else {
                    heme_regex::Matcher::compile_with_unicode(
                        pat,
                        &heme_regex::ascii(),
                        heme_regex::CompileOptions {
                            word,
                            ..heme_regex::CompileOptions::default()
                        },
                    )
                    .unwrap()
                };
                for si in 0..2 {
                    let spans = si == 1;
                    let flags = MatchFlags {
                        fold,
                        word,
                        spans,
                        pike_spans: false,
                        crlf: false,
                        ascii_fold: false,
                        anchor_hit: usize::MAX,
                    };
                    let oracle_dfa = scan_regex_all(data, &m, None, flags, none);
                    let pf_got = scan_regex_prefilter(data, &m, None, m.prefilter(), flags, none);
                    assert!(scans_equal(&pf_got, &oracle_dfa, spans));
                    let mut o = Options::new();
                    o.query = pat.to_string();
                    o.ignore_case = fold;
                    o.word = word;
                    let eng = Engine::new(&o).unwrap();
                    let eng_got = scan_block(data, &o, &eng, none, spans).unwrap();
                    let lf_flags = MatchFlags {
                        fold,
                        word,
                        spans,
                        pike_spans: spans && pattern_needs_pike_spans(pat),
                        crlf: false,
                        ascii_fold: false,
                        anchor_hit: usize::MAX,
                    };
                    let oracle_lf = scan_regex_all(data, &m, None, lf_flags, none);
                    assert!(scans_equal(&eng_got, &oracle_lf, spans));
                }
            }
        }
    }
}

#[test]
fn non_literal_regex_w_keeps_longest_word_valid_match_when_longest_fails_right_edge() {
    assert_eq!(
        whole_out(
            "foo-bar\n",
            &argv_opts(&["-w".to_string(), "foo|foo-?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo-bar\n"
    );
    assert_eq!(
        whole_out(
            "foo-bar\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "foo|foo-?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\n"
    );
    assert_eq!(
        whole_out(
            "foo-bar\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "foo-?|foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\n"
    );
    assert_eq!(
        whole_out(
            "foo-\n",
            &argv_opts(&["-w".to_string(), "foo|foo-?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo-\n"
    );
    assert_eq!(
        whole_out(
            "foo-\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "foo|foo-?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\n"
    );
    assert_eq!(
        whole_out(
            "foo-\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "foo-?|foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo-\n"
    );
    assert_eq!(
        whole_out(
            "foo-baz foo\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "foo|foo-?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\na.txt:1:foo\n"
    );
    assert_eq!(
        whole_out(
            "abc-def\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "[a-z]+-?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:abc\na.txt:1:def\n"
    );
    assert_eq!(
        whole_out(
            "aaa-b\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "a+|a+-".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:aaa\n"
    );
    assert_eq!(
        whole_out(
            "foo(xbarz\n",
            &argv_opts(&[
                "-w".to_string(),
                "-o".to_string(),
                "foo([^)]+bar)?".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\n"
    );
    assert_eq!(
        whole_out(
            "a-b-c\n",
            &argv_opts(&[
                "-w".to_string(),
                "-o".to_string(),
                "a|a-|a-b|a-b-".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:a\n"
    );
    assert_eq!(
        whole_out(
            "a-b-c\n",
            &argv_opts(&[
                "-w".to_string(),
                "-o".to_string(),
                "a-b-|a-b|a-|a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:a-b\n"
    );
    assert_eq!(
        whole_out(
            "foo-bar foo\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "^foo-?".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\n"
    );
    assert_eq!(
        whole_out(
            "xfoo-bar\n",
            &argv_opts(&["-w".to_string(), "foo|foo-?".to_string()]).unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "FOO-bar\n",
            &argv_opts(&[
                "-i".to_string(),
                "-w".to_string(),
                "-o".to_string(),
                "foo|foo-?".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:FOO\n"
    );
    let no_spans = regex_scan_flags(
        "foo-bar\n",
        "foo|foo-?",
        MatchFlags {
            fold: false,
            word: true,
            spans: false,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
    .unwrap();
    assert!(no_spans.lines.len() == 1 && no_spans.lines[0].matches.is_empty());
    let empty_ok = regex_scan_flags(
        "-bar\n",
        "-?",
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
    .unwrap();
    assert!(
        empty_ok.lines.len() == 1
            && empty_ok.lines[0].matches.len() == 1
            && empty_ok.lines[0].matches[0].start == 0
            && empty_ok.lines[0].matches[0].end == 0
    );
    let empty_no = regex_scan_flags(
        "ab\n",
        "a*",
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
    )
    .unwrap();
    assert_eq!(empty_no.lines.len(), 0);
}

#[test]
fn altplan_skips_empty_needles_without_out_of_bounds_read_in_alt_at() {
    let none: Option<usize> = None;
    let plan = AltPlan::build(
        &[
            text(""),
            text("foo"),
            text("foo-"),
            text("bar"),
            text("baz"),
        ],
        false,
    );
    assert!(!plan.each);
    let data = text("foo-bar foo- baz\n");
    let r_plain = scan_alternation_plan(
        &data[..],
        &plan,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        none,
    );
    assert!(r_plain.lines.len() == 1 && r_plain.lines[0].matches.len() == 4);
    let r_word = scan_alternation_plan(
        &data[..],
        &plan,
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        none,
    );
    assert!(r_word.lines.len() == 1 && r_word.lines[0].matches.len() == 4);
    assert!(r_word.lines[0].matches[0].start == 0 && r_word.lines[0].matches[0].end == 3);
    assert!(r_word.lines[0].matches[1].start == 4 && r_word.lines[0].matches[1].end == 7);
    assert!(r_word.lines[0].matches[2].start == 8 && r_word.lines[0].matches[2].end == 11);
    assert!(r_word.lines[0].matches[3].start == 13 && r_word.lines[0].matches[3].end == 16);
    let plan_fold = AltPlan::build(
        &[
            text(""),
            text("foo"),
            text("foo-"),
            text("bar"),
            text("baz"),
        ],
        true,
    );
    let df = text("FOO-bar FOO- BAZ\n");
    let r_fold = scan_alternation_plan(
        &df[..],
        &plan_fold,
        MatchFlags {
            fold: true,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        none,
    );
    assert!(r_fold.lines.len() == 1 && r_fold.lines[0].matches.len() == 4);
    let all_empty = AltPlan::build(&[text(""), text("")], false);
    assert_eq!(
        scan_alternation_plan(
            &data[..],
            &all_empty,
            MatchFlags {
                fold: false,
                word: false,
                spans: true,
                pike_spans: false,
                crlf: false,
                ascii_fold: false,
                anchor_hit: usize::MAX
            },
            none
        )
        .lines
        .len(),
        0
    );
}

/// Runs sequential `pkg/walk` + `search_one_seq` over `root` as the `-j1` reference oracle.
pub fn run_seq_dir(
    root: &str,
    opts: &Options,
    color: bool,
) -> Result<(bool, bool, Totals, String), Failure> {
    let e = Engine::new(opts)?;
    let mut totals = Totals {
        searches: 0,
        matched_files: 0,
        bytes: 0,
        lines: 0,
        matches: 0,
        ..Totals::default()
    };
    let mut scratch = Vec::with_capacity(4096);
    let mut sink = Vec::with_capacity(4096);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let mut st_run = RunResult {
        matched: false,
        had_error: false,
        quiet: opts.quiet,
    };
    let wo = {
        let _layers = layers(&["EmptyEnv"]);
        walk_opts(&[root.to_string()], opts, walker::GitIgnorePolicy::RepoOnly)
    };
    let mut w = walker::Walk::new(&wo);
    loop {
        let next_ev: Option<walker::Entry> = w.next();
        if w.bad.is_some() {
            st_run.had_error = true;
            w.bad = None;
        }
        let ev = match &next_ev {
            Some(x) => x.clone(),
            None => {
                break;
            }
        };
        if !entry_allowed(&ev, &opts.globs) {
            continue;
        }
        if search_one_seq(
            ev.path.as_bytes(),
            opts,
            &e,
            color,
            PathOrigin::Walked,
            &mut totals,
            &mut st_run,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )? {
            st_run.matched = true;
            if opts.stop_on_match() {
                break;
            }
        }
    }
    if w.bad.is_some() {
        st_run.had_error = true;
        w.bad = None;
    }
    Ok((st_run.matched, st_run.had_error, totals, to_str(&sink)?))
}

/// Runs the production `DirFd` + `scope`/`fork` parallel tree walker over `root` with `workers`.
pub fn run_par_dir(
    root: &str,
    opts: &Options,
    color: bool,
    workers: usize,
) -> Result<(bool, bool, Totals, String), Failure> {
    let e = Engine::new(opts)?;
    let mut totals = Totals {
        searches: 0,
        matched_files: 0,
        bytes: 0,
        lines: 0,
        matches: 0,
        ..Totals::default()
    };
    let mut sink = Vec::with_capacity(4096);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let excludes = walk_excludes(&opts.globs);
    let out = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        None,
        &excludes[..],
        opts,
        &e,
        color,
        workers,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok((out.matched, out.had_error, totals, to_str(&sink)?))
}

pub fn totals_eq(a: Totals, b: Totals) -> bool {
    a.searches == b.searches
        && a.matched_files == b.matched_files
        && a.bytes == b.bytes
        && a.lines == b.lines
        && a.matches == b.matches
}

pub fn par_parity_ok(root: &str, argv: &[String]) -> Result<bool, Failure> {
    let mut opts = parse_argv(argv)?;
    if matches!(opts.sort_mode, SortMode::None) {
        opts.sort_mode = SortMode::Path;
    }
    let color = matches!(opts.color, sys::ColorMode::Always);
    let (m1, err1, t1, o1) = run_seq_dir(root, &opts, color)?;
    let widths: [usize; 4] = [1, 2, 4, 8];
    for k in 0..4 {
        let w = widths[k];
        let (mw, errw, tw, ow) = run_par_dir(root, &opts, color, w)?;
        let out_same = if opts.json {
            strip_json_elapsed(&ow)? == strip_json_elapsed(&o1)?
        } else {
            ow == o1
        };
        if mw != m1 || !out_same {
            return Ok(false);
        }
        if !opts.stop_on_match() && errw != err1 {
            return Ok(false);
        }
        if !opts.stop_on_match() {
            if !opts.json
                && (matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch))
            {
                if tw.searches != t1.searches
                    || tw.matched_files != t1.matched_files
                    || tw.lines != t1.lines
                    || t1.bytes > tw.bytes
                {
                    return Ok(false);
                }
            } else if !totals_eq(tw, t1) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub fn window_out_for(
    data: &[u8],
    opts: &Options,
    color: bool,
    workers: usize,
) -> Result<(StreamState, String), Failure> {
    let e = Engine::new(opts)?;
    let shape = file_shape(opts);
    let mut st = StreamState {
        base: 0,
        line_no: 1,
        remaining: file_limit(opts),
        matched_lines: 0,
        matches: 0,
        started: false,
        stopped: None,
        stop_line: 0,
        done: false,
        binary_offset: None,
        bytes_printed: 0,
        start_ns: 0,
        last_match_end: 0,
        keep_summary_after: false,
    };
    let mut sink = Vec::with_capacity(4096);
    if workers == 1 {
        let mut ctx = Ctx::new(0, 0);
        let paint = make_paint("big.log".as_bytes(), opts, color, shape);
        stream_part(
            "big.log".as_bytes(),
            opts,
            &e,
            &mut st,
            &mut sink,
            &mut ctx,
            &paint,
            shape,
            data,
        )?;
    } else {
        for part in &stream_window_par(
            "big.log".as_bytes(),
            opts,
            &e,
            workers,
            &mut st,
            &mut sink,
            HeadingGap::First,
            color,
            shape,
            data,
        )? {
            if !part.is_empty() {
                sink.extend_from_slice(&part[..]);
            }
        }
    }
    if !matches!(shape, Shape::Quiet) {
        if opts.json {
            if st.started {
                json_end_stats(
                    &mut sink,
                    "big.log".as_bytes(),
                    hit_search(st, data.len()),
                    st.matched_lines,
                    st.matches,
                    None,
                    0,
                    0,
                    true,
                );
            }
        } else if matches!(opts.mode, Mode::Count) {
            if st.matched_lines > 0 {
                push_count(
                    &mut sink,
                    "big.log".as_bytes(),
                    count_value_for(opts, st.matched_lines, st.matches),
                    opts,
                    false,
                );
            }
        } else if matches!(opts.mode, Mode::List) && st.matched_lines > 0 {
            push_path(&mut sink, "big.log".as_bytes(), opts, false);
        }
    }
    Ok((st, to_str(&sink)?))
}

pub fn huge_file_run(
    path: &str,
    argv: &[String],
    threads: usize,
) -> Result<(FileHit, String), Failure> {
    let mut opts = parse_argv(argv)?;
    opts.threads = threads;
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let shape = file_shape(&opts);
    let mut carry = Vec::new();
    let load = read_lean(path.as_bytes(), &mut carry, ReadPolicy::default());
    let mut sink = Vec::with_capacity(4096);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let paint = make_paint(path.as_bytes(), &opts, color, file_shape(&opts));
    match load {
        Load::Huge { fd, size } => {
            let hit = search_huge(
                path.as_bytes(),
                &opts,
                &e,
                fd,
                size,
                PathOrigin::Walked,
                &mut carry,
                &mut sink,
                &mut ctx,
                &paint,
                shape,
                SinkMode::Buffer,
            )?;
            Ok((hit, to_str(&sink)?))
        }
        Load::HugeBom { fd, .. } => {
            os::close_quiet(fd);
            Err(NotFound {}.into())
        }
        Load::Binary { .. } | Load::Whole | Load::Failed { .. } => Err(NotFound {}.into()),
    }
}

/// Normalizes `"elapsed":{...}` objects inside JSON streams so byte-for-byte parity tests compare
/// every field (including exact `bytes_printed`, `binary_offset`, and submatches) across runs.
pub fn strip_json_elapsed(s: &str) -> Result<String, Malformed> {
    let needle = "\"elapsed\":{".to_string();
    let mut out = Vec::with_capacity(s.len());
    let mut i: usize = 0;
    while i < s.len() {
        let hit = find_run(s.as_bytes(), i, s.len(), needle.as_bytes());
        if hit >= s.len() {
            out.extend_from_slice(s[i..].as_bytes());
            break;
        }
        out.extend_from_slice(s[i..hit + needle.len()].as_bytes());
        let close = find_byte(s.as_bytes(), hit + needle.len(), s.len(), 125);
        if close >= s.len() {
            out.extend_from_slice(s[hit + needle.len()..].as_bytes());
            break;
        }
        out.push(125);
        i = close + 1;
    }
    to_str(&out)
}

/// Checks that every non-empty line in a `--json` per-file stream parses as JSON, starts with
/// `begin`, and ends with `end` (never a raw count or path tail).
pub fn valid_json_stream(out: &str) -> bool {
    let lines = text::split(out, "\n");
    let mut non_empty: Vec<String> = Vec::new();
    for i in 0..lines.len() {
        if !lines[i].is_empty() {
            non_empty.push(lines[i].clone());
        }
    }
    if non_empty.len() < 3 {
        return false;
    }
    if !non_empty[0].contains("\"type\":\"begin\"") {
        return false;
    }
    if !non_empty[non_empty.len() - 1].contains("\"type\":\"end\"") {
        return false;
    }
    for i in 0..non_empty.len() {
        let ok = (|| -> Result<bool, json::Bad> {
            let _ = json::decode(&non_empty[i])?;
            Ok(true)
        })()
        .unwrap_or(false);
        if !ok {
            return false;
        }
    }
    true
}

#[test]
fn read_lean_at_and_read_lean_step_clear_into_on_load_failed() {
    {
        let tmp_root = os::temp_dir("/tmp", "b2_hgrep_lean_dir").unwrap();
        let _later = Defer(|| {
            let _ = (|| -> Result<bool, sys::IoError> {
                sys::Fs::remove_tree(&tmp_root)?;
                Ok(true)
            })()
            .unwrap_or(false);
        });
        let tmp_dir = os::DirFd::open_dir(&tmp_root).unwrap();

        let mut buf = Vec::new();
        buf.extend_from_slice("stale".as_bytes());
        // Opening "." with O_RDONLY succeeds on Linux, then read() fails with EISDIR.
        let dot_cstr = walker::new_cstr(".".as_bytes());
        let load = read_lean_in_dir(&tmp_dir, &dot_cstr, 0, 1, &mut buf, ReadPolicy::default());
        assert!(matches!(close_load(load), LoadTag::Failed { .. }) && buf.is_empty());
        let mut buf2 = Vec::new();
        buf2.extend_from_slice("stale".as_bytes());
        let load2 = read_lean_step(tmp_root.as_bytes(), &mut buf2, 64, ReadPolicy::default());
        assert!(matches!(close_load(load2), LoadTag::Failed { .. }) && buf2.is_empty());
    };
}

#[test]
fn default_unicode_regex_matches_mixed_utf_8_emails_digits_spaces_and_respects_u() {
    let sample = "café@résumé.fr\nnaïve@über.de\nиван@пример.рф\n太郎@日本.jp\nplain@example.com\nfoo²@bar.io\n".to_string();
    let uni = whole_out(
        &sample,
        &argv_opts(&["-o".to_string(), "\\w+@\\w+\\.\\w+".to_string()]).unwrap(),
    )
    .unwrap();
    assert_eq!(
        uni,
        "a.txt:1:café@résumé.fr\na.txt:2:naïve@über.de\na.txt:3:иван@пример.рф\na.txt:4:太郎@日本.jp\na.txt:5:plain@example.com\n"
    );
    // `(?-u)` restricts `\\w` to ASCII `[A-Za-z0-9_]`.
    let asc = whole_out(
        &sample,
        &argv_opts(&["-o".to_string(), "(?-u)\\w+@\\w+\\.\\w+".to_string()]).unwrap(),
    )
    .unwrap();
    assert_eq!(asc, "a.txt:5:plain@example.com\n");
    // Verify dual ASCII fast-path matcher is built for ASCII-safe Unicode regexes, and omitted for `(?-u)` (already flat).
    match Engine::new(&argv_opts(&["\\w+@\\w+\\.\\w+".to_string()]).unwrap()).unwrap() {
        Engine::Regex {
            matcher,
            ascii_matcher,
            ..
        } => {
            assert!(!matcher.has_fast_wide_class());
            assert!(ascii_matcher.is_some());
        }
        _ => {
            unreachable!();
        }
    }
    match Engine::new(&argv_opts(&["(?-u)\\w+@\\w+\\.\\w+".to_string()]).unwrap()).unwrap() {
        Engine::Regex {
            matcher,
            ascii_matcher,
            ..
        } => {
            assert!(matcher.has_fast_wide_class());
            assert!(ascii_matcher.is_none());
        }
        _ => {
            unreachable!();
        }
    }
    // Unicode \\d and \\s + `(?-u)` variants.
    assert_eq!(
        whole_out(
            "num=٠١٢٣\nnum=42\n",
            &argv_opts(&["-o".to_string(), "\\d+".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:٠١٢٣\na.txt:2:42\n"
    );
    assert_eq!(
        whole_out(
            "num=٠١٢٣\nnum=42\n",
            &argv_opts(&["-o".to_string(), "(?-u)\\d+".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:42\n"
    );
    assert_eq!(
        whole_out(
            "a b\nc　d\ne f\n",
            &argv_opts(&["-c".to_string(), "\\s".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:3\n"
    );
    assert_eq!(
        whole_out(
            "a b\nc　d\ne f\n",
            &argv_opts(&["-c".to_string(), "(?-u)\\s".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1\n"
    );
    // Non-ASCII literal with `-i` (`ſ` matching ASCII `s`) must NOT take the naive ASCII bypass.
    assert_eq!(
        whole_out(
            "status\nplain\n",
            &argv_opts(&["-i".to_string(), "ſ".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:status\n"
    );
    assert_eq!(
        whole_out(
            "status\nplain\n",
            &argv_opts(&["-i".to_string(), "(?u)ſ".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:status\n"
    );
    // Unicode 16.0 scripts match cleanly; unknown properties and `(?-u)\\p{...}` refuse cleanly.
    assert_eq!(
        whole_out(
            "hi αβγ world\nplain\nΣωκράτης!\n",
            &argv_opts(&["-o".to_string(), "\\p{Greek}+".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:αβγ\na.txt:3:Σωκράτης\n"
    );
    let bo1 = argv_opts(&["\\p{NotAProperty}".to_string()]).unwrap();
    let bo2 = argv_opts(&["(?-u)\\p{Lu}".to_string()]).unwrap();
    let bad_prop = (|| -> Result<bool, heme_regex::Refused> {
        let _ = Engine::new(&bo1)?;
        Ok(false)
    })()
    .unwrap_or(true);
    let bad_prop_u = (|| -> Result<bool, heme_regex::Refused> {
        let _ = Engine::new(&bo2)?;
        Ok(false)
    })()
    .unwrap_or(true);
    assert!(bad_prop && bad_prop_u);
}

#[test]
fn unicode_i_folding_long_s_kelvin_greek_sigma_accented_latin_w_boundaries_and_s_smart_case() {
    // Simple CaseFolding.txt C/S matches on literals (`-F -i` and plain `-i`), exact multi-byte `-o` spans.
    assert_eq!(
        whole_out(
            "ſtep\nstep\nSTEP\n",
            &argv_opts(&["-i".to_string(), "-o".to_string(), "s".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:ſ\na.txt:2:s\na.txt:3:S\n"
    );
    assert_eq!(
        whole_out(
            "300K\n300k\n300K\n",
            &argv_opts(&[
                "-F".to_string(),
                "-i".to_string(),
                "-o".to_string(),
                "k".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:K\na.txt:2:k\na.txt:3:K\n"
    );
    assert_eq!(
        whole_out(
            "CAFÉ\ncafé\ncafe\n",
            &argv_opts(&["-i".to_string(), "café".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:CAFÉ\na.txt:2:café\n"
    );
    assert_eq!(
        whole_out(
            "Σ\nσ\nς\nα\n",
            &argv_opts(&["-i".to_string(), "σ".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:Σ\na.txt:2:σ\na.txt:3:ς\n"
    );
    assert_eq!(
        whole_out(
            "ſtatus\nstatus\nother\n",
            &argv_opts(&["-i".to_string(), "status".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:ſtatus\na.txt:2:status\n"
    );
    // Multi-literal `-e` with `-i` over non-ASCII / long-s.
    assert_eq!(
        whole_out(
            "ſafe\nCAFÉ\nnope\n",
            &argv_opts(&[
                "-F".to_string(),
                "-i".to_string(),
                "-e".to_string(),
                "safe".to_string(),
                "-e".to_string(),
                "café".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:ſafe\na.txt:2:CAFÉ\n"
    );
    // Regex `-i` with `s` in leading literal hint still finds `ſ` on mixed UTF-8 lines.
    assert_eq!(
        whole_out(
            "ſtatus9\nstatus1\n",
            &argv_opts(&["-i".to_string(), "status\\d+".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:ſtatus9\na.txt:2:status1\n"
    );
    // Inline `(?-u)` disables `ſ` / `K` folding even with `-i`.
    assert_eq!(
        whole_out(
            "ſ\nS\ns\n",
            &argv_opts(&["-i".to_string(), "(?-u)s".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:S\na.txt:3:s\n"
    );
    // Unicode `-w` word boundaries.
    assert_eq!(
        whole_out(
            "café\ncaf!\n",
            &argv_opts(&["-w".to_string(), "caf".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:caf!\n"
    );
    assert_eq!(
        whole_out(
            "café!\ncaféx\n",
            &argv_opts(&["-w".to_string(), "café".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:café!\n"
    );
    assert_eq!(
        whole_out(
            "fooé\nfoo—\n",
            &argv_opts(&["-F".to_string(), "-w".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:foo—\n"
    );
    assert_eq!(
        whole_out(
            "CAFÉ!\nCAFÉя\n",
            &argv_opts(&["-i".to_string(), "-w".to_string(), "café".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:CAFÉ!\n"
    );
    // Unicode `-S` smart-case (matches `rg`: uppercase `É` and `K` keep sensitive, lowercase `é` and `ſ` fold).
    assert!(
        !argv_opts(&["-S".to_string(), "É".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-S".to_string(), "é".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-S".to_string(), "ſ".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "K".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "\\x{00C9}".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-S".to_string(), "\\x{00E9}".to_string()])
            .unwrap()
            .ignore_case
    );
}

#[test]
fn ascii_skip_folded_long_s_and_kelvin_repeats_still_find_pure_ascii_lines() {
    // `(?i)` closes `ſ` over `s`/`S` and `K` over `k`/`K`, so `ſ{2}` matches `ss`
    // and `K{2}` matches `kk`: the engine must not claim `non_ascii_req` and skip the file.
    assert!(!heme_regex::analyze("\\n").unwrap().required_non_ascii_atom);
    assert!(
        !heme_regex::analyze_options("ſ{2}", true)
            .unwrap()
            .required_non_ascii_atom
    );
    assert!(
        !heme_regex::analyze_options("K{2}", true)
            .unwrap()
            .required_non_ascii_atom
    );
    assert!(
        argv_opts(&["-S".to_string(), "ſ{2}".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "K{2}".to_string()])
            .unwrap()
            .ignore_case
    );
    let e_long_s =
        Engine::new(&argv_opts(&["-i".to_string(), "ſ{2}".to_string()]).unwrap()).unwrap();
    assert!(matches!(
        e_long_s,
        Engine::Regex {
            whole_buf_ok: true,
            non_ascii_req: false,
            ..
        }
    ));
    let e_kelvin =
        Engine::new(&argv_opts(&["-i".to_string(), "K{2}".to_string()]).unwrap()).unwrap();
    assert!(matches!(
        e_kelvin,
        Engine::Regex {
            whole_buf_ok: true,
            non_ascii_req: false,
            ..
        }
    ));
    let e_han = Engine::new(&argv_opts(&["\\p{Han}{2}".to_string()]).unwrap()).unwrap();
    assert!(matches!(
        e_han,
        Engine::Regex {
            whole_buf_ok: true,
            non_ascii_req: true,
            ..
        }
    ));
    assert_eq!(
        whole_out(
            "miss\nplain\n",
            &argv_opts(&["-i".to_string(), "ſ{2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:miss\n"
    );
    assert_eq!(
        whole_out(
            "MISS\nplain\n",
            &argv_opts(&["-i".to_string(), "ſ{2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:MISS\n"
    );
    assert_eq!(
        whole_out(
            "BOOKKEEPER\nplain\n",
            &argv_opts(&["-i".to_string(), "K{2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:BOOKKEEPER\n"
    );
    assert_eq!(
        whole_out(
            "miss\nplain\n",
            &argv_opts(&["(?i)ſ{2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:miss\n"
    );
    assert_eq!(
        whole_out(
            "miss\nplain\n",
            &argv_opts(&["-S".to_string(), "ſ{2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:miss\n"
    );
    assert_eq!(
        whole_out(
            "miss\nplain\n",
            &argv_opts(&["-i".to_string(), "(?:ſ){2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:miss\n"
    );
    assert_eq!(
        whole_out(
            "MISS\nplain\n",
            &argv_opts(&["-i".to_string(), "[ſ]{2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:MISS\n"
    );
    // The skip itself still fires for a genuinely non-ASCII atom at the same repeat count.
    assert_eq!(
        whole_out(
            "plain ascii\n漢字\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "\\p{Han}{2}".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "漢字\n"
    );
}

#[test]
fn std_bytes_is_ascii_matches_byte_by_byte_across_lengths_0_100_and_every_high_byte_position() {
    let mut b = Vec::new();
    assert!(is_ascii(&b[..]));
    for n in 1..80 {
        b.clear();
        for i in 0..n {
            b.push(((i % 95) + 32) as u8);
        }
        assert!(is_ascii(&b[..]));
        let mut dirty = Vec::with_capacity(n);
        for i in 0..n {
            dirty.push(b[i]);
        }
        dirty[0] = 0x80;
        assert!(!is_ascii(&dirty[..]));
        dirty[0] = 65;
        dirty[n - 1] = 0xFF;
        assert!(!is_ascii(&dirty[..]));
        dirty[n - 1] = 65;
        dirty[n / 2] = 0xC3;
        assert!(!is_ascii(&dirty[..]));
    }
}

#[test]
fn zero_alloc_count_block_matches_scan_block_across_c_l_q_v_m_w_i_alt_regex_and_utf_8() {
    let corpus = "fn alpha() {}\nfn beta() {}\nlet x = 1\nCAFÉ fn gamma()\nſtep café@résumé.fr\nstruct Foo\nenum Bar\ntrail no newline".to_string();
    let data = corpus.as_bytes().to_vec();
    let dv = &data[..];
    let queries: Vec<Vec<String>> = vec![
        vec!["fn ".to_string()],
        vec!["-w".to_string(), "fn".to_string()],
        vec!["-i".to_string(), "café".to_string()],
        vec!["-i".to_string(), "s".to_string()],
        vec!["fn [a-z_]+\\(".to_string()],
        vec!["\\w+@\\w+\\.\\w+".to_string()],
        vec!["(?-u)\\w+@\\w+\\.\\w+".to_string()],
        vec!["struct|enum|trait|layer".to_string()],
        vec!["struct|enum".to_string()],
        vec![String::new()],
        vec!["absent_xyz".to_string()],
        vec!["-v".to_string(), "fn ".to_string()],
        vec!["-v".to_string(), "absent_xyz".to_string()],
        vec!["-v".to_string(), "\\w+@\\w+\\.\\w+".to_string()],
        vec![
            "-F".to_string(),
            "-i".to_string(),
            "-e".to_string(),
            "step".to_string(),
            "-e".to_string(),
            "café".to_string(),
        ],
    ];
    let limits: [Option<usize>; 4] = [None, Some(0), Some(1), Some(2)];
    for qi in 0..queries.len() {
        let o = argv_opts(&queries[qi].clone()).unwrap();
        let e = Engine::new(&o).unwrap();
        for li in 0..4 {
            let got = count_block(dv, &o, &e, limits[li]).unwrap();
            let exp = scan_block(dv, &o, &e, limits[li], false)
                .unwrap()
                .lines
                .len();
            assert_eq!(got, exp);
        }
    }
    // Empty input and `-c -o` submatch counting (stays on full span path).
    let empty_o = argv_opts(&["-c".to_string(), "-v".to_string(), "fn".to_string()]).unwrap();
    let empty_buf = "".as_bytes().to_vec();
    let empty_eng = Engine::new(&empty_o).unwrap();
    assert_eq!(
        count_block(&empty_buf[..], &empty_o, &empty_eng, None).unwrap(),
        0
    );
    assert_eq!(
        whole_out(
            "foo foo\nfoo\n",
            &argv_opts(&["-c".to_string(), "-o".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:3\n"
    );
    assert_eq!(
        whole_out(
            "foo foo\nfoo\n",
            &argv_opts(&["-c".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2\n"
    );
    assert_eq!(
        whole_out(
            "foo foo\nfoo\n",
            &argv_opts(&["-l".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt\n"
    );
    assert_eq!(
        whole_out(
            "foo foo\nfoo\n",
            &argv_opts(&["-l".to_string(), "-o".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt\n"
    );
    assert_eq!(
        whole_out(
            "foo foo\nfoo\n",
            &argv_opts(&["-q".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "a\nb\nc\n",
            &argv_opts(&[
                "-c".to_string(),
                "-v".to_string(),
                "-m".to_string(),
                "2".to_string(),
                "a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:2\n"
    );
    // Parallel window parity on `-c`, `-l`, `-q`, `-v -c` for literal, regex, and Unicode email.
    let mut big_txt = Vec::new();
    for i in 0..400 {
        if i % 10 == 0 {
            big_txt.extend_from_slice("fn hit_one() { café@résumé.fr }\n".as_bytes());
        } else if i % 7 == 0 {
            big_txt.extend_from_slice("ſtep struct Item\n".as_bytes());
        } else {
            big_txt.extend_from_slice("plain filler line 12345\n".as_bytes());
        }
    }
    let bv = &big_txt[..];
    let win_cases: Vec<Vec<String>> = vec![
        vec!["-c".to_string(), "fn ".to_string()],
        vec!["-c".to_string(), "fn [a-z_]+\\(".to_string()],
        vec!["-c".to_string(), "\\w+@\\w+\\.\\w+".to_string()],
        vec!["-c".to_string(), "(?-u)\\w+@\\w+\\.\\w+".to_string()],
        vec!["-c".to_string(), "-i".to_string(), "step".to_string()],
        vec!["-c".to_string(), "-v".to_string(), "fn ".to_string()],
        vec!["-l".to_string(), "\\w+@\\w+\\.\\w+".to_string()],
        vec!["-q".to_string(), "-i".to_string(), "step".to_string()],
    ];
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        for ci in 0..win_cases.len() {
            let wo = argv_opts(&win_cases[ci].clone()).unwrap();
            let (s1, o1) = window_out_for(bv, &wo, false, 1).unwrap();
            let (s4, o4) = window_out_for(bv, &wo, false, 4).unwrap();
            assert!(s4.matched_lines == s1.matched_lines && o4 == o1);
        }
    };
}

#[test]
fn multi_needle_i_unicode_fold_preserves_exact_overlapping_spans_and_scales_linearly() {
    // 1. Overlapping multi-needle UTF-8 case folding: long s (`ſ` = U+017F, 2B), Kelvin (`K` = U+212A, 3B),
    //    accented Latin (`CAFÉ`/`café`), tie-breaking to leftmost-first (matching rg), `-o`, `-w`, and `-c`.
    let sample = "ſtep ſtop Kelvin K CAFÉ cafés ſ\nplain line\nSTep kELVIN café\n".to_string();
    let o_spans = argv_opts(&[
        "-i".to_string(),
        "-o".to_string(),
        "-e".to_string(),
        "cafés".to_string(),
        "-e".to_string(),
        "café".to_string(),
        "-e".to_string(),
        "kelvin".to_string(),
        "-e".to_string(),
        "k".to_string(),
        "-e".to_string(),
        "step".to_string(),
        "-e".to_string(),
        "st".to_string(),
        "-e".to_string(),
        "s".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out(&sample, &o_spans).unwrap(),
        "a.txt:1:ſtep\na.txt:1:ſt\na.txt:1:Kelvin\na.txt:1:K\na.txt:1:CAFÉ\na.txt:1:cafés\na.txt:1:ſ\na.txt:3:STep\na.txt:3:kELVIN\na.txt:3:café\n"
    );
    // Earlier shorter pattern wins at equal start offset (leftmost-first).
    let o_short = argv_opts(&[
        "-i".to_string(),
        "-o".to_string(),
        "-e".to_string(),
        "s".to_string(),
        "-e".to_string(),
        "st".to_string(),
        "-e".to_string(),
        "step".to_string(),
        "-e".to_string(),
        "k".to_string(),
        "-e".to_string(),
        "kelvin".to_string(),
        "-e".to_string(),
        "café".to_string(),
        "-e".to_string(),
        "cafés".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("ſtep Kelvin cafés\n", &o_short).unwrap(),
        "a.txt:1:ſ\na.txt:1:K\na.txt:1:café\na.txt:1:s\n"
    );
    // Word-boundary `-w` + `-i` + `-o` skips partial prefixes (picks whole `K` and `ſ`, rejects `ſt` inside `ſtop`).
    let o_word = argv_opts(&[
        "-i".to_string(),
        "-w".to_string(),
        "-o".to_string(),
        "-e".to_string(),
        "s".to_string(),
        "-e".to_string(),
        "st".to_string(),
        "-e".to_string(),
        "step".to_string(),
        "-e".to_string(),
        "k".to_string(),
        "-e".to_string(),
        "café".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out(&sample, &o_word).unwrap(),
        "a.txt:1:ſtep\na.txt:1:K\na.txt:1:CAFÉ\na.txt:1:ſ\na.txt:3:STep\na.txt:3:café\n"
    );
    // `count_block` matches `scan_block` with and without `-w` and `-m`.
    let dv = text(&sample);
    let e_spans = Engine::new(&o_spans).unwrap();
    assert_eq!(count_block(&dv[..], &o_spans, &e_spans, None).unwrap(), 2);
    assert_eq!(
        count_block(&dv[..], &o_spans, &e_spans, Some(1)).unwrap(),
        1
    );
    let o_word_nomatch = argv_opts(&[
        "-i".to_string(),
        "-w".to_string(),
        "-e".to_string(),
        "st".to_string(),
        "-e".to_string(),
        "kel".to_string(),
    ])
    .unwrap();
    let e_wnm = Engine::new(&o_word_nomatch).unwrap();
    assert_eq!(
        count_block(&dv[..], &o_word_nomatch, &e_wnm, None).unwrap(),
        0
    );
    // 2. Linear-time scaling on anchorless multi-needle `-i` UTF-8 (`ss` hits every line; `kkkkkk`
    //    never hits). Quadratic `next_uni_fold_any` scales ~64x for 8x input (300 -> 2400 lines);
    //    cached per-needle scanning scales ~8x.
    let mut small_b = Vec::with_capacity(12000);
    small_b.extend_from_slice("café header\n".as_bytes());
    for _i in 0..300 {
        small_b.extend_from_slice("row ſs alpha beta gamma delta 012345\n".as_bytes());
    }
    let mut big_b = Vec::with_capacity(96000);
    big_b.extend_from_slice("café header\n".as_bytes());
    for _i in 0..2400 {
        big_b.extend_from_slice("row ſs alpha beta gamma delta 012345\n".as_bytes());
    }
    let q_opts = argv_opts(&[
        "-i".to_string(),
        "-e".to_string(),
        "ss".to_string(),
        "-e".to_string(),
        "kkkkkk".to_string(),
        "-e".to_string(),
        "ſkſkſk".to_string(),
    ])
    .unwrap();
    let q_eng = Engine::new(&q_opts).unwrap();
    let sv = &small_b[..];
    let bv = &big_b[..];
    // The best of five runs, since anything else on the machine only adds time.
    let time = |text: &[u8], lines: usize| {
        let once = |_| {
            let t0 = perf::now_ns();
            let counted = count_block(text, &q_opts, &q_eng, None).unwrap();
            let scanned = scan_block(text, &q_opts, &q_eng, None, true).unwrap();
            let dt = perf::now_ns() - t0;
            assert!(counted == lines && scanned.lines.len() == lines);
            dt
        };
        (0..5).map(once).min().unwrap()
    };
    let dt_small = time(sv, 300);
    let dt_big = time(bv, 2400);
    // Floor denominator at 100us to avoid tiny-timer jitter; 8x input must stay well under 28x.
    let base_ns: usize = if dt_small > 100000 { dt_small } else { 100000 };
    assert!(dt_big < base_ns * 28);
}

#[test]
fn altplan_pairset_covers_mixed_case_8_way_crypto_no_range_pairs_folded_pairs_and_8_set8_fallback()
{
    let none: Option<usize> = None;
    // 1. Two-stage exact (has_fast && has_pair): 8-way mixed-case crypto alt (>5 bytes in every column).
    let crypto: Vec<Vec<u8>> = vec![
        text("HalfConn"),
        text("ChaCha"),
        text("Poly1305"),
        text("X25519"),
        text("Ed25519"),
        text("Sha256"),
        text("Hkdf"),
        text("AesGcm"),
    ];
    let pc = AltPlan::build(&crypto, false);
    assert!(pc.set_range.is_none());
    match pc.pair_set {
        Some(ps) => {
            assert!(ps.has_fast && ps.has_pair && ps.n_set <= 6);
        }
        None => {
            unreachable!();
        }
    }
    let mut hay = Vec::with_capacity(2400);
    // Flood with Stage-1 false positives ("Axxf", "Bxx2", "OxxC") plus real hits across 256B blocks.
    for _i in 0..160 {
        hay.extend_from_slice("Option Vec Axxf Bxx2 ".as_bytes());
    }
    hay.extend_from_slice("\nuse Ed25519 and Hkdf\n".as_bytes());
    for _i in 0..90 {
        hay.extend_from_slice("Result Some None ".as_bytes());
    }
    hay.extend_from_slice("\ntail X25519 Sha256".as_bytes());
    let sc = scan_alternation_plan(
        &hay[..],
        &pc,
        MatchFlags {
            fold: false,
            word: true,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        none,
    );
    assert!(
        sc.lines.len() == 2 && sc.lines[0].matches.len() == 2 && sc.lines[1].matches.len() == 2
    );
    assert_eq!(
        count_alternation_plan(
            &hay[..],
            &pc,
            MatchFlags {
                fold: false,
                word: true,
                spans: false,
                pike_spans: false,
                crlf: false,
                ascii_fold: false,
                anchor_hit: usize::MAX
            },
            none
        ),
        2
    );
    // 2. Folded PairSet (has_pair && !has_fast) under -i.
    let pcf = AltPlan::build(&crypto, true);
    assert!(pcf.pair_set.is_some());
    let mut fhay = Vec::with_capacity(1200);
    for _i in 0..80 {
        fhay.extend_from_slice("plain ascii padding ".as_bytes());
    }
    fhay.extend_from_slice("\nhalfconn and chacha\n".as_bytes());
    let scf = scan_alternation_plan(
        &fhay[..],
        &pcf,
        MatchFlags {
            fold: true,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        none,
    );
    assert!(scf.lines.len() == 1 && scf.lines[0].matches.len() == 2);
    // 3. No-range mixed symbols + case (>32 span in every column) still gets PairSet.
    let mix = AltPlan::build(
        &[
            text("0!"),
            text("1~"),
            text("A0"),
            text("B~"),
            text("~A"),
            text("!z"),
        ],
        false,
    );
    match mix.pair_set {
        Some(ps) => {
            assert!(!ps.has_fast && ps.has_pair);
        }
        None => {
            unreachable!();
        }
    }
    let mut mhay = Vec::with_capacity(900);
    for _i in 0..100 {
        mhay.extend_from_slice("0a 1b Aa ".as_bytes());
    }
    mhay.extend_from_slice("\nhit ~A end\n".as_bytes());
    assert_eq!(
        scan_alternation_plan(
            &mhay[..],
            &mix,
            MatchFlags {
                fold: false,
                word: false,
                spans: false,
                pike_spans: false,
                crlf: false,
                ascii_fold: false,
                anchor_hit: usize::MAX
            },
            none
        )
        .lines
        .len(),
        1
    );
    // 4. data_has_ascii_fold_twin skips unrelated UTF-8 (→, é) and catches ſ (U+017F) / K (U+212A).
    let plain = text("plain ascii");
    let utf8_ok = text("café → dash — ok");
    let long_s: Vec<u8> = vec![0xC5, 0xBF];
    let kelvin: Vec<u8> = vec![0x61, 0xE2, 0x84, 0xAA, 0x62];
    assert!(!data_has_ascii_fold_twin(&plain[..]));
    assert!(!data_has_ascii_fold_twin(&utf8_ok[..]));
    assert!(data_has_ascii_fold_twin(&long_s[..]));
    assert!(data_has_ascii_fold_twin(&kelvin[..]));
}

pub fn wants_par_argv(argv: &[String]) -> Result<bool, Failure> {
    let o = parse_argv(argv)?;
    Ok(engine_wants_par(&o, &Engine::new(&o)?))
}

#[test]
fn engine_wants_par_skips_fast_simd_literals_alternations_and_fans_out_complex_regexes() {
    assert!(!wants_par_argv(&["status:500".to_string()]).unwrap());
    assert!(
        !wants_par_argv(
            &["HalfConn|ChaCha|Poly1305|X25519|Ed25519|Sha256|Hkdf|AesGcm".to_string()]
        )
        .unwrap()
    );
    assert!(!wants_par_argv(&["status:5[0-9]{2}".to_string()]).unwrap());
    assert!(wants_par_argv(&["--json".to_string(), "status:500".to_string()]).unwrap());
    assert!(wants_par_argv(&["-v".to_string(), "status:500".to_string()]).unwrap());
    assert!(
        wants_par_argv(&[
            "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}".to_string()
        ])
        .unwrap()
    );
    assert!(!wants_par_argv(&["caf\\w+".to_string()]).unwrap());
    assert!(!wants_par_argv(&["-o".to_string(), "caf\\w+".to_string()]).unwrap());
    assert!(wants_par_argv(&["-o".to_string(), "[0-9]{4,}".to_string()]).unwrap());
}

#[test]
fn leading_i_hoisting_preserves_case_semantics_fold_twins_and_engine_wants_par() {
    let none: Option<usize> = None;
    assert!(!wants_par_argv(&["(?i)caf\\w+".to_string()]).unwrap());
    assert!(
        !wants_par_argv(&[
            "-i".to_string(),
            "HalfConn|ChaCha|Poly1305|X25519|Ed25519|Sha256|Hkdf|AesGcm".to_string()
        ])
        .unwrap()
    );
    assert!(!wants_par_argv(&["-i".to_string(), "status".to_string()]).unwrap());
    let o1 = argv_opts(&["(?i)caf\\w+".to_string()]).unwrap();
    let d1 = text("plain\nCAFÉ\ncafé_nord\n");
    let s1 = scan_block(&d1[..], &o1, &Engine::new(&o1).unwrap(), none, false).unwrap();
    assert_eq!(s1.lines.len(), 2);
    let o2 = argv_opts(&["(?i)foo(?-i)bar".to_string()]).unwrap();
    let d2 = text("FOObar\nFOOBAR\n");
    let s2 = scan_block(&d2[..], &o2, &Engine::new(&o2).unwrap(), none, false).unwrap();
    assert!(s2.lines.len() == 1 && s2.lines[0].number == 1);
    let o3 = argv_opts(&["(?i)status[0-9]+".to_string()]).unwrap();
    let d3 = text("ſTATUS500\n");
    let s3 = scan_block(&d3[..], &o3, &Engine::new(&o3).unwrap(), none, false).unwrap();
    assert_eq!(s3.lines.len(), 1);
    let o4 = argv_opts(&["(?i)foo|bar".to_string()]).unwrap();
    let d4 = text("FOO\nbAr\n");
    let s4 = scan_block(&d4[..], &o4, &Engine::new(&o4).unwrap(), none, false).unwrap();
    assert_eq!(s4.lines.len(), 2);
}

#[test]
fn p1_5c_alt_at_enforces_unicode_word_boundaries_for_4_way_alternations() {
    assert_eq!(
        whole_out(
            "café\ncaf!\nécaf\n—caf\n",
            &argv_opts(&["-w".to_string(), "caf|tea|milk|oat".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:caf!\na.txt:4:—caf\n"
    );
    assert_eq!(
        whole_out(
            "CAFÉ\nCAF!\nÉCAF\n—CAF\n",
            &argv_opts(&["-iw".to_string(), "caf|tea|milk|oat".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:CAF!\na.txt:4:—CAF\n"
    );
    assert_eq!(
        whole_out(
            "fooé\nfoo_\nfoo—\n",
            &argv_opts(&["-w".to_string(), "foo|foobar|baz|qux|quux".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:3:foo—\n"
    );
}

#[test]
fn ctx_fixed_ring_buffer_bounds_slots_to_before_1_and_reuses_storage_across_files() {
    let mut ctx = Ctx::new(2, 1);
    let paint = t_paint("f.txt", ":", false, false, false, true, true);
    let mut out = Vec::new();
    let line_b = text("plain\n");
    let hit_b = text("MATCH\n");
    ctx.begin_file();
    for i in 1..201 {
        let is_hit = i == 50 || i == 150;
        let subs = if is_hit {
            vec![Submatch { start: 0, end: 5 }]
        } else {
            Vec::new()
        };
        ctx.push_with(
            &mut out,
            &paint,
            &t_empty_engine(),
            i,
            (i - 1) * 6,
            if is_hit { &hit_b[..] } else { &line_b[..] },
            is_hit,
            &subs,
        )
        .unwrap();
    }
    ctx.finish_with(&mut out, &paint, &t_empty_engine())
        .unwrap();
    assert_eq!(ctx.ring.len(), 3);
    assert!(ctx.count == 0 && ctx.match_in_ring == 0);
    let rendered = to_str(&out).unwrap();
    assert!(rendered.contains("f.txt-48-plain\nf.txt-49-plain\nf.txt:50:MATCH\nf.txt-51-plain\n--\nf.txt-148-plain\nf.txt-149-plain\nf.txt:150:MATCH\nf.txt-151-plain\n"));
    ctx.begin_file();
    assert!(ctx.ring.len() == 3 && ctx.count == 0);
}

#[test]
fn non_ascii_i_literal_simd_anchor_matches_exact_unicode_simple_case_folding() {
    // 1. Every CaseFolding.txt C/S entry in regex.ucd agrees with fold_u32.
    let folds = heme_regex::simple_folds();
    for i in 0..folds.len() {
        let f = folds[i];
        assert_eq!(fold_u32(f.plain as u32) as usize, f.folded);
    }
    // 2. Exact fixed-width single-bit-masked anchor (`café`) picks non-ASCII byte and matches all cases.
    let cafe_b = text("café");
    let fn_opt: Option<FoldNeedle> = build_fold_needle(&cafe_b[..]);
    assert!(fn_opt.is_some());
    if let Some(fn_cafe) = &fn_opt {
        assert!(fn_cafe.has_anchor && fn_cafe.anchor_b0 >= 128 && fn_cafe.exact_val.len() == 5);
    }
    assert_eq!(
        whole_out(
            "CAFÉ\ncafé\nCafÉ\ncafe\nrésumé\n",
            &argv_opts(&["-F".to_string(), "-i".to_string(), "café".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:CAFÉ\na.txt:2:café\na.txt:3:CafÉ\n"
    );
    assert_eq!(
        whole_out(
            "cafécafÉ\n",
            &argv_opts(&[
                "-F".to_string(),
                "-i".to_string(),
                "-o".to_string(),
                "café".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:café\na.txt:1:cafÉ\n"
    );
    assert_eq!(
        whole_out(
            "xCAFÉ CAFÉ!\n",
            &argv_opts(&[
                "-F".to_string(),
                "-i".to_string(),
                "-w".to_string(),
                "-o".to_string(),
                "café".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:CAFÉ\n"
    );
    let mut big_uni = Vec::with_capacity(420);
    for _i in 0..45 {
        big_uni.extend_from_slice("résumé ".as_bytes());
    }
    big_uni.extend_from_slice("CafÉ\n".as_bytes());
    assert_eq!(
        whole_out(
            &to_str(&big_uni).unwrap(),
            &argv_opts(&[
                "-F".to_string(),
                "-i".to_string(),
                "-o".to_string(),
                "café".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:CafÉ\n"
    );
    // 3. Tricky variable-width / 3-way simple case fold classes match ripgrep 15.2.0 exactly.
    assert_eq!(
        whole_out(
            "ß\nẞ\nss\nSS\n",
            &argv_opts(&["-F".to_string(), "-i".to_string(), "ß".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:ß\na.txt:2:ẞ\n"
    );
    assert_eq!(
        whole_out(
            "İ\ni\nI\nı\n",
            &argv_opts(&["-F".to_string(), "-i".to_string(), "İ".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:İ\n"
    );
    assert_eq!(
        whole_out(
            "μ\nΜ\nµ\nm\n",
            &argv_opts(&["-F".to_string(), "-i".to_string(), "μ".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:μ\na.txt:2:Μ\na.txt:3:µ\n"
    );
    assert_eq!(
        whole_out(
            "σ\nς\nΣ\ns\n",
            &argv_opts(&["-F".to_string(), "-i".to_string(), "σ".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:σ\na.txt:2:ς\na.txt:3:Σ\n"
    );
    assert_eq!(
        whole_out(
            "å\nÅ\nÅ\na\n",
            &argv_opts(&["-F".to_string(), "-i".to_string(), "å".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:å\na.txt:2:Å\na.txt:3:Å\n"
    );
    assert_eq!(
        whole_out(
            "ω\nΩ\nΩ\nw\n",
            &argv_opts(&["-F".to_string(), "-i".to_string(), "ω".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:ω\na.txt:2:Ω\na.txt:3:Ω\n"
    );
    assert_eq!(
        whole_out(
            "RÉSUMÉ\nréſumé\nresume\n",
            &argv_opts(&["-F".to_string(), "-i".to_string(), "résumé".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:RÉSUMÉ\na.txt:2:réſumé\n"
    );
    assert_eq!(
        whole_out(
            "skafé\nſKafÉ\nſkafe\n",
            &argv_opts(&["-F".to_string(), "-i".to_string(), "skafé".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:skafé\na.txt:2:ſKafÉ\n"
    );
    // 4. Multi-column varying scalar (`я` = D1 8F, `Я` = D0 AF) must NEVER match cross-product D0 8F or D1 AF.
    let cross: Vec<u8> = vec![0xD0, 0x8F, 10, 0xD1, 0xAF, 10, 0xD0, 0xAF, 10];
    let o_ya = argv_opts(&["-F".to_string(), "-i".to_string(), "я".to_string()]).unwrap();
    let e_ya = Engine::new(&o_ya).unwrap();
    assert_eq!(count_block(&cross[..], &o_ya, &e_ya, None).unwrap(), 1);
    let _ = cross.len();
}

#[test]
fn parenthesized_alternation_prefix_hints_accelerate_foo_bar_0_9_2_5_soundly() {
    assert_eq!(
        literal_hints("(foo|bar)[0-9]{2,5}").unwrap(),
        vec!["foo".to_string(), "bar".to_string()]
    );
    assert_eq!(
        literal_hints("(?:foo|bar|baz)\\d+").unwrap(),
        vec!["foo".to_string(), "bar".to_string(), "baz".to_string()]
    );
    assert_eq!(
        literal_hints("^(foo|bar)x").unwrap(),
        vec!["foox".to_string(), "barx".to_string()]
    );
    assert_eq!(
        literal_hints("(foo|bar[a|b])[0-9]+").unwrap(),
        vec!["foo".to_string(), "bar".to_string()]
    );
    assert_eq!(literal_hints("(foo|bar)?[0-9]+").unwrap().len(), 0);
    assert_eq!(literal_hints("(foo|bar)*[0-9]+").unwrap().len(), 0);
    assert_eq!(literal_hints("(foo|bar){0,3}[0-9]+").unwrap().len(), 0);
    assert!(heme_regex::analyze("(foo|bar){,3}[0-9]+").is_err());
    assert_eq!(literal_hints("(|foo)[0-9]+").unwrap().len(), 0);
    assert_eq!(literal_hints("(?i:foo|bar)[0-9]+").unwrap().len(), 0);
    assert_eq!(
        literal_hints("(^foo|bar)[0-9]+").unwrap(),
        vec!["foo".to_string(), "bar".to_string()]
    );
    let sample = "no hit foo1\nprefix foo42 end\nbar99999\nqux12\nbaz77\n".to_string();
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&["-o".to_string(), "(foo|bar)[0-9]{2,5}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:foo42\na.txt:3:bar99999\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&["-c".to_string(), "(foo|bar)[0-9]{2,5}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2\n"
    );
    // 4-branch & 6-branch parenthesized alternations cover cached find_lit and AltPlan hint_plan paths.
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&["-o".to_string(), "(foo|bar|baz|qux)[0-9]{2,5}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:foo42\na.txt:3:bar99999\na.txt:4:qux12\na.txt:5:baz77\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&[
                "-o".to_string(),
                "(foo|bar|baz|qux|zap|wob)[0-9]{2,5}".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:2:foo42\na.txt:3:bar99999\na.txt:4:qux12\na.txt:5:baz77\n"
    );
    assert_eq!(
        whole_out(
            "xxx foo99\nfoo99\nbar88\n",
            &argv_opts(&["^(foo|bar)[0-9]{2}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:foo99\na.txt:3:bar88\n"
    );
    // Mixed-anchor `(^foo|bar)[0-9]+` keeps FullLine slicing so mid-line `foo` never falsely triggers `^`.
    assert_eq!(
        whole_out(
            "foo42\nxxx foo42\nxxx bar99\nxxx foo42 bar7\n",
            &argv_opts(&["-o".to_string(), "(^foo|bar)[0-9]+".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo42\na.txt:3:bar99\na.txt:4:bar7\n"
    );
    assert_eq!(
        whole_out(
            "foo\nxxx foo\nxxx bar\n",
            &argv_opts(&["-o".to_string(), "^foo|bar".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo\na.txt:3:bar\n"
    );
}

#[test]
fn smart_case_disables_folding_for_uppercase_properties_p_lu_p_lt_p_lu_via_regex_analyze() {
    assert!(
        !argv_opts(&["-S".to_string(), "[\\p{Lu}]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "[\\p{Lt}]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "[\\P{Lu}]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "[]\\p{Lu}]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "[^]\\p{Lu}]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "foo[\\p{Lu}]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "foo\\p{Lu}".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-S".to_string(), "[\\p{Ll}]".to_string()])
            .unwrap()
            .ignore_case
    );
    // POSIX bracket classes and `\\p{Uppercase}` compile and feed smart-case accurately.
    assert!(
        !argv_opts(&["-S".to_string(), "[\\p{Uppercase}]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "[[:upper:]]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-S".to_string(), "[[:lower:]]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert_eq!(
        whole_out(
            "abc\nABC\né\nÉ\n",
            &argv_opts(&["-S".to_string(), "[\\p{Uppercase}]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:ABC\na.txt:4:É\n"
    );
    assert_eq!(
        whole_out(
            "abc\nABC\n",
            &argv_opts(&["-S".to_string(), "[[:upper:]]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:ABC\n"
    );
    assert_eq!(
        whole_out(
            "abc\nABC\n",
            &argv_opts(&["-s".to_string(), "[[:lower:]]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:abc\n"
    );
    assert_eq!(
        whole_out(
            "abc\nABC\n",
            &argv_opts(&["-S".to_string(), "[[:lower:]]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:abc\na.txt:2:ABC\n"
    );
    let bad_px = argv_opts(&["[[:bogus:]]".to_string()]).unwrap();
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&bad_px)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    // End-to-end match proof: -S '[\p{Lu}]' matches "ABC"/"É" and does NOT match "abc"/"é".
    let sample = "abc\nABC\né\nÉ\n".to_string();
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&["-S".to_string(), "[\\p{Lu}]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:ABC\na.txt:4:É\n"
    );
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&["-S".to_string(), "[\\p{Lu}]".to_string()]).unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "ABC\n",
            &argv_opts(&["-S".to_string(), "[\\p{Lu}]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:ABC\n"
    );
    assert_eq!(
        whole_out(
            &sample,
            &argv_opts(&["-S".to_string(), "-c".to_string(), "[\\p{Lu}]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2\n"
    );
    assert_eq!(
        whole_out(
            "fooA\nFOOA\nfooa\nFOOa\n",
            &argv_opts(&["-S".to_string(), "foo\\p{Lu}".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:fooA\n"
    );
}

#[test]
fn smart_case_matches_rg_16_0_0_on_inline_i_uppercase_literals() {
    assert!(
        !argv_opts(&["-S".to_string(), "(?i:FOO)bar".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-S".to_string(), "(?i)[\\p{Lu}]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "(?i:foo)Bar".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "(?i:a(?-i:B))".to_string()])
            .unwrap()
            .ignore_case
    );
    assert_eq!(
        whole_out(
            "foobar\nFOObar\nFOOBAR\nfooBAR\n",
            &argv_opts(&["-S".to_string(), "(?i:FOO)bar".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foobar\na.txt:2:FOObar\n"
    );
    assert_eq!(
        whole_out(
            "fooBar\nFOOBar\nfoobar\n",
            &argv_opts(&["-S".to_string(), "(?i:foo)Bar".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:fooBar\na.txt:2:FOOBar\n"
    );
}

#[test]
fn ast_lead_literals_avoids_false_tail_slice_hits_on_b_b_and_supports_anchored_groups_multi_e() {
    assert_eq!(
        literal_hints("\\bcafé\\b").unwrap(),
        vec!["café".to_string()]
    );
    assert_eq!(
        whole_out(
            "xcafé\ncafé\nxx café!\ncaféx\n",
            &argv_opts(&["\\bcafé\\b".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:café\na.txt:3:xx café!\n"
    );
    assert_eq!(
        whole_out(
            "xcafé café\n",
            &argv_opts(&["-o".to_string(), "\\bcafé\\b".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:café\n"
    );
    assert_eq!(
        whole_out(
            "xcafé\ncafé\n",
            &argv_opts(&["-c".to_string(), "\\bcafé\\b".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1\n"
    );
    assert_eq!(
        whole_out("foo\nxfoo\n", &argv_opts(&["\\Bfoo".to_string()]).unwrap()).unwrap(),
        "a.txt:2:xfoo\n"
    );
    assert_eq!(
        whole_out("xfoo\nfoo\n", &argv_opts(&["(^foo)".to_string()]).unwrap()).unwrap(),
        "a.txt:2:foo\n"
    );
    assert_eq!(
        whole_out(
            "foo1\nbarz\nbaz9\n",
            &argv_opts(&[
                "-e".to_string(),
                "foo[0-9]+".to_string(),
                "-e".to_string(),
                "bar[a-z]+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:foo1\na.txt:2:barz\n"
    );
    // Literal alternation with branches > 64 bytes must never truncate to the 64-byte hint cap.
    let long_a =
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa1".to_string();
    let long_b =
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa2".to_string();
    let long_x =
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa3".to_string();
    assert_eq!(
        whole_out(
            &format!("{long_x}\n{long_a}\n"),
            &argv_opts(&[format!("{long_a}|{long_b}")]).unwrap()
        )
        .unwrap(),
        format!("a.txt:2:{long_a}\n")
    );
}

// ---------------------------------------------------------------------------
// Parity regressions (ripgrep 15.2.0 drop-in blockers, silent wrong answers,
// streaming -q/-l/-m1, flags, headings, replacements)
// ---------------------------------------------------------------------------
pub fn usage_msg(argv: &[String]) -> String {
    match (|| -> Result<String, Fault> {
        let _ = parse_argv(argv)?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg,
        Err(Fault::Help) => "<help>".to_string(),
        Err(Fault::Version) => "<version>".to_string(),
        Err(Fault::TypeList) => "<type-list>".to_string(),
    }
}

#[test]
fn q_with_error_and_match_returns_exit_code_0_matching_rg_15_2_0() {
    assert_eq!(
        exit_code_for(RunResult {
            matched: true,
            had_error: true,
            quiet: true
        }),
        0
    );
    assert_eq!(
        exit_code_for(RunResult {
            matched: false,
            had_error: true,
            quiet: true
        }),
        2
    );
    assert_eq!(
        exit_code_for(RunResult {
            matched: false,
            had_error: false,
            quiet: true
        }),
        1
    );
    assert_eq!(
        exit_code_for(RunResult {
            matched: true,
            had_error: true,
            quiet: false
        }),
        2
    );
    assert_eq!(
        exit_code_for(RunResult {
            matched: true,
            had_error: false,
            quiet: false
        }),
        0
    );
}

pub fn t_make_dir_link(target: &str, link: &str) -> Result<(), sys::IoError> {
    test::make_dir_link(link, target)?;
    Ok(())
}

pub fn t_try_make_file_link(target: &str, link: &str) -> Result<bool, sys::IoError> {
    test::try_make_file_link(link, target)
}

#[test]
fn regression_lazy_dfa_presence_keeps_exact_pikevm_lazy_spans_and_w_r() {
    let sample_v = "aa123bb456cc789\nno digits here\n".as_bytes().to_vec();
    let sample = &sample_v[..];
    let o_line = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "[a-z]+.*?[0-9]{3}".to_string(),
    ])
    .unwrap();
    let e_line = Engine::new(&o_line).unwrap();
    assert!(matches!(e_line, Engine::Regex { has_lazy: true, .. }));
    assert_eq!(count_block(sample, &o_line, &e_line, None).unwrap(), 1);
    let o_only = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-o".to_string(),
        "[a-z]+.*?[0-9]{3}".to_string(),
    ])
    .unwrap();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let _ = search_slice(
        "x".as_bytes(),
        &o_only,
        &Engine::new(&o_only).unwrap(),
        false,
        sample,
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &make_paint("x".as_bytes(), &o_only, false, Shape::Plain),
        Shape::Plain,
    )
    .unwrap();
    assert_eq!(to_str(&sink).unwrap(), "aa123\nbb456\ncc789\n");
    let o_rep = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-r".to_string(),
        "[$0]".to_string(),
        "[a-z]+.*?[0-9]{3}".to_string(),
    ])
    .unwrap();
    sink.clear();
    let _ = search_slice(
        "x".as_bytes(),
        &o_rep,
        &Engine::new(&o_rep).unwrap(),
        false,
        sample,
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &make_paint("x".as_bytes(), &o_rep, false, Shape::Plain),
        Shape::Plain,
    )
    .unwrap();
    assert_eq!(to_str(&sink).unwrap(), "[aa123][bb456][cc789]\n");
    let abc_v = "abc\n".as_bytes().to_vec();
    let o_ungr = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-o".to_string(),
        "(?U)[a-z]+".to_string(),
    ])
    .unwrap();
    sink.clear();
    let _ = search_slice(
        "x".as_bytes(),
        &o_ungr,
        &Engine::new(&o_ungr).unwrap(),
        false,
        &abc_v[..],
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &make_paint("x".as_bytes(), &o_ungr, false, Shape::Plain),
        Shape::Plain,
    )
    .unwrap();
    assert_eq!(to_str(&sink).unwrap(), "a\nb\nc\n");
}

#[test]
fn regression_parenthesized_128_way_alternation_and_unicode_i_literal_fold() {
    let mut pat_b = Vec::new();
    pat_b.push(b'(');
    for i in 0..128 {
        if i > 0 {
            pat_b.push(b'|');
        }
        pat_b.extend_from_slice("tok_".as_bytes());
        push_u64(&mut pat_b, i);
        pat_b.extend_from_slice("_end".as_bytes());
    }
    pat_b.push(b')');
    let pat = to_str(&pat_b).unwrap();
    let o128 = argv_opts(&["-I".to_string(), "-N".to_string(), pat]).unwrap();
    let e128 = Engine::new(&o128).unwrap();
    assert!(matches!(e128, Engine::Literals { .. }));
    let hay_v = "miss\nhit tok_127_end here\ntok_0_end\n"
        .as_bytes()
        .to_vec();
    assert_eq!(count_block(&hay_v[..], &o128, &e128, None).unwrap(), 2);
    // Non-ASCII case-folded literals including width-changing ß/ẞ/ſ and Greek ϑ/µ/ς.
    let uhay_v = "CAFÉ\nSTRAẞE\nſtraße\nΑΘΉΝΑ\nΜΌΣΧΑ\nαϑήνα\nµόσχα\nmiss\n"
        .as_bytes()
        .to_vec();
    let uhay = &uhay_v[..];
    let ou1 = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-i".to_string(),
        "café|straße".to_string(),
    ])
    .unwrap();
    let eu1 = Engine::new(&ou1).unwrap();
    assert!(matches!(eu1, Engine::Literals { .. }));
    assert_eq!(count_block(uhay, &ou1, &eu1, None).unwrap(), 3);
    let ou2 = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-i".to_string(),
        "(?:αθήνα|μόσχα)".to_string(),
    ])
    .unwrap();
    let eu2 = Engine::new(&ou2).unwrap();
    assert!(matches!(eu2, Engine::Literals { .. }));
    assert_eq!(count_block(uhay, &ou2, &eu2, None).unwrap(), 4);
    // Leftmost-first tie-break on overlapping Unicode-folded needles.
    let cafeau_v = "CAFÉAU\n".as_bytes().to_vec();
    let ou3 = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-i".to_string(),
        "-o".to_string(),
        "café|caféau".to_string(),
    ])
    .unwrap();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let _ = search_slice(
        "x".as_bytes(),
        &ou3,
        &Engine::new(&ou3).unwrap(),
        false,
        &cafeau_v[..],
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &make_paint("x".as_bytes(), &ou3, false, Shape::Plain),
        Shape::Plain,
    )
    .unwrap();
    assert_eq!(to_str(&sink).unwrap(), "CAFÉ\n");
    // Common-letter 32-way alternation exercises FatTeddy cleanly.
    let mut cpat = Vec::new();
    let alpha_v = "abcdefghiklmnoprstuv".as_bytes().to_vec();
    let alpha = &alpha_v[..];
    for i in 0..32 {
        if i > 0 {
            cpat.push(b'|');
        }
        for j in 0..6 {
            cpat.push(alpha[(i * 7 + j * 11 + 3) % alpha.len()]);
        }
    }
    let oc = argv_opts(&["-I".to_string(), "-N".to_string(), to_str(&cpat).unwrap()]).unwrap();
    let ec = Engine::new(&oc).unwrap();
    let mut hit_word = Vec::new();
    for j in 0..6 {
        hit_word.push(alpha[(25 * 7 + j * 11 + 3) % alpha.len()]);
    }
    let mut ch = Vec::new();
    for _ in 0..10 {
        ch.extend_from_slice("ordinary filler text without a match\n".as_bytes());
    }
    ch.extend_from_slice(&hit_word[..]);
    ch.push(10);
    assert_eq!(count_block(&ch[..], &oc, &ec, None).unwrap(), 1);
}

#[test]
fn regression_pattern_needs_pike_spans_soundness_and_dfa_o_parity() {
    assert!(!pattern_needs_pike_spans("[a-z]+"));
    assert!(!pattern_needs_pike_spans("\\w+"));
    assert!(!pattern_needs_pike_spans("\\p{Greek}+"));
    assert!(!pattern_needs_pike_spans("a*"));
    assert!(!pattern_needs_pike_spans("[a-z]{4}[0-9]{2}"));
    assert!(!pattern_needs_pike_spans("error \\d+\\n"));
    assert!(!pattern_needs_pike_spans("\\d+\\r\\n"));
    assert!(!pattern_needs_pike_spans("\\w+\\t"));
    assert!(pattern_needs_pike_spans("\n+\\n"));
    assert!(pattern_needs_pike_spans("\r+\\r"));
    assert!(pattern_needs_pike_spans("\t+\\t"));
    assert!(pattern_needs_pike_spans("\\d+?\\n"));
    assert_eq!(
        whole_out(
            "b\ta1\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "b+\\t([[:a]]|a[[:digit:]])".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "b\ta\n"
    );
    assert!(pattern_needs_pike_spans("a?(ab)?"));
    assert!(pattern_needs_pike_spans("a+(a+b)?"));
    assert!(pattern_needs_pike_spans("a|ab"));
    assert!(pattern_needs_pike_spans("[a-z]+?"));
    assert!(pattern_needs_pike_spans("(?U)[a-z]+"));
    let ab_v = "ab\n".as_bytes().to_vec();
    let o_trap = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-o".to_string(),
        "a?(ab)?".to_string(),
    ])
    .unwrap();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let _ = search_slice(
        "x".as_bytes(),
        &o_trap,
        &Engine::new(&o_trap).unwrap(),
        false,
        &ab_v[..],
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &make_paint("x".as_bytes(), &o_trap, false, Shape::Plain),
        Shape::Plain,
    )
    .unwrap();
    assert_eq!(to_str(&sink).unwrap(), "a\n\n");
    let aab_v = "aab\n".as_bytes().to_vec();
    let o_trap2 = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-o".to_string(),
        "a+(a+b)?".to_string(),
    ])
    .unwrap();
    sink.clear();
    let _ = search_slice(
        "x".as_bytes(),
        &o_trap2,
        &Engine::new(&o_trap2).unwrap(),
        false,
        &aab_v[..],
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &make_paint("x".as_bytes(), &o_trap2, false, Shape::Plain),
        Shape::Plain,
    )
    .unwrap();
    assert_eq!(to_str(&sink).unwrap(), "aa\n");
}

#[test]
fn regression_litanchor_crlf_eof_invalid_utf_8_and_w_boundary_checks() {
    let raw_v: Vec<u8> = vec![
        97, 98, 99, 57, 57, 57, 13, 10, 120, 121, 122, 57, 57, 57, 10, 255, 57, 57, 57, 10, 102,
        111, 111, 95, 115, 10, 102, 111, 111, 32, 120, 10, 101, 110, 100, 95, 57, 57, 57,
    ];
    let raw = &raw_v[..];
    let o_end = argv_opts(&["-I".to_string(), "-N".to_string(), "999$".to_string()]).unwrap();
    let e_end = Engine::new(&o_end).unwrap();
    assert!(matches!(
        e_end,
        Engine::Regex {
            lit_anchor: Some(_),
            ..
        }
    ));
    assert_eq!(count_block(raw, &o_end, &e_end, None).unwrap(), 3);
    let o_ws = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-w".to_string(),
        "^foo".to_string(),
    ])
    .unwrap();
    let e_ws = Engine::new(&o_ws).unwrap();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let _ = search_slice(
        "x".as_bytes(),
        &o_ws,
        &e_ws,
        false,
        raw,
        BinaryCheck::Checked,
        &mut sink,
        &mut ctx,
        &make_paint("x".as_bytes(), &o_ws, false, Shape::Plain),
        Shape::Plain,
    )
    .unwrap();
    assert_eq!(to_str(&sink).unwrap(), "foo x\n");
    let we_v = "a999\n 999\n999\r\n999".as_bytes().to_vec();
    let o_we = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-w".to_string(),
        "999$".to_string(),
    ])
    .unwrap();
    assert_eq!(
        count_block(&we_v[..], &o_we, &Engine::new(&o_we).unwrap(), None).unwrap(),
        2
    );
}

pub fn push_s(v: &mut Vec<u8>, s: &str) {
    let tmp = text(s);
    v.extend_from_slice(&tmp[..]);
}

#[test]
fn altplan_shared_regex_teddy_covers_slim_4_8_fat_9_64_1_byte_empty_needle_filter_i_and_w_shared_prefix()
 {
    // 1. Mixed empty + 4 non-empty needles still build regex.Teddy without out-of-bounds reads.
    let plan_emp = AltPlan::build(
        &[
            text(""),
            text("foo"),
            text("foo-"),
            text("bar"),
            text("baz"),
        ],
        false,
    );
    match &plan_emp.teddy {
        Some(td) => {
            assert!(!td.is_fat() && td.len() == 4);
        }
        None => {
            unreachable!();
        }
    }
    let hay_emp = text("xx foo- bar baz\n");
    let sc_emp = scan_alternation_plan(
        &hay_emp[..],
        &plan_emp,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
    );
    assert!(sc_emp.lines.len() == 1 && sc_emp.lines[0].matches.len() == 3);
    assert_eq!(
        sc_emp.lines[0].matches[0].end - sc_emp.lines[0].matches[0].start,
        3
    );
    // 2. -w shared-prefix where earlier branch fails right edge ("foo" vs "foobar") still finds later word-valid branch.
    assert_eq!(
        whole_out(
            "foobar xfoobar foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-w".to_string(),
                "-o".to_string(),
                "foo|foobar|baz|qux|quux".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foobar\nfoo\n"
    );
    assert_eq!(
        whole_out(
            "FOOBAR XFOOBAR FOO\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-i".to_string(),
                "-w".to_string(),
                "-o".to_string(),
                "foo|foobar|baz|qux|quux".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "FOOBAR\nFOO\n"
    );
    // 3. 1-byte Slim (5 needles) and 1-byte Fat (10 needles) through shared regex.Teddy.
    let plan_s1 = AltPlan::build(
        &[text("a"), text("b"), text("c"), text("d"), text("e")],
        false,
    );
    match &plan_s1.teddy {
        Some(td) => {
            assert!(!td.is_fat() && td.min_len() == 1);
        }
        None => {
            unreachable!();
        }
    }
    let hay_s1 = text("xyz a1b c\n");
    let sc_s1 = scan_alternation_plan(
        &hay_s1[..],
        &plan_s1,
        MatchFlags {
            fold: false,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
    );
    assert!(sc_s1.lines.len() == 1 && sc_s1.lines[0].matches.len() == 3);
    let plan_f1 = AltPlan::build(
        &[
            text("a"),
            text("b"),
            text("c"),
            text("d"),
            text("e"),
            text("f"),
            text("g"),
            text("h"),
            text("i"),
            text("j"),
        ],
        true,
    );
    match &plan_f1.teddy {
        Some(td) => {
            assert!(td.is_fat() && td.min_len() == 1 && td.is_folded());
        }
        None => {
            unreachable!();
        }
    }
    let hay_f1 = text("xyz J1A\n");
    let sc_f1 = scan_alternation_plan(
        &hay_f1[..],
        &plan_f1,
        MatchFlags {
            fold: true,
            word: false,
            spans: true,
            pike_spans: false,
            crlf: false,
            ascii_fold: false,
            anchor_hit: usize::MAX,
        },
        None,
    );
    assert!(sc_f1.lines.len() == 1 && sc_f1.lines[0].matches.len() == 2);
    // 4. 10-way FatTeddy regex hint_plan exercises alt_next_dispatch -> alt_next_teddy.
    assert_eq!(
        whole_out(
            "noise\nfoxtrot42 and juliet9\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "(alpha|bravo|charlie|delta|echo|foxtrot|golf|hotel|india|juliet)[0-9]+"
                    .to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foxtrot42\njuliet9\n"
    );
}

#[test]
fn p0_1_p0_2_p0_3_crlf_empty_alt_crlf_cr_refusal_win_hi_clamp_and_long_line_i_long_s_kelvin() {
    // P0-1: merge_empty_lines strips \r under --crlf so empty-alt never traps OOB or emits past \r.
    let crlf_foo = "foo\r\n".to_string();
    assert_eq!(
        whole_out(
            &crlf_foo,
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-e".to_string(),
                "zzz".to_string(),
                "-e".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "XfXoXoX\r\n"
    );
    assert_eq!(
        whole_out(
            &crlf_foo,
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-M".to_string(),
                "20".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-e".to_string(),
                "zzz".to_string(),
                "-e".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "XfXoXoX\r\n"
    );
    assert_eq!(
        whole_out(
            &crlf_foo,
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-o".to_string(),
                "-e".to_string(),
                "zzz".to_string(),
                "-e".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "\r\n\r\n\r\n\r\n"
    );
    let js_emp = whole_out(
        &crlf_foo,
        &argv_opts(&[
            "--crlf".to_string(),
            "-F".to_string(),
            "--json".to_string(),
            "-e".to_string(),
            "zzz".to_string(),
            "-e".to_string(),
            String::new(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(js_emp.contains("\"matches\":4") && !js_emp.contains("\"start\":4"));
    // P0-2: --crlf rejects literal \r in fixed & regex patterns, allows [^\r]+, \s, (?x) raw CR, \\r.
    let bad_crlf_pats: &[String] = &[
        "\\r".to_string(),
        "[\\r]".to_string(),
        "\\x0d".to_string(),
        "\\x{0d}".to_string(),
        "\\u000d".to_string(),
        "\\u{d}".to_string(),
        "\\U0000000d".to_string(),
        "[a-z]+Z\\r".to_string(),
        "[\\x0b-\\x0f]".to_string(),
    ];
    let o_fcr = argv_opts(&["--crlf".to_string(), "-F".to_string(), "\r".to_string()]).unwrap();
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&o_fcr)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    for pat in bad_crlf_pats {
        let o = argv_opts(&["--crlf".to_string(), pat.to_string()]).unwrap();
        assert!(
            (|| -> Result<bool, heme_regex::Refused> {
                let _ = Engine::new(&o)?;
                Ok(false)
            })()
            .unwrap_or(true)
        );
    }
    let ok_crlf_pats: &[String] = &[
        "[^\\r]+".to_string(),
        "\\s".to_string(),
        "(?x)a\rb".to_string(),
        "a\\\\rb".to_string(),
    ];
    for pat in ok_crlf_pats {
        let o = argv_opts(&["--crlf".to_string(), pat.to_string()]).unwrap();
        let _ = Engine::new(&o).unwrap();
    }
    // Defensive win_hi clamp in anchor_line_is_match_from / anchor_line_spans_from when preset sits at tail edge.
    let Some(aw) = try_build_anchor_window("[a-z]+Z\\r", false) else {
        unreachable!();
    };
    let m_cr = heme_regex::Matcher::from_parsed(
        &heme_regex::parse_unicode("[a-z]+Z\\r").unwrap(),
        heme_regex::CompileOptions::default(),
    )
    .unwrap();
    let mut long_cr = Vec::with_capacity(1031);
    for _i in 0..1030 {
        long_cr.push(97);
    }
    long_cr.push(90);
    assert!(!anchor_line_is_match_from(
        &long_cr[..],
        &aw,
        1030,
        &m_cr,
        None
    ));
    assert_eq!(
        anchor_line_spans_from(&long_cr[..], &aw, 1030, &m_cr, None, false).len(),
        0
    );
    // P0-3: -i with ſ (U+017F) or K (U+212A) on >= 1024-byte lines never misses or truncates spans.
    let mut pad = String::new();
    for _i in 0..1050 {
        pad.push(' ');
    }
    let long_s = format!("{pad}sssNEEDLE\n");
    let long_k = format!("{pad}kkkNEEDLE\n");
    let long_us = format!("{pad}ſNEEDLE\n");
    let long_uk = format!("{pad}KNEEDLE\n");
    assert_eq!(
        whole_out(
            &long_s,
            &argv_opts(&[
                "-i".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "ſ+NEEDLE".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "sssNEEDLE\n"
    );
    assert_eq!(
        whole_out(
            &long_s,
            &argv_opts(&[
                "-i".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "[ſ]+NEEDLE".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "sssNEEDLE\n"
    );
    assert_eq!(
        whole_out(
            &long_s,
            &argv_opts(&[
                "-i".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "ſ*NEEDLE".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "sssNEEDLE\n"
    );
    assert_eq!(
        whole_out(
            &long_k,
            &argv_opts(&[
                "-i".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "K+NEEDLE".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "kkkNEEDLE\n"
    );
    assert_eq!(
        whole_out(
            &long_k,
            &argv_opts(&[
                "-i".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "[K]+NEEDLE".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "kkkNEEDLE\n"
    );
    assert_eq!(
        whole_out(
            &long_us,
            &argv_opts(&[
                "-i".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "s+NEEDLE".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "ſNEEDLE\n"
    );
    assert_eq!(
        whole_out(
            &long_uk,
            &argv_opts(&[
                "-i".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "k+NEEDLE".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "KNEEDLE\n"
    );
}

#[test]
fn pass_4_p0_p1_p2_regressions_p4_p0_1_4_p4_p1_1_3_and_p4_p2_1() {
    {
        let _layers = layers(&["PoolTasks"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_pass4").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        // 1. P4-P0-1: -U on transcoded binary files (UTF-16LE/BE, -E latin1, -E utf-8) containing NUL.
        let p_u16 = path::join(&root, "u16.bin");
        let u16_bytes: Vec<u8> = vec![
            0xFF, 0xFE, 102, 0, 111, 0, 111, 0, 0, 0, 98, 0, 97, 0, 114, 0, 10, 0, 122, 0, 10, 0,
        ];
        sys::Fs::write(&p_u16, &u16_bytes).unwrap();
        for pat in &["bar".to_string(), "bar\nz".to_string()] {
            sink.clear();
            let o1 = argv_opts(&["-U".to_string(), pat.to_string()]).unwrap();
            let h1 = search_file(
                p_u16.as_bytes(),
                &o1,
                &Engine::new(&o1).unwrap(),
                false,
                PathOrigin::Explicit,
                &mut scratch,
                &mut sink,
                &mut ctx,
                SinkMode::Buffer,
            )
            .unwrap();
            assert!(h1.matched && text::contains(&to_str(&sink).unwrap(), "binary file matches"));
        }
        let p_lat1 = path::join(&root, "lat1.bin");
        let mut lat1_b = text("foo");
        lat1_b.push(0);
        push_s(&mut lat1_b, "caf");
        lat1_b.push(0xE9);
        push_s(&mut lat1_b, "\nnext\n");
        sys::Fs::write(&p_lat1, &lat1_b).unwrap();
        for pat in &["café".to_string(), "café\nnext".to_string()] {
            sink.clear();
            let o_l1 = argv_opts(&[
                "-E".to_string(),
                "latin1".to_string(),
                "-U".to_string(),
                pat.to_string(),
            ])
            .unwrap();
            let h_l1 = search_file(
                p_lat1.as_bytes(),
                &o_l1,
                &Engine::new(&o_l1).unwrap(),
                false,
                PathOrigin::Explicit,
                &mut scratch,
                &mut sink,
                &mut ctx,
                SinkMode::Buffer,
            )
            .unwrap();
            assert!(h_l1.matched && text::contains(&to_str(&sink).unwrap(), "binary file matches"));
        }
        let p_u8s = path::join(&root, "u8strict.bin");
        let mut u8s_b = text("foo");
        u8s_b.push(0);
        u8s_b.push(0x80);
        push_s(&mut u8s_b, "bar\nnext\n");
        sys::Fs::write(&p_u8s, &u8s_b).unwrap();
        for pat in &["�bar".to_string(), "�bar\nnext".to_string()] {
            sink.clear();
            let o_u8 = argv_opts(&[
                "-E".to_string(),
                "utf-8".to_string(),
                "-U".to_string(),
                pat.to_string(),
            ])
            .unwrap();
            let h_u8 = search_file(
                p_u8s.as_bytes(),
                &o_u8,
                &Engine::new(&o_u8).unwrap(),
                false,
                PathOrigin::Explicit,
                &mut scratch,
                &mut sink,
                &mut ctx,
                SinkMode::Buffer,
            )
            .unwrap();
            assert!(h_u8.matched && text::contains(&to_str(&sink).unwrap(), "binary file matches"));
        }
        // 2. P4-P0-2: -P variable-width lookbehind branch priority + backreference & -r capture expansion.
        assert_eq!(
            whole_out(
                "abcdbc\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "(?<=(bc)|(abc))d\\1".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "abcdbc\n"
        );
        assert_eq!(
            whole_out(
                "abcdabc\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "(?<=(bc)|(abc))d\\1".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            ""
        );
        assert_eq!(
            whole_out(
                "abcd\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "-r".to_string(),
                    "[$1:$2]".to_string(),
                    "(?<=(bc)|(abc))d".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "abc[bc:]\n"
        );
        assert_eq!(
            whole_out(
                "abcd\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "-r".to_string(),
                    "[$1:$2]".to_string(),
                    "(?<=(?:(bc)|(abc)))d".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "abc[:abc]\n"
        );
        // 3. P4-P0-3: -U on 0-byte empty file for nullable patterns must exit 1 with 0 matches.
        let p_emp = path::join(&root, "empty.txt");
        sys::Fs::write(&p_emp, &Vec::new()).unwrap();
        for pat in &[
            "^$".to_string(),
            ".*".to_string(),
            "^".to_string(),
            "$".to_string(),
            "a*".to_string(),
        ] {
            sink.clear();
            let oe = argv_opts(&["-U".to_string(), pat.to_string()]).unwrap();
            let he = search_file(
                p_emp.as_bytes(),
                &oe,
                &Engine::new(&oe).unwrap(),
                false,
                PathOrigin::Explicit,
                &mut scratch,
                &mut sink,
                &mut ctx,
                SinkMode::Buffer,
            )
            .unwrap();
            assert!(!he.matched && sink.is_empty());
            sink.clear();
            let oec = argv_opts(&["-U".to_string(), "-c".to_string(), pat.to_string()]).unwrap();
            let hec = search_file(
                p_emp.as_bytes(),
                &oec,
                &Engine::new(&oec).unwrap(),
                false,
                PathOrigin::Explicit,
                &mut scratch,
                &mut sink,
                &mut ctx,
                SinkMode::Buffer,
            )
            .unwrap();
            assert!(!hec.matched && sink.is_empty());
            sink.clear();
            let oej =
                argv_opts(&["-U".to_string(), "--json".to_string(), pat.to_string()]).unwrap();
            let hej = search_file(
                p_emp.as_bytes(),
                &oej,
                &Engine::new(&oej).unwrap(),
                false,
                PathOrigin::Explicit,
                &mut scratch,
                &mut sink,
                &mut ctx,
                SinkMode::Buffer,
            )
            .unwrap();
            assert!(!hej.matched && sink.is_empty());
        }
        // 4. P4-P0-4: walked -l -v on < 2 MiB file with inverted match in first 64 KiB and NUL at >= 64 KiB.
        let p4_dir = path::join(&root, "walk_lv");
        sys::Fs::make_dir_all(&p4_dir).unwrap();
        let mut lv_buf = text("KEEP\n");
        for _i in 0..65536 {
            lv_buf.push(46);
        }
        lv_buf.push(0);
        sys::Fs::write(&path::join(&p4_dir, "f.bin"), &lv_buf).unwrap();
        let (mlv1, elv1, _, olv1) = run_par_dir(
            &p4_dir,
            &argv_opts(&["-l".to_string(), "-v".to_string(), "NOMATCH".to_string()]).unwrap(),
            false,
            1,
        )
        .unwrap();
        let (mlv4, elv4, _, olv4) = run_par_dir(
            &p4_dir,
            &argv_opts(&["-l".to_string(), "-v".to_string(), "NOMATCH".to_string()]).unwrap(),
            false,
            4,
        )
        .unwrap();
        let (mlvu, elvu, _, olvu) = run_par_dir(
            &p4_dir,
            &argv_opts(&[
                "--sort".to_string(),
                "none".to_string(),
                "-l".to_string(),
                "-v".to_string(),
                "NOMATCH".to_string(),
            ])
            .unwrap(),
            false,
            4,
        )
        .unwrap();
        assert!(mlv1 && !elv1 && mlv4 && !elv4 && mlvu && !elvu);
        assert!(olv1 == olv4 && olv1 == olvu && olv1.contains("f.bin\n"));
        // 5. P4-P1-1: -U uses leftmost-first PikeVM spans on single-pattern alternations.
        assert_eq!(
            whole_out(
                "ab\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-U".to_string(),
                    "-o".to_string(),
                    "a|ab".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "a\n"
        );
        assert_eq!(
            whole_out(
                "ab\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-U".to_string(),
                    "-o".to_string(),
                    "a|ab|a\n".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "a\n"
        );
        assert_eq!(
            whole_out(
                "L1_HIT_a\nL2_HIT_b\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-U".to_string(),
                    "-m".to_string(),
                    "1".to_string(),
                    "HIT_[a-z]|HIT_[a-z]\nL2_HIT_b".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "L1_HIT_a\n"
        );
        // 6. P4-P1-2: -U with single-line patterns uses line-mode binary semantics while preserving P3-P2-3.
        let p_2h = path::join(&root, "2h.bin");
        let mut b_2h = text("hit");
        b_2h.push(0);
        push_s(&mut b_2h, "hit\n");
        sys::Fs::write(&p_2h, &b_2h).unwrap();
        sink.clear();
        let o_2hc = argv_opts(&[
            "-I".to_string(),
            "-U".to_string(),
            "-c".to_string(),
            "hit".to_string(),
        ])
        .unwrap();
        let h_2hc = search_file(
            p_2h.as_bytes(),
            &o_2hc,
            &Engine::new(&o_2hc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_2hc.matched && to_str(&sink).unwrap() == "1\n");
        sink.clear();
        let o_2hdc = argv_opts(&[
            "-I".to_string(),
            "-U".to_string(),
            "--crlf".to_string(),
            "-c".to_string(),
            ".+".to_string(),
        ])
        .unwrap();
        let h_2hdc = search_file(
            p_2h.as_bytes(),
            &o_2hdc,
            &Engine::new(&o_2hdc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_2hdc.matched && to_str(&sink).unwrap() == "1\r\n");
        sink.clear();
        let o_2hvc = argv_opts(&[
            "-I".to_string(),
            "-U".to_string(),
            "-v".to_string(),
            "-c".to_string(),
            "zzz".to_string(),
        ])
        .unwrap();
        let h_2hvc = search_file(
            p_2h.as_bytes(),
            &o_2hvc,
            &Engine::new(&o_2hvc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_2hvc.matched && to_str(&sink).unwrap() == "1\n");
        sink.clear();
        let o_2hj =
            argv_opts(&["-U".to_string(), "--json".to_string(), "hit".to_string()]).unwrap();
        let h_2hj = search_file(
            p_2h.as_bytes(),
            &o_2hj,
            &Engine::new(&o_2hj).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let out_2hj = to_str(&sink).unwrap();
        assert!(
            h_2hj.matched && out_2hj.contains("\\u0000") && out_2hj.contains("\"matched_lines\":1")
        );
        // Walked late-NUL (>= 64 KiB) file under -U 'KEEP' streams pre-NUL match + binary notice.
        let (mu_k, eu_k, _, ou_k) = run_par_dir(
            &p4_dir,
            &argv_opts(&["-U".to_string(), "KEEP".to_string()]).unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(
            mu_k && !eu_k
                && ou_k.contains("KEEP\n")
                && ou_k.contains("WARNING: stopped searching binary file after match")
        );
        // 7. P4-P1-3: line-mode -P --crlf and --crlf honor bare \r line boundaries.
        assert_eq!(
            whole_out(
                "bare\rcr\r\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "--crlf".to_string(),
                    "(?m)^[a-z]+$".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "bare\rcr\r\n"
        );
        assert_eq!(
            whole_out(
                "bare\rcr\r\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "--crlf".to_string(),
                    "^[a-z]+$".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "bare\rcr\r\n"
        );
        assert_eq!(
            whole_out(
                "bare\rcr\r\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "--crlf".to_string(),
                    "^[a-z]+$".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "bare\rcr\r\n"
        );
        assert_eq!(
            whole_out(
                "bare\rcr\r\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "--crlf".to_string(),
                    "(?-m)^[a-z]+$".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            ""
        );
        assert_eq!(
            whole_out(
                "a\rb\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "--crlf".to_string(),
                    ".".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "a\r\nb\r\n"
        );
        // 8. P4-P2-1: -m 0 short-circuits before regex compilation error.
        let r_m0 = run_with_args(
            &[
                "-m".to_string(),
                "0".to_string(),
                "(abc".to_string(),
                p_emp.clone(),
            ],
            &Vec::new(),
        )
        .unwrap();
        assert!(!r_m0.matched && !r_m0.had_error);
    };
}

pub fn dir_search_out(root: &str, opts: &Options) -> Result<String, Failure> {
    let e = Engine::new(opts)?;
    let mut totals = Totals {
        searches: 0,
        matched_files: 0,
        bytes: 0,
        lines: 0,
        matches: 0,
        ..Totals::default()
    };
    let mut sink = Vec::with_capacity(4096);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let _out = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        None,
        &[],
        opts,
        &e,
        false,
        1,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok(to_str(&sink)?)
}

#[test]
fn p_p_greek_reaches_script_extensions_combining_marks_that_p_script_greek_skips() {
    let o = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-P".to_string(),
        "\\p{Greek}+".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("漢 😀 ͂ α\n日本語\n", &o).unwrap(), "漢 😀 ͂ α\n");
    let explicit = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-P".to_string(),
        "\\p{Script=Greek}+".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("漢 😀 ͂\n", &explicit).unwrap(), "");
}

/// `RootIgnore.custom` verdict for one walked entry when `--ignore-file` rules are loaded at the
/// walked root's cwd-relative `prefix` (empty for `.` or the cwd itself).
pub fn t_ig_verdict(
    ig_path: &str,
    prefix: &str,
    parent: &[u8],
    name: &[u8],
    is_dir: bool,
) -> Result<Option<bool>, Fault> {
    let mut r = walker::RootIgnore::empty();
    load_custom_ignore_files(
        &mut r,
        &argv_opts(&[
            "--ignore-file".to_string(),
            ig_path.to_string(),
            "needle".to_string(),
        ])?,
        prefix,
    );
    let dig = walker::DirIgnore::root(false);
    let mut sc = walker::EntryScratch::new();
    Ok(r.entry_verdict(
        &dig,
        parent,
        name,
        if is_dir {
            walker::EntryKind::Dir
        } else {
            walker::EntryKind::File
        },
        &mut sc,
    ))
}

#[test]
fn regression_default_engine_resolves_scx_script_extensions_age_like_ripgrep() {
    {
        // U+03B1 is Script=Greek; U+0342 is Script=Inherited but Script_Extensions=Greek.
        assert_eq!(
            whole_out(
                "α\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{scx=Greek}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "α\n"
        );
        assert_eq!(
            whole_out(
                "α\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{Script_Extensions=Greek}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "α\n"
        );
        assert_eq!(
            whole_out(
                "͂\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{scx=Greek}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "͂\n"
        );
        assert_eq!(
            whole_out(
                "͂\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{Script=Greek}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            ""
        );
        // Age is cumulative: 'A' (1.1) counts through 3.0, U+1D56C (3.1) does not.
        assert_eq!(
            whole_out(
                "A\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{Age=3.0}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "A\n"
        );
        assert_eq!(
            whole_out(
                "A\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{Age=V3_0}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "A\n"
        );
        assert_eq!(
            whole_out(
                "A\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{Age=v30}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "A\n"
        );
        assert_eq!(
            whole_out(
                "A\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{Age=1.1}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "A\n"
        );
        assert_eq!(
            whole_out(
                "A\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{Age=v160}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "A\n"
        );
        assert_eq!(
            whole_out(
                "𝕬\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{Age=3.0}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            ""
        );
        assert_eq!(
            whole_out(
                "𝕬\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "\\p{Age=3.1}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "𝕬\n"
        );
        // LM3 folds case and drops `_`/`-`/space only: the dot and a leading `v` stay significant,
        // so these spellings name no version (`rg` rejects every one of them too).
        assert!(
            Engine::new(&argv_opts(&["-I".to_string(), "\\p{Age=11}".to_string()]).unwrap())
                .is_err()
        );
        assert!(
            Engine::new(&argv_opts(&["-I".to_string(), "\\p{Age=30}".to_string()]).unwrap())
                .is_err()
        );
        assert!(
            Engine::new(&argv_opts(&["-I".to_string(), "\\p{Age=1.2.0}".to_string()]).unwrap())
                .is_err()
        );
        assert!(
            Engine::new(&argv_opts(&["-I".to_string(), "\\p{Age=3v0}".to_string()]).unwrap())
                .is_err()
        );
        // `-P` keeps PCRE2's bare-name Script_Extensions meaning and rejects Age.
        assert_eq!(
            whole_out(
                "͂\n",
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-P".to_string(),
                    "-o".to_string(),
                    "\\p{Greek}".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "͂\n"
        );
        assert!(
            Engine::new(
                &argv_opts(&[
                    "-I".to_string(),
                    "-P".to_string(),
                    "\\p{Age=3.0}".to_string()
                ])
                .unwrap()
            )
            .is_err()
        );
    };
}

/// Scans `root` for every file while ignore file `name` is chmod-unreadable, restoring and
/// removing it afterwards (a 000 file cannot be reopened, so the descriptor stays open throughout).
pub fn t_scan_with_unreadable_ignore(
    root: &str,
    name: &str,
) -> Result<(bool, bool, String), Failure> {
    let p = t_host_join(root, name);
    sys::Fs::write(&p, &text("*.log\n"))?;
    if os::target_os() == 2 {
        t_win_deny_read(&p)?;
        let (m, err, _t, out) = {
            let _later = Defer(|| {
                t_win_restore_read(&p);
            });
            run_par_dir(root, &argv_opts(&["--files".to_string()])?, false, 2)?
        };
        os::unlink_quiet(&p);
        return Ok((m, err, out));
    }
    let fd = os::open(&p, os::O_RDONLY, 0)?;

    os::fchmod(fd.borrow().raw_fd(), 0)?;
    let (m, err, _t, out) = run_par_dir(root, &argv_opts(&["--files".to_string()])?, false, 2)?;
    os::fchmod(fd.borrow().raw_fd(), 420)?;
    os::unlink_quiet(&p);
    Ok((m, err, out))
}

/// One raw argv token of plain text, for `check_argv_utf8` tests.
pub fn raw_str(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

/// One raw argv token: `text` followed by `tail`, a byte that is never valid UTF-8 (0xFD..0xFF).
pub fn raw_token(text: &str, tail: u8) -> Vec<u8> {
    let mut b = Vec::with_capacity(text.len() + 1);
    b.extend_from_slice(text.as_bytes());
    b.push(tail);
    b
}

/// The `Fault.Usage` message `check_argv_utf8` raises for raw argv `raw`, or `<ok>`.
pub fn argv_utf8_msg(raw: &[Vec<u8>]) -> String {
    match (|| -> Result<String, Fault> {
        check_argv_utf8(raw)?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Fault::Usage { msg }) => msg,
        Err(Fault::Help) => "<help>".to_string(),
        Err(Fault::Version) => "<version>".to_string(),
        Err(Fault::TypeList) => "<type-list>".to_string(),
    }
}

/// The `Fault.Usage` message `run_with_args` raises, or `<ok>`.
pub fn run_usage_msg(argv: &[String]) -> String {
    match (|| -> Result<String, Failure> {
        let _r = run_with_args(argv, &Vec::new())?;
        Ok("<ok>".to_string())
    })() {
        Ok(v) => v,
        Err(Failure::Fault(Fault::Usage { msg })) => msg,
        Err(Failure::Fault(Fault::Help)) => "<help>".to_string(),
        Err(Failure::Fault(Fault::Version)) => "<version>".to_string(),
        Err(Failure::Fault(Fault::TypeList)) => "<type-list>".to_string(),
        Err(Failure::Io(sys::IoError { .. })) => "<io-error>".to_string(),
        Err(Failure::Errno(os::Errno { .. })) => "<errno>".to_string(),
        Err(Failure::Malformed(Malformed { .. })) => "<malformed>".to_string(),
        Err(Failure::Refused(heme_regex::Refused { .. })) => "<regex-refused>".to_string(),
        Err(Failure::NotFound(NotFound)) => "<not-found>".to_string(),
    }
}

#[test]
fn end_to_end_e_g_and_f_equal_forms_search_the_same_text_as_their_spaced_forms() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_eq").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let only_rs = path::join(&root, "only.rs");
        let pf = path::join(&root, "pat.pat");
        sys::Fs::write(&only_rs, &text("alpha rs\n")).unwrap();
        sys::Fs::write(&pf, &text("alpha\n")).unwrap();
        assert!(
            run_with_args(
                &[
                    "--no-config".to_string(),
                    "-q".to_string(),
                    "-e=alpha".to_string(),
                    root.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        assert!(
            !run_with_args(
                &[
                    "--no-config".to_string(),
                    "-q".to_string(),
                    "-e=zzz".to_string(),
                    root.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        // -g=*.txt excludes the only .rs file; -g=*.rs keeps it. A literal "=*.txt" glob matches neither.
        assert!(
            !run_with_args(
                &[
                    "--no-config".to_string(),
                    "-q".to_string(),
                    "-e=alpha".to_string(),
                    "-g=*.txt".to_string(),
                    root.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        assert!(
            run_with_args(
                &[
                    "--no-config".to_string(),
                    "-q".to_string(),
                    "-e=alpha".to_string(),
                    "-g=*.rs".to_string(),
                    root.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
        // -f=FILE opens the file the '=' prefixes rather than a file literally named "=...".
        assert!(
            run_with_args(
                &[
                    "--no-config".to_string(),
                    "-q".to_string(),
                    format!("-f={pf}"),
                    root.clone()
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
    };
}

#[test]
fn invalid_utf_8_in_a_f_pattern_file_fails_closed_with_exit_code_2_even_under_f_and_e_none() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_badpat").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let target = path::join(&root, "t.txt");
        let pf = path::join(&root, "pf2.txt");
        let good = path::join(&root, "good.txt");
        sys::Fs::write(&target, &text("alpha\nbravo\n")).unwrap();
        sys::Fs::write(&good, &text("alpha\nbravo\n")).unwrap();
        let mut bad = Vec::with_capacity(24);
        bad.extend_from_slice("alpha\n".as_bytes());
        bad.push(0xFF);
        bad.push(0xFE);
        bad.extend_from_slice(" bravo\n".as_bytes());
        sys::Fs::write(&pf, &bad).unwrap();
        assert!(
            run_usage_msg(&[
                "--no-config".to_string(),
                "-f".to_string(),
                pf.clone(),
                target.clone()
            ])
            .contains("found invalid UTF-8 in pattern")
        );
        assert!(
            run_usage_msg(&[
                "--no-config".to_string(),
                "-F".to_string(),
                "-f".to_string(),
                pf.clone(),
                target.clone()
            ])
            .contains("found invalid UTF-8 in pattern")
        );
        assert!(
            run_usage_msg(&[
                "--no-config".to_string(),
                "-E".to_string(),
                "none".to_string(),
                "-f".to_string(),
                pf.clone(),
                target.clone()
            ])
            .contains("found invalid UTF-8 in pattern")
        );
        // A well-formed pattern file still loads and searches.
        assert!(
            run_with_args(
                &[
                    "--no-config".to_string(),
                    "-q".to_string(),
                    "-f".to_string(),
                    good,
                    target
                ],
                &Vec::new()
            )
            .unwrap()
            .matched
        );
    };
}

#[test]
fn altplan_option_planning_distinguishes_some_0_from_none_and_handles_empty_needle_sets() {
    assert!(improves(0, None));
    assert!(improves(usize::MAX, None));
    assert!(!improves(0, Some(0)));
    assert!(!improves(1, Some(0)));
    assert!(improves(0, Some(1)));
    let needles: Vec<Vec<u8>> = vec![
        text("QA"),
        text("QB"),
        text("QC"),
        text("QD"),
        text("RA"),
        text("RB"),
    ];
    let Some(sr_none) = best_set_range(&needles, 2, false, None) else {
        unreachable!();
    };
    assert_eq!(sr_none.set_col, 0);
    let Some(sr_skip0) = best_set_range(&needles, 2, false, Some(0)) else {
        unreachable!();
    };
    assert_eq!(sr_skip0.set_col, 1);
    let Some(sr_skip1) = best_set_range(&needles, 2, false, Some(1)) else {
        unreachable!();
    };
    assert_eq!(sr_skip1.set_col, 0);
    let plan = AltPlan::build(&needles, false);
    assert_eq!(plan.min_len, 2);
    let Some(p_sr) = plan.set_range else {
        unreachable!();
    };
    let Some(p_alt) = plan.set_range_alt else {
        unreachable!();
    };
    assert!(p_sr.set_col == 0 && p_alt.set_col == 1);
    let empty_plan = AltPlan::build(&Vec::new(), false);
    assert!(
        empty_plan.min_len == 0
            && empty_plan.set_range.is_none()
            && empty_plan.set_range_alt.is_none()
    );
    let blanks = AltPlan::build(&[text(""), text("")], false);
    assert!(blanks.min_len == 0 && blanks.set_range.is_none() && blanks.set_range_alt.is_none());
    let shared: Vec<Vec<u8>> = vec![text("zzx"), text("zzy")];
    let Some(cp) = best_common_pair(&shared, 3, false, 2) else {
        unreachable!();
    };
    assert!(cp.k1 == 0 && cp.k2 == 1);
    let small: Vec<Vec<u8>> = vec![text("zxa"), text("zxb")];
    let Some(sp) = best_small_pair(&small, 3, false, 2, false) else {
        unreachable!();
    };
    assert!(sp.has_c2 && sp.c2 != sp.c0 && sp.c2 != sp.c1);
}

#[test]
fn w4_smallquad_and_lazy_c2_trip3_parity_adaptive_bailout_cap_16_and_direct_guards() {
    let empty = b"";
    let umax = usize::MAX;
    // best_small_quad construction guards.
    assert!(best_small_quad(&Vec::new(), 4, 0).is_none());
    assert!(best_small_quad(&[text("aa"), text("bb"), text("cc")], 2, 3).is_none());
    assert!(best_small_quad(&[text("a"), text("b"), text("c"), text("d")], 1, 4).is_none());
    assert!(
        best_small_quad(
            &[text("aa"), text("bb"), text("cc"), text("dd"), text("ee")],
            2,
            5
        )
        .is_none()
    );
    assert!(
        best_small_quad(
            &[text("aa"), text("bb"), text("cc"), text("dd"), text("ee")],
            2,
            4
        )
        .is_none()
    );
    assert!(best_small_quad(&[text("aa"), text("b"), text("cc"), text("dd")], 2, 4).is_none());
    // Rare-c0 4-branch plan (GOMAXPROCS|FIXME|HACK|SAFETY) picks rare_c0 = true.
    let rare_plan = AltPlan::build(
        &[
            text("GOMAXPROCS"),
            text("FIXME"),
            text("HACK"),
            text("SAFETY"),
        ],
        false,
    );
    let Some(rq) = rare_plan.small_quad else {
        unreachable!();
    };
    assert!(rq.rare_c0 && rq.has_c2);
    // Folded 4-branch plan leaves small_quad = .None.
    let fold_plan = AltPlan::build(
        &[
            text("GOMAXPROCS"),
            text("FIXME"),
            text("HACK"),
            text("SAFETY"),
        ],
        true,
    );
    assert!(fold_plan.small_quad.is_none());
    // Common-c0 4-branch plan (dictionary|algorithm|compressor|function) picks rare_c0 = false, has_c2 = true.
    let com_plan = AltPlan::build(
        &[
            text("dictionary"),
            text("algorithm"),
            text("compressor"),
            text("function"),
        ],
        false,
    );
    let Some(cq) = com_plan.small_quad else {
        unreachable!();
    };
    assert!(!cq.rare_c0 && cq.has_c2);
    // min_len == 2 leaves has_c2 = false.
    let two_plan = AltPlan::build(&[text("ax"), text("by"), text("cz"), text("dw")], false);
    let Some(tq) = two_plan.small_quad else {
        unreachable!();
    };
    assert!(!tq.has_c2);
    // Direct upfront guards on next_quad1_hit128, next_quad2_hit64, quad_c2_first_bit, alt_next_quad_exact, next_trip3_hit64, trip3_c2_first_bit.
    assert_eq!(next_quad1_hit128(empty, 0, rq), 0);
    assert_eq!(next_quad1_hit128(b"abc", 3, rq), 3);
    assert_eq!(next_quad1_hit128(b"abc", umax, rq), 3);
    assert_eq!(next_quad2_hit64(empty, empty, empty, 0, cq), 0);
    assert_eq!(next_quad2_hit64(b"abcd", b"ab", b"abcd", 0, cq), 4);
    assert_eq!(next_quad2_hit64(b"abcd", b"abcd", b"ab", 0, cq), 4);
    assert_eq!(next_quad2_hit64(b"abcd", b"abcd", b"abcd", umax, cq), 4);
    assert_eq!(quad_c2_first_bit(empty, empty, empty, 0, 1, cq), 64);
    assert_eq!(quad_c2_first_bit(b"abcd", b"abcd", b"abcd", 0, 0, cq), 64);
    assert_eq!(quad_c2_first_bit(b"abcd", b"abcd", b"abcd", 0, 1, tq), 64);
    assert_eq!(quad_c2_first_bit(b"abcd", b"ab", b"abcd", 0, 1, cq), 64);
    assert_eq!(quad_c2_first_bit(b"abcd", b"abcd", b"abcd", 4, 1, cq), 64);
    assert!(alt_next_quad_exact(empty, 0, cq, &com_plan, false).is_none());
    assert!(alt_next_quad_exact(b"short", 0, cq, &com_plan, false).is_none());
    assert!(alt_next_quad_exact(b"dictionary", 3, cq, &com_plan, false).is_none());
    assert!(alt_next_quad_exact(b"dictionary", umax, cq, &com_plan, false).is_none());
    let bad_sq = SmallQuad { c0: 99, ..cq };
    assert!(alt_next_quad_exact(b"dictionary", 0, bad_sq, &com_plan, false).is_none());
    let bad_sq2 = SmallQuad { c2: 99, ..cq };
    assert!(alt_next_quad_exact(b"dictionary", 0, bad_sq2, &com_plan, false).is_none());
    let empty_plan = AltPlan::build(&Vec::new(), false);
    assert!(alt_next_quad_exact(b"dictionary", 0, cq, &empty_plan, false).is_none());
    let trip_plan = AltPlan::build(
        &[text("dictionary"), text("algorithm"), text("compressor")],
        false,
    );
    let Some(sp) = trip_plan.small_pair else {
        unreachable!();
    };
    assert_eq!(next_trip3_hit64(empty, empty, empty, 0, sp), 0);
    assert_eq!(next_trip3_hit64(b"abcd", b"ab", b"abcd", 0, sp), 4);
    assert_eq!(next_trip3_hit64(b"abcd", b"abcd", b"ab", 0, sp), 4);
    assert_eq!(next_trip3_hit64(b"abcd", b"abcd", b"abcd", umax, sp), 4);
    assert_eq!(trip3_c2_first_bit(empty, empty, empty, 0, 1, sp), 64);
    assert_eq!(trip3_c2_first_bit(b"abcd", b"abcd", b"abcd", 0, 0, sp), 64);
    assert_eq!(trip3_c2_first_bit(b"abcd", b"ab", b"abcd", 0, 1, sp), 64);
    assert_eq!(trip3_c2_first_bit(b"abcd", b"abcd", b"abcd", 4, 1, sp), 64);
    // cap = 16 in best_small_pair reaches rare columns at index >= 8 when prefix 0..8 is shared/common.
    let long3: Vec<Vec<u8>> = vec![
        text("aaaaaaaaaaaa!x"),
        text("aaaaaaaaaaaa!y"),
        text("aaaaaaaaaaaa!z"),
    ];
    let Some(lsp) = best_small_pair(&long3, 14, false, 3, false) else {
        unreachable!();
    };
    assert!(lsp.c0 >= 8 || lsp.c1 >= 8);
    // Adaptive bailout in alt_next_quad_exact: flood rq's c0 bytes without full matches, then place a real match.
    let mut flood = Vec::with_capacity(4096);
    for _ in 0..128 {
        flood.push(rq.a0);
        flood.push(rq.a1);
        flood.push(rq.a2);
        flood.push(rq.a3);
        flood.extend_from_slice(b"____");
    }
    let match_pos = flood.len();
    flood.extend_from_slice(b"SAFETY\n");
    let Some(found_r) = alt_next_quad_exact(&flood[..], 0, rq, &rare_plan, false) else {
        unreachable!();
    };
    assert!(found_r.start == match_pos && found_r.end == match_pos + 6);
    // Boundary-offset parity (0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129) for 3-branch and 4-branch alternations.
    let offs: &[usize] = &[0, 1, 31, 32, 33, 63, 64, 65, 127, 128, 129];
    let mut hay = Vec::new();
    for oi in 0..offs.len() {
        hay.clear();
        for _ in 0..offs[oi] {
            hay.push(b'.');
        }
        hay.extend_from_slice(b"dictxx algxxx funcxx function\n");
        for _ in 0..40 {
            hay.push(b'.');
        }
        hay.extend_from_slice(b"dictionary and compressor\n");
        let s_hay = to_str(&hay).unwrap();
        assert_eq!(
            whole_out(
                &s_hay,
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-c".to_string(),
                    "dictionary|algorithm|compressor|function".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "2\n"
        );
        assert_eq!(
            whole_out(
                &s_hay,
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "dictionary|algorithm|compressor|function".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "function\ndictionary\ncompressor\n"
        );
        assert_eq!(
            whole_out(
                &s_hay,
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-c".to_string(),
                    "dictionary|algorithm|compressor".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "1\n"
        );
        assert_eq!(
            whole_out(
                &s_hay,
                &argv_opts(&[
                    "-I".to_string(),
                    "-N".to_string(),
                    "-o".to_string(),
                    "dictionary|algorithm|compressor".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "dictionary\ncompressor\n"
        );
    }
    // Word boundary (-w) and 2-byte quad (has_c2 = false).
    assert_eq!(
        whole_out(
            "xfunction function myax ax\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-w".to_string(),
                "-o".to_string(),
                "dictionary|algorithm|compressor|function".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "function\n"
    );
    assert_eq!(
        whole_out(
            "00 ax 11 by 22 cz 33 dw\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "ax|by|cz|dw".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "ax\nby\ncz\ndw\n"
    );
    // Overlapping prefix with 4 branches picks leftmost.
    assert_eq!(
        whole_out(
            "xx foobar baz qux\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "foo|foobar|baz|qux".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nbaz\nqux\n"
    );
}

/// The first AST required-literal alternation set for `q`, or empty when none.
pub fn inner_req_alts(q: &str) -> Result<Vec<String>, heme_regex::Refused> {
    let p = heme_regex::parse_runtime(q)?;
    let ss = p.required_literal_sets();
    if !ss.is_empty() {
        Ok(ss[0].clone())
    } else {
        Ok(Vec::new())
    }
}

#[test]
fn bgrep_w6_count_byte_avx2_pike_span_relaxation_suffix_check_sk_teddy_and_inner_req_alts() {
    // 1. count_byte_avx2 boundary sizes (0..=16384)
    let sizes: &[usize] = &[
        0, 1, 31, 32, 33, 63, 64, 65, 95, 96, 127, 128, 255, 256, 8191, 8192, 8193, 16384,
    ];
    let mut b = Vec::new();
    for si in 0..sizes.len() {
        b.clear();
        let mut want: usize = 0;
        for i in 0..sizes[si] {
            if (i % 7) == 0 || i == sizes[si] - 1 {
                b.push(b'\n');
                want += 1;
            } else {
                b.push(b'a');
            }
        }
        assert_eq!(count_byte_avx2(&b[..], b'\n'), want);
    }
    // 2. pattern_needs_pike_spans_fold soundness
    assert!(!pattern_needs_pike_spans("\\w+@\\w+\\.\\w+"));
    assert!(!pattern_needs_pike_spans(
        "[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\\.[a-zA-Z]{2,}"
    ));
    assert!(!pattern_needs_pike_spans("[a-z.]+\\.[a-z]{2,}"));
    assert!(pattern_needs_pike_spans("[a-z.]+\\.[a-z]{2,}\\b"));
    assert!(pattern_needs_pike_spans("a{1,2}(?:aa)?"));
    assert!(pattern_needs_pike_spans("a+a"));
    assert!(pattern_needs_pike_spans("[a-z]+a{0}[a-z]+"));
    assert!(!pattern_needs_pike_spans_fold("a+b+", true));
    assert!(pattern_needs_pike_spans_fold("a+a", true));
    // 3. try_build_suffix_check exact vs non-exact and Unicode \d
    let Some(sc1) = try_build_suffix_check("[0-9]{4}ms", false) else {
        unreachable!();
    };
    assert!(sc1.exact && sc1.min_len == 6);
    let Some(sc2) = try_build_suffix_check("[1-9][0-9]{2,}", false) else {
        unreachable!();
    };
    assert!(sc2.exact && sc2.min_len == 3);
    let Some(sc3) = try_build_suffix_check("[A-Z]+\"", false) else {
        unreachable!();
    };
    assert!(!sc3.exact);
    assert!(try_build_suffix_check("\\d{4}", false).is_none());
    let Some(sc4) = try_build_suffix_check("\\d{4}", true) else {
        unreachable!();
    };
    assert!(sc4.exact);
    // 4. build_sk_teddy orbit expansion + 64-literal cap + -w overlap parity
    assert!(build_sk_teddy(&[text("sherlock"), text("holmes"), text("watson")]).is_some());
    assert!(build_sk_teddy(&[text("sssssss"), text("a")]).is_none());
    assert_eq!(
        whole_out(
            "as ash aſ aſh\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-i".to_string(),
                "-w".to_string(),
                "-o".to_string(),
                "as|ash".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "as\nash\naſ\naſh\n"
    );
    assert_eq!(
        whole_out(
            "xſherlocKx ſherlocK Kelvin\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-i".to_string(),
                "-w".to_string(),
                "-o".to_string(),
                "sherlock|kelvin|holmes".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "ſherlocK\nKelvin\n"
    );
    // 5. inner_req_alts (AST required_literal_sets) mandatory vs optional groups
    assert_eq!(
        inner_req_alts("\"msg\":\"[^\"]*(?:failed|timeout|error)[^\"]*\"")
            .unwrap()
            .len(),
        3
    );
    assert_eq!(inner_req_alts("foo(?:bar|baz)?").unwrap().len(), 0);
    assert_eq!(inner_req_alts("foo(?:bar|baz){0,1}").unwrap().len(), 0);
    assert!(heme_regex::parse_runtime("foo(?:bar|baz){,2}").is_err());
    assert_eq!(inner_req_alts("foo(?:bar|baz){0,2}").unwrap().len(), 0);
    // 6. q_scan_flags + direct -o -m1 + -n + field separator
    assert_eq!(q_scan_flags("foo(?:bar|baz)"), 0);
    assert!((q_scan_flags("foo|bar") & 1) != 0);
    assert!((q_scan_flags("(?i)foo") & 2) != 0);
    assert_eq!(
        whole_out(
            "foo bar foo\nfoo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "-m1".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo\n"
    );
    assert_eq!(
        whole_out(
            "miss\nfoo bar foo\nfoo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-n".to_string(),
                "-o".to_string(),
                "-m1".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2:foo\n2:foo\n"
    );
    // 7. best_small_pair prefers differing column when prefer_diff is true
    let Some(spd) = best_small_pair(
        &[text("\"level\":\"error\""), text("\"level\":\"warn\"")],
        14,
        false,
        2,
        true,
    ) else {
        unreachable!();
    };
    assert!(spd.a0 != spd.a1 || spd.b0 != spd.b1);
}

#[test]
fn bgrep_w6_r2_suffix_check_range_stacked_quant_nested_posix_class_scan_spaced_bounds_and_stacked_repeat_pike_spans()
 {
    // 1. try_build_suffix_check rejects leading/trailing '-' and set-op range endpoints, stacked repeats, and spaced bounds.
    assert!(try_build_suffix_check("[--a]", false).is_none());
    assert!(try_build_suffix_check("[--z]", false).is_none());
    assert!(try_build_suffix_check("[!--]", false).is_none());
    assert!(try_build_suffix_check("[&-&]", false).is_none());
    assert!(try_build_suffix_check("[~-~]", false).is_none());
    assert!(try_build_suffix_check("[0-9]{2}*", false).is_none());
    assert!(try_build_suffix_check("[0-9]+*", false).is_none());
    assert!(try_build_suffix_check("c{2}{0}", false).is_none());
    assert!(try_build_suffix_check("[0-9]{2}+Z", false).is_none());
    assert!(try_build_suffix_check("[0-9]{ 0,1}", false).is_none());
    assert!(try_build_suffix_check("[0-9]{2}??", false).is_none());
    assert_eq!(
        whole_out(
            "ab0\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "ab[--a]".to_string()]).unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "ab-\naba\nab0\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "ab[--a]".to_string()]).unwrap()
        )
        .unwrap(),
        "ab-\naba\n"
    );
    assert_eq!(
        whole_out(
            "ab\"\nab-\nab!\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "ab[!--]".to_string()]).unwrap()
        )
        .unwrap(),
        "ab!\n"
    );
    assert_eq!(
        whole_out(
            "fooa\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "foo[--z]".to_string()]).unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            "foo-\nfooz\nfooa\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "foo[--z]".to_string()]).unwrap()
        )
        .unwrap(),
        "foo-\nfooz\n"
    );
    assert_eq!(
        whole_out(
            "ab\nabx\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab[0-9]{2}*".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "ab\nabx\n"
    );
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "ab[0-9]+*".to_string()]).unwrap()
        )
        .unwrap(),
        "ab\n"
    );
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "abc{2}{0}".to_string()]).unwrap()
        )
        .unwrap(),
        "ab\n"
    );
    assert_eq!(
        whole_out(
            "foo12Z\nfoo123Z\nfoo1234Z\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "foo[0-9]{2}+Z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo12Z\nfoo1234Z\n"
    );
    assert_eq!(
        whole_out(
            "ab\nab5\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab[0-9]{ 0,1}".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "ab\nab5\n"
    );
    // 2. q_scan_flags & inner_req_alts track leading ']', POSIX [:...:], nested [...], spaced bounds, and stacked repeats.
    assert!((q_scan_flags(".*ab[[:digit:](](?:foo|bar)|.*abQ") & 1) != 0);
    assert_eq!(q_scan_flags("ab[[:digit:]"), 3);
    assert_eq!(inner_req_alts("ab[](?:foo|bar)]").unwrap().len(), 0);
    assert_eq!(inner_req_alts("ab[^](?:foo|bar)]").unwrap().len(), 0);
    assert_eq!(inner_req_alts("ab[[:digit:](?:foo|bar)]").unwrap().len(), 0);
    assert_eq!(inner_req_alts("ab[[a-z](?:foo|bar)]").unwrap().len(), 0);
    assert_eq!(
        inner_req_alts("ab(?:[[:digit:])]x|(?:foo|bar))")
            .unwrap()
            .len(),
        0
    );
    assert_eq!(inner_req_alts("foo[[:alpha:](bar|baz)]").unwrap().len(), 0);
    assert_eq!(inner_req_alts("ab[[:digit:]](?:foo|bar)").unwrap().len(), 2);
    assert_eq!(inner_req_alts("ab(?:foo|bar){ 0,1}z").unwrap().len(), 0);
    assert_eq!(inner_req_alts("ab(?:foo|bar){ 0,1}z").unwrap().len(), 0);
    assert_eq!(inner_req_alts("ab(?:foo|bar)+*z").unwrap().len(), 0);
    assert_eq!(inner_req_alts("ab(?:foo|bar){2}{0}z").unwrap().len(), 0);
    assert_eq!(inner_req_alts("ab(?:foo|bar){2}+z").unwrap().len(), 4);
    assert_eq!(inner_req_alts("ab(?:foo|bar)+??z").unwrap().len(), 0);
    let mut abx64 = Vec::new();
    let mut abr64 = Vec::new();
    let mut ab064 = Vec::new();
    let mut foo064 = Vec::new();
    let mut foo65 = Vec::new();
    for _ in 0..64 {
        abx64.extend_from_slice("abx\n".as_bytes());
        abr64.extend_from_slice("ab]\n".as_bytes());
        ab064.extend_from_slice("ab0\n".as_bytes());
        foo064.extend_from_slice("foo0\n".as_bytes());
        foo65.extend_from_slice("foo\n".as_bytes());
    }
    foo65.extend_from_slice("foo\n".as_bytes());
    let px = to_str(&abx64).unwrap();
    let pr = to_str(&abr64).unwrap();
    let p0 = to_str(&ab064).unwrap();
    let pf0 = to_str(&foo064).unwrap();
    let pf65 = to_str(&foo65).unwrap();
    assert_eq!(
        whole_out(
            &format!("{px}abf\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab[](?:foo|bar)]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "abf\n"
    );
    assert_eq!(
        whole_out(
            &format!("{pr}abx\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab[^](?:foo|bar)]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "abx\n"
    );
    assert_eq!(
        whole_out(
            &format!("{px}ab1\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab[[:digit:](?:foo|bar)]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "ab1\n"
    );
    assert_eq!(
        whole_out(
            &format!("{p0}aba\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab[[a-z](?:foo|bar)]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aba\n"
    );
    assert_eq!(
        whole_out(
            &format!("{px}ab1x\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab(?:[[:digit:])]x|(?:foo|bar))".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "ab1x\n"
    );
    assert_eq!(
        whole_out(
            &format!("{pf0}fooa\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "foo[[:alpha:](bar|baz)]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "fooa\n"
    );
    assert_eq!(
        whole_out(
            &format!("{px}abz\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab(?:foo|bar){ 0,1}z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "abz\n"
    );
    assert_eq!(
        whole_out(
            &format!("{px}abz\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab(?:foo|bar){ 0,1}z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "abz\n"
    );
    assert_eq!(
        whole_out(
            &format!("{px}abz\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab(?:foo|bar)+*z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "abz\n"
    );
    assert_eq!(
        whole_out(
            &format!("{px}abz\n"),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "ab(?:foo|bar){2}{0}z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "abz\n"
    );
    assert_eq!(
        whole_out(
            &pf65,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "foo(?:bar|baz){ 0,1}".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        pf65
    );
    // 3. pattern_needs_pike_spans rejects stacked quantifiers (including '+') so -o matches PikeVM leftmost-first.
    assert!(pattern_needs_pike_spans("a+b?[ac]{2}+"));
    assert!(pattern_needs_pike_spans("c+a{2}+a{3}+"));
    assert!(pattern_needs_pike_spans("a++"));
    assert!(pattern_needs_pike_spans("a{2}{0}"));
    assert_eq!(
        whole_out(
            "aaccc\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "a+b?[ac]{2}+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aacc\n"
    );
    assert_eq!(
        whole_out(
            "caaaaaaaaaa\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "c+a{2}+a{3}+".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "caaaaaaaaa\n"
    );
}

#[test]
fn bgrep_adaptive_multi_hint_alt_req_plan_switch_and_trial_revert() {
    let mut buf = Vec::with_capacity(220 * 32 + 32);
    for i in 0..220 {
        if i % 2 == 1 {
            if i % 10 == 3 {
                buf.extend_from_slice("svc-20 host=node-01 ms=850\n".as_bytes());
            } else {
                buf.extend_from_slice("svc-20 host=node-01 ms=100\n".as_bytes());
            }
        } else if i == 0 || i == 126 || i == 128 || i == 200 {
            buf.extend_from_slice("svc-01 host=node-01 ms=850\n".as_bytes());
        } else {
            buf.extend_from_slice("svc-01 host=node-01 ms=100\n".as_bytes());
        }
    }
    buf.extend_from_slice("svc-15 host=node-01 ms=999".as_bytes());
    let data = to_str(&buf).unwrap();
    // Normal alt_req_plan path: switch after 64 primary hits (line 127 / i==126 is the 64th
    // svc-01 line), with matches before, at, and after the switch plus the no-newline EOF line.
    let pat_a = "svc-(0[0-9]|1[0-5]).*ms=[89][0-9]{2}".to_string();
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&["-I".to_string(), "-N".to_string(), pat_a.clone()]).unwrap()
        )
        .unwrap(),
        "svc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-15 host=node-01 ms=999\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-c".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "5\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-n".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:svc-01 host=node-01 ms=850\n127:svc-01 host=node-01 ms=850\n129:svc-01 host=node-01 ms=850\n201:svc-01 host=node-01 ms=850\n221:svc-15 host=node-01 ms=999\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-m".to_string(),
                "3".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "svc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "svc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-01 host=node-01 ms=850\nsvc-15 host=node-01 ms=999\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-c".to_string(),
                "-v".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "216\n"
    );
    // Dense 100% alt literal (host=node-0/1 hits every line): the 64-hit trial starts at line
    // 128 and reverts around line 192, still matching every even svc-01 line plus svc-15.
    let pat_b = "svc-(0[0-9]|1[0-5]).*host=node-[01]".to_string();
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-c".to_string(),
                pat_b.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "111\n"
    );
    let b_n = whole_out(
        &data,
        &argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-n".to_string(),
            pat_b.clone(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(b_n.contains("127:svc-01 host=node-01 ms=850\n"));
    assert!(!b_n.contains("128:"));
    assert!(b_n.contains("129:svc-01 host=node-01 ms=850\n"));
    assert!(b_n.contains("191:svc-01 host=node-01 ms=100\n"));
    assert!(!b_n.contains("192:"));
    assert!(b_n.contains("193:svc-01 host=node-01 ms=100\n"));
    assert!(b_n.contains("221:svc-15 host=node-01 ms=999\n"));
    // Optional class: must not drop ms=100 lines (no required-literal set, so normal hint scan).
    let pat_opt = "svc-(0[0-9]|1[0-5]).*ms=[89]?".to_string();
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-c".to_string(),
                pat_opt.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "111\n"
    );
    let opt_n = whole_out(
        &data,
        &argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-n".to_string(),
            pat_opt.clone(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(opt_n.contains("1:svc-01 host=node-01 ms=850\n"));
    assert!(opt_n.contains("221:svc-15 host=node-01 ms=999\n"));
    // Unicode long-s fold inside an inline (?i:...) group must still match.
    let pat_fold = "svc-(0[0-9]|1[0-5]).*(?i:ms)=[89]".to_string();
    assert_eq!(
        whole_out(
            "svc-01 mſ=8\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), pat_fold]).unwrap()
        )
        .unwrap(),
        "svc-01 mſ=8\n"
    );
    // AST required-literal sets and plan ranking choose ms=8/ms=9 over the svc hint prefix.
    let want_a = inner_req_alts(&pat_a).unwrap();
    assert!(want_a.len() == 2 && want_a[0] == "ms=8" && want_a[1] == "ms=9");
    let eng_a =
        Engine::new(&argv_opts(&["-I".to_string(), "-N".to_string(), pat_a.clone()]).unwrap())
            .unwrap();
    match &eng_a {
        Engine::Regex { alt_req_plan, .. } => {
            let Some(ap) = alt_req_plan else {
                unreachable!();
            };
            assert_eq!(ap.needles.len(), 2);
            assert!(&ap.needles[0][..] == b"ms=8");
            assert!(&ap.needles[1][..] == b"ms=9");
        }
        _ => {
            unreachable!();
        }
    }
    let first_set: Vec<String> = vec!["svc-0".to_string(), "svc-1".to_string()];
    let second_set: Vec<String> = vec!["ms=8".to_string(), "ms=9".to_string()];
    let cand_sets: Vec<Vec<String>> = vec![first_set, second_set];
    let req_hints: Vec<Vec<u8>> = vec![text("svc-")];
    let picked: Option<AltPlan> = pick_alt_req_plan(&cand_sets, &req_hints);
    let Some(picked_ap) = &picked else {
        unreachable!();
    };
    assert_eq!(picked_ap.needles.len(), 2);
    assert!(&picked_ap.needles[0][..] == b"ms=8");
    assert!(&picked_ap.needles[1][..] == b"ms=9");
}

#[test]
fn bgrep_adaptive_trial_eof_committed_handoff_past_32_kib_and_long_line_anchor_window() {
    let pat_a = "svc-(0[0-9]|1[0-5]).*ms=[89][0-9]{2}".to_string();
    // Trial EOF: no alt hits after dense primary lines exits cleanly without rescanning the tail.
    let mut eof_buf = Vec::with_capacity(80 * 27);
    for _i in 0..80 {
        eof_buf.extend_from_slice("svc-01 host=node-01 ms=100\n".as_bytes());
    }
    let eof_data = to_str(&eof_buf).unwrap();
    assert_eq!(
        whole_out(
            &eof_data,
            &argv_opts(&["-I".to_string(), "-N".to_string(), pat_a.clone()]).unwrap()
        )
        .unwrap(),
        ""
    );
    // Committed keep_alt handoff past 32 KiB: line 1451 is found by the sparse alt plan,
    // line 1452 (svc-20) is skipped by the handoff, and line 1453 is found by the handoff.
    let mut handoff_buf = Vec::with_capacity(1500 * 27);
    for i in 0..1500 {
        if i == 1451 {
            handoff_buf.extend_from_slice("svc-20 host=node-01 ms=850\n".as_bytes());
        } else if i == 10 || i == 1450 || i == 1452 {
            handoff_buf.extend_from_slice("svc-01 host=node-01 ms=850\n".as_bytes());
        } else {
            handoff_buf.extend_from_slice("svc-01 host=node-01 ms=100\n".as_bytes());
        }
    }
    let handoff_data = to_str(&handoff_buf).unwrap();
    assert_eq!(
        whole_out(
            &handoff_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-n".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "11:svc-01 host=node-01 ms=850\n1451:svc-01 host=node-01 ms=850\n1453:svc-01 host=node-01 ms=850\n"
    );
    assert_eq!(
        whole_out(
            &handoff_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-c".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "3\n"
    );
    // Long-line stacked quantifier AnchorWindow regression: `try_build_anchor_window` declines
    // stacked quantifiers (b1923), so adaptive verification keeps sound `AnchorWindow` enabled
    // and the 1034-byte line still emits in full.
    let mut long_buf = Vec::with_capacity(64 * 7 + 1024 + 11);
    for _i in 0..64 {
        long_buf.extend_from_slice("aafooa\n".as_bytes());
    }
    for _i in 0..1024 {
        long_buf.push(120);
    }
    long_buf.extend_from_slice("aafooaaz8x\n".as_bytes());
    let long_data = to_str(&long_buf).unwrap();
    let mut expected_long_buf = Vec::with_capacity(1024 + 11);
    for _i in 0..1024 {
        expected_long_buf.push(120);
    }
    expected_long_buf.extend_from_slice("aafooaaz8x\n".as_bytes());
    let expected_long_line = to_str(&expected_long_buf).unwrap();
    assert_eq!(
        whole_out(
            &long_data.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "--no-unicode".to_string(),
                "(aa|bb)fooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        expected_long_line.clone()
    );
    assert_eq!(
        whole_out(
            &long_data.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "aafooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        expected_long_line.clone()
    );
    assert_eq!(
        whole_out(
            &long_data.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "--no-unicode".to_string(),
                "aafooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        expected_long_line.clone()
    );
    assert_eq!(
        whole_out(
            &long_data.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "aafooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aafooaaz8x\n"
    );
    // Committed keep_alt handoff on a long line: the 34,850 B trial ends on the harmless "z8x"
    // trigger, and the handoff must still emit the trailing 1034-byte line in full.
    let mut handoff_long_buf = Vec::with_capacity(64 * 7 + 850 * 41 + 4 + 1024 + 11);
    for _i in 0..64 {
        handoff_long_buf.extend_from_slice("aafooa\n".as_bytes());
    }
    for _i in 0..850 {
        handoff_long_buf.extend_from_slice("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n".as_bytes());
    }
    handoff_long_buf.extend_from_slice("z8x\n".as_bytes());
    for _i in 0..1024 {
        handoff_long_buf.push(120);
    }
    handoff_long_buf.extend_from_slice("aafooaaz8x\n".as_bytes());
    let handoff_long = to_str(&handoff_long_buf).unwrap();
    assert_eq!(
        whole_out(
            &handoff_long.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "--no-unicode".to_string(),
                "(aa|bb)fooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        expected_long_line.clone()
    );
    // Lazy-stacked quantifier also traverses `on_regex_line` across the 64-line adaptive handoff.
    assert_eq!(
        whole_out(
            &long_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "aafooa{1}+?z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        expected_long_line
    );
    // Sound variable-count patterns (`{1,2}` keeps leading hints `aafooa` / `bbfooa` so 64 warmup
    // lines trigger all 4 restored `AnchorWindow` handoffs, with `alt_req_plan` = `{"z8x","z9x"}`).
    match Engine::new(&argv_opts(&["aafooa{1,2}z[89]x".to_string()]).unwrap()).unwrap() {
        Engine::Regex {
            hints,
            alt_req_plan,
            anchor,
            ..
        } => {
            assert!(hints.len() == 1 && &hints[0][..] == b"aafooa");
            assert!(alt_req_plan.is_some());
            let Some(aw) = &anchor else {
                unreachable!();
            };
            assert!(&aw.lit[..] == b"aafooa");
        }
        _ => {
            unreachable!();
        }
    }
    match Engine::new(&argv_opts(&["(aa|bb)fooa{1,2}z[89]x".to_string()]).unwrap()).unwrap() {
        Engine::Regex {
            hints,
            alt_req_plan,
            anchor,
            ..
        } => {
            assert_eq!(hints.len(), 2);
            assert!(alt_req_plan.is_some());
            let Some(aw) = &anchor else {
                unreachable!();
            };
            assert!(&aw.lit[..] == b"fooa");
        }
        _ => {
            unreachable!();
        }
    }
    // Sites 1 & 2 (`drive_regex_prefix_anchored` plain, `drive_regex_prefix` `-o`),
    // site 3 (`drive_regex_lines_adaptive` trial plain & `-o` with `pike_spans`),
    // and site 4 (`drive_regex_lines_adaptive` committed `keep_alt`).
    assert_eq!(
        whole_out(
            &long_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "aafooa{1,2}z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        expected_long_line
    );
    assert_eq!(
        whole_out(
            &long_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "aafooa{1,2}z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aafooaaz8x\n"
    );
    assert_eq!(
        whole_out(
            &long_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "(aa|bb)fooa{1,2}z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        expected_long_line
    );
    assert_eq!(
        whole_out(
            &long_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "(aa|bb)fooa{1,2}z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aafooaaz8x\n"
    );
    assert_eq!(
        whole_out(
            &handoff_long,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "(aa|bb)fooa{1,2}z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        expected_long_line
    );
    // Negative >= 1 KiB line traversing `alt_req_plan` + restored `AnchorWindow` (`aaa` > `{1,2}`).
    let mut miss_buf = Vec::with_capacity(64 * 7 + 1024 + 12);
    for _i in 0..64 {
        miss_buf.extend_from_slice("aafooa\n".as_bytes());
    }
    for _i in 0..1024 {
        miss_buf.push(120);
    }
    miss_buf.extend_from_slice("aafooaaaz8x\n".as_bytes());
    let miss_data = to_str(&miss_buf).unwrap();
    assert_eq!(
        whole_out(
            &miss_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "aafooa{1,2}z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
    assert_eq!(
        whole_out(
            &miss_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "(aa|bb)fooa{1,2}z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
    // Negated high-byte hex range (`[^\x80-\xff]`) must not drop literal `-` across handoffs.
    let mut hex_buf = Vec::with_capacity(64 * 7 + 1024 + 11);
    for _i in 0..64 {
        hex_buf.extend_from_slice("aafooa\n".as_bytes());
    }
    for _i in 0..1024 {
        hex_buf.push(120);
    }
    hex_buf.extend_from_slice("aafooa-z8x\n".as_bytes());
    let hex_data = to_str(&hex_buf).unwrap();
    let mut hex_line_buf = Vec::with_capacity(1024 + 11);
    for _i in 0..1024 {
        hex_line_buf.push(120);
    }
    hex_line_buf.extend_from_slice("aafooa-z8x\n".as_bytes());
    let hex_line = to_str(&hex_line_buf).unwrap();
    assert_eq!(
        whole_out(
            &hex_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "aafooa[^\\x80-\\xff]z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        hex_line
    );
    assert_eq!(
        whole_out(
            &hex_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "aafooa[^\\x80-\\xff]z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aafooa-z8x\n"
    );
    // Nested bracket class + `(?P<` must be declined by `AnchorWindow` and match across handoffs.
    let mut nest_buf = Vec::with_capacity(64 * 7 + 1024 + 13);
    for _i in 0..64 {
        nest_buf.extend_from_slice("aaQfoo\n".as_bytes());
    }
    for _i in 0..1024 {
        nest_buf.push(32);
    }
    nest_buf.extend_from_slice("aaQfooa>0z8x\n".as_bytes());
    let nest_data = to_str(&nest_buf).unwrap();
    let mut nest_line_buf = Vec::with_capacity(1024 + 13);
    for _i in 0..1024 {
        nest_line_buf.push(32);
    }
    nest_line_buf.extend_from_slice("aaQfooa>0z8x\n".as_bytes());
    let nest_line = to_str(&nest_line_buf).unwrap();
    assert_eq!(
        whole_out(
            &nest_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "aaQfoo([[a])(?P<]>)[0-9]z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        nest_line
    );
    assert_eq!(
        whole_out(
            &nest_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "aaQfoo([[a])(?P<]>)[0-9]z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aaQfooa>0z8x\n"
    );
    assert_eq!(
        whole_out(
            &nest_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "(aa|bb)Qfoo([[a])(?P<]>)[0-9]z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        nest_line
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct AdaptiveSpySink {
    pub tail_calls: usize,
    pub line_calls: usize,
}

impl MatchSink for AdaptiveSpySink {
    fn on_span(
        &mut self,
        _data: &[u8],
        _at: usize,
        _end: usize,
        _spans: bool,
        _limit: Option<usize>,
    ) -> usize {
        0
    }
    fn on_empty(&mut self, _data: &[u8], _spans: bool, _byte_mode: bool, _limit: Option<usize>) {}
    fn on_regex_line(
        &mut self,
        _data: &[u8],
        _start: usize,
        _line_end: usize,
        _m: &heme_regex::Matcher,
        _ascii_m: Option<&heme_regex::Matcher>,
        _anchor: Option<&AnchorWindow>,
        _flags: MatchFlags,
        _limit: Option<usize>,
    ) -> bool {
        self.line_calls += 1;
        false
    }
    fn on_regex_tail(
        &mut self,
        _data: &[u8],
        _from: usize,
        _p: usize,
        _line_end: usize,
        _m: &heme_regex::Matcher,
        _ascii_m: Option<&heme_regex::Matcher>,
        _flags: MatchFlags,
        _limit: Option<usize>,
    ) -> bool {
        self.tail_calls += 1;
        false
    }
}

#[test]
fn bgrep_adaptive_unplanned_hints_tail_ok_false_ratio_win_plain_v_and_pick_alt_req_plan_tie_breakers()
 {
    let pat_a = "svc-(0[0-9]|1[0-5]).*ms=[89][0-9]{2}".to_string();
    // 1. Cached fallback when hint_plan.each is true, plus revert to cached primary scanning.
    let pat_ab = "(?:a|b).*ms=[89]".to_string();
    match Engine::new(&argv_opts(&["-I".to_string(), "-N".to_string(), pat_ab.clone()]).unwrap())
        .unwrap()
    {
        Engine::Regex {
            hint_plan,
            alt_req_plan,
            ..
        } => {
            match &hint_plan {
                None => {}
                Some(hp) => {
                    assert!(hp.each);
                }
            }
            let Some(ap) = &alt_req_plan else {
                unreachable!();
            };
            assert!(!ap.each);
        }
        _ => {
            unreachable!();
        }
    }
    let mut ab_buf = Vec::with_capacity(201 * 22);
    for i in 0..200 {
        let mut line = "a host=node-01 ms=100\n".to_string();
        if i % 2 == 1 {
            line = "b host=node-01 ms=100\n".to_string();
        }
        if i == 0 || i == 63 || i == 64 || i == 150 || i == 199 {
            if i % 2 == 0 {
                line = "a host=node-01 ms=850\n".to_string();
            } else {
                line = "b host=node-01 ms=850\n".to_string();
            }
        }
        ab_buf.extend_from_slice(line.as_bytes());
    }
    ab_buf.extend_from_slice("b host=node-01 ms=999".as_bytes());
    let ab_data = to_str(&ab_buf).unwrap();
    assert_eq!(
        whole_out(
            &ab_data,
            &argv_opts(&["-I".to_string(), "-N".to_string(), "-n".to_string(), pat_ab]).unwrap()
        )
        .unwrap(),
        "1:a host=node-01 ms=850\n64:b host=node-01 ms=850\n65:a host=node-01 ms=850\n151:a host=node-01 ms=850\n200:b host=node-01 ms=850\n201:b host=node-01 ms=999\n"
    );
    let pat_rev = "(?:a|b).*host=node-[01]".to_string();
    match Engine::new(&argv_opts(&["-I".to_string(), "-N".to_string(), pat_rev.clone()]).unwrap())
        .unwrap()
    {
        Engine::Regex {
            hint_plan,
            alt_req_plan,
            ..
        } => {
            match &hint_plan {
                None => {}
                Some(hp) => {
                    assert!(hp.each);
                }
            }
            let Some(ap) = &alt_req_plan else {
                unreachable!();
            };
            assert!(!ap.each);
        }
        _ => {
            unreachable!();
        }
    }
    let mut rev_buf = Vec::with_capacity(201 * 22);
    let mut rev_exp = Vec::with_capacity(201 * 22);
    let mut rev_num: usize = 1;
    for i in 0..200 {
        let mut line = "a host=node-01 ms=100\n".to_string();
        if i % 2 == 1 {
            line = "b host=node-01 ms=100\n".to_string();
        }
        rev_buf.extend_from_slice(line.as_bytes());
        rev_exp.extend_from_slice(format!("{rev_num}:").as_bytes());
        rev_exp.extend_from_slice(line.as_bytes());
        rev_num += 1;
    }
    rev_buf.extend_from_slice("b host=node-01 ms=999".as_bytes());
    rev_exp.extend_from_slice(format!("{rev_num}:b host=node-01 ms=999\n").as_bytes());
    let rev_data = to_str(&rev_buf).unwrap();
    let rev_want = to_str(&rev_exp).unwrap();
    assert_eq!(
        whole_out(
            &rev_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-n".to_string(),
                pat_rev
            ])
            .unwrap()
        )
        .unwrap(),
        rev_want
    );
    // 2. tail_ok == false primary loop: anchored ^ and word-bounded -w.
    let pat_anc = "^(svc-0|svc-1).*ms=[89]".to_string();
    match Engine::new(&argv_opts(&["-I".to_string(), "-N".to_string(), pat_anc.clone()]).unwrap())
        .unwrap()
    {
        Engine::Regex {
            slice,
            alt_req_plan,
            ..
        } => {
            assert!(!matches!(slice, LineSlice::Tail));
            assert!(alt_req_plan.is_some());
        }
        _ => {
            unreachable!();
        }
    }
    let mut anc_buf = Vec::with_capacity(161 * 26);
    for i in 0..160 {
        if i == 10 || i == 64 || i == 141 {
            anc_buf.extend_from_slice("x svc-0 ms=850\n".as_bytes());
        } else if i == 65 {
            anc_buf.extend_from_slice("svc-1 host=node-01 ms=850\n".as_bytes());
        } else if i == 0 || i == 63 || i == 140 {
            anc_buf.extend_from_slice("svc-0 host=node-01 ms=850\n".as_bytes());
        } else {
            anc_buf.extend_from_slice("svc-0 host=node-01 ms=100\n".as_bytes());
        }
    }
    anc_buf.extend_from_slice("svc-1 ms=900".as_bytes());
    let anc_data = to_str(&anc_buf).unwrap();
    assert_eq!(
        whole_out(
            &anc_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-n".to_string(),
                pat_anc
            ])
            .unwrap()
        )
        .unwrap(),
        "1:svc-0 host=node-01 ms=850\n64:svc-0 host=node-01 ms=850\n66:svc-1 host=node-01 ms=850\n141:svc-0 host=node-01 ms=850\n161:svc-1 ms=900\n"
    );
    let pat_w = "svc-(0[0-9]|1[0-5]).*ms=[89]".to_string();
    match Engine::new(
        &argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-w".to_string(),
            pat_w.clone(),
        ])
        .unwrap(),
    )
    .unwrap()
    {
        Engine::Regex {
            slice,
            alt_req_plan,
            ..
        } => {
            assert!(!matches!(slice, LineSlice::Tail));
            assert!(alt_req_plan.is_some());
        }
        _ => {
            unreachable!();
        }
    }
    // -w needs a non-word edge after [89], so positives use ms=8/ms=9 while ms=850 lines reject.
    assert_eq!(
        whole_out(
            "xsvc-01 ms=850\nsvc-01x ms=850\nsvc-01 ms=8\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-w".to_string(),
                "-n".to_string(),
                pat_w.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "3:svc-01 ms=8\n"
    );
    let mut w_buf = Vec::with_capacity(161 * 20);
    for i in 0..160 {
        if i == 0 || i == 63 || i == 140 {
            w_buf.extend_from_slice("svc-01 ms=8\n".as_bytes());
        } else if i == 65 {
            w_buf.extend_from_slice("svc-01 ms=9\n".as_bytes());
        } else if i == 10 || i == 70 {
            w_buf.extend_from_slice("xsvc-01 ms=850\n".as_bytes());
        } else if i == 11 || i == 71 {
            w_buf.extend_from_slice("svc-01x ms=850\n".as_bytes());
        } else {
            w_buf.extend_from_slice("svc-01 ms=100\n".as_bytes());
        }
    }
    w_buf.extend_from_slice("svc-01 ms=9".as_bytes());
    let w_data = to_str(&w_buf).unwrap();
    assert_eq!(
        whole_out(
            &w_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-w".to_string(),
                "-n".to_string(),
                pat_w
            ])
            .unwrap()
        )
        .unwrap(),
        "1:svc-01 ms=8\n64:svc-01 ms=8\n66:svc-01 ms=9\n141:svc-01 ms=8\n161:svc-01 ms=9\n"
    );
    // 3. Ratio win: alt_hits == 64 with span 3429 < 32768 and 3429*4 >= 27*64*5.
    let mut ratio_buf = Vec::with_capacity(211 * 27);
    let mut ratio_v = Vec::with_capacity(211 * 27);
    let mut ratio_num: usize = 1;
    for i in 0..210 {
        let mut line = "svc-01 host=node-01 ms=100\n".to_string();
        let mut matched = false;
        if i < 64 {
            if i == 0 || i == 63 {
                line = "svc-01 host=node-01 ms=850\n".to_string();
                matched = true;
            }
        } else if i < 192 {
            if i % 2 == 0 {
                if i == 64 || i == 190 {
                    line = "svc-01 host=node-01 ms=850\n".to_string();
                    matched = true;
                } else {
                    line = "svc-20 host=node-01 ms=850\n".to_string();
                }
            }
        } else {
            if i == 195 {
                line = "svc-01 host=node-01 ms=850\n".to_string();
                matched = true;
            } else if i == 200 {
                line = "svc-20 host=node-01 ms=850\n".to_string();
            }
        }
        ratio_buf.extend_from_slice(line.as_bytes());
        if !matched {
            ratio_v.extend_from_slice(format!("{ratio_num}:").as_bytes());
            ratio_v.extend_from_slice(line.as_bytes());
        }
        ratio_num += 1;
    }
    ratio_buf.extend_from_slice("svc-15 host=node-01 ms=999".as_bytes());
    let ratio_data = to_str(&ratio_buf).unwrap();
    let ratio_v_want = to_str(&ratio_v).unwrap();
    assert_eq!(
        whole_out(
            &ratio_data.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-n".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:svc-01 host=node-01 ms=850\n64:svc-01 host=node-01 ms=850\n65:svc-01 host=node-01 ms=850\n191:svc-01 host=node-01 ms=850\n196:svc-01 host=node-01 ms=850\n211:svc-15 host=node-01 ms=999\n"
    );
    assert_eq!(
        whole_out(
            &ratio_data.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-c".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "6\n"
    );
    // Tight ratio boundary: 80 lines (16 ms=100 + 64 ms=850) gives span 2160 -> 2160*4 == 27*64*5 (keep), 79 lines reverts.
    let mut eq_buf = Vec::with_capacity(145 * 27);
    for _i in 0..80 {
        eq_buf.extend_from_slice("svc-01 host=node-01 ms=100\n".as_bytes());
    }
    for _i in 0..64 {
        eq_buf.extend_from_slice("svc-01 host=node-01 ms=850\n".as_bytes());
    }
    eq_buf.extend_from_slice("svc-01 host=node-01 ms=850".as_bytes());
    let eq_data = to_str(&eq_buf).unwrap();
    assert_eq!(
        whole_out(
            &eq_data.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-c".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "65\n"
    );
    let mut eq_want_buf = Vec::with_capacity(65 * 28);
    let mut eq_line: usize = 81;
    for _i in 0..65 {
        eq_want_buf.extend_from_slice(format!("{eq_line}:svc-01 host=node-01 ms=850\n").as_bytes());
        eq_line += 1;
    }
    let eq_want = to_str(&eq_want_buf).unwrap();
    let eq_n = whole_out(
        &eq_data.clone(),
        &argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-n".to_string(),
            pat_a.clone(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert_eq!(eq_n, eq_want);
    let mut lo_buf = Vec::with_capacity(144 * 27);
    for _i in 0..79 {
        lo_buf.extend_from_slice("svc-01 host=node-01 ms=100\n".as_bytes());
    }
    for _i in 0..64 {
        lo_buf.extend_from_slice("svc-01 host=node-01 ms=850\n".as_bytes());
    }
    lo_buf.extend_from_slice("svc-01 host=node-01 ms=850".as_bytes());
    let lo_data = to_str(&lo_buf).unwrap();
    assert_eq!(
        whole_out(
            &lo_data.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-c".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        "65\n"
    );
    let mut lo_want_buf = Vec::with_capacity(65 * 28);
    let mut lo_line: usize = 80;
    for _i in 0..65 {
        lo_want_buf.extend_from_slice(format!("{lo_line}:svc-01 host=node-01 ms=850\n").as_bytes());
        lo_line += 1;
    }
    let lo_want = to_str(&lo_want_buf).unwrap();
    let lo_n = whole_out(
        &lo_data.clone(),
        &argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-n".to_string(),
            pat_a.clone(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert_eq!(lo_n, lo_want);
    // Spy the sink to prove the 64-call ratio boundary switches (keep_alt) at 80 lines and reverts at 79.
    match Engine::new(&argv_opts(&["-I".to_string(), "-N".to_string(), pat_a.clone()]).unwrap())
        .unwrap()
    {
        Engine::Regex {
            matcher,
            ascii_matcher,
            anchor,
            hints,
            hint_plan,
            alt_req_plan,
            slice,
            hint_fold,
            ..
        } => {
            assert!(matches!(slice, LineSlice::Tail));
            assert!(alt_req_plan.is_some());
            let eq_bytes = eq_data.as_bytes().to_vec();
            let mut eq_spy = AdaptiveSpySink::default();
            drive_regex_lines_adaptive(
                &eq_bytes[..],
                &matcher,
                ascii_matcher.as_ref(),
                anchor.as_ref(),
                &hints,
                hint_plan.as_ref(),
                alt_req_plan.as_ref(),
                true,
                MatchFlags {
                    fold: hint_fold,
                    word: false,
                    spans: false,
                    pike_spans: false,
                    crlf: false,
                    ascii_fold: false,
                    anchor_hit: usize::MAX,
                },
                None,
                &mut eq_spy,
            );
            assert!(eq_spy.tail_calls == 64 && eq_spy.line_calls == 65);
        }
        _ => {
            unreachable!();
        }
    }
    match Engine::new(&argv_opts(&["-I".to_string(), "-N".to_string(), pat_a.clone()]).unwrap())
        .unwrap()
    {
        Engine::Regex {
            matcher,
            ascii_matcher,
            anchor,
            hints,
            hint_plan,
            alt_req_plan,
            hint_fold,
            ..
        } => {
            let lo_bytes = lo_data.as_bytes().to_vec();
            let mut lo_spy = AdaptiveSpySink::default();
            drive_regex_lines_adaptive(
                &lo_bytes[..],
                &matcher,
                ascii_matcher.as_ref(),
                anchor.as_ref(),
                &hints,
                hint_plan.as_ref(),
                alt_req_plan.as_ref(),
                true,
                MatchFlags {
                    fold: hint_fold,
                    word: false,
                    spans: false,
                    pike_spans: false,
                    crlf: false,
                    ascii_fold: false,
                    anchor_hit: usize::MAX,
                },
                None,
                &mut lo_spy,
            );
            assert!(lo_spy.tail_calls == 65 && lo_spy.line_calls == 64);
        }
        _ => {
            unreachable!();
        }
    }
    // 4. Streaming plain -v across switch and revert boundaries.
    assert_eq!(
        whole_out(
            &ratio_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-n".to_string(),
                "-v".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        ratio_v_want
    );
    let mut rev2_buf = Vec::with_capacity(211 * 27);
    let mut rev2_v = Vec::with_capacity(211 * 27);
    let mut rev2_num: usize = 1;
    for i in 0..210 {
        let mut line = "svc-01 host=node-01 ms=100\n".to_string();
        let mut matched = false;
        if i < 64 {
            if i == 0 || i == 63 {
                line = "svc-01 host=node-01 ms=850\n".to_string();
                matched = true;
            }
        } else if i < 192 {
            if i % 2 == 0 {
                if i == 64 || i == 190 {
                    line = "svc-01 host=node-01 ms=850\n".to_string();
                    matched = true;
                } else {
                    line = "svc-20 host=node-01 ms=850\n".to_string();
                }
            } else {
                line = "svc-01 host=node-01 ms=850\n".to_string();
                matched = true;
            }
        } else {
            if i == 195 {
                line = "svc-01 host=node-01 ms=850\n".to_string();
                matched = true;
            } else if i == 200 {
                line = "svc-20 host=node-01 ms=850\n".to_string();
            }
        }
        rev2_buf.extend_from_slice(line.as_bytes());
        if !matched {
            rev2_v.extend_from_slice(format!("{rev2_num}:").as_bytes());
            rev2_v.extend_from_slice(line.as_bytes());
        }
        rev2_num += 1;
    }
    rev2_buf.extend_from_slice("svc-99 host=node-01 ms=999".as_bytes());
    rev2_v.extend_from_slice(format!("{rev2_num}:svc-99 host=node-01 ms=999\n").as_bytes());
    let rev2_data = to_str(&rev2_buf).unwrap();
    let rev2_v_want = to_str(&rev2_v).unwrap();
    assert_eq!(
        whole_out(
            &rev2_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-n".to_string(),
                "-v".to_string(),
                pat_a.clone()
            ])
            .unwrap()
        )
        .unwrap(),
        rev2_v_want
    );
    // 5. pick_alt_req_plan: alts_equal, arm count, worst-arm frequency, and each rejection.
    let s_ms: Vec<String> = vec!["ms=8".to_string(), "ms=9".to_string()];
    let s_err: Vec<String> = vec!["err".to_string(), "wrn".to_string()];
    let h_ms: Vec<Vec<u8>> = vec![text("ms=8"), text("ms=9")];
    let eq_cands: Vec<Vec<String>> = vec![s_ms.clone()];
    assert!(pick_alt_req_plan(&eq_cands, &h_ms).is_none());
    let drop_cands: Vec<Vec<String>> = vec![s_ms.clone(), s_err];
    let Some(ap_drop) = pick_alt_req_plan(&drop_cands, &h_ms) else {
        unreachable!();
    };
    assert_eq!(ap_drop.needles.len(), 2);
    assert!(&ap_drop.needles[0][..] == b"err" && &ap_drop.needles[1][..] == b"wrn");
    let h_zzz: Vec<Vec<u8>> = vec![text("zzz")];
    let s_abc: Vec<String> = vec!["aaa".to_string(), "bbb".to_string(), "ccc".to_string()];
    let s_ett: Vec<String> = vec!["eee".to_string(), "ttt".to_string()];
    let c32: Vec<Vec<String>> = vec![s_abc.clone(), s_ett.clone()];
    let Some(ap32) = pick_alt_req_plan(&c32, &h_zzz) else {
        unreachable!();
    };
    assert_eq!(ap32.needles.len(), 2);
    assert!(&ap32.needles[0][..] == b"eee" && &ap32.needles[1][..] == b"ttt");
    let c23: Vec<Vec<String>> = vec![s_ett, s_abc];
    let Some(ap23) = pick_alt_req_plan(&c23, &h_zzz) else {
        unreachable!();
    };
    assert_eq!(ap23.needles.len(), 2);
    assert!(&ap23.needles[0][..] == b"eee" && &ap23.needles[1][..] == b"ttt");
    let lq8 = text("ms=8");
    let lq9 = text("ms=9");
    let lee = text("ee");
    let ltt = text("tt");
    let (q8f, _q8s) = lit_min_freqs(&lq8[..], false);
    let (q9f, _q9s) = lit_min_freqs(&lq9[..], false);
    let (eef, _ees) = lit_min_freqs(&lee[..], false);
    let (ttf, _tts) = lit_min_freqs(&ltt[..], false);
    let w_ms: usize = if q8f > q9f { q8f } else { q9f };
    let w_et: usize = if eef > ttf { eef } else { ttf };
    assert!(w_ms < w_et);
    let s_ee: Vec<String> = vec!["ee".to_string(), "tt".to_string()];
    let frc: Vec<Vec<String>> = vec![s_ms.clone(), s_ee.clone()];
    let Some(ap_frc) = pick_alt_req_plan(&frc, &h_zzz) else {
        unreachable!();
    };
    assert_eq!(ap_frc.needles.len(), 2);
    assert!(&ap_frc.needles[0][..] == b"ms=8" && &ap_frc.needles[1][..] == b"ms=9");
    let fcr: Vec<Vec<String>> = vec![s_ee, s_ms];
    let Some(ap_fcr) = pick_alt_req_plan(&fcr, &h_zzz) else {
        unreachable!();
    };
    assert_eq!(ap_fcr.needles.len(), 2);
    assert!(&ap_fcr.needles[0][..] == b"ms=8" && &ap_fcr.needles[1][..] == b"ms=9");
    let each_plan = AltPlan::build(&[text("a"), text("b")], false);
    assert!(each_plan.each);
    let s_each: Vec<String> = vec!["a".to_string(), "b".to_string()];
    let each_only: Vec<Vec<String>> = vec![s_each.clone()];
    assert!(pick_alt_req_plan(&each_only, &h_zzz).is_none());
    let s3: Vec<String> = vec!["err".to_string(), "wrn".to_string(), "ftl".to_string()];
    let each_after: Vec<Vec<String>> = vec![s3, s_each];
    let Some(ap_each) = pick_alt_req_plan(&each_after, &h_zzz) else {
        unreachable!();
    };
    assert_eq!(ap_each.needles.len(), 3);
    assert!(
        &ap_each.needles[0][..] == b"err"
            && &ap_each.needles[1][..] == b"wrn"
            && &ap_each.needles[2][..] == b"ftl"
    );
}

#[test]
fn bgrep_anchorwindow_declines_stacked_quantifiers_including_trailing_plus_b1923() {
    let rejected: &[String] = &[
        "aafooa{1}+z[89]x".to_string(),
        "(aa|bb)fooa{1}+z[89]x".to_string(),
        "aafooa{1,2}+z[89]x".to_string(),
        "aafooa{0}+z[89]x".to_string(),
        "aafooa{1}?+z[89]x".to_string(),
        "aafooa{1}??z[89]x".to_string(),
        "aafooa{1}*z[89]x".to_string(),
        "aafooa{1}{2}z[89]x".to_string(),
        "aafooa?+z[89]x".to_string(),
        "aafooa*+z[89]x".to_string(),
        "aafooa++z[89]x".to_string(),
        "aafooa+?+z[89]x".to_string(),
        "[a-z]{1}+NEEDLE".to_string(),
        "(ab){1}+NEEDLE".to_string(),
        "[xy]aafooa{1}+z[89]x".to_string(),
        "aafooa{1}+?z[89]x".to_string(),
        "aafooa[^\\x80-\\xff]z[89]x".to_string(),
        "aafooa[\\d-a]z[89]x".to_string(),
        "aafooa[a-[b]]z[89]x".to_string(),
        "aafooa[a---b]z[89]x".to_string(),
        "aafooa[0-[b]z[89]x".to_string(),
        "aafooa[!-&&b]z[89]x".to_string(),
        "aafooa[a-~~b]z[89]x".to_string(),
        "aaQfoo([[a])(?P<]>)[0-9]z[89]x".to_string(),
        "aafoo(?P<bad!>a)z[89]x".to_string(),
        "aafoo(?P<>a)z[89]x".to_string(),
    ];
    for pat in rejected {
        assert!(try_build_anchor_window(pat, false).is_none());
        assert!(try_build_anchor_window(pat, true).is_none());
    }
    for pat in &[
        "aafooa[0-Z]z[89]x".to_string(),
        "aafooa[!-&]z[89]x".to_string(),
        "aafooa[a-~]z[89]x".to_string(),
    ] {
        assert!(try_build_anchor_window(pat, false).is_some());
        assert!(try_build_anchor_window(pat, true).is_some());
    }
    // Non-stacked exact, repeated, and lazy quantifiers keep their sound anchor window.
    let Some(aw_exact) = try_build_anchor_window("aafooa{1}z[89]x", false) else {
        unreachable!();
    };
    assert!(&aw_exact.lit[..] == b"aafooaz");
    let Some(aw_lazy) = try_build_anchor_window("aafooa{1}?z[89]x", false) else {
        unreachable!();
    };
    assert!(&aw_lazy.lit[..] == b"aafooaz");
    let Some(aw_rep) = try_build_anchor_window("aafooa{2}z[89]x", false) else {
        unreachable!();
    };
    assert!(&aw_rep.lit[..] == b"aafooa");
    assert!(try_build_anchor_window("aafooa+?z[89]x", false).is_some());
    assert!(try_build_anchor_window("aafooa*?z[89]x", false).is_some());
    assert!(try_build_anchor_window("aafooa??z[89]x", false).is_some());
    assert!(try_build_anchor_window("(ab)+z[89]x", false).is_some());
    // Direct >= 1 KiB single-line match (no 64-line adaptive warmup) must not miss stacked `a{1}+`.
    let mut pad_buf = Vec::with_capacity(1040);
    for _i in 0..1024 {
        pad_buf.push(120);
    }
    pad_buf.extend_from_slice("aafooaaz8x\n".as_bytes());
    let line_aa = to_str(&pad_buf).unwrap();
    assert_eq!(
        whole_out(
            &line_aa.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "aafooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        line_aa.clone()
    );
    assert_eq!(
        whole_out(
            &line_aa.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "--no-unicode".to_string(),
                "aafooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        line_aa.clone()
    );
    assert_eq!(
        whole_out(
            &line_aa.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "aafooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aafooaaz8x\n"
    );
    assert_eq!(
        whole_out(
            &line_aa.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "(?:aa|bb)fooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        line_aa.clone()
    );
    assert_eq!(
        whole_out(
            &line_aa,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "[xy]aafooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        line_aa
    );
    assert_eq!(
        whole_out(
            &line_aa,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "[xy]aafooa{1}+z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "xaafooaaz8x\n"
    );
    assert_eq!(
        whole_out(
            &line_aa,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "[xy]aafooa{1}+?z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        line_aa
    );
    assert!(try_build_anchor_window("aafooa[\\x80-]z[89]x", false).is_some());
    assert_eq!(
        whole_out(
            &line_aa.clone(),
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "aafooa{1}?z[89]x".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ""
    );
}

pub fn assert_ascii_fast_engine(eng: &Engine) {
    match eng {
        Engine::Regex { ascii_matcher, .. } => {
            let Some(am) = ascii_matcher else {
                unreachable!();
            };
            assert!(!am.uses_pike() && am.has_fast_wide_class() && am.has_flat_dfa());
        }
        _ => {
            unreachable!();
        }
    }
}

#[test]
fn bgrep_compile_ascii_matcher_uses_budgetmode_runtime_across_all_branches_b1972() {
    // 1. Default branch (word=false, has_lazy=false): stacked `a{1}+` and `(?x)` class whitespace.
    let am_def = compile_ascii_matcher("\\da{1}+z", false, false).unwrap();
    assert!(!am_def.uses_pike() && am_def.has_fast_wide_class());
    assert!(heme_regex::is_match_bytes(&am_def, b"1az"));
    assert!(heme_regex::is_match_bytes(&am_def, b"1aaz"));
    assert!(!heme_regex::is_match_bytes(&am_def, b"1z"));
    // End-to-end with `Prefilter.None` so `want_whole_ascii_check` actually dispatches to `ascii_matcher`.
    match Engine::new(&argv_opts(&["\\d[ab]{1}+[cd]".to_string()]).unwrap()).unwrap() {
        Engine::Regex {
            matcher,
            ascii_matcher,
            ..
        } => {
            assert!(matches!(matcher.prefilter(), heme_regex::Prefilter::None));
            let Some(am) = &ascii_matcher else {
                unreachable!();
            };
            assert!(!am.uses_pike() && am.has_fast_wide_class());
            assert!(heme_regex::is_match_bytes(am, b"1aac"));
        }
        _ => {
            unreachable!();
        }
    }
    assert_eq!(
        whole_out(
            "1aac\n1c\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "\\d[ab]{1}+[cd]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1aac\n"
    );
    let am_x = compile_ascii_matcher("(?x)\\d[a b]", false, false).unwrap();
    assert!(!heme_regex::is_match_bytes(&am_x, b"1 "));
    assert!(heme_regex::is_match_bytes(&am_x, b"1a"));
    assert!(heme_regex::is_match_bytes(&am_x, b"1b"));
    assert_eq!(
        whole_out(
            "1 \n1a\n1b\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "(?x)\\d[a b]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1a\n1b\n"
    );
    // 2. Whole-word branch (word=true).
    let am_w = compile_ascii_matcher("(?:\\da{1}+z)", true, false).unwrap();
    assert!(!am_w.uses_pike() && am_w.has_fast_wide_class());
    assert!(heme_regex::is_match_bytes(&am_w, b"1aaz"));
    assert!(!heme_regex::is_match_bytes(&am_w, b"1aaz9"));
    match Engine::new(&argv_opts(&["-w".to_string(), "\\d[ab]{1}+[cd]".to_string()]).unwrap())
        .unwrap()
    {
        Engine::Regex {
            matcher,
            ascii_matcher,
            ..
        } => {
            assert!(matches!(matcher.prefilter(), heme_regex::Prefilter::None));
            let Some(am) = &ascii_matcher else {
                unreachable!();
            };
            assert!(!am.uses_pike() && am.has_fast_wide_class());
        }
        _ => {
            unreachable!();
        }
    }
    assert_eq!(
        whole_out(
            "1aac\n1aac9\n1c\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-w".to_string(),
                "\\d[ab]{1}+[cd]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1aac\n"
    );
    let am_wx = compile_ascii_matcher("(?:(?x)\\d[a b])", true, false).unwrap();
    assert!(!heme_regex::is_match_bytes(&am_wx, b"1 "));
    assert!(heme_regex::is_match_bytes(&am_wx, b"1a"));
    // 3. Lazy branch (has_lazy=true): \d+? cannot consume `a`, so `12aaz` requires stacked `(a{1})+`.
    let am_l = compile_ascii_matcher("\\d+?a{1}+z", false, true).unwrap();
    assert!(!am_l.uses_pike() && am_l.has_fast_wide_class());
    assert!(heme_regex::is_match_bytes(&am_l, b"1az"));
    assert!(heme_regex::is_match_bytes(&am_l, b"12aaz"));
    assert!(!heme_regex::is_match_bytes(&am_l, b"12z"));
    match Engine::new(&argv_opts(&["\\d+?[ab]{1}+[cd]".to_string()]).unwrap()).unwrap() {
        Engine::Regex {
            matcher,
            ascii_matcher,
            ..
        } => {
            assert!(matches!(matcher.prefilter(), heme_regex::Prefilter::None));
            let Some(am) = &ascii_matcher else {
                unreachable!();
            };
            assert!(!am.uses_pike() && am.has_fast_wide_class());
            assert!(heme_regex::is_match_bytes(am, b"12aac"));
        }
        _ => {
            unreachable!();
        }
    }
    assert_eq!(
        whole_out(
            "12aac\n12c\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "\\d+?[ab]{1}+[cd]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "12aac\n"
    );
    let am_lx = compile_ascii_matcher("(?x)\\d+?[a b]", false, true).unwrap();
    assert!(!heme_regex::is_match_bytes(&am_lx, b"12 "));
    assert!(heme_regex::is_match_bytes(&am_lx, b"12a"));
    assert_eq!(
        whole_out(
            "12 \n12a\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "(?x)\\d+?[a b]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "12a\n"
    );
    // 4. Lazy patterns with `.`, negated classes, and negated shorthands keep a flat ASCII DFA
    //    (parse_runtime_with_unicode keeps `flags.unicode = true` so `raw_bytes` stays false).
    match Engine::new(&argv_opts(&["a\\db.*?".to_string()]).unwrap()).unwrap() {
        Engine::Regex { ascii_matcher, .. } => {
            let Some(am) = &ascii_matcher else {
                unreachable!();
            };
            assert!(
                !am.uses_pike()
                    && am.has_fast_wide_class()
                    && am.has_flat_dfa()
                    && matches!(am.prefilter(), heme_regex::Prefilter::Pair { .. })
            );
        }
        _ => {
            unreachable!();
        }
    }
    assert_ascii_fast_engine(
        &Engine::new(&argv_opts(&["(?i)s.*?k".to_string()]).unwrap()).unwrap(),
    );
    assert_ascii_fast_engine(
        &Engine::new(&argv_opts(&["\\w+?\\W+\\w+".to_string()]).unwrap()).unwrap(),
    );
    assert_ascii_fast_engine(
        &Engine::new(&argv_opts(&["\\d+?[^0-9]+\\d".to_string()]).unwrap()).unwrap(),
    );
    assert_ascii_fast_engine(
        &Engine::new(&argv_opts(&["\\d+?.+?\\d".to_string()]).unwrap()).unwrap(),
    );
    assert_ascii_fast_engine(
        &Engine::new(&argv_opts(&["\\w+?[[:^digit:]]+".to_string()]).unwrap()).unwrap(),
    );
    assert_ascii_fast_engine(
        &Engine::new(&argv_opts(&["\\d+?.a{1}+z".to_string()]).unwrap()).unwrap(),
    );
    let am_dot = compile_ascii_matcher("\\d+?.a{1}+z", false, true).unwrap();
    assert!(heme_regex::is_match_bytes(&am_dot, b"12xaaz"));
    assert!(!heme_regex::is_match_bytes(&am_dot, b"12xz"));
    // 5. Inline `(?u)` stays on caller-pinned `regex.ascii()` tables (never leaks builtin Unicode).
    assert_ascii_fast_engine(
        &Engine::new(&argv_opts(&["(?u)\\d+?a{1}+z".to_string()]).unwrap()).unwrap(),
    );
    assert_ascii_fast_engine(
        &Engine::new(&argv_opts(&["(?u)\\d+?[a b]".to_string()]).unwrap()).unwrap(),
    );
    assert_ascii_fast_engine(
        &Engine::new(&argv_opts(&["\\b\\d+?(?u)\\b".to_string()]).unwrap()).unwrap(),
    );
    assert_eq!(
        whole_out(
            "12aaz\n12z\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "(?u)\\d+?a{1}+z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "12aaz\n"
    );
    assert_eq!(
        whole_out(
            "12 \n12a\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "(?x)(?u)\\d+?[a b]".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "12a\n"
    );
}

#[test]
fn run_seq_dir_and_par_parity_ok_follow_stop_on_match_for_quiet_summary_modes() {
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_seq_stop_on_match").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::write(
            &t_host_join(&root, "a.txt"),
            "needle one\nneedle two\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(&t_host_join(&root, "b.txt"), "plain\n".as_bytes()).unwrap();
        sys::Fs::make_dir_all(&t_host_join(&root, "sub")).unwrap();
        sys::Fs::write(
            &t_host_join(&t_host_join(&root, "sub"), "c.txt"),
            "needle three\n".as_bytes(),
        )
        .unwrap();
        // Plain -q stops on the first matching file (2 of 3 match, so at most 2 files searched).
        let o_q = argv_opts(&[
            "--no-ignore".to_string(),
            "--sort=path".to_string(),
            "-q".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        assert!(o_q.stop_on_match());
        let (mq, eq, tq, out_q) = run_seq_dir(&root, &o_q, false).unwrap();
        assert!(mq && !eq && out_q.is_empty() && tq.matched_files == 1 && tq.searches <= 2);
        // -q --stats and -q --json suppress match output but must keep scanning for full totals.
        let o_qs = argv_opts(&[
            "--no-ignore".to_string(),
            "--sort=path".to_string(),
            "-q".to_string(),
            "--stats".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        assert!(!o_qs.stop_on_match());
        let (mqs, eqs, tqs, out_qs) = run_seq_dir(&root, &o_qs, false).unwrap();
        assert!(
            mqs && !eqs
                && out_qs.is_empty()
                && tqs.searches == 3
                && tqs.matched_files == 2
                && tqs.lines == 3
                && tqs.matches == 3
        );
        let o_qj = argv_opts(&[
            "--no-ignore".to_string(),
            "--sort=path".to_string(),
            "-q".to_string(),
            "--json".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        assert!(!o_qj.stop_on_match());
        let (mqj, eqj, tqj, out_qj) = run_seq_dir(&root, &o_qj, false).unwrap();
        assert!(
            mqj && !eqj
                && out_qj.is_empty()
                && tqj.searches == 3
                && tqj.matched_files == 2
                && tqj.lines == 3
                && tqj.matches == 3
        );
        let o_miss = argv_opts(&[
            "--no-ignore".to_string(),
            "-q".to_string(),
            "--stats".to_string(),
            "absent_token".to_string(),
        ])
        .unwrap();
        let (mm, em, tm, out_m) = run_seq_dir(&root, &o_miss, false).unwrap();
        assert!(
            !mm && !em
                && out_m.is_empty()
                && tm.searches == 3
                && tm.matched_files == 0
                && tm.lines == 0
                && tm.matches == 0
        );
        // par_parity_ok enforces matching errors and totals when stop_on_match() is false,
        // and still accepts plain -q early exit across worker widths.
        assert!(
            par_parity_ok(
                &root,
                &[
                    "--no-ignore".to_string(),
                    "-q".to_string(),
                    "needle".to_string()
                ]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &[
                    "--no-ignore".to_string(),
                    "-q".to_string(),
                    "--stats".to_string(),
                    "needle".to_string()
                ]
            )
            .unwrap()
        );
        assert!(
            par_parity_ok(
                &root,
                &[
                    "--no-ignore".to_string(),
                    "-q".to_string(),
                    "--json".to_string(),
                    "needle".to_string()
                ]
            )
            .unwrap()
        );
    };
}
